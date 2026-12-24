//! Profile responses combining showcase data, achievement ranking, and pull collections.

use actix_session::Session;
use actix_web::{routes, web, HttpResponse, Responder};
use serde::Serialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use strum::IntoEnumIterator;
use utoipa::OpenApi;

use crate::{
    api::{pages::PlayerPath, private, ApiResult, LanguageParams, Region},
    database::{self, collections::Items},
    enka::Game,
    profiles, Language,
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
    /// Missing for players without an achievement score, like all of ZZZ.
    #[serde(flatten)]
    ranks: Option<Ranks>,
    region: Region,
    updated_at: Value,
    /// Named after the source that defined the format; the data usually comes from Enka.
    mihomo: Value,
    collection: Value,
}

#[derive(Serialize)]
struct Ranks {
    rank_global: i64,
    rank_regional: i64,
    top_global: f64,
    top_regional: f64,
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
    params(("uid" = i32, Path), LanguageParams),
    security(("api_key" = [])),
    responses(
        (status = 200, description = "Profile"),
    )
)]
#[routes]
#[get("/api/pages/profiles/{uid}", guard = "private")]
#[get("/api/pages/{game:gi|zzz}/profiles/{uid}", guard = "private")]
/// Returns the profile of a game’s player after enforcing private-UID ownership.
/// Without showcase data only the collection is filled in; without pulls either, the response is
/// a 500.
///
/// Other games: `/api/pages/{gi|zzz}/profiles/{uid}`.
async fn get_profile(
    session: Session,
    path: web::Path<PlayerPath>,
    params: web::Query<LanguageParams>,
    pool: web::Data<PgPool>,
) -> ApiResult<impl Responder> {
    let PlayerPath { game, uid } = *path;

    if is_forbidden(&session, game, uid, &pool).await? {
        return Ok(HttpResponse::Forbidden().finish());
    }

    let Some(profile) = get_profile_json(game, false, uid, params.lang, &pool).await? else {
        return Ok(HttpResponse::InternalServerError().body("failed fetching profile data"));
    };

    Ok(HttpResponse::Ok().json(profile))
}

#[utoipa::path(
    tag = "pages",
    put,
    path = "/api/pages/profiles/{uid}",
    params(("uid" = i32, Path), LanguageParams),
    security(("api_key" = [])),
    responses(
        (status = 200, description = "Profile"),
    )
)]
#[routes]
#[put("/api/pages/profiles/{uid}", guard = "private")]
#[put("/api/pages/{game:gi|zzz}/profiles/{uid}", guard = "private")]
/// Refreshes profile data after the route’s API-key and privacy checks.
/// Missing profile data uses the existing 500 response.
///
/// Other games: `/api/pages/{gi|zzz}/profiles/{uid}`.
async fn update_profile(
    session: Session,
    path: web::Path<PlayerPath>,
    params: web::Query<LanguageParams>,
    pool: web::Data<PgPool>,
) -> ApiResult<impl Responder> {
    let PlayerPath { game, uid } = *path;

    if is_forbidden(&session, game, uid, &pool).await? {
        return Ok(HttpResponse::Forbidden().finish());
    }

    let Some(profile) = get_profile_json(game, true, uid, params.lang, &pool).await? else {
        return Ok(HttpResponse::InternalServerError().body("failed fetching profile data"));
    };

    Ok(HttpResponse::Ok().json(profile))
}

async fn is_forbidden(session: &Session, game: Game, uid: i32, pool: &PgPool) -> ApiResult<bool> {
    macro_rules! connections {
        ($($table:ident)::+) => {
            database::$($table)::+::get_by_uid(uid, pool)
                .await?
                .into_iter()
                .map(|c| (c.username, c.verified, c.private))
                .collect()
        };
    }
    let connections: Vec<(String, bool, bool)> = match game {
        Game::Hsr => connections!(connections),
        Game::Gi => connections!(gi::connections),
        Game::Zzz => connections!(zzz::connections),
    };
    if !connections.iter().any(|(_, _, private)| *private) {
        return Ok(false);
    }
    let user = session.get::<String>("username").ok().flatten();
    Ok(!connections
        .iter()
        .any(|(username, verified, _)| *verified && user.as_ref() == Some(username)))
}

