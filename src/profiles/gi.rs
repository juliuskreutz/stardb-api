//! Genshin Impact profiles and player lookups. Enka already sends final stats for this game.

use anyhow::Result;
use indexmap::IndexMap;
use serde_json::{json, Value};
use sqlx::PgPool;

use super::{attribute, element_icon, game_data::GameData, image, item_image, list, strip_tags};
use crate::{
    database::gi::profiles::{self, DbProfile, DbScore},
    enka::{self, Detail, EnkaError, Game, Priority},
    Language,
};

/// Creates the row that wishes and connections reference, and looks up the name and score in the
/// background.
pub async fn refresh_row(uid: i32, pool: &PgPool) -> Result<()> {
    save_name(uid, None, pool).await?;
    let pool = pool.clone();
    super::spawn_lookup(uid, async move {
        refresh_summary(uid, Priority::User, &pool).await
    });
    Ok(())
}

/// Creates or updates the row. Without a new name, a known one is kept.
async fn save_name(uid: i32, name: Option<String>, pool: &PgPool) -> Result<()> {
    let name = name.unwrap_or_default();
    profiles::set(&DbProfile { uid, name }, pool).await
}

/// Looks up a missing name in the background, for the next visit.
pub fn spawn_name_lookup(uid: i32, pool: PgPool) {
    super::spawn_visit_lookup(uid, async move {
        refresh_summary(uid, Priority::Background, &pool).await
    });
}

