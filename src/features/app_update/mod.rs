//! The check for a new version of the program itself, and what can be done
//! with it.
//!
//! The releases of the program are read from GitHub ✓: the repository is
//! named in the program configuration ✓ (`update-repository` ✓), so the
//! program can be pointed at another repository ✓.
//!
//! A release is not only a version ✓: it carries the files of the program ✓
//! (the assets ✓). The one this computer can install is picked by the name ✓,
//! which the build scripts of the project write down ✓ (see
//! `docs/designs/app-self-update.md` ✓).
//!
//! The check runs on a thread of its own ✓, so the interface does not wait
//! for the network ✓. A network that does not answer ✓ is not an error ✓:
//! the page then says that nothing was found ✓.

use std::time::Duration;

use reqwest::blocking::Client;
use serde::Deserialize;

pub mod install;

/// The repository the releases are published in.
///
/// The configuration can name another one; this is the one the program falls
/// back to. It has to be the repository the releases really are in: pointing
/// at a repository that is not there makes the check fail for a reason that
/// has nothing to do with the network.
pub const DEFAULT_REPOSITORY: &str = "bugdebut/clashhub";

/// The newest release of the program.
#[derive(Clone, Debug, Deserialize)]
pub struct Release {
    /// The tag of the release: `v0.3.1` or `0.3.1`.
    pub tag_name: String,
    /// The page of the release in the browser.
    #[serde(default)]
    pub html_url: String,
    /// The files of the release, one per system and processor.
    #[serde(default)]
    pub assets: Vec<Asset>,
}

/// One file of a release.
#[derive(Clone, Debug, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
    /// The SHA-256 of the file, as GitHub writes it: `sha256:…`.
    ///
    /// It is not in every release; when it is there the download is checked
    /// against it, and when it is not the program says that it could not
    /// check rather than pretending it did.
    #[serde(default)]
    pub digest: Option<String>,
}

/// Reads the newest release of the program.
pub fn fetch_latest_release(repository: &str) -> Result<Release, String> {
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
        .header("User-Agent", "ClashHub")
        .send()
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
    }
    response.json().map_err(|error| error.to_string())
}

/// The page of the releases.
///
/// The page is opened in the browser of the system when there is nothing
/// this computer can install by itself.
pub fn releases_page(repository: &str) -> String {
    format!("https://github.com/{}/releases", repository.trim())
}

/// The page of the issue template a shared policy is sent to ✓.
///
/// The template asks for the file 导出 writes ✓ and says to take the secrets
/// out of it first ✓.
pub fn policy_share_page(repository: &str) -> String {
    format!(
        "https://github.com/{}/issues/new?template=policy_share.yml",
        repository.trim()
    )
}

/// Whether `latest` is a newer version of the program than `current`.
///
/// The comparison is the one the core manager uses for the core, so a version
/// means the same thing on both pages.
pub fn is_newer(latest: &str, current: &str) -> bool {
    crate::features::core_manager::is_newer_version(latest, current)
}

/// The system and the processor this program runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetPlatform {
    /// `windows`, `macos` or `linux`.
    pub os: &'static str,
    /// `arm64` or `x86_64`.
    pub arch: &'static str,
}

impl TargetPlatform {
    /// The platform this program runs on.
    pub fn current() -> Self {
        Self {
            os: std::env::consts::OS,
            arch: match std::env::consts::ARCH {
                "aarch64" => "arm64",
                "x86_64" => "x86_64",
                other => other,
            },
        }
    }

    /// The spellings the build scripts use for the processor.
    ///
    /// `aarch64` and `arm64` are the same processor, and so are `x86_64`,
    /// `x64` and `amd64`; the names of the assets are read with all of them.
    fn arch_names(self) -> &'static [&'static str] {
        match self.arch {
            "arm64" => &["arm64", "aarch64"],
            _ => &["x86_64", "x64", "amd64"],
        }
    }

    /// The kinds of file this system installs, the best one first.
    fn extensions(self) -> &'static [&'static str] {
        match self.os {
            "windows" => &[".zip"],
            // The disk image is what the program hands out for macOS; the
            // zip is what it handed out before, so a release that still has
            // one can be used.
            "macos" => &[".dmg", ".zip"],
            _ => &[".tar.gz"],
        }
    }

    /// A name for the system in the words of the page.
    pub fn label(self) -> String {
        format!("{} {}", self.os, self.arch)
    }
}

/// Picks the file of the release this computer can install.
///
/// The name is the whole rule: the build scripts name a file after the
/// program, the version, the system and the processor, so a file that has the
/// system and the processor in its name is the one for this computer. The
/// best extension is tried first, and the rest only when it is not there.
pub fn pick_asset(assets: &[Asset], platform: TargetPlatform) -> Option<&Asset> {
    for extension in platform.extensions() {
        let found = assets.iter().find(|asset| {
            let name = asset.name.to_ascii_lowercase();
            name.contains(platform.os)
                && platform.arch_names().iter().any(|arch| name.contains(arch))
                && name.ends_with(extension)
        });
        if found.is_some() {
            return found;
        }
    }
    None
}

