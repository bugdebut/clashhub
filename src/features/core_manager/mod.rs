//! Core manager feature: detects and installs the mihomo proxy core.
//!
//! This module owns all platform detection, GitHub release resolution,
//! downloading, decompression, and installation logic. It must not depend on
//! any UI code so that it can be tested independently.

pub mod download;
pub mod geodata;
pub mod platform;
pub mod process;

use std::{
    env, io,
    path::{Path, PathBuf},
};

/// The current state of the mihomo core initialization flow.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum InitializationState {
    /// No initialization is needed (the binary is already present).
    #[default]
    NotNeeded,
    /// Checking whether the binary exists.
    Checking,
    /// Downloading the binary.
    Downloading {
        progress: DownloadProgress,
        version: String,
    },
    /// Initialization failed with a human-readable message.
    Failed(String),
}

/// Download progress reported by the background worker.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DownloadProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub version: String,
    pub bytes_per_second: f64,
}

impl DownloadProgress {
    /// Returns a percentage in the range `[0.0, 100.0]`.
    pub fn percent(&self) -> f32 {
        match self.total {
            Some(total) if total > 0 => (self.downloaded as f32 / total as f32) * 100.0,
            _ => 0.0,
        }
    }
}

/// The name of the directory the program keeps its data in.
pub const DATA_DIR_NAME: &str = "clashhub";

/// The name of the data directory before the program was renamed.
///
/// The directory is moved to the new name the first time the program starts
/// after the rename, so nothing of the user is lost.
pub const OLD_DATA_DIR_NAME: &str = "yanet-clash";

/// Returns the platform application data directory.
#[cfg(target_os = "macos")]
pub fn app_data_dir() -> io::Result<PathBuf> {
    Ok(data_parent()?.join(DATA_DIR_NAME))
}

/// Returns the platform application data directory.
#[cfg(target_os = "linux")]
pub fn app_data_dir() -> io::Result<PathBuf> {
    Ok(data_parent()?.join(DATA_DIR_NAME))
}

/// Returns the platform application data directory.
#[cfg(target_os = "windows")]
pub fn app_data_dir() -> io::Result<PathBuf> {
    Ok(data_parent()?.join(DATA_DIR_NAME))
}

/// The directory the platform keeps the data of the programs in.
#[cfg(target_os = "macos")]
fn data_parent() -> io::Result<PathBuf> {
    Ok(required_env_dir("HOME")?
        .join("Library")
        .join("Application Support"))
}

/// The directory the platform keeps the data of the programs in.
#[cfg(target_os = "linux")]
fn data_parent() -> io::Result<PathBuf> {
    match env::var_os("XDG_DATA_HOME") {
        Some(path) if !path.is_empty() => Ok(PathBuf::from(path)),
        _ => Ok(required_env_dir("HOME")?.join(".local").join("share")),
    }
}

/// The directory the platform keeps the data of the programs in.
#[cfg(target_os = "windows")]
fn data_parent() -> io::Result<PathBuf> {
    required_env_dir("APPDATA")
}

/// The data directory the program had before it was renamed.
fn old_app_data_dir() -> io::Result<PathBuf> {
    Ok(data_parent()?.join(OLD_DATA_DIR_NAME))
}

/// What the move of the data directory did.
///
/// The move happens before the log is open ✓, so the program says what it did
/// once the log is there ✓.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Migration {
    /// Whether something went wrong ✓: the message ✓ is a warning then ✓.
    pub warning: bool,
    /// What happened ✓, in the words of the program ✓.
    pub message: String,
}

/// Moves the data of the old name to the new one.
///
/// The program was renamed ✓, so the directory its data lives in ✓ is renamed
/// too ✓. The directory is moved as a whole ✓, so the subscriptions ✓, the
/// settings ✓ and the logs ✓ of the user ✓ are still there ✓.
///
/// The core the program started ✓ is stopped first ✓: it still points at the
/// old directory ✓, and it would keep it alive ✓.
///
/// Nothing is done when there is no old directory ✓.
pub fn migrate_data_dir() -> Option<Migration> {
    let Ok(new) = app_data_dir() else {
        return None;
    };
    let Ok(old) = old_app_data_dir() else {
        return None;
    };
    migrate_data_dir_to(&old, &new)
}

