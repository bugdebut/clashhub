//! GitHub release resolution, download, decompression, and installation.

use std::{
    fmt,
    fs::{self, File},
    io::{self, BufReader, Read, Write},
    path::{Path, PathBuf},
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

/// How long the core's file is retried while something else holds it.
///
/// Windows does not let a running program be written over (os error 32) until
/// the program has ended; a virus scanner or the version check may hold the
/// file for a moment as well. The wait is bounded, so a file that stays busy
/// is reported instead of waited for forever.
const REPLACE_TIMEOUT: Duration = Duration::from_secs(20);

/// How long between two tries at replacing the core's file.
const REPLACE_RETRY: Duration = Duration::from_millis(200);

/// Errors that can occur during download or installation.
#[derive(Debug)]
pub enum DownloadError {
    Platform(PlatformError),
    Request(reqwest::Error),
    Api(String),
    AssetNotFound(String),
    Io(io::Error),
    Decompress(String),
    /// The installed core could not be replaced: something holds its file.
    Busy {
        path: PathBuf,
        error: String,
    },
}

/// What installing a release did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallOutcome {
    /// The tag of the release that was installed.
    pub version: String,
    /// Whether the core that was running was stopped to replace its file.
    ///
    /// The caller starts the core again: the new version takes effect at once,
    /// and a failed install does not cost the user the core they had.
    pub stopped_core: bool,
}

/// Why installing a release failed.
#[derive(Debug)]
pub struct InstallFailure {
    pub error: DownloadError,
    /// Whether the core that was running was stopped on the way.
    ///
    /// A failure before the stop leaves the core untouched: it is not started
    /// again, because it never stopped.
    pub stopped_core: bool,
}

impl fmt::Display for InstallFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.error)
    }
}

impl From<DownloadError> for InstallFailure {
    fn from(error: DownloadError) -> Self {
        Self {
            error,
            stopped_core: false,
        }
    }
}

impl From<io::Error> for InstallFailure {
    fn from(error: io::Error) -> Self {
        DownloadError::Io(error).into()
    }
}

impl From<PlatformError> for InstallFailure {
    fn from(error: PlatformError) -> Self {
        DownloadError::Platform(error).into()
    }
}

