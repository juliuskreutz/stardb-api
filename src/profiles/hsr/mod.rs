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

use super::{score_timestamp, strip_tags};
use convert::{PlayerInfo, Showcase};

/// Cached profiles older than this are refreshed when read.
const MAX_CACHE_AGE_HOURS: i64 = 24;

/// The player fields the leaderboard needs, whichever source they came from.
pub struct Summary {
    pub name: String,
    pub level: i32,
    pub signature: String,
    pub avatar_icon: String,
    /// None when the source left it out; the stored count is then kept.
    pub achievement_count: Option<i32>,
}

/// Returns the profile in Mihomo's format, refreshing a missing or day-old one first.
/// When no source answers, the last known profile is returned, or None without one.
pub async fn get(uid: i32, language: Language, pool: &PgPool) -> Result<Option<Value>> {
    let cached = Cached::load(Game::Hsr, uid);
    let max_age = chrono::Duration::hours(MAX_CACHE_AGE_HOURS);
    if let Some(cached) = cached.as_ref().filter(|cached| cached.age() < max_age) {
        if let Some(profile) = render_or_warn(uid, cached, language).await {
            return Ok(Some(profile));
        }
    }

    if let Some(profile) = refresh(uid, language, pool).await? {
        return Ok(Some(profile));
    }

    let stale_mihomo = mihomo::cached(uid, language);
    if let Some(cached) = &cached {
        let newer = stale_mihomo
            .as_ref()
            .is_none_or(|mihomo| mihomo.updated_at < cached.fetched_at);
        if newer {
            if let Some(profile) = render_or_warn(uid, cached, language).await {
                return Ok(Some(profile));
            }
        }
    }
    Ok(stale_mihomo.map(|mihomo| mihomo.json))
}

/// Fetches a new profile, updating the cache and the leaderboard row. Returns None when no
/// source has one; only database errors propagate.
pub async fn refresh(uid: i32, language: Language, pool: &PgPool) -> Result<Option<Value>> {
    if let Some(cached) = Cached::load(Game::Hsr, uid).filter(Cached::within_ttl) {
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
    let summary = summarize(uid, &showcase.detail_info).await;
    // Store the row first: a cached profile then always has one.
    store_summary(uid, summary, cached.fetched_at, pool).await?;
    if let Err(e) = cached.save(Game::Hsr, uid) {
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
    // Without the avatar index (before the first Enka data update) stored icons would be
    // replaced by guesses, so do not start.
    game_data::load(Language::En).await?;
    let data = match enka::fetch(Game::Hsr, uid, Detail::Summary, Priority::Background).await {
        Ok(data) => data,
        Err(EnkaError::NotFound) => {
            debug!(uid, "enka has no profile, keeping the stored one");
            return Ok(());
        }
        Err(e) => return Err(e.into()),
    };
    let showcase: Showcase = serde_json::from_value(data)?;
    let summary = summarize(uid, &showcase.detail_info).await;
    store_summary(uid, summary, Utc::now(), pool).await
}

/// Makes sure the row that pulls and connections reference exists, with an empty stub when
/// the player cannot be looked up.
pub async fn ensure_row(uid: i32, pool: &PgPool) -> Result<()> {
    if database::mihomo::exists(uid, pool).await? {
        return Ok(());
    }
    refresh(uid, Language::En, pool).await?;
    if !database::mihomo::exists(uid, pool).await? {
        database::mihomo::set(
            &database::mihomo::DbMihomo {
                uid,
                region: region_for_uid(uid).to_string(),
                ..Default::default()
            },
            pool,
        )
        .await?;
    }
    Ok(())
}

async fn summarize(uid: i32, info: &PlayerInfo) -> Summary {
    Summary {
        name: strip_tags(&info.nickname),
        level: info.level,
        signature: strip_tags(&info.signature),
        avatar_icon: avatar_icon(uid, info.head_icon).await,
        achievement_count: info.record_info.achievement_count,
    }
}

/// Icon file names cannot be derived from the id (201302 is `1302.png`, 202006 is
/// `IconHead_202006.png`). If the index lacks the id, a possibly outdated icon from the
/// Mihomo cache beats a guess.
async fn avatar_icon(uid: i32, head_icon: i32) -> String {
    let indexed = match game_data::load(Language::En).await {
        Ok(data) => data
            .localized
            .avatars
            .get(&head_icon.to_string())
            .map(|avatar| avatar.icon.clone()),
        Err(e) => {
            warn!("avatar index unavailable: {e:#}");
            None
        }
    };
    indexed
        .or_else(|| Some(mihomo::cached(uid, Language::En)?.summary.avatar_icon))
        .unwrap_or_else(|| format!("icon/avatar/{head_icon}.png"))
}

async fn store_summary(
    uid: i32,
    summary: Summary,
    updated_at: DateTime<Utc>,
    pool: &PgPool,
) -> Result<()> {
    let region = region_for_uid(uid);
    let previous = database::achievement_scores::get_timestamp_by_uid(uid, pool)
        .await
        .ok()
        .map(|score| (score.achievement_count, score.timestamp));
    let achievement_count = summary
        .achievement_count
        .or(previous.map(|(count, _)| count))
        .unwrap_or_default();
    // Scores are stamped in the server's local time.
    let now = Utc::now()
        + chrono::Duration::hours(match region {
            Region::Na => -5,
            Region::Eu => 1,
            Region::Asia | Region::Cn => 8,
        });
    let timestamp = score_timestamp(previous, achievement_count, now);

    database::mihomo::set(
        &database::mihomo::DbMihomo {
            uid,
            region: region.to_string(),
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
