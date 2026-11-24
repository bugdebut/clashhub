//! The check for a new version of the program itself.
//!
//! The releases of the program are read from GitHub ✓: the repository is
//! named in the program configuration ✓ (`update-repository` ✓), so the
//! program can be pointed at another repository ✓.
//!
//! The check runs on a thread of its own ✓, so the interface does not wait
//! for the network ✓. A network that does not answer ✓ is not an error ✓:
//! the page then says that nothing was found ✓.

use std::time::Duration;

use reqwest::blocking::Client;
use serde::Deserialize;

/// The repository the releases are published in ✓.
///
/// The configuration can name another one ✓; this is the one the program
/// falls back to ✓.
pub const DEFAULT_REPOSITORY: &str = "yanet-clash/yanet-clash";

/// The newest release of the program ✓.
///
/// The tag of the release ✓ (`v0.2.0` ✓ or `0.2.0` ✓) is what is wanted ✓.
pub fn fetch_latest_tag(repository: &str) -> Result<String, String> {
    let owner_and_name = repository.trim();
    if owner_and_name.is_empty() {
        return Err("没有写发布新版的仓库".to_string());
    }
    let url = format!("https://api.github.com/repos/{owner_and_name}/releases/latest");
    let client = Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|error| error.to_string())?;
    let response = client
        .get(&url)
        .header("User-Agent", "yanet-clash")
        .send()
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
    }
    let release: Release = response.json().map_err(|error| error.to_string())?;
    Ok(release.tag_name)
}

/// The page of the releases ✓.
///
/// The page is opened in the browser of the system ✓ when there is a new
/// version ✓.
pub fn releases_page(repository: &str) -> String {
    format!("https://github.com/{}/releases", repository.trim())
}

/// The newest release of a repository ✓.
#[derive(Clone, Debug, Deserialize)]
struct Release {
    tag_name: String,
}

/// The state of the check for a new version of the program ✓.
#[derive(Clone, Debug, Default)]
pub struct UpdateState {
    /// Whether the check is running ✓.
    pub checking: bool,
    /// The version that is newer ✓ — when there is one ✓.
    pub available: Option<String>,
    /// What the check said ✓.
    ///
    /// A network that does not answer ✓ is not a failure ✓: the page then
    /// says that nothing was found ✓.
    pub message: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_of_the_releases_is_the_page_of_the_repository() {
        assert_eq!(
            releases_page("owner/name"),
            "https://github.com/owner/name/releases"
        );
    }

    #[test]
    fn a_repository_without_a_name_is_refused() {
        assert!(fetch_latest_tag("  ").is_err());
    }
}
