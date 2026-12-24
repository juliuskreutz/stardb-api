//! Index files that turn Genshin and ZZZ ids into names, icons and numbers. HSR has its own typed
//! ones in [`super::hsr::game_data`].

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
};

use actix_web::web;
use anyhow::{Context, Result};
use futures::lock::Mutex;
use serde_json::{Map, Value};
use strum::IntoEnumIterator;

use super::hsr::game_data::REVISION_FILE;
use crate::{enka::Game, Language};

/// Each file is one field, named after it. Looking up an unknown id gives null.
pub struct GameData {
    pub shared: Value,
    pub localized: Value,
}

type Loaded = HashMap<(Game, Language), Arc<GameData>>;

/// Held while reading and while replacing the files, so a reader never sees two revisions mixed.
static LOADED: LazyLock<Mutex<Loaded>> = LazyLock::new(Default::default);

/// Where `update::enka_data` keeps the files: `shared`, and one folder per language.
pub fn index_dir(game: Game) -> PathBuf {
    Path::new("cache/enka_data").join(game.folder())
}

pub async fn load(game: Game, language: Language) -> Result<Arc<GameData>> {
    let mut loaded = LOADED.lock().await;
    if let Some(data) = loaded.get(&(game, language)) {
        return Ok(data.clone());
    }
    let data = Arc::new(web::block(move || read(&index_dir(game), language)).await??);
    loaded.insert((game, language), data.clone());
    Ok(data)
}

/// Moves `source` in place of the saved files, once every file in it was readable.
pub async fn save(source: &Path, game: Game, revision: &str) -> Result<()> {
    for language in Language::iter() {
        read(source, language)?;
    }
    fs::write(source.join(REVISION_FILE), revision)?;

    let index_dir = index_dir(game);
    let mut loaded = LOADED.lock().await;
    if index_dir.exists() {
        fs::remove_dir_all(&index_dir)?;
    }
    fs::rename(source, &index_dir)?;
    loaded.retain(|(loaded_game, _), _| *loaded_game != game);
    Ok(())
}

fn read(index_dir: &Path, language: Language) -> Result<GameData> {
    Ok(GameData {
        shared: read_folder(&index_dir.join("shared"))?,
        localized: read_folder(&index_dir.join(language.to_string()))?,
    })
}

fn read_folder(dir: &Path) -> Result<Value> {
    let mut files = Map::new();
    for entry in fs::read_dir(dir).with_context(|| dir.display().to_string())? {
        let path = entry?.path();
        let content = serde_json::from_slice(&fs::read(&path)?)
            .with_context(|| path.display().to_string())?;
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        files.insert(name.into_owned(), content);
    }
    Ok(Value::Object(files))
}
