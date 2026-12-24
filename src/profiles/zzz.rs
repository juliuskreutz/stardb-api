//! Zenless Zone Zero profiles and player lookups. Enka sends no final stats for this game, so they
//! are calculated with the formulas in its documentation.

use std::collections::HashMap;

use anyhow::Result;
use serde_json::{json, Value};
use sqlx::PgPool;

use super::{attribute, element_icon, game_data::GameData, image, item_image, list, strip_tags};
use crate::{
    database::zzz::uids::{self, DbUid},
    enka::{self, Detail, Game, Priority},
};

/// Creates the row that signals and connections reference. An unknown name is looked up in the
/// background.
pub async fn ensure_row(uid: i32, pool: &PgPool) -> Result<()> {
    match uids::get_by_uid(uid, pool).await? {
        Some(player) if !player.name.is_empty() => Ok(()),
        _ => refresh_row(uid, pool).await,
    }
}

/// Like [`ensure_row`], but also looks up a known name again, as the player may have changed it.
pub async fn refresh_row(uid: i32, pool: &PgPool) -> Result<()> {
    save_name(uid, None, pool).await?;
    let pool = pool.clone();
    super::spawn_lookup(uid, async move {
        save_name(uid, nickname(uid, Priority::User).await, &pool).await
    });
    Ok(())
}

/// Creates or updates the row. Without a new name, a known one is kept.
async fn save_name(uid: i32, name: Option<String>, pool: &PgPool) -> Result<()> {
    let name = name.unwrap_or_default();
    uids::set(&DbUid { uid, name }, pool).await
}

/// Looks up a missing name in the background, for the next visit.
pub fn spawn_name_lookup(uid: i32, pool: PgPool) {
    super::spawn_visit_lookup(uid, async move {
        save_name(uid, nickname(uid, Priority::Background).await, &pool).await
    });
}

async fn nickname(uid: i32, priority: Priority) -> Option<String> {
    match enka::fetch(Game::Zzz, uid, Detail::Summary, priority).await {
        Ok(data) => parse_nickname(&data),
        Err(e) => {
            info!(uid, "zzz name lookup failed: {e}");
            None
        }
    }
}

pub async fn store(uid: i32, data: &Value, pool: &PgPool) -> Result<()> {
    save_name(uid, parse_nickname(data), pool).await
}

fn parse_nickname(data: &Value) -> Option<String> {
    data["PlayerInfo"]["SocialDetail"]["ProfileDetail"]["Nickname"]
        .as_str()
        .map(strip_tags)
}

/// Stats in the order they are listed in: the property id without its last two digits, which tell
/// base (01), percent (02) and flat (03) values apart, then the field.
const STATS: [(&str, &str); 21] = [
    ("111", "hp"),
    ("121", "atk"),
    ("131", "def"),
    ("122", "impact"),
    ("201", "crit_rate"),
    ("211", "crit_dmg"),
    ("314", "anomaly_mastery"),
    ("312", "anomaly_proficiency"),
    ("123", "sheer_force"),
    ("213", "laceration_dmg"),
    ("231", "pen_ratio"),
    ("232", "pen"),
    ("305", "energy_regen"),
    ("320", "adrenaline"),
    ("324", "sharpness"),
    ("315", "physical_dmg"),
    ("316", "fire_dmg"),
    ("317", "ice_dmg"),
    ("318", "electric_dmg"),
    ("323", "wind_dmg"),
    ("319", "ether_dmg"),
];

const FIRST_OPTIONAL_STAT: usize = 8;

/// Enka's number for each skill and the name of its icon, in the game's order.
const SKILLS: [(i64, &str, &str); 5] = [
    (0, "Basic Attack", "IconRoleSkillKeyNormal"),
    (2, "Dodge", "IconRoleSkillKeyEvade"),
    (6, "Assist", "IconRoleSkillKeySwitch"),
    (1, "Special Attack", "IconRoleSkillKeySpecialV2"),
    (3, "Chain Attack", "IconRoleSkillKeyUltimateV2"),
];

fn ui(name: &str) -> String {
    image(Game::Zzz, name)
}

fn icon_name(file: &Value) -> Option<&str> {
    Some(file.as_str()?.trim_end_matches(".png"))
}

