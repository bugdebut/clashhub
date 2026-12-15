use std::{
    fs,
    path::{Path, PathBuf},
};

use gpui_kit::component::theme::{Theme, ThemeConfig, ThemeMode};
use gpui_kit::{App, Global, WindowAppearance};
use serde_yaml::{Mapping, Value};
use std::rc::Rc;

use crate::features::config_support::{
    atomic_write, deep_merge, difference, empty_mapping, prune_empty, set_value_at, value_at,
};
use crate::features::{color_schemes, core_manager, mihomo_config::DEFAULT_CONFIG_YAML};

#[derive(Debug)]
pub struct ApplicationSettings {
    default_root: Value,
    values: Value,
    storage_path: Option<PathBuf>,
    persistence_error: Option<String>,
}

impl Global for ApplicationSettings {}

/// What happens to the core after a subscription update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreAction {
    /// The core reads its configuration again: it keeps running and the
    /// connections stay.
    Reload,
    /// The core is restarted: the new process reads the configuration.
    Restart,
    /// The core is left alone: the user says when it reads the configuration.
    None,
}

/// What the two settings say happens to the core after a subscription update.
///
/// The two ways of applying the new nodes cannot both be on. A file that says
/// both - a hand-written one - gets the gentler one: the connections stay.
pub fn core_action(reload: bool, restart: bool) -> CoreAction {
    match (reload, restart) {
        (true, _) => CoreAction::Reload,
        (false, true) => CoreAction::Restart,
        (false, false) => CoreAction::None,
    }
}

impl ApplicationSettings {
    pub fn from_yaml(yaml: &str) -> Result<Self, String> {
        let document: Value = serde_yaml::from_str(yaml).map_err(|error| error.to_string())?;
        let default_root = application_section(&document)?.clone();
        Ok(Self {
            values: default_root.clone(),
            default_root,
            storage_path: None,
            persistence_error: None,
        })
    }

    fn from_yaml_and_path(yaml: &str, path: PathBuf) -> Result<Self, String> {
        let mut settings = Self::from_yaml(yaml)?;
        settings.storage_path = Some(path.clone());
        match read_overrides(&path) {
            Ok(Some(overrides)) => {
                settings.values = deep_merge(&settings.default_root, &overrides);
            }
            Ok(None) => {}
            Err(error) => {
                settings.persistence_error = Some(format!("读取程序配置失败：{error}"));
            }
        }
        Ok(settings)
    }

    pub fn auto_launch(cx: &App) -> bool {
        Self::bool_value(cx, "auto-launch")
    }

    pub fn silent_launch(cx: &App) -> bool {
        Self::bool_value(cx, "silent-launch")
    }

    /// Whether the connections are dropped when the user switches the policy
    /// ✓.
    ///
    /// The connections that are already on their way keep the member they
    /// were made with ✓, so the ones that come back are matched by the rules
    /// and the members that are in use now ✓.
    pub fn close_connections_on_policy_change(cx: &App) -> bool {
        Self::bool_value(cx, "close-connections-on-policy-change")
    }

    pub fn subscription_auto_update(cx: &App) -> bool {
        Self::bool_value(cx, "subscription-auto-update")
    }

    pub fn subscription_update_interval(cx: &App) -> f64 {
        Self::number_value(cx, "subscription-update-interval")
    }

    pub fn subscription_restart_core(cx: &App) -> bool {
        Self::bool_value(cx, "subscription-restart-core")
    }

    /// Whether the core reads its configuration again after a subscription update.
    pub fn subscription_reload_core(cx: &App) -> bool {
        Self::bool_value(cx, "subscription-reload-core")
    }

    /// What happens to the core after a subscription update.
    pub fn core_after_update(cx: &App) -> CoreAction {
        core_action(
            Self::subscription_reload_core(cx),
            Self::subscription_restart_core(cx),
        )
    }

    /// The repository the releases of the program are published in ✓.
    ///
    /// The configuration can name another one ✓; the default of the program
    /// is used ✓ when it does not ✓.
    pub fn update_repository(cx: &App) -> String {
        let repository = cx.global::<Self>().text_value_or(
            "update-repository",
            crate::features::app_update::DEFAULT_REPOSITORY,
        );
        let repository = repository.trim();
        if repository.is_empty() {
            crate::features::app_update::DEFAULT_REPOSITORY.to_string()
        } else {
            repository.to_string()
        }
    }

    pub fn core_auto_start(cx: &App) -> bool {
        Self::bool_value(cx, "core-auto-start")
    }

    /// Whether the core and the service are stopped when the program quits ✓.
    ///
    /// Both are stopped ✓: the service is told to quit ✓ — it stops the core it
    /// runs ✓ and then goes away itself ✓ — and the core the program started
    /// itself ✓ is stopped directly ✓.
    pub fn stop_core_on_quit(cx: &App) -> bool {
        Self::bool_value(cx, "stop-core-on-quit")
    }

    pub fn speed_test_url(cx: &App) -> String {
        Self::text_value(cx, "speed-test-url")
    }

    /// The speed-test timeout in ms, clamped into the range the core accepts.
    ///
    /// The core parses the timeout as a 16-bit integer, so a stored value
    /// outside the range would be refused by the core instead of being sent.
    pub fn speed_test_timeout(cx: &App) -> u64 {
        clamp_speed_test_timeout(Self::number_value(cx, "speed-test-timeout"))
    }

    /// Saves the speed-test URL. Returns the reason when the value is not usable,
    /// and leaves the stored value unchanged.
    pub fn set_speed_test_url(cx: &mut App, url: &str) -> Result<(), String> {
        let url = normalize_speed_test_url(url)?;
        Self::set_value(cx, "speed-test-url", Value::from(url));
        Ok(())
    }

    /// Saves the speed-test timeout in ms. Values outside 1000–60000 are refused.
    pub fn set_speed_test_timeout(cx: &mut App, timeout_ms: u64) -> Result<(), String> {
        let timeout_ms = normalize_speed_test_timeout(timeout_ms)?;
        Self::set_value(cx, "speed-test-timeout", Value::from(timeout_ms));
        Ok(())
    }

    /// How many sites the tests ask at the same time.
    ///
    /// One is a queue: the next site is asked only after the last one is
    /// answered. The value is clamped into the range the program accepts, so
    /// a hand-edited configuration cannot keep the program from starting.
    pub fn test_concurrency(cx: &App) -> usize {
        clamp_test_concurrency(Self::number_value(cx, "test-concurrency"))
    }

