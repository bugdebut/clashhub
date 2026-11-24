//! Core manager feature: detects and installs the mihomo proxy core.
//!
//! This module owns all platform detection, GitHub release resolution,
//! downloading, decompression, and installation logic. It must not depend on
//! any UI code so that it can be tested independently.

pub mod download;
pub mod geodata;
pub mod platform;
pub mod process;

use std::{env, io, path::PathBuf};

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

/// Returns the platform application data directory.
#[cfg(target_os = "macos")]
pub fn app_data_dir() -> io::Result<PathBuf> {
    Ok(required_env_dir("HOME")?
        .join("Library")
        .join("Application Support")
        .join("yanet-clash"))
}

/// Returns the platform application data directory.
#[cfg(target_os = "linux")]
pub fn app_data_dir() -> io::Result<PathBuf> {
    match env::var_os("XDG_DATA_HOME") {
        Some(path) if !path.is_empty() => Ok(PathBuf::from(path).join("yanet-clash")),
        _ => Ok(required_env_dir("HOME")?
            .join(".local")
            .join("share")
            .join("yanet-clash")),
    }
}

/// Returns the platform application data directory.
#[cfg(target_os = "windows")]
pub fn app_data_dir() -> io::Result<PathBuf> {
    Ok(required_env_dir("APPDATA")?.join("yanet-clash"))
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
    let mut path = core_dir()?;
    let exe = if cfg!(target_os = "windows") {
        "mihomo.exe"
    } else {
        "mihomo"
    };
    path.push(exe);
    Ok(path)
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
    let Ok(path) = pid_path() else {
        return false;
    };
    let Some(record) = process::read_record(&path) else {
        return false;
    };
    process::observed_executable(record.pid).is_some()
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
    Ok(r"\\.\pipe\yanet-clash-mihomo".to_string())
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

    let output = std::process::Command::new(path)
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
}
