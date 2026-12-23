//! Shared Enka.Network client for every game: one User-Agent, one rate-limit cooldown,
//! user requests ahead of background jobs, and a raw per-UID response cache.
//!
//! Game modules under [`crate::profiles`] interpret the JSON; nothing here is game specific
//! apart from [`Game`]. Adding a game means adding a variant.

use std::{
    fmt,
    fs::{self, File},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        LazyLock,
    },
    time::Duration,
};

use actix_web::rt;
use anyhow::Result;
use chrono::{DateTime, Utc};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::backoff::{self, Backoff};

/// Identifies StarDB to upstream APIs; Enka and Mihomo both ask clients to do this.
pub(crate) const USER_AGENT: &str = "stardb";

/// Enka takes about 6s to report an unavailable profile, so allow more than that.
const TIMEOUT: Duration = Duration::from_secs(15);

/// How often a waiting background job rechecks whether it may send.
const BACKGROUND_POLL: Duration = Duration::from_millis(500);

/// Enka rate limits per client, not per game, so every game shares one cooldown.
static BACKOFF: Backoff = Backoff::new("enka");

static USER_REQUESTS: AtomicUsize = AtomicUsize::new(0);

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(TIMEOUT)
        .build()
        .expect("enka http client should build")
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Game {
    Hsr,
    Gi,
}

impl Game {
    fn url(self, uid: i32, detail: Detail) -> String {
        let path = match self {
            Game::Hsr => "hsr/uid",
            Game::Gi => "uid",
        };
        let query = match detail {
            Detail::Summary => "?info",
            Detail::Showcase => "",
        };
        format!("https://enka.network/api/{path}/{uid}{query}")
    }

    fn cache_dir(self) -> &'static str {
        match self {
            Game::Hsr => "enka/hsr",
            Game::Gi => "enka/gi",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Detail {
    /// Player information only; cheaper for Enka to serve.
    Summary,
    /// Player information and the characters on display.
    Showcase,
}

#[derive(Clone, Copy, Debug)]
pub enum Priority {
    /// Someone is waiting for the answer: send now, or fail at once during a cooldown.
    User,
    /// Wait for cooldowns to end and for user requests to finish.
    Background,
}

#[derive(Debug)]
pub enum EnkaError {
    /// The UID is invalid, or the game returns no profile for it. Retrying will not help.
    NotFound,
    /// A rate-limit cooldown is active and nothing was sent.
    Paused,
    /// Rate limits, maintenance, transport and decoding failures; may work later.
    Unavailable(String),
}

impl fmt::Display for EnkaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EnkaError::NotFound => f.write_str("player not found"),
            EnkaError::Paused => f.write_str("paused after a rate limit"),
            EnkaError::Unavailable(reason) => write!(f, "unavailable: {reason}"),
        }
    }
}

impl std::error::Error for EnkaError {}

/// Counts a user request as in flight until dropped, including when its future is cancelled.
struct UserRequest;

impl UserRequest {
    fn start() -> Self {
        USER_REQUESTS.fetch_add(1, Ordering::SeqCst);
        UserRequest
    }
}

