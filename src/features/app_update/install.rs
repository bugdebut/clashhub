//! Downloads the file of a new version and puts it in place of the program
//! that runs.
//!
//! Nothing is written over the program while it downloads ✓: the file lands
//! in a directory of its own ✓ and the program is replaced by a rename ✓, so
//! a download that fails ✓, or a file that does not match its checksum ✓,
//! leaves the program that runs untouched ✓.

use std::{
    fmt,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
    time::Duration,
};

use reqwest::blocking::Client;
use zip::ZipArchive;

use super::{Asset, Step, UpdatePlan, UpdateProgress};

/// The name of the program in the archive of Windows.
const EXECUTABLE: &str = "ClashHub.exe";

/// How long the download of the whole file may take.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);

/// How long between two tries at a file that something else holds.
const REPLACE_RETRY: Duration = Duration::from_millis(200);

/// How many times a file that something else holds is tried again.
const REPLACE_TRIES: u32 = 25;

/// Why a download or an install failed.
#[derive(Debug)]
pub enum InstallError {
    Network(String),
    Io(io::Error),
    Archive(String),
    /// The file the archive holds is not the one that was looked for.
    MissingExecutable(String),
    /// The file that came down is not the file that was published.
    Digest {
        expected: String,
        actual: String,
    },
    /// Nothing on this computer can install the file.
    Unavailable(String),
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InstallError::Network(error) => write!(f, "下载失败：{error}"),
            InstallError::Io(error) => write!(f, "文件操作失败：{error}"),
            InstallError::Archive(error) => write!(f, "安装包解不开：{error}"),
            InstallError::MissingExecutable(name) => {
                write!(f, "安装包里没有 {name}")
            }
            InstallError::Digest { expected, actual } => write!(
                f,
                "下载的文件与发布页给的校验和对不上：应为 {expected}，实际 {actual}；已丢弃，请重试"
            ),
            InstallError::Unavailable(reason) => write!(f, "{reason}"),
        }
    }
}

impl std::error::Error for InstallError {}

impl From<io::Error> for InstallError {
    fn from(error: io::Error) -> Self {
        InstallError::Io(error)
    }
}

/// What installing the release did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Applied {
    /// The program replaced itself and the new one was started.
    Replaced {
        /// Whether the download could be checked against the release.
        verified: bool,
    },
    /// The disk image was downloaded and opened.
    ImageOpened { path: PathBuf },
}

/// The directory the files of an update land in.
pub fn updates_dir() -> Result<PathBuf, InstallError> {
    Ok(crate::features::core_manager::app_data_dir()?.join("updates"))
}

/// Downloads the file of the release, checks it, and says where it is.
///
/// It is the first half of the install on purpose ✓: it is what a test can do
/// against the real releases of the project ✓ without touching the program
/// that runs ✓.
pub fn download_and_check(
    asset: &Asset,
    progress: Arc<RwLock<UpdateProgress>>,
) -> Result<(PathBuf, bool), InstallError> {
    let directory = updates_dir()?;
    fs::create_dir_all(&directory)?;

    let client = Client::builder()
        .timeout(DOWNLOAD_TIMEOUT)
        .build()
        .map_err(|error| InstallError::Network(error.to_string()))?;

    // The archive is written under a name of its own ✓ and renamed when it is
    // whole ✓: a download that stops in the middle is never taken for the
    // file that was published ✓.
    let partial = directory.join(format!("{}.part", asset.name));
    let archive = directory.join(&asset.name);

    set_progress(&progress, Step::Downloading, 0, total_of(asset));
    download(&client, asset, &partial, &progress)?;
    fs::rename(&partial, &archive)?;

    let verified = verify(&archive, asset.digest.as_deref(), &progress)?;
    Ok((archive, verified))
}

