//! GitHub release resolution, download, decompression, and installation.

use std::{
    fmt,
    fs::{self, File},
    io::{self, BufReader, Read, Write},
    path::Path,
    sync::{Arc, RwLock},
    time::{Duration, Instant},
};

use flate2::read::GzDecoder;
use reqwest::blocking::Client;
use serde::Deserialize;
use zip::ZipArchive;

use super::{
    mihomo_path,
    platform::{MihomoPlatform, PlatformError},
    DownloadProgress,
};

const GITHUB_API_LATEST: &str = "https://api.github.com/repos/MetaCubeX/mihomo/releases/latest";
const GITHUB_API_RELEASES: &str = "https://api.github.com/repos/MetaCubeX/mihomo/releases";

/// Errors that can occur during download or installation.
#[derive(Debug)]
pub enum DownloadError {
    Platform(PlatformError),
    Request(reqwest::Error),
    Api(String),
    AssetNotFound(String),
    Io(io::Error),
    Decompress(String),
}

impl fmt::Display for DownloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DownloadError::Platform(e) => write!(f, "platform detection failed: {e}"),
            DownloadError::Request(e) => write!(f, "network request failed: {e}"),
            DownloadError::Api(e) => write!(f, "GitHub API error: {e}"),
            DownloadError::AssetNotFound(name) => write!(f, "release asset not found: {name}"),
            DownloadError::Io(e) => write!(f, "file system error: {e}"),
            DownloadError::Decompress(e) => write!(f, "decompression failed: {e}"),
        }
    }
}

impl std::error::Error for DownloadError {}

impl From<PlatformError> for DownloadError {
    fn from(value: PlatformError) -> Self {
        DownloadError::Platform(value)
    }
}

impl From<reqwest::Error> for DownloadError {
    fn from(value: reqwest::Error) -> Self {
        DownloadError::Request(value)
    }
}

impl From<io::Error> for DownloadError {
    fn from(value: io::Error) -> Self {
        DownloadError::Io(value)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
    pub assets: Vec<Asset>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
}

/// Fetches the latest release metadata from GitHub.
fn fetch_latest_release(client: &Client) -> Result<Release, DownloadError> {
    let response = client
        .get(GITHUB_API_LATEST)
        .header("User-Agent", "ClashHub")
        .send()?;

    if !response.status().is_success() {
        return Err(DownloadError::Api(format!("HTTP {}", response.status())));
    }

    let release: Release = response.json()?;
    Ok(release)
}

/// Fetches the latest stable release tag from GitHub.
pub fn fetch_latest_release_tag() -> Result<String, DownloadError> {
    let client = Client::builder().timeout(Duration::from_secs(30)).build()?;
    fetch_latest_release(&client).map(|release| release.tag_name)
}

/// Fetches every non-draft release, following GitHub's pagination.
pub fn fetch_all_releases() -> Result<Vec<Release>, DownloadError> {
    let client = Client::builder().timeout(Duration::from_secs(60)).build()?;
    let mut releases = Vec::new();
    let mut page = 1;

    loop {
        let response = client
            .get(GITHUB_API_RELEASES)
            .query(&[("per_page", "100"), ("page", &page.to_string())])
            .header("User-Agent", "ClashHub")
            .send()?;
        if !response.status().is_success() {
            return Err(DownloadError::Api(format!("HTTP {}", response.status())));
        }

        let batch: Vec<Release> = response.json()?;
        let is_last_page = batch.len() < 100;
        releases.extend(batch.into_iter().filter(|release| !release.draft));
        if is_last_page {
            break;
        }
        page += 1;
    }

    Ok(releases)
}

/// Finds the matching asset in the release.
fn find_asset<'a>(
    release: &'a Release,
    platform: &MihomoPlatform,
) -> Result<&'a Asset, DownloadError> {
    // The asset the processor can run is the first one; the ones below it
    // are the fallbacks, so a release that has no asset of that level is still
    // usable.
    let names = platform.asset_names(&release.tag_name);
    for name in &names {
        if let Some(asset) = release.assets.iter().find(|asset| &asset.name == name) {
            return Ok(asset);
        }
    }
    Err(DownloadError::AssetNotFound(names.join(", ")))
}

