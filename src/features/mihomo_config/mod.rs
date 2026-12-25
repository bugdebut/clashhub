use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use gpui_kit::{App, AsyncApp, Global, Task};
use serde_yaml::{Mapping, Value};

use crate::features::config_support::{
    atomic_write, deep_merge, difference, empty_mapping, parse_list, prune_empty, remove_value_at,
    scalar_text, set_value_at, value_at,
};
use crate::features::core_manager;
use crate::features::runtime_config;
use crate::features::subscription_manager::store::SubscriptionStore;

pub mod fields;

use fields::{Platform, PlatformScope};

pub const DEFAULT_CONFIG_YAML: &str = include_str!("../../config/default.yaml");

/// The options the kernel does not read any more.
///
/// `global-client-fingerprint` was removed from the kernel: it logs an error on every start when the
/// option is set, so a configuration that still carries it is cleaned up when it is read.
const REMOVED_OPTIONS: [&str; 1] = ["global-client-fingerprint"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConfigCategory {
    Global,
    Dns,
    Tun,
    Ntp,
    External,
}

impl ConfigCategory {
    pub const ALL: [Self; 5] = [
        Self::Global,
        Self::Dns,
        Self::Tun,
        Self::Ntp,
        Self::External,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Global => "全局配置",
            Self::Dns => "DNS 配置",
            Self::Tun => "TUN 配置",
            Self::Ntp => "NTP 配置",
            Self::External => "外部控制",
        }
    }

    fn from_path(path: &str) -> Self {
        match path.split('.').next() {
            Some("dns") => Self::Dns,
            Some("tun") => Self::Tun,
            Some("ntp") => Self::Ntp,
            // The options of the controller of the core ✓: they belong
            // together ✓, so they have a category of their own ✓.
            Some(
                "external-controller"
                | "external-controller-cors"
                | "external-controller-unix"
                | "external-controller-pipe"
                | "external-controller-tls"
                | "external-controller-routing-mark"
                | "external-doh-server"
                | "secret"
                | "external-ui"
                | "external-ui-name"
                | "external-ui-url",
            ) => Self::External,
            _ => Self::Global,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ConfigFieldKind {
    Switch,
    Input,
    Textarea,
    Dropdown(Vec<(String, String)>),
    NumberInput {
        min: f64,
    },
    /// One network interface of the computer, or the automatic choice.
    Interface,
    /// A list of network interfaces of the computer.
    InterfaceList,
    /// A value the program writes itself: it is shown, but it cannot be changed.
    Readonly,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConfigField {
    pub path: String,
    /// The Chinese name of the option, shown as the label of the field.
    pub title: String,
    /// The key of the option in the configuration, shown with the description.
    pub key: String,
    pub description: Option<String>,
    /// The platforms the kernel reads the option on.
    pub scope: PlatformScope,
    pub kind: ConfigFieldKind,
    pub default: Value,
}

impl ConfigField {
    pub fn is_list(&self) -> bool {
        self.default.is_sequence()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConfigGroup {
    pub category: ConfigCategory,
    pub title: String,
    /// The platforms the options of the group work on.
    pub scope: PlatformScope,
    pub fields: Vec<ConfigField>,
}

#[derive(Debug)]
pub struct MihomoSettings {
    default_root: Value,
    values: Value,
    groups: Vec<ConfigGroup>,
    storage_path: Option<PathBuf>,
    persistence_error: Option<String>,
    save_task: Option<Task<()>>,
    /// The task that writes the runtime configuration.
    runtime_task: Option<Task<()>>,
    save_generation: u64,
}

impl Global for MihomoSettings {}

impl MihomoSettings {
    pub fn from_yaml(yaml: &str) -> Result<Self, String> {
        let document: Value = serde_yaml::from_str(yaml).map_err(|error| error.to_string())?;
        let default_root = mihomo_root(&document)?;
        let groups = build_groups(&default_root)?;
        Ok(Self {
            values: default_root.clone(),
            default_root,
            groups,
            storage_path: None,
            persistence_error: None,
            save_task: None,
            runtime_task: None,
            save_generation: 0,
        })
    }

    fn from_yaml_and_path(yaml: &str, path: PathBuf) -> Result<Self, String> {
        let mut settings = Self::from_yaml(yaml)?;
        settings.storage_path = Some(path.clone());
        match read_overrides(&path) {
            Ok(Some(overrides)) => {
                settings.values = deep_merge(&settings.default_root, &overrides);
                // A whole number that an older version saved as a float is
                // read as an integer again.
                let default_root = settings.default_root.clone();
                keep_integer_types(&default_root, &mut settings.values);
                for path in REMOVED_OPTIONS {
                    remove_value_at(&mut settings.values, path);
                }
            }
            Ok(None) => {}
            Err(error) => {
                settings.persistence_error = Some(format!("读取自定义配置失败：{error}"));
            }
        }
        Ok(settings)
    }

    /// The groups of one category, the options every platform reads first.
    ///
    /// The options of a single platform go last: they are not read on this machine, so they do not
    /// belong between the options that are.
    pub fn groups_for(&self, category: ConfigCategory) -> Vec<ConfigGroup> {
        let mut general = Vec::new();
        let mut platform = Vec::new();
        for group in self
            .groups
            .iter()
            .filter(|group| group.category == category)
        {
            if group.scope.platforms().is_some() {
                platform.push(group.clone());
            } else {
                general.push(group.clone());
            }
        }
        general.extend(platform);
        general
    }

    /// The groups of one category the kernel reads on `platform`.
    ///
    /// The options of the other platforms and the ones that do not work on `platform` are left
    /// out, and a group that has no option left is not returned. Hiding is for the page only: the
    /// values stay in the settings and in the runtime configuration.
    pub fn groups_for_platform(
        &self,
        category: ConfigCategory,
        platform: Option<Platform>,
    ) -> Vec<ConfigGroup> {
        self.groups_for(category)
            .into_iter()
            .filter(|group| group.scope.applies_on(platform))
            .filter_map(|group| {
                let ConfigGroup {
                    category,
                    title,
                    scope,
                    fields,
                } = group;
                let fields = fields
                    .into_iter()
                    .filter(|field| field.scope.applies_on(platform))
                    .collect::<Vec<_>>();
                (!fields.is_empty()).then(|| ConfigGroup {
                    category,
                    title,
                    scope,
                    fields,
                })
            })
            .collect()
    }

    pub fn bool_value(cx: &App, path: &str) -> bool {
        cx.global::<Self>()
            .value(path)
            .as_bool()
            .unwrap_or_else(|| panic!("{path} is not a boolean setting"))
    }

    pub fn text_value(cx: &App, path: &str) -> String {
        cx.global::<Self>()
            .value(path)
            .as_str()
            .unwrap_or_else(|| panic!("{path} is not a text setting"))
            .to_string()
    }

    /// The value of an option the program writes itself.
    ///
    /// The local socket and the named pipe are the program's own ✓: the core listens there ✓,
    /// so the user cannot change them ✓. The page shows where they are ✓.
    pub fn program_owned_value(path: &str) -> Option<String> {
        match path {
            "external-controller-unix" | "external-controller-pipe" => {
                Some(core_manager::local_controller_path())
            }
            _ => None,
        }
    }

    pub fn list_value(cx: &App, path: &str) -> String {
        cx.global::<Self>()
            .value(path)
            .as_sequence()
            .unwrap_or_else(|| panic!("{path} is not a list setting"))
            .iter()
            .map(scalar_text)
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn number_value(cx: &App, path: &str) -> f64 {
        cx.global::<Self>()
            .value(path)
            .as_f64()
            .unwrap_or_else(|| panic!("{path} is not a numeric setting"))
    }

    /// The options of a section of the configuration, by its path.
    ///
    /// A section the configuration does not have is an empty mapping ✓, so a
    /// path that is not there is not an error ✓.
    pub fn mapping_at(&self, path: &str) -> Mapping {
        value_at(&self.values, path)
            .and_then(Value::as_mapping)
            .cloned()
            .unwrap_or_default()
    }

    /// Replaces a whole part of the configuration, e.g. a section and the
    /// options under it.
    ///
    /// A mapping and a list of them are written as they are ✓, which the text
    /// of a single option cannot say ✓. The value goes into the file of the
    /// settings ✓ and the runtime configuration is written again ✓, like any
    /// other change ✓.
    pub fn replace_at(cx: &mut App, path: &str, value: Value) {
        Self::set_value(cx, path, value, false);
    }

    /// The text of a setting, by its path.
    ///
    /// The path may point into a setting, e.g. `geox-url.geosite`.
    pub fn text_at(&self, path: &str) -> String {
        self.value(path).as_str().unwrap_or_default().to_string()
    }

    /// Whether a setting is on, by its path.
    pub fn bool_at(&self, path: &str) -> bool {
        self.value(path).as_bool().unwrap_or_default()
    }

    /// The number of a setting, by its path.
    pub fn number_at(&self, path: &str) -> f64 {
        self.value(path).as_f64().unwrap_or_default()
    }

    pub fn set_bool(cx: &mut App, path: &str, value: bool) {
        Self::set_value(cx, path, Value::from(value), false);
    }

    /// Saves a setting already applied to the running core, without writing
    /// the whole runtime configuration again.
    ///
    /// The settings file keeps the value for the next start, and the existing
    /// runtime configuration is changed at the same path so a later reload
    /// does not put the old value back. The subscription database is not read
    /// and the core is not reloaded: the caller has already changed the core
    /// through its controller.
    pub fn set_live_bool(cx: &mut App, path: &str, value: bool) -> Result<(), String> {
        Self::set_live(cx, path, Value::from(value))
    }

    pub fn set_live_text(cx: &mut App, path: &str, value: String) -> Result<(), String> {
        Self::set_live(cx, path, Value::from(value))
    }

    fn set_live(cx: &mut App, path: &str, value: Value) -> Result<(), String> {
        let saved = {
            let settings = cx.global_mut::<Self>();
            settings.set(path, value.clone());
            let result = settings.save_overrides();
            settings.persistence_error = result.as_ref().err().cloned();
            result
        };
        if let Err(error) = saved {
            cx.refresh_windows();
            return Err(error);
        }
        if let Err(error) = update_runtime_setting(path, &value) {
            crate::features::logging::warn(
                "config",
                &format!("运行时配置没有跟着写入 {path}：{error}"),
            );
        }
        cx.refresh_windows();
        Ok(())
    }

    pub fn set_text(cx: &mut App, path: &str, value: String) {
        Self::set_value(cx, path, Value::from(value), true);
    }

    pub fn set_list(cx: &mut App, path: &str, value: String) {
        let numeric = cx.global::<Self>().list_is_numeric(path);
        let values = match parse_list(&value, numeric, path) {
            Ok(values) => values,
            Err(error) => {
                cx.global_mut::<Self>().persistence_error = Some(error);
                cx.refresh_windows();
                return;
            }
        };
        Self::set_value(cx, path, Value::Sequence(values), true);
    }

    pub fn set_number(cx: &mut App, path: &str, value: f64) {
        Self::set_value(cx, path, number_setting(value), false);
    }

    pub fn is_modified(cx: &App) -> bool {
        let settings = cx.global::<Self>();
        settings.values != settings.default_root
    }

    pub fn persistence_error(cx: &App) -> Option<String> {
        cx.global::<Self>().persistence_error.clone()
    }

    /// Forgets why the settings could not be written ✓, so the notice on the
    /// page can be closed ✓.
    pub fn clear_persistence_error(cx: &mut App) {
        cx.global_mut::<Self>().persistence_error = None;
    }

    pub fn reset(cx: &mut App) {
        let result = {
            let settings = cx.global_mut::<Self>();
            settings.save_generation += 1;
            settings.save_task = None;
            settings.values = settings.default_root.clone();
            settings.save_overrides()
        };
        cx.global_mut::<Self>().persistence_error = result.err();
        if cx.global::<Self>().persistence_error.is_none() {
            regenerate_runtime(cx);
        }
        cx.refresh_windows();
    }

    #[allow(dead_code)]
    pub fn runtime_yaml(&self) -> Result<String, String> {
        serde_yaml::to_string(&self.runtime_root()).map_err(|error| error.to_string())
    }

    pub fn runtime_value(&self) -> Value {
        self.runtime_root()
    }

    fn runtime_root(&self) -> Value {
        let overrides = difference(&self.default_root, &self.values).unwrap_or_else(empty_mapping);
        let merged = deep_merge(&self.default_root, &overrides);
        prune_empty(merged).unwrap_or_else(empty_mapping)
    }

    fn value(&self, path: &str) -> &Value {
        value_at(&self.values, path).unwrap_or_else(|| panic!("unknown mihomo setting: {path}"))
    }

    pub fn is_list(&self, path: &str) -> bool {
        self.groups
            .iter()
            .flat_map(|group| &group.fields)
            .find(|field| field.path == path)
            .is_some_and(ConfigField::is_list)
    }

    fn list_is_numeric(&self, path: &str) -> bool {
        let default = &self
            .groups
            .iter()
            .flat_map(|group| &group.fields)
            .find(|field| field.path == path)
            .unwrap_or_else(|| panic!("unknown mihomo setting: {path}"))
            .default;
        default
            .as_sequence()
            .and_then(|items| items.first())
            .is_some_and(Value::is_number)
            || matches!(
                path,
                "tun.include-uid-range"
                    | "tun.exclude-uid"
                    | "tun.exclude-uid-range"
                    | "tun.include-android-user"
            )
    }

    fn set(&mut self, path: &str, value: Value) {
        set_value_at(&mut self.values, path, value, "unknown mihomo setting");
    }

    fn set_value(cx: &mut App, path: &str, value: Value, debounce: bool) {
        let (should_schedule, saved) = {
            let settings = cx.global_mut::<Self>();
            settings.set(path, value);
            if debounce {
                if settings.storage_path.is_some() {
                    settings.save_generation += 1;
                    (true, true)
                } else {
                    (false, true)
                }
            } else {
                let result = settings.save_overrides();
                let error = result.err();
                settings.persistence_error = error.clone();
                (false, error.is_none())
            }
        };
        if should_schedule {
            Self::schedule_save(cx);
        }
        if !debounce {
            // The runtime configuration follows the change ✓, so the core
            // gets the new value ✓.
            //
            // A change that could not be saved ✓ is not written into the
            // runtime configuration ✓, so the file and the saved settings
            // stay the same ✓.
            if saved {
                regenerate_runtime(cx);
            }
            cx.refresh_windows();
        }
    }

    fn schedule_save(cx: &mut App) {
        let generation = cx.global::<Self>().save_generation;
        let task = cx.spawn(move |cx: &mut gpui_kit::AsyncApp| {
            let cx = cx.clone();
            async move {
                cx.background_executor()
                    .timer(Duration::from_millis(350))
                    .await;
                cx.update(|cx| {
                    let result = {
                        let settings = cx.global_mut::<Self>();
                        if settings.save_generation != generation {
                            return;
                        }
                        let result = settings.save_overrides();
                        settings.persistence_error = result.as_ref().err().cloned();
                        Some(result)
                    };
                    if result.is_some() {
                        regenerate_runtime(cx);
                        cx.refresh_windows();
                    }
                });
            }
        });
        cx.global_mut::<Self>().save_task = Some(task);
    }

    /// Takes the configuration the user wrote in the runtime configuration.
    ///
    /// The user may edit the runtime configuration in the editor of the system
    /// ✓ and save it ✓; the program reads it back ✓ and puts the changes into
    /// the overrides ✓, so the next time the runtime configuration is written,
    /// the change is still there ✓.
    ///
    /// The parts the program writes itself — the nodes, the proxy groups and
    /// the rules — are not taken ✓, so the nodes are not written twice ✓.
    pub fn take_custom(cx: &mut App, value: Value) -> Result<(), String> {
        let result = {
            let settings = cx.global_mut::<Self>();
            // The parts the program writes itself are not the user's ✓, so
            // they are not taken ✓: the nodes would be written twice ✓.
            let mut user = value.as_mapping().cloned().unwrap_or_default();
            for key in GENERATED {
                user.remove(key);
            }
            // The nameservers the program writes itself ✓.
            if let Some(Value::Mapping(dns)) = user.get_mut("dns") {
                for key in GENERATED_NAMESERVERS {
                    dns.remove(key);
                }
            }
            // The change the user made goes over the configuration ✓, so the
            // settings the runtime does not have keep their value ✓.
            settings.values = deep_merge(&settings.values, &Value::Mapping(user));
            settings.save_overrides()
        };
        let error = result.err();
        cx.global_mut::<Self>().persistence_error = error.clone();
        match error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn save_overrides(&self) -> Result<(), String> {
        let Some(path) = &self.storage_path else {
            return Ok(());
        };
        let overrides = difference(&self.default_root, &self.values).unwrap_or_else(empty_mapping);
        let yaml =
            serde_yaml::to_string(&wrap_root(overrides)).map_err(|error| error.to_string())?;
        let result = atomic_write(path, yaml.as_bytes())
            .map_err(|error| format!("保存自定义配置失败：{error}"));
        // The host reads the file again when the main-window process saved it.
        if result.is_ok() {
            crate::features::config_change::notify();
        }
        result
    }
}

/// The parts of the runtime configuration the program writes itself.
///
/// They are not the user's ✓, so they are not taken back into the
/// configuration of the program ✓: the nodes would be written twice ✓.
const GENERATED: [&str; 7] = [
    "proxies",
    "proxy-providers",
    "rule-providers",
    "proxy-groups",
    "rules",
    "external-controller-unix",
    "external-controller-pipe",
];

/// The nameservers the program writes itself.
const GENERATED_NAMESERVERS: [&str; 2] =
    ["proxy-server-nameserver", "proxy-server-nameserver-policy"];

/// Writes the runtime configuration ✓.
///
/// The work happens on a thread of its own ✓: reading the database and
/// writing the file are not quick ✓, and the page should not wait for them
/// ✓.
///
/// The result is put back into the settings ✓ when the thread is done ✓, so
/// a problem is still shown on the page ✓.
fn regenerate_runtime(cx: &mut App) {
    let settings = cx.global::<MihomoSettings>();
    let Some(directory) = settings
        .storage_path
        .as_deref()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
    else {
        return;
    };
    let custom = settings.runtime_value();
    let health_check = crate::features::runtime_config::ProviderHealthCheck {
        url: crate::features::application_config::ApplicationSettings::speed_test_url(cx),
        timeout_ms: crate::features::application_config::ApplicationSettings::speed_test_timeout(
            cx,
        ),
    };
    let (tx, rx) = std::sync::mpsc::channel::<(Result<Vec<String>, String>, Option<String>)>();
    std::thread::spawn(move || {
        let result = match SubscriptionStore::from_app_data() {
            Ok(store) => runtime_config::regenerate(
                &custom,
                &store,
                &directory.join("runtime.yaml"),
                &health_check,
            ),
            Err(error) => Err(format!("生成运行时配置失败：{error}")),
        };
        // The core does not watch the file ✓, so it is told ✓ — that takes
        // a moment ✓, so it happens here ✓ and not on the thread of the
        // interface ✓.
        let reload = crate::features::mihomo_controller::reload_runtime_config().err();
        let _ = tx.send((result, reload));
    });
    let task = cx.spawn(move |cx: &mut AsyncApp| {
        let cx = cx.clone();
        async move {
            let (result, reload) = loop {
                match rx.try_recv() {
                    Ok(result) => break result,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(50))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                }
            };
            cx.update(|cx| {
                // The warnings go into the log ✓; only a configuration that
                // could not be written is shown on the page ✓.
                if let Some(problem) = crate::features::runtime_config::problem_to_show(result) {
                    let settings = cx.global_mut::<MihomoSettings>();
                    settings.persistence_error =
                        Some(append_error(settings.persistence_error.take(), problem));
                }
                // The core did not take the new configuration ✓, so the
                // reason is written into the log ✓.
                if let Some(error) = reload {
                    crate::features::logging::warn(
                        "core",
                        &format!("内核没有收下新的配置：{error}"),
                    );
                }
                // The core may listen on another port now ✓, so the
                // system proxy is put on the system again ✓.
                if let Err(error) = crate::features::system_proxy::refresh(cx) {
                    crate::features::logging::error(
                        "system-proxy",
                        &format!("设置系统代理失败：{error}"),
                    );
                }
                cx.refresh_windows();
            });
        }
    });
    cx.global_mut::<MihomoSettings>().runtime_task = Some(task);
}

/// Writes one setting into the existing runtime configuration, when there is
/// one, without generating the file again.
fn update_runtime_setting(path: &str, value: &Value) -> Result<(), String> {
    let runtime_path = core_manager::runtime_config_path().map_err(|error| error.to_string())?;
    let text = match fs::read_to_string(&runtime_path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("读取运行时配置失败：{error}")),
    };
    let mut document: Value =
        serde_yaml::from_str(&text).map_err(|error| format!("运行时配置无法解析：{error}"))?;
    set_runtime_path(&mut document, path, value.clone())?;
    let yaml = serde_yaml::to_string(&document).map_err(|error| error.to_string())?;
    atomic_write(&runtime_path, yaml.as_bytes())
}

/// Sets a dotted path in a YAML document, creating a missing parent mapping.
fn set_runtime_path(root: &mut Value, path: &str, value: Value) -> Result<(), String> {
    let mut keys = path.split('.').peekable();
    let mut current = root;
    while let Some(key) = keys.next() {
        if !current.is_mapping() {
            return Err(format!("运行时配置不是映射：{path}"));
        }
        let mapping = current
            .as_mapping_mut()
            .ok_or_else(|| format!("运行时配置不是映射：{path}"))?;
        if keys.peek().is_none() {
            mapping.insert(Value::from(key), value);
            return Ok(());
        }
        let next = mapping
            .entry(Value::from(key))
            .or_insert_with(|| Value::Mapping(Mapping::new()));
        if !next.is_mapping() {
            return Err(format!("运行时配置里的 {key} 不是映射：{path}"));
        }
        current = next;
    }
    Err("设置的路径是空的".to_string())
}

fn append_error(existing: Option<String>, problem: String) -> String {
    match existing {
        Some(existing) => format!("{existing}；{problem}"),
        None => problem,
    }
}

/// Reads the saved Mihomo settings again.
///
/// The host calls this when the main-window process changed the settings: its
/// proxy guard and PAC file read the port and the address from here.
pub fn reload(cx: &mut App) -> Result<(), String> {
    let directory = core_manager::app_data_dir().map_err(|error| error.to_string())?;
    let settings =
        MihomoSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, directory.join("settings.yaml"))?;
    cx.set_global(settings);
    Ok(())
}

pub fn init(cx: &mut App) {
    let settings = match core_manager::app_data_dir() {
        Ok(directory) => {
            MihomoSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, directory.join("settings.yaml"))
        }
        Err(error) => MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).map(|mut settings| {
            settings.persistence_error = Some(format!("无法确定配置目录：{error}"));
            settings
        }),
    }
    .unwrap_or_else(|error| panic!("invalid embedded mihomo configuration: {error}"));
    cx.set_global(settings);
}

fn mihomo_root(document: &Value) -> Result<Value, String> {
    if let Some(root) = document
        .as_mapping()
        .and_then(|mapping| mapping.get("mihomo"))
        .and_then(Value::as_mapping)
        .and_then(|mapping| mapping.get("root"))
        .filter(|root| root.is_mapping())
    {
        return Ok(root.clone());
    }

    let mut root = document.clone();
    let is_empty = root
        .as_mapping_mut()
        .map(|mapping| {
            mapping.remove(Value::from("application"));
            mapping.is_empty()
        })
        .unwrap_or(true);
    if is_empty
        && document
            .as_mapping()
            .is_some_and(|mapping| mapping.is_empty())
    {
        return Ok(empty_mapping());
    }
    if is_empty {
        Err("mihomo configuration not found or not a mapping".to_string())
    } else {
        Ok(root)
    }
}

fn wrap_root(root: Value) -> Value {
    root
}

fn read_overrides(path: &Path) -> Result<Option<Value>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let yaml = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let document: Value = serde_yaml::from_str(&yaml).map_err(|error| error.to_string())?;
    mihomo_root(&document).map(Some)
}

/// The value a number typed into the page takes.
///
/// A whole number stays an integer: the kernel reads ports, timeouts and sizes as integers, and
/// `7894.0` in the runtime configuration is not what the user typed.
fn number_setting(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() <= 9.0e15 {
        Value::from(value as i64)
    } else {
        Value::from(value)
    }
}

/// Puts the numbers of the saved overrides back into the type the default has.
///
/// An integer that was written as a float (`7894.0`) is read as an integer again, so a
/// configuration saved by an older version does not carry the float into the runtime file.
fn keep_integer_types(default: &Value, values: &mut Value) {
    match (default, values) {
        (Value::Mapping(default), Value::Mapping(values)) => {
            for (key, default_value) in default {
                if let Some(value) = values.get_mut(key) {
                    keep_integer_types(default_value, value);
                }
            }
        }
        (Value::Sequence(default), Value::Sequence(values)) => {
            for (default_value, value) in default.iter().zip(values.iter_mut()) {
                keep_integer_types(default_value, value);
            }
        }
        (Value::Number(default), Value::Number(value))
            if (default.is_i64() || default.is_u64()) && !value.is_i64() && !value.is_u64() =>
        {
            if let Some(float) = value.as_f64() {
                if float.fract() == 0.0 && float.abs() <= 9.0e15 {
                    *value = serde_yaml::Number::from(float as i64);
                }
            }
        }
        _ => {}
    }
}

fn build_groups(root: &Value) -> Result<Vec<ConfigGroup>, String> {
    let root = root
        .as_mapping()
        .ok_or_else(|| "mihomo.root must be a mapping".to_string())?;
    // The options of the root of the configuration ✓, by the category they belong to ✓.
    let mut root_fields: BTreeMap<ConfigCategory, Vec<ConfigField>> = BTreeMap::new();
    // The groups of the sections that hold options of their own ✓.
    let mut nested: BTreeMap<ConfigCategory, Vec<ConfigGroup>> = BTreeMap::new();
    for (key, value) in root {
        let key = key
            .as_str()
            .ok_or_else(|| "mihomo.root contains a non-string key".to_string())?;
        let category = ConfigCategory::from_path(key);
        match value {
            Value::Mapping(mapping) => {
                let title = match category {
                    ConfigCategory::Global | ConfigCategory::External => key.to_string(),
                    ConfigCategory::Dns | ConfigCategory::Tun | ConfigCategory::Ntp => {
                        "基础设置".to_string()
                    }
                };
                append_mapping_groups(
                    nested.entry(category).or_default(),
                    category,
                    key,
                    &title,
                    mapping,
                );
            }
            _ => match category {
                ConfigCategory::Dns | ConfigCategory::Tun | ConfigCategory::Ntp => {
                    return Err(format!("{key} must be a mapping"));
                }
                category => {
                    root_fields
                        .entry(category)
                        .or_default()
                        .push(make_field(key, key, value));
                }
            },
        }
    }
    let mut groups = Vec::new();
    for category in ConfigCategory::ALL {
        if let Some(fields) = root_fields.remove(&category) {
            if category == ConfigCategory::External {
                // The options of one platform go into a group of their own ✓, so
                // that the options that do nothing on this machine are not mixed
                // with the ones that do ✓.
                push_platform_groups(&mut groups, category, "基础设置", fields);
            } else {
                groups.push(ConfigGroup {
                    category,
                    title: "基础设置".to_string(),
                    scope: PlatformScope::Any,
                    fields,
                });
            }
        }
        if let Some(list) = nested.remove(&category) {
            groups.extend(list);
        }
    }
    Ok(groups)
}

fn append_mapping_groups(
    groups: &mut Vec<ConfigGroup>,
    category: ConfigCategory,
    prefix: &str,
    title: &str,
    mapping: &Mapping,
) {
    let mut fields = Vec::new();
    for (key, value) in mapping {
        let Some(key) = key.as_str() else {
            continue;
        };
        let path = format!("{prefix}.{key}");
        if let Value::Mapping(mapping) = value {
            append_mapping_groups(groups, category, &path, key, mapping);
        } else {
            fields.push(make_field(&path, key, value));
        }
    }
    if fields.is_empty() {
        return;
    }
    push_platform_groups(groups, category, title, fields);
}

/// Adds the options of one section to the groups.
///
/// The options the kernel reads on some platforms only go into a group of their own ✓, so
/// that the options that do nothing on this machine are not mixed with the ones that do ✓.
fn push_platform_groups(
    groups: &mut Vec<ConfigGroup>,
    category: ConfigCategory,
    title: &str,
    fields: Vec<ConfigField>,
) {
    let mut general = Vec::new();
    let mut by_platform: BTreeMap<&'static [Platform], Vec<ConfigField>> = BTreeMap::new();
    for field in fields {
        match field.scope.platforms() {
            Some(platforms) => by_platform.entry(platforms).or_default().push(field),
            None => general.push(field),
        }
    }
    if !general.is_empty() {
        groups.push(ConfigGroup {
            category,
            title: title.to_string(),
            scope: PlatformScope::Any,
            fields: general,
        });
    }
    for (platforms, fields) in by_platform {
        let group_title = if title == "基础设置" {
            format!("仅 {}", platform_label(platforms))
        } else {
            format!("{title} · 仅 {}", platform_label(platforms))
        };
        groups.push(ConfigGroup {
            category,
            title: group_title,
            scope: PlatformScope::Only(platforms),
            fields,
        });
    }
}

/// The names of the platforms an option belongs to.
fn platform_label(platforms: &[Platform]) -> String {
    platforms
        .iter()
        .map(|platform| platform.label())
        .collect::<Vec<_>>()
        .join("、")
}

fn make_field(path: &str, key: &str, value: &Value) -> ConfigField {
    let meta = fields::meta_for(path);
    let mut description = meta.map(|meta| meta.description.to_string());
    if value.is_sequence() {
        let hint = if list_is_numeric(value) {
            "每行一个数字，空行会被忽略"
        } else {
            "每行一个值，空行会被忽略"
        };
        description = Some(match description {
            Some(existing) => format!("{existing}；{hint}"),
            None => hint.to_string(),
        });
    }
    ConfigField {
        path: path.to_string(),
        title: meta
            .map(|meta| meta.title.to_string())
            .unwrap_or_else(|| key.to_string()),
        key: key.to_string(),
        description,
        scope: meta.map(|meta| meta.scope).unwrap_or(PlatformScope::Any),
        kind: field_kind(path, value),
        default: value.clone(),
    }
}

/// Whether a list holds numbers instead of text.
fn list_is_numeric(value: &Value) -> bool {
    value
        .as_sequence()
        .and_then(|items| items.first())
        .is_some_and(Value::is_number)
}

fn field_kind(path: &str, value: &Value) -> ConfigFieldKind {
    let dropdown = |options: &[(&str, &str)]| {
        ConfigFieldKind::Dropdown(
            options
                .iter()
                .map(|(value, label)| (value.to_string(), label.to_string()))
                .collect(),
        )
    };
    match path {
        // The local socket and the named pipe are the program's own ✓.
        "external-controller-unix" | "external-controller-pipe" => ConfigFieldKind::Readonly,
        "interface-name" => ConfigFieldKind::Interface,
        "tun.include-interface" | "tun.exclude-interface" => ConfigFieldKind::InterfaceList,
        "mode" => dropdown(&[
            ("rule", "规则匹配"),
            ("global", "全局代理"),
            ("direct", "全局直连"),
        ]),
        "log-level" => dropdown(&[
            ("silent", "silent"),
            ("error", "error"),
            ("warning", "warning"),
            ("info", "info"),
            ("debug", "debug"),
        ]),
        "find-process-mode" => dropdown(&[("always", "开启"), ("strict", "默认"), ("off", "关闭")]),
        "geodata-loader" => dropdown(&[
            ("standard", "标准加载器"),
            ("memconservative", "优化加载器"),
        ]),
        "dns.cache-algorithm" => dropdown(&[("lru", "LRU"), ("arc", "ARC")]),
        "dns.enhanced-mode" => dropdown(&[("fake-ip", "Fake IP"), ("redir-host", "Redir Host")]),
        "dns.fake-ip-filter-mode" => dropdown(&[
            ("blacklist", "黑名单"),
            ("whitelist", "白名单"),
            ("rule", "规则"),
        ]),
        "tun.stack" => dropdown(&[
            ("system", "System"),
            ("gvisor", "gVisor"),
            ("mixed", "Mixed"),
            ("mips", "MIPS"),
        ]),
        "tun.dns-mode" => dropdown(&[
            ("disabled", "Disabled"),
            ("native", "Native"),
            ("hijack", "Hijack"),
        ]),
        "tun.congestion-controller" => dropdown(&[
            ("cubic", "CUBIC"),
            ("reno", "Reno"),
            ("bbr", "BBR"),
            ("bbr3", "BBR3"),
        ]),
        _ => match value {
            Value::Bool(_) => ConfigFieldKind::Switch,
            Value::Number(_) => ConfigFieldKind::NumberInput { min: 0.0 },
            Value::Sequence(_) => ConfigFieldKind::Textarea,
            Value::String(_) if path == "tls.ech-key" => ConfigFieldKind::Textarea,
            _ => ConfigFieldKind::Input,
        },
    }
}

#[cfg(test)]
mod tests {
    /// A whole number typed into the page stays an integer ✓.
    #[test]
    fn a_whole_number_stays_an_integer() {
        let value = number_setting(7894.0);
        assert_eq!(value.as_i64(), Some(7894), "the port is an integer");
        assert!(value.as_f64().is_some(), "it still reads as a number");
        // A number with a fraction stays what it is ✓.
        assert_eq!(number_setting(1.5).as_f64(), Some(1.5));
    }

    /// A whole number that was saved as a float is read as an integer again ✓.
    #[test]
    fn a_whole_number_saved_as_a_float_is_read_as_an_integer() {
        let settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        let saved: Value = serde_yaml::from_str("mixed-port: 7894.0\n").unwrap();
        let mut values = deep_merge(&settings.default_root, &saved);
        keep_integer_types(&settings.default_root, &mut values);
        assert_eq!(
            value_at(&values, "mixed-port").and_then(Value::as_i64),
            Some(7894)
        );
        let yaml = serde_yaml::to_string(&values).unwrap();
        assert!(yaml.contains("mixed-port: 7894\n"), "{yaml}");
    }

    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    /// The defaults are the ones the configuration script produces.
    #[test]
    fn the_defaults_are_the_ones_of_the_configuration_script() {
        let settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        let root = &settings.default_root;
        let text = |path: &str| {
            value_at(root, path)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let flag = |path: &str| {
            value_at(root, path)
                .and_then(Value::as_bool)
                .unwrap_or(false)
        };
        assert_eq!(
            value_at(root, "mixed-port").and_then(Value::as_u64),
            Some(7894)
        );
        assert_eq!(text("log-level"), "warning");
        assert!(!flag("ipv6"));
        assert!(flag("geo-auto-update"));
        assert_eq!(
            text("geox-url.asn"),
            "https://github.com/xishang0128/geoip/releases/download/latest/GeoLite2-ASN.mmdb"
        );
        assert!(flag("dns.enable"));
        assert_eq!(text("dns.enhanced-mode"), "fake-ip");
        assert_eq!(text("dns.fake-ip-filter-mode"), "whitelist");
        assert!(value_at(root, "dns.nameserver-policy").is_some());
        // The core refuses a configuration whose respect-rules is on and whose
        // proxy-server-nameserver is empty.
        assert_eq!(
            value_at(root, "dns.proxy-server-nameserver"),
            Some(&Value::Sequence(vec![
                Value::from("https://doh.pub/dns-query"),
                Value::from("https://dns.alidns.com/dns-query"),
            ]))
        );
        // The TUN stays off; the rest of it is the script's.
        assert!(!flag("tun.enable"));
        assert_eq!(text("tun.stack"), "mixed");
        assert!(flag("ntp.enable"));
    }

    /// The sniffer is the one the configuration script produces.
    #[test]
    fn the_sniffer_is_the_one_of_the_configuration_script() {
        let settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        let root = &settings.default_root;
        let flag = |path: &str| value_at(root, path).and_then(Value::as_bool);
        let list = |path: &str| {
            value_at(root, path)
                .and_then(Value::as_sequence)
                .unwrap_or_else(|| panic!("{path} is not a list"))
                .clone()
        };
        let texts = |path: &str| -> Vec<String> {
            list(path)
                .iter()
                .map(|value| match value {
                    Value::Number(number) => number.to_string(),
                    other => other.as_str().unwrap_or_default().to_string(),
                })
                .collect()
        };
        assert_eq!(flag("sniffer.enable"), Some(true));
        assert_eq!(flag("sniffer.parse-pure-ip"), Some(true));
        assert_eq!(flag("sniffer.force-dns-mapping"), Some(true));
        assert_eq!(flag("sniffer.override-destination"), Some(false));
        assert_eq!(texts("sniffer.sniff.TLS.ports"), ["443", "8443"]);
        assert_eq!(texts("sniffer.sniff.HTTP.ports"), ["80", "8080-8880"]);
        assert_eq!(texts("sniffer.sniff.QUIC.ports"), ["443", "8443"]);
        assert_eq!(
            texts("sniffer.skip-domain"),
            ["Mijia Cloud", "+.lan", "+.local", "localhost"]
        );
        // The addresses that are not sniffed are the private ones of the script.
        let skipped = texts("sniffer.skip-dst-address");
        assert_eq!(skipped, texts("sniffer.skip-src-address"));
        assert_eq!(skipped.len(), 16, "{skipped:?}");
        assert!(skipped.contains(&"10.0.0.0/8".to_string()), "{skipped:?}");
        assert!(skipped.contains(&"FF00::/8".to_string()), "{skipped:?}");
    }

    static NEXT_PATH: AtomicU64 = AtomicU64::new(0);

    fn temporary_settings_path() -> PathBuf {
        let id = NEXT_PATH.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "clashhub-test-{}-{id}/settings.yaml",
            std::process::id()
        ))
    }

    #[test]
    fn parses_the_configuration_categories() {
        let settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        for category in ConfigCategory::ALL {
            assert!(!settings.groups_for(category).is_empty(), "{category:?}");
        }
        assert!(settings.groups.iter().any(|group| group
            .fields
            .iter()
            .any(|field| field.path == "dns.fallback-filter.geoip")));
        assert!(settings.groups.iter().any(|group| group
            .fields
            .iter()
            .any(|field| field.path == "tun.congestion-controller")));
        assert!(settings.groups.iter().any(|group| group
            .fields
            .iter()
            .any(|field| field.path == "ntp.dialer-proxy")));
        assert!(settings.groups.iter().any(|group| group
            .fields
            .iter()
            .any(|field| field.path == "external-controller")));
    }

    #[test]
    fn parses_lists_and_dropdowns() {
        let settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        let field = |path: &str| {
            settings
                .groups
                .iter()
                .flat_map(|group| &group.fields)
                .find(|field| field.path == path)
                .unwrap()
        };
        assert_eq!(field("lan-allowed-ips").kind, ConfigFieldKind::Textarea);
        assert_eq!(
            field("lan-allowed-ips").default,
            Value::Sequence(vec![Value::from("0.0.0.0/0"), Value::from("::/0")])
        );
        assert!(settings.list_is_numeric("tun.include-uid"));
        assert!(!settings.list_is_numeric("dns.nameserver"));
        assert!(matches!(
            field("tun.stack").kind,
            ConfigFieldKind::Dropdown(_)
        ));
    }

    /// Every option of the default configuration has a Chinese name and an explanation.
    ///
    /// The page shows the name as the label of the field; an option without a name would show its
    /// key, which is what the page looked like before.
    #[test]
    fn every_option_of_the_default_configuration_has_a_name() {
        let settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        for field in settings.groups.iter().flat_map(|group| &group.fields) {
            let meta = fields::meta_for(&field.path)
                .unwrap_or_else(|| panic!("the option {} has no name", field.path));
            assert!(
                !meta.title.is_empty(),
                "the option {} has no name",
                field.path
            );
            assert_ne!(
                meta.title, field.key,
                "the option {} still shows its key",
                field.path
            );
            assert!(
                !meta.description.is_empty(),
                "the option {} has no explanation",
                field.path
            );
        }
    }

    /// The options the kernel reads on one platform only are in a group of their own.
    #[test]
    fn the_options_of_one_platform_are_in_their_own_group() {
        let settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        let groups = settings.groups_for(ConfigCategory::Tun);

        let paths_of = |title_part: &str| -> Vec<String> {
            groups
                .iter()
                .find(|group| group.title.contains(title_part))
                .unwrap_or_else(|| panic!("no group for the {title_part} options"))
                .fields
                .iter()
                .map(|field| field.path.clone())
                .collect()
        };

        let linux = paths_of("仅 Linux");
        assert!(linux.contains(&"tun.include-uid".to_string()));
        assert!(linux.contains(&"tun.iproute2-table-index".to_string()));
        assert!(linux.contains(&"tun.gso".to_string()));
        assert!(!linux.contains(&"tun.enable".to_string()));

        let android = paths_of("仅 Android");
        assert!(android.contains(&"tun.include-package".to_string()));
        assert!(android.contains(&"tun.include-android-user".to_string()));

        let macos = paths_of("仅 macOS");
        assert!(macos.contains(&"tun.recvmsgx".to_string()));
        assert!(macos.contains(&"tun.sendmsgx".to_string()));

        // The options every platform reads stay in the group of their own section.
        let general = paths_of("基础设置");
        assert!(general.contains(&"tun.enable".to_string()));
        assert!(general.contains(&"tun.include-interface".to_string()));
    }

    /// The options every platform reads are not in a group of their own.
    #[test]
    fn the_options_of_every_platform_stay_in_the_group_of_their_section() {
        let settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        for group in settings.groups_for(ConfigCategory::Global) {
            assert!(
                group.scope == PlatformScope::Any || group.scope.platforms().is_some(),
                "the group {} has an odd scope",
                group.title
            );
        }
        let general = settings
            .groups_for(ConfigCategory::Global)
            .into_iter()
            .find(|group| group.title == "基础设置")
            .expect("the group of the basic options");
        assert!(general
            .fields
            .iter()
            .any(|field| field.path == "routing-mark"));
    }

    /// The options the kernel does not read on a platform are not shown there ✓.
    #[test]
    fn the_options_of_another_platform_are_not_shown() {
        let settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        let paths = |category: ConfigCategory, platform: Option<Platform>| -> Vec<String> {
            settings
                .groups_for_platform(category, platform)
                .into_iter()
                .flat_map(|group| group.fields.into_iter().map(|field| field.path))
                .collect()
        };

        // Linux: its own options are there ✓, the ones of the others are not ✓.
        let linux = paths(ConfigCategory::Tun, Some(Platform::Linux));
        assert!(linux.contains(&"tun.include-uid".to_string()));
        assert!(!linux.contains(&"tun.recvmsgx".to_string()));
        assert!(!linux.contains(&"tun.include-package".to_string()));

        // macOS: the kernel ignores 严格路由 there ✓, so it is not shown ✓.
        let macos = paths(ConfigCategory::Tun, Some(Platform::MacOS));
        assert!(macos.contains(&"tun.recvmsgx".to_string()));
        assert!(!macos.contains(&"tun.strict-route".to_string()));
        assert!(!macos.contains(&"tun.gso".to_string()));

        // Android: the kernel forces 禁用 Keep Alive there ✓.
        let android = paths(ConfigCategory::Global, Some(Platform::Android));
        assert!(!android.contains(&"disable-keep-alive".to_string()));

        // Windows: the options of the other platforms are not shown ✓.
        let windows = paths(ConfigCategory::Global, Some(Platform::Windows));
        assert!(!windows.contains(&"routing-mark".to_string()));
        assert!(windows.contains(&"mixed-port".to_string()));
        let windows_tun = paths(ConfigCategory::Tun, Some(Platform::Windows));
        assert!(!windows_tun.contains(&"tun.include-uid".to_string()));
        assert!(!windows_tun.contains(&"tun.recvmsgx".to_string()));
        assert!(windows_tun.contains(&"tun.enable".to_string()));

        // The controller of the core: the pipe belongs to Windows ✓, the
        // socket to the Unix platforms ✓, the routing mark to Linux ✓.
        let windows_control = paths(ConfigCategory::External, Some(Platform::Windows));
        assert!(windows_control.contains(&"external-controller".to_string()));
        assert!(windows_control.contains(&"external-controller-pipe".to_string()));
        assert!(!windows_control.contains(&"external-controller-unix".to_string()));
        assert!(!windows_control.contains(&"external-controller-routing-mark".to_string()));
        let macos_control = paths(ConfigCategory::External, Some(Platform::MacOS));
        assert!(macos_control.contains(&"external-controller".to_string()));
        assert!(macos_control.contains(&"external-controller-unix".to_string()));
        assert!(!macos_control.contains(&"external-controller-pipe".to_string()));
        let linux_control = paths(ConfigCategory::External, Some(Platform::Linux));
        assert!(linux_control.contains(&"external-controller-routing-mark".to_string()));

        // No group is left without options ✓.
        for category in ConfigCategory::ALL {
            for platform in [
                None,
                Some(Platform::Linux),
                Some(Platform::MacOS),
                Some(Platform::Android),
                Some(Platform::Windows),
            ] {
                assert!(
                    settings
                        .groups_for_platform(category, platform)
                        .iter()
                        .all(|group| !group.fields.is_empty()),
                    "{category:?} on {platform:?}"
                );
            }
        }
    }

    /// The options of the controller of the core have a category of their own ✓.
    #[test]
    fn the_options_of_the_controller_have_a_category_of_their_own() {
        let settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        let paths = |category: ConfigCategory| -> Vec<String> {
            settings
                .groups_for(category)
                .into_iter()
                .flat_map(|group| group.fields.into_iter().map(|field| field.path))
                .collect()
        };
        let external = paths(ConfigCategory::External);
        for path in [
            "external-controller",
            "external-controller-cors.allow-origins",
            "external-controller-cors.allow-private-network",
            "external-controller-unix",
            "external-controller-pipe",
            "external-controller-tls",
            "external-controller-routing-mark",
            "external-doh-server",
            "secret",
            "external-ui",
            "external-ui-name",
            "external-ui-url",
        ] {
            assert!(
                external.contains(&path.to_string()),
                "the option {path} is not there"
            );
        }
        // The options of the other categories are not here ✓.
        let global = paths(ConfigCategory::Global);
        assert!(!global.contains(&"secret".to_string()));
        assert!(!global.contains(&"external-controller-cors.allow-origins".to_string()));
    }

    /// The local socket and the named pipe are in groups of their own ✓, and
    /// they cannot be changed ✓: the program writes them ✓.
    #[test]
    fn the_local_socket_is_in_a_group_of_its_own_and_cannot_be_changed() {
        let settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        let groups = settings.groups_for(ConfigCategory::External);
        let titles = groups
            .iter()
            .map(|group| group.title.clone())
            .collect::<Vec<_>>();
        assert!(titles.contains(&"仅 Linux".to_string()));
        assert!(titles.contains(&"仅 Linux、macOS、Android".to_string()));
        assert!(titles.contains(&"仅 Windows".to_string()));
        for path in ["external-controller-unix", "external-controller-pipe"] {
            let field = groups
                .iter()
                .flat_map(|group| &group.fields)
                .find(|field| field.path == path)
                .unwrap_or_else(|| panic!("the option {path} is not there"));
            assert_eq!(field.kind, ConfigFieldKind::Readonly, "{path}");
            assert!(
                MihomoSettings::program_owned_value(path).is_some(),
                "the program knows where {path} is"
            );
        }
    }

    /// The address of the controller is the user's ✓, so it goes into the
    /// runtime configuration ✓ and the kernel opens the port ✓.
    #[test]
    fn the_address_of_the_controller_goes_into_the_runtime_configuration() {
        let default = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        // The default is empty ✓, so the kernel opens no port ✓.
        assert!(default.runtime_value().get("external-controller").is_none());
        let mut settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        settings.set("external-controller", Value::from("0.0.0.0:9090"));
        assert_eq!(
            value_at(&settings.runtime_value(), "external-controller"),
            Some(&Value::from("0.0.0.0:9090"))
        );
    }

    /// The socket of the program is not taken back from the runtime
    /// configuration ✓; the address of the controller is ✓.
    #[test]
    fn the_socket_of_the_program_is_not_taken_back_from_the_runtime_configuration() {
        let mut settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        let runtime: Value = serde_yaml::from_str(
            "external-controller: 127.0.0.1:9090\nexternal-controller-unix: /tmp/mihomo.sock\n",
        )
        .unwrap();
        let mut user = runtime.as_mapping().cloned().unwrap();
        for key in GENERATED {
            user.remove(key);
        }
        settings.values = deep_merge(&settings.values, &Value::Mapping(user));
        let mapping = settings.values.as_mapping().unwrap();
        // The address of the controller is the user's ✓, so it is taken ✓.
        assert_eq!(
            mapping.get("external-controller"),
            Some(&Value::from("127.0.0.1:9090"))
        );
        // The socket is the program's own ✓, so it is not taken ✓.
        assert_eq!(
            mapping.get("external-controller-unix"),
            Some(&Value::from(""))
        );
    }

    /// A section of the configuration is written as it is ✓, so the DNS of a
    /// configuration that is imported can replace the one of the machine ✓.
    #[test]
    fn a_section_is_written_as_it_is() {
        let mut settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        let section: Value =
            serde_yaml::from_str("nameserver-policy:\n  \"geosite:private\": system\n").unwrap();
        settings.set("dns.nameserver-policy", section);
        assert!(settings
            .mapping_at("dns")
            .get("nameserver-policy")
            .is_some());
        assert!(value_at(&settings.runtime_value(), "dns.nameserver-policy").is_some());
        // A section that is not there is an empty mapping ✓, not a panic ✓.
        assert!(settings.mapping_at("nothing-here").is_empty());
    }

    /// An option that is not shown is still written ✓: hiding is for the page only ✓.
    #[test]
    fn an_option_that_is_not_shown_is_still_written() {
        let path = temporary_settings_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "routing-mark: 1234\n").unwrap();

        let settings =
            MihomoSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        // It is not on the page of a machine that does not read it ✓ ...
        let shown = settings.groups_for_platform(ConfigCategory::Global, None);
        assert!(shown
            .iter()
            .flat_map(|group| &group.fields)
            .all(|field| field.path != "routing-mark"));
        // ... and it is still there ✓, and still written into the runtime configuration ✓.
        assert_eq!(settings.number_at("routing-mark"), 1234.0);
        assert_eq!(
            value_at(&settings.runtime_value(), "routing-mark").and_then(Value::as_i64),
            Some(1234)
        );
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    /// An option the kernel removed is dropped when the configuration is read.
    #[test]
    fn an_option_the_kernel_removed_is_dropped_when_the_configuration_is_read() {
        let path = temporary_settings_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "global-client-fingerprint: chrome\n").unwrap();

        let settings =
            MihomoSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        assert!(value_at(&settings.values, "global-client-fingerprint").is_none());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn deep_merge_recurses_and_replaces_lists() {
        let default: Value = serde_yaml::from_str(
            "root:\n  enabled: false\n  count: 0\n  items: [a, b]\n  nested:\n    first: 1\n    second: 2\n",
        )
        .unwrap();
        let custom: Value =
            serde_yaml::from_str("root:\n  items: [c]\n  nested:\n    second: 3\n").unwrap();
        let merged = deep_merge(
            default.as_mapping().unwrap().get("root").unwrap(),
            custom.as_mapping().unwrap().get("root").unwrap(),
        );
        assert_eq!(value_at(&merged, "enabled"), Some(&Value::from(false)));
        assert_eq!(value_at(&merged, "count"), Some(&Value::from(0)));
        assert_eq!(
            value_at(&merged, "items"),
            Some(&Value::Sequence(vec![Value::from("c")]))
        );
        assert_eq!(value_at(&merged, "nested.first"), Some(&Value::from(1)));
        assert_eq!(value_at(&merged, "nested.second"), Some(&Value::from(3)));
    }

    #[test]
    fn prunes_empty_values_but_keeps_false_and_zero() {
        let value: Value = serde_yaml::from_str(
            "empty_text: ''\nempty_list: []\nempty_map: {}\nkeep_false: false\nkeep_zero: 0\nnested:\n  empty: ''\n",
        )
        .unwrap();
        let pruned = prune_empty(value).unwrap();
        let mapping = pruned.as_mapping().unwrap();
        assert_eq!(mapping.len(), 2);
        assert_eq!(mapping.get("keep_false"), Some(&Value::from(false)));
        assert_eq!(mapping.get("keep_zero"), Some(&Value::from(0)));
    }

    #[test]
    fn saves_sparse_overrides_and_reloads_them() {
        let path = temporary_settings_path();
        let mut settings =
            MihomoSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        settings.set("mode", Value::from("global"));
        settings.set(
            "dns.nameserver",
            Value::Sequence(vec![Value::from("1.1.1.1")]),
        );
        settings.save_overrides().unwrap();

        let saved = fs::read_to_string(&path).unwrap();
        assert!(saved.contains("mode: global"));
        assert!(saved.contains("1.1.1.1"));
        assert!(!saved.contains("allow-lan"));
        assert!(!saved.contains("mihomo:"));

        let loaded = MihomoSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        assert_eq!(loaded.value("mode"), &Value::from("global"));
        assert_eq!(
            loaded.value("dns.nameserver"),
            &Value::Sequence(vec![Value::from("1.1.1.1")])
        );
        assert_eq!(loaded.value("allow-lan"), &Value::from(false));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn reset_restores_defaults_and_clears_overrides() {
        let path = temporary_settings_path();
        let mut settings =
            MihomoSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        settings.set("allow-lan", Value::from(true));
        settings.save_overrides().unwrap();
        settings.values = settings.default_root.clone();
        settings.save_overrides().unwrap();

        let loaded = MihomoSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        assert_eq!(loaded.value("allow-lan"), &Value::from(false));
        assert!(loaded
            .runtime_root()
            .as_mapping()
            .unwrap()
            .contains_key("dns"));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn empty_saved_overrides_load_without_error() {
        let path = temporary_settings_path();
        let settings =
            MihomoSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        settings.save_overrides().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap().trim(), "{}");

        let loaded = MihomoSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        assert!(loaded.persistence_error.is_none());
        assert_eq!(loaded.value("allow-lan"), &Value::from(false));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn malformed_overrides_fall_back_to_defaults_with_an_error() {
        let path = temporary_settings_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "mihomo: [").unwrap();
        let settings =
            MihomoSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        assert_eq!(settings.value("mode"), &Value::from("rule"));
        assert!(settings.persistence_error.is_some());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn runtime_config_removes_empty_overrides() {
        let mut settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        settings.set("secret", Value::from("token"));
        settings.set("external-ui", Value::from(""));
        settings.set("dns.nameserver", Value::Sequence(Vec::new()));
        let runtime = settings.runtime_root();
        assert_eq!(value_at(&runtime, "secret"), Some(&Value::from("token")));
        assert!(value_at(&runtime, "external-ui").is_none());
        assert!(value_at(&runtime, "dns.nameserver").is_none());
        assert_eq!(value_at(&runtime, "allow-lan"), Some(&Value::from(false)));
        assert_eq!(value_at(&runtime, "routing-mark"), Some(&Value::from(6666)));

        let yaml = settings.runtime_yaml().unwrap();
        let runtime_document: Value = serde_yaml::from_str(&yaml).unwrap();
        assert!(runtime_document
            .as_mapping()
            .unwrap()
            .get("mihomo")
            .is_none());
        assert_eq!(
            value_at(&runtime_document, "secret"),
            Some(&Value::from("token"))
        );
    }

    #[test]
    fn the_runtime_configuration_the_user_wrote_goes_into_the_overrides() {
        let mut settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        settings.set("mode", Value::from("global"));
        // The user changed the port and the mode in the editor of the system.
        let runtime: Value = serde_yaml::from_str(
            "mixed-port: 9000\nmode: rule\nlog-level: debug\nproxies:\n  - name: a\n    server: 1.1.1.1\nproxy-groups:\n  - name: g\n    type: select\nrules:\n  - MATCH,g\n",
        )
        .unwrap();
        let mut user = runtime.as_mapping().cloned().unwrap();
        for key in GENERATED {
            user.remove(key);
        }
        settings.values = deep_merge(&settings.values, &Value::Mapping(user));
        let mapping = settings.values.as_mapping().unwrap();
        // The change the user made is kept ✓.
        assert_eq!(mapping.get("mixed-port"), Some(&Value::from(9000)));
        assert_eq!(mapping.get("log-level"), Some(&Value::from("debug")));
        // The setting the user put back to the default is the default again ✓.
        assert_eq!(mapping.get("mode"), Some(&Value::from("rule")));
        // The parts the program writes itself are not taken ✓, so the nodes are
        // not written twice ✓.
        assert!(mapping.get("proxies").is_none());
        assert!(mapping.get("proxy-groups").is_none());
        assert!(mapping.get("rules").is_none());
        // The setting the runtime does not have keeps its value ✓.
        assert_eq!(mapping.get("secret"), Some(&Value::from("")));
    }

    #[test]
    fn a_nested_setting_the_user_changed_goes_into_the_overrides() {
        let mut settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        let runtime: Value = serde_yaml::from_str(
            "dns:\n  enable: true\n  nameserver:\n    - 1.1.1.1\n  proxy-server-nameserver:\n    - 8.8.8.8\n",
        )
        .unwrap();
        let mut user = runtime.as_mapping().cloned().unwrap();
        if let Some(Value::Mapping(dns)) = user.get_mut("dns") {
            for key in GENERATED_NAMESERVERS {
                dns.remove(key);
            }
        }
        settings.values = deep_merge(&settings.values, &Value::Mapping(user));
        let dns = settings.values.as_mapping().unwrap().get("dns").unwrap();
        assert_eq!(value_at(dns, "enable"), Some(&Value::from(true)));
        assert_eq!(
            value_at(dns, "nameserver"),
            Some(&Value::Sequence(vec![Value::from("1.1.1.1")]))
        );
        // The nameservers the program writes itself are not taken ✓, so the
        // default is still there ✓.
        assert_eq!(
            value_at(dns, "proxy-server-nameserver"),
            Some(&Value::Sequence(vec![
                Value::from("https://doh.pub/dns-query"),
                Value::from("https://dns.alidns.com/dns-query"),
            ]))
        );
    }

    #[test]
    fn rejects_invalid_numeric_list_items_without_losing_valid_values() {
        let error = parse_list("1000\ninvalid\n2000", true, "tun.include-uid").unwrap_err();
        assert!(error.contains("invalid"));
        assert_eq!(
            parse_list("1000\n2000\n", true, "tun.include-uid").unwrap(),
            vec![Value::from(1000.0), Value::from(2000.0)]
        );
        assert!(parse_list("NaN", true, "tun.include-uid").is_err());
    }

    #[test]
    fn the_outgoing_interface_field_explains_the_risk() {
        let settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        let field = settings
            .groups
            .iter()
            .flat_map(|group| &group.fields)
            .find(|field| field.path == "interface-name")
            .unwrap();
        assert_eq!(field.title, "出口网卡");
        assert_eq!(field.key, "interface-name");
        let description = field.description.clone().unwrap();
        assert!(description.contains("503"), "{description}");
        assert_eq!(
            settings.value("interface-name"),
            &Value::from(""),
            "the default must not pin the outgoing interface to one network card"
        );
        assert!(
            settings.runtime_value().get("interface-name").is_none(),
            "an empty interface name is left out of the runtime configuration"
        );
    }

    #[test]
    fn the_interface_fields_are_picked_from_a_list() {
        let settings = MihomoSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        let kinds = settings
            .groups
            .iter()
            .flat_map(|group| &group.fields)
            .filter(|field| {
                field.path == "interface-name"
                    || field.path == "tun.include-interface"
                    || field.path == "tun.exclude-interface"
            })
            .map(|field| (field.path.clone(), field.kind.clone()))
            .collect::<Vec<_>>();
        assert_eq!(
            kinds,
            vec![
                ("interface-name".to_string(), ConfigFieldKind::Interface),
                (
                    "tun.include-interface".to_string(),
                    ConfigFieldKind::InterfaceList
                ),
                (
                    "tun.exclude-interface".to_string(),
                    ConfigFieldKind::InterfaceList
                ),
            ]
        );
    }

    /// A section that holds options of its own has to be a mapping ✓.
    #[test]
    fn a_section_that_is_not_a_mapping_is_refused() {
        let error = MihomoSettings::from_yaml("dns: 1\n").unwrap_err();
        assert!(error.contains("must be a mapping"), "{error}");
    }

    #[test]
    fn rejects_yaml_without_mihomo_configuration() {
        let error = MihomoSettings::from_yaml("application:\n  theme: system\n").unwrap_err();
        assert!(error.contains("mihomo configuration"));
    }

    #[test]
    fn reads_legacy_mihomo_root_overrides_and_saves_flat_overrides() {
        let path = temporary_settings_path();
        let _ = fs::create_dir_all(path.parent().unwrap());
        fs::write(
            &path,
            "mihomo:\n  root:\n    allow-lan: true\n    dns:\n      enable: true\n",
        )
        .unwrap();
        let mut settings =
            MihomoSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        assert_eq!(settings.value("allow-lan"), &Value::from(true));
        assert_eq!(
            value_at(&settings.values, "dns.enable"),
            Some(&Value::from(true))
        );

        settings.set("mode", Value::from("global"));
        settings.save_overrides().unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        assert!(!saved.contains("mihomo:"));
        assert!(saved.contains("allow-lan: true"));
        assert!(saved.contains("mode: global"));

        let loaded = MihomoSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        assert_eq!(loaded.value("allow-lan"), &Value::from(true));
        assert_eq!(loaded.value("mode"), &Value::from("global"));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn runtime_error_is_appended_to_existing_save_error() {
        assert_eq!(append_error(None, "运行时失败".to_string()), "运行时失败");
        assert_eq!(
            append_error(Some("保存失败".to_string()), "运行时失败".to_string()),
            "保存失败；运行时失败"
        );
    }

    /// A setting changed by the panel reaches the runtime configuration on
    /// its own, without touching the rest of the file.
    #[test]
    fn a_live_setting_reaches_the_runtime_configuration() {
        let mut root: Value =
            serde_yaml::from_str("mode: rule\ntun:\n  enable: true\nports:\n  mixed-port: 7890\n")
                .unwrap();
        set_runtime_path(&mut root, "mode", Value::from("global")).unwrap();
        set_runtime_path(&mut root, "tun.enable", Value::from(false)).unwrap();
        set_runtime_path(&mut root, "sniffer.enable", Value::from(true)).unwrap();
        assert_eq!(
            value_at(&root, "mode").and_then(Value::as_str),
            Some("global")
        );
        assert_eq!(
            value_at(&root, "tun.enable").and_then(Value::as_bool),
            Some(false)
        );
        assert_eq!(
            value_at(&root, "sniffer.enable").and_then(Value::as_bool),
            Some(true)
        );
        assert_eq!(
            value_at(&root, "ports.mixed-port").and_then(Value::as_i64),
            Some(7890)
        );
        let text = serde_yaml::to_string(&root).unwrap();
        assert!(text.contains("mode: global"), "{text}");
        assert!(text.contains("mixed-port: 7890"), "{text}");
    }

    /// A path that runs through a value that is not a mapping is refused
    /// instead of replacing the value.
    #[test]
    fn a_live_setting_under_a_value_that_is_not_a_mapping_is_refused() {
        let mut root: Value = serde_yaml::from_str("tun: false\n").unwrap();
        let error = set_runtime_path(&mut root, "tun.enable", Value::from(true)).unwrap_err();
        assert!(error.contains("不是映射"), "{error}");
        assert_eq!(value_at(&root, "tun").and_then(Value::as_bool), Some(false));
        let mut root: Value = Value::from("mode: rule");
        assert!(set_runtime_path(&mut root, "mode", Value::from("direct")).is_err());
    }
}