pub fn convert(data: &Value, game: &GameData) -> Value {
    let social = &data["PlayerInfo"]["SocialDetail"];
    let profile = &social["ProfileDetail"];
    let picture = &game.shared["profile_pictures"][profile["ProfileId"].to_string()];
    let medals: Vec<Value> = list(&social["MedalList"])
        .iter()
        .filter_map(|medal| {
            let name = game.localized["medals"][medal["MedalIcon"].to_string()].as_str()?;
            Some(json!({ "name": name, "value": medal["Value"] }))
        })
        .collect();
    let characters: Vec<Value> = list(&data["PlayerInfo"]["ShowcaseDetail"]["AvatarList"])
        .iter()
        .filter_map(|raw| character(raw, game))
        .collect();
    json!({
        "player": {
            "nickname": parse_nickname(data),
            "level": profile["Level"],
            "avatar": { "icon": icon_name(&picture["icon"]).map(ui) },
            "signature": social["Desc"].as_str().map(strip_tags),
            "space_info": {
                "title": title(&profile["TitleInfo"], game),
                "medals": medals,
            },
        },
        "characters": characters,
    })
}

/// Some titles have a variant with numbers to fill in.
fn title(info: &Value, game: &GameData) -> Option<String> {
    let text = |key: &str| game.localized["titles"][info[key].to_string()].as_str();
    let mut title = text("FullTitle").or_else(|| text("Title"))?.to_string();
    for (index, arg) in list(&info["Args"]).iter().enumerate() {
        title = title.replace(&format!("{{{index}}}"), arg.as_str().unwrap_or_default());
    }
    Some(title)
}

/// Property ids and their summed values, in the game's whole numbers.
#[derive(Default)]
struct Properties(HashMap<String, f64>);

const HP: &str = "111";
const ATK: &str = "121";
const DEF: &str = "131";
const CRIT_DMG: &str = "211";

/// The part of his DEF that Ben gains as ATK, for each level of his core skill.
const BEN_ATK_FROM_DEF: [f64; 7] = [0.4, 0.46, 0.52, 0.6, 0.66, 0.72, 0.8];

impl Properties {
    fn add(&mut self, id: &str, value: f64) {
        *self.0.entry(id.to_string()).or_default() += value;
    }

    fn add_all(&mut self, properties: &Value) {
        for (id, value) in properties.as_object().into_iter().flatten() {
            self.add(id, value.as_f64().unwrap_or_default());
        }
    }

    fn get(&self, stat: &str, kind: &str) -> f64 {
        let value = self.0.get(&format!("{stat}{kind}"));
        value.copied().unwrap_or_default()
    }

    fn base(&self, stat: &str) -> f64 {
        self.get(stat, "01").floor()
    }

    /// The game rounds HP up and everything else down.
    fn total(&self, stat: &str) -> f64 {
        let bonus = self.base(stat) * self.get(stat, "02") / 10_000.0;
        let bonus = if stat == HP {
            bonus.ceil()
        } else {
            bonus.floor()
        };
        self.base(stat) + bonus + self.get(stat, "03").floor()
    }
}

