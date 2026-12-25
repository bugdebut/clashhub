//! The host's side of the main-window process.
//!
//! The host long-lived process keeps the tray, the floating window, the panel
//! and the background services. The main window lives in a child process of
//! its own, started on demand with `--main-window` and talking over its
//! standard input and output (`window_ipc`). The child is the only writer of
//! the configuration while it runs, the only reader of IPOK is the host, and
//! the host is the only writer of the log file.

use std::io::{BufRead, BufReader, Write};
use std::process::{ChildStdin, Stdio};
use std::time::Duration;

use futures::StreamExt as _;
use gpui_kit::*;

use crate::window_ipc::{ChildToHost, HostToChild};

/// A child process that owns the main window.
struct RunningChild {
    /// The write end of the pipe to the child. Dropping it tells the child
    /// its host is gone.
    stdin: Option<ChildStdin>,
}

/// What happened on the pipe or to the process.
enum Event {
    /// A message from the child.
    Message {
        /// Which child sent it; a message from a child that was replaced is
        /// ignored.
        generation: u64,
        /// The message itself.
        message: ChildToHost,
    },
    /// The child process ended.
    Exited {
        /// Which child ended.
        generation: u64,
        /// How it ended.
        status: std::io::Result<std::process::ExitStatus>,
    },
    /// The host finished starting the core for the child.
    CoreStarted {
        /// Which child asked for it.
        generation: u64,
        /// The request the child made.
        request: u64,
        /// The pid of the core, or why it did not start.
        result: Result<u32, String>,
    },
}

/// The supervision of the main-window process.
#[derive(Default)]
struct WindowProcess {
    /// The channel the reader and waiter threads send events on.
    events: Option<futures::channel::mpsc::UnboundedSender<Event>>,
    /// Which child is the current one.
    generation: u64,
    /// The current child, when it is running.
    child: Option<RunningChild>,
    /// Whether the host quits when the child exits (there is no tray icon to
    /// bring the window back from).
    quit_when_closed: bool,
    /// Whether a reload of the configuration is already scheduled.
    reload_scheduled: bool,
}

impl Global for WindowProcess {}

/// Sets the supervision up.
///
/// The host installs its report watcher here, so a new report read by the
/// host reaches the window process; the event loop of the host handles what
/// the child sends.
pub fn init(cx: &mut App) {
    let (sender, mut receiver) = futures::channel::mpsc::unbounded::<Event>();
    cx.default_global::<WindowProcess>().events = Some(sender);
    crate::features::ipok::watch_report(|cx, error| {
        let message = match error {
            Some(error) => HostToChild::IpReportFailed {
                error: error.to_string(),
            },
            None => HostToChild::IpReportChanged,
        };
        send_command(cx, &message);
    });
    // The host is the only reader of the traffic and the memory of the core:
    // every event that changes the state is handed to the window process over
    // the pipe, so the status bar, the cards and the curves of the window
    // follow the very sample and timestamp the host has.
    crate::features::core_stats::watch_events(|cx: &mut App, event| {
        if !is_running(cx) {
            return;
        }
        let message = crate::window_ipc::stats_command(event);
        let _ = send_command(cx, &message);
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        while let Some(event) = receiver.next().await {
            cx.update(|cx: &mut App| handle_event(event, cx));
        }
    })
    .detach();
}

/// Opens the main window, or brings it to the front.
///
/// Returns whether a child process is there to show the window: `false`
/// means it could not be started.
pub fn open_or_focus(cx: &mut App, show_report: bool) -> bool {
    let command = if show_report {
        HostToChild::ShowReport
    } else {
        HostToChild::Focus
    };
    if send_command(cx, &command) {
        return true;
    }
    spawn_child(cx, show_report)
}

