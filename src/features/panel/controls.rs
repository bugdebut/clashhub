//! The controls of the panel of the menu bar icon.
//!
//! The panel can change the few things the user reaches for most often
//! without opening the main window: the TUN interface, the mode of the core,
//! the system proxy, and it can ask the core to read its configuration again
//! or be restarted. Every action goes to the real interface of the core (or
//! to the settings and system proxy code) on a thread of its own; the answer
//! comes back to the interface through the panel state.

use std::time::Duration;

use gpui_kit::{App, AsyncApp, Global};

use crate::features::application_config::ApplicationSettings;
use crate::features::core_manager;
use crate::features::mihomo_config::MihomoSettings;
use crate::features::mihomo_controller::{self, CoreConfigState};
use crate::window_ipc::HostToChild;

/// The height of the block of the controls in the panel.
///
/// The block keeps its height whether the status line has words in it or not,
/// so the panel does not jump when an action finishes.
pub const CONTROLS_HEIGHT: f32 = 120.0;

/// The mode of the core the panel can pick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreMode {
    /// Route by the rules of the configuration.
    Rule,
    /// Send everything through the picked node of the GLOBAL group.
    Global,
    /// Send everything out directly.
    Direct,
}

impl CoreMode {
    /// Every mode the panel offers, in the order they are shown.
    pub const ALL: [Self; 3] = [Self::Rule, Self::Global, Self::Direct];

    /// The value the core knows the mode by.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rule => "rule",
            Self::Global => "global",
            Self::Direct => "direct",
        }
    }

    /// The name of the mode in the panel.
    pub fn label(self) -> &'static str {
        match self {
            Self::Rule => "规则",
            Self::Global => "全局",
            Self::Direct => "直连",
        }
    }

    /// The mode a value of the core stands for, when it is one the panel
    /// knows.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "rule" => Some(Self::Rule),
            "global" => Some(Self::Global),
            "direct" => Some(Self::Direct),
            _ => None,
        }
    }
}

/// One action of the controls that is running right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlAction {
    Tun,
    Mode,
    SystemProxy,
    Reload,
    Restart,
}

/// What the controls of the panel know and what they are doing.
#[derive(Clone, Debug, Default)]
pub struct PanelControlsState {
    /// The TUN interface the core says is on, or the saved setting while the
    /// core cannot be asked.
    pub tun: bool,
    /// The mode of the core, when it is known.
    pub mode: Option<CoreMode>,
    /// The system proxy setting.
    pub system_proxy: bool,
    /// Whether the core configuration is being read right now.
    pub loading: bool,
    /// Whether the core configuration was read at least once.
    pub live: bool,
    /// The action that is running right now, if any.
    pub busy: Option<ControlAction>,
    /// Why the last action failed.
    pub error: Option<String>,
    /// What the last action did, or why the core configuration is not shown.
    pub status: Option<String>,
    /// The generation of the background read, so a late answer does not
    /// overwrite the state of a newer one.
    seq: u64,
}

impl Global for PanelControlsState {}

/// Opens the controls: shows the saved settings at once and reads what the
/// core really has in the background.
pub fn open(cx: &mut App) {
    let tun = MihomoSettings::bool_value(cx, "tun.enable");
    let mode = CoreMode::parse(&MihomoSettings::text_value(cx, "mode"));
    let system_proxy = ApplicationSettings::system_proxy(cx);
    {
        let state = cx.default_global::<PanelControlsState>();
        state.tun = tun;
        state.mode = mode;
        state.system_proxy = system_proxy;
        state.loading = false;
        state.live = false;
        state.busy = None;
        state.error = None;
        state.status = None;
    }
    refresh(cx);
}