/// Moves the data in `old` to `new`.
///
/// The core the program started ✓ is stopped first ✓: it still points at the
/// old directory ✓, and it would keep it alive ✓.
///
/// When the new directory is not there yet ✓, the whole old one ✓ moves ✓.
/// When it is there ✓ (something wrote there before ✓), the entries of the
/// old one ✓ move in ✓ one by one ✓, and the ones that are there already ✓
/// stay ✓.
fn migrate_data_dir_to(old: &Path, new: &Path) -> Option<Migration> {
    if !old.exists() {
        return None;
    }
    // The core the program started ✓ is stopped first ✓: it still points at
    // the old directory ✓, and it would keep it alive ✓.
    stop_core_in(old);
    if new.exists() {
        let (skipped, failed) = merge_data_dir(old, new);
        let mut message = format!(
            "旧的数据目录 {} 里的东西搬到了 {}",
            old.display(),
            new.display()
        );
        if skipped > 0 {
            message.push_str(&format!("（{skipped} 个在新目录里已经有了，没有搬）"));
        }
        if !failed.is_empty() {
            message.push_str(&format!("；这些搬不动：{}", failed.join("、")));
        }
        return Some(Migration {
            warning: !failed.is_empty(),
            message,
        });
    }
    match std::fs::rename(old, new) {
        Ok(()) => Some(Migration {
            warning: false,
            message: format!(
                "数据目录改名为 {}（原来叫 {}）",
                new.display(),
                old.display()
            ),
        }),
        Err(error) => Some(Migration {
            warning: true,
            message: format!(
                "旧的数据目录搬不到新名字下：{error}；请把 {} 里的东西搬到 {}",
                old.display(),
                new.display()
            ),
        }),
    }
}

/// Moves the entries of the old directory into the new one.
///
/// The entries that are in the new directory already ✓ stay there ✓: the new
/// directory ✓ is the one that counts ✓. The old directory ✓ is removed ✓
/// when it is empty afterwards ✓.
///
/// The number of the entries that stayed ✓ and the names of the ones that
/// could not be moved ✓ are returned ✓, so the program ✓ can say what
/// happened ✓.
fn merge_data_dir(old: &Path, new: &Path) -> (usize, Vec<String>) {
    let mut skipped = 0;
    let mut failed = Vec::new();
    let Ok(entries) = std::fs::read_dir(old) else {
        return (skipped, failed);
    };
    for entry in entries.flatten() {
        let target = new.join(entry.file_name());
        if target.exists() {
            skipped += 1;
            continue;
        }
        if let Err(error) = std::fs::rename(entry.path(), &target) {
            failed.push(format!("{}（{error}）", entry.path().display()));
        }
    }
    let _ = std::fs::remove_dir(old);
    (skipped, failed)
}

/// Stops the core that the record in the given directory points at.
///
/// The record is the one the program wrote when it started the core ✓, so the
/// process is the program's own ✓.
fn stop_core_in(directory: &Path) {
    let record = directory.join("core").join("mihomo.pid");
    let executable = mihomo_path_in(directory);
    let _ = process::stop_recorded(&executable, &record, std::time::Duration::from_secs(5));
}

/// The path of the mihomo executable inside the given data directory.
fn mihomo_path_in(directory: &Path) -> PathBuf {
    let mut path = directory.join("core");
    path.push(if cfg!(target_os = "windows") {
        "mihomo.exe"
    } else {
        "mihomo"
    });
    path
}

fn required_env_dir(name: &str) -> io::Result<PathBuf> {
    env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("{name} is not set")))
}

/// Returns the directory where the core binary should live.
pub fn core_dir() -> io::Result<PathBuf> {
    Ok(app_data_dir()?.join("core"))
}

/// Returns the expected path of the mihomo executable for the current platform.
pub fn mihomo_path() -> io::Result<PathBuf> {
    Ok(mihomo_path_in(&app_data_dir()?))
}

/// The path of the mihomo executable, wherever it is on this machine.
///
/// The tests run the real core ✓. The data directory may still have the old
/// name ✓ (the program moves it ✓ when it starts ✓), so both are looked at ✓
/// and the test ✓ moves nothing ✓ of the machine ✓. A machine without the
/// core gets an error ✓: there is nothing to run ✓, so the tests that ask for
/// it are skipped ✓ (a machine that only builds the program has no core ✓).
#[cfg(test)]
pub fn mihomo_path_on_this_machine() -> io::Result<PathBuf> {
    let new = mihomo_path()?;
    let old = old_app_data_dir()
        .ok()
        .map(|directory| mihomo_path_in(&directory));
    installed_mihomo_path(&new, old.as_deref())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "this machine has no mihomo to run"))
}

/// The path of the core, when it is in one of the two places ✓.
#[cfg(test)]
fn installed_mihomo_path(new: &Path, old: Option<&Path>) -> Option<PathBuf> {
    if new.exists() {
        return Some(new.to_path_buf());
    }
    old.filter(|path| path.exists()).map(Path::to_path_buf)
}

