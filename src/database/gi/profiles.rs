use sqlx::PgPool;

pub struct DbProfile {
    pub uid: i32,
    pub name: String,
}

/// Creates the row or updates its name. An empty name never replaces a known one.
pub async fn set(profile: &DbProfile, pool: &PgPool) -> anyhow::Result<()> {
    sqlx::query_file!("sql/gi/profiles/set.sql", profile.uid, profile.name)
        .execute(pool)
        .await?;

    Ok(())
}

pub async fn get_by_uid(uid: i32, pool: &PgPool) -> anyhow::Result<Option<DbProfile>> {
    Ok(
        sqlx::query_file_as!(DbProfile, "sql/gi/profiles/get_by_uid.sql", uid)
            .fetch_optional(pool)
            .await?,
    )
}

pub struct DbScore {
    pub uid: i32,
    pub region: String,
    pub level: i32,
    pub signature: String,
    /// Empty when the game data does not know it; the stored icon is then kept.
    pub avatar_icon: String,
    pub achievement_count: i32,
}

/// Saves a player's current score. The row in `gi_profiles` has to exist.
/// Leaderboard ties go to whoever reached the count first, so `timestamp` only moves with it.
pub async fn set_score(score: &DbScore, pool: &PgPool) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT INTO gi_scores_achievement AS old (uid, region, level, signature, avatar_icon, achievement_count, timestamp, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, now(), now())
        ON CONFLICT (uid)
            DO UPDATE SET
                region = EXCLUDED.region, level = EXCLUDED.level, signature = EXCLUDED.signature,
                avatar_icon = COALESCE(NULLIF (EXCLUDED.avatar_icon, ''), old.avatar_icon),
                achievement_count = EXCLUDED.achievement_count,
                timestamp = CASE WHEN old.achievement_count = EXCLUDED.achievement_count THEN old.timestamp ELSE EXCLUDED.timestamp END,
                updated_at = EXCLUDED.updated_at",
    )
    .bind(score.uid)
    .bind(&score.region)
    .bind(score.level)
    .bind(&score.signature)
    .bind(&score.avatar_icon)
    .bind(score.achievement_count)
    .execute(pool)
    .await?;

    Ok(())
}
