//! Refresh leaderboard profiles with independent population passes and bounded per-UID retries.
//!
//! Only Enka is asked: the leaderboard needs just the player summary, and Mihomo's limited
//! capacity is kept for profile pages. Players Enka cannot return keep their stored row.

use std::time::Instant;

use actix_web::rt;
use anyhow::Result;
use sqlx::PgPool;

use crate::{database, profiles::hsr};

/// Start independent top-100 and remaining-population refresh loops with delayed retries.
pub async fn spawn(pool: PgPool) {
    let top_pool = pool.clone();
    super::spawn_periodic(
        "Scores top 100",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_secs(30),
        move || update_top_100(top_pool.clone()),
    );
    super::spawn_periodic(
        "Scores lower 100",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_secs(30),
        move || update_lower_100(pool.clone()),
    );
}

/// Fetch the current top 100 UIDs and attempt each profile/score refresh.
async fn update_top_100(pool: PgPool) -> Result<()> {
    let uids = database::achievement_scores::get_refresh_uids(100, 0, &pool).await?;

    update_scores(uids, &pool).await;

    Ok(())
}

/// Walk score pages below the top 100 until a page is empty, refreshing each UID.
async fn update_lower_100(pool: PgPool) -> Result<()> {
    for i in 0.. {
        let start = Instant::now();

        let offset = (i + 1) * 100;

        let uids = database::achievement_scores::get_refresh_uids(100, offset, &pool).await?;

        if uids.is_empty() {
            break;
        }

        update_scores(uids, &pool).await;

        info!(
            "Scores lower 100 offset {offset} update succeeded in {}s",
            start.elapsed().as_secs_f64()
        );
    }

    Ok(())
}

/// A persistent failure exhausts this finite schedule, allowing the next UID to run.
/// Failed UIDs remain eligible on the next outer pass. The first delay also paces
/// successful UIDs.
fn retry_delays() -> impl Iterator<Item = std::time::Duration> {
    [5, 10, 20].into_iter().map(std::time::Duration::from_secs)
}

/// Pace each UID through the finite retry schedule and continue after persistent failures.
/// Rate-limit cooldowns are waited out inside the refresh, so they do not skip UIDs.
async fn update_scores(uids: Vec<i32>, pool: &PgPool) {
    for uid in uids {
        for (attempt, delay) in retry_delays().enumerate() {
            rt::time::sleep(delay).await;
            match hsr::refresh_summary(uid, pool).await {
                Ok(()) => break,
                Err(e) => warn!("Score uid {uid} attempt {} failed: {e:#}", attempt + 1),
            }
        }
    }
}

#[cfg(test)]
mod retry_tests {
    #[test]
    fn retry_policy_is_finite_with_increasing_backoff() {
        let mut schedule = super::retry_delays();
        assert_eq!(
            schedule
                .by_ref()
                .map(|delay| delay.as_secs())
                .collect::<Vec<_>>(),
            vec![5, 10, 20]
        );
        assert!(schedule.next().is_none());
    }
}