/// Returns the PID record path for the managed core.
pub fn pid_path() -> io::Result<PathBuf> {
    Ok(core_dir()?.join("mihomo.pid"))
}

/// Returns the directory the log files live in.
pub fn log_dir() -> io::Result<PathBuf> {
    Ok(app_data_dir()?.join("logs"))
}

/// The name of the core's log, without the extension.
pub const CORE_LOG_NAME: &str = "mihomo";

/// Returns the log path that receives the managed core's output.
pub fn log_path() -> io::Result<PathBuf> {
    Ok(log_dir()?.join(format!("{CORE_LOG_NAME}.log")))
}

/// Returns the runtime configuration path used to start the core.
pub fn runtime_config_path() -> io::Result<PathBuf> {
    Ok(app_data_dir()?.join("runtime.yaml"))
}

/// Whether the core is running now.
///
/// The record of the process ✓ is read ✓ and the process is asked whether it
/// is still there ✓, so a core that has ended ✓ does not count ✓.
pub fn core_is_running() -> bool {
    app_data_dir().is_ok_and(|directory| core_is_running_in(&directory))
}

/// Whether the core whose record is in `directory` is running now.
fn core_is_running_in(directory: &Path) -> bool {
    let record = directory.join("core").join("mihomo.pid");
    let Some(record) = process::read_record(&record) else {
        return false;
    };
    process::observed_executable(record.pid).is_some()
}

/// Stops the core, wherever it runs.
///
/// The service runs the core with more rights than the program has, so a core
/// the service runs is stopped by the service; the rule is the same one the
/// core page uses. Returns whether the core is known to be stopped — the core
/// file can only be replaced once it is.
///
/// A core that is not running stops nothing, and a record that belongs to
/// another process is not trusted.
pub fn stop_managed_core() -> Result<bool, String> {
    let directory = app_data_dir().map_err(|error| error.to_string())?;
    if !core_is_running_in(&directory) {
        return Ok(false);
    }
    if crate::features::core_service::is_running(&directory) {
        crate::features::core_service::send(&directory, "stop")?;
        return Ok(true);
    }
    let executable = mihomo_path_in(&directory);
    let record = directory.join("core").join("mihomo.pid");
    process::stop_recorded(&executable, &record, std::time::Duration::from_secs(5))?;
    Ok(true)
}

/// The local socket the core's RESTful interface listens on.
///
/// A Unix domain socket keeps the interface off the network: no port is
/// opened, so the interface works even when the HTTP controller is turned off.
#[cfg(not(windows))]
pub fn controller_socket_path() -> io::Result<PathBuf> {
    Ok(app_data_dir()?.join("mihomo.sock"))
}

/// The named pipe the core's RESTful interface listens on.
#[cfg(windows)]
pub fn controller_pipe_path() -> io::Result<String> {
    Ok(r"\\.\pipe\clashhub-mihomo".to_string())
}

/// The path of the local socket or the named pipe the core's RESTful interface listens on.
///
/// The program writes it into the runtime configuration itself ✓, so the page
/// only shows where it is ✓.
pub fn local_controller_path() -> String {
    #[cfg(windows)]
    {
        controller_pipe_path().unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        controller_socket_path()
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_default()
    }
}

/// Removes the socket file of an earlier run.
///
/// The core cannot bind to a socket file that is still there, so the file is
/// removed before the core starts.
pub fn remove_controller_socket() {
    #[cfg(not(windows))]
    if let Ok(path) = controller_socket_path() {
        let _ = std::fs::remove_file(path);
    }
}

/// Checks whether the mihomo executable already exists.
pub fn is_mihomo_installed() -> bool {
    mihomo_path().is_ok_and(|path| path.exists())
}

/// Reads the installed core version from `mihomo -v`.
pub fn installed_version() -> Result<String, String> {
    let path = mihomo_path().map_err(|error| error.to_string())?;
    if !path.exists() {
        return Ok("未安装".to_string());
    }

    let output = process::command_without_window(&path)
        .arg("-v")
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_version_output(&stdout).ok_or_else(|| "无法解析 mihomo 版本输出".to_string())
}

fn parse_version_output(output: &str) -> Option<String> {
    output
        .split_whitespace()
        .find(|part| {
            part.starts_with('v') && part[1..].chars().next().is_some_and(|c| c.is_ascii_digit())
        })
        .map(str::to_string)
}