/// Downloads the file of the release and does what the plan says with it.
pub fn apply(
    asset: &Asset,
    plan: &UpdatePlan,
    progress: Arc<RwLock<UpdateProgress>>,
) -> Result<Applied, InstallError> {
    let directory = updates_dir()?;
    let (archive, verified) = download_and_check(asset, Arc::clone(&progress))?;

    match plan {
        UpdatePlan::ReplaceExecutable => {
            set_progress(&progress, Step::Installing, asset.size, total_of(asset));
            let staged = directory.join("ClashHub.new.exe");
            extract_executable(&archive, &staged)?;
            let current = current_executable()?;
            replace_executable(&staged, &current)?;
            // The window process lets the host quit first and starts the new
            // program itself once the host is gone (`window_ipc`), so two
            // programs with a tray icon never run at the same time.
            if !crate::role::is_window_process() {
                restart(&current)?;
            }
            let _ = fs::remove_file(&archive);
            Ok(Applied::Replaced { verified })
        }
        UpdatePlan::OpenDiskImage => {
            open_disk_image(&archive)?;
            Ok(Applied::ImageOpened { path: archive })
        }
        UpdatePlan::Unavailable(reason) => Err(InstallError::Unavailable(reason.clone())),
    }
}

/// The path of the program that is running.
pub fn current_executable() -> Result<PathBuf, InstallError> {
    std::env::current_exe().map_err(InstallError::Io)
}

/// Deletes what an update that came before left behind.
///
/// The program that was replaced cannot be deleted while it runs ✓, so the
/// file is deleted the next time the program starts ✓.
pub fn clean_leftover() {
    let Ok(current) = std::env::current_exe() else {
        return;
    };
    clean_leftover_at(&current);
}

/// Deletes the program that an update left beside `current`, if it is there.
fn clean_leftover_at(current: &Path) {
    let old = old_path(current);
    if old.exists() {
        let _ = fs::remove_file(&old);
    }
}

fn total_of(asset: &Asset) -> Option<u64> {
    if asset.size > 0 {
        Some(asset.size)
    } else {
        None
    }
}

fn set_progress(
    progress: &Arc<RwLock<UpdateProgress>>,
    step: Step,
    downloaded: u64,
    total: Option<u64>,
) {
    if let Ok(mut progress) = progress.write() {
        progress.step = step;
        progress.downloaded = downloaded;
        progress.total = total;
    }
}

/// Copies the file of the release to `destination`.
fn download(
    client: &Client,
    asset: &Asset,
    destination: &Path,
    progress: &Arc<RwLock<UpdateProgress>>,
) -> Result<(), InstallError> {
    let mut response = client
        .get(&asset.browser_download_url)
        .header("User-Agent", "ClashHub")
        .send()
        .map_err(|error| InstallError::Network(error.to_string()))?;
    if !response.status().is_success() {
        return Err(InstallError::Network(format!("HTTP {}", response.status())));
    }

    let total = total_of(asset).or_else(|| response.content_length());
    let mut file = File::create(destination)?;
    let mut buffer = [0u8; 64 * 1024];
    let mut downloaded: u64 = 0;
    loop {
        let read = response
            .read(&mut buffer)
            .map_err(|error| InstallError::Network(error.to_string()))?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])?;
        downloaded += read as u64;
        set_progress(progress, Step::Downloading, downloaded, total);
    }
    file.flush()?;
    Ok(())
}

/// Checks the file against the checksum of the release.
///
/// A release that carries no checksum says so: the file is used as it came,
/// and the page says that it could not be checked.
fn verify(
    path: &Path,
    digest: Option<&str>,
    progress: &Arc<RwLock<UpdateProgress>>,
) -> Result<bool, InstallError> {
    let Some(digest) = digest else {
        return Ok(false);
    };
    if let Ok(mut progress) = progress.write() {
        progress.step = Step::Verifying;
    }
    let expected = digest.trim();
    let expected = expected.strip_prefix("sha256:").unwrap_or(expected);
    let expected = expected.to_ascii_lowercase();
    let actual = sha256_hex(path)?;
    if actual == expected {
        Ok(true)
    } else {
        Err(InstallError::Digest { expected, actual })
    }
}

/// The SHA-256 of a file, in the letters GitHub writes it with.
fn sha256_hex(path: &Path) -> Result<String, InstallError> {
    let mut file = File::open(path)?;
    let mut context = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        context.update(&buffer[..read]);
    }
    Ok(hex(context.finish().as_ref()))
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Writes the program out of the archive to `destination`.
fn extract_executable(archive: &Path, destination: &Path) -> Result<(), InstallError> {
    let file = File::open(archive)?;
    let mut zip =
        ZipArchive::new(file).map_err(|error| InstallError::Archive(error.to_string()))?;

    let mut found = None;
    for index in 0..zip.len() {
        let name = zip
            .by_index(index)
            .map_err(|error| InstallError::Archive(error.to_string()))?
            .name()
            .to_string();
        let base = name.rsplit(['/', '\\']).next().unwrap_or(&name).to_string();
        if base.eq_ignore_ascii_case(EXECUTABLE) {
            found = Some(index);
            break;
        }
    }

    let Some(index) = found else {
        return Err(InstallError::MissingExecutable(EXECUTABLE.to_string()));
    };
    let mut entry = zip
        .by_index(index)
        .map_err(|error| InstallError::Archive(error.to_string()))?;
    let mut out = File::create(destination)?;
    io::copy(&mut entry, &mut out)?;
    out.flush()?;
    Ok(())
}

