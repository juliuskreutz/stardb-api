//! Mihomo client, the fallback for HSR profiles when Enka cannot answer.
//! Responses are cached on disk per language because Mihomo translates them itself.

use std::{fs::File, path::PathBuf, sync::LazyLock, time::Duration};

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

/// Returns the last response in this language, or in English, without contacting Mihomo.
pub fn cached(uid: i32, language: Language) -> Option<Profile> {
    let read = |language| {
        let path = cache_path(uid, language);
        let file = File::open(&path).ok()?;
        serde_json::from_reader(brotli::Decompressor::new(file, 4096))
            .map_err(anyhow::Error::from)
            .and_then(Profile::parse)
            .inspect_err(|e| warn!(path = %path.display(), "unreadable mihomo cache: {e:#}"))
            .ok()
    };
    read(language).or_else(|| read(Language::En))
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
        if is_overloaded(status, &text) {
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
    if let Err(e) = save(uid, language, &profile.json) {
        warn!(uid, "could not cache mihomo profile: {e:#}");
    }
    Ok(Some(profile))
}

fn is_overloaded(status: reqwest::StatusCode, body: &str) -> bool {
    status == reqwest::StatusCode::TOO_MANY_REQUESTS
        || (status.is_server_error() && body.contains(OVERLOADED))
}

fn save(uid: i32, language: Language, json: &Value) -> Result<()> {
    let mut bytes = Vec::new();
    serde_json::to_writer(brotli::CompressorWriter::new(&mut bytes, 4096, 4, 22), json)?;
    enka::write_atomic(&cache_path(uid, language), &bytes)
}

#[cfg(test)]
mod tests {
    use reqwest::StatusCode;

    use super::*;

    #[test]
    fn queue_timeouts_count_as_rate_limits() {
        let queue = r#"{"detail":"Queue timeout, please refer to https://discord.gg/x"}"#;
        assert!(is_overloaded(StatusCode::INTERNAL_SERVER_ERROR, queue));
        assert!(is_overloaded(StatusCode::TOO_MANY_REQUESTS, ""));
        assert!(!is_overloaded(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Invalid uid"
        ));
        assert!(!is_overloaded(StatusCode::NOT_FOUND, queue));
    }
}
