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

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn git(root: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .current_dir(root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn commit(root: &Path) -> String {
        git(root, &["add", "."]);
        git(
            root,
            &[
                "-c",
                "user.name=Data Test",
                "-c",
                "user.email=data@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-m",
                "fixture",
            ],
        );
        git(root, &["rev-parse", "HEAD"])
    }

    #[actix_web::test]
    async fn updates_follow_revisions_and_keep_the_last_readable_one() {
        let scratch = std::env::temp_dir().join(format!("stardb-enka-{}", uuid::Uuid::new_v4()));
        let upstream = scratch.join("upstream");
        let index = scratch.join("cache/hsr");
        fs::create_dir_all(&upstream).unwrap();
        git(&upstream, &["init", "-b", "main"]);
        let avatars = upstream.join("hsr/fr/avatars.json");
        game_data::write_empty_index(&upstream.join("hsr"));
        let first = commit(&upstream);
        let repo = upstream.to_str().unwrap();
        let saved = || fs::read_to_string(index.join("fr/avatars.json")).unwrap();
        let only_index_left = || fs::read_dir(scratch.join("cache")).unwrap().count() == 1;

        update(&index, repo).await.unwrap();
        assert_eq!(game_data::saved_revision(&index).unwrap(), first);
        assert_eq!(saved(), "{}");
        assert!(only_index_left());

        fs::write(&avatars, "[1]").unwrap();
        commit(&upstream);
        let error = update(&index, repo).await.unwrap_err();
        assert!(format!("{error:#}").contains("avatars.json"), "{error:#}");
        assert_eq!(game_data::saved_revision(&index).unwrap(), first);
        assert_eq!(saved(), "{}");
        assert!(only_index_left());

        fs::write(&avatars, r#"{"1":{"name":"a","icon":"b"}}"#).unwrap();
        let fixed = commit(&upstream);
        update(&index, repo).await.unwrap();
        assert_eq!(game_data::saved_revision(&index).unwrap(), fixed);
        assert!(saved().contains("icon"));

        fs::remove_dir_all(&upstream).unwrap();
        assert!(update(&index, repo).await.is_err());
        assert!(saved().contains("icon"));
        assert!(only_index_left());
        fs::remove_dir_all(scratch).unwrap();
    }
}