/// Puts `staged` in place of `current`, keeping a way back.
///
/// The program that runs can be renamed ✓ even while it runs ✓; that is what
/// makes the replace possible on Windows ✓. When the second rename fails, the
/// program that was there is put back ✓: a failed update leaves a program that
/// works ✓.
pub fn replace_executable(staged: &Path, current: &Path) -> Result<(), InstallError> {
    let old = old_path(current);
    let _ = fs::remove_file(&old);
    rename_busy(current, &old)?;
    match rename_busy(staged, current) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = fs::rename(&old, current);
            Err(error)
        }
    }
}

fn rename_busy(from: &Path, to: &Path) -> Result<(), InstallError> {
    let mut last = None;
    for _ in 0..REPLACE_TRIES {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(error) if is_busy(&error) => {
                last = Some(error);
                std::thread::sleep(REPLACE_RETRY);
            }
            Err(error) => return Err(InstallError::Io(error)),
        }
    }
    Err(InstallError::Io(
        last.unwrap_or_else(|| io::Error::other("文件一直被占用")),
    ))
}

/// Whether the error means that something else holds the file for a moment.
fn is_busy(error: &io::Error) -> bool {
    match error.raw_os_error() {
        // Windows: sharing violation, access denied.
        Some(32) | Some(5) => cfg!(windows),
        // Unix: the file is busy, or the text of a running program is.
        Some(16) | Some(26) => cfg!(unix),
        _ => false,
    }
}

/// The name the program that is replaced is kept under until it ends.
fn old_path(current: &Path) -> PathBuf {
    let mut name = current
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_default();
    name.push(".old");
    current.with_file_name(name)
}

/// Starts the program that was just put in place.
fn restart(current: &Path) -> Result<(), InstallError> {
    crate::features::core_manager::process::command_without_window(current)
        .spawn()
        .map(|_| ())
        .map_err(InstallError::Io)
}