/// What can be done with the release on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdatePlan {
    /// The program is downloaded, put in place of itself, and started again.
    ReplaceExecutable,
    /// The disk image is downloaded and opened, and the user moves the
    /// program into place.
    ///
    /// A macOS application that is replaced in place loses its signature, and
    /// the system refuses to start it; the disk image is the way the system
    /// expects an application to be installed.
    OpenDiskImage,
    /// Nothing on this computer can install the release.
    Unavailable(String),
}

/// Decides what to do with the release on this computer.
///
/// The kind of file decides as much as the system does ✓: the update of
/// Windows replaces the program ✓, so it needs the zip ✓, and the update of
/// macOS opens the disk image ✓, so it needs the dmg ✓. A macOS release that
/// still hands out the zip of the bundle is not installed by itself ✓:
/// unpacking it would lose the signature ✓, and the system would refuse the
/// program afterwards ✓.
///
/// A plan this computer cannot carry out comes with no asset ✓, so the page
/// says why instead of offering a button that cannot work ✓.
pub fn plan_for(assets: &[Asset], platform: TargetPlatform) -> (UpdatePlan, Option<Asset>) {
    let Some(asset) = pick_asset(assets, platform) else {
        return (
            UpdatePlan::Unavailable(format!(
                "这个版本的发行包里没有适合 {} 的安装包",
                platform.label()
            )),
            None,
        );
    };
    let name = asset.name.to_ascii_lowercase();
    let plan = match platform.os {
        "windows" => UpdatePlan::ReplaceExecutable,
        "macos" if name.ends_with(".dmg") => UpdatePlan::OpenDiskImage,
        "macos" => UpdatePlan::Unavailable(
            "这个版本的 macOS 文件是应用包的压缩包（zip），不能自己装：请到发行页下载后手动放进「应用程序」"
                .to_string(),
        ),
        other => UpdatePlan::Unavailable(format!("{other} 上还不能自动安装，请到发行页手动下载")),
    };
    match plan {
        UpdatePlan::Unavailable(_) => (plan, None),
        _ => (plan, Some(asset.clone())),
    }
}

/// The step of the download that is running.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Downloading,
    Verifying,
    Installing,
}

/// How far the download has come.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UpdateProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub step: Step,
}

/// What the page says about the download.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum UpdateStage {
    #[default]
    Idle,
    Running(UpdateProgress),
    Done {
        version: String,
        message: String,
    },
    Failed {
        message: String,
    },
}

impl UpdateStage {
    /// Whether a download or an install is running.
    pub fn is_running(&self) -> bool {
        matches!(self, UpdateStage::Running(_))
    }
}

/// The state of the check for a new version of the program, and of the
/// download that follows it.
#[derive(Clone, Debug, Default)]
pub struct UpdateState {
    /// Whether the check is running.
    pub checking: bool,
    /// The release that is newer — when there is one.
    ///
    /// It is the release itself and not only its version: the files of the
    /// release are what the download needs.
    pub release: Option<Release>,
    /// The download of the new version.
    pub stage: UpdateStage,
    /// What the check said.
    ///
    /// A network that does not answer is not a failure: the page then says
    /// that nothing was found.
    pub message: Option<String>,
}

