//! Shared Enka.Network client for every game: one User-Agent, one rate-limit cooldown,
//! user requests ahead of background jobs, and a raw response cache for profiles.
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
use serde::{de::DeserializeOwned, Deserialize, Serialize};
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Game {
    #[default]
    Hsr,
    Gi,
    Zzz,
}

impl Game {
    /// Names the game in cache folders and in the Enka data repository.
    pub fn folder(self) -> &'static str {
        match self {
            Game::Hsr => "hsr",
            Game::Gi => "gi",
            Game::Zzz => "zzz",
        }
    }

    fn url(self, uid: i32, detail: Detail) -> String {
        let path = match self {
            Game::Hsr => "hsr/uid",
            Game::Gi => "uid",
            Game::Zzz => "zzz/uid",
        };
        let query = match detail {
            Detail::Summary => "?info",
            Detail::Showcase => "",
        };
        format!("https://enka.network/api/{path}/{uid}{query}")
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
    /// Rate limits, cooldowns, maintenance, transport and decoding failures; may work later.
    Unavailable(String),
}

impl fmt::Display for EnkaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EnkaError::NotFound => f.write_str("player not found"),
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
                return Err(EnkaError::Unavailable("paused after a rate limit".into()));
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
    match status {
        status if status.is_success() => response
            .json()
            .await
            .map_err(|e| EnkaError::Unavailable(e.to_string())),
        StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND => Err(EnkaError::NotFound),
        status => Err(EnkaError::Unavailable(format!("status {status}"))),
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

/// A raw profile on disk. It is language independent, so one file serves every language.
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

    /// Until Enka's `ttl` runs out it would return this same data and still count the request.
    pub fn within_ttl(&self) -> bool {
        let ttl = self.data["ttl"].as_i64().unwrap_or_default();
        (Utc::now() - self.fetched_at).num_seconds() < ttl
    }

    pub fn load(game: Game, uid: i32) -> Option<Self> {
        read_cache(&cache_path(game, uid))
    }

    pub fn save(&self, game: Game, uid: i32) -> Result<()> {
        write_cache(&cache_path(game, uid), self)
    }
}

fn cache_path(game: Game, uid: i32) -> PathBuf {
    PathBuf::from(format!("enka/{}/{uid}.br", game.folder()))
}

/// Reads compressed JSON; an unreadable file is reported and treated as absent.
pub(crate) fn read_cache<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let file = File::open(path).ok()?;
    serde_json::from_reader(brotli::Decompressor::new(file, 4096))
        .inspect_err(|e| warn!(path = %path.display(), "unreadable cache file: {e}"))
        .ok()
}

/// Writes compressed JSON through a unique sibling file, so concurrent readers and writers
/// never see a partial one.
pub(crate) fn write_cache(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut bytes = Vec::new();
    serde_json::to_writer(
        brotli::CompressorWriter::new(&mut bytes, 4096, 4, 22),
        value,
    )?;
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
