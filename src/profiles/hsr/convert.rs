//! Turns Enka's raw HSR showcase into the parsed format Mihomo returns, which the profile
//! pages and `/api/mihomo` consumers already read.
//!
//! Enka sends ids and levels only, so names, icons and stat totals come from `game_data`.
//! The calculation follows Mar-7th/starrailres.py (MIT), the reference implementation by the
//! authors of that data. Ids missing from the data, as happens right after a patch, drop only
//! the affected character, relic or light cone.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::game_data::{self, Affix, Bonus, GameData, Growth, LevelUp, Ordered, Property};
use crate::profiles::strip_tags;

/// StarRailRes uses this name for the Trailblazer, whose name is the player's own.
const PLAYER_NAME: &str = "{NICKNAME}";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Showcase {
    pub detail_info: PlayerInfo,
}

/// The game omits fields holding zero or empty values.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerInfo {
    pub nickname: String,
    pub level: i32,
    #[serde(default)]
    pub world_level: i32,
    #[serde(default)]
    pub friend_count: i32,
    #[serde(default)]
    pub signature: String,
    #[serde(default)]
    pub head_icon: i32,
    #[serde(default)]
    pub is_display_avatar: bool,
    #[serde(default)]
    pub record_info: RecordInfo,
    #[serde(default)]
    avatar_detail_list: Vec<RawCharacter>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RecordInfo {
    pub achievement_count: Option<i32>,
    book_count: i32,
    avatar_count: i32,
    equipment_count: i32,
    music_count: i32,
    relic_count: i32,
    max_rogue_challenge_score: i32,
    challenge_info: ChallengeInfo,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct ChallengeInfo {
    schedule_group_id: Option<i32>,
    schedule_max_level: i32,
    none_schedule_max_level: i32,
    star_count: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCharacter {
    avatar_id: i32,
    #[serde(default)]
    pos: i32,
    #[serde(default)]
    level: i32,
    #[serde(default)]
    promotion: usize,
    #[serde(default)]
    rank: i32,
    #[serde(default)]
    enhanced_id: i32,
    #[serde(default)]
    skill_tree_list: Vec<RawTrace>,
    #[serde(default)]
    relic_list: Vec<RawRelic>,
    equipment: Option<RawLightCone>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTrace {
    point_id: i32,
    #[serde(default)]
    level: i32,
}

/// An empty slot can be sent as an empty object, hence the optional id.
#[derive(Deserialize)]
struct RawLightCone {
    tid: Option<i32>,
    #[serde(default)]
    level: i32,
    #[serde(default)]
    promotion: usize,
    #[serde(default)]
    rank: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRelic {
    tid: i32,
    #[serde(default)]
    level: i32,
    #[serde(default)]
    main_affix_id: i32,
    #[serde(default)]
    sub_affix_list: Vec<RawSubAffix>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSubAffix {
    affix_id: i32,
    #[serde(default)]
    cnt: i32,
    #[serde(default)]
    step: i32,
}

#[derive(Serialize)]
pub struct Profile {
    player: Player,
    characters: Vec<Character>,
    updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
struct Player {
    uid: String,
    nickname: String,
    level: i32,
    world_level: i32,
    friend_count: i32,
    avatar: Avatar,
    signature: String,
    is_display: bool,
    space_info: SpaceInfo,
}

#[derive(Serialize)]
struct Avatar {
    id: String,
    name: String,
    icon: String,
}

#[derive(Serialize)]
struct SpaceInfo {
    memory_data: MemoryData,
    universe_level: i32,
    avatar_count: i32,
    light_cone_count: i32,
    relic_count: i32,
    achievement_count: i32,
    book_count: i32,
    music_count: i32,
}

#[derive(Serialize)]
struct MemoryData {
    level: i32,
    chaos_id: Option<i32>,
    chaos_level: i32,
    chaos_star_count: i32,
}

#[derive(Serialize)]
struct Character {
    id: String,
    name: String,
    rarity: i32,
    rank: i32,
    level: i32,
    promotion: usize,
    enhanced: bool,
    icon: String,
    preview: String,
    portrait: String,
    rank_icons: Vec<String>,
    path: Option<Path>,
    element: Option<Element>,
    skills: Vec<Skill>,
    skill_trees: Vec<SkillTree>,
    light_cone: Option<LightCone>,
    relics: Vec<Relic>,
    relic_sets: Vec<RelicSet>,
    statistics: Vec<Attribute>,
    attributes: Vec<Attribute>,
    additions: Vec<Attribute>,
    properties: Vec<Stat>,
    pos: [i32; 1],
}

#[derive(Serialize)]
struct Path {
    id: String,
    name: String,
    icon: String,
}

#[derive(Serialize)]
struct Element {
    id: String,
    name: String,
    color: String,
    icon: String,
}

#[derive(Serialize)]
struct Skill {
    id: String,
    name: String,
    level: i32,
    max_level: i32,
    element: Option<Element>,
    #[serde(rename = "type")]
    kind: String,
    type_text: String,
    effect: String,
    effect_text: String,
    simple_desc: String,
    desc: String,
    icon: Option<String>,
}

#[derive(Serialize)]
struct SkillTree {
    id: String,
    level: i32,
    anchor: String,
    max_level: i32,
    icon: String,
    parent: Option<String>,
}

#[derive(Serialize)]
struct LightCone {
    id: String,
    name: String,
    rarity: i32,
    rank: i32,
    level: i32,
    promotion: usize,
    icon: String,
    preview: String,
    portrait: String,
    path: Option<Path>,
    attributes: Vec<Attribute>,
    properties: Vec<Stat>,
}

#[derive(Serialize)]
struct Relic {
    id: String,
    name: String,
    /// Slot, 1 to 6, from head to link rope.
    #[serde(rename = "type")]
    slot: i32,
    set_id: String,
    set_name: String,
    rarity: i32,
    level: i32,
    icon: String,
    main_affix: Option<Stat>,
    sub_affix: Vec<SubAffix>,
}

#[derive(Serialize)]
struct RelicSet {
    id: String,
    name: String,
    icon: String,
    num: usize,
    desc: String,
    properties: Vec<Stat>,
}

/// A total for one stat, such as `atk`.
#[derive(Clone, Serialize)]
struct Attribute {
    field: String,
    name: String,
    icon: Option<String>,
    value: f64,
    display: String,
    percent: bool,
}

/// One kind of bonus to a stat: `AttackDelta` and `AttackAddedRatio` both raise `atk`.
#[derive(Clone, Serialize)]
struct Stat {
    #[serde(rename = "type")]
    kind: String,
    #[serde(flatten)]
    attribute: Attribute,
}

#[derive(Serialize)]
struct SubAffix {
    #[serde(flatten)]
    stat: Stat,
    count: i32,
    step: i32,
}

pub fn convert(
    uid: i32,
    showcase: &Showcase,
    data: &GameData,
    updated_at: DateTime<Utc>,
) -> Profile {
    let info = &showcase.detail_info;
    let record = &info.record_info;
    let challenge = &record.challenge_info;
    let avatar_id = info.head_icon.to_string();
    let avatar = data.localized.avatars.get(&avatar_id);
    let nickname = strip_tags(&info.nickname);

    let mut characters: Vec<Character> = Vec::new();
    for raw in &info.avatar_detail_list {
        // Pages key characters by id, so a character that is both displayed and an assist
        // must appear once.
        let id = raw.avatar_id.to_string();
        if characters.iter().any(|character| character.id == id) {
            continue;
        }
        match data.character(raw, &nickname) {
            Some(character) => characters.push(character),
            None => warn!(uid, id, "character missing from the game data, skipping it"),
        }
    }

    Profile {
        player: Player {
            uid: uid.to_string(),
            nickname: info.nickname.clone(),
            level: info.level,
            world_level: info.world_level,
            friend_count: info.friend_count,
            avatar: Avatar {
                name: avatar.map(|a| a.name.clone()).unwrap_or_default(),
                icon: avatar.map(|a| a.icon.clone()).unwrap_or_default(),
                id: avatar_id,
            },
            signature: info.signature.clone(),
            is_display: info.is_display_avatar,
            space_info: SpaceInfo {
                memory_data: MemoryData {
                    level: challenge.none_schedule_max_level,
                    chaos_id: challenge.schedule_group_id,
                    chaos_level: challenge.schedule_max_level,
                    chaos_star_count: challenge.star_count,
                },
                universe_level: record.max_rogue_challenge_score,
                avatar_count: record.avatar_count,
                light_cone_count: record.equipment_count,
                relic_count: record.relic_count,
                achievement_count: record.achievement_count.unwrap_or_default(),
                book_count: record.book_count,
                music_count: record.music_count,
            },
        },
        characters,
        updated_at,
    }
}

impl GameData {
    fn character(&self, raw: &RawCharacter, nickname: &str) -> Option<Character> {
        let id = raw.avatar_id.to_string();
        let info = self.localized.characters.get(&id)?;
        let enhanced = raw.enhanced_id != 0;

        let rank_levels = self.levels_from_ranks(info, raw.rank, enhanced);
        let mut skill_levels = rank_levels.clone();
        for trace in &raw.skill_tree_list {
            let trace_id = trace.point_id.to_string();
            if let Some(tree) = self.shared.skill_trees.get(&trace_id) {
                for up in &tree.level_up_skills {
                    add_level(&mut skill_levels, &up.id, up.num * trace.level);
                }
            }
        }

        let light_cone = raw.equipment.as_ref().and_then(|raw| self.light_cone(raw));
        let relics: Vec<Relic> = raw
            .relic_list
            .iter()
            .filter_map(|raw| self.relic(raw))
            .collect();
        let relic_sets = self.relic_sets(&relics);

        let promotion = self
            .shared
            .promotions
            .get(&id)
            .and_then(|promotions| promotions.values.get(raw.promotion));
        let mut attributes = self.growth(promotion, raw.level);
        if let Some(light_cone) = &light_cone {
            merge_attributes(&mut attributes, &light_cone.attributes);
        }

        let mut properties = Vec::new();
        for trace in &raw.skill_tree_list {
            merge_stats(&mut properties, &self.trace_stats(trace));
        }
        // A light cone's passive only works for characters on its path.
        if let Some(light_cone) = &light_cone {
            if light_cone
                .path
                .as_ref()
                .is_some_and(|path| path.id == info.path)
            {
                merge_stats(&mut properties, &light_cone.properties);
            }
        }
        for relic in &relics {
            merge_stats(&mut properties, relic.main_affix.as_slice());
            for sub_affix in &relic.sub_affix {
                merge_stats(&mut properties, std::slice::from_ref(&sub_affix.stat));
            }
        }
        for relic_set in &relic_sets {
            merge_stats(&mut properties, &relic_set.properties);
        }

        let additions = self.additions(&attributes, &properties);
        let mut statistics = attributes.clone();
        merge_attributes(&mut statistics, &additions);

        Some(Character {
            name: if info.name == PLAYER_NAME {
                nickname.to_string()
            } else {
                info.name.clone()
            },
            rarity: info.rarity,
            rank: raw.rank,
            level: raw.level,
            promotion: raw.promotion,
            enhanced,
            icon: info.icon.clone(),
            preview: info.preview.clone(),
            portrait: info.portrait.clone(),
            rank_icons: info
                .ranks
                .iter()
                .filter_map(|rank| Some(self.shared.ranks.get(rank)?.icon.clone()))
                .collect(),
            path: self.path(&info.path),
            element: self.element(&info.element),
            skills: self.skills(info, &skill_levels, enhanced),
            skill_trees: self.skill_trees(info, &raw.skill_tree_list, &rank_levels, enhanced),
            light_cone,
            relics,
            relic_sets,
            statistics,
            attributes,
            additions,
            properties,
            pos: [raw.pos],
            id,
        })
    }

    /// Skill levels granted by unlocked eidolons.
    fn levels_from_ranks(
        &self,
        info: &game_data::Character,
        rank: i32,
        enhanced: bool,
    ) -> Vec<(String, i32)> {
        let mut levels = Vec::new();
        let unlocked = usize::try_from(rank).unwrap_or_default();
        for rank in info.ranks.iter().take(unlocked) {
            for LevelUp { id, num } in self
                .shared
                .ranks
                .get(rank)
                .map_or(&[][..], |rank| &rank.level_up_skills)
            {
                if enhanced {
                    add_level(&mut levels, &format!("1{id}"), *num);
                } else {
                    add_level(&mut levels, id, *num);
                }
            }
        }
        levels
    }

    /// Lists every skill in character order; ones without a level are shown at level 0.
    fn skills(
        &self,
        info: &game_data::Character,
        levels: &[(String, i32)],
        enhanced: bool,
    ) -> Vec<Skill> {
        info.skills
            .iter()
            .filter(|id| is_enhanced_id(id, 6) == enhanced)
            .filter_map(|id| {
                let skill = self.localized.skills.get(id)?;
                let level = level_of(levels, id).unwrap_or_default();
                let params = usize::try_from(level - 1)
                    .ok()
                    .and_then(|index| skill.params.get(index));
                Some(Skill {
                    id: id.clone(),
                    name: skill.name.clone(),
                    level,
                    max_level: skill.max_level,
                    element: self.element(&skill.element),
                    kind: skill.kind.clone(),
                    type_text: skill.type_text.clone(),
                    effect: skill.effect.clone(),
                    effect_text: skill.effect_text.clone(),
                    simple_desc: skill.simple_desc.clone(),
                    desc: if level > 0 {
                        fill_template(&skill.desc, params.map_or(&[], |params| params))
                    } else {
                        String::new()
                    },
                    icon: skill.icon.clone(),
                })
            })
            .collect()
    }

    /// Lists every trace in character order, which the profile page relies on; Enka leaves
    /// out locked ones, so they are added at level 0.
    fn skill_trees(
        &self,
        info: &game_data::Character,
        traces: &[RawTrace],
        rank_levels: &[(String, i32)],
        enhanced: bool,
    ) -> Vec<SkillTree> {
        info.skill_trees
            .iter()
            .filter(|id| is_enhanced_id(id, 7) == enhanced)
            .filter_map(|id| {
                let tree = self.shared.skill_trees.get(id)?;
                let bonus = tree
                    .level_up_skills
                    .first()
                    .and_then(|up| level_of(rank_levels, &up.id))
                    .unwrap_or_default();
                let level = traces
                    .iter()
                    .find(|trace| trace.point_id.to_string() == *id)
                    .map_or(0, |trace| trace.level);
                Some(SkillTree {
                    id: id.clone(),
                    level: level + bonus,
                    anchor: tree.anchor.clone(),
                    max_level: tree.max_level + bonus,
                    icon: tree.icon.clone(),
                    parent: tree.pre_points.first().cloned(),
                })
            })
            .collect()
    }

    fn trace_stats(&self, trace: &RawTrace) -> Vec<Stat> {
        self.shared
            .skill_trees
            .get(&trace.point_id.to_string())
            .and_then(|tree| tree.levels.get(usize::try_from(trace.level - 1).ok()?))
            .map(|level| self.bonuses(&level.properties))
            .unwrap_or_default()
    }

    fn light_cone(&self, raw: &RawLightCone) -> Option<LightCone> {
        let id = raw.tid?.to_string();
        let Some(info) = self.localized.light_cones.get(&id) else {
            warn!(id, "light cone missing from the game data, skipping it");
            return None;
        };
        let promotion = self
            .shared
            .light_cone_promotions
            .get(&id)
            .and_then(|promotions| promotions.values.get(raw.promotion));
        let mut properties = Vec::new();
        if let Some(bonuses) = self
            .shared
            .light_cone_ranks
            .get(&id)
            .and_then(|ranks| ranks.properties.get(usize::try_from(raw.rank - 1).ok()?))
        {
            merge_stats(&mut properties, &self.bonuses(bonuses));
        }
        Some(LightCone {
            name: info.name.clone(),
            rarity: info.rarity,
            rank: raw.rank,
            level: raw.level,
            promotion: raw.promotion,
            icon: info.icon.clone(),
            preview: info.preview.clone(),
            portrait: info.portrait.clone(),
            path: self.path(&info.path),
            attributes: self.growth(promotion, raw.level),
            properties,
            id,
        })
    }

    fn relic(&self, raw: &RawRelic) -> Option<Relic> {
        let id = raw.tid.to_string();
        let found = self.localized.relics.get(&id).and_then(|info| {
            let set = self.localized.relic_sets.get(&info.set_id)?;
            Some((info, set))
        });
        let Some((info, set)) = found else {
            warn!(id, "relic missing from the game data, skipping it");
            return None;
        };
        let main_affix = self
            .shared
            .main_affixes
            .get(&info.main_affix_id)
            .and_then(|group| group.affixes.get(&raw.main_affix_id.to_string()))
            .and_then(
                |Affix {
                     property,
                     base,
                     step,
                 }| { self.stat(property, base + step * f64::from(raw.level)) },
            );
        let sub_affixes = self.shared.sub_affixes.get(&info.sub_affix_id);
        let sub_affix = raw
            .sub_affix_list
            .iter()
            .filter_map(|raw| {
                let Affix {
                    property,
                    base,
                    step,
                } = sub_affixes?.affixes.get(&raw.affix_id.to_string())?;
                let value = base * f64::from(raw.cnt) + step * f64::from(raw.step);
                Some(SubAffix {
                    stat: self.stat(property, value)?,
                    count: raw.cnt,
                    step: raw.step,
                })
            })
            .collect();
        Some(Relic {
            name: info.name.clone(),
            // Relic ids end in their slot number.
            slot: raw.tid % 10,
            set_id: info.set_id.clone(),
            set_name: set.name.clone(),
            rarity: info.rarity,
            level: raw.level,
            icon: info.icon.clone(),
            main_affix,
            sub_affix,
            id,
        })
    }

    /// Active set effects, in the order the sets first appear among the relics.
    fn relic_sets(&self, relics: &[Relic]) -> Vec<RelicSet> {
        let mut counts: Vec<(&str, usize)> = Vec::new();
        for relic in relics {
            match counts.iter_mut().find(|(id, _)| *id == relic.set_id) {
                Some((_, count)) => *count += 1,
                None => counts.push((&relic.set_id, 1)),
            }
        }

        let mut sets = Vec::new();
        for (id, count) in counts {
            let Some(info) = self.localized.relic_sets.get(id) else {
                continue;
            };
            for (index, num) in [2, 4].into_iter().enumerate() {
                if count < num {
                    continue;
                }
                sets.push(RelicSet {
                    id: id.to_string(),
                    name: info.name.clone(),
                    icon: info.icon.clone(),
                    num,
                    desc: info.desc.get(index).cloned().unwrap_or_default(),
                    properties: info
                        .properties
                        .get(index)
                        .map(|bonuses| self.bonuses(bonuses))
                        .unwrap_or_default(),
                });
            }
        }
        sets
    }

    /// Base stats at a level within one ascension.
    fn growth(&self, promotion: Option<&Ordered<Growth>>, level: i32) -> Vec<Attribute> {
        promotion
            .map_or(&[][..], |promotion| &promotion.0)
            .iter()
            .filter_map(|(field, growth)| {
                let property = self.localized.property_for_field(field)?;
                let value = growth.base + growth.step * f64::from(level - 1);
                Some(attribute(property, value))
            })
            .collect()
    }

    /// What the bonuses add to each stat. Ratios such as ATK% apply to the base value, which
    /// some light cones raise through `BaseSpeed`; starrailres.py leaves that part out.
    fn additions(&self, attributes: &[Attribute], properties: &[Stat]) -> Vec<Attribute> {
        let mut totals: Vec<(&str, f64)> = Vec::new();
        for stat in properties {
            let field = stat.attribute.field.as_str();
            let mut value = stat.attribute.value;
            let ratio = self
                .localized
                .properties
                .get(&stat.kind)
                .is_some_and(|p| p.ratio);
            if ratio {
                if let Some(base) = attributes.iter().find(|a| a.field == field) {
                    let raised: f64 = properties
                        .iter()
                        .filter(|p| p.attribute.field == field && p.kind.starts_with("Base"))
                        .map(|p| p.attribute.value)
                        .sum();
                    value *= base.value + raised;
                }
            }
            match totals.iter_mut().find(|(name, _)| *name == field) {
                Some((_, total)) => *total += value,
                None => totals.push((field, value)),
            }
        }
        totals
            .into_iter()
            .filter_map(|(field, value)| {
                Some(attribute(self.localized.property_for_field(field)?, value))
            })
            .collect()
    }

    fn bonuses(&self, bonuses: &[Bonus]) -> Vec<Stat> {
        bonuses
            .iter()
            .filter_map(|bonus| self.stat(&bonus.kind, bonus.value))
            .collect()
    }

    fn stat(&self, kind: &str, value: f64) -> Option<Stat> {
        Some(Stat {
            kind: kind.to_string(),
            attribute: attribute(self.localized.properties.get(kind)?, value),
        })
    }

    fn path(&self, id: &str) -> Option<Path> {
        let path = self.localized.paths.get(id)?;
        Some(Path {
            id: id.to_string(),
            name: path.name.clone(),
            icon: path.icon.clone(),
        })
    }

    fn element(&self, id: &str) -> Option<Element> {
        let element = self.localized.elements.get(id)?;
        Some(Element {
            id: id.to_string(),
            name: element.name.clone(),
            color: element.color.clone(),
            icon: element.icon.clone(),
        })
    }
}

/// Enhanced characters have a second set of skills and traces whose ids are one digit longer.
fn is_enhanced_id(id: &str, normal_length: usize) -> bool {
    id.len() > normal_length
}

fn add_level(levels: &mut Vec<(String, i32)>, id: &str, num: i32) {
    match levels.iter_mut().find(|(skill, _)| skill == id) {
        Some((_, level)) => *level += num,
        None => levels.push((id.to_string(), num)),
    }
}

fn level_of(levels: &[(String, i32)], id: &str) -> Option<i32> {
    levels
        .iter()
        .find(|(skill, _)| skill == id)
        .map(|(_, level)| *level)
}

fn attribute(property: &Property, value: f64) -> Attribute {
    Attribute {
        field: property.field.clone(),
        name: property.name.clone(),
        icon: property.icon.clone(),
        value,
        display: display(value, property.percent),
        percent: property.percent,
    }
}

fn set_value(attribute: &mut Attribute, value: f64) {
    attribute.value = value;
    attribute.display = display(value, attribute.percent);
}

fn merge_attributes(into: &mut Vec<Attribute>, from: &[Attribute]) {
    for attribute in from {
        match into.iter_mut().find(|a| a.field == attribute.field) {
            Some(existing) => set_value(existing, existing.value + attribute.value),
            None => into.push(attribute.clone()),
        }
    }
}

fn merge_stats(into: &mut Vec<Stat>, from: &[Stat]) {
    for stat in from {
        match into.iter_mut().find(|s| s.kind == stat.kind) {
            Some(existing) => {
                let value = existing.attribute.value + stat.attribute.value;
                set_value(&mut existing.attribute, value);
            }
            None => into.push(stat.clone()),
        }
    }
}

/// The game rounds displayed stats down.
fn display(value: f64, percent: bool) -> String {
    if percent {
        format!("{:.1}%", (value * 1000.0).floor() / 10.0)
    } else {
        format!("{}", value.floor())
    }
}

/// Fills placeholders such as `#1[i]%` (whole number) and `#2[f1]` (one decimal).
fn fill_template(template: &str, params: &[f64]) -> String {
    let mut text = template.to_string();
    for (index, param) in params.iter().enumerate() {
        let number = index + 1;
        text = text
            .replace(
                &format!("#{number}[i]%"),
                &format!("{}%", (param * 100.0).floor()),
            )
            .replace(&format!("#{number}[i]"), &format!("{}", param.floor()));
        for decimals in 1..5 {
            text = text
                .replace(
                    &format!("#{number}[f{decimals}]%"),
                    &format!("{:.decimals$}%", param * 100.0),
                )
                .replace(
                    &format!("#{number}[f{decimals}]"),
                    &format!("{param:.decimals$}"),
                );
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPARKLE: usize = 0;
    const CLARA: usize = 1;
    const AHA: usize = 2;

    /// Three real builds with the player's details removed, the first repeated as an assist,
    /// and one unknown character. `game_data.json` is the matching part of StarRailRes 4.7.
    fn fixture() -> Profile {
        let showcase = serde_json::from_str(include_str!("fixtures/showcase.json")).unwrap();
        let data = serde_json::from_str(include_str!("fixtures/game_data.json")).unwrap();
        convert(800000001, &showcase, &data, DateTime::UNIX_EPOCH)
    }

    fn totals(character: &Character) -> Vec<(&str, &str)> {
        character
            .statistics
            .iter()
            .map(|stat| (stat.field.as_str(), stat.display.as_str()))
            .collect()
    }

    /// Expected values are what Mihomo itself returned for these two builds.
    #[test]
    fn totals_match_mihomo() {
        let profile = fixture();
        assert_eq!(
            totals(&profile.characters[SPARKLE]),
            [
                ("hp", "5971"),
                ("atk", "1352"),
                ("def", "1188"),
                ("spd", "149"),
                ("crit_rate", "5.0%"),
                ("crit_dmg", "218.5%"),
                ("effect_res", "32.0%"),
                ("break_dmg", "33.6%"),
            ]
        );
        assert_eq!(
            totals(&profile.characters[CLARA]),
            [
                ("hp", "1990"),
                ("atk", "1308"),
                ("def", "608"),
                ("spd", "90"),
                ("crit_rate", "56.8%"),
                ("crit_dmg", "100.9%"),
                ("break_dmg", "22.0%"),
                ("sp_rate", "19.4%"),
                ("effect_hit", "4.3%"),
            ]
        );
    }

    #[test]
    fn eidolons_raise_levels_and_locked_traces_stay_listed() {
        let profile = fixture();
        let clara = &profile.characters[CLARA];
        let skills: Vec<_> = clara
            .skills
            .iter()
            .map(|s| (s.level, s.max_level))
            .collect();
        assert_eq!(skills, [(2, 10), (3, 15), (3, 15), (3, 15), (0, 1), (1, 1)]);
        let traces: Vec<_> = clara.skill_trees.iter().map(|t| t.level).collect();
        assert_eq!(traces[..5], [2, 3, 3, 3, 1]);
        assert_eq!(traces[5..], [0; 13]);
        assert!(clara.light_cone.is_none());
    }

    #[test]
    fn enhanced_characters_use_their_own_skills_and_traces() {
        let profile = fixture();
        let sparkle = &profile.characters[SPARKLE];
        assert!(sparkle.enhanced);
        assert_eq!(sparkle.skills[0].id, "1130601");
        assert_eq!(sparkle.skills.len(), 6);
        assert_eq!(sparkle.skill_trees[0].id, "11306001");
        assert_eq!(sparkle.skill_trees.len(), 18);
    }

    /// Aha's light cone adds 12 base speed, which the two 6% speed sets multiply:
    /// (94 + 12) * 1.12 + 45.832. enka-py computes the same.
    #[test]
    fn speed_ratios_include_base_speed_from_light_cones() {
        let profile = fixture();
        let speed = profile.characters[AHA]
            .statistics
            .iter()
            .find(|stat| stat.field == "spd")
            .unwrap();
        assert!((speed.value - 164.552).abs() < 1e-9, "{}", speed.value);
    }

    #[test]
    fn repeated_and_unknown_characters_are_dropped() {
        let profile = fixture();
        let ids: Vec<_> = profile.characters.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["1306", "1107", "1511"]);
    }

    #[test]
    fn light_cone_passives_need_a_matching_path() {
        let mut showcase: Showcase =
            serde_json::from_str(include_str!("fixtures/showcase.json")).unwrap();
        let data = serde_json::from_str(include_str!("fixtures/game_data.json")).unwrap();
        let characters = &mut showcase.detail_info.avatar_detail_list;
        characters[CLARA].equipment = characters[AHA].equipment.take();
        let profile = convert(800000001, &showcase, &data, DateTime::UNIX_EPOCH);
        let clara = &profile.characters[CLARA];
        assert!(!clara.light_cone.as_ref().unwrap().properties.is_empty());
        assert!(clara.properties.iter().all(|stat| stat.kind != "BaseSpeed"));
    }

    #[test]
    fn displayed_values_round_down() {
        assert_eq!(display(2483.999, false), "2483");
        assert_eq!(display(0.64608, true), "64.6%");
        assert_eq!(display(0.05, true), "5.0%");
    }

    #[test]
    fn templates_support_every_placeholder() {
        assert_eq!(
            fill_template(
                "#1[i]% then #2[f1]% for #3[i] turns, #4[f2]",
                &[0.5, 0.125, 2.0, 1.5]
            ),
            "50% then 12.5% for 2 turns, 1.50"
        );
    }
}
