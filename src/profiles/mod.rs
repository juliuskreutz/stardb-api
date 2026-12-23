//! Player profiles built from upstream showcase data, one module per game.
//! Fetching and raw caching are shared in [`crate::enka`]; each game owns its own
//! interpretation, database rows and response format.

pub mod gi;
pub mod hsr;

use std::sync::LazyLock;

use chrono::{DateTime, Utc};
use regex::Regex;

/// Removes the rich-text tags players can put in names and signatures.
pub fn strip_tags(text: &str) -> String {
    static TAGS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").unwrap());
    TAGS.replace_all(text, "").into_owned()
}

/// Leaderboard ties go to whoever reached the count first, so the previous timestamp is
/// kept until the count changes.
pub fn score_timestamp(
    previous: Option<(i32, DateTime<Utc>)>,
    achievement_count: i32,
    now: DateTime<Utc>,
) -> DateTime<Utc> {
    match previous {
        Some((count, timestamp)) if count == achievement_count => timestamp,
        _ => now,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_removed() {
        assert_eq!(strip_tags("<color=#fff>Trip</color> 1 < 2"), "Trip 1 < 2");
    }

    #[test]
    fn timestamp_changes_only_with_the_count() {
        let old = DateTime::UNIX_EPOCH;
        let now = Utc::now();
        assert_eq!(score_timestamp(Some((5, old)), 5, now), old);
        assert_eq!(score_timestamp(Some((5, old)), 6, now), now);
        assert_eq!(score_timestamp(None, 5, now), now);
    }
}