#[cfg(target_os = "macos")]
fn open_disk_image(path: &Path) -> Result<(), InstallError> {
    std::process::Command::new("open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(InstallError::Io)
}

#[cfg(not(target_os = "macos"))]
fn open_disk_image(path: &Path) -> Result<(), InstallError> {
    Err(InstallError::Unavailable(format!(
        "只能在 macOS 上打开磁盘映像：{}",
        path.display()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory of its own for one test, emptied first.
    fn workspace(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("clashhub-update-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).expect("the directory of the test");
        directory
    }

    #[test]
    fn the_checksum_of_a_file_is_the_one_the_world_says_it_is() {
        let directory = workspace("digest");
        let path = directory.join("a.txt");
        fs::write(&path, b"hello world").expect("the file");
        assert_eq!(
            sha256_hex(&path).expect("the checksum"),
            "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9"
        );
    }

    #[test]
    fn a_file_that_matches_its_checksum_is_verified() {
        let directory = workspace("verify-ok");
        let path = directory.join("a.txt");
        fs::write(&path, b"hello world").expect("the file");
        let progress = Arc::new(RwLock::new(UpdateProgress::default()));
        let digest = "sha256:b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9";
        assert!(verify(&path, Some(digest), &progress).expect("the check"));
    }

    #[test]
    fn a_file_that_does_not_match_its_checksum_is_refused() {
        let directory = workspace("verify-bad");
        let path = directory.join("a.txt");
        fs::write(&path, b"hello world").expect("the file");
        let progress = Arc::new(RwLock::new(UpdateProgress::default()));
        let digest = "sha256:0000000000000000000000000000000000000000000000000000000000000000";
        match verify(&path, Some(digest), &progress) {
            Err(InstallError::Digest { expected, .. }) => assert_eq!(expected.len(), 64),
            other => panic!("unexpected result: {other:?}"),
        }
    }

    /// A release without a checksum is used as it came, and says so.
    #[test]
    fn a_release_without_a_checksum_is_not_called_checked() {
        let directory = workspace("verify-none");
        let path = directory.join("a.txt");
        fs::write(&path, b"hello world").expect("the file");
        let progress = Arc::new(RwLock::new(UpdateProgress::default()));
        assert!(!verify(&path, None, &progress).expect("the check"));
    }

    fn archive_with(entries: &[(&str, &[u8])], path: &Path) {
        let file = File::create(path).expect("the archive");
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        for (name, content) in entries {
            writer.start_file(*name, options).expect("the entry");
            writer.write_all(content).expect("the content");
        }
        writer.finish().expect("the archive is written");
    }

    #[test]
    fn the_program_is_taken_out_of_the_archive() {
        let directory = workspace("extract");
        let archive = directory.join("a.zip");
        archive_with(
            &[("CatHead-color.ico", b"icon"), ("ClashHub.exe", b"program")],
            &archive,
        );
        let out = directory.join("ClashHub.new.exe");
        extract_executable(&archive, &out).expect("the program is written out");
        assert_eq!(fs::read(&out).expect("the program"), b"program");
    }

    #[test]
    fn an_archive_without_the_program_is_refused() {
        let directory = workspace("extract-missing");
        let archive = directory.join("a.zip");
        archive_with(&[("CatHead-color.ico", b"icon")], &archive);
        let out = directory.join("ClashHub.new.exe");
        match extract_executable(&archive, &out) {
            Err(InstallError::MissingExecutable(name)) => assert_eq!(name, EXECUTABLE),
            other => panic!("unexpected result: {other:?}"),
        }
    }

    /// Windows lets the image of a running program be renamed, and the whole
    /// update of the program rests on that: the program is renamed, the new
    /// one takes its place, and the one that ran goes away by itself.
    #[cfg(windows)]
    #[test]
    fn the_image_of_a_running_program_can_be_renamed() {
        let directory = workspace("running");
        let source = std::env::var("COMSPEC")
            .unwrap_or_else(|_| "C:\\Windows\\System32\\cmd.exe".to_string());
        let program = directory.join("probe.exe");
        fs::copy(&source, &program).expect("a copy of a program");
        let mut child = std::process::Command::new(&program)
            .args(["/c", "ping -n 10 127.0.0.1 >nul"])
            .spawn()
            .expect("the program runs");
        std::thread::sleep(Duration::from_millis(400));

        let moved = directory.join("probe.exe.old");
        rename_busy(&program, &moved).expect("a running program can be renamed");

        assert!(moved.exists());
        assert!(!program.exists());
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn the_program_is_replaced_and_the_one_that_was_there_is_kept_beside_it() {
        let directory = workspace("replace");
        let current = directory.join("ClashHub.exe");
        let staged = directory.join("ClashHub.new.exe");
        fs::write(&current, b"old").expect("the old program");
        fs::write(&staged, b"new").expect("the new program");

        replace_executable(&staged, &current).expect("the replace");

        assert_eq!(fs::read(&current).expect("the program"), b"new");
        assert!(!staged.exists(), "the new program is moved, not copied");
        assert_eq!(
            fs::read(old_path(&current)).expect("the old program"),
            b"old"
        );
    }

    /// A replace that cannot finish puts the program that was there back.
    #[test]
    fn a_replace_that_fails_keeps_the_program_that_was_there() {
        let directory = workspace("replace-fails");
        let current = directory.join("ClashHub.exe");
        // The new program is not there: the second rename cannot work.
        let staged = directory.join("ClashHub.new.exe");
        fs::write(&current, b"old").expect("the old program");

        assert!(replace_executable(&staged, &current).is_err());
        assert_eq!(fs::read(&current).expect("the program"), b"old");
    }

    #[test]
    fn the_leftover_of_an_update_is_cleaned_up() {
        let directory = workspace("cleanup");
        let current = directory.join("ClashHub.exe");
        let old = old_path(&current);
        fs::write(&old, b"old").expect("the leftover");
        assert!(old.exists());

        clean_leftover_at(&current);

        assert!(!old.exists(), "the program of the update before is gone");
        assert_eq!(
            old.file_name().and_then(|name| name.to_str()),
            Some("ClashHub.exe.old")
        );
    }
}
