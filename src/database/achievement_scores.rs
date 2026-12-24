//! Achievement ranks come from an in-memory list, as ranking every player per request is slow.
//! HSR and Genshin each have their own; ZZZ profiles do not tell the number of achievements.

use std::{
    cmp::Reverse,
    collections::HashMap,
    sync::{Arc, LazyLock, RwLock},
};

use anyhow::Result;
use chrono::{DateTime, Utc};
use sqlx::{AssertSqlSafe, PgPool};

use crate::enka::Game;

#[derive(Default, sqlx::FromRow)]
pub struct DbScoreAchievement {
    pub global_rank: i64,
    pub regional_rank: i64,
    pub uid: i32,
    pub region: String,
    pub name: String,
    pub level: i32,
    pub signature: String,
    pub avatar_icon: String,
    pub achievement_count: i32,
    pub timestamp: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub struct DbScoreAchievementWrite {
    pub uid: i32,
    pub timestamp: DateTime<Utc>,
}

static RANKS: LazyLock<RwLock<HashMap<Game, Arc<Ranks>>>> = LazyLock::new(Default::default);

/// The tables holding a game's ranked players. Both games have the same columns.
fn players(game: Game) -> Result<&'static str> {
    match game {
        Game::Hsr => Ok("scores_achievement NATURAL JOIN mihomo"),
        Game::Gi => Ok("gi_scores_achievement NATURAL JOIN gi_profiles"),
        Game::Zzz => anyhow::bail!("ZZZ has no achievement leaderboard"),
    }
}

/// Sorts best first: most achievements, then whoever got there first.
type RankKey = (Reverse<i32>, DateTime<Utc>);

/// Every scored player, best first.
#[derive(Default)]
struct Ranks {
    global: Vec<(RankKey, i32)>,
    regional: HashMap<String, Vec<(RankKey, i32)>>,
}

impl Ranks {
    async fn load(game: Game, pool: &PgPool) -> Result<Self> {
        let rows: Vec<(i32, String, i32, DateTime<Utc>)> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT uid, region, achievement_count, timestamp
             FROM {}
             ORDER BY achievement_count DESC, timestamp, uid",
            players(game)?
        )))
        .fetch_all(pool)
        .await?;
        let mut ranks = Self::default();
        for (uid, region, achievement_count, timestamp) in rows {
            let entry = ((Reverse(achievement_count), timestamp), uid);
            ranks.global.push(entry);
            ranks.regional.entry(region).or_default().push(entry);
        }
        Ok(ranks)
    }

    fn list(&self, region: Option<&str>) -> &[(RankKey, i32)] {
        match region {
            Some(region) => self.regional.get(region).map_or(&[], Vec::as_slice),
            None => &self.global,
        }
    }

    /// One more than the number of players strictly ahead, so ties share a rank.
    fn rank(&self, region: Option<&str>, key: RankKey) -> i64 {
        self.list(region).partition_point(|(other, _)| *other < key) as i64 + 1
    }
}

/// Replace the in-memory ranks; on failure the previous ones stay in use.
pub async fn refresh_ranks(pool: &PgPool) -> Result<()> {
    for game in [Game::Hsr, Game::Gi] {
        let ranks = Arc::new(Ranks::load(game, pool).await?);
        RANKS.write().unwrap().insert(game, ranks);
    }
    Ok(())
}

async fn ranks(game: Game, pool: &PgPool) -> Result<Arc<Ranks>> {
    let loaded = RANKS.read().unwrap().get(&game).cloned();
    match loaded {
        Some(ranks) => Ok(ranks),
        // Only in tests: the server loads the ranks before it accepts requests.
        None => Ok(Arc::new(Ranks::load(game, pool).await?)),
    }
}

/// Upsert the score timestamp without running a ranked read; profile fields remain in mihomo.
pub async fn set(score: &DbScoreAchievementWrite, pool: &PgPool) -> Result<()> {
    sqlx::query!("INSERT INTO scores_achievement(uid, timestamp) VALUES ($1, $2) ON CONFLICT (uid) DO UPDATE SET timestamp = EXCLUDED.timestamp", score.uid, score.timestamp)
        .execute(pool).await?;
    Ok(())
}

/// Select refresh candidates without computing display ranks or loading profile fields.
/// UID breaks exact score/timestamp ties deterministically for maintenance pagination;
/// public ranks still treat those rows as peers. Concurrent edits can still shift offsets.
pub async fn get_refresh_uids(
    game: Game,
    limit: i64,
    offset: i64,
    pool: &PgPool,
) -> Result<Vec<i32>> {
    Ok(sqlx::query_scalar::<_, i32>(AssertSqlSafe(format!(
        "SELECT uid FROM {}
         ORDER BY achievement_count DESC, timestamp ASC, uid ASC
         LIMIT $1 OFFSET $2",
        players(game)?
    )))
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?)
}