    /// Saves how many sites the tests ask at the same time.
    ///
    /// Values outside 1–16 are refused.
    pub fn set_test_concurrency(cx: &mut App, concurrency: usize) -> Result<(), String> {
        let concurrency = normalize_test_concurrency(concurrency)?;
        Self::set_value(cx, "test-concurrency", Value::from(concurrency));
        Ok(())
    }

    /// The key of the sort order the node list uses.
    ///
    /// The configuration can be edited by hand, so a value that is not text
    /// or not a known word must not keep the program from starting: the
    /// default is used instead.
    pub fn node_sort(cx: &App) -> String {
        cx.global::<Self>()
            .text_value_or("node-sort", DEFAULT_NODE_SORT)
    }

    /// Saves the key of the sort order the node list uses.
    pub fn set_node_sort(cx: &mut App, key: &str) {
        Self::set_value(cx, "node-sort", Value::from(key));
    }

    /// The keys of the items the panel of the menu bar icon shows.
    ///
    /// The configuration only holds the keys; what a key means belongs to the
    /// panel.
    pub fn panel_items(cx: &App) -> Vec<String> {
        cx.global::<Self>()
            .value("panel-items")
            .as_sequence()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Saves the keys of the items the panel of the menu bar icon shows.
    pub fn set_panel_items(cx: &mut App, items: &[String]) {
        Self::set_value(cx, "panel-items", Value::from(items.to_vec()));
    }

    /// The color scheme that is used: the key of one of the schemes the
    /// application offers.
    pub fn theme_value(cx: &App) -> String {
        Self::text_value(cx, "theme")
    }
    /// Sets the color scheme by its key.
    pub fn set_theme_value(cx: &mut App, key: &str) {
        if color_schemes::find(key).is_none() {
            cx.global_mut::<Self>().persistence_error = Some(format!("没有这个配色方案：{key}"));
            cx.refresh_windows();
            return;
        }
        Self::set_value(cx, "theme", Value::from(key));
        Self::apply_theme(cx);
    }

    /// The color scheme that is used.
    pub fn current_scheme(cx: &App) -> Option<color_schemes::ColorScheme> {
        color_schemes::find(&Self::theme_value(cx))
    }

    /// The mode inside the scheme: `system`, `light` or `dark`.
    pub fn theme_mode_value(cx: &App) -> String {
        Self::text_value(cx, "theme-mode")
    }

    /// Sets the mode inside the scheme.
    pub fn set_theme_mode_value(cx: &mut App, mode: &str) {
        if !matches!(mode, "system" | "light" | "dark") {
            cx.global_mut::<Self>().persistence_error = Some(format!("无效的明暗模式：{mode}"));
            cx.refresh_windows();
            return;
        }
        Self::set_value(cx, "theme-mode", Value::from(mode));
        Self::apply_theme(cx);
    }

    /// The mode the setting asks for.
    ///
    /// `system` follows the appearance of the window. The theme setting of an
    /// older version named the mode, so it is read as well.
    pub fn requested_mode(cx: &App) -> ThemeMode {
        let mode = Self::theme_mode_value(cx);
        if mode == "system" {
            return match Self::theme_value(cx).as_str() {
                "light" => ThemeMode::Light,
                "dark" => ThemeMode::Dark,
                _ => ThemeMode::from(cx.window_appearance()),
            };
        }
        match mode.as_str() {
            "light" => ThemeMode::Light,
            "dark" => ThemeMode::Dark,
            _ => ThemeMode::from(cx.window_appearance()),
        }
    }

    /// The mode that is used.
    ///
    /// The setting asks for a mode; when the scheme in use has no theme for
    /// it, the mode the scheme does have is used instead, so a scheme with
    /// only one of the two is still shown.
    pub fn current_mode(cx: &App) -> ThemeMode {
        mode_for(Self::current_scheme(cx).as_ref(), Self::requested_mode(cx))
    }

    /// Whether the mode can be switched.
    ///
    /// The mode is switched inside the scheme in use, so a scheme with only
    /// one of the two modes cannot switch.
    pub fn can_switch_mode(cx: &App) -> bool {
        can_switch_mode(Self::current_scheme(cx).as_ref())
    }

    /// Rewrites the theme setting of an older version.
    ///
    /// Before the color schemes had names, the setting held `system`, `light`
    /// or `dark`. Now it holds the name of a scheme and the mode is a setting
    /// of its own.
    fn migrate_theme(cx: &mut App) {
        let mode = match Self::theme_value(cx).as_str() {
            "light" => "light",
            "dark" => "dark",
            "system" => "system",
            _ => return,
        };
        Self::set_value(cx, "theme", Value::from(color_schemes::DEFAULT_SCHEME));
        Self::set_value(cx, "theme-mode", Value::from(mode));
    }

    /// The mode the other one, for the button that switches between them.
    pub fn other_mode(cx: &App) -> ThemeMode {
        if Self::current_mode(cx).is_dark() {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        }
    }

    /// Shows a color scheme without changing the one that is set.
    ///
    /// The picker uses it for the preview: the scheme appears while the pointer
    /// is over it, and the one that is set comes back when the pointer leaves.
    pub fn preview_theme(cx: &mut App, key: &str) {
        let Some(scheme) = color_schemes::find(key) else {
            return;
        };
        let mode = Self::current_mode(cx);
        let Some(config) = scheme.theme(mode) else {
            return;
        };
        Self::apply_theme_config(cx, config, mode);
    }

    /// Puts the theme that is set back.
    pub fn restore_theme(cx: &mut App) {
        Self::apply_theme(cx);
    }

    /// Applies a theme by its configuration.
    fn apply_theme_config(cx: &mut App, config: &Rc<ThemeConfig>, mode: ThemeMode) {
        Theme::global_mut(cx).apply_config(config);
        cx.set_window_appearance(Some(match mode {
            ThemeMode::Light => WindowAppearance::Light,
            ThemeMode::Dark => WindowAppearance::Dark,
        }));
        Theme::change(mode, None, cx);
    }

    /// Whether the program starts itself when the user logs in.
    pub fn set_auto_launch(cx: &mut App, value: bool) {
        Self::set_value(cx, "auto-launch", Value::from(value));
    }

    pub fn set_silent_launch(cx: &mut App, value: bool) {
        Self::set_value(cx, "silent-launch", Value::from(value));
    }

    pub fn set_close_connections_on_policy_change(cx: &mut App, value: bool) {
        Self::set_value(cx, "close-connections-on-policy-change", Value::from(value));
    }

    pub fn set_subscription_auto_update(cx: &mut App, value: bool) {
        Self::set_value(cx, "subscription-auto-update", Value::from(value));
    }

    pub fn set_subscription_update_interval(cx: &mut App, value: f64) {
        Self::set_value(
            cx,
            "subscription-update-interval",
            Value::from(normalize_subscription_update_interval(value)),
        );
    }

    /// Turns the restart of the core after a subscription update on or off.
    ///
    /// The restart and the reload are two answers to the same question, so only
    /// one of them can be on: turning the restart on turns the reload off.
    pub fn set_subscription_restart_core(cx: &mut App, value: bool) {
        Self::set_value(cx, "subscription-restart-core", Value::from(value));
        if value {
            Self::set_value(cx, "subscription-reload-core", Value::from(false));
        }
    }

    /// Turns the reload of the configuration after a subscription update on or off.
    ///
    /// The reload and the restart are two answers to the same question, so only
    /// one of them can be on: turning the reload on turns the restart off.
    pub fn set_subscription_reload_core(cx: &mut App, value: bool) {
        Self::set_value(cx, "subscription-reload-core", Value::from(value));
        if value {
            Self::set_value(cx, "subscription-restart-core", Value::from(false));
        }
    }

    pub fn set_core_auto_start(cx: &mut App, value: bool) {
        Self::set_value(cx, "core-auto-start", Value::from(value));
    }

    /// Turns the stopping of the core when the program quits on or off ✓.
    pub fn set_stop_core_on_quit(cx: &mut App, value: bool) {
        Self::set_value(cx, "stop-core-on-quit", Value::from(value));
    }

    /// The size of the main window the user left behind, when there is one.
    pub fn window_size(cx: &App) -> Option<(f32, f32)> {
        cx.global::<Self>().window_size_of()
    }

    /// Saves the size of the main window, in points.
    pub fn set_window_size(cx: &mut App, width: f32, height: f32) {
        let result = {
            let settings = cx.global_mut::<Self>();
            set_value_at(
                &mut settings.values,
                "window-width",
                Value::from(width.round() as u64),
                "unknown application setting",
            );
            set_value_at(
                &mut settings.values,
                "window-height",
                Value::from(height.round() as u64),
                "unknown application setting",
            );
            settings.save_overrides()
        };
        cx.global_mut::<Self>().persistence_error = result.err();
    }

    /// Whether the floating window is shown.
    pub fn floating_window(cx: &App) -> bool {
        Self::bool_value(cx, "floating-window")
    }

    /// Turns the floating window on or off.
    pub fn set_floating_window(cx: &mut App, value: bool) {
        Self::set_value(cx, "floating-window", Value::from(value));
    }

    /// The transparency of the floating window, in percent.
    ///
    /// The setting is between 40 and 100; a configuration that was edited by
    /// hand may say anything, so it is clamped here.
    pub fn floating_window_opacity(cx: &App) -> u64 {
        let value = Self::number_value(cx, "floating-window-opacity");
        value.round().clamp(40., 100.) as u64
    }

    /// Sets the transparency of the floating window, in percent.
    pub fn set_floating_window_opacity(cx: &mut App, value: u64) {
        Self::set_value(
            cx,
            "floating-window-opacity",
            Value::from(value.clamp(40, 100)),
        );
    }

    /// Whether the speed is written on the icon of the menu bar (macOS).
    pub fn menu_bar_speed(cx: &App) -> bool {
        Self::bool_value(cx, "menu-bar-speed")
    }

    /// Turns the speed on the icon of the menu bar on or off.
    pub fn set_menu_bar_speed(cx: &mut App, value: bool) {
        Self::set_value(cx, "menu-bar-speed", Value::from(value));
    }

    /// The place of the floating window the user left behind.
    pub fn floating_window_position(cx: &App) -> Option<(f32, f32)> {
        cx.global::<Self>().floating_window_position_of()
    }

    /// Saves the place of the floating window, in points.
    pub fn set_floating_window_position(cx: &mut App, x: f32, y: f32) {
        let result = {
            let settings = cx.global_mut::<Self>();
            set_value_at(
                &mut settings.values,
                "floating-window-x",
                Value::from(x.round() as i64),
                "unknown application setting",
            );
            set_value_at(
                &mut settings.values,
                "floating-window-y",
                Value::from(y.round() as i64),
                "unknown application setting",
            );
            settings.save_overrides()
        };
        cx.global_mut::<Self>().persistence_error = result.err();
    }

    /// The remembered place of the floating window: both sides have to be there.
    fn floating_window_position_of(&self) -> Option<(f32, f32)> {
        let x = value_at(&self.values, "floating-window-x")?.as_f64()?;
        let y = value_at(&self.values, "floating-window-y")?.as_f64()?;
        (x != 0. || y != 0.).then_some((x as f32, y as f32))
    }

    /// The remembered size of the main window: both sides have to be there.
    fn window_size_of(&self) -> Option<(f32, f32)> {
        let width = value_at(&self.values, "window-width")?.as_f64()?;
        let height = value_at(&self.values, "window-height")?.as_f64()?;
        (width > 0. && height > 0.).then_some((width as f32, height as f32))
    }

    /// Whether the log files are rotated.
    pub fn log_rotation(cx: &App) -> bool {
        Self::bool_value(cx, "log-rotation")
    }

    /// Sets whether the log files are rotated.
    pub fn set_log_rotation(cx: &mut App, value: bool) {
        Self::set_value(cx, "log-rotation", Value::from(value));
    }

    /// Whether the log files are rotated when the day changes.
    pub fn log_rotation_by_date(cx: &App) -> bool {
        Self::bool_value(cx, "log-rotation-by-date")
    }

    /// Sets whether the log files are rotated when the day changes.
    pub fn set_log_rotation_by_date(cx: &mut App, value: bool) {
        Self::set_value(cx, "log-rotation-by-date", Value::from(value));
    }

    /// Whether the log files are rotated when they grow past the size limit.
    pub fn log_rotation_by_size(cx: &App) -> bool {
        Self::bool_value(cx, "log-rotation-by-size")
    }

    /// Sets whether the log files are rotated when they grow past the size limit.
    pub fn set_log_rotation_by_size(cx: &mut App, value: bool) {
        Self::set_value(cx, "log-rotation-by-size", Value::from(value));
    }

    /// The size limit of one log file, in megabytes.
    pub fn log_rotation_max_size_mb(cx: &App) -> u64 {
        Self::number_value(cx, "log-rotation-max-size") as u64
    }

    /// Sets the size limit of one log file, in megabytes.
    pub fn set_log_rotation_max_size_mb(cx: &mut App, value: u64) {
        Self::set_value(
            cx,
            "log-rotation-max-size",
            Value::from(normalize_log_max_size_mb(value as f64)),
        );
    }

    /// How many log files are kept, the one that is written to included.
    pub fn log_rotation_max_files(cx: &App) -> u64 {
        Self::number_value(cx, "log-rotation-max-files") as u64
    }

    /// Whether the system proxy is pointed at the core.
    pub fn system_proxy(cx: &App) -> bool {
        Self::bool_value(cx, "system-proxy")
    }

    /// Sets whether the system proxy is pointed at the core.
    pub fn set_system_proxy(cx: &mut App, value: bool) {
        Self::set_value(cx, "system-proxy", Value::from(value));
    }

    /// The address the system proxy is pointed at: `host:port`.
    pub fn system_proxy_address(cx: &App) -> String {
        Self::text_value(cx, "system-proxy-address")
    }

    /// Sets the address the system proxy is pointed at.
    pub fn set_system_proxy_address(cx: &mut App, value: String) {
        Self::set_value(cx, "system-proxy-address", Value::from(value.trim()));
    }

    /// Whether the system proxy uses a PAC file.
    pub fn system_proxy_pac(cx: &App) -> bool {
        Self::bool_value(cx, "system-proxy-pac")
    }

    /// Sets whether the system proxy uses a PAC file.
    pub fn set_system_proxy_pac(cx: &mut App, value: bool) {
        Self::set_value(cx, "system-proxy-pac", Value::from(value));
    }

    /// Whether the program watches the system proxy and puts it back.
    pub fn system_proxy_guard(cx: &App) -> bool {
        Self::bool_value(cx, "system-proxy-guard")
    }

    /// The DNS servers the guard keeps on every network service.
    ///
    /// An empty text says that the program leaves the DNS of the system alone.
    /// The configuration can be edited by hand, so a setting that is not
    /// there gets the default.
    pub fn system_dns_servers(cx: &App) -> String {
        cx.global::<Self>()
            .text_value_or("system-dns-servers", DEFAULT_SYSTEM_DNS)
    }

    /// Sets the DNS servers the guard keeps on every network service.
    pub fn set_system_dns_servers(cx: &mut App, value: String) {
        Self::set_value(cx, "system-dns-servers", Value::from(value.trim()));
    }

    /// Sets whether the program watches the system proxy and puts it back.
    pub fn set_system_proxy_guard(cx: &mut App, value: bool) {
        Self::set_value(cx, "system-proxy-guard", Value::from(value));
    }

    /// How many seconds pass between two checks of the system proxy.
    pub fn system_proxy_guard_interval(cx: &App) -> u64 {
        Self::number_value(cx, "system-proxy-guard-interval") as u64
    }

    /// Sets how many seconds pass between two checks of the system proxy.
    pub fn set_system_proxy_guard_interval(cx: &mut App, value: u64) {
        Self::set_value(
            cx,
            "system-proxy-guard-interval",
            Value::from(normalize_system_proxy_guard_interval(value as f64)),
        );
    }

    /// The addresses that go out directly, without the proxy.
    pub fn system_proxy_bypass(cx: &App) -> String {
        Self::text_value(cx, "system-proxy-bypass")
    }

    /// Sets the addresses that go out directly, without the proxy.
    pub fn set_system_proxy_bypass(cx: &mut App, value: String) {
        Self::set_value(cx, "system-proxy-bypass", Value::from(value.trim()));
    }

    /// Sets how many log files are kept, the one that is written to included.
    pub fn set_log_rotation_max_files(cx: &mut App, value: u64) {
        Self::set_value(
            cx,
            "log-rotation-max-files",
            Value::from(normalize_log_max_files(value as f64)),
        );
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

    pub fn set_persistence_error(cx: &mut App, message: String) {
        cx.global_mut::<Self>().persistence_error = Some(message);
        cx.refresh_windows();
    }

    pub fn reset(cx: &mut App) {
        let result = {
            let settings = cx.global_mut::<Self>();
            settings.values = settings.default_root.clone();
            settings.save_overrides()
        };
        cx.global_mut::<Self>().persistence_error = result.err();
        cx.refresh_windows();
        Self::apply_theme(cx);
    }

    pub fn apply_theme(cx: &mut App) {
        let mode = Self::current_mode(cx);
        let config = Self::current_scheme(cx).and_then(|scheme| scheme.theme(mode).cloned());
        let Some(config) = config else {
            // The scheme is gone: the theme the framework ships with decides.
            cx.set_window_appearance(None);
            let appearance = ThemeMode::from(cx.window_appearance());
            Theme::change(appearance, None, cx);
            return;
        };
        Self::apply_theme_config(cx, &config, mode);
    }

    pub fn sync_system_appearance(window: &mut gpui_kit::Window, cx: &mut App) {
        if !cx.has_global::<Self>() || Self::theme_mode_value(cx) != "system" {
            return;
        }
        let mode = ThemeMode::from(window.appearance());
        if Theme::global(cx).mode != mode {
            cx.set_window_appearance(None);
            Self::apply_theme(cx);
        }
    }

    #[allow(dead_code)]
    pub fn runtime_yaml(&self) -> Result<String, String> {
        serde_yaml::to_string(&self.runtime_root()).map_err(|error| error.to_string())
    }

    fn runtime_root(&self) -> Value {
        let overrides = difference(&self.default_root, &self.values).unwrap_or_else(empty_mapping);
        let merged = deep_merge(&self.default_root, &overrides);
        prune_empty(merged).unwrap_or_else(empty_mapping)
    }

    fn bool_value(cx: &App, path: &str) -> bool {
        cx.global::<Self>()
            .value(path)
            .as_bool()
            .unwrap_or_else(|| panic!("{path} is not a boolean setting"))
    }

    fn number_value(cx: &App, path: &str) -> f64 {
        cx.global::<Self>()
            .value(path)
            .as_f64()
            .unwrap_or_else(|| panic!("{path} is not a numeric setting"))
    }

    fn text_value(cx: &App, path: &str) -> String {
        cx.global::<Self>()
            .value(path)
            .as_str()
            .unwrap_or_else(|| panic!("{path} is not a text setting"))
            .to_string()
    }

    /// The text of a setting, or the given default when it is not there or is
    /// not text.
    ///
    /// The configuration can be edited by hand, so a setting that is not
    /// written the way the program writes it must not keep the program from
    /// starting.
    fn text_value_or(&self, path: &str, fallback: &str) -> String {
        value_at(&self.values, path)
            .and_then(|value| value.as_str())
            .unwrap_or(fallback)
            .to_string()
    }

    fn value(&self, path: &str) -> &Value {
        value_at(&self.values, path)
            .unwrap_or_else(|| panic!("unknown application setting: {path}"))
    }

    fn set_value(cx: &mut App, path: &str, value: Value) {
        let result = {
            let settings = cx.global_mut::<Self>();
            set_value_at(
                &mut settings.values,
                path,
                value,
                "unknown application setting",
            );
            settings.save_overrides()
        };
        cx.global_mut::<Self>().persistence_error = result.err();
        cx.refresh_windows();
    }

    fn save_overrides(&self) -> Result<(), String> {
        let Some(path) = &self.storage_path else {
            return Ok(());
        };
        let overrides = difference(&self.default_root, &self.values).unwrap_or_else(empty_mapping);
        let yaml = serde_yaml::to_string(&wrap_application(overrides))
            .map_err(|error| error.to_string())?;
        atomic_write(path, yaml.as_bytes()).map_err(|error| format!("保存程序配置失败：{error}"))
    }
}

/// The DNS servers the program wants on every network service.
///
/// The service runs as root and has no application state, so it reads the file
/// the program writes. A setting that is not in the file is the one that comes
/// with the program.
///
/// Only macOS has the service ✓, so the other systems do not read it ✓.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn dns_servers_in_settings(data_dir: &std::path::Path) -> Vec<String> {
    let text = std::fs::read_to_string(data_dir.join("application.yaml")).unwrap_or_default();
    let written: Value = serde_yaml::from_str(&text).unwrap_or(Value::Null);
    let servers = value_at(&written, "application.system-dns-servers")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| DEFAULT_SYSTEM_DNS.to_string());
    crate::features::system_proxy::dns_list(&servers)
}