impl Drop for UserRequest {
    fn drop(&mut self) {
        USER_REQUESTS.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Fetch one player's JSON. Does not read or write the cache.
pub async fn fetch(
    game: Game,
    uid: i32,
    detail: Detail,
    priority: Priority,
) -> Result<Value, EnkaError> {
    let _user_request = match priority {
        Priority::User => {
            if BACKOFF.remaining().is_some() {
                return Err(EnkaError::Paused);
            }
            Some(UserRequest::start())
        }
        Priority::Background => {
            wait_for_background_turn().await;
            None
        }
    };

    let response = CLIENT
        .get(game.url(uid, detail))
        .send()
        .await
        .map_err(|e| EnkaError::Unavailable(e.to_string()))?;

    let status = response.status();
    if status == StatusCode::TOO_MANY_REQUESTS {
        BACKOFF.rate_limited(backoff::retry_after(response.headers()));
    } else if status.is_success() {
        BACKOFF.succeeded();
    }
    if let Some(error) = status_error(status) {
        return Err(error);
    }

    response
        .json()
        .await
        .map_err(|e| EnkaError::Unavailable(e.to_string()))
}

fn status_error(status: StatusCode) -> Option<EnkaError> {
    match status {
        status if status.is_success() => None,
        StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND => Some(EnkaError::NotFound),
        status => Some(EnkaError::Unavailable(format!("status {status}"))),
    }
}

async fn wait_for_background_turn() {
    loop {
        if let Some(remaining) = BACKOFF.remaining() {
            rt::time::sleep(remaining).await;
        } else if USER_REQUESTS.load(Ordering::SeqCst) > 0 {
            rt::time::sleep(BACKGROUND_POLL).await;
        } else {
            return;
        }
    }
}

/// A raw Enka response on disk. It is language independent, so one file serves every language.
#[derive(Serialize, Deserialize)]
pub struct Cached {
    pub fetched_at: DateTime<Utc>,
    pub data: Value,
}

impl Cached {
    pub fn new(data: Value) -> Self {
        Self {
            fetched_at: Utc::now(),
            data,
        }
    }

    pub fn age(&self) -> chrono::Duration {
        Utc::now() - self.fetched_at
    }

    /// Until Enka's `ttl` runs out it would return this same data and still count the request.
    pub fn within_ttl(&self) -> bool {
        let ttl = self.data["ttl"].as_i64().unwrap_or_default();
        self.age().num_seconds() < ttl
    }

    /// Reads a cached response; an unreadable file is reported and treated as absent.
    pub fn load(game: Game, uid: i32) -> Option<Self> {
        let path = cache_path(game, uid);
        let file = File::open(&path).ok()?;
        serde_json::from_reader(brotli::Decompressor::new(file, 4096))
            .inspect_err(|e| warn!(path = %path.display(), "unreadable enka cache: {e}"))
            .ok()
    }

    pub fn save(&self, game: Game, uid: i32) -> Result<()> {
        let mut bytes = Vec::new();
        serde_json::to_writer(brotli::CompressorWriter::new(&mut bytes, 4096, 4, 22), self)?;
        write_atomic(&cache_path(game, uid), &bytes)
    }
}

fn cache_path(game: Game, uid: i32) -> PathBuf {
    Path::new(game.cache_dir()).join(format!("{uid}.br"))
}

/// Publish complete bytes through a unique sibling file, so concurrent readers and writers
/// never see a partial one.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let result = fs::write(&temporary, bytes).and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    Ok(result?)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn urls_follow_each_game() {
        assert_eq!(
            Game::Hsr.url(800000001, Detail::Showcase),
            "https://enka.network/api/hsr/uid/800000001"
        );
        assert_eq!(
            Game::Gi.url(1800000001, Detail::Summary),
            "https://enka.network/api/uid/1800000001?info"
        );
    }

    #[test]
    fn only_missing_players_are_permanent_failures() {
        assert!(status_error(StatusCode::OK).is_none());
        for status in [StatusCode::BAD_REQUEST, StatusCode::NOT_FOUND] {
            assert!(matches!(status_error(status), Some(EnkaError::NotFound)));
        }
        for status in [
            StatusCode::FAILED_DEPENDENCY,
            StatusCode::TOO_MANY_REQUESTS,
            StatusCode::INTERNAL_SERVER_ERROR,
            StatusCode::GATEWAY_TIMEOUT,
        ] {
            assert!(matches!(
                status_error(status),
                Some(EnkaError::Unavailable(_))
            ));
        }
    }

    #[test]
    fn ttl_limits_refetching() {
        let mut cached = Cached::new(json!({"ttl": 60}));
        assert!(cached.within_ttl());
        cached.fetched_at = Utc::now() - chrono::Duration::seconds(61);
        assert!(!cached.within_ttl());
        assert!(!Cached::new(json!({})).within_ttl());
    }

    #[test]
    fn user_requests_are_released_on_drop() {
        let before = USER_REQUESTS.load(Ordering::SeqCst);
        let request = UserRequest::start();
        assert_eq!(USER_REQUESTS.load(Ordering::SeqCst), before + 1);
        drop(request);
        assert_eq!(USER_REQUESTS.load(Ordering::SeqCst), before);
    }

    #[test]
    fn atomic_writes_replace_files_and_leave_no_temporaries() {
        let dir = std::env::temp_dir().join(format!("stardb-enka-{}", uuid::Uuid::new_v4()));
        let path = dir.join("nested/1.br");
        write_atomic(&path, b"first").unwrap();
        write_atomic(&path, b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