/// List players by rank, or by name similarity when searching. Players and their order can be a
/// minute old, their data is current.
pub async fn get(
    game: Game,
    region: Option<&str>,
    query: Option<&str>,
    limit: Option<i64>,
    offset: Option<i64>,
    pool: &PgPool,
) -> Result<Vec<DbScoreAchievement>> {
    let ranks = ranks(game, pool).await?;
    let uids = if let Some(query) = query {
        sqlx::query_scalar(AssertSqlSafe(format!(
            "
            SELECT
                uid
            FROM
                {}
            WHERE
                ($1::TEXT IS NULL OR region = $1)
            AND
                LOWER(name) LIKE '%' || LOWER($2) || '%'
            ORDER BY
                LEVENSHTEIN(name, $2), achievement_count DESC, timestamp, uid
            LIMIT
                $3
            OFFSET
                $4
            ",
            players(game)?
        )))
        .bind(region)
        .bind(query)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await?
    } else {
        ranks
            .list(region)
            .iter()
            .skip(offset.unwrap_or(0).try_into()?)
            .take(limit.map_or(Ok(usize::MAX), usize::try_from)?)
            .map(|(_, uid)| *uid)
            .collect()
    };
    get_by_uids(game, &uids, &ranks, pool).await
}

/// Read players in the order of `uids`, ranking their current scores.
async fn get_by_uids(
    game: Game,
    uids: &[i32],
    ranks: &Ranks,
    pool: &PgPool,
) -> Result<Vec<DbScoreAchievement>> {
    let mut scores: Vec<DbScoreAchievement> = sqlx::query_as(AssertSqlSafe(format!(
        "
        SELECT
            0::INT8 AS global_rank, 0::INT8 AS regional_rank, uid, region, name, level, signature, avatar_icon, achievement_count, timestamp, updated_at
        FROM
            UNNEST($1::INT4[]) WITH ORDINALITY AS wanted(uid, position)
        NATURAL JOIN
            {}
        ORDER BY
            position
        ",
        players(game)?
    )))
    .bind(uids)
    .fetch_all(pool)
    .await?;
    for score in &mut scores {
        let key = (Reverse(score.achievement_count), score.timestamp);
        score.global_rank = ranks.rank(None, key);
        score.regional_rank = ranks.rank(Some(&score.region), key);
    }
    Ok(scores)
}

/// Counts of ranked players, the same population [`get`] lists. Profiles without an achievement
/// score are left out, as they would add empty pages at the end of the leaderboard.
#[derive(sqlx::FromRow, Debug)]
pub struct LeaderboardCounts {
    pub count_na: i64,
    pub count_eu: i64,
    pub count_asia: i64,
    pub count_cn: i64,
    pub count_query: i64,
}

impl LeaderboardCounts {
    /// The public total includes only the four supported regions, as before.
    pub fn total(&self) -> i64 {
        self.count_na + self.count_eu + self.count_asia + self.count_cn
    }
}

/// Aggregate regional and filtered counts in one scan and database round trip.
/// Keep the existing LIKE behavior, including caller-supplied percent/underscore wildcards.
pub async fn leaderboard_counts(
    game: Game,
    region: Option<&str>,
    query: Option<&str>,
    pool: &PgPool,
) -> Result<LeaderboardCounts> {
    Ok(sqlx::query_as::<_, LeaderboardCounts>(AssertSqlSafe(format!(
        "SELECT COUNT(*) FILTER (WHERE region = 'na') AS count_na,
                COUNT(*) FILTER (WHERE region = 'eu') AS count_eu,
                COUNT(*) FILTER (WHERE region = 'asia') AS count_asia,
                COUNT(*) FILTER (WHERE region = 'cn') AS count_cn,
                COUNT(*) FILTER (WHERE ($1::text IS NULL OR region = $1)
                    AND ($2::text IS NULL OR LOWER(name) LIKE '%' || LOWER($2) || '%')) AS count_query
         FROM {}",
        players(game)?
    )))
    .bind(region)
    .bind(query)
    .fetch_one(pool)
    .await?)
}

/// Count ranked players matching the region/name filters used by score pagination.
pub async fn count(
    game: Game,
    region: Option<&str>,
    query: Option<&str>,
    pool: &PgPool,
) -> Result<i64> {
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT COUNT(*) FROM {} WHERE ($1::TEXT IS NULL OR region = $1) AND ($2::TEXT IS NULL OR LOWER(name) LIKE '%' || LOWER($2) || '%')",
        players(game)?
    )))
    .bind(region)
    .bind(query)
    .fetch_one(pool)
    .await?)
}

/// Read one UID with its current ranks; return None when absent.
pub async fn get_by_uid(game: Game, uid: i32, pool: &PgPool) -> Result<Option<DbScoreAchievement>> {
    let ranks = ranks(game, pool).await?;
    Ok(get_by_uids(game, &[uid], &ranks, pool).await?.pop())
}

#[derive(Default)]
pub struct DbScoreAchievementTimestamp {
    pub achievement_count: i32,
    pub timestamp: DateTime<Utc>,
}

/// Read the stored achievement count and tie-breaking timestamp; an absent joined row is an error.
pub async fn get_timestamp_by_uid(
    uid: i32,
    pool: &PgPool,
) -> Result<Option<DbScoreAchievementTimestamp>> {
    Ok(sqlx::query_as!(
        DbScoreAchievementTimestamp,
        "
        SELECT
            achievement_count,
            timestamp
        FROM
            scores_achievement
        NATURAL JOIN
            mihomo
        WHERE
            uid = $1
        ",
        uid,
    )
    .fetch_optional(pool)
    .await?)
}

