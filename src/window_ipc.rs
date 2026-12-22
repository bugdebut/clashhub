//! The messages between the host and the main-window process.
//!
//! The two processes are parent and child, so the pipe between them is the
//! child's standard input and standard output: one JSON object per line.
//! Nothing about the system (sockets, named pipes, paths) is involved, and the
//! same protocol is used on macOS, Windows and Linux.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use futures::StreamExt as _;
use gpui_kit::App;
use serde::{Deserialize, Serialize};

use crate::features::core_stats::traffic::{Memory, Traffic};
use crate::features::core_stats::{StatsEvent, StatsState};
use crate::features::node_latency::board::Record;

/// What the host tells the main-window process.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum HostToChild {
    /// Bring the main window to the front.
    Focus,
    /// Bring the main window to the front on the report card.
    ShowReport,
    /// The host has read a new report of the outgoing address.
    IpReportChanged,
    /// The host could not read a new report; the window shows why.
    IpReportFailed { error: String },
    /// The user moved the floating window; the host asks the window process,
    /// the only writer of the configuration while it runs, to save it.
    FloatingMoved { x: f64, y: f64 },
    /// The answer to [`ChildToHost::StartCore`].
    CoreStarted {
        /// The request this answers.
        request: u64,
        /// The pid of the core, or why it did not start.
        result: Result<u32, String>,
    },
    /// The host's stream of the traffic and the memory of the core is
    /// connected.
    StatsConnected,
    /// A sample of the traffic the host read; `time` is the second the host
    /// read it at, so both processes carry the same moment.
    StatsTraffic {
        up: u64,
        down: u64,
        up_total: u64,
        down_total: u64,
        time: u64,
    },
    /// A sample of the memory the host read.
    StatsMemory { inuse: u64, oslimit: u64, time: u64 },
    /// The panel of the menu bar icon switched the core to another mode.
    SetCoreMode { mode: String },
    /// The panel of the menu bar icon turned the TUN interface on or off.
    SetTunEnabled { enabled: bool },
    /// The panel of the menu bar icon turned the system proxy on or off.
    SetSystemProxy { enabled: bool },
    /// The panel of the menu bar icon asked for the core to be restarted.
    RestartCore,
    /// The host's stream of the stats broke; the window shows why.
    StatsError { reason: String },
    /// The delays of the shared board, for the window to show in its pages.
    Latency { records: Vec<Record> },
    /// Stop and exit.
    Quit,
}

/// What the main-window process tells the host.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ChildToHost {
    /// A line for the program's log; the host owns the log file.
    Log {
        level: String,
        scope: String,
        message: String,
    },
    /// The configuration file was written by this process.
    SettingsChanged,
    /// The user asked for a new report; only the host reads IPOK.
    RefreshIpReport,
    /// The application was asked to quit from the window process (macOS
    /// Cmd+Q or Dock quit): the host cleans up and quits too.
    QuitApp,
    /// Start the managed core. The host does it, because the output pipes of
    /// the core feed the log the host owns.
    StartCore {
        /// The request to answer with [`HostToChild::CoreStarted`].
        request: u64,
    },
    /// A core was started (for instance by the service); the host brings the
    /// system proxy and the PAC file in step.
    CoreRunning,
    /// The delays the window measured, for the panel of the host to show.
    Latency { records: Vec<Record> },
    /// The program replaced itself with a new version. The host quits without
    /// touching the core, and this process starts the new program once the
    /// host is gone.
    QuitForUpdate,
}

/// Reads one line from the main-window process.
pub(crate) fn parse_child_message(line: &str) -> Option<ChildToHost> {
    serde_json::from_str(line.trim()).ok()
}

/// Reads one line from the host.
pub(crate) fn parse_command(line: &str) -> Option<HostToChild> {
    serde_json::from_str(line.trim()).ok()
}

/// The message the host sends to the window for one event of the stats.
///
/// The host is the only reader of the streams of the core; every event that
/// changes the state is passed on to the window process so both processes
/// apply the same event with the same timestamp.
pub(crate) fn stats_command(event: &StatsEvent) -> HostToChild {
    match event {
        StatsEvent::Connected => HostToChild::StatsConnected,
        StatsEvent::Traffic(sample) => HostToChild::StatsTraffic {
            up: sample.up,
            down: sample.down,
            up_total: sample.up_total,
            down_total: sample.down_total,
            time: sample.time,
        },
        StatsEvent::Memory(sample) => HostToChild::StatsMemory {
            inuse: sample.inuse,
            oslimit: sample.oslimit,
            time: sample.time,
        },
        StatsEvent::Error(reason) => HostToChild::StatsError {
            reason: reason.clone(),
        },
    }
}

