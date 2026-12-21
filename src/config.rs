//! The app's names and where its files live.
//!
//! Debug builds run as a separate "anticenter-dev" app with a data folder of
//! their own, so developing never touches the history or the passwords of an
//! installed copy.

use anyhow::{Context, Result};
use directories::ProjectDirs;
use std::path::{Path, PathBuf};

/// The name in the title and in the texts of the window (spec AC1).
pub const PRODUCT_NAME: &str = "Anticenter";

/// The public repository, which the source code and the licenses of the About
/// page lead to.
pub const REPOSITORY_ADDRESS: &str = "https://github.com/Nickbur/anticenter";
pub const LICENSE_ADDRESS: &str = "https://github.com/Nickbur/anticenter/blob/main/LICENSE-MIT";

/// The name of folders, the log and identifiers.
pub const APP_NAME: &str = if cfg!(debug_assertions) {
    "anticenter-dev"
} else {
    "anticenter"
};

/// The log of release builds (debug builds log to the console).
pub fn log_path(data_dir: &Path) -> PathBuf {
    data_dir.join("anticenter.log")
}

/// Where the windows stood when they were closed.
pub fn window_path(data_dir: &Path) -> PathBuf {
    data_dir.join("window.json")
}

/// The per-user data folder, created if missing.
pub fn data_dir() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("net", "burakov", APP_NAME)
        .context("the system names no folder for the data of apps")?;
    let dir = dirs.data_dir();
    std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    Ok(dir.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_debug_build_keeps_its_files_apart() {
        let log = log_path(Path::new("data"));
        assert_eq!(log, Path::new("data").join("anticenter.log"));
        assert_eq!(
            window_path(Path::new("data")),
            Path::new("data").join("window.json")
        );
        assert_eq!(APP_NAME, "anticenter-dev");
    }
}