#[cfg(test)]
mod refresh_tests {
    use super::*;

    #[sqlx::test]
    async fn sql_performance_refresh_pages_match_rank_order(pool: PgPool) {
        // Mix regions and leave every tenth profile without a score.
        sqlx::query("INSERT INTO mihomo(uid, region, name, level, signature, avatar_icon, achievement_count)
            SELECT i, CASE WHEN i % 2 = 0 THEN 'na' ELSE 'eu' END, 'seed', 1, '', '', 10000-i
            FROM generate_series(1, 1000) i").execute(&pool).await.unwrap();
        sqlx::query(
            "INSERT INTO scores_achievement(uid, timestamp)
            SELECT uid, '2026-01-01'::timestamptz FROM mihomo WHERE uid % 10 != 0",
        )
        .execute(&pool)
        .await
        .unwrap();
        for offset in [0, 100, 800, 900, 1100] {
            let old: Vec<_> = get(Game::Hsr, None, None, Some(100), Some(offset), &pool)
                .await
                .unwrap()
                .into_iter()
                .map(|s| s.uid)
                .collect();
            assert_eq!(
                get_refresh_uids(Game::Hsr, 100, offset, &pool)
                    .await
                    .unwrap(),
                old
            );
        }
        // Exact peers now have a defined UID order for refresh only.
        sqlx::query("UPDATE mihomo SET achievement_count = 20000 WHERE uid IN (1, 2, 3, 4)")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("UPDATE scores_achievement SET timestamp = '2026-01-02' WHERE uid = 4")
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(
            get_refresh_uids(Game::Hsr, 2, 0, &pool).await.unwrap(),
            vec![1, 2]
        );
        assert_eq!(
            get_refresh_uids(Game::Hsr, 1, 2, &pool).await.unwrap(),
            vec![3]
        );
        // 1 to 3 tie, 4 has the same count but later, 5 has fewer. Odd UIDs are eu, even ones na.
        for (uid, ranks) in [
            (1, (1, 1)),
            (2, (1, 1)),
            (3, (1, 1)),
            (4, (4, 2)),
            (5, (5, 3)),
        ] {
            let score = get_by_uid(Game::Hsr, uid, &pool).await.unwrap().unwrap();
            assert_eq!((score.global_rank, score.regional_rank), ranks);
        }
    }
}

#[cfg(test)]
mod count_tests {
    use super::*;

    #[sqlx::test]
    async fn sql_performance_combined_counts_preserve_filters_and_population(pool: PgPool) {
        let empty = leaderboard_counts(Game::Hsr, None, None, &pool)
            .await
            .unwrap();
        assert_eq!((empty.total(), empty.count_query), (0, 0));
        sqlx::query("INSERT INTO mihomo(uid, region, name, level, signature, avatar_icon, achievement_count)
            SELECT i, (ARRAY['na','eu','asia','cn','unknown'])[1 + i % 5],
                   CASE WHEN i % 2 = 0 THEN 'Seed_Name' ELSE 'Another' END, 1, '', '', 50
            FROM generate_series(1, 1000) i").execute(&pool).await.unwrap();
        // Profiles alone are not ranked, so they must not be counted.
        let unscored = leaderboard_counts(Game::Hsr, None, None, &pool)
            .await
            .unwrap();
        assert_eq!((unscored.total(), unscored.count_query), (0, 0));
        // Leave the last 100 profiles, 20 per region, without a score.
        sqlx::query(
            "INSERT INTO scores_achievement(uid, timestamp)
            SELECT uid, '2026-01-01'::timestamptz FROM mihomo WHERE uid <= 900",
        )
        .execute(&pool)
        .await
        .unwrap();
        for region in [None, Some("na"), Some("unknown"), Some("")] {
            for query in [
                None,
                Some(""),
                Some("sEeD"),
                Some("%"),
                Some("_"),
                Some("missing"),
            ] {
                let counts = leaderboard_counts(Game::Hsr, region, query, &pool)
                    .await
                    .unwrap();
                assert_eq!(
                    counts.count_query,
                    count(Game::Hsr, region, query, &pool).await.unwrap()
                );
                let listed = get(Game::Hsr, region, query, None, None, &pool)
                    .await
                    .unwrap();
                assert_eq!(counts.count_query, listed.len() as i64);
                for (region, actual) in [
                    ("na", counts.count_na),
                    ("eu", counts.count_eu),
                    ("asia", counts.count_asia),
                    ("cn", counts.count_cn),
                ] {
                    assert_eq!(
                        actual,
                        count(Game::Hsr, Some(region), None, &pool).await.unwrap()
                    );
                }
                assert_eq!(counts.total(), 720); // Unknown regions are excluded from the public total.
            }
        }
        assert_eq!(
            leaderboard_counts(Game::Hsr, None, None, &pool)
                .await
                .unwrap()
                .count_query,
            900
        );
    }
}
