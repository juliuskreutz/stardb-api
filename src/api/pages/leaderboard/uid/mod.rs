use actix_web::{routes, web, HttpResponse, Responder};
use sqlx::PgPool;
use utoipa::OpenApi;

use super::Leaderboard;
use crate::{
    api::{pages::PlayerPath, private, ApiResult},
    database, profiles, Language,
};

#[derive(OpenApi)]
#[openapi(paths(get_leaderboard_entry))]
struct ApiDoc;

/// Returns this module's OpenAPI definition.
pub fn openapi() -> utoipa::openapi::OpenApi {
    ApiDoc::openapi()
}

/// Registers this module's routes and any shared application data.
pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(get_leaderboard_entry);
}

#[utoipa::path(
    tag = "pages",
    get,
    path = "/api/pages/leaderboard/{uid}",
    params(("uid" = i32, Path)),
    security(("api_key" = [])),
    responses(
        (status = 200, description = "Leaderboard"),
    )
)]
#[routes]
#[get("/api/pages/leaderboard/{uid}", guard = "private")]
#[get("/api/pages/{game:gi}/leaderboard/{uid}", guard = "private")]
/// Returns one UID's score with regional totals, looking the player up when there is none yet.
/// An invalid UID returns 400 and an absent score returns 404; profile fetches may
/// update the cache and database before the leaderboard is read.
///
/// Genshin: `/api/pages/gi/leaderboard/{uid}`.
async fn get_leaderboard_entry(
    path: web::Path<PlayerPath>,
    pool: web::Data<PgPool>,
) -> ApiResult<impl Responder> {
    let PlayerPath { game, uid } = *path;

    if uid < 100_000_000 {
        return Ok(HttpResponse::BadRequest().finish());
    }

    let mut score = database::achievement_scores::get_by_uid(game, uid, &pool).await?;
    if score.is_none() {
        profiles::get(game, uid, Language::En, true, &pool).await?;
        score = database::achievement_scores::get_by_uid(game, uid, &pool).await?;
    }
    let Some(score) = score else {
        return Ok(HttpResponse::NotFound().finish());
    };
    let score = score.into();

    let counts = database::achievement_scores::leaderboard_counts(game, None, None, &pool).await?;
    let count = counts.total();
    let database::achievement_scores::LeaderboardCounts {
        count_na,
        count_eu,
        count_asia,
        count_cn,
        ..
    } = counts;
    let count_query = 1;

    let scores = vec![score];

    let leaderboard = Leaderboard {
        count,
        count_na,
        count_eu,
        count_asia,
        count_cn,
        count_query,
        scores,
    };

    Ok(HttpResponse::Ok().json(leaderboard))
}