/// Returns true when `latest` is a newer numeric release tag than `current`.
pub fn is_newer_version(latest: &str, current: &str) -> bool {
    match (
        parse_release_version(latest),
        parse_release_version(current),
    ) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

fn parse_release_version(tag: &str) -> Option<Vec<u64>> {
    let version = tag.strip_prefix('v').unwrap_or(tag);
    let version = version.split('-').next().unwrap_or(version);
    if version.is_empty() {
        return None;
    }
    version
        .split('.')
        .map(|part| {
            if part.is_empty() || !part.chars().all(|c| c.is_ascii_digit()) {
                None
            } else {
                part.parse::<u64>().ok()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{is_newer_version, parse_version_output};

    #[test]
    fn parses_mihomo_version_output() {
        assert_eq!(
            parse_version_output("Mihomo Meta v1.19.33 darwin arm64 with go1.26.10"),
            Some("v1.19.33".to_string())
        );
        assert_eq!(parse_version_output("unknown"), None);
    }

    #[test]
    fn compares_release_versions() {
        assert!(is_newer_version("v1.20.0", "v1.19.33"));
        assert!(is_newer_version("v1.19.34", "v1.19.33"));
        assert!(!is_newer_version("v1.19.33", "v1.19.33"));
        assert!(!is_newer_version("v1.19.32", "v1.19.33"));
        assert!(!is_newer_version("latest", "v1.19.33"));
        assert!(!is_newer_version("v1.19.33", "未安装"));
    }

    /// The path of the core is given only when the core is there ✓: a machine
    /// without it has nothing to run ✓, so the tests that ask for it are
    /// skipped ✓ (a CI machine has no core ✓).
    #[test]
    fn the_path_of_the_core_is_given_only_when_the_core_is_there() {
        let root =
            std::env::temp_dir().join(format!("clashhub-core-path-test-{}", std::process::id()));
        let new = root.join("new").join("mihomo");
        let old = root.join("old").join("mihomo");

        // Neither place has the core ✓.
        assert_eq!(super::installed_mihomo_path(&new, Some(&old)), None);

        std::fs::create_dir_all(new.parent().unwrap()).unwrap();
        std::fs::write(&new, b"core").unwrap();
        assert_eq!(
            super::installed_mihomo_path(&new, Some(&old)),
            Some(new.clone())
        );

        // Only the place of the old name has it ✓.
        std::fs::remove_file(&new).unwrap();
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::write(&old, b"core").unwrap();
        assert_eq!(
            super::installed_mihomo_path(&new, Some(&old)),
            Some(old.clone())
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    /// The data of the old name is moved to the new one, so nothing of the
    /// user is lost by the rename.
    #[test]
    fn the_data_of_the_old_name_is_moved_to_the_new_one() {
        let root = std::env::temp_dir().join(format!(
            "clashhub-migrate-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|time| time.as_nanos())
                .unwrap_or_default()
        ));
        let old = root.join(super::OLD_DATA_DIR_NAME);
        let new = root.join(super::DATA_DIR_NAME);
        std::fs::create_dir_all(old.join("logs")).unwrap();
        std::fs::write(old.join("logs").join("clashhub.log"), "log").unwrap();

        let migration = super::migrate_data_dir_to(&old, &new).expect("the data moved");

        assert!(!migration.warning, "{}", migration.message);
        assert!(
            migration.message.contains("改名为"),
            "{}",
            migration.message
        );
        assert!(!old.exists(), "the old directory is gone");
        assert!(
            new.join("logs").join("clashhub.log").exists(),
            "the data is there"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The data of the old name moves into the new one even when the new one
    /// is already there: nothing of the user is lost, and what is in the new
    /// one stays.
    #[test]
    fn the_data_of_the_old_name_moves_into_the_new_one() {
        let root = std::env::temp_dir().join(format!(
            "clashhub-migrate-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|time| time.as_nanos())
                .unwrap_or_default()
        ));
        let old = root.join(super::OLD_DATA_DIR_NAME);
        let new = root.join(super::DATA_DIR_NAME);
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(old.join("subscriptions.sqlite3"), "data").unwrap();
        std::fs::write(new.join("settings.yaml"), "new").unwrap();

        let migration = super::migrate_data_dir_to(&old, &new).expect("the data moved");

        assert!(!migration.warning, "{}", migration.message);
        assert!(
            migration.message.contains("搬到了"),
            "{}",
            migration.message
        );
        assert_eq!(
            std::fs::read_to_string(new.join("subscriptions.sqlite3")).unwrap(),
            "data"
        );
        assert_eq!(
            std::fs::read_to_string(new.join("settings.yaml")).unwrap(),
            "new"
        );
        assert!(!old.exists(), "the old directory is gone");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
