use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use sqlx::PgPool;

pub struct DbMihomo {
    pub uid: i32,
    pub region: String,
    pub name: String,
    pub level: i32,
    pub signature: String,
    pub avatar_icon: String,
    pub achievement_count: i32,
    pub updated_at: DateTime<Utc>,
}

pub async fn set(mihomo: &DbMihomo, pool: &PgPool) -> Result<DbMihomo> {
    sqlx::query_file!(
        "sql/mihomo/set.sql",
        mihomo.uid,
        mihomo.region,
        mihomo.name,
        mihomo.level,
        mihomo.signature,
        mihomo.avatar_icon,
        mihomo.achievement_count,
        mihomo.updated_at,
    )
    .execute(pool)
    .await?;

    get_one_by_uid(mihomo.uid, pool)
        .await?
        .ok_or_else(|| anyhow!("mihomo unavailable after set"))
}

pub async fn get_one_by_uid(uid: i32, pool: &PgPool) -> Result<Option<DbMihomo>> {
    Ok(
        sqlx::query_file_as!(DbMihomo, "sql/mihomo/get_one_by_uid.sql", uid)
            .fetch_optional(pool)
            .await?,
    )
}

/// Adds a row for a player nobody has looked up yet; an existing row is left alone.
pub async fn create_empty(uid: i32, region: &str, pool: &PgPool) -> Result<()> {
    sqlx::query_file!("sql/mihomo/create_empty.sql", uid, region)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn get_all_uids(pool: &PgPool) -> Result<Vec<i32>> {
    Ok(sqlx::query_file!("sql/mihomo/get_all_uids.sql")
        .fetch_all(pool)
        .await?
        .iter()
        .map(|r| r.uid)
        .collect())
}
