//! Genshin Impact player lookups. Showcase profiles will live here as well.

use anyhow::Result;
use serde_json::Value;
use sqlx::PgPool;

use crate::{
    database::gi::profiles::{self, DbProfile},
    enka::{self, Detail, Game, Priority},
};

/// Creates the row that wishes and connections reference. An unknown name is looked up in the
/// background.
pub async fn ensure_row(uid: i32, pool: &PgPool) -> Result<()> {
    match profiles::get_by_uid(uid, pool).await? {
        Some(profile) if !profile.name.is_empty() => Ok(()),
        _ => refresh_row(uid, pool).await,
    }
}

/// Like [`ensure_row`], but also looks up a known name again, as the player may have changed it.
pub async fn refresh_row(uid: i32, pool: &PgPool) -> Result<()> {
    save_name(uid, None, pool).await?;
    let pool = pool.clone();
    super::spawn_lookup(uid, async move {
        save_name(uid, nickname(uid, Priority::User).await, &pool).await
    });
    Ok(())
}

/// Creates or updates the row. Without a new name, a known one is kept.
async fn save_name(uid: i32, name: Option<String>, pool: &PgPool) -> Result<()> {
    let name = name.unwrap_or_default();
    profiles::set(&DbProfile { uid, name }, pool).await
}

/// Looks up a missing name in the background, for the next visit.
pub fn spawn_name_lookup(uid: i32, pool: PgPool) {
    super::spawn_visit_lookup(uid, async move {
        save_name(uid, nickname(uid, Priority::Background).await, &pool).await
    });
}

async fn nickname(uid: i32, priority: Priority) -> Option<String> {
    match enka::fetch(Game::Gi, uid, Detail::Summary, priority).await {
        Ok(data) => parse_nickname(&data),
        Err(e) => {
            info!(uid, "genshin name lookup failed: {e}");
            None
        }
    }
}

/// When the game hides a profile, Enka fills in a placeholder player that must not be saved.
fn parse_nickname(data: &Value) -> Option<String> {
    if data["profileUnavailable"] == true {
        return None;
    }
    data["playerInfo"]["nickname"].as_str().map(str::to_string)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::parse_nickname;

    #[test]
    fn placeholder_names_are_ignored() {
        let hidden = json!({"playerInfo": {"nickname": "???"}, "profileUnavailable": true});
        assert_eq!(parse_nickname(&hidden), None);
    }
}
