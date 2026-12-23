//! Keep the in-memory achievement ranks fresh.

use std::time::Duration;

use anyhow::Result;
use sqlx::PgPool;

use crate::database::achievement_scores::refresh_ranks;

/// Load the ranks before returning, so requests always find them, then refresh them every minute.
pub async fn spawn(pool: PgPool) -> Result<()> {
    refresh_ranks(&pool).await?;
    super::spawn_periodic(
        "Achievement ranks",
        Duration::from_secs(60),
        Duration::from_secs(10),
        move || {
            let pool = pool.clone();
            async move { refresh_ranks(&pool).await }
        },
    );
    Ok(())
}