/// The event a message of the host carries, when it is one of the stats.
pub(crate) fn stats_event(command: &HostToChild) -> Option<StatsEvent> {
    match command {
        HostToChild::StatsConnected => Some(StatsEvent::Connected),
        HostToChild::StatsTraffic {
            up,
            down,
            up_total,
            down_total,
            time,
        } => Some(StatsEvent::Traffic(Traffic {
            up: *up,
            down: *down,
            up_total: *up_total,
            down_total: *down_total,
            time: *time,
        })),
        HostToChild::StatsMemory {
            inuse,
            oslimit,
            time,
        } => Some(StatsEvent::Memory(Memory {
            inuse: *inuse,
            oslimit: *oslimit,
            time: *time,
        })),
        HostToChild::StatsError { reason } => Some(StatsEvent::Error(reason.clone())),
        _ => None,
    }
}

/// Where the host stands right now, for a window process that has just
/// started.
///
/// The host only sends events that change the state, so a window opened while
/// the reader is already connected (or already in error) hears nothing until
/// the next change; this snapshot tells it at once. `None` when there is no
/// state to pass on yet.
pub(crate) fn stats_status_command(state: &StatsState) -> Option<HostToChild> {
    if let Some(reason) = state.error.as_ref() {
        Some(HostToChild::StatsError {
            reason: reason.clone(),
        })
    } else if state.running {
        Some(HostToChild::StatsConnected)
    } else {
        None
    }
}

/// The request number of the next [`start_managed_core`].
static NEXT_REQUEST: AtomicU64 = AtomicU64::new(1);

/// Whether the program starts the new version once the host is gone.
static RESTART_ON_HOST_GONE: AtomicBool = AtomicBool::new(false);

/// Hands the program over to the new version that was put in place.
///
/// The program that runs cannot replace itself cleanly while the host holds
/// the tray: the host quits (without stopping the core), the end of the pipe
/// tells this process the host is gone, and the new program is started then.
pub(crate) fn hand_over_to_new_program() {
    RESTART_ON_HOST_GONE.store(true, Ordering::SeqCst);
    crate::features::logging::info("app", "程序已更新，等宿主退出后启动新版本");
    send_to_host(&ChildToHost::QuitForUpdate);
}

/// Where a thread waiting for the host to start the core is answered.
type CoreStartSender = std::sync::mpsc::Sender<Result<u32, String>>;

/// The threads of the window process waiting for the host to start the core.
static CORE_START_WAITERS: OnceLock<Mutex<HashMap<u64, CoreStartSender>>> = OnceLock::new();

/// Asks the host to start the managed core and waits for its answer.
///
/// The core writes its log through the pipes of the process that started it,
/// and the log belongs to the host, so the host starts the core and keeps its
/// output. This runs on a worker thread of the window process.
pub(crate) fn start_managed_core() -> Result<u32, String> {
    let request = NEXT_REQUEST.fetch_add(1, Ordering::Relaxed);
    let (sender, receiver) = std::sync::mpsc::channel();
    CORE_START_WAITERS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .map_err(|_| "启动内核的请求队列坏了".to_string())?
        .insert(request, sender);
    send_to_host(&ChildToHost::StartCore { request });
    match receiver.recv_timeout(Duration::from_secs(60)) {
        Ok(result) => result,
        Err(_) => {
            if let Some(waiters) = CORE_START_WAITERS.get() {
                if let Ok(mut waiters) = waiters.lock() {
                    waiters.remove(&request);
                }
            }
            Err("宿主没有回答启动内核的请求".to_string())
        }
    }
}

/// Hands the answer of the host to the thread waiting for it.
fn deliver_core_result(request: u64, result: Result<u32, String>) {
    let waiter = CORE_START_WAITERS
        .get()
        .and_then(|waiters| waiters.lock().ok())
        .and_then(|mut waiters| waiters.remove(&request));
    if let Some(waiter) = waiter {
        let _ = waiter.send(result);
    }
}

/// The write end of the pipe to the host.
static OUTPUT: OnceLock<Mutex<std::io::Stdout>> = OnceLock::new();

/// Sends one message to the host.
///
/// The lock around standard output keeps the lines of the logger, the
/// configuration hook and the window itself from running into each other.
pub(crate) fn send_to_host(message: &ChildToHost) {
    let Ok(line) = serde_json::to_string(message) else {
        return;
    };
    let mut output = match OUTPUT.get_or_init(|| Mutex::new(std::io::stdout())).lock() {
        Ok(output) => output,
        Err(error) => error.into_inner(),
    };
    let _ = output.write_all(line.as_bytes());
    let _ = output.write_all(b"\n");
    let _ = output.flush();
}

