//! Index files used to turn ids into names, icons and numbers.
//!
//! `update::enka_data` saves them. They are read from disk on first use and again after each
//! save. Image paths follow the file names of `static/StarRailResWebp`.

use std::{
    collections::HashMap,
    fmt, fs,
    marker::PhantomData,
    path,
    sync::{Arc, LazyLock},
};

use actix_web::web;
use anyhow::{Context, Result};
use futures::lock::Mutex;
use serde::{
    de::{DeserializeOwned, MapAccess, Visitor},
    Deserialize, Deserializer,
};
use strum::IntoEnumIterator;

use crate::Language;

/// Where the index files are kept: `shared`, and one folder per language.
pub const INDEX_DIR: &str = "cache/enka_data/hsr";

/// Names the revision the saved files come from; written last, so its presence means the
/// set is complete.
const REVISION_FILE: &str = "revision";

pub type Index<T> = HashMap<String, T>;

/// A JSON object in file order, which decides the order stats are listed in.
pub struct Ordered<T>(pub Vec<(String, T)>);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Ordered<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct OrderedVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for OrderedVisitor<T> {
            type Value = Ordered<T>;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    entries.push(entry);
                }
                Ok(Ordered(entries))
            }
        }

        deserializer.deserialize_map(OrderedVisitor(PhantomData))
    }
}

#[derive(Deserialize)]
pub struct Growth {
    pub base: f64,
    pub step: f64,
}

#[derive(Deserialize)]
pub struct Promotions {
    /// One entry per ascension; keys are property fields such as `hp`.
    pub values: Vec<Ordered<Growth>>,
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

/// Replaces the saved files with those in `source`; profiles use them from the next load on.
/// Every file must be readable first, so a format change upstream leaves the old set in place.
pub async fn save(source: &path::Path, index_dir: &path::Path, revision: &str) -> Result<()> {
    read_shared(source)?;
    for language in Language::iter() {
        read_localized(source, language)?;
    }

    let staged = index_dir.with_extension("new");
    remove_dir(&staged)?;
    let copy = |dir: &str, name: &str| -> Result<()> {
        let file = format!("{dir}/{name}.json");
        fs::create_dir_all(staged.join(dir))?;
        fs::copy(source.join(&file), staged.join(&file)).with_context(|| file)?;
        Ok(())
    };
    for name in SHARED_FILES {
        copy(SHARED_DIR, name)?;
    }
    for language in Language::iter() {
        for name in LOCALIZED_FILES {
            copy(&language.to_string(), name)?;
        }
    }
    fs::write(staged.join(REVISION_FILE), revision)?;

    let mut loaded = LOADED.lock().await;
    remove_dir(index_dir)?;
    fs::rename(&staged, index_dir)?;
    *loaded = Loaded::default();
    Ok(())
}

fn remove_dir(path: &path::Path) -> Result<()> {
    if path.exists() {
        fs::remove_dir_all(path)?;
    }
    Ok(())
}

const SHARED_DIR: &str = "shared";
const SHARED_FILES: [&str; 7] = [
    "character_ranks",
    "character_skill_trees",
    "character_promotions",
    "light_cone_promotions",
    "light_cone_ranks",
    "relic_main_affixes",
    "relic_sub_affixes",
];
const LOCALIZED_FILES: [&str; 9] = [
    "characters",
    "character_skills",
    "light_cones",
    "relics",
    "relic_sets",
    "properties",
    "elements",
    "paths",
    "avatars",
];

fn read_shared(index_dir: &path::Path) -> Result<Shared> {
    let dir = index_dir.join(SHARED_DIR);
    let [ranks, skill_trees, promotions, light_cone_promotions, light_cone_ranks, main_affixes, sub_affixes] =
        SHARED_FILES;
    Ok(Shared {
        ranks: read(&dir, ranks)?,
        skill_trees: read(&dir, skill_trees)?,
        promotions: read(&dir, promotions)?,
        light_cone_promotions: read(&dir, light_cone_promotions)?,
        light_cone_ranks: read(&dir, light_cone_ranks)?,
        main_affixes: read(&dir, main_affixes)?,
        sub_affixes: read(&dir, sub_affixes)?,
    })
}

fn read_localized(index_dir: &path::Path, language: Language) -> Result<Localized> {
    let dir = index_dir.join(language.to_string());
    let [characters, skills, light_cones, relics, relic_sets, properties, elements, paths, avatars] =
        LOCALIZED_FILES;
    Ok(Localized {
        characters: read(&dir, characters)?,
        skills: read(&dir, skills)?,
        light_cones: read(&dir, light_cones)?,
        relics: read(&dir, relics)?,
        relic_sets: read(&dir, relic_sets)?,
        properties: read(&dir, properties)?,
        elements: read(&dir, elements)?,
        paths: read(&dir, paths)?,
        avatars: read(&dir, avatars)?,
    })
}

fn read<T: DeserializeOwned>(dir: &path::Path, name: &str) -> Result<T> {
    let path = dir.join(format!("{name}.json"));
    let bytes = fs::read(&path).with_context(|| path.display().to_string())?;
    serde_json::from_slice(&bytes).with_context(|| path.display().to_string())
}

/// Writes a complete, empty index.
#[cfg(test)]
pub fn write_empty_index(index: &path::Path) {
    let write = |dir: &str, names: &[&str]| {
        fs::create_dir_all(index.join(dir)).unwrap();
        for name in names {
            fs::write(index.join(dir).join(format!("{name}.json")), "{}").unwrap();
        }
    };
    write(SHARED_DIR, &SHARED_FILES);
    for language in Language::iter() {
        write(&language.to_string(), &LOCALIZED_FILES);
    }
}