/// Reads the mode and the TUN state of the running core again.
pub fn refresh(cx: &mut App) {
    let seq = {
        let state = cx.default_global::<PanelControlsState>();
        state.loading = true;
        state.seq = state.seq.wrapping_add(1);
        state.seq
    };
    crate::features::panel::notify(cx);
    let (tx, rx) = futures::channel::oneshot::channel::<Result<CoreConfigState, String>>();
    std::thread::spawn(move || {
        let _ = tx.send(mihomo_controller::fetch_config_now());
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        let outcome = match rx.await {
            Ok(result) => result,
            Err(_) => Err("读取核心配置没有结果".to_string()),
        };
        cx.update(|cx: &mut App| {
            let applied = {
                let state = cx.default_global::<PanelControlsState>();
                if state.seq != seq {
                    false
                } else {
                    state.loading = false;
                    match outcome {
                        Ok(config) => {
                            state.live = true;
                            if let Some(mode) = config.mode.as_deref().and_then(CoreMode::parse) {
                                state.mode = Some(mode);
                            }
                            if let Some(tun) = config.tun_enabled {
                                state.tun = tun;
                            }
                            if state.error.is_none() {
                                state.status = None;
                            }
                        }
                        Err(reason) => {
                            state.live = false;
                            crate::features::logging::info(
                                "panel",
                                &format!("读取核心配置失败：{reason}"),
                            );
                            if state.error.is_none() {
                                state.status = Some("核心未连接，显示已保存的设置".to_string());
                            }
                        }
                    }
                    true
                }
            };
            if applied {
                crate::features::panel::notify(cx);
            }
        });
    })
    .detach();
}

/// Switches the running core to another mode and saves it for the next start.
pub fn set_mode(cx: &mut App, mode: CoreMode) {
    {
        let state = cx.default_global::<PanelControlsState>();
        if state.busy.is_some() {
            return;
        }
        if state.mode == Some(mode) && state.error.is_none() {
            return;
        }
        state.busy = Some(ControlAction::Mode);
        state.error = None;
        state.status = Some(format!("正在切换到{}模式…", mode.label()));
        state.seq = state.seq.wrapping_add(1);
    }
    crate::features::panel::notify(cx);
    let path = match core_manager::runtime_config_path() {
        Ok(path) => path,
        Err(error) => {
            fail(cx, format!("找不到运行时配置：{error}"));
            return;
        }
    };
    let (tx, rx) = futures::channel::oneshot::channel::<Result<CoreConfigState, String>>();
    std::thread::spawn(move || {
        let result = (|| -> Result<CoreConfigState, String> {
            let controller = mihomo_controller::read_controller(&path)?;
            mihomo_controller::set_mode(&controller, mode.as_str())?;
            Ok(
                mihomo_controller::fetch_config(&controller).unwrap_or(CoreConfigState {
                    mode: Some(mode.as_str().to_string()),
                    tun_enabled: None,
                }),
            )
        })();
        let _ = tx.send(result);
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        let outcome = match rx.await {
            Ok(result) => result,
            Err(_) => Err("切换模式没有结果".to_string()),
        };
        cx.update(|cx: &mut App| {
            let succeeded = outcome.is_ok();
            {
                let state = cx.default_global::<PanelControlsState>();
                state.busy = None;
                match &outcome {
                    Ok(config) => {
                        state.mode = config
                            .mode
                            .as_deref()
                            .and_then(CoreMode::parse)
                            .or(Some(mode));
                        if let Some(tun) = config.tun_enabled {
                            state.tun = tun;
                        }
                        state.live = true;
                        state.error = None;
                        state.status = Some(format!("已切换到{}模式", mode.label()));
                    }
                    Err(reason) => {
                        let message = format!("切换{}模式失败：{reason}", mode.label());
                        crate::features::logging::warn("panel", &message);
                        state.error = Some(message);
                        state.status = None;
                    }
                }
            }
            if succeeded {
                if let Err(error) = persist_mode(cx, mode) {
                    let message = format!("保存核心模式失败：{error}");
                    crate::features::logging::warn("panel", &message);
                    let state = cx.default_global::<PanelControlsState>();
                    state.error = Some(message);
                    state.status = None;
                } else {
                    crate::features::logging::info(
                        "panel",
                        &format!("面板把核心模式切换为 {}", mode.as_str()),
                    );
                }
            }
            crate::features::panel::notify(cx);
        });
    })
    .detach();
}

