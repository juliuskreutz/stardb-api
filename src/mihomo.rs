//! Mihomo client, the fallback for HSR profiles when Enka cannot answer.
//! Responses are cached on disk per language because Mihomo translates them itself.

use std::{path::PathBuf, sync::LazyLock, time::Duration};

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    backoff::{self, Backoff},
    enka,
    profiles::{hsr::Summary, strip_tags},
    Language,
};

/// Cooldown shared by every Mihomo request.
static BACKOFF: Backoff = Backoff::new("mihomo");

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent(enka::USER_AGENT)
        .timeout(Duration::from_secs(15))
        .build()
        .expect("mihomo http client should build")
});

/// Mihomo answers 500 with this text, not 429, when it is over capacity.
const OVERLOADED: &str = "Queue timeout";

pub struct Profile {
    pub json: Value,
    pub summary: Summary,
    pub updated_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct Parsed {
    player: Player,
    updated_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct Player {
    nickname: String,
    level: i32,
    avatar: Avatar,
    signature: String,
    space_info: SpaceInfo,
}

#[derive(Deserialize)]
struct Avatar {
    icon: String,
}

#[derive(Deserialize)]
struct SpaceInfo {
    achievement_count: i32,
}

impl Profile {
    fn parse(json: Value) -> Result<Self> {
        let Parsed { player, updated_at } = Parsed::deserialize(&json)?;
        Ok(Self {
            summary: Summary {
                name: strip_tags(&player.nickname),
                level: player.level,
                signature: strip_tags(&player.signature),
                avatar_icon: player.avatar.icon,
                achievement_count: Some(player.space_info.achievement_count),
            },
            updated_at,
            json,
        })
    }
}

fn cache_path(uid: i32, language: Language) -> PathBuf {
    PathBuf::from(format!("mihomo/{}_{uid}.br", language.mihomo()))
}

/// Returns the last response in this language without contacting Mihomo.
pub fn cached(uid: i32, language: Language) -> Option<Profile> {
    Profile::parse(enka::read_cache(&cache_path(uid, language))?).ok()
}

/// Fetches and caches a profile. Returns None during a cooldown and for error statuses;
/// transport and decoding failures propagate.
pub async fn fetch(uid: i32, language: Language) -> Result<Option<Profile>> {
    if BACKOFF.remaining().is_some() {
        return Ok(None);
    }

    let url = format!(
        "https://api.mihomo.me/sr_info_parsed/{uid}?lang={}&version=v2",
        language.mihomo()
    );
    let response = CLIENT.get(url).send().await.context("request failed")?;
    let status = response.status();
    let retry_after = backoff::retry_after(response.headers());
    let text = response.text().await.context("reading response failed")?;

    if !status.is_success() {
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS || text.contains(OVERLOADED) {
            BACKOFF.rate_limited(retry_after);
        }
        warn!(uid, %status, body = %text, "mihomo response was not successful");
        return Ok(None);
    }
    BACKOFF.succeeded();

    let mut json: Value = serde_json::from_str(&text).context("decoding response failed")?;
    json.as_object_mut()
        .context("response is not an object")?
        .insert("updated_at".to_string(), serde_json::to_value(Utc::now())?);
    let profile = Profile::parse(json).context("unexpected response")?;
    if let Err(e) = enka::write_cache(&cache_path(uid, language), &profile.json) {
        warn!(uid, "could not cache mihomo profile: {e:#}");
    }
    Ok(Some(profile))
}
