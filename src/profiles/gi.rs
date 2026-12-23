//! Genshin Impact player lookups. Showcase profiles will live here as well.

use serde_json::Value;

use crate::enka::{self, Detail, Game, Priority};

/// Looks up a player's name, or None when Enka cannot tell right now.
pub async fn nickname(uid: i32) -> Option<String> {
    match enka::fetch(Game::Gi, uid, Detail::Summary, Priority::User).await {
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
        let player = json!({"playerInfo": {"nickname": "Lumine"}});
        assert_eq!(parse_nickname(&player).as_deref(), Some("Lumine"));
        let hidden = json!({"playerInfo": {"nickname": "???"}, "profileUnavailable": true});
        assert_eq!(parse_nickname(&hidden), None);
        assert_eq!(parse_nickname(&json!({})), None);
    }
}