/// Turns the TUN interface on or off through the core interface and saves the
/// setting for the next start.
pub fn set_tun(cx: &mut App, enabled: bool) {
    {
        let state = cx.default_global::<PanelControlsState>();
        if state.busy.is_some() {
            return;
        }
        if state.tun == enabled && state.error.is_none() {
            return;
        }
        state.busy = Some(ControlAction::Tun);
        state.error = None;
        state.status = Some(if enabled {
            "正在开启 TUN…".to_string()
        } else {
            "正在关闭 TUN…".to_string()
        });
        state.seq = state.seq.wrapping_add(1);
    }
    crate::features::panel::notify(cx);
    let path = match core_manager::runtime_config_path() {
        Ok(path) => path,
        Err(error) => {
            fail(cx, format!("找不到运行时配置：{error}"));
            return;
        }
    };
    let (tx, rx) = futures::channel::oneshot::channel::<Result<CoreConfigState, String>>();
    std::thread::spawn(move || {
        let result = (|| -> Result<CoreConfigState, String> {
            let controller = mihomo_controller::read_controller(&path)?;
            mihomo_controller::set_tun_enabled(&controller, enabled)?;
            Ok(
                mihomo_controller::fetch_config(&controller).unwrap_or(CoreConfigState {
                    mode: None,
                    tun_enabled: Some(enabled),
                }),
            )
        })();
        let _ = tx.send(result);
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        let outcome = match rx.await {
            Ok(result) => result,
            Err(_) => Err("切换 TUN 没有结果".to_string()),
        };
        cx.update(|cx: &mut App| {
            let succeeded = outcome.is_ok();
            {
                let state = cx.default_global::<PanelControlsState>();
                state.busy = None;
                match &outcome {
                    Ok(config) => {
                        state.tun = config.tun_enabled.unwrap_or(enabled);
                        if let Some(mode) = config.mode.as_deref().and_then(CoreMode::parse) {
                            state.mode = Some(mode);
                        }
                        state.live = true;
                        state.error = None;
                        state.status = Some(if state.tun {
                            "TUN 已开启".to_string()
                        } else {
                            "TUN 已关闭".to_string()
                        });
                    }
                    Err(reason) => {
                        let message = format!("切换 TUN 失败：{reason}");
                        crate::features::logging::warn("panel", &message);
                        state.error = Some(message);
                        state.status = None;
                    }
                }
            }
            if succeeded {
                if let Err(error) = persist_tun(cx, enabled) {
                    let message = format!("保存 TUN 设置失败：{error}");
                    crate::features::logging::warn("panel", &message);
                    let state = cx.default_global::<PanelControlsState>();
                    state.error = Some(message);
                    state.status = None;
                } else {
                    crate::features::logging::info(
                        "panel",
                        &format!("面板把 TUN 设为 {}", if enabled { "开" } else { "关" }),
                    );
                }
            }
            crate::features::panel::notify(cx);
        });
    })
    .detach();
}

/// Turns the system proxy on or off.
///
/// The host owns the system proxy; while the main-window process runs it is
/// the one writer of the configuration, so the host asks it to save the
/// setting and reloads the configuration when it says the file changed.
pub fn set_system_proxy(cx: &mut App, enabled: bool) {
    {
        let state = cx.default_global::<PanelControlsState>();
        if state.busy.is_some() {
            return;
        }
        if state.system_proxy == enabled && state.error.is_none() {
            return;
        }
        state.busy = Some(ControlAction::SystemProxy);
        state.error = None;
        state.status = Some(if enabled {
            "正在开启系统代理…".to_string()
        } else {
            "正在关闭系统代理…".to_string()
        });
        state.seq = state.seq.wrapping_add(1);
    }
    crate::features::panel::notify(cx);
    if crate::window_process::send_command(cx, &HostToChild::SetSystemProxy { enabled }) {
        let state = cx.default_global::<PanelControlsState>();
        state.busy = None;
        state.system_proxy = enabled;
        state.error = None;
        state.status = Some(if enabled {
            "已请求开启系统代理".to_string()
        } else {
            "已请求关闭系统代理".to_string()
        });
        crate::features::panel::notify(cx);
        return;
    }
    ApplicationSettings::set_system_proxy(cx, enabled);
    let result = crate::features::system_proxy::refresh(cx);
    let running = core_manager::core_is_running();
    let saved = ApplicationSettings::system_proxy(cx);
    {
        let state = cx.default_global::<PanelControlsState>();
        state.busy = None;
        state.system_proxy = saved;
        match result {
            Ok(()) => {
                state.error = None;
                state.status = Some(match (enabled, running) {
                    (true, true) => "系统代理已开启".to_string(),
                    (true, false) => "核心未运行，系统代理暂未生效".to_string(),
                    (false, _) => "系统代理已关闭".to_string(),
                });
            }
            Err(error) => {
                let message = format!("设置系统代理失败：{error}");
                crate::features::logging::warn("panel", &message);
                state.error = Some(message);
                state.status = None;
            }
        }
    }
    crate::features::panel::notify(cx);
}