/// Downloads the asset at `url` to `temp_path`, reporting progress via `progress`.
fn download_asset(
    client: &Client,
    url: &str,
    total: Option<u64>,
    temp_path: &Path,
    progress: &Arc<RwLock<DownloadProgress>>,
) -> Result<(), DownloadError> {
    let mut response = client.get(url).header("User-Agent", "ClashHub").send()?;

    let total = total.or_else(|| response.content_length());

    let mut file = File::create(temp_path)?;
    let mut buffer = [0u8; 64 * 1024];
    let mut downloaded: u64 = 0;
    let mut speed_started_at = Instant::now();
    let mut speed_started_bytes = 0;

    loop {
        let n = response.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n])?;
        downloaded += n as u64;
        if let Ok(mut p) = progress.write() {
            let elapsed = speed_started_at.elapsed();
            if elapsed >= Duration::from_millis(500) {
                p.bytes_per_second =
                    (downloaded - speed_started_bytes) as f64 / elapsed.as_secs_f64();
                speed_started_at = Instant::now();
                speed_started_bytes = downloaded;
            }
            p.downloaded = downloaded;
            p.total = total;
        }
    }

    file.flush()?;
    Ok(())
}

/// Decompresses the downloaded archive and writes the binary to `mihomo_path`.
fn install_from_archive(
    archive_path: &Path,
    platform: &MihomoPlatform,
    destination: &Path,
) -> Result<(), DownloadError> {
    if platform.archive_extension() == "zip" {
        install_from_zip(
            archive_path,
            &platform.binary_name_in_archive(),
            destination,
        )
    } else {
        install_from_gz(archive_path, destination)
    }
}

fn install_from_gz(gz_path: &Path, destination: &Path) -> Result<(), DownloadError> {
    let input = File::open(gz_path)?;
    let mut decoder = GzDecoder::new(BufReader::new(input));
    let mut output = File::create(destination)?;
    io::copy(&mut decoder, &mut output)?;
    Ok(())
}

fn install_from_zip(
    zip_path: &Path,
    entry_name: &str,
    destination: &Path,
) -> Result<(), DownloadError> {
    let input = File::open(zip_path)?;
    let mut archive = ZipArchive::new(BufReader::new(input))
        .map_err(|e| DownloadError::Decompress(e.to_string()))?;

    // The release names the file after the asset, so the name is looked for
    // first. A release that names it another way still puts the executable
    // alone in the archive, so that file is used.
    let index = match archive_index_of(&mut archive, entry_name) {
        Some(index) => index,
        None => archive_index_of_first_file(&mut archive).ok_or_else(|| {
            DownloadError::Decompress(format!(
                "the archive has no file, {entry_name} is not in it"
            ))
        })?,
    };

    let mut entry = archive
        .by_index(index)
        .map_err(|e| DownloadError::Decompress(e.to_string()))?;

    let mut output = File::create(destination)?;
    io::copy(&mut entry, &mut output)?;
    Ok(())
}

/// The index of the file with the given name in the archive.
fn archive_index_of<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
) -> Option<usize> {
    for index in 0..archive.len() {
        let entry = archive.by_index(index).ok()?;
        if entry.name() == name {
            return Some(index);
        }
    }
    None
}

/// The index of the first file of the archive.
///
/// The folders of the archive and the files of macOS are left out: they are
/// not the executable.
fn archive_index_of_first_file<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
) -> Option<usize> {
    for index in 0..archive.len() {
        let entry = archive.by_index(index).ok()?;
        if entry.is_dir() || entry.name().starts_with("__MACOSX/") {
            continue;
        }
        return Some(index);
    }
    None
}

/// Sets executable permissions on Unix systems.
#[cfg(unix)]
fn set_executable(path: &Path) -> Result<(), DownloadError> {
    use std::os::unix::fs::PermissionsExt;

    let mut perms = fs::metadata(path)?.permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms)?;
    Ok(())
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) -> Result<(), DownloadError> {
    Ok(())
}

/// Downloads and installs the latest mihomo core for the current platform.
///
/// Progress is written to the shared `progress` value. On success the
/// release tag (e.g. `v1.19.33`) is returned.
pub fn download_and_install(
    progress: Arc<RwLock<DownloadProgress>>,
) -> Result<String, DownloadError> {
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()?;

    let release = fetch_latest_release(&client)?;
    download_release(&client, &release, progress)
}

/// Downloads and installs a selected mihomo release for the current platform.
pub fn download_and_install_release(
    release: &Release,
    progress: Arc<RwLock<DownloadProgress>>,
) -> Result<String, DownloadError> {
    let client = Client::builder()
        .timeout(Duration::from_secs(300))
        .build()?;
    download_release(&client, release, progress)
}

