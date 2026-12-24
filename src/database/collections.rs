//! Copies of each item a player pulled in Genshin or ZZZ. HSR has its own queries, which return
//! more about each item, in [`super::warps`].

use anyhow::Result;
use sqlx::{AssertSqlSafe, PgPool};
use strum::IntoEnumIterator;

use crate::{enka::Game, GiGachaType, Language, ZzzGachaType};

#[derive(serde::Serialize, sqlx::FromRow)]
pub struct DbItemCount {
    pub id: i32,
    pub rarity: i32,
    pub name: String,
    pub count: i64,
}

/// The kinds of items a game has pulls for; names the column with their ids and their catalog.
#[derive(Clone, Copy, strum::Display)]
#[strum(serialize_all = "snake_case")]
pub enum Items {
    Characters,
    Weapons,
    WEngines,
    Bangboos,
}

pub async fn get_by_uid(
    game: Game,
    items: Items,
    uid: i32,
    language: Language,
    pool: &PgPool,
) -> Result<Vec<DbItemCount>> {
    let prefix = game.folder();
    let tables: Vec<String> = match (game, items) {
        (Game::Gi, _) => GiGachaType::iter()
            .map(|kind| format!("gi_wishes_{kind}"))
            .collect(),
        (_, Items::Bangboos) => vec!["zzz_signals_bangboo".to_string()],
        // Bangboo pulls are never agents.
        _ => ZzzGachaType::iter()
            .filter(|kind| *kind != ZzzGachaType::Bangboo)
            .map(|kind| format!("zzz_signals_{kind}"))
            .collect(),
    };
    let pulls: Vec<String> = tables
        .iter()
        .map(|table| format!("SELECT unnest({items}) AS id FROM {table} WHERE uid = $1"))
        .collect();

    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "SELECT id, rarity, name, count
         FROM (SELECT id, COUNT(*) AS count FROM ({}) pulls GROUP BY id) copies
             JOIN {prefix}_{items} USING (id)
             JOIN {prefix}_{items}_text USING (id)
         WHERE language = $2
         ORDER BY rarity DESC, id DESC",
        pulls.join(" UNION ALL ")
    )))
    .bind(uid)
    .bind(language.to_string())
    .fetch_all(pool)
    .await?)
}
