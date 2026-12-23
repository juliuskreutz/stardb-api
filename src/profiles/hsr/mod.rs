//! Honkai: Star Rail profiles: Enka first, then Mihomo, then whatever was cached last.
//! Every source updates the same `mihomo` row, which the leaderboard ranks.

mod convert;
pub mod game_data;

use anyhow::Result;
use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgPool;

use crate::{
    api::Region,
    database,
    enka::{self, Cached, Detail, EnkaError, Game, Priority},
    mihomo, Language,
};

use super::strip_tags;
use convert::{PlayerInfo, Showcase};

/// Cached profiles older than this are refreshed when read.
const MAX_CACHE_AGE_HOURS: i64 = 24;

/// The player fields the leaderboard needs, whichever source they came from.
pub struct Summary {
    pub name: String,
    pub level: i32,
    pub signature: String,
    /// Empty when the source did not tell; the stored icon is then kept.
    pub avatar_icon: String,
    /// None when the source left it out; the stored count is then kept.
    pub achievement_count: Option<i32>,
}

/// Returns the profile in Mihomo's format, refreshing a missing or day-old one first.
/// When no source answers, the last known profile is returned, or None without one.
pub async fn get(uid: i32, language: Language, pool: &PgPool) -> Result<Option<Value>> {
    let max_age = chrono::Duration::hours(MAX_CACHE_AGE_HOURS);
    match saved(uid, language).await {
        Some((profile, updated_at)) if Utc::now() - updated_at < max_age => Ok(Some(profile)),
        saved => Ok(refresh(uid, language, pool)
            .await?
            .or(saved.map(|(profile, _)| profile))),
    }
}

/// The newest saved profile and its time, whichever source it came from.
async fn saved(uid: i32, language: Language) -> Option<(Value, DateTime<Utc>)> {
    let mihomo = mihomo::cached(uid, language).map(|mihomo| (mihomo.json, mihomo.updated_at));
    if let Some(enka) = Cached::load(uid) {
        if mihomo
            .as_ref()
            .is_none_or(|(_, time)| *time < enka.fetched_at)
        {
            if let Some(profile) = render_or_warn(uid, &enka, language).await {
                return Some((profile, enka.fetched_at));
            }
        }
    }
    mihomo
}

/// Fetches a new profile, updating the cache and the leaderboard row. Returns None when no
/// source has one; only database errors propagate.
pub async fn refresh(uid: i32, language: Language, pool: &PgPool) -> Result<Option<Value>> {
    if let Some(cached) = Cached::load(uid).filter(Cached::within_ttl) {
        if let Some(profile) = render_or_warn(uid, &cached, language).await {
            return Ok(Some(profile));
        }
    }

    match enka::fetch(Game::Hsr, uid, Detail::Showcase, Priority::User).await {
        Ok(data) => {
            if let Some(profile) = accept(uid, data, language, pool).await? {
                return Ok(Some(profile));
            }
        }
        // Mihomo asks the same game servers, so it would not find the player either.
        Err(EnkaError::NotFound) => return Ok(None),
        Err(e) => info!(uid, "enka profile failed, trying mihomo: {e}"),
    }

    match mihomo::fetch(uid, language).await {
        Ok(Some(profile)) => {
            store_summary(uid, profile.summary, profile.updated_at, pool).await?;
            Ok(Some(profile.json))
        }
        Ok(None) => Ok(None),
        Err(e) => {
            warn!(uid, "mihomo profile failed: {e:#}");
            Ok(None)
        }
    }
}

/// Stores a new Enka response and renders it. None means it could not be used.
async fn accept(uid: i32, data: Value, language: Language, pool: &PgPool) -> Result<Option<Value>> {
    let showcase: Showcase = match serde_json::from_value(data.clone()) {
        Ok(showcase) => showcase,
        Err(e) => {
            warn!(uid, "unexpected enka profile: {e}");
            return Ok(None);
        }
    };
    let cached = Cached::new(data);
    let summary = summarize(&showcase.detail_info).await;
    // Store the row first: a cached profile then always has one.
    store_summary(uid, summary, cached.fetched_at, pool).await?;
    if let Err(e) = cached.save(uid) {
        warn!(uid, "could not cache enka profile: {e:#}");
    }
    Ok(render_or_warn(uid, &cached, language).await)
}

async fn render_or_warn(uid: i32, cached: &Cached, language: Language) -> Option<Value> {
    render(uid, cached, language)
        .await
        .inspect_err(|e| warn!(uid, "could not build profile from enka data: {e:#}"))
        .ok()
}

