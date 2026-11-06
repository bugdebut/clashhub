//! Platform detection and mihomo release asset selection.

use std::fmt;

/// Errors that can occur while selecting a platform asset.
#[derive(Debug, PartialEq)]
pub enum PlatformError {
    UnsupportedOs(String),
    UnsupportedArch(String),
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlatformError::UnsupportedOs(os) => write!(f, "unsupported operating system: {os}"),
            PlatformError::UnsupportedArch(arch) => write!(f, "unsupported architecture: {arch}"),
        }
    }
}

impl std::error::Error for PlatformError {}

/// Target platform normalized for mihomo release assets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MihomoPlatform {
    pub os: &'static str,
    pub arch: &'static str,
    /// x86_64 micro-architecture level tag, if any.
    pub level: Option<&'static str>,
}

impl MihomoPlatform {
    /// Detects the current platform.
    pub fn current() -> Result<Self, PlatformError> {
        let os = mihomo_os(std::env::consts::OS)?;
        let arch = mihomo_arch(std::env::consts::ARCH)?;
        let level = if arch == "amd64" {
            Some(detect_amd64_level_tag())
        } else {
            None
        };
        Ok(Self { os, arch, level })
    }

    /// Returns the file extension used for release archives on this platform.
    pub fn archive_extension(&self) -> &'static str {
        if self.os == "windows" {
            "zip"
        } else {
            "gz"
        }
    }

    /// Builds the expected asset name for a given release tag.
    pub fn asset_name(&self, tag: &str) -> String {
        let level_suffix = self.level.map(|l| format!("-{l}")).unwrap_or_default();
        format!(
            "mihomo-{}-{}{}-{}.{}",
            self.os,
            self.arch,
            level_suffix,
            tag,
            self.archive_extension()
        )
    }

    /// Returns the executable name inside the archive.
    pub fn binary_name_in_archive(&self) -> &'static str {
        if self.os == "windows" {
            "mihomo.exe"
        } else {
            "mihomo"
        }
    }
}

fn mihomo_os(os: &str) -> Result<&'static str, PlatformError> {
    match os {
        "macos" => Ok("darwin"),
        "linux" => Ok("linux"),
        "windows" => Ok("windows"),
        other => Err(PlatformError::UnsupportedOs(other.to_string())),
    }
}

fn mihomo_arch(arch: &str) -> Result<&'static str, PlatformError> {
    match arch {
        "x86_64" => Ok("amd64"),
        "aarch64" => Ok("arm64"),
        "x86" => Ok("386"),
        other => Err(PlatformError::UnsupportedArch(other.to_string())),
    }
}

/// Detects the highest supported x86_64 micro-architecture level and returns
/// the tag used by mihomo releases.
///
/// Mihomo tags:
/// - `v3`      → GOAMD64=v3 (requires AVX/AVX2/BMI/FMA/LZCNT/MOVBE).
/// - `v2`      → GOAMD64=v2 (requires SSE4.2/POPCNT).
/// - `v1`      → GOAMD64=v1 (no extra tag in older naming).
/// - `compatible` → also GOAMD64=v1, used for maximum compatibility.
///
/// We prefer `v3` when supported, fall back to `v2`, then `compatible`.
fn detect_amd64_level_tag() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    {
        if is_x86_feature_detected!("avx2")
            && is_x86_feature_detected!("bmi2")
            && is_x86_feature_detected!("fma")
            && is_x86_feature_detected!("lzcnt")
            && is_x86_feature_detected!("movbe")
        {
            return "v3";
        }
        if is_x86_feature_detected!("sse4.2") && is_x86_feature_detected!("popcnt") {
            return "v2";
        }
    }
    "compatible"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_name_darwin_arm64() {
        let platform = MihomoPlatform {
            os: "darwin",
            arch: "arm64",
            level: None,
        };
        assert_eq!(
            platform.asset_name("v1.19.33"),
            "mihomo-darwin-arm64-v1.19.33.gz"
        );
    }

    #[test]
    fn asset_name_linux_amd64_v3() {
        let platform = MihomoPlatform {
            os: "linux",
            arch: "amd64",
            level: Some("v3"),
        };
        assert_eq!(
            platform.asset_name("v1.19.33"),
            "mihomo-linux-amd64-v3-v1.19.33.gz"
        );
    }

    #[test]
    fn asset_name_windows_amd64_compatible() {
        let platform = MihomoPlatform {
            os: "windows",
            arch: "amd64",
            level: Some("compatible"),
        };
        assert_eq!(
            platform.asset_name("v1.19.33"),
            "mihomo-windows-amd64-compatible-v1.19.33.zip"
        );
    }

    #[test]
    fn mihomo_os_maps_correctly() {
        assert_eq!(mihomo_os("macos").unwrap(), "darwin");
        assert_eq!(mihomo_os("linux").unwrap(), "linux");
        assert_eq!(mihomo_os("windows").unwrap(), "windows");
        assert!(mihomo_os("freebsd").is_err());
    }

    #[test]
    fn mihomo_arch_maps_correctly() {
        assert_eq!(mihomo_arch("x86_64").unwrap(), "amd64");
        assert_eq!(mihomo_arch("aarch64").unwrap(), "arm64");
        assert_eq!(mihomo_arch("x86").unwrap(), "386");
        assert!(mihomo_arch("riscv64").is_err());
    }
}