fn download_release(
    client: &Client,
    release: &Release,
    progress: Arc<RwLock<DownloadProgress>>,
) -> Result<String, DownloadError> {
    let platform = MihomoPlatform::current()?;
    let asset = find_asset(release, &platform)?;

    if let Ok(mut p) = progress.write() {
        p.total = Some(asset.size);
        p.version = release.tag_name.clone();
    }

    let core_dir = super::core_dir()?;
    fs::create_dir_all(&core_dir)?;

    let temp_path = core_dir.join("mihomo.tmp");
    let destination = mihomo_path()?;

    let result = download_asset(
        client,
        &asset.browser_download_url,
        Some(asset.size),
        &temp_path,
        &progress,
    )
    .and_then(|_| install_from_archive(&temp_path, &platform, &destination))
    .and_then(|_| set_executable(&destination))
    .map(|_| release.tag_name.clone());

    if temp_path.exists() {
        fs::remove_file(&temp_path).ok();
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory of the test, gone when the test is done.
    fn temporary_directory(name: &str) -> std::path::PathBuf {
        let directory =
            std::env::temp_dir().join(format!("clashhub-zip-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    /// Writes an archive with one file in it.
    fn write_zip(path: &Path, name: &str, content: &[u8]) {
        let file = File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(content).unwrap();
        writer.finish().unwrap();
    }

    /// The file of the archive is installed even when the release names it
    /// another way than the program expects.
    #[test]
    fn a_file_with_another_name_is_installed_anyway() {
        let directory = temporary_directory("other-name");
        let archive = directory.join("mihomo.zip");
        let destination = directory.join("mihomo.exe");
        write_zip(&archive, "mihomo-windows-amd64-v3.exe", b"the core");

        install_from_zip(&archive, "mihomo.exe", &destination).unwrap();

        assert_eq!(fs::read(&destination).unwrap(), b"the core");
        let _ = fs::remove_dir_all(directory);
    }

    /// The file with the expected name is installed.
    #[test]
    fn the_file_with_the_expected_name_is_installed() {
        let directory = temporary_directory("expected-name");
        let archive = directory.join("mihomo.zip");
        let destination = directory.join("mihomo.exe");
        write_zip(&archive, "mihomo-windows-amd64-v3.exe", b"the core");

        install_from_zip(&archive, "mihomo-windows-amd64-v3.exe", &destination).unwrap();

        assert_eq!(fs::read(&destination).unwrap(), b"the core");
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn parse_release_json() {
        let json = r#"{
            "tag_name": "v1.19.33",
            "body": "Bug fixes",
            "prerelease": true,
            "draft": false,
            "assets": [
                {
                    "name": "mihomo-darwin-arm64-v1.19.33.gz",
                    "browser_download_url": "https://example.com/darwin.gz",
                    "size": 12345
                }
            ]
        }"#;

        let release: Release = serde_json::from_str(json).unwrap();
        assert_eq!(release.tag_name, "v1.19.33");
        assert_eq!(release.body.as_deref(), Some("Bug fixes"));
        assert!(release.prerelease);
        assert_eq!(release.assets.len(), 1);
        assert_eq!(release.assets[0].name, "mihomo-darwin-arm64-v1.19.33.gz");
    }

    #[test]
    fn find_asset_matches() {
        let release = Release {
            tag_name: "v1.19.33".to_string(),
            body: None,
            prerelease: false,
            draft: false,
            assets: vec![
                Asset {
                    name: "mihomo-linux-amd64-v3-v1.19.33.gz".to_string(),
                    browser_download_url: "https://example.com/linux.gz".to_string(),
                    size: 100,
                },
                Asset {
                    name: "mihomo-darwin-arm64-v1.19.33.gz".to_string(),
                    browser_download_url: "https://example.com/darwin.gz".to_string(),
                    size: 200,
                },
            ],
        };

        let platform = MihomoPlatform {
            os: "darwin",
            arch: "arm64",
            level: None,
        };
        let asset = find_asset(&release, &platform).unwrap();
        assert_eq!(asset.size, 200);
    }

    /// A release without the asset of the level of the processor still works:
    /// the asset of a lower level is used.
    #[test]
    fn a_release_without_the_best_asset_uses_the_one_below_it() {
        let release = Release {
            tag_name: "v1.19.34".to_string(),
            body: None,
            prerelease: false,
            draft: false,
            assets: vec![Asset {
                name: "mihomo-windows-amd64-v2-v1.19.34.zip".to_string(),
                browser_download_url: "https://example.com/v2.zip".to_string(),
                size: 100,
            }],
        };
        let platform = MihomoPlatform {
            os: "windows",
            arch: "amd64",
            level: Some("v3"),
        };
        let asset = find_asset(&release, &platform).unwrap();
        assert_eq!(asset.name, "mihomo-windows-amd64-v2-v1.19.34.zip");
    }

    #[test]
    fn find_asset_missing() {
        let release = Release {
            tag_name: "v1.19.33".to_string(),
            body: None,
            prerelease: false,
            draft: false,
            assets: vec![],
        };
        let platform = MihomoPlatform {
            os: "darwin",
            arch: "arm64",
            level: None,
        };
        assert!(find_asset(&release, &platform).is_err());
    }
}