/// Asks the core to read its configuration again.
pub fn reload(cx: &mut App) {
    {
        let state = cx.default_global::<PanelControlsState>();
        if state.busy.is_some() {
            return;
        }
        state.busy = Some(ControlAction::Reload);
        state.error = None;
        state.status = Some("正在重载核心配置…".to_string());
        state.seq = state.seq.wrapping_add(1);
    }
    crate::features::panel::notify(cx);
    let path = match core_manager::runtime_config_path() {
        Ok(path) => path,
        Err(error) => {
            fail(cx, format!("找不到运行时配置：{error}"));
            return;
        }
    };
    let (tx, rx) = futures::channel::oneshot::channel::<Result<CoreConfigState, String>>();
    std::thread::spawn(move || {
        let result = (|| -> Result<CoreConfigState, String> {
            let controller = mihomo_controller::read_controller(&path)?;
            mihomo_controller::reload_config(&controller, &path)?;
            Ok(mihomo_controller::fetch_config(&controller).unwrap_or_default())
        })();
        let _ = tx.send(result);
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        let outcome = match rx.await {
            Ok(result) => result,
            Err(_) => Err("重载核心配置没有结果".to_string()),
        };
        cx.update(|cx: &mut App| {
            {
                let state = cx.default_global::<PanelControlsState>();
                state.busy = None;
                match &outcome {
                    Ok(config) => {
                        if let Some(mode) = config.mode.as_deref().and_then(CoreMode::parse) {
                            state.mode = Some(mode);
                        }
                        if let Some(tun) = config.tun_enabled {
                            state.tun = tun;
                        }
                        state.live = true;
                        state.error = None;
                        state.status = Some("已重载核心配置".to_string());
                        crate::features::logging::info("panel", "面板让核心重载了配置");
                    }
                    Err(reason) => {
                        let message = format!("重载核心配置失败：{reason}");
                        crate::features::logging::warn("panel", &message);
                        state.error = Some(message);
                        state.status = None;
                    }
                }
            }
            crate::features::panel::notify(cx);
        });
    })
    .detach();
}

/// Restarts the core.
///
/// While the main-window process runs it owns the core and restarts it along
/// the same path the core page uses. Without it the host restarts the core it
/// manages itself, or asks the service when the service runs the core.
pub fn restart(cx: &mut App) {
    {
        let state = cx.default_global::<PanelControlsState>();
        if state.busy.is_some() {
            return;
        }
        state.busy = Some(ControlAction::Restart);
        state.error = None;
        state.status = Some("正在重启核心…".to_string());
        state.seq = state.seq.wrapping_add(1);
    }
    crate::features::panel::notify(cx);
    if crate::window_process::send_command(cx, &HostToChild::RestartCore) {
        let state = cx.default_global::<PanelControlsState>();
        state.busy = None;
        state.error = None;
        state.status = Some("已请求主窗口重启核心".to_string());
        crate::features::logging::info("panel", "面板请求主窗口重启核心");
        crate::features::panel::notify(cx);
        return;
    }
    let paths = (|| -> Result<(std::path::PathBuf, std::path::PathBuf, std::path::PathBuf, std::path::PathBuf, std::path::PathBuf), String> {
        let data_dir = core_manager::app_data_dir().map_err(|error| error.to_string())?;
        let executable = core_manager::mihomo_path().map_err(|error| error.to_string())?;
        let runtime = core_manager::runtime_config_path().map_err(|error| error.to_string())?;
        let pid = core_manager::pid_path().map_err(|error| error.to_string())?;
        let log = core_manager::log_path().map_err(|error| error.to_string())?;
        Ok((data_dir, executable, runtime, pid, log))
    })();
    let (data_dir, executable, runtime, pid, log) = match paths {
        Ok(paths) => paths,
        Err(error) => {
            fail(cx, format!("重启核心失败：{error}"));
            return;
        }
    };
    let (tx, rx) = futures::channel::oneshot::channel::<Result<CoreConfigState, String>>();
    std::thread::spawn(move || {
        let result = (|| -> Result<CoreConfigState, String> {
            if crate::features::core_service::is_running(&data_dir) {
                crate::features::core_service::send(&data_dir, "restart")?;
            } else {
                core_manager::process::stop_recorded(&executable, &pid, Duration::from_secs(5))?;
                core_manager::process::start_managed(&executable, &data_dir, &runtime, &pid, &log)?;
            }
            Ok(mihomo_controller::fetch_config_now().unwrap_or_default())
        })();
        let _ = tx.send(result);
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        let outcome = match rx.await {
            Ok(result) => result,
            Err(_) => Err("重启核心没有结果".to_string()),
        };
        cx.update(|cx: &mut App| {
            let succeeded = outcome.is_ok();
            {
                let state = cx.default_global::<PanelControlsState>();
                state.busy = None;
                match &outcome {
                    Ok(config) => {
                        if let Some(mode) = config.mode.as_deref().and_then(CoreMode::parse) {
                            state.mode = Some(mode);
                        }
                        if let Some(tun) = config.tun_enabled {
                            state.tun = tun;
                        }
                        state.live = true;
                        state.error = None;
                        state.status = Some("核心已重启".to_string());
                    }
                    Err(reason) => {
                        let message = format!("重启核心失败：{reason}");
                        crate::features::logging::warn("panel", &message);
                        state.error = Some(message);
                        state.status = None;
                    }
                }
            }
            if succeeded {
                crate::features::logging::info("panel", "面板重启了核心");
                crate::app::sync_core_stats(cx);
                if let Err(error) = crate::features::system_proxy::refresh(cx) {
                    crate::features::logging::warn(
                        "panel",
                        &format!("重启核心后刷新系统代理失败：{error}"),
                    );
                }
            }
            crate::features::panel::notify(cx);
        });
    })
    .detach();
}