async fn render(uid: i32, cached: &Cached, language: Language) -> Result<Value> {
    let showcase: Showcase = serde_json::from_value(cached.data.clone())?;
    let data = game_data::load(language).await?;
    let profile = convert::convert(uid, &showcase, &data, cached.fetched_at);
    Ok(serde_json::to_value(profile)?)
}

/// Refreshes only the leaderboard row, waiting for Enka's rate limit and for users' requests.
pub async fn refresh_summary(uid: i32, pool: &PgPool) -> Result<()> {
    let data = match enka::fetch(Game::Hsr, uid, Detail::Summary, Priority::Background).await {
        Ok(data) => data,
        Err(EnkaError::NotFound) => {
            debug!(uid, "enka has no profile, keeping the stored one");
            return Ok(());
        }
        Err(e) => return Err(e.into()),
    };
    let showcase: Showcase = serde_json::from_value(data)?;
    let summary = summarize(&showcase.detail_info).await;
    store_summary(uid, summary, Utc::now(), pool).await
}

/// Creates the row that pulls and connections reference. An unknown player is looked up in the
/// background; until then, or if nobody knows them, the row stays empty.
pub async fn ensure_row(uid: i32, pool: &PgPool) -> Result<()> {
    let known = database::mihomo::get_one_by_uid(uid, pool).await?;
    if known.is_some_and(|player| !player.name.is_empty()) {
        return Ok(());
    }
    let region = region_for_uid(uid).to_string();
    database::mihomo::create_empty(uid, &region, pool).await?;
    let pool = pool.clone();
    super::spawn_lookup(uid, async move {
        refresh(uid, Language::En, &pool).await?;
        Ok(())
    });
    Ok(())
}

/// Looks up a missing name in the background, for the next visit.
pub fn spawn_name_lookup(uid: i32, pool: PgPool) {
    super::spawn_visit_lookup(uid, async move { refresh_summary(uid, &pool).await });
}

async fn summarize(info: &PlayerInfo) -> Summary {
    Summary {
        name: strip_tags(&info.nickname),
        level: info.level,
        signature: strip_tags(&info.signature),
        avatar_icon: avatar_icon(info.head_icon).await.unwrap_or_default(),
        achievement_count: info.record_info.achievement_count,
    }
}

/// Icon file names cannot be derived from the id: 201302 is `1302.png`, 202006 is
/// `IconHead_202006.png`.
async fn avatar_icon(head_icon: i32) -> Option<String> {
    let data = game_data::load(Language::En).await.ok()?;
    let avatar = data.localized.avatars.get(&head_icon.to_string())?;
    Some(avatar.icon.clone())
}

async fn store_summary(
    uid: i32,
    summary: Summary,
    updated_at: DateTime<Utc>,
    pool: &PgPool,
) -> Result<()> {
    let previous = database::achievement_scores::get_timestamp_by_uid(uid, pool).await?;
    let achievement_count = summary
        .achievement_count
        .or(previous.as_ref().map(|score| score.achievement_count))
        .unwrap_or_default();
    // Scores used to be stamped in the server's local time, which favoured NA in global ties.
    // let now = Utc::now()
    //     + chrono::Duration::hours(match region_for_uid(uid) {
    //         Region::Na => -5,
    //         Region::Eu => 1,
    //         Region::Asia | Region::Cn => 8,
    //     });
    let now = Utc::now();
    // Leaderboard ties go to whoever reached the count first.
    let timestamp = match previous {
        Some(score) if score.achievement_count == achievement_count => score.timestamp,
        _ => now,
    };

    database::mihomo::set(
        &database::mihomo::DbMihomo {
            uid,
            region: region_for_uid(uid).to_string(),
            name: summary.name,
            level: summary.level,
            signature: summary.signature,
            avatar_icon: summary.avatar_icon,
            achievement_count,
            updated_at,
        },
        pool,
    )
    .await?;
    database::achievement_scores::set(
        &database::achievement_scores::DbScoreAchievementWrite { uid, timestamp },
        pool,
    )
    .await
}

/// Maps HSR's nine-digit UIDs to a region by first digit: 6 NA, 7 EU, 8 or 9 Asia, others CN.
/// Other games number their regions differently.
pub fn region_for_uid(uid: i32) -> Region {
    match uid.to_string().chars().next() {
        Some('6') => Region::Na,
        Some('7') => Region::Eu,
        Some('8' | '9') => Region::Asia,
        _ => Region::Cn,
    }
}

#[cfg(test)]
mod region_tests {
    #[test]
    fn uid_regions() {
        for (uid, region) in [
            (600000001, "na"),
            (700000001, "eu"),
            (800000001, "asia"),
            (900000001, "asia"),
            (100000001, "cn"),
            (0, "cn"),
        ] {
            assert_eq!(super::region_for_uid(uid).to_string(), region);
        }
    }
}