pub async fn refresh_summary(uid: i32, priority: Priority, pool: &PgPool) -> Result<()> {
    match enka::fetch(Game::Gi, uid, Detail::Summary, priority).await {
        Ok(data) => store(uid, &data, pool).await,
        Err(EnkaError::NotFound) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

pub async fn store(uid: i32, data: &Value, pool: &PgPool) -> Result<()> {
    let Some(name) = parse_nickname(data) else {
        return Ok(());
    };
    save_name(uid, Some(name), pool).await?;

    let info = &data["playerInfo"];
    let Some(achievement_count) = info["finishAchievementNum"].as_i64() else {
        return Ok(());
    };
    let avatar_icon = match super::game_data::load(Game::Gi, Language::En).await {
        Ok(game) => avatar_icon(info, &game),
        Err(_) => None,
    };
    let score = DbScore {
        uid,
        region: super::region_for_uid(uid).to_string(),
        level: info["level"].as_i64().unwrap_or_default().try_into()?,
        signature: strip_tags(info["signature"].as_str().unwrap_or_default()),
        avatar_icon: avatar_icon.unwrap_or_default(),
        achievement_count: achievement_count.try_into()?,
    };
    profiles::set_score(&score, pool).await
}

/// When the game hides a profile, Enka fills in a placeholder player that must not be saved.
fn parse_nickname(data: &Value) -> Option<String> {
    if data["profileUnavailable"] == true {
        return None;
    }
    data["playerInfo"]["nickname"].as_str().map(str::to_string)
}

/// Property, field, whether it is a percentage, and the key of the total in `fightPropMap`.
const STATS: [(&str, &str, bool, &str); 16] = [
    ("FIGHT_PROP_HP", "hp", false, "2000"),
    ("FIGHT_PROP_ATTACK", "atk", false, "2001"),
    ("FIGHT_PROP_DEFENSE", "def", false, "2002"),
    (
        "FIGHT_PROP_ELEMENT_MASTERY",
        "elemental_mastery",
        false,
        "28",
    ),
    ("FIGHT_PROP_CRITICAL", "crit_rate", true, "20"),
    ("FIGHT_PROP_CRITICAL_HURT", "crit_dmg", true, "22"),
    (
        "FIGHT_PROP_CHARGE_EFFICIENCY",
        "energy_recharge",
        true,
        "23",
    ),
    ("FIGHT_PROP_HEAL_ADD", "healing_bonus", true, "26"),
    ("FIGHT_PROP_PHYSICAL_ADD_HURT", "physical_dmg", true, "30"),
    ("FIGHT_PROP_FIRE_ADD_HURT", "pyro_dmg", true, "40"),
    ("FIGHT_PROP_ELEC_ADD_HURT", "electro_dmg", true, "41"),
    ("FIGHT_PROP_WATER_ADD_HURT", "hydro_dmg", true, "42"),
    ("FIGHT_PROP_GRASS_ADD_HURT", "dendro_dmg", true, "43"),
    ("FIGHT_PROP_WIND_ADD_HURT", "anemo_dmg", true, "44"),
    ("FIGHT_PROP_ROCK_ADD_HURT", "geo_dmg", true, "45"),
    ("FIGHT_PROP_ICE_ADD_HURT", "cryo_dmg", true, "46"),
];

const FIRST_OPTIONAL_STAT: usize = 7;

fn stat(property: &str, field: &str, value: f64, percent: bool, game: &GameData) -> Value {
    let name = &game.localized["properties"][property];
    attribute(Game::Gi, field, name, value, percent)
}

/// A stat of a weapon or artifact, for which Enka sends percentages as whole numbers.
fn item_stat(property: &Value, value: &Value, game: &GameData) -> Option<Value> {
    let property = property.as_str()?;
    let kind = property.replace("_BASE_", "_").replace("_PERCENT", "");
    let (kind, field, percent, _) = STATS.iter().find(|(known, ..)| *known == kind)?;
    let percent = *percent || property.ends_with("_PERCENT");
    let value = value.as_f64()? / if percent { 100.0 } else { 1.0 };
    Some(stat(kind, field, value, percent, game))
}

fn ui(name: &str) -> String {
    image(Game::Gi, name)
}

/// Pictures are chosen by `id`, or by character on accounts that have not changed them in years.
fn avatar_icon(info: &Value, game: &GameData) -> Option<String> {
    let picture = &info["profilePicture"];
    let id = picture["id"].to_string();
    if let Some(icon) = game.shared["profile_pictures"][&id]["icon"].as_str() {
        return Some(ui(icon));
    }
    let character = &game.shared["characters"][picture["avatarId"].to_string()];
    let costume = &character["costumes"][picture["costumeId"].to_string()];
    let icon = costume["icon"].as_str().or(character["icon"].as_str())?;
    Some(ui(&format!("{icon}_Circle")))
}

pub fn convert(data: &Value, game: &GameData) -> Value {
    let info = &data["playerInfo"];
    let characters: Vec<Value> = list(&data["avatarInfoList"])
        .iter()
        .filter_map(|raw| character(raw, game))
        .collect();
    json!({
        "player": {
            "nickname": info["nickname"].as_str().map(strip_tags),
            "level": info["level"],
            "world_level": info["worldLevel"].as_i64().unwrap_or_default(),
            "avatar": { "icon": avatar_icon(info, game) },
            "signature": info["signature"].as_str().map(strip_tags),
            "space_info": {
                "achievement_count": info["finishAchievementNum"].as_i64().unwrap_or_default(),
                "max_friendship_count": info["fetterCount"].as_i64().unwrap_or_default(),
                "abyss_floor": info["towerFloorIndex"],
                "abyss_chamber": info["towerLevelIndex"],
                "abyss_stars": info["towerStarIndex"],
                "theater_act": info["theaterActIndex"],
                "theater_stars": info["theaterStarIndex"],
                "stygian_difficulty": info["stygianIndex"],
                "stygian_seconds": info["stygianSeconds"],
                "name_card": game.localized["name_cards"][info["nameCardId"].to_string()],
            },
        },
        "characters": characters,
    })
}

/// None for a character missing from the game data, as happens right after a patch.
fn character(raw: &Value, game: &GameData) -> Option<Value> {
    let id = raw["avatarId"].to_string();
    // The Traveler has one entry per element.
    let variant = format!("{id}-{}", raw["skillDepotId"]);
    let is_variant = game.shared["characters"].get(&variant).is_some();
    let key = if is_variant { &variant } else { &id };
    let info = &game.shared["characters"][key];
    let text = &game.localized["characters"][key];
    let name = text["name"].as_str()?;

    let default_icon = info["icon"].as_str()?;
    let costume = info["costumes"][raw["costumeId"].to_string()]["icon"].as_str();
    let (icon, splash) = match costume {
        Some(icon) => (ui(icon), icon.replace("_AvatarIcon_", "_Costume_")),
        None => (
            item_image(Game::Gi, &id, default_icon),
            default_icon.replace("_AvatarIcon_", "_Gacha_AvatarImg_"),
        ),
    };
    let property = |key: &str| {
        let value = raw["propMap"][key]["val"].as_str().unwrap_or_default();
        value.parse::<i32>().unwrap_or_default()
    };

    let mut attributes = Vec::new();
    let mut additions = Vec::new();
    for (index, (property, field, percent, total)) in STATS.into_iter().enumerate() {
        let number = |key: &str| raw["fightPropMap"][key].as_f64().unwrap_or_default();
        let total = number(total);
        if total == 0.0 && index >= FIRST_OPTIONAL_STAT {
            continue;
        }
        let base = match field {
            "hp" => number("1"),
            "atk" => number("4"),
            "def" => number("7"),
            _ => total,
        };
        attributes.push(stat(property, field, base, percent, game));
        if base != total {
            additions.push(stat(property, field, total - base, percent, game));
        }
    }

    let constellations: Vec<String> = list(&info["constellations"])
        .iter()
        .filter_map(|constellation| Some(ui(constellation["icon"].as_str()?)))
        .collect();
    let skills: Vec<Value> = list(&info["skills"])
        .iter()
        .filter_map(|skill| {
            let id = skill["id"].as_str()?;
            let level = raw["skillLevelMap"][id].as_i64().unwrap_or(1);
            let extra = raw["proudSkillExtraLevelMap"][skill["group"].as_str()?].as_i64();
            Some(json!({
                "id": id,
                "name": text["skills"][id],
                "level": level + extra.unwrap_or_default(),
                "icon": skill["icon"].as_str().map(ui),
            }))
        })
        .collect();
    let equipment = list(&raw["equipList"]);
    let weapon = equipment.iter().find(|item| item["weapon"].is_object());
    let artifacts = equipment
        .iter()
        .filter(|item| item["reliquary"].is_object());

    Some(json!({
        "id": id,
        "name": name,
        "rarity": info["rarity"],
        "rank": list(&raw["talentIdList"]).len(),
        "level": property("4001"),
        "promotion": property("1002"),
        "icon": icon,
        "preview": ui(&splash),
        "portrait": ui(&splash),
        "rank_icons": constellations,
        "path": weapon_type(&info["weapon"], game),
        "element": element(info["element"].as_str().unwrap_or_default()),
        "skills": skills,
        "skill_trees": [],
        "light_cone": weapon.map(|raw| weapon_card(raw, game)),
        "relics": artifacts.clone().map(|raw| artifact(raw, game)).collect::<Vec<_>>(),
        "relic_sets": super::active_sets(
            artifacts.map(|raw| raw["flat"]["setId"].to_string()),
            |id, count| set_effects(id, count, game),
        ),
        "attributes": attributes,
        "additions": additions,
    }))
}

fn element(id: &str) -> Value {
    let name = match id {
        "Fire" => "Pyro",
        "Electric" => "Electro",
        "Water" => "Hydro",
        "Grass" => "Dendro",
        "Wind" => "Anemo",
        "Rock" => "Geo",
        "Ice" => "Cryo",
        // The Traveler before choosing an element.
        _ => return Value::Null,
    };
    json!({ "id": id, "name": name, "icon": element_icon(Game::Gi, name) })
}

fn weapon_type(kind: &Value, game: &GameData) -> Value {
    let kind = kind.as_str().unwrap_or_default();
    let icon = match kind {
        "WEAPON_SWORD_ONE_HAND" => "Sword",
        "WEAPON_CLAYMORE" => "Claymore",
        "WEAPON_POLE" => "Pole",
        "WEAPON_CATALYST" => "Catalyst",
        _ => "Bow",
    };
    json!({
        "id": kind,
        "name": game.localized["properties"][kind],
        "icon": ui(&format!("UI_GachaTypeIcon_{icon}")),
    })
}

fn weapon_card(raw: &Value, game: &GameData) -> Value {
    let id = raw["itemId"].to_string();
    let icon = raw["flat"]["icon"].as_str().unwrap_or_default();
    let icon = item_image(Game::Gi, &id, icon);
    let stats: Vec<Value> = list(&raw["flat"]["weaponStats"])
        .iter()
        .filter_map(|stat| item_stat(&stat["appendPropId"], &stat["statValue"], game))
        .collect();
    // Counted from 0, and missing for weapons that cannot be refined.
    let refinement = raw["weapon"]["affixMap"]
        .as_object()
        .and_then(|affixes| affixes.values().next()?.as_i64());
    json!({
        "name": game.localized["weapons"][&id],
        "rarity": raw["flat"]["rankLevel"],
        "rank": refinement.unwrap_or_default() + 1,
        "level": raw["weapon"]["level"],
        "promotion": raw["weapon"]["promoteLevel"].as_i64().unwrap_or_default(),
        "path": weapon_type(&game.shared["weapons"][&id]["type"], game),
        "attributes": stats,
        "properties": [],
        "id": id,
        "icon": icon,
        "preview": icon,
        "portrait": icon,
    })
}

fn artifact(raw: &Value, game: &GameData) -> Value {
    let flat = &raw["flat"];
    let set_id = flat["setId"].to_string();
    let set = &game.localized["artifact_sets"][&set_id];
    // Rolls of one stat share their id except for the last digit, the size of the roll. Stats are
    // listed in the order of their first roll.
    let mut rolls: IndexMap<i64, i64> = IndexMap::new();
    for roll in list(&raw["reliquary"]["appendPropIdList"]) {
        *rolls
            .entry(roll.as_i64().unwrap_or_default() / 10)
            .or_default() += 1;
    }
    let sub_affixes: Vec<Value> = list(&flat["reliquarySubstats"])
        .iter()
        .zip(rolls.values())
        .filter_map(|(stat, count)| {
            let mut affix = item_stat(&stat["appendPropId"], &stat["statValue"], game)?;
            affix["count"] = json!(count);
            Some(affix)
        })
        .collect();
    let main = &flat["reliquaryMainstat"];
    json!({
        "id": raw["itemId"].to_string(),
        "name": set["pieces"][flat["equipType"].as_str().unwrap_or_default()],
        "set_id": set_id,
        "set_name": set["name"],
        "rarity": flat["rankLevel"],
        // Enka counts from 1.
        "level": raw["reliquary"]["level"].as_i64().unwrap_or(1) - 1,
        "icon": flat["icon"].as_str().map(ui),
        "main_affix": item_stat(&main["mainPropId"], &main["statValue"], game),
        "sub_affix": sub_affixes,
    })
}

fn set_effects(id: &str, count: u64, game: &GameData) -> Vec<Value> {
    let set = &game.localized["artifact_sets"][id];
    list(&set["bonuses"])
        .iter()
        .filter(|bonus| {
            bonus["pieces"]
                .as_u64()
                .is_some_and(|pieces| pieces <= count)
        })
        .map(|bonus| {
            json!({
                "id": id,
                "name": set["name"],
                "icon": set["icon"].as_str().map(ui),
                "num": bonus["pieces"],
                "desc": bonus["desc"],
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::parse_nickname;

    #[test]
    fn placeholder_names_are_ignored() {
        let hidden = json!({"playerInfo": {"nickname": "???"}, "profileUnavailable": true});
        assert_eq!(parse_nickname(&hidden), None);
    }
}