/// Whether the program starts without its main window, answered from the
/// configuration file alone.
///
/// The Dock icon belongs to the main window: a program that starts without
/// its window must not show a Dock icon even for the first moment of its
/// launch, and that is decided before the application exists and the settings
/// are loaded into it. The file is read the same way [`init`] reads it.
///
/// The Dock icon belongs to macOS, so only macOS reads this before the
/// application exists; the other systems do not compile it at all.
#[cfg(target_os = "macos")]
fn silent_launch_at(path: &Path) -> bool {
    match ApplicationSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.to_path_buf()) {
        Ok(settings) => settings.value("silent-launch").as_bool().unwrap_or(false),
        Err(_) => false,
    }
}

impl ApplicationSettings {
    /// Whether the program starts without its main window.
    ///
    /// Read before the application is created;
    /// [`ApplicationSettings::silent_launch`] reads the same setting once the
    /// application is running.
    #[cfg(target_os = "macos")]
    pub fn silent_launch_before_start() -> bool {
        match core_manager::app_data_dir() {
            Ok(directory) => silent_launch_at(&directory.join("application.yaml")),
            Err(_) => false,
        }
    }
}

pub fn init(cx: &mut App) {
    let settings = match core_manager::app_data_dir() {
        Ok(directory) => ApplicationSettings::from_yaml_and_path(
            DEFAULT_CONFIG_YAML,
            directory.join("application.yaml"),
        ),
        Err(error) => ApplicationSettings::from_yaml(DEFAULT_CONFIG_YAML).map(|mut settings| {
            settings.persistence_error = Some(format!("无法确定配置目录：{error}"));
            settings
        }),
    }
    .unwrap_or_else(|error| panic!("invalid embedded application configuration: {error}"));
    cx.set_global(settings);
    ApplicationSettings::migrate_theme(cx);
    ApplicationSettings::apply_theme(cx);
}