/// Combines showcase data and achievement ranks with counts from every pool of the game.
/// The update flag forces the upstream refresh path; otherwise the profile
/// cache policy applies. A missing profile is replaced by [`unknown_player`] if there are
/// pulls to show, except for updates, which have to report the failure by returning None.
/// Propagates upstream/database errors. Collection totals include collab pulls.
async fn get_profile_json(
    game: Game,
    update: bool,
    uid: i32,
    lang: Language,
    pool: &PgPool,
) -> ApiResult<Option<Profile>> {
    let mihomo = profiles::get(game, uid, lang, update, pool).await?;
    if mihomo.is_none() && update {
        return Ok(None);
    }
    let collection = collection(game, uid, lang, pool).await?;
    let mihomo = match mihomo {
        Some(mihomo) => mihomo,
        None if collection["total"] == 0 => return Ok(None),
        None => unknown_player(game, uid, pool).await?,
    };

    let score = match game {
        Game::Zzz => None,
        _ => database::achievement_scores::get_by_uid(game, uid, pool).await?,
    };
    let mut profile = Profile {
        ranks: None,
        region: profiles::region_for_uid(uid),
        updated_at: mihomo["updated_at"].clone(),
        mihomo,
        collection,
    };
    if let Some(score) = score {
        let region = Some(score.region.as_str());
        let count_global =
            database::achievement_scores::count(game, None, None, pool).await? as f64;
        let count_regional =
            database::achievement_scores::count(game, region, None, pool).await? as f64;
        profile.ranks = Some(Ranks {
            rank_global: score.global_rank,
            rank_regional: score.regional_rank,
            top_global: score.global_rank as f64 / count_global,
            top_regional: score.regional_rank as f64 / count_regional,
        });
        profile.region = score.region.parse()?;
        profile.updated_at = json!(score.updated_at);
    }

    Ok(Some(profile))
}

/// Stands in for a profile that no source returned; `updated_at` is missing.
async fn unknown_player(game: Game, uid: i32, pool: &PgPool) -> ApiResult<Value> {
    let name = match game {
        Game::Hsr => database::mihomo::get_one_by_uid(uid, pool)
            .await?
            .map(|player| player.name),
        Game::Gi => database::gi::profiles::get_by_uid(uid, pool)
            .await?
            .map(|player| player.name),
        Game::Zzz => database::zzz::uids::get_by_uid(uid, pool)
            .await?
            .map(|player| player.name),
    };
    let uid = uid.to_string();
    let name = name.filter(|name| !name.is_empty());
    Ok(json!({
        "player": {
            "nickname": name.as_ref().unwrap_or(&uid),
            "uid": uid,
            "avatar": {},
            "space_info": {},
        },
        "characters": [],
    }))
}

/// The items a player pulled. Weapons and W-Engines take the place of HSR's light cones, and
/// Bangboos come after the W-Engines.
async fn collection(game: Game, uid: i32, lang: Language, pool: &PgPool) -> ApiResult<Value> {
    if game == Game::Hsr {
        return hsr_collection(uid, lang, pool).await;
    }
    let count = |items| database::collections::get_by_uid(game, items, uid, lang, pool);
    let characters = count(Items::Characters).await?;
    let weapons = if game == Game::Gi {
        count(Items::Weapons).await?
    } else {
        let mut items = count(Items::WEngines).await?;
        items.extend(count(Items::Bangboos).await?);
        items
    };
    let total: i64 = characters
        .iter()
        .chain(&weapons)
        .map(|item| item.count)
        .sum();
    Ok(json!({ "total": total, "characters": characters, "light_cones": weapons }))
}

async fn hsr_collection(uid: i32, lang: Language, pool: &PgPool) -> ApiResult<Value> {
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

    Ok(serde_json::to_value(collection)?)
}