/// None for an agent missing from the game data, as happens right after a patch.
fn character(raw: &Value, game: &GameData) -> Option<Value> {
    let id = raw["Id"].to_string();
    let info = &game.shared["agents"][&id];
    let name = game.localized["agents"][&id]["name"].as_str()?;
    let skin = &info["skins"][raw["SkinId"].to_string()];
    let portrait = icon_name(&skin["icon"]).or(icon_name(&info["icon"]))?;
    let icon = match icon_name(&skin["circle_icon"]) {
        Some(icon) => ui(icon),
        None => item_image(Game::Zzz, &id, icon_name(&info["circle_icon"])?),
    };
    let level = raw["Level"].as_f64()?;
    let promotion = raw["PromotionLevel"].as_u64()?;
    let core = raw["CoreSkillEnhancement"].as_u64().unwrap_or_default();
    let rank = raw["TalentLevel"].as_i64().unwrap_or_default();

    let mut properties = Properties::default();
    properties.add_all(&info["base"]);
    for (id, growth) in info["growth"].as_object()? {
        properties.add(id, growth.as_f64()? * (level - 1.0) / 10_000.0);
    }
    properties.add_all(&info["promotion"][index(promotion.checked_sub(1)?)]);
    properties.add_all(&info["core"][index(core)]);
    // The game rounds the agent's own stats before anything is added to them.
    for value in properties.0.values_mut() {
        *value = value.floor();
    }

    let weapon = weapon_card(&raw["Weapon"], &mut properties, game);
    let discs: Vec<&Value> = list(&raw["EquippedList"])
        .iter()
        .map(|slot| &slot["Equipment"])
        .collect();
    let relics: Vec<Value> = discs
        .iter()
        .filter_map(|raw| disc(raw, &mut properties, game))
        .collect();
    let worn = relics.iter().filter_map(|disc| disc["set_id"].as_str());
    let relic_sets = super::active_sets(worn.map(str::to_string), |id, count| {
        set_effects(id, count, game)
    });
    for set in relic_sets.iter().filter(|set| set["num"] == 2) {
        let id = set["id"].as_str().unwrap_or_default();
        properties.add_all(&game.shared["disc_sets"][id]["two_piece"]);
    }
    // Core passives that turn one stat into another.
    match id.as_str() {
        "1121" => {
            let ratio = BEN_ATK_FROM_DEF.get(core as usize).copied();
            let atk = properties.total(DEF) * ratio.unwrap_or_default();
            properties.add("12103", atk.floor());
        }
        // Sunbringer and Claret.
        "1601" | "1611" => {
            let crit_rate = properties.total(CRIT_DMG) * 0.35;
            properties.add("20103", crit_rate.floor());
        }
        _ => {}
    }
    let profession = info["profession"].as_str().unwrap_or_default();
    if profession == "Rupture" {
        let from_atk = (properties.total(ATK) * 0.3).floor();
        let from_hp = (properties.total(HP) * 0.1).floor();
        properties.add("12303", from_atk + from_hp);
    }

    let mut attributes = Vec::new();
    let mut additions = Vec::new();
    for (index, (stat, _)) in STATS.iter().enumerate() {
        let (base, total) = (properties.base(stat), properties.total(stat));
        if total == 0.0 && index >= FIRST_OPTIONAL_STAT {
            continue;
        }
        // Stats that start at nothing have no base worth telling apart.
        let base = if base == 0.0 { total } else { base };
        attributes.extend(property(&format!("{stat}01"), base, game));
        if base != total {
            additions.extend(property(&format!("{stat}01"), total - base, game));
        }
    }

    // Mindscapes 3 and 5 each raise every skill by two levels.
    let extra = i64::from(rank >= 3) * 2 + i64::from(rank >= 5) * 2;
    let skills: Vec<Value> = SKILLS
        .iter()
        .filter_map(|(index, name, icon)| {
            let skill = list(&raw["SkillLevelList"])
                .iter()
                .find(|skill| skill["Index"] == *index)?;
            Some(json!({
                "id": index.to_string(),
                "name": name,
                "level": skill["Level"].as_i64()? + extra,
                "icon": ui(icon),
            }))
        })
        .collect();

    Some(json!({
        "id": id,
        "name": name,
        "rarity": info["rarity"],
        "rank": rank,
        "level": raw["Level"],
        "promotion": promotion,
        "core_skill": core,
        "icon": icon,
        "preview": ui(portrait),
        "portrait": ui(portrait),
        "rank_icons": [],
        "path": path(profession),
        "element": element(info["element"].as_str().unwrap_or_default()),
        "skills": skills,
        "skill_trees": [],
        "light_cone": weapon,
        "relics": relics,
        "relic_sets": relic_sets,
        "attributes": attributes,
        "additions": additions,
    }))
}

fn index(value: u64) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// Turns the game's whole number into a stat, for example 480 of `20103` into 4.8% CRIT Rate.
fn property(id: &str, value: f64, game: &GameData) -> Option<Value> {
    let (stat, kind) = id.split_at_checked(3)?;
    let (_, field) = STATS.iter().find(|(known, _)| *known == stat)?;
    let format = game.shared["properties"][stat]["format"].as_str()?;
    let percent = format.ends_with("%}") || kind == "02";
    let scale = match format {
        _ if percent => 10_000.0,
        "{0:0.##}" => 100.0,
        _ => 1.0,
    };
    let name = &game.localized["properties"][stat];
    Some(attribute(Game::Zzz, field, name, value / scale, percent))
}