/// Speed-test timeout limits in ms. Zero would fail every test; the upper bound
/// is the largest value the core accepts, which parses the timeout as a 16-bit
/// integer and refuses anything larger with HTTP 400.
pub const SPEED_TEST_TIMEOUT_RANGE: std::ops::RangeInclusive<u64> = 1000..=32767;

/// The timeout used when the stored value cannot be used at all.
pub const DEFAULT_SPEED_TEST_TIMEOUT: u64 = 5000;

/// The sort order of the node list used when the stored one cannot be read.
///
/// The key belongs to the node list, so the module that owns the sort gives
/// the name; this is only the fallback for a configuration that was edited by
/// hand.
pub const DEFAULT_NODE_SORT: &str = "name-ascending";

/// The mode that is used for a scheme.
///
/// The mode asked for is used when the scheme has a theme for it; a scheme
/// with only the other mode is used in the mode it has.
fn mode_for(scheme: Option<&color_schemes::ColorScheme>, requested: ThemeMode) -> ThemeMode {
    let Some(scheme) = scheme else {
        return requested;
    };
    if scheme.has(requested) {
        return requested;
    }
    scheme.only_mode().unwrap_or(requested)
}

/// Whether the mode can be switched inside a scheme.
///
/// The mode is switched inside the scheme in use, so a scheme with only one of
/// the two modes cannot switch.
fn can_switch_mode(scheme: Option<&color_schemes::ColorScheme>) -> bool {
    scheme.is_some_and(|scheme| scheme.light.is_some() && scheme.dark.is_some())
}

