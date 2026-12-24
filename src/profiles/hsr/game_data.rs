//! Index files used to turn ids into names, icons and numbers.
//!
//! `update::enka_data` saves them. They are read from disk on first use and again after each
//! save. Image paths follow the file names of `static/StarRailResWebp`.

use std::{
    collections::HashMap,
    fs, path,
    sync::{Arc, LazyLock},
};

use actix_web::web;
use anyhow::{Context, Result};
use futures::lock::Mutex;
use indexmap::IndexMap;
use serde::{de::DeserializeOwned, Deserialize};
use strum::IntoEnumIterator;

use crate::Language;

/// Where the index files are kept: `shared`, and one folder per language.
pub const INDEX_DIR: &str = "cache/enka_data/hsr";

/// Names the revision the saved files come from.
pub const REVISION_FILE: &str = "revision";

pub type Index<T> = HashMap<String, T>;

#[derive(Deserialize)]
pub struct Growth {
    pub base: f64,
    pub step: f64,
}

#[derive(Deserialize)]
pub struct Promotions {
    /// One entry per ascension; keys are property fields such as `hp`, in the order stats
    /// are listed in.
    pub values: Vec<IndexMap<String, Growth>>,
}

#[derive(Deserialize)]
pub struct Bonus {
    #[serde(rename = "type")]
    pub kind: String,
    pub value: f64,
}

#[derive(Deserialize)]
pub struct LevelUp {
    pub id: String,
    pub num: i32,
}

#[derive(Deserialize)]
pub struct Rank {
    pub icon: String,
    pub level_up_skills: Vec<LevelUp>,
}

#[derive(Deserialize)]
pub struct SkillTreeLevel {
    pub properties: Vec<Bonus>,
}

#[derive(Deserialize)]
pub struct SkillTree {
    pub anchor: String,
    pub max_level: i32,
    pub icon: String,
    pub pre_points: Vec<String>,
    pub level_up_skills: Vec<LevelUp>,
    pub levels: Vec<SkillTreeLevel>,
}

#[derive(Deserialize)]
pub struct LightConeRank {
    pub properties: Vec<Vec<Bonus>>,
}

#[derive(Deserialize)]
pub struct Affix {
    pub property: String,
    pub base: f64,
    pub step: f64,
}

#[derive(Deserialize)]
pub struct AffixGroup {
    pub affixes: Index<Affix>,
}

#[derive(Deserialize)]
pub struct Character {
    pub name: String,
    pub rarity: i32,
    pub path: String,
    pub element: String,
    pub ranks: Vec<String>,
    pub skills: Vec<String>,
    pub skill_trees: Vec<String>,
    pub icon: String,
    pub preview: String,
    pub portrait: String,
}

#[derive(Deserialize)]
pub struct Skill {
    pub name: String,
    pub max_level: i32,
    pub element: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub type_text: String,
    pub effect: String,
    pub effect_text: String,
    pub simple_desc: String,
    pub desc: String,
    pub params: Vec<Vec<f64>>,
    pub icon: Option<String>,
}

#[derive(Deserialize)]
pub struct LightCone {
    pub name: String,
    pub rarity: i32,
    pub path: String,
    pub icon: String,
    pub preview: String,
    pub portrait: String,
}

#[derive(Deserialize)]
pub struct Relic {
    pub set_id: String,
    pub name: String,
    pub rarity: i32,
    pub main_affix_id: String,
    pub sub_affix_id: String,
    pub icon: String,
}

#[derive(Deserialize)]
pub struct RelicSet {
    pub name: String,
    /// Two-piece effect, then the four-piece effect where the set has one.
    pub desc: Vec<String>,
    pub properties: Vec<Vec<Bonus>>,
    pub icon: String,
}

#[derive(Deserialize)]
pub struct Property {
    pub name: String,
    pub field: String,
    pub ratio: bool,
    pub percent: bool,
    pub order: i32,
    pub icon: Option<String>,
}

#[derive(Deserialize)]
pub struct Element {
    pub name: String,
    pub color: String,
    pub icon: String,
}

#[derive(Deserialize)]
pub struct Path {
    pub name: String,
    pub icon: String,
}

#[derive(Deserialize)]
pub struct Avatar {
    pub name: String,
    pub icon: String,
}

/// Numbers and icons that are identical in every language, so they are held once.
#[cfg_attr(test, derive(Deserialize))]
pub struct Shared {
    pub ranks: Index<Rank>,
    pub skill_trees: Index<SkillTree>,
    pub promotions: Index<Promotions>,
    pub light_cone_promotions: Index<Promotions>,
    pub light_cone_ranks: Index<LightConeRank>,
    pub main_affixes: Index<AffixGroup>,
    pub sub_affixes: Index<AffixGroup>,
}

/// Files containing translated text.
#[cfg_attr(test, derive(Deserialize))]
pub struct Localized {
    pub characters: Index<Character>,
    pub skills: Index<Skill>,
    pub light_cones: Index<LightCone>,
    pub relics: Index<Relic>,
    pub relic_sets: Index<RelicSet>,
    pub properties: Index<Property>,
    pub elements: Index<Element>,
    pub paths: Index<Path>,
    pub avatars: Index<Avatar>,
}

