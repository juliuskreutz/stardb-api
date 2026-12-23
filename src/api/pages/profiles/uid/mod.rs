//! HSR profile responses combining showcase data, achievement ranking, and pull collections.

use actix_session::Session;
use actix_web::{get, put, web, HttpResponse, Responder};
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use sqlx::PgPool;
use strum::IntoEnumIterator;
use utoipa::OpenApi;

use crate::{
    api::{private, ApiResult, LanguageParams, Region},
    database,
    profiles::hsr,
    Language,
};

#[derive(OpenApi)]
#[openapi(paths(get_profile, update_profile))]
struct ApiDoc;

/// Returns the OpenAPI fragment for this module’s routes.
pub fn openapi() -> utoipa::openapi::OpenApi {
    ApiDoc::openapi()
}

/// Registers this module’s HTTP routes with the application.
pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(get_profile).service(update_profile);
}

#[derive(Serialize)]
struct Profile {
    rank_global: i64,
    rank_regional: i64,
    top_global: f64,
    top_regional: f64,
    region: Region,
    updated_at: DateTime<Utc>,
    /// Named after the source that defined the format; the data usually comes from Enka.
    mihomo: Value,
    collection: Collection,
}

#[derive(Serialize)]
struct Collection {
    total: i64,
    departure: i64,
    standard: i64,
    special: i64,
    lc: i64,
    characters: Vec<Character>,
    light_cones: Vec<LightCone>,
}

#[derive(Serialize)]
struct Character {
    id: i32,
    rarity: i32,
    name: String,
    path: String,
    element: String,
    path_id: String,
    element_id: String,
    count: i64,
}

#[derive(Serialize)]
struct LightCone {
    id: i32,
    rarity: i32,
    name: String,
    path: String,
    path_id: String,
    count: i64,
}

impl From<database::warps::DbCharacterCount> for Character {
    /// Maps catalog copy counts into the profile collection’s wire fields.
    fn from(db_character: database::warps::DbCharacterCount) -> Self {
        Character {
            id: db_character.id,
            rarity: db_character.rarity,
            name: db_character.name,
            path: db_character.path,
            element: db_character.element,
            path_id: db_character.path_id,
            element_id: db_character.element_id,
            count: db_character.count.unwrap_or_default(),
        }
    }
}

impl From<database::warps::DbLightConeCount> for LightCone {
    /// Maps catalog copy counts into the profile collection’s wire fields.
    fn from(db_light_cone: database::warps::DbLightConeCount) -> Self {
        LightCone {
            id: db_light_cone.id,
            rarity: db_light_cone.rarity,
            name: db_light_cone.name,
            path: db_light_cone.path,
            path_id: db_light_cone.path_id,
            count: db_light_cone.count.unwrap_or_default(),
        }
    }
}

#[utoipa::path(
    tag = "pages",
    get,
    path = "/api/pages/profiles/{uid}",
    params(LanguageParams),
    security(("api_key" = [])),
    responses(
        (status = 200, description = "Profile"),
    )
)]
#[get("/api/pages/profiles/{uid}", guard = "private")]
/// Returns the HSR profile after enforcing private-UID ownership.
/// Missing showcase or achievement-score data uses the existing 500 response.
async fn get_profile(
    session: Session,
    uid: web::Path<i32>,
    language_params: web::Query<LanguageParams>,
    pool: web::Data<PgPool>,
) -> ApiResult<impl Responder> {
    let uid = *uid;

    let mut forbidden = database::connections::get_by_uid(uid, &pool)
        .await?
        .iter()
        .any(|c| c.private);

    if forbidden {
        if let Ok(Some(username)) = session.get::<String>("username") {
            if let Ok(connection) =
                database::connections::get_by_uid_and_username(uid, &username, &pool).await
            {
                forbidden = !connection.verified;
            }
        }
    }

    if forbidden {
        return Ok(HttpResponse::Forbidden().finish());
    }

    let Some(profile) = get_profile_json(false, uid, language_params.lang, &pool).await? else {
        return Ok(HttpResponse::InternalServerError().body("failed fetching profile data"));
    };

    Ok(HttpResponse::Ok().json(profile))
}