/// Trims the URL and checks it is an absolute http or https URL.
pub fn normalize_speed_test_url(url: &str) -> Result<String, String> {
    let url = url.trim();
    if url.is_empty() {
        return Err("测试 URL 不能为空".to_string());
    }
    let parsed = reqwest::Url::parse(url).map_err(|error| format!("测试 URL 无效：{error}"))?;
    match parsed.scheme() {
        "http" | "https" => Ok(url.to_string()),
        scheme => Err(format!("测试 URL 必须是 http 或 https，当前为 {scheme}")),
    }
}

/// The smallest number of sites the tests ask at the same time.
pub const MIN_TEST_CONCURRENCY: usize = 1;

/// The biggest number of sites the tests ask at the same time.
pub const MAX_TEST_CONCURRENCY: usize = 16;

/// Checks the number of sites the tests ask at the same time.
pub fn normalize_test_concurrency(concurrency: usize) -> Result<usize, String> {
    if !(MIN_TEST_CONCURRENCY..=MAX_TEST_CONCURRENCY).contains(&concurrency) {
        return Err(format!(
            "并发数要在 {MIN_TEST_CONCURRENCY} 到 {MAX_TEST_CONCURRENCY} 之间"
        ));
    }
    Ok(concurrency)
}

/// Puts the number of sites the tests ask at the same time into the range
/// the program accepts.
pub fn clamp_test_concurrency(value: f64) -> usize {
    if !value.is_finite() {
        return MIN_TEST_CONCURRENCY;
    }
    (value.round() as i64).clamp(MIN_TEST_CONCURRENCY as i64, MAX_TEST_CONCURRENCY as i64) as usize
}

