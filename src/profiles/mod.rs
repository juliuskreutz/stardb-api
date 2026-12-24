//! Player profiles built from upstream showcase data, one module per game.
//! Fetching and raw caching are shared in [`crate::enka`]; each game owns its own
//! interpretation and database rows. The response format is Mihomo's for all of them, so the same
//! pages can show every game; Genshin and ZZZ leave out what only HSR has.

pub mod game_data;
pub mod gi;
pub mod hsr;
pub mod zzz;

use std::{
    future::Future,
    path::Path,
    sync::{Arc, LazyLock},
};

use actix_web::rt;
use anyhow::Result;
use chrono::Utc;
use futures::lock::Mutex;
use indexmap::IndexMap;
use regex::Regex;
use serde_json::{json, Value};
use sqlx::PgPool;

use crate::{
    api::Region,
    enka::{self, Cached, Detail, Game, Priority},
    Language,
};

/// Returns a player's profile, fetching a missing or day-old one first; `update` always asks for
/// a new one, unless Enka would still send the same. Without a new one, the last known profile is
/// returned, or None when there is none or on `update`.
pub async fn get(
    game: Game,
    uid: i32,
    language: Language,
    update: bool,
    pool: &PgPool,
) -> Result<Option<Value>> {
    if game == Game::Hsr {
        return if update {
            hsr::refresh(uid, language, pool).await
        } else {
            hsr::get(uid, language, pool).await
        };
    }

    let saved = Cached::load(game, uid);
    if let Some(cached) = &saved {
        let max_age = chrono::Duration::hours(hsr::MAX_CACHE_AGE_HOURS);
        if cached.within_ttl() || (!update && Utc::now() - cached.fetched_at < max_age) {
            return render(game, uid, cached, language).await.map(Some);
        }
    }

    match enka::fetch(game, uid, Detail::Showcase, Priority::User).await {
        // When the game hides a profile, Enka fills in a placeholder player.
        Ok(data) if data["profileUnavailable"] == true => {}
        Ok(data) => {
            match game {
                Game::Gi => gi::store(uid, &data, pool).await?,
                _ => zzz::store(uid, &data, pool).await?,
            }
            let cached = Cached::new(data);
            if let Err(e) = cached.save(game, uid) {
                warn!(uid, "could not cache {game:?} profile: {e:#}");
            }
            return render(game, uid, &cached, language).await.map(Some);
        }
        Err(e) => info!(uid, "{game:?} profile failed: {e}"),
    }
    match saved {
        Some(cached) if !update => render(game, uid, &cached, language).await.map(Some),
        _ => Ok(None),
    }
}

async fn render(game: Game, uid: i32, cached: &Cached, language: Language) -> Result<Value> {
    let data = game_data::load(game, language).await?;
    let mut profile = match game {
        Game::Gi => gi::convert(&cached.data, &data),
        _ => zzz::convert(&cached.data, &data),
    };
    profile["player"]["uid"] = json!(uid.to_string());
    profile["updated_at"] = json!(cached.fetched_at);
    Ok(profile)
}

/// Maps UIDs of every game to a region by what is in front of the last eight digits.
pub fn region_for_uid(uid: i32) -> Region {
    match uid / 100_000_000 {
        6 | 10 => Region::Na,
        7 | 15 => Region::Eu,
        8 | 9 | 13 | 17 | 18 => Region::Asia,
        _ => Region::Cn,
    }
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// Percentages are fractions of 1.
fn attribute(game: Game, field: &str, name: &Value, value: f64, percent: bool) -> Value {
    let icon = match field.strip_suffix("_dmg") {
        None | Some("crit" | "laceration") => icon(game, "stats", field),
        Some(element) => element_icon(game, element),
    };
    json!({
        "field": field,
        "name": name,
        "icon": icon,
        "value": value,
        "percent": percent,
    })
}

fn element_icon(game: Game, name: &str) -> String {
    icon(game, "elements", &name.to_lowercase())
}

fn icon(game: Game, kind: &str, name: &str) -> String {
    static_url(&format!("{}/{kind}/{name}.svg", image_folder(game)))
}

fn image(game: Game, name: &str) -> String {
    static_url(&format!("{}/ui/{name}.webp", image_folder(game)))
}

/// The image of an item that the trackers show as well, or else the one with the given name.
fn item_image(game: Game, id: &str, name: &str) -> String {
    let path = format!("{}/{id}.png", image_folder(game));
    if Path::new("static").join(&path).exists() {
        static_url(&path)
    } else {
        image(game, name)
    }
}

/// The game's folder in `static`. Its subfolders come from `stardb-gg/enka-data`, see
/// [`crate::update::enka_data`].
fn image_folder(game: Game) -> &'static str {
    match game {
        Game::Gi => "genshin",
        _ => game.folder(),
    }
}

fn static_url(path: &str) -> String {
    format!("https://stardb.gg/api/static/{path}")
}

fn active_sets(
    worn: impl Iterator<Item = String>,
    effects: impl Fn(&str, u64) -> Vec<Value>,
) -> Vec<Value> {
    let mut counts: IndexMap<String, u64> = IndexMap::new();
    for id in worn {
        *counts.entry(id).or_default() += 1;
    }
    counts
        .iter()
        .flat_map(|(id, count)| effects(id, *count))
        .collect()
}

/// Removes the rich-text tags players can put in names and signatures.
pub fn strip_tags(text: &str) -> String {
    static TAGS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").unwrap());
    TAGS.replace_all(text, "").into_owned()
}

/// Runs a lookup next to the current request, which only needs the row and not the name.
fn spawn_lookup(uid: i32, lookup: impl Future<Output = Result<()>> + 'static) {
    rt::spawn(async move {
        if let Err(e) = lookup.await {
            warn!(uid, "could not save player name: {e:#}");
        }
    });
}

/// Looks up a name that is still missing when a page is visited. Lookups that arrive while one
/// is running are dropped: a later visit tries again, and a crawler cannot queue up thousands.
fn spawn_visit_lookup(uid: i32, lookup: impl Future<Output = Result<()>> + 'static) {
    static RUNNING: LazyLock<Arc<Mutex<()>>> = LazyLock::new(Arc::default);
    let Some(guard) = RUNNING.try_lock_owned() else {
        return;
    };
    spawn_lookup(uid, async move {
        let _guard = guard;
        lookup.await
    });
}
