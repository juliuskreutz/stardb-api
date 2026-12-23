//! Keep the game data that turns Enka responses into profiles.
//!
//! `stardb-gg/enka-data` generates it from the games' own files; its folder for each game is
//! copied here whenever that repository changes.

use std::{fs, path::Path};

use anyhow::Result;

use super::dimbreath::git_data;
use crate::profiles::hsr::game_data;

const REPO_URL: &str = "https://github.com/stardb-gg/enka-data";

/// Check for new data every ten minutes, retrying a failure after one.
pub async fn spawn() {
    super::spawn_periodic(
        "Enka data",
        std::time::Duration::from_secs(60 * 10),
        std::time::Duration::from_secs(60),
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
    let result = async {
        let latest = git_data::remote_head(repo_url, &clone).await?;
        if game_data::saved_revision(index_dir).is_some_and(|saved| saved == latest) {
            return Ok(());
        }
        git_data::clone_folder(repo_url, "hsr", &clone).await?;
        let revision = git_data::checkout_head(&clone).await?;
        game_data::save(&clone.join("hsr"), index_dir, &revision).await
    }
    .await;
    let cleanup = fs::remove_dir_all(&clone);
    result?;
    cleanup?;
    Ok(())
}