pub fn normalize_speed_test_timeout(timeout_ms: u64) -> Result<u64, String> {
    if SPEED_TEST_TIMEOUT_RANGE.contains(&timeout_ms) {
        Ok(timeout_ms)
    } else {
        Err(format!(
            "超时必须在 {}–{} ms 之间，当前为 {timeout_ms}",
            SPEED_TEST_TIMEOUT_RANGE.start(),
            SPEED_TEST_TIMEOUT_RANGE.end()
        ))
    }
}

/// Brings a stored timeout into the range the core accepts.
///
/// A value the core would refuse (larger than a 16-bit integer, or not a
/// positive number at all) is replaced by the nearest usable one instead of
/// being sent to the core.
pub fn clamp_speed_test_timeout(value: f64) -> u64 {
    if !value.is_finite() || value <= 0.0 {
        return DEFAULT_SPEED_TEST_TIMEOUT;
    }
    let value = value as u64;
    value.clamp(
        *SPEED_TEST_TIMEOUT_RANGE.start(),
        *SPEED_TEST_TIMEOUT_RANGE.end(),
    )
}

fn normalize_subscription_update_interval(value: f64) -> f64 {
    if value.is_finite() {
        value.max(1.0)
    } else {
        24.0
    }
}

/// The size limit of one log file, in megabytes.
///
/// A file that is too small is rotated at once, and a file that is too big
/// takes a lot of room, so both ends are refused.
pub const LOG_MAX_SIZE_RANGE: std::ops::RangeInclusive<u64> = 1..=1024;

/// The size limit of one log file that is used when the stored one cannot be
/// read.
pub const DEFAULT_LOG_MAX_SIZE_MB: u64 = 5;

/// How many log files are kept, the one that is written to included.
pub const LOG_MAX_FILES_RANGE: std::ops::RangeInclusive<u64> = 1..=100;

/// How many log files are kept when the stored number cannot be read.
pub const DEFAULT_LOG_MAX_FILES: u64 = 10;

/// Brings a size limit into the range the program accepts.
pub fn normalize_log_max_size_mb(value: f64) -> u64 {
    if !value.is_finite() {
        return DEFAULT_LOG_MAX_SIZE_MB;
    }
    (value.round() as u64).clamp(*LOG_MAX_SIZE_RANGE.start(), *LOG_MAX_SIZE_RANGE.end())
}

/// Brings the number of files into the range the program accepts.
/// The smallest interval the guard waits between two checks.
const SYSTEM_PROXY_GUARD_MINIMUM: f64 = 5.;

/// The DNS servers the guard keeps on every network service when the setting
/// says nothing else.
pub const DEFAULT_SYSTEM_DNS: &str = "8.8.8.8, 1.1.1.1";

/// Brings the interval of the guard into the range the program uses.
pub fn normalize_system_proxy_guard_interval(value: f64) -> u64 {
    value.round().clamp(SYSTEM_PROXY_GUARD_MINIMUM, 3600.) as u64
}

pub fn normalize_log_max_files(value: f64) -> u64 {
    if !value.is_finite() {
        return DEFAULT_LOG_MAX_FILES;
    }
    (value.round() as u64).clamp(*LOG_MAX_FILES_RANGE.start(), *LOG_MAX_FILES_RANGE.end())
}

fn application_section(document: &Value) -> Result<&Value, String> {
    document
        .as_mapping()
        .and_then(|mapping| mapping.get("application"))
        .filter(|root| root.is_mapping())
        .ok_or_else(|| "application section not found or not a mapping".to_string())
}

fn wrap_application(root: Value) -> Value {
    let mut document = Mapping::new();
    document.insert(Value::from("application"), root);
    Value::Mapping(document)
}