#[utoipa::path(
    tag = "pages",
    put,
    path = "/api/pages/profiles/{uid}",
    params(LanguageParams),
    security(("api_key" = [])),
    responses(
        (status = 200, description = "Profile"),
    )
)]
#[put("/api/pages/profiles/{uid}", guard = "private")]
/// Refreshes profile data after the route’s API-key and privacy checks.
/// Missing profile/ranking data uses the existing 500 response.
async fn update_profile(
    session: Session,
    uid: web::Path<i32>,
    language_params: web::Query<LanguageParams>,
    pool: web::Data<PgPool>,
) -> ApiResult<impl Responder> {
    let uid = *uid;

    let mut forbidden = database::connections::get_by_uid(uid, &pool)
        .await?
        .iter()
        .any(|c| c.private);

    if forbidden {
        if let Ok(Some(username)) = session.get::<String>("username") {
            if let Ok(connection) =
                database::connections::get_by_uid_and_username(uid, &username, &pool).await
            {
                forbidden = !connection.verified;
            }
        }
    }

    if forbidden {
        return Ok(HttpResponse::Forbidden().finish());
    }

    let Some(profile) = get_profile_json(true, uid, language_params.lang, &pool).await? else {
        return Ok(HttpResponse::InternalServerError().body("failed fetching profile data"));
    };

    Ok(HttpResponse::Ok().json(profile))
}

/// Combines showcase data and achievement ranks with counts from every HSR pool.
/// The update flag forces the upstream refresh path; otherwise the profile
/// cache policy applies. Returns None if profile or score data is missing, and
/// propagates upstream/database errors. Collection totals include collab pulls.
async fn get_profile_json(
    update: bool,
    uid: i32,
    lang: Language,
    pool: &PgPool,
) -> ApiResult<Option<Profile>> {
    let Some(mihomo) = (if update {
        hsr::refresh(uid, lang, pool).await?
    } else {
        hsr::get(uid, lang, pool).await?
    }) else {
        return Ok(None);
    };

    let Some(score_achievement) = database::achievement_scores::get_by_uid(uid, pool).await? else {
        return Ok(None);
    };

    let rank_global = score_achievement.global_rank;
    let rank_regional = score_achievement.regional_rank;

    let count_global = database::achievement_scores::count(None, None, pool).await?;
    let count_regional =
        database::achievement_scores::count(Some(&score_achievement.region), None, pool).await?;

    let top_global = rank_global as f64 / count_global as f64;
    let top_regional = rank_regional as f64 / count_regional as f64;

    let region = score_achievement.region.parse()?;

    let updated_at = score_achievement.updated_at;

    let character_counts = database::warps::get_characters_count_by_uid(uid, lang, pool).await?;
    let light_cones_counts = database::warps::get_light_cones_count_by_uid(uid, lang, pool).await?;

    // Count every registered pool; the existing per-pool response fields remain explicit.
    let (mut departure, mut standard, mut special, mut lc, mut total) = (0, 0, 0, 0, 0);
    for kind in crate::GachaType::iter() {
        let count = database::warps::get_count_by_uid_by_pool(kind, uid, pool).await?;
        total += count;
        match kind {
            crate::GachaType::Departure => departure = count,
            crate::GachaType::Standard => standard = count,
            crate::GachaType::Special => special = count,
            crate::GachaType::Lc => lc = count,
            crate::GachaType::Collab | crate::GachaType::CollabLc => {}
        }
    }

    let characters = character_counts.into_iter().map(From::from).collect();
    let light_cones = light_cones_counts.into_iter().map(From::from).collect();

    let collection = Collection {
        total,
        departure,
        standard,
        special,
        lc,
        characters,
        light_cones,
    };

    let profile = Profile {
        rank_global,
        rank_regional,
        top_global,
        top_regional,
        updated_at,
        region,
        mihomo,
        collection,
    };

    Ok(Some(profile))
}