impl Localized {
    /// The property that names a field: several share one (`BaseHP`, `HPDelta`,
    /// `HPAddedRatio` are all `hp`) and the first in game order is the plain stat.
    pub fn property_for_field(&self, field: &str) -> Option<&Property> {
        self.properties
            .values()
            .filter(|property| property.field == field)
            .min_by_key(|property| property.order)
    }
}

#[cfg_attr(test, derive(Deserialize))]
pub struct GameData {
    pub shared: Arc<Shared>,
    pub localized: Arc<Localized>,
}

#[derive(Default)]
struct Loaded {
    shared: Option<Arc<Shared>>,
    localized: HashMap<Language, Arc<Localized>>,
}

/// Held while reading and while replacing the files, so a reader never sees two revisions mixed.
static LOADED: LazyLock<Mutex<Loaded>> = LazyLock::new(Default::default);

/// Returns game data for a language, reading it from disk on first use. Fails until
/// `update::enka_data` has saved the files once.
pub async fn load(language: Language) -> Result<GameData> {
    let mut loaded = LOADED.lock().await;
    let shared = match &loaded.shared {
        Some(shared) => shared.clone(),
        None => {
            let shared = web::block(|| read_shared(path::Path::new(INDEX_DIR))).await??;
            loaded.shared.insert(Arc::new(shared)).clone()
        }
    };
    let localized = match loaded.localized.get(&language) {
        Some(localized) => localized.clone(),
        None => {
            let read = move || read_localized(path::Path::new(INDEX_DIR), language);
            let localized = Arc::new(web::block(read).await??);
            loaded.localized.insert(language, localized.clone());
            localized
        }
    };
    Ok(GameData { shared, localized })
}

/// The revision of the saved files, or None when there is no complete set.
pub fn saved_revision(index_dir: &path::Path) -> Option<String> {
    fs::read_to_string(index_dir.join(REVISION_FILE)).ok()
}

/// Moves `source` in place of the saved files; profiles use it from the next load on.
/// Every file must be readable first, so a format change upstream leaves the old set in place.
pub async fn save(source: &path::Path, index_dir: &path::Path, revision: &str) -> Result<()> {
    read_shared(source)?;
    for language in Language::iter() {
        read_localized(source, language)?;
    }

    fs::write(source.join(REVISION_FILE), revision)?;

    let mut loaded = LOADED.lock().await;
    if index_dir.exists() {
        fs::remove_dir_all(index_dir)?;
    }
    fs::rename(source, index_dir)?;
    *loaded = Loaded::default();
    Ok(())
}

fn read_shared(index_dir: &path::Path) -> Result<Shared> {
    let dir = index_dir.join("shared");
    Ok(Shared {
        ranks: read(&dir, "character_ranks")?,
        skill_trees: read(&dir, "character_skill_trees")?,
        promotions: read(&dir, "character_promotions")?,
        light_cone_promotions: read(&dir, "light_cone_promotions")?,
        light_cone_ranks: read(&dir, "light_cone_ranks")?,
        main_affixes: read(&dir, "relic_main_affixes")?,
        sub_affixes: read(&dir, "relic_sub_affixes")?,
    })
}

fn read_localized(index_dir: &path::Path, language: Language) -> Result<Localized> {
    let dir = index_dir.join(language.to_string());
    Ok(Localized {
        characters: read(&dir, "characters")?,
        skills: read(&dir, "character_skills")?,
        light_cones: read(&dir, "light_cones")?,
        relics: read(&dir, "relics")?,
        relic_sets: read(&dir, "relic_sets")?,
        properties: read(&dir, "properties")?,
        elements: read(&dir, "elements")?,
        paths: read(&dir, "paths")?,
        avatars: read(&dir, "avatars")?,
    })
}

fn read<T: DeserializeOwned>(dir: &path::Path, name: &str) -> Result<T> {
    let path = dir.join(format!("{name}.json"));
    let bytes = fs::read(&path).with_context(|| path.display().to_string())?;
    serde_json::from_slice(&bytes).with_context(|| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[actix_web::test]
    async fn unreadable_data_leaves_the_saved_files_in_place() {
        let scratch = std::env::temp_dir().join(format!("stardb-enka-{}", uuid::Uuid::new_v4()));
        let (source, index) = (scratch.join("source"), scratch.join("index"));
        fs::create_dir_all(source.join("shared")).unwrap();
        fs::write(source.join("shared/character_ranks.json"), "[1]").unwrap();
        fs::create_dir_all(&index).unwrap();
        fs::write(index.join(REVISION_FILE), "old").unwrap();

        let error = save(&source, &index, "new").await.unwrap_err();
        assert!(format!("{error:#}").contains("character_ranks.json"));
        assert_eq!(saved_revision(&index).unwrap(), "old");
        fs::remove_dir_all(scratch).unwrap();
    }
}