/// Starts a new main-window process.
fn spawn_child(cx: &mut App, show_report: bool) -> bool {
    let executable = match std::env::current_exe() {
        Ok(executable) => executable,
        Err(error) => {
            crate::features::logging::error(
                "window",
                &format!("主窗口进程起不来（找不到程序路径）：{error}"),
            );
            return false;
        }
    };
    let mut command = std::process::Command::new(&executable);
    command.arg("--main-window");
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            crate::features::logging::error("window", &format!("主窗口进程起不来：{error}"));
            return false;
        }
    };
    let pid = child.id();
    let stdin = child.stdin.take();
    let stdout = child.stdout.take();
    let Some(sender) = cx.default_global::<WindowProcess>().events.clone() else {
        crate::features::logging::error("window", "主窗口进程的监督没有初始化，不启动它");
        let _ = child.kill();
        return false;
    };
    let generation = {
        let state = cx.default_global::<WindowProcess>();
        state.generation = state.generation.wrapping_add(1);
        state.generation
    };
    cx.default_global::<WindowProcess>().child = Some(RunningChild { stdin });
    if let Some(stdout) = stdout {
        let sender = sender.clone();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                let Ok(line) = line else {
                    break;
                };
                if let Some(message) = crate::window_ipc::parse_child_message(&line) {
                    if sender
                        .unbounded_send(Event::Message {
                            generation,
                            message,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            }
        });
    }
    // The exit is waited for on a thread of its own instead of being read
    // from the end of the pipe: a process the child starts inherits the pipe
    // and would keep it open after the child is gone.
    std::thread::spawn(move || {
        let status = child.wait();
        let _ = sender.unbounded_send(Event::Exited { generation, status });
    });
    crate::features::logging::info("window", &format!("主窗口进程已启动（pid {pid}）"));
    // The first command is sent once the child is there; before its window
    // exists the child remembers it.
    let first = if show_report {
        HostToChild::ShowReport
    } else {
        HostToChild::Focus
    };
    let _ = send_command(cx, &first);
    // The host is the only reader of the stats: with the child there it has
    // to read them even when neither the floating window, the menu bar speed
    // nor the panel shows them. It starts by telling the child where the
    // reader stands, so a window opened while the host is connected (or in
    // error) does not stay in the empty state until the next change.
    crate::app::sync_core_stats(cx);
    let status = crate::window_ipc::stats_status_command(
        &cx.default_global::<crate::features::core_stats::StatsReader>()
            .state,
    );
    if let Some(status) = status {
        let _ = send_command(cx, &status);
    }
    // The delays the panel measured stay in the board of the host: a window
    // that opens after a test gets them at once.
    let records = crate::features::node_latency::board::snapshot();
    if !records.is_empty() {
        let _ = send_command(cx, &HostToChild::Latency { records });
    }
    true
}

/// Sends one command to the main-window process.
///
/// Returns `false` when there is no child or the pipe does not take it.
pub fn send_command(cx: &mut App, command: &HostToChild) -> bool {
    let Ok(mut line) = serde_json::to_string(command) else {
        return false;
    };
    line.push('\n');
    let state = cx.default_global::<WindowProcess>();
    let Some(child) = state.child.as_mut() else {
        return false;
    };
    let Some(stdin) = child.stdin.as_mut() else {
        return false;
    };
    if stdin
        .write_all(line.as_bytes())
        .and_then(|_| stdin.flush())
        .is_err()
    {
        // The pipe is broken: the child is ending. The waiter thread reports
        // it, and a request to open the window starts a new child.
        child.stdin = None;
        return false;
    }
    true
}

/// Whether a main-window process is running.
pub fn is_running(cx: &mut App) -> bool {
    cx.default_global::<WindowProcess>().child.is_some()
}

/// Asks the main-window process to stop.
///
/// The stdin pipe is closed as well, so a child that cannot read its commands
/// anymore stops on the end of its input; the host is quitting.
pub fn request_quit(cx: &mut App) {
    let _ = send_command(cx, &HostToChild::Quit);
    let state = cx.default_global::<WindowProcess>();
    state.child = None;
    state.generation = state.generation.wrapping_add(1);
    state.quit_when_closed = false;
}

/// Makes the host quit when the main-window process exits.
///
/// Used when there is no tray icon: without it there is no way to open the
/// window again, so the program ends with the window, as it did before the
/// window had a process of its own.
pub fn quit_when_closed(cx: &mut App, quit: bool) {
    cx.default_global::<WindowProcess>().quit_when_closed = quit;
}

/// The user moved the floating window; the window process is the writer of the
/// configuration while it runs, so it is asked to keep the place.
pub fn save_floating_position(cx: &mut App, x: f32, y: f32) -> bool {
    if !is_running(cx) {
        return false;
    }
    send_command(
        cx,
        &HostToChild::FloatingMoved {
            x: x as f64,
            y: y as f64,
        },
    )
}