impl UpdateState {
    /// The version that is newer, when there is one.
    pub fn available(&self) -> Option<&str> {
        self.release
            .as_ref()
            .map(|release| release.tag_name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str, digest: Option<&str>) -> Asset {
        Asset {
            name: name.to_string(),
            browser_download_url: format!("https://example.invalid/{name}"),
            size: 1024,
            digest: digest.map(str::to_string),
        }
    }

    /// The names are the ones the project really publishes (v0.3.1).
    fn published() -> Vec<Asset> {
        vec![
            asset("ClashHub-0.3.1-macos-arm64.dmg", None),
            asset("ClashHub-0.3.1-windows-arm64.zip", None),
            asset("ClashHub-0.3.1-windows-x86_64.zip", None),
        ]
    }

    #[test]
    fn the_page_of_the_releases_is_the_page_of_the_repository() {
        assert_eq!(
            releases_page("owner/name"),
            "https://github.com/owner/name/releases"
        );
    }

    /// The policy is shared through an issue of the repository ✓, and the
    /// issue starts from the template that asks for the exported file ✓.
    #[test]
    fn the_policy_is_shared_through_the_issue_template_of_the_repository() {
        assert_eq!(
            policy_share_page("owner/name"),
            "https://github.com/owner/name/issues/new?template=policy_share.yml"
        );
        // The name of the repository is trimmed, the way the releases page
        // trims it ✓.
        assert_eq!(
            policy_share_page(" owner/name "),
            "https://github.com/owner/name/issues/new?template=policy_share.yml"
        );
    }

    #[test]
    fn a_repository_without_a_name_is_refused() {
        assert!(fetch_latest_release("  ").is_err());
    }

    /// The default repository is the one the releases are really in: the
    /// check must not fail because the name in the code is not a repository.
    #[test]
    fn the_default_repository_names_the_repository_of_the_project() {
        assert_eq!(DEFAULT_REPOSITORY, "bugdebut/clashhub");
    }

    #[test]
    fn the_file_of_this_computer_is_the_one_with_its_system_and_processor() {
        let assets = published();
        let windows = TargetPlatform {
            os: "windows",
            arch: "x86_64",
        };
        assert_eq!(
            pick_asset(&assets, windows).map(|asset| asset.name.as_str()),
            Some("ClashHub-0.3.1-windows-x86_64.zip")
        );
        let arm = TargetPlatform {
            os: "windows",
            arch: "arm64",
        };
        assert_eq!(
            pick_asset(&assets, arm).map(|asset| asset.name.as_str()),
            Some("ClashHub-0.3.1-windows-arm64.zip")
        );
        let mac = TargetPlatform {
            os: "macos",
            arch: "arm64",
        };
        assert_eq!(
            pick_asset(&assets, mac).map(|asset| asset.name.as_str()),
            Some("ClashHub-0.3.1-macos-arm64.dmg")
        );
    }

    /// The zip of the bundle is what macOS was handed out as before the disk
    /// image came ✓. It is chosen — it is the file of this computer — but it
    /// is not installed by itself: unpacking it would lose the signature, so
    /// the page says why instead of offering a button.
    #[test]
    fn a_macos_zip_is_not_installed_by_itself() {
        let assets = vec![asset("ClashHub-0.3.1-macos-arm64.zip", None)];
        let mac = TargetPlatform {
            os: "macos",
            arch: "arm64",
        };
        assert_eq!(
            pick_asset(&assets, mac).map(|asset| asset.name.as_str()),
            Some("ClashHub-0.3.1-macos-arm64.zip")
        );
        let (plan, asset) = plan_for(&assets, mac);
        assert!(asset.is_none(), "no button for something that cannot work");
        match plan {
            UpdatePlan::Unavailable(reason) => assert!(reason.contains("zip")),
            other => panic!("unexpected plan: {other:?}"),
        }
    }

    #[test]
    fn a_release_without_a_file_for_this_computer_picks_nothing() {
        let assets = published();
        let linux = TargetPlatform {
            os: "linux",
            arch: "x86_64",
        };
        assert!(pick_asset(&assets, linux).is_none());
        let (plan, asset) = plan_for(&assets, linux);
        assert!(asset.is_none());
        match plan {
            UpdatePlan::Unavailable(reason) => assert!(reason.contains("linux")),
            other => panic!("unexpected plan: {other:?}"),
        }
    }

    #[test]
    fn windows_replaces_the_program_and_macos_opens_the_image() {
        let assets = published();
        let (plan, _) = plan_for(
            &assets,
            TargetPlatform {
                os: "windows",
                arch: "x86_64",
            },
        );
        assert_eq!(plan, UpdatePlan::ReplaceExecutable);
        let (plan, _) = plan_for(
            &assets,
            TargetPlatform {
                os: "macos",
                arch: "arm64",
            },
        );
        assert_eq!(plan, UpdatePlan::OpenDiskImage);
    }

    /// The whole way against the real releases of the project: the repository
    /// is there, the release carries a file for this computer, and its
    /// checksum matches.
    ///
    /// It downloads the file (a few megabytes) and deletes it again; it does
    /// not touch the program that runs, so it is safe to run on the machine
    /// the program is installed on. Run it by hand:
    ///
    /// ```text
    /// cargo test a_real_release_can_be_downloaded -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore]
    fn a_real_release_can_be_downloaded_and_checked_on_this_computer() {
        let release = fetch_latest_release(DEFAULT_REPOSITORY).expect("the release of the program");
        println!("tag: {}", release.tag_name);
        let platform = TargetPlatform::current();
        let (plan, asset) = plan_for(&release.assets, platform);
        let asset = asset.expect("a file for this computer");
        println!("platform: {platform:?}, plan: {plan:?}");
        println!("asset: {} ({} bytes)", asset.name, asset.size);
        println!("digest: {:?}", asset.digest);

        let progress = std::sync::Arc::new(std::sync::RwLock::new(UpdateProgress::default()));
        let (path, verified) = install::download_and_check(&asset, progress).expect("the download");
        let size = std::fs::metadata(&path).expect("the file").len();
        println!(
            "downloaded: {} ({size} bytes), verified: {verified}",
            path.display()
        );

        // The size of the release and the size of the file are the same: the
        // file that came down is the one that was published.
        assert_eq!(size, asset.size);
        assert!(verified, "the release publishes a checksum and it matched");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_version_is_compared_the_way_the_core_is() {
        assert!(is_newer("v0.5.0", "0.4.0"));
        assert!(!is_newer("v0.4.0", "0.4.0"));
        assert!(!is_newer("v0.3.1", "0.4.0"));
    }
}
