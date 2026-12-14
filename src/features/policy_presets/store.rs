//! The saved configurations on disk.
//!
//! The configurations live in the `policies` folder of the application data
//! directory, one YAML file each. The file name is the name of the
//! configuration.

use std::path::{Path, PathBuf};

use super::PolicyConfig;

/// The folder the saved configurations live in.
pub fn presets_dir() -> Result<PathBuf, String> {
    let directory =
        crate::features::core_manager::app_data_dir().map_err(|error| error.to_string())?;
    Ok(directory.join("policies"))
}

/// The name of the configuration that comes with the program.
///
/// It is not a file ✓: it is the default policy of the program ✓, so it can be
/// applied to a machine that already has groups and rules of its own ✓.
pub const BUILTIN_NAME: &str = "默认策略";

/// A saved configuration.
#[derive(Clone, Debug)]
pub struct Preset {
    /// The name of the configuration, which is the name of its file.
    pub name: String,
    /// The file it lives in.
    pub path: PathBuf,
    /// How many rules, policy groups and exit groups it holds.
    pub counts: (usize, usize, usize),
    /// The geo settings it was written with.
    pub geo: super::GeoSettings,
    /// The DNS settings it was written with.
    pub dns: super::DnsSettings,
    /// Whether the configuration comes with the program ✓.
    ///
    /// It has no file ✓, so it cannot be deleted ✓ nor exported as it is ✓.
    pub built_in: bool,
}

impl Preset {
    /// The configuration that comes with the program.
    ///
    /// The default policy of the program ✓: the policy groups and the routing
    /// rules of `src/config/default_policy.yaml` ✓.
    pub fn built_in(geo: super::GeoSettings) -> Result<Self, String> {
        let config = crate::features::default_policy::preset(geo)?;
        Ok(Self {
            counts: config.counts(),
            geo: config.geo,
            dns: config.dns,
            name: BUILTIN_NAME.to_string(),
            path: PathBuf::new(),
            built_in: true,
        })
    }
}

/// Lists the saved configurations.
///
/// A file that cannot be read is left out: it is not a configuration this
/// build can show, and one broken file should not hide the others.
pub fn list(directory: &Path) -> Vec<Preset> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut presets: Vec<Preset> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("yaml") {
                return None;
            }
            let text = std::fs::read_to_string(&path).ok()?;
            let config = PolicyConfig::from_yaml(&text).ok()?;
            let name = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or_default()
                .to_string();
            Some(Preset {
                counts: config.counts(),
                geo: config.geo,
                dns: config.dns,
                name,
                path,
                built_in: false,
            })
        })
        .collect();
    presets.sort_by(|left, right| left.name.cmp(&right.name));
    presets
}

/// Reads a configuration from a file.
pub fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("读取配置文件失败：{error}"))
}

/// Writes a configuration to a file.
///
/// The file is written whole: a half-written configuration would be read as a
/// broken one.
pub fn write(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("创建目录失败：{error}"))?;
    }
    std::fs::write(path, content).map_err(|error| format!("写入配置文件失败：{error}"))
}

/// Removes a configuration.
pub fn delete(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|error| format!("删除配置文件失败：{error}"))
}

/// The file a configuration with this name lives in.
pub fn path_of(directory: &Path, name: &str) -> PathBuf {
    directory.join(format!("{}.yaml", sanitize(name)))
}

/// A name that can be used as a file name.
///
/// The name the user gave is kept as it is in the configuration itself; only
/// the file name is cleaned, so a name with a slash cannot escape the folder.
pub fn sanitize(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|character| {
            if character == '/' || character == '\\' || character == ':' {
                '-'
            } else {
                character
            }
        })
        .collect();
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() {
        return "未命名".to_string();
    }
    cleaned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_becomes_a_file_name() {
        assert_eq!(sanitize("我的配置"), "我的配置");
        assert_eq!(sanitize("a/b"), "a-b");
        assert_eq!(sanitize("  "), "未命名");
    }

    #[test]
    fn the_built_in_configuration_is_the_default_policy() {
        let preset =
            Preset::built_in(crate::features::policy_presets::GeoSettings::default()).unwrap();
        assert!(preset.built_in);
        assert_eq!(preset.name, BUILTIN_NAME);
        // The policy groups and the rules of the default policy ✓.
        assert_eq!(preset.counts.1, 11, "the policy groups");
        assert_eq!(preset.counts.0, 39, "the rules");
        // It has no file ✓.
        assert!(preset.path.as_os_str().is_empty());
    }

    #[test]
    fn a_configuration_lives_in_its_own_file() {
        let directory = Path::new("/tmp/policies");
        assert_eq!(
            path_of(directory, "我的配置"),
            Path::new("/tmp/policies/我的配置.yaml")
        );
    }
}
