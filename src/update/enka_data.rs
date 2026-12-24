//! Keep the game data that turns Enka responses into profiles.
//!
//! `stardb-gg/enka-data` generates it from the games' own files; its folder for each game is
//! copied here whenever that repository changes, and its images to the static files.

use std::{fs, path::Path};

use anyhow::Result;

use super::dimbreath::git_data;
use crate::{
    enka::Game,
    profiles::{self, hsr::game_data},
};

const REPO_URL: &str = "https://github.com/stardb-gg/enka-data";

/// Saved next to the HSR data, which has its own format.
const OTHER_GAMES: [Game; 2] = [Game::Gi, Game::Zzz];

/// Check for new data every ten minutes. A failure waits as long, since each try downloads every
/// image again.
pub async fn spawn() {
    super::spawn_periodic(
        "Enka data",
        std::time::Duration::from_secs(60 * 10),
        std::time::Duration::from_secs(60 * 10),
        || update(Path::new(game_data::INDEX_DIR), REPO_URL),
    );
}

/// Save the files of a new revision from a temporary clone.
async fn update(index_dir: &Path, repo_url: &str) -> Result<()> {
    let clone = index_dir.with_extension("clone");
    // Left behind when the process stopped during a refresh.
    if clone.exists() {
        fs::remove_dir_all(&clone)?;
    }
    fs::create_dir_all(&clone)?;
    let result: Result<()> = async {
        let latest = git_data::remote_head(repo_url, &clone).await?;
        let is_saved = |dir: &Path| game_data::saved_revision(dir).as_ref() == Some(&latest);
        if is_saved(index_dir)
            && OTHER_GAMES
                .iter()
                .all(|game| is_saved(&profiles::game_data::index_dir(*game)))
        {
            return Ok(());
        }
        git_data::clone_folder(repo_url, &["hsr", "gi", "zzz", "images"], &clone).await?;
        let revision = git_data::checkout_head(&clone).await?;
        copy_folder(&clone.join("images"), Path::new("static"))?;
        game_data::save(&clone.join("hsr"), index_dir, &revision).await?;
        for game in OTHER_GAMES {
            profiles::game_data::save(&clone.join(game.folder()), game, &revision).await?;
        }
        Ok(())
    }
    .await;
    let cleanup = fs::remove_dir_all(&clone);
    result?;
    cleanup?;
    Ok(())
}

fn copy_folder(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let target = target.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}