fn path(profession: &str) -> Value {
    json!({
        "id": profession,
        "name": profession,
        "icon": ui(&format!("Icon{profession}")),
    })
}

fn element(id: &str) -> Value {
    let name = match id {
        "Physics" => "Physical",
        "Elec" => "Electric",
        _ => id,
    };
    json!({ "id": id, "name": name, "icon": element_icon(Game::Zzz, name) })
}

fn weapon_card(raw: &Value, properties: &mut Properties, game: &GameData) -> Option<Value> {
    let id = raw["Id"].to_string();
    let info = &game.shared["weapons"][&id];
    let name = game.localized["weapons"][&id].as_str()?;
    let rarity = info["rarity"].to_string();
    let level = &game.shared["weapon_levels"][&rarity][raw["Level"].to_string()];
    let star = &game.shared["weapon_stars"][&rarity][raw["BreakLevel"].to_string()];
    let stat = |kind: &str, rate: f64| {
        let value = info[kind]["value"].as_f64()? * (1.0 + rate / 10_000.0);
        Some((info[kind]["property"].as_str()?, value.floor()))
    };
    let main = stat("main", level.as_f64()? + star["main"].as_f64()?)?;
    let secondary = stat("secondary", star["secondary"].as_f64()?)?;

    let mut stats = Vec::new();
    for (id, value) in [main, secondary] {
        properties.add(id, value);
        stats.extend(property(id, value, game));
    }
    let icon = item_image(Game::Zzz, &id, icon_name(&info["icon"])?);
    Some(json!({
        "name": name,
        "rarity": info["rarity"],
        "rank": raw["UpgradeLevel"],
        "level": raw["Level"],
        "promotion": raw["BreakLevel"].as_i64().unwrap_or_default(),
        "path": path(info["profession"].as_str().unwrap_or_default()),
        "attributes": stats,
        "properties": [],
        "id": id,
        "icon": icon,
        "preview": icon,
        "portrait": icon,
    }))
}

fn disc(raw: &Value, properties: &mut Properties, game: &GameData) -> Option<Value> {
    let id = raw["Id"].to_string();
    let info = &game.shared["discs"][&id];
    let set_id = info["set"].as_str()?;
    let set_name = &game.localized["disc_sets"][set_id]["name"];
    let rarity = info["rarity"].to_string();
    let rate = &game.shared["disc_levels"][&rarity][raw["Level"].to_string()];

    let main = &raw["MainPropertyList"][0];
    let main_id = main["PropertyId"].to_string();
    let main_value = main["PropertyValue"].as_f64()? * (1.0 + rate.as_f64()? / 10_000.0);
    properties.add(&main_id, main_value.floor());

    let mut sub_affixes = Vec::new();
    for sub in list(&raw["RandomPropertyList"]) {
        let id = sub["PropertyId"].to_string();
        let value = sub["PropertyValue"].as_f64()? * sub["PropertyLevel"].as_f64()?;
        properties.add(&id, value);
        if let Some(mut affix) = property(&id, value, game) {
            affix["count"] = sub["PropertyLevel"].clone();
            sub_affixes.push(affix);
        }
    }
    let icon = icon_name(&game.shared["disc_sets"][set_id]["icon"])?;
    Some(json!({
        // Ids end in the slot.
        "name": format!("{} [{}]", set_name.as_str()?, id.chars().last()?),
        "set_id": set_id,
        "set_name": set_name,
        "rarity": info["rarity"],
        "level": raw["Level"].as_i64().unwrap_or_default(),
        "icon": item_image(Game::Zzz, set_id, icon),
        "main_affix": property(&main_id, main_value.floor(), game),
        "sub_affix": sub_affixes,
        "id": id,
    }))
}

fn set_effects(id: &str, count: u64, game: &GameData) -> Vec<Value> {
    let set = &game.localized["disc_sets"][id];
    [2, 4]
        .into_iter()
        .zip(list(&set["bonuses"]))
        .filter(|(pieces, _)| *pieces <= count)
        .map(|(pieces, desc)| json!({ "id": id, "name": set["name"], "num": pieces, "desc": desc }))
        .collect()
}