/// Hands the results the host measured to the main-window process.
///
/// The child merges them into its own copy of the board, so the pages show
/// the delays the panel measured. Returns `false` when there is no child or
/// nothing to send.
pub fn send_latency(
    cx: &mut App,
    records: &[crate::features::node_latency::board::Record],
) -> bool {
    if records.is_empty() || !is_running(cx) {
        return false;
    }
    send_command(
        cx,
        &HostToChild::Latency {
            records: records.to_vec(),
        },
    )
}

/// Does what an event of the child says.
fn handle_event(event: Event, cx: &mut App) {
    match event {
        Event::Message {
            generation,
            message,
        } => {
            if cx.default_global::<WindowProcess>().generation != generation {
                return;
            }
            match message {
                ChildToHost::Log {
                    level,
                    scope,
                    message,
                } => crate::features::logging::write_from_window(&level, &scope, &message),
                ChildToHost::SettingsChanged => schedule_reload(cx),
                ChildToHost::RefreshIpReport => crate::features::ipok::refresh(cx),
                ChildToHost::StartCore { request } => start_core_for_child(cx, request),
                ChildToHost::CoreRunning => schedule_reload(cx),
                ChildToHost::Latency { records } => {
                    crate::features::panel::groups::accept_records(cx, records);
                }
                ChildToHost::QuitForUpdate => {
                    // The new program is started by the window process once
                    // this host is gone; the core keeps running and the new
                    // program picks it up from its record.
                    crate::features::logging::info(
                        "window",
                        "程序已更新：宿主退出，由主窗口进程启动新版本",
                    );
                    cx.quit();
                }
                ChildToHost::QuitApp => {
                    crate::features::logging::info(
                        "window",
                        "主窗口进程要求退出程序，宿主一并退出",
                    );
                    crate::tray::quit_the_program(cx);
                }
            }
        }
        Event::Exited { generation, status } => {
            let current = cx.default_global::<WindowProcess>().generation;
            if current != generation {
                return;
            }
            let had_child = cx.default_global::<WindowProcess>().child.take().is_some();
            if !had_child {
                return;
            }
            match &status {
                Ok(status) if status.success() => {
                    crate::features::logging::info("window", "主窗口进程已退出");
                }
                Ok(status) => {
                    crate::features::logging::warn(
                        "window",
                        &format!("主窗口进程异常退出：{status}"),
                    );
                }
                Err(error) => {
                    crate::features::logging::warn(
                        "window",
                        &format!("等主窗口进程退出失败：{error}"),
                    );
                }
            }
            let quit_when_closed = cx.default_global::<WindowProcess>().quit_when_closed;
            if quit_when_closed {
                crate::tray::quit_the_program(cx);
                return;
            }
            // The main window is gone: the host stops reading the streams of
            // the core when nothing else shows them.
            crate::app::sync_core_stats(cx);
            // What the window held is gone with its process; the host gives
            // back whatever it held for it, and reads the configuration the
            // window may have written on its way out.
            crate::memory::give_back_later();
            schedule_reload(cx);
        }
        Event::CoreStarted {
            generation,
            request,
            result,
        } => {
            match &result {
                Ok(pid) => crate::features::logging::info(
                    "core",
                    &format!("宿主进程已启动内核（PID {pid}）"),
                ),
                Err(error) => crate::features::logging::warn(
                    "core",
                    &format!("宿主进程启动内核失败：{error}"),
                ),
            }
            if result.is_ok() {
                // The core runs now, so the system proxy points at it. The
                // window process no longer touches the system proxy itself.
                schedule_reload(cx);
            }
            let current = cx.default_global::<WindowProcess>().generation == generation;
            if current {
                send_command(cx, &HostToChild::CoreStarted { request, result });
            }
        }
    }
}

