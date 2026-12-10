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
        self.asset_name_of_level(self.level.unwrap_or_default(), tag)
    }

    /// Builds the asset name of a given level for a given release tag.
    ///
    /// An empty level is the asset without a level: the one that runs
    /// everywhere.
    fn asset_name_of_level(&self, level: &str, tag: &str) -> String {
        let level_suffix = if level.is_empty() {
            String::new()
        } else {
            format!("-{level}")
        };
        format!(
            "mihomo-{}-{}{}-{}.{}",
            self.os,
            self.arch,
            level_suffix,
            tag,
            self.archive_extension()
        )
    }

    /// Builds the names of the assets that fit this platform, the best first.
    ///
    /// The best one is the one the processor can run: the level of the
    /// processor is used. The ones below it are the fallbacks, so a release
    /// that has no asset of that level is still usable.
    pub fn asset_names(&self, tag: &str) -> Vec<String> {
        let mut names = vec![self.asset_name(tag)];
        for level in self.fallback_levels() {
            let name = self.asset_name_of_level(level, tag);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        // The asset without a level runs on every processor of this kind.
        let plain = self.asset_name_of_level("", tag);
        if !names.contains(&plain) {
            names.push(plain);
        }
        names
    }

    /// The levels below the one of the processor, the best first.
    fn fallback_levels(&self) -> Vec<&'static str> {
        match self.level {
            Some("v3") => vec!["v2", "v1", "compatible"],
            Some("v2") => vec!["v1", "compatible"],
            Some("compatible") => vec!["v1"],
            Some(_) => vec!["v1", "compatible"],
            None => vec![],
        }
    }

    /// Returns the executable name inside the archive.
    ///
    /// The release names the file after the asset, so the name of the file is
    /// the name of the asset without its version: the archive
    /// `mihomo-windows-amd64-v3-v1.19.34.zip` holds the file
    /// `mihomo-windows-amd64-v3.exe`.
    pub fn binary_name_in_archive(&self) -> String {
        if self.os == "windows" {
            let level = self
                .level
                .map(|level| format!("-{level}"))
                .unwrap_or_default();
            format!("mihomo-{}-{}{}.exe", self.os, self.arch, level)
        } else {
            "mihomo".to_string()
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

    /// The assets are tried from the best one to the one that runs everywhere.
    #[test]
    fn the_assets_are_tried_from_the_best_one_to_the_one_that_runs_everywhere() {
        let platform = MihomoPlatform {
            os: "windows",
            arch: "amd64",
            level: Some("v3"),
        };
        assert_eq!(
            platform.asset_names("v1.19.34"),
            vec![
                "mihomo-windows-amd64-v3-v1.19.34.zip",
                "mihomo-windows-amd64-v2-v1.19.34.zip",
                "mihomo-windows-amd64-v1-v1.19.34.zip",
                "mihomo-windows-amd64-compatible-v1.19.34.zip",
                "mihomo-windows-amd64-v1.19.34.zip",
            ]
        );
        let arm = MihomoPlatform {
            os: "darwin",
            arch: "arm64",
            level: None,
        };
        assert_eq!(
            arm.asset_names("v1.19.34"),
            vec!["mihomo-darwin-arm64-v1.19.34.gz"]
        );
    }

    /// The file of the archive is named after the asset, without its version.
    #[test]
    fn the_name_of_the_file_in_the_archive_is_the_name_of_the_asset_without_its_version() {
        let platform = MihomoPlatform {
            os: "windows",
            arch: "amd64",
            level: Some("v3"),
        };
        assert_eq!(
            platform.binary_name_in_archive(),
            "mihomo-windows-amd64-v3.exe"
        );
        let compatible = MihomoPlatform {
            os: "windows",
            arch: "amd64",
            level: Some("compatible"),
        };
        assert_eq!(
            compatible.binary_name_in_archive(),
            "mihomo-windows-amd64-compatible.exe"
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