/// Sets the main-window process up to talk to its host.
///
/// The logger, the configuration hook and the IP report hook all send through
/// the same pipe. The host sends its commands on standard input; the thread
/// that reads them wakes the GPUI loop through a channel.
pub fn init_child(cx: &mut App) {
    let _ = OUTPUT.get_or_init(|| Mutex::new(std::io::stdout()));
    crate::features::logging::init_window(cx, |level, scope, message| {
        send_to_host(&ChildToHost::Log {
            level: level.to_string(),
            scope: scope.to_string(),
            message: message.to_string(),
        });
    });
    crate::features::config_change::watch(|| {
        send_to_host(&ChildToHost::SettingsChanged);
    });
    crate::features::ipok::follow_host(|| {
        send_to_host(&ChildToHost::RefreshIpReport);
    });
    receive_commands(cx);
}

/// Reads the commands of the host and hands them to the GPUI loop.
fn receive_commands(cx: &mut App) {
    let (sender, mut receiver) = futures::channel::mpsc::unbounded::<HostToChild>();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        let mut reader = BufReader::new(stdin.lock());
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => {
                    // The host is gone. When the program replaced itself, the
                    // new version starts now that the old host has exited.
                    if RESTART_ON_HOST_GONE.swap(false, Ordering::SeqCst) {
                        if let Ok(executable) = std::env::current_exe() {
                            let _ = crate::features::core_manager::process::command_without_window(
                                &executable,
                            )
                            .spawn();
                        }
                        std::process::exit(0);
                    }
                    // There is nobody to show a window to.
                    let _ = sender.unbounded_send(HostToChild::Quit);
                    break;
                }
                Ok(_) => {
                    if let Some(command) = parse_command(&line) {
                        if sender.unbounded_send(command).is_err() {
                            break;
                        }
                    }
                }
                Err(_) => {
                    let _ = sender.unbounded_send(HostToChild::Quit);
                    break;
                }
            }
        }
    });
    cx.spawn(async move |cx: &mut gpui_kit::AsyncApp| {
        while let Some(command) = receiver.next().await {
            cx.update(|cx| handle_command(command, cx));
        }
    })
    .detach();
}