/// Starts the managed core for the window process, on a thread of its own.
///
/// The request came from a worker thread of the window process, so it may
/// block a moment without freezing what is drawn.
fn start_core_for_child(cx: &mut App, request: u64) {
    let generation = cx.default_global::<WindowProcess>().generation;
    let Some(sender) = cx.default_global::<WindowProcess>().events.clone() else {
        send_command(
            cx,
            &HostToChild::CoreStarted {
                request,
                result: Err("宿主的主窗口监督没有初始化".to_string()),
            },
        );
        return;
    };
    std::thread::spawn(move || {
        let result = host_start_managed_core();
        let _ = sender.unbounded_send(Event::CoreStarted {
            generation,
            request,
            result,
        });
    });
}

/// Starts the managed core in the host, so its output goes into the host's
/// log and it stays running when the main window is closed.
fn host_start_managed_core() -> Result<u32, String> {
    use crate::features::core_manager;
    let executable = core_manager::mihomo_path().map_err(|error| error.to_string())?;
    let data_dir = core_manager::app_data_dir().map_err(|error| error.to_string())?;
    let config = core_manager::runtime_config_path().map_err(|error| error.to_string())?;
    let pid_path = core_manager::pid_path().map_err(|error| error.to_string())?;
    let log_path = core_manager::log_path().map_err(|error| error.to_string())?;
    core_manager::process::start_managed(&executable, &data_dir, &config, &pid_path, &log_path)
}

/// Reloads the configuration once the burst of writes is over.
///
/// A slider or a form writes several settings in a row; reading the files
/// once, a moment later, keeps the host from touching the system proxy and
/// the tray for every one of them.
fn schedule_reload(cx: &mut App) {
    {
        let state = cx.default_global::<WindowProcess>();
        if state.reload_scheduled {
            return;
        }
        state.reload_scheduled = true;
    }
    cx.spawn(async move |cx: &mut AsyncApp| {
        cx.background_executor()
            .timer(Duration::from_millis(150))
            .await;
        cx.update(|cx| {
            cx.default_global::<WindowProcess>().reload_scheduled = false;
            reload_host_settings(cx);
        });
    })
    .detach();
}

/// Reads the configuration the window process wrote and brings the host in
/// step: tray, floating window, guards, logging, system proxy and stats.
fn reload_host_settings(cx: &mut App) {
    // The system proxy is touched only when a setting it depends on
    // changed: saving the size of the window on its way out must not ask the
    // system for the proxy again.
    let proxy_before = proxy_settings(cx);
    if let Err(error) = crate::features::application_config::reload(cx) {
        crate::features::logging::warn("config", &format!("宿主重读程序配置失败：{error}"));
    }
    if let Err(error) = crate::features::mihomo_config::reload(cx) {
        crate::features::logging::warn("config", &format!("宿主重读内核配置失败：{error}"));
    }
    crate::features::logging::apply_policy(cx);
    if proxy_before != proxy_settings(cx) {
        if let Err(error) = crate::features::system_proxy::refresh(cx) {
            crate::features::logging::warn("system-proxy", &format!("设置系统代理失败：{error}"));
            crate::features::panel::controls::report_error(
                cx,
                format!("设置系统代理失败：{error}"),
            );
        }
        crate::features::system_proxy::check_now(cx);
    }
    crate::features::panel::controls::settings_reloaded(cx);
    crate::floating_window::sync_with_setting(cx);
    // The stats are kept in step before the tray paints, so the speed on the
    // icon is drawn from the samples that are there.
    crate::app::sync_core_stats(cx);
    crate::tray::apply_settings(cx);
    cx.refresh_windows();
}

/// The settings the system proxy depends on.
#[derive(PartialEq)]
struct ProxySettings {
    enabled: bool,
    address: String,
    pac: bool,
    bypass: String,
    guard: bool,
    mixed_port: f64,
}

/// Reads the settings the system proxy depends on.
fn proxy_settings(cx: &App) -> ProxySettings {
    use crate::features::application_config::ApplicationSettings;
    use crate::features::mihomo_config::MihomoSettings;
    ProxySettings {
        enabled: ApplicationSettings::system_proxy(cx),
        address: ApplicationSettings::system_proxy_address(cx),
        pac: ApplicationSettings::system_proxy_pac(cx),
        bypass: ApplicationSettings::system_proxy_bypass(cx),
        guard: ApplicationSettings::system_proxy_guard(cx),
        mixed_port: cx.global::<MihomoSettings>().number_at("mixed-port"),
    }
}