impl From<reqwest::Error> for InstallFailure {
    fn from(error: reqwest::Error) -> Self {
        DownloadError::Request(error).into()
    }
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
            // The file says what is wrong and what to do about it: a bare
            // "os error 32" tells the user nothing.
            DownloadError::Busy { path, error } => write!(
                f,
                "内核文件被占用，装不上去：{}（{error}）；先停掉正在用它的程序再试",
                path.display()
            ),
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
/// Progress is written to the shared `progress` value. On success what was
/// installed (and whether a running core was stopped for it) is returned.
pub fn download_and_install(
    progress: Arc<RwLock<DownloadProgress>>,
) -> Result<InstallOutcome, InstallFailure> {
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
) -> Result<InstallOutcome, InstallFailure> {
    let client = Client::builder()
        .timeout(Duration::from_secs(300))
        .build()?;
    download_release(&client, release, progress)
}

fn download_release(
    client: &Client,
    release: &Release,
    progress: Arc<RwLock<DownloadProgress>>,
) -> Result<InstallOutcome, InstallFailure> {
    let platform = MihomoPlatform::current()?;
    let asset = find_asset(release, &platform)?;

    if let Ok(mut p) = progress.write() {
        p.total = Some(asset.size);
        p.version = release.tag_name.clone();
    }

    let core_dir = super::core_dir()?;
    fs::create_dir_all(&core_dir)?;

    // The archive and the file unpacked from it sit beside the core, so the
    // core is replaced by a rename inside one directory and nothing half
    // written is ever in its place.
    let archive_path = core_dir.join("mihomo.download");
    let staged = core_dir.join("mihomo.new");
    let destination = mihomo_path()?;

    // The core keeps running while the archive downloads: only the moment of
    // the replace needs the file.
    let downloaded = download_asset(
        client,
        &asset.browser_download_url,
        Some(asset.size),
        &archive_path,
        &progress,
    );
    let mut stopped_core = false;
    let installed =
        match downloaded.and_then(|()| install_beside_core(&archive_path, &platform, &staged)) {
            Ok(()) => {
                // The file is complete, so the core only has to be out of the way
                // for the rename itself.
                stopped_core = stop_core_for_install();
                replace_core(&staged, &destination, REPLACE_TIMEOUT)
            }
            Err(error) => Err(error),
        };

    for temporary in [&archive_path, &staged] {
        if temporary.exists() {
            let _ = fs::remove_file(temporary);
        }
    }

    match installed {
        Ok(()) => Ok(InstallOutcome {
            version: release.tag_name.clone(),
            stopped_core,
        }),
        Err(error) => Err(InstallFailure {
            error,
            stopped_core,
        }),
    }
}

/// Stops the core whose file is about to be replaced.
///
/// Returns whether the core is known to be stopped, because the caller starts
/// it again. A stop that does not work is not a failure here: the replace then
/// says the file is busy, which is what the user can act on. Such a core may
/// still be running, so it is not counted as stopped and nothing starts a
/// second one beside it.
fn stop_core_for_install() -> bool {
    match super::stop_managed_core() {
        Ok(true) => {
            crate::features::logging::info("core", "换内核文件前先停掉了内核");
            true
        }
        Ok(false) => false,
        Err(problem) => {
            crate::features::logging::warn(
                "core",
                &format!("换内核文件前停内核没成功：{problem}；接着换文件试试"),
            );
            false
        }
    }
}

/// Unpacks the archive beside the core and makes the file executable.
///
/// Nothing of the core is touched here: a download that ends badly or an
/// archive that is broken never reaches its file.
fn install_beside_core(
    archive_path: &Path,
    platform: &MihomoPlatform,
    staged: &Path,
) -> Result<(), DownloadError> {
    install_from_archive(archive_path, platform, staged)?;
    set_executable(staged)
}

/// Puts the staged file where the core is, waiting while the file is busy.
///
/// A rename inside one directory either replaces the core completely or does
/// nothing at all, so a failure never leaves half a core behind.
fn replace_core(staged: &Path, destination: &Path, timeout: Duration) -> Result<(), DownloadError> {
    let deadline = Instant::now() + timeout;
    loop {
        match fs::rename(staged, destination) {
            Ok(()) => return Ok(()),
            Err(error) if is_file_busy(&error) => {
                if Instant::now() >= deadline {
                    return Err(DownloadError::Busy {
                        path: destination.to_path_buf(),
                        error: error.to_string(),
                    });
                }
                std::thread::sleep(REPLACE_RETRY);
            }
            Err(error) => return Err(DownloadError::Io(error)),
        }
    }
}

/// Whether the error says the file is in use by something else.
///
/// Windows reports a sharing violation (32) when the file is a program that is
/// running, and access denied (5) when a program of another user holds it.
/// Unix reports a busy file as EBUSY (16) or ETXTBSY (26).
fn is_file_busy(error: &io::Error) -> bool {
    #[cfg(windows)]
    {
        matches!(error.raw_os_error(), Some(32) | Some(5))
    }
    #[cfg(unix)]
    {
        matches!(error.raw_os_error(), Some(16) | Some(26))
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = error;
        false
    }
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

    /// Writes a gzipped core to `path`.
    fn write_gz(path: &Path, content: &[u8]) {
        let file = File::create(path).unwrap();
        let mut writer = flate2::write::GzEncoder::new(file, flate2::Compression::default());
        writer.write_all(content).unwrap();
        writer.finish().unwrap();
    }

    /// The platform whose archives are of the gz kind, so the gz path is
    /// tested on every machine.
    fn gz_platform() -> MihomoPlatform {
        MihomoPlatform {
            os: "linux",
            arch: "amd64",
            level: None,
        }
    }

    /// A download or an archive that ends badly leaves the installed core
    /// exactly as it was: the file is unpacked beside the core, and the core
    /// is replaced only once the whole file is there.
    #[test]
    fn a_broken_archive_leaves_the_installed_core_alone() {
        let directory = temporary_directory("broken-archive");
        let archive = directory.join("mihomo.download");
        let staged = directory.join("mihomo.new");
        let destination = directory.join("mihomo");
        fs::write(&archive, b"this is not a gzip file").unwrap();
        fs::write(&destination, b"the core that works").unwrap();

        let result = install_beside_core(&archive, &gz_platform(), &staged);

        assert!(result.is_err(), "a broken archive is not installed");
        assert_eq!(
            fs::read(&destination).unwrap(),
            b"the core that works",
            "the core that works is still the one on disk"
        );
        let _ = fs::remove_dir_all(directory);
    }

    /// A good archive replaces the installed core, and nothing of the staged
    /// file is left behind.
    #[test]
    fn a_good_archive_replaces_the_installed_core() {
        let directory = temporary_directory("good-archive");
        let archive = directory.join("mihomo.download");
        let staged = directory.join("mihomo.new");
        let destination = directory.join("mihomo");
        write_gz(&archive, b"the new core");
        fs::write(&destination, b"the old core").unwrap();

        install_beside_core(&archive, &gz_platform(), &staged).unwrap();
        replace_core(&staged, &destination, Duration::from_secs(5)).unwrap();

        assert_eq!(fs::read(&destination).unwrap(), b"the new core");
        assert!(!staged.exists(), "the staged file is gone");
        let _ = fs::remove_dir_all(directory);
    }

    /// A console program the test can start, stop and rename, copied to the
    /// place the core is installed in.
    #[cfg(windows)]
    fn copy_of_a_console_program(destination: &Path) -> std::process::Child {
        let source =
            std::env::var("COMSPEC").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
        fs::copy(source, destination).unwrap();
        std::process::Command::new(destination)
            .args(["/c", "ping", "-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("the copy of the console program starts")
    }

    /// Windows does not let a running program be written over - that is the
    /// os error 32 of the bug. The new core takes its place as soon as the
    /// program that held the file has ended, without the user doing anything.
    #[cfg(windows)]
    #[test]
    fn the_core_is_replaced_once_the_program_using_it_ends() {
        let directory = temporary_directory("core-busy-then-free");
        let destination = directory.join("mihomo.exe");
        let staged = directory.join("mihomo.new");
        let mut child = copy_of_a_console_program(&destination);
        fs::write(&staged, b"the new core").unwrap();
        std::thread::sleep(Duration::from_millis(500));

        // While the program runs, the file cannot be replaced: this is the
        // failure the user saw.
        let busy = fs::rename(&staged, &destination).unwrap_err();
        assert!(
            is_file_busy(&busy),
            "the running program holds the file: {busy}"
        );

        // The program ends a moment later, and the replace goes through.
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(600));
            let _ = child.kill();
            let _ = child.wait();
        });
        replace_core(&staged, &destination, Duration::from_secs(20)).unwrap();

        assert_eq!(fs::read(&destination).unwrap(), b"the new core");
        let _ = fs::remove_dir_all(directory);
    }