/// Does what a command of the host says.
fn handle_command(command: HostToChild, cx: &mut App) {
    if let Some(event) = stats_event(&command) {
        crate::features::core_stats::accept_relayed(cx, event);
        return;
    }
    match command {
        HostToChild::Focus => crate::main_window::focus(cx),
        HostToChild::ShowReport => crate::main_window::show_report(cx),
        HostToChild::IpReportChanged => {
            crate::features::ipok::reload_cache(cx);
        }
        HostToChild::IpReportFailed { error } => {
            crate::features::ipok::report_failed(cx, &error);
        }
        HostToChild::FloatingMoved { x, y } => {
            crate::features::application_config::ApplicationSettings::set_floating_window_position(
                cx, x as f32, y as f32,
            );
        }
        HostToChild::SetCoreMode { mode } => {
            if let Err(error) =
                crate::features::mihomo_config::MihomoSettings::set_live_text(cx, "mode", mode)
            {
                crate::features::logging::warn("panel", &format!("面板保存核心模式失败：{error}"));
            }
        }
        HostToChild::SetTunEnabled { enabled } => {
            if let Err(error) = crate::features::mihomo_config::MihomoSettings::set_live_bool(
                cx,
                "tun.enable",
                enabled,
            ) {
                crate::features::logging::warn("panel", &format!("面板保存 TUN 设置失败：{error}"));
            }
        }
        HostToChild::SetSystemProxy { enabled } => {
            crate::features::application_config::ApplicationSettings::set_system_proxy(cx, enabled);
        }
        HostToChild::RestartCore => crate::main_window::restart_core(cx),
        HostToChild::CoreStarted { request, result } => deliver_core_result(request, result),
        // The stats messages were handled above.
        HostToChild::StatsConnected
        | HostToChild::StatsTraffic { .. }
        | HostToChild::StatsMemory { .. }
        | HostToChild::StatsError { .. } => {}
        HostToChild::Latency { records } => crate::app::accept_latency_records(cx, records),
        HostToChild::Quit => crate::main_window::quit_from_host(cx),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_commands_travel_as_lines_the_other_side_reads() {
        let commands = [
            HostToChild::Focus,
            HostToChild::ShowReport,
            HostToChild::IpReportChanged,
            HostToChild::IpReportFailed {
                error: "站点要求稍后再读".to_string(),
            },
            HostToChild::FloatingMoved { x: 12.0, y: -4.0 },
            HostToChild::SetCoreMode {
                mode: "global".to_string(),
            },
            HostToChild::SetTunEnabled { enabled: true },
            HostToChild::SetSystemProxy { enabled: false },
            HostToChild::RestartCore,
            HostToChild::CoreStarted {
                request: 3,
                result: Ok(1234),
            },
            HostToChild::CoreStarted {
                request: 4,
                result: Err("内核未安装".to_string()),
            },
            HostToChild::StatsConnected,
            HostToChild::StatsTraffic {
                up: 120,
                down: 240,
                up_total: 1200,
                down_total: 2400,
                time: 1_700_000_000,
            },
            HostToChild::StatsMemory {
                inuse: 4096,
                oslimit: 0,
                time: 1_700_000_000,
            },
            HostToChild::StatsError {
                reason: "内核没开".to_string(),
            },
            HostToChild::Latency {
                records: vec![Record::measured("节点", 88, "经 mihomo 测速")],
            },
            HostToChild::Quit,
        ];
        for command in commands {
            let line = serde_json::to_string(&command).unwrap();
            assert_eq!(parse_command(&line), Some(command));
        }
    }

    #[test]
    fn the_messages_travel_as_lines_the_other_side_reads() {
        let messages = [
            ChildToHost::Log {
                level: "INFO".to_string(),
                scope: "window".to_string(),
                message: "主窗口进程启动".to_string(),
            },
            ChildToHost::SettingsChanged,
            ChildToHost::RefreshIpReport,
            ChildToHost::QuitApp,
            ChildToHost::StartCore { request: 7 },
            ChildToHost::CoreRunning,
            ChildToHost::Latency {
                records: vec![
                    Record::measured("节点", 88, "经 mihomo 测速"),
                    Record::failed("另一个", "节点不可达"),
                ],
            },
            ChildToHost::QuitForUpdate,
        ];
        for message in messages {
            let line = serde_json::to_string(&message).unwrap();
            assert_eq!(parse_child_message(&line), Some(message));
        }
    }

    #[test]
    fn a_line_that_is_not_a_message_is_ignored() {
        assert_eq!(parse_child_message("not json"), None);
        assert_eq!(parse_child_message(" {\"type\":\"unknown\"} "), None);
        assert_eq!(parse_command("some noise"), None);
    }

    /// Every event of the stats becomes one message of the pipe and comes
    /// back as the very same event, with the time the host read it.
    #[test]
    fn the_stats_events_travel_as_commands_and_back() {
        let events = [
            StatsEvent::Connected,
            StatsEvent::Traffic(Traffic {
                up: 120,
                down: 240,
                up_total: 1200,
                down_total: 2400,
                time: 1_700_000_000,
            }),
            StatsEvent::Memory(Memory {
                inuse: 4096,
                oslimit: 0,
                time: 1_700_000_001,
            }),
            StatsEvent::Error("内核没开".to_string()),
        ];
        for event in events {
            let command = stats_command(&event);
            let line = serde_json::to_string(&command).unwrap();
            let parsed = parse_command(&line).expect("the line reads back");
            assert_eq!(parsed, command);
            assert_eq!(stats_event(&parsed), Some(event));
        }
        assert_eq!(stats_event(&HostToChild::Focus), None);
        assert_eq!(stats_event(&HostToChild::Quit), None);
    }

    /// A window opened while the host is already connected, or already in
    /// error, is told so at once; an error wins over a running flag.
    #[test]
    fn the_status_snapshot_tells_a_new_window_where_the_host_stands() {
        let mut state = StatsState::default();
        assert_eq!(stats_status_command(&state), None);

        state.running = true;
        assert_eq!(
            stats_status_command(&state),
            Some(HostToChild::StatsConnected)
        );

        state.running = false;
        state.error = Some("内核没开".to_string());
        assert_eq!(
            stats_status_command(&state),
            Some(HostToChild::StatsError {
                reason: "内核没开".to_string(),
            })
        );

        // A running flag left over from a previous stream does not hide the
        // reason the stream is down.
        state.running = true;
        assert_eq!(
            stats_status_command(&state),
            Some(HostToChild::StatsError {
                reason: "内核没开".to_string(),
            })
        );
    }
}