/// Brings the state of the controls in step after the host read the settings
/// again.
pub fn settings_reloaded(cx: &mut App) {
    let proxy = ApplicationSettings::system_proxy(cx);
    let live = cx.default_global::<PanelControlsState>().live;
    let (tun, mode) = if live {
        (None, None)
    } else {
        (
            Some(MihomoSettings::bool_value(cx, "tun.enable")),
            CoreMode::parse(&MihomoSettings::text_value(cx, "mode")),
        )
    };
    let state = cx.default_global::<PanelControlsState>();
    state.system_proxy = proxy;
    if let Some(tun) = tun {
        state.tun = tun;
    }
    if mode.is_some() {
        state.mode = mode;
    }
}

/// Shows an error from the settings reload in the controls, when no action of
/// the controls is running.
pub fn report_error(cx: &mut App, message: String) {
    {
        let state = cx.default_global::<PanelControlsState>();
        if state.busy.is_some() {
            return;
        }
        state.error = Some(message);
        state.status = None;
    }
    crate::features::panel::notify(cx);
}

/// Saves the mode in the process that owns the configuration right now.
fn persist_mode(cx: &mut App, mode: CoreMode) -> Result<(), String> {
    if crate::window_process::send_command(
        cx,
        &HostToChild::SetCoreMode {
            mode: mode.as_str().to_string(),
        },
    ) {
        return Ok(());
    }
    MihomoSettings::set_live_text(cx, "mode", mode.as_str().to_string())
}

/// Saves the TUN state in the process that owns the configuration right now.
fn persist_tun(cx: &mut App, enabled: bool) -> Result<(), String> {
    if crate::window_process::send_command(cx, &HostToChild::SetTunEnabled { enabled }) {
        return Ok(());
    }
    MihomoSettings::set_live_bool(cx, "tun.enable", enabled)
}

/// Ends the running action with an error.
fn fail(cx: &mut App, message: String) {
    {
        let state = cx.default_global::<PanelControlsState>();
        state.busy = None;
        state.error = Some(message.clone());
        state.status = None;
    }
    crate::features::logging::warn("panel", &message);
    crate::features::panel::notify(cx);
}

#[cfg(test)]
mod tests {
    use super::CoreMode;

    #[test]
    fn the_modes_name_the_values_the_core_knows() {
        for mode in CoreMode::ALL {
            assert_eq!(CoreMode::parse(mode.as_str()), Some(mode));
            assert!(!mode.label().is_empty());
        }
        assert_eq!(CoreMode::parse("RULE"), Some(CoreMode::Rule));
        assert_eq!(CoreMode::parse("  global "), Some(CoreMode::Global));
        assert_eq!(CoreMode::parse("direct"), Some(CoreMode::Direct));
        assert_eq!(CoreMode::parse("script"), None);
        assert_eq!(CoreMode::parse(""), None);
    }
}