    /// A file that stays busy is reported as busy, with the file named, and
    /// the waiting ends at the time it was given.
    #[cfg(windows)]
    #[test]
    fn a_core_that_keeps_running_is_reported_as_busy() {
        let directory = temporary_directory("core-stays-busy");
        let destination = directory.join("mihomo.exe");
        let staged = directory.join("mihomo.new");
        let mut child = copy_of_a_console_program(&destination);
        fs::write(&staged, b"the new core").unwrap();
        std::thread::sleep(Duration::from_millis(500));

        let started = Instant::now();
        let error = replace_core(&staged, &destination, Duration::from_millis(300))
            .expect_err("a file that stays busy is not replaced");
        let waited = started.elapsed();
        assert!(waited < Duration::from_secs(10), "waited {waited:?}");

        let text = error.to_string();
        assert!(text.contains("占用"), "the reason is said: {text}");
        assert!(text.contains("mihomo.exe"), "the file is named: {text}");

        let _ = child.kill();
        let _ = child.wait();
        let _ = fs::remove_dir_all(directory);
    }

    /// A real update on this machine: the core that is running is stopped only
    /// for the moment of the replace, and it is started again afterwards.
    ///
    /// Not run by `cargo test`: it downloads a release and stops the core of
    /// this machine for a moment.
    ///
    /// ```text
    /// cargo test a_real_update_on_this_machine -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "downloads a release and stops the core of this machine"]
    fn a_real_update_on_this_machine() {
        use crate::features::core_manager as core;

        let before_version = core::installed_version();
        let before_running = core::core_is_running();
        println!("before: {before_version:?}, running={before_running}");
        assert!(before_running, "the core has to be running for this check");

        let progress = Arc::new(RwLock::new(DownloadProgress::default()));
        let outcome = download_and_install(progress);

        let stopped_core = match &outcome {
            Ok(outcome) => {
                println!(
                    "installed {} (stopped_core={})",
                    outcome.version, outcome.stopped_core
                );
                outcome.stopped_core
            }
            Err(failure) => {
                println!(
                    "failed (stopped_core={}): {}",
                    failure.stopped_core, failure.error
                );
                failure.stopped_core
            }
        };

        // The core is started again before anything is checked, so a failed
        // update does not leave this machine without a core.
        if stopped_core {
            let data_dir = core::app_data_dir().expect("the data directory");
            if crate::features::core_service::is_running(&data_dir) {
                crate::features::core_service::send(&data_dir, "start")
                    .expect("the service starts the core again");
            }
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(30) {
                if core::core_is_running() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            println!("running again: {}", core::core_is_running());
            assert!(core::core_is_running(), "the core runs again");
        }

        let after_version = core::installed_version().expect("the new core says its version");
        println!("after: {after_version}");

        match outcome {
            Ok(outcome) => {
                assert!(stopped_core, "the core was stopped for the replace");
                assert_eq!(
                    after_version, outcome.version,
                    "the file on disk is the release that was installed"
                );
            }
            Err(failure) => panic!("the update failed: {}", failure.error),
        }
    }
}