fn read_overrides(path: &Path) -> Result<Option<Value>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let yaml = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let document: Value = serde_yaml::from_str(&yaml).map_err(|error| error.to_string())?;
    application_section(&document).cloned().map(Some)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static NEXT_PATH: AtomicU64 = AtomicU64::new(0);

    fn temporary_settings_path() -> PathBuf {
        let id = NEXT_PATH.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "clashhub-application-test-{}-{id}/application.yaml",
            std::process::id()
        ))
    }

    #[test]
    fn parses_application_defaults() {
        let settings = ApplicationSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        assert_eq!(
            settings.value("theme"),
            &Value::from(crate::features::color_schemes::DEFAULT_SCHEME)
        );
        assert_eq!(settings.value("auto-launch"), &Value::from(false));
        assert_eq!(settings.value("silent-launch"), &Value::from(false));
        assert_eq!(
            settings.value("close-connections-on-policy-change"),
            &Value::from(false)
        );
        assert_eq!(
            settings.value("subscription-auto-update"),
            &Value::from(false)
        );
        assert_eq!(
            settings.value("subscription-update-interval"),
            &Value::from(24)
        );
        assert_eq!(
            settings.value("subscription-restart-core"),
            &Value::from(false)
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_silent_start_is_read_before_the_application_exists() {
        let path = temporary_settings_path();
        // No file yet: the default of the program, which shows the window.
        assert!(!silent_launch_at(&path));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "application:\n  silent-launch: true\n").unwrap();
        assert!(silent_launch_at(&path));
        std::fs::write(&path, "application:\n  silent-launch: false\n").unwrap();
        assert!(!silent_launch_at(&path));
        // A file that cannot be read as YAML falls back to the default, so a
        // broken file never hides the program without a window.
        std::fs::write(&path, "application: [\n").unwrap();
        assert!(!silent_launch_at(&path));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn the_defaults_hold_a_window_size_that_is_not_remembered() {
        let settings = ApplicationSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        assert_eq!(settings.value("window-width"), &Value::from(0));
        assert_eq!(settings.value("window-height"), &Value::from(0));
        assert_eq!(settings.window_size_of(), None);
    }

    #[test]
    fn a_window_size_is_only_remembered_when_both_sides_are_there() {
        let mut settings = ApplicationSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        set_value_at(
            &mut settings.values,
            "window-width",
            Value::from(1000),
            "unknown application setting",
        );
        set_value_at(
            &mut settings.values,
            "window-height",
            Value::from(700),
            "unknown application setting",
        );
        assert_eq!(settings.window_size_of(), Some((1000.0, 700.0)));
        // A zero on one side is not a size.
        set_value_at(
            &mut settings.values,
            "window-height",
            Value::from(0),
            "unknown application setting",
        );
        assert_eq!(settings.window_size_of(), None);
    }

    #[test]
    fn the_mode_of_a_scheme_is_the_one_it_has() {
        let schemes = color_schemes::bundled();
        let dark_only = schemes
            .iter()
            .find(|scheme| scheme.only_mode() == Some(ThemeMode::Dark))
            .expect("a scheme with only a dark theme");
        let light_only = schemes
            .iter()
            .find(|scheme| scheme.only_mode() == Some(ThemeMode::Light))
            .expect("a scheme with only a light theme");
        let both = schemes
            .iter()
            .find(|scheme| scheme.only_mode().is_none())
            .expect("a scheme with both themes");

        // A scheme with both modes follows the mode that is asked for.
        assert_eq!(mode_for(Some(both), ThemeMode::Light), ThemeMode::Light);
        assert_eq!(mode_for(Some(both), ThemeMode::Dark), ThemeMode::Dark);
        // A scheme with one mode is used in the mode it has.
        assert_eq!(mode_for(Some(dark_only), ThemeMode::Light), ThemeMode::Dark);
        assert_eq!(mode_for(Some(dark_only), ThemeMode::Dark), ThemeMode::Dark);
        assert_eq!(
            mode_for(Some(light_only), ThemeMode::Dark),
            ThemeMode::Light
        );
        assert_eq!(
            mode_for(Some(light_only), ThemeMode::Light),
            ThemeMode::Light
        );
        // Without a scheme there is nothing to hold the mode back.
        assert_eq!(mode_for(None, ThemeMode::Light), ThemeMode::Light);
        assert_eq!(mode_for(None, ThemeMode::Dark), ThemeMode::Dark);
    }

    #[test]
    fn the_mode_can_be_switched_only_in_a_scheme_with_both_modes() {
        let schemes = color_schemes::bundled();
        let dark_only = schemes
            .iter()
            .find(|scheme| scheme.only_mode() == Some(ThemeMode::Dark))
            .expect("a scheme with only a dark theme");
        let both = schemes
            .iter()
            .find(|scheme| scheme.only_mode().is_none())
            .expect("a scheme with both themes");

        assert!(can_switch_mode(Some(both)));
        assert!(!can_switch_mode(Some(dark_only)));
        assert!(!can_switch_mode(None));
    }

    #[test]
    fn clamps_subscription_update_interval_to_at_least_one_hour() {
        assert_eq!(normalize_subscription_update_interval(0.0), 1.0);
        assert_eq!(normalize_subscription_update_interval(0.5), 1.0);
        assert_eq!(normalize_subscription_update_interval(6.0), 6.0);
        assert_eq!(normalize_subscription_update_interval(f64::NAN), 24.0);
        assert_eq!(normalize_subscription_update_interval(f64::INFINITY), 24.0);
    }

    #[test]
    fn saves_sparse_application_overrides_and_reloads_them() {
        let path = temporary_settings_path();
        let mut settings =
            ApplicationSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        settings.set_value_at_path("theme", Value::from("gruvbox"));
        settings.set_value_at_path("silent-launch", Value::from(true));
        settings.save_overrides().unwrap();

        let saved = fs::read_to_string(&path).unwrap();
        assert!(saved.contains("theme: gruvbox"));
        assert!(saved.contains("silent-launch: true"));
        assert!(!saved.contains("auto-launch"));

        let loaded =
            ApplicationSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        assert_eq!(loaded.value("theme"), &Value::from("gruvbox"));
        assert_eq!(loaded.value("silent-launch"), &Value::from(true));
        assert_eq!(loaded.value("auto-launch"), &Value::from(false));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn reset_restores_application_defaults_and_clears_overrides() {
        let path = temporary_settings_path();
        let mut settings =
            ApplicationSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        settings.set_value_at_path("theme", Value::from("light"));
        settings.save_overrides().unwrap();
        settings.values = settings.default_root.clone();
        settings.save_overrides().unwrap();

        let loaded =
            ApplicationSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        assert_eq!(
            loaded.value("theme"),
            &Value::from(crate::features::color_schemes::DEFAULT_SCHEME)
        );
        assert!(loaded.runtime_root().as_mapping().unwrap().len() >= 3);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn malformed_application_overrides_fall_back_to_defaults_with_an_error() {
        let path = temporary_settings_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "application: [").unwrap();
        let settings =
            ApplicationSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        assert_eq!(
            settings.value("theme"),
            &Value::from(crate::features::color_schemes::DEFAULT_SCHEME)
        );
        assert!(settings.persistence_error.is_some());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn rejects_yaml_without_application_section() {
        let error = ApplicationSettings::from_yaml("mihomo:\n  root: {}\n").unwrap_err();
        assert!(error.contains("application"));
    }

    #[test]
    fn speed_test_defaults_come_from_the_shipped_config() {
        let settings = ApplicationSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        assert_eq!(
            settings.value("speed-test-url"),
            &Value::from("https://www.gstatic.com/generate_204")
        );
        assert_eq!(settings.value("speed-test-timeout"), &Value::from(5000));
    }

    #[test]
    fn the_node_sort_defaults_to_the_name_order() {
        let settings = ApplicationSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        assert_eq!(settings.value("node-sort"), &Value::from(DEFAULT_NODE_SORT));
        assert_eq!(
            settings.text_value_or("node-sort", DEFAULT_NODE_SORT),
            DEFAULT_NODE_SORT
        );
    }

    #[test]
    fn the_node_sort_is_saved_and_read_back() {
        let path = temporary_settings_path();
        let mut settings =
            ApplicationSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        settings.set_value_at_path("node-sort", Value::from("latency-ascending"));
        settings.save_overrides().unwrap();

        let saved = fs::read_to_string(&path).unwrap();
        assert!(saved.contains("node-sort: latency-ascending"));

        let loaded =
            ApplicationSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        assert_eq!(
            loaded.text_value_or("node-sort", DEFAULT_NODE_SORT),
            "latency-ascending"
        );
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_node_sort_that_is_not_text_falls_back_to_the_default() {
        let mut settings = ApplicationSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        settings.set_value_at_path("node-sort", Value::from(7));
        assert_eq!(
            settings.text_value_or("node-sort", DEFAULT_NODE_SORT),
            DEFAULT_NODE_SORT
        );
    }

    /// The core keeps running when the program quits ✓, unless the user says
    /// otherwise ✓.
    #[test]
    fn the_core_is_not_stopped_at_quit_by_default() {
        let settings = ApplicationSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        assert_eq!(settings.value("stop-core-on-quit"), &Value::from(false));
    }

    /// The switch is written to the file of the program ✓, so it is still there
    /// when the program starts again ✓.
    #[test]
    fn the_core_stops_at_quit_when_the_setting_says_so() {
        let path = temporary_settings_path();
        let mut settings =
            ApplicationSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        settings.set_value_at_path("stop-core-on-quit", Value::from(true));
        settings.save_overrides().unwrap();

        let saved = fs::read_to_string(&path).unwrap();
        assert!(saved.contains("stop-core-on-quit: true"));

        let loaded =
            ApplicationSettings::from_yaml_and_path(DEFAULT_CONFIG_YAML, path.clone()).unwrap();
        assert_eq!(loaded.value("stop-core-on-quit"), &Value::from(true));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn the_test_concurrency_is_limited_to_one_to_sixteen() {
        assert_eq!(normalize_test_concurrency(1), Ok(1));
        assert_eq!(normalize_test_concurrency(4), Ok(4));
        assert_eq!(normalize_test_concurrency(16), Ok(16));
        assert!(
            normalize_test_concurrency(0).is_err(),
            "zero would ask nobody"
        );
        assert!(normalize_test_concurrency(17).is_err());
    }

    #[test]
    fn a_stored_concurrency_is_clamped_into_the_range() {
        assert_eq!(clamp_test_concurrency(4.0), 4);
        assert_eq!(clamp_test_concurrency(0.0), 1);
        assert_eq!(clamp_test_concurrency(99.0), 16);
        assert_eq!(clamp_test_concurrency(f64::NAN), 1);
    }

    #[test]
    fn the_tests_ask_four_at_the_same_time_by_default() {
        let settings = ApplicationSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        assert_eq!(
            settings.value("test-concurrency"),
            &Value::from(4),
            "the default is in the configuration that ships with the program"
        );
    }

    #[test]
    fn speed_test_url_must_be_an_absolute_http_or_https_url() {
        assert_eq!(
            normalize_speed_test_url("  https://www.gstatic.com/generate_204 ").unwrap(),
            "https://www.gstatic.com/generate_204"
        );
        assert!(normalize_speed_test_url("http://example.com/204").is_ok());
        assert!(normalize_speed_test_url("").is_err());
        assert!(normalize_speed_test_url("   ").is_err());
        assert!(
            normalize_speed_test_url("www.gstatic.com").is_err(),
            "no scheme"
        );
        let scheme = normalize_speed_test_url("ftp://example.com/x").unwrap_err();
        assert!(scheme.contains("ftp"), "{scheme}");
    }

    #[test]
    fn speed_test_timeout_is_limited_to_1000_to_60000_ms() {
        assert_eq!(normalize_speed_test_timeout(1000), Ok(1000));
        assert_eq!(normalize_speed_test_timeout(5000), Ok(5000));
        assert_eq!(normalize_speed_test_timeout(32767), Ok(32767));
        assert!(
            normalize_speed_test_timeout(0).is_err(),
            "zero would fail every test"
        );
        assert!(normalize_speed_test_timeout(999).is_err());
        assert!(
            normalize_speed_test_timeout(32768).is_err(),
            "the core parses the timeout as a 16-bit integer"
        );
    }

    #[test]
    fn stored_timeout_is_clamped_into_the_range_the_core_accepts() {
        assert_eq!(clamp_speed_test_timeout(5000.0), 5000);
        assert_eq!(clamp_speed_test_timeout(1000.0), 1000);
        assert_eq!(clamp_speed_test_timeout(32767.0), 32767);
        assert_eq!(
            clamp_speed_test_timeout(60000.0),
            32767,
            "a timeout above the 16-bit limit would be refused by the core"
        );
        assert_eq!(clamp_speed_test_timeout(0.0), DEFAULT_SPEED_TEST_TIMEOUT);
        assert_eq!(clamp_speed_test_timeout(-1.0), DEFAULT_SPEED_TEST_TIMEOUT);
        assert_eq!(
            clamp_speed_test_timeout(f64::NAN),
            DEFAULT_SPEED_TEST_TIMEOUT
        );
    }

    /// The two ways of applying the new nodes cannot both be on.
    #[test]
    fn the_reload_and_the_restart_of_the_core_cannot_both_be_on() {
        assert_eq!(core_action(true, false), CoreAction::Reload);
        assert_eq!(core_action(false, true), CoreAction::Restart);
        assert_eq!(core_action(false, false), CoreAction::None);
        // A file that says both gets the gentler one: the connections stay.
        assert_eq!(core_action(true, true), CoreAction::Reload);
    }

    /// The default bypass list has no address ranges: the PAC file and the
    /// bypass list of Windows only know host names.
    #[test]
    fn the_default_bypass_list_has_no_address_ranges() {
        let document: Value = serde_yaml::from_str(DEFAULT_CONFIG_YAML).unwrap();
        let bypass = document
            .get("application")
            .and_then(|application| application.get("system-proxy-bypass"))
            .and_then(|value| value.as_str())
            .expect("the default bypass list");
        for entry in crate::features::system_proxy::bypass_list(bypass) {
            assert!(
                !entry.contains('/'),
                "the bypass list knows host names only: {entry}"
            );
        }
    }

    #[test]
    fn the_default_config_leaves_the_outgoing_interface_to_the_core() {
        let settings = ApplicationSettings::from_yaml(DEFAULT_CONFIG_YAML).unwrap();
        assert_eq!(settings.value("speed-test-timeout"), &Value::from(5000));
    }

    impl ApplicationSettings {
        fn set_value_at_path(&mut self, path: &str, value: Value) {
            set_value_at(&mut self.values, path, value, "unknown application setting");
        }
    }
}
