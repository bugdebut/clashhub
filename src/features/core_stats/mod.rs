//! What the core reports about itself: the connections, the traffic and the
//! memory.
//!
//! The core pushes all three over its WebSocket interface:
//!
//! - `GET /connections?interval=1000` — a snapshot of the active connections,
//!   every second
//! - `GET /traffic` — the rate of the traffic, every second
//! - `GET /memory` — the memory the core takes, every second
//!
//! See <https://wiki.metacubex.one/api/>. The shapes of the answers are in
//! [`connections`] and [`traffic`]; the readers that keep them up to date are
//! in this module.

pub mod connections;
pub mod traffic;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use gpui_kit::{App, AsyncApp, Global, Task};

use crate::features::core_ws::ws;

use self::connections::{Connection, Snapshot};
use self::traffic::{Memory, Traffic};

/// The path of the connections interface, with the interval it pushes at.
pub const CONNECTIONS_PATH: &str = "/connections?interval=1000";

/// The path of the traffic interface.
pub const TRAFFIC_PATH: &str = "/traffic";

/// The path of the memory interface.
pub const MEMORY_PATH: &str = "/memory";

/// How long the reader waits before it connects to the core again.
///
/// The core drops the connection when it reloads its configuration, which the
/// program does whenever a subscription changes.
const RETRY_DELAY: Duration = Duration::from_secs(2);

/// How many samples of the traffic and of the memory are kept.
///
/// The core sends one sample a second, so this is a bit over two minutes —
/// long enough to see a pattern, short enough to draw.
pub const MAX_SAMPLES: usize = 120;

/// How many connections that are gone are kept.
///
/// The list of the closed connections is only there to be looked at, so a few
/// hundred of them are enough; the oldest ones are dropped when there are
/// more.
pub const MAX_CLOSED_CONNECTIONS: usize = 500;

/// The rate under which the always-on displays show nothing.
///
/// An idle machine still has the heartbeat of its own programs going through
/// the core, a few hundred bytes a second, and those change every second. The
/// menu bar writes everything under a kilobyte a second as `0B` so that the
/// picture is not drawn again every second for a number nobody reads
/// (`docs/plans/menu-bar-speed-energy.md`); the floating window uses the same
/// floor so that the two numbers agree
/// (`docs/plans/floating-window-speed-floor.md`).
pub const SHOWN_RATE_FLOOR: u64 = 1024;

/// The rate the always-on displays show: zero below [`SHOWN_RATE_FLOOR`].
pub fn shown_rate(bytes: u64) -> u64 {
    if bytes < SHOWN_RATE_FLOOR {
        0
    } else {
        bytes
    }
}

/// The state of the connections of the core.
#[derive(Clone, Debug, Default)]
pub struct ConnectionsState {
    /// The active connections, newest first.
    pub connections: Vec<Connection>,
    /// The connections that are gone, newest first.
    ///
    /// The core only reports the connections that are open, so a connection
    /// that is not in the snapshot any more is closed.
    pub closed: Vec<Connection>,
    /// How much was downloaded since the core started.
    pub download_total: u64,
    /// How much was uploaded since the core started.
    pub upload_total: u64,
    /// How much memory the core takes.
    pub memory: u64,
    /// Whether the core is connected.
    pub running: bool,
    /// Why the connection is not there.
    pub error: Option<String>,
}

impl ConnectionsState {
    /// Puts a new snapshot in place of the old one.
    ///
    /// The newest connection is first, so the list reads from the top down in
    /// the order the connections were made.
    pub fn apply(&mut self, snapshot: Snapshot) {
        let mut connections = snapshot.connections;
        connections.sort_by(|left, right| right.start.cmp(&left.start));

        // The core only reports the connections that are open, so every
        // connection that is not in the new snapshot any more is closed.
        let open: HashSet<&str> = connections
            .iter()
            .map(|connection| connection.id.as_str())
            .collect();
        let gone: Vec<Connection> = self
            .connections
            .iter()
            .filter(|connection| !open.contains(connection.id.as_str()))
            .cloned()
            .collect();
        if !gone.is_empty() {
            self.closed.extend(gone);
            // The newest closed connection is first, the same way the active
            // ones are.
            self.closed
                .sort_by(|left, right| right.start.cmp(&left.start));
            // The oldest ones are dropped when there are too many.
            self.closed.truncate(MAX_CLOSED_CONNECTIONS);
        }

        self.connections = connections;
        self.download_total = snapshot.download_total;
        self.upload_total = snapshot.upload_total;
        self.memory = snapshot.memory;
    }
}

/// The state of the traffic and of the memory of the core.
#[derive(Clone, Debug, Default)]
pub struct StatsState {
    /// The samples of the traffic, oldest first.
    pub traffic: Vec<Traffic>,
    /// The samples of the memory, oldest first.
    pub memory: Vec<Memory>,
    /// Whether the core is connected.
    pub running: bool,
    /// Why the connection is not there.
    pub error: Option<String>,
}

impl StatsState {
    /// Adds a sample of the traffic, dropping the oldest one when there are too
    /// many.
    pub fn push_traffic(&mut self, sample: Traffic) {
        self.traffic.push(sample);
        if self.traffic.len() > MAX_SAMPLES {
            let extra = self.traffic.len() - MAX_SAMPLES;
            self.traffic.drain(..extra);
        }
    }

    /// Adds a sample of the memory, dropping the oldest one when there are too
    /// many.
    pub fn push_memory(&mut self, sample: Memory) {
        self.memory.push(sample);
        if self.memory.len() > MAX_SAMPLES {
            let extra = self.memory.len() - MAX_SAMPLES;
            self.memory.drain(..extra);
        }
    }

    /// Puts what the reader sent in place, and says whether anything changed.
    ///
    /// An error the reader repeats every two seconds while the core is not
    /// there is not news, so it does not count as a change.
    pub fn apply(&mut self, event: StatsEvent) -> bool {
        match event {
            StatsEvent::Connected => {
                if self.running && self.error.is_none() {
                    return false;
                }
                self.running = true;
                self.error = None;
                true
            }
            StatsEvent::Traffic(sample) => {
                self.push_traffic(sample);
                true
            }
            StatsEvent::Memory(sample) => {
                self.push_memory(sample);
                true
            }
            StatsEvent::Error(reason) => {
                if !self.running && self.error.as_deref() == Some(reason.as_str()) {
                    return false;
                }
                self.running = false;
                self.error = Some(reason);
                true
            }
        }
    }
}

/// What the reader of the connections reports.
pub enum ConnectionEvent {
    /// The core answered the handshake.
    Connected,
    /// A snapshot arrived.
    Snapshot(Snapshot),
    /// The connection is gone.
    Error(String),
}

/// What the reader of the traffic and of the memory reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatsEvent {
    /// The core answered the handshake.
    Connected,
    /// A sample of the traffic arrived.
    Traffic(Traffic),
    /// A sample of the memory arrived.
    Memory(Memory),
    /// The connection is gone.
    Error(String),
}

/// The reader of the connections of the core, shared by the whole program.
///
/// The main window can be closed and opened again, and every window has an
/// application state of its own. The connections belong to the program and not
/// to a window: the newest window takes the reader over from the one before,
/// so there is only ever one connection to the core.
#[derive(Default)]
pub struct ConnectionsReader {
    /// The connections and the state of the stream.
    pub state: ConnectionsState,
    /// The task that reads the stream.
    ///
    /// Replacing it cancels the task before it.
    pub task: Option<Task<()>>,
    /// Asks the thread that reads the stream to stop.
    pub stop: Option<Arc<AtomicBool>>,
}

impl Global for ConnectionsReader {}

impl ConnectionsReader {
    /// Starts reading the connections of the core.
    ///
    /// The reader of the window before is stopped first, so the core is only
    /// asked once. The thread that reads them blocks on the core, so it is told
    /// to stop rather than waited for.
    ///
    /// The returned receiver carries what the core sends.
    pub fn start(&mut self, config_path: PathBuf) -> Receiver<ConnectionEvent> {
        self.stop_reader();

        let (sender, receiver) = channel::<ConnectionEvent>();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_for_thread = Arc::clone(&stop);

        std::thread::spawn(move || {
            // The core drops the connection when it reloads its configuration,
            // so the reader connects again and again until it is told to stop.
            // The address of the controller is read again every time, because
            // the core can be restarted and listen somewhere else than before.
            loop {
                if stop_for_thread.load(Ordering::Relaxed) {
                    return;
                }
                let controller =
                    match crate::features::mihomo_controller::read_controller(&config_path) {
                        Ok(controller) => controller,
                        Err(reason) => {
                            let _ = sender.send(ConnectionEvent::Error(reason));
                            if wait_before_retry(&stop_for_thread) {
                                return;
                            }
                            continue;
                        }
                    };
                let mut socket = match ws::connect(&controller, CONNECTIONS_PATH) {
                    Ok(socket) => socket,
                    Err(reason) => {
                        let _ = sender.send(ConnectionEvent::Error(reason));
                        if wait_before_retry(&stop_for_thread) {
                            return;
                        }
                        continue;
                    }
                };
                if sender.send(ConnectionEvent::Connected).is_err() {
                    return;
                }
                loop {
                    if stop_for_thread.load(Ordering::Relaxed) {
                        return;
                    }
                    match socket.next_message() {
                        Ok(ws::Message::Text(text)) => {
                            match connections::parse_snapshot(&text) {
                                Ok(snapshot) => {
                                    if sender.send(ConnectionEvent::Snapshot(snapshot)).is_err() {
                                        return;
                                    }
                                }
                                // A snapshot that cannot be read is dropped:
                                // the next one comes a second later.
                                Err(_) => continue,
                            }
                        }
                        Ok(ws::Message::Pending) => continue,
                        Ok(ws::Message::Closed) => {
                            let _ =
                                sender.send(ConnectionEvent::Error("内核关闭了连接".to_string()));
                            break;
                        }
                        Err(reason) => {
                            let _ = sender.send(ConnectionEvent::Error(reason));
                            break;
                        }
                    }
                }
                if wait_before_retry(&stop_for_thread) {
                    return;
                }
            }
        });

        self.stop = Some(stop);
        receiver
    }

    /// Asks the thread that reads the connections to stop.
    pub fn stop_reader(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

/// The reader of the traffic and of the memory of the core, shared by the
/// whole program.
///
/// The traffic and the memory come over two streams ✓, each read by a thread
/// of its own ✓, so the memory can be switched on and off ✓ without the
/// traffic stopping ✓.
#[derive(Default)]
pub struct StatsReader {
    /// The samples and the state of the streams.
    pub state: StatsState,
    /// When the windows of this process were drawn last for a sample.
    ///
    /// The host paces the pictures of its windows by it, and the main-window
    /// process paces its own by the same rule.
    pub last_paint: Option<Instant>,
    /// The task that reads the streams.
    ///
    /// Replacing it cancels the task before it.
    pub task: Option<Task<()>>,
    /// The sender the threads send what they read to.
    ///
    /// It is kept ✓, so the memory can be read later ✓ without the traffic
    /// stopping ✓ — the samples of both go into the same channel ✓.
    sender: Option<Sender<StatsEvent>>,
    /// Asks the thread that reads the traffic to stop.
    traffic_stop: Option<Arc<AtomicBool>>,
    /// Asks the thread that reads the memory to stop.
    memory_stop: Option<Arc<AtomicBool>>,
    /// Whether the memory of the core is being read as well as its traffic.
    pub memory: bool,
}

impl Global for StatsReader {}

impl StatsReader {
    /// Starts reading the traffic of the core, and its memory when `memory`
    /// says so.
    ///
    /// The memory is only read while something shows it: the menu bar and the
    /// floating window show the speed alone, so one stream is enough for them.
    ///
    /// The returned receiver carries what the core sends.
    pub fn start(&mut self, config_path: PathBuf, memory: bool) -> Receiver<StatsEvent> {
        let (sender, receiver) = channel::<StatsEvent>();
        // The sender is kept ✓: the memory may be read later ✓, and it has to
        // reach the same channel ✓.
        self.sender = Some(sender.clone());
        self.read_traffic(&config_path, sender.clone());
        if memory {
            self.read_memory(&config_path, sender);
        }
        receiver
    }

    /// Starts reading the traffic of the core.
    ///
    /// The thread of its own ✓ stops when it is told to ✓; it connects again
    /// when the core is not there ✓, so the core may be restarted ✓.
    fn read_traffic(&mut self, config_path: &Path, sender: Sender<StatsEvent>) {
        if self.traffic_stop.is_some() {
            // The traffic is being read already ✓.
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.traffic_stop = Some(Arc::clone(&stop));
        read_stream(config_path.to_path_buf(), TRAFFIC_PATH, sender, stop);
    }

    /// Starts reading the memory of the core.
    ///
    /// The traffic keeps coming ✓: the two streams are two threads ✓, and
    /// each is told to stop on its own ✓.
    fn read_memory(&mut self, config_path: &Path, sender: Sender<StatsEvent>) {
        if self.memory_stop.is_some() {
            // The memory is being read already ✓.
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.memory_stop = Some(Arc::clone(&stop));
        read_stream(config_path.to_path_buf(), MEMORY_PATH, sender, stop);
    }

    /// Asks the threads that read the streams to stop.
    pub fn stop_reader(&mut self) {
        if let Some(stop) = self.traffic_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
        if let Some(stop) = self.memory_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

/// Reads one stream of the core in a thread of its own.
///
/// The thread gives up when it is told to stop ✓; it connects again when the
/// core is not there ✓, so the core may be restarted ✓.
fn read_stream(
    config_path: PathBuf,
    path: &'static str,
    sender: Sender<StatsEvent>,
    stop: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        loop {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            // The address of the controller is read again every time:
            // the core can be restarted, and it may listen somewhere
            // else than before.
            let controller = match crate::features::mihomo_controller::read_controller(&config_path)
            {
                Ok(controller) => controller,
                Err(reason) => {
                    let _ = sender.send(StatsEvent::Error(reason));
                    if wait_before_retry(&stop) {
                        return;
                    }
                    continue;
                }
            };
            let mut socket = match ws::connect(&controller, path) {
                Ok(socket) => socket,
                Err(reason) => {
                    let _ = sender.send(StatsEvent::Error(reason));
                    if wait_before_retry(&stop) {
                        return;
                    }
                    continue;
                }
            };
            if sender.send(StatsEvent::Connected).is_err() {
                return;
            }
            loop {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                match socket.next_message() {
                    Ok(ws::Message::Text(text)) => {
                        let event = match path {
                            TRAFFIC_PATH => {
                                traffic::parse_traffic(&text).map(StatsEvent::Traffic).ok()
                            }
                            _ => traffic::parse_memory(&text).map(StatsEvent::Memory).ok(),
                        };
                        // A sample that cannot be read is dropped: the
                        // next one comes a second later.
                        if let Some(event) = event {
                            if sender.send(event).is_err() {
                                return;
                            }
                        }
                    }
                    Ok(ws::Message::Pending) => continue,
                    Ok(ws::Message::Closed) => {
                        let _ = sender.send(StatsEvent::Error("内核关闭了连接".to_string()));
                        break;
                    }
                    Err(reason) => {
                        let _ = sender.send(StatsEvent::Error(reason));
                        break;
                    }
                }
            }
            if wait_before_retry(&stop) {
                return;
            }
        }
    });
}

/// How often the windows may be repainted for the samples of the core.
///
/// The two streams send a sample a second each; the windows are repainted at
/// most once a second, so they follow the samples without drawing twice for
/// every second. This is the interval while a window draws the traffic as a
/// curve.
const REPAINT: Duration = Duration::from_millis(1000);

/// How often the windows are repainted when nothing in them draws a curve.
///
/// A new picture costs the system several milliseconds whatever is in it. On
/// this machine a window of the framework that writes two numbers costs about
/// six milliseconds per picture, and the size of the window hardly matters —
/// the price is the new picture, not the drawing. The floating window and the
/// icon of the menu bar of macOS are windows of the system that follow every
/// sample on their own, so this only paces the windows of the framework.
const REPAINT_SLOW: Duration = Duration::from_millis(2000);

/// How often the windows are repainted right now.
fn repaint_interval(drawn_as_a_curve: bool) -> Duration {
    if drawn_as_a_curve {
        REPAINT
    } else {
        REPAINT_SLOW
    }
}

/// What the host does with an event that changed the state of the stats.
type EventWatcher = Box<dyn Fn(&mut App, &StatsEvent) + Send + std::marker::Sync>;

/// The forwarder the host registered for the window process.
static EVENT_WATCHER: OnceLock<EventWatcher> = OnceLock::new();

/// Registers what to do with every event that changes the state.
///
/// The host registers the forwarder that writes the samples into the pipe of
/// the main-window process; this feature knows nothing about that process.
/// Only the first registration is kept.
pub fn watch_events(callback: impl Fn(&mut App, &StatsEvent) + Send + std::marker::Sync + 'static) {
    let _ = EVENT_WATCHER.set(Box::new(callback));
}

/// Hands an event that changed the state to the registered forwarder.
fn notify_watcher(cx: &mut App, event: &StatsEvent) {
    if let Some(callback) = EVENT_WATCHER.get() {
        callback(cx, event);
    }
}

/// Whether a sample is due for a new picture of the windows.
fn refresh_due(last: Option<Instant>, now: Instant, interval: Duration) -> bool {
    last.is_none_or(|last| now.saturating_duration_since(last) >= interval)
}

/// Redraws the windows of this process when the time for a new picture is
/// due.
///
/// The host and the main-window process both pace their pictures through
/// here: the curves get one every second, plain numbers one every other
/// second. Each process keeps its own time.
fn refresh_if_due(cx: &mut App) {
    let now = Instant::now();
    let due = {
        // The main window and the panel draw the traffic as a curve.
        let drawn_as_a_curve = crate::app::traffic_is_drawn_as_a_curve(cx);
        let interval = repaint_interval(drawn_as_a_curve);
        let reader = cx.default_global::<StatsReader>();
        let due = refresh_due(reader.last_paint, now, interval);
        if due {
            reader.last_paint = Some(now);
        }
        due
    };
    if due {
        // Only the windows of this process are asked for a new picture; the
        // host reading for the main-window process alone, with neither the
        // floating window nor the panel open, has nothing of its own to draw.
        let shows = crate::main_window::is_open(cx)
            || crate::panel::is_open(cx)
            || crate::floating_window::is_open(cx);
        if shows {
            // The panel shows the traffic and the memory as well, so every
            // window of this process is refreshed.
            cx.refresh_windows();
        }
    }
}

/// Carries what the reader sends into the state of the program.
///
/// The task belongs to the application and not to a window: the icon of the
/// menu bar, the panel and the floating window show the speed while the main
/// window is closed, so the samples have to keep coming when there is no window
/// at all. It only ends when the program does.
///
/// The samples come over a channel of `futures`, so nothing wakes the
/// program between two samples. Every event that changes the state is passed
/// on to the registered watcher, which hands it to the main-window process.
pub fn carry(
    mut samples: futures::channel::mpsc::UnboundedReceiver<StatsEvent>,
    cx: &mut App,
) -> Task<()> {
    use futures::StreamExt as _;

    cx.spawn(async move |cx: &mut AsyncApp| {
        let cx = cx.clone();
        while let Some(event) = samples.next().await {
            // The event is cloned only because the forwarder needs it after
            // the state took it over; a sample is a handful of numbers.
            let forward = event.clone();
            let mut changed = false;
            cx.update(|cx| {
                let reader = cx.default_global::<StatsReader>();
                changed = reader.state.apply(event);
            });
            if !changed {
                continue;
            }
            // The floating window and the icon of the menu bar of macOS are
            // windows of the system: writing the two numbers into the window
            // costs about a tenth of a millisecond and drawing the icon a few
            // milliseconds, so both follow every sample on the same beat
            // instead of waiting for the picture the windows of the framework
            // are given below. Each writes only when what it shows has
            // changed.
            cx.update(|cx: &mut App| {
                crate::floating_window::paint_the_numbers(cx);
                crate::tray::paint_the_speed(cx);
                notify_watcher(cx, &forward);
                refresh_if_due(cx);
            });
        }
    })
}

/// Takes one event relayed by the host into the state of the main window.
///
/// The host is the only reader of the streams when the main window has a
/// process of its own; the window applies the very same events the host
/// applied and paces its pictures by the same rule, so the status bar, the
/// cards and the curves follow the sample the host shows.
pub fn accept_relayed(cx: &mut App, event: StatsEvent) {
    let changed = {
        let reader = cx.default_global::<StatsReader>();
        reader.state.apply(event)
    };
    if !changed {
        return;
    }
    // The floating window and the menu bar icon belong to the host; there is
    // nothing to paint here before the windows of the framework are refreshed.
    refresh_if_due(cx);
}

/// Starts reading the traffic and the memory of the core, for the whole
/// program.
///
/// The core is only asked once ✓: the streams are already being read ✓
/// then nothing is done ✓. Reading is asked for when something shows the
/// traffic or the memory: the main window, the panel, the floating window or
/// the speed on the icon of the menu bar. While none of them is there nothing
/// is read, so nothing wakes the program up.
pub fn start(cx: &mut App, memory: bool) {
    if cx.default_global::<StatsReader>().task.is_some() {
        // The streams are already being read.
        return;
    }
    // A fresh stream has not connected yet. The samples that are there stay
    // for the cards, but the state of the old connection is not news any
    // more; otherwise a window opened now would be told it is connected when
    // it is not.
    {
        let reader = cx.default_global::<StatsReader>();
        reader.last_paint = None;
        reader.state.running = false;
        reader.state.error = None;
    }
    let Ok(config_path) = crate::features::core_manager::runtime_config_path() else {
        let event = StatsEvent::Error("找不到内核的运行配置".to_string());
        let changed = {
            let reader = cx.default_global::<StatsReader>();
            reader.state.apply(event.clone())
        };
        if changed {
            notify_watcher(cx, &event);
        }
        return;
    };
    let receiver = cx
        .default_global::<StatsReader>()
        .start(config_path, memory);
    // A thread waits for the next sample and hands it over, so nothing wakes
    // the program between two samples.
    let (sender, samples) = futures::channel::mpsc::unbounded::<StatsEvent>();
    std::thread::spawn(move || {
        while let Ok(event) = receiver.recv() {
            if sender.unbounded_send(event).is_err() {
                return;
            }
        }
    });
    let task = carry(samples, cx);
    let reader = cx.default_global::<StatsReader>();
    reader.task = Some(task);
    reader.memory = memory;
}

/// Stops reading the traffic and the memory of the core.
///
/// The threads are told to stop ✓; what was read stays ✓, so whoever shows it
/// again sees the last numbers ✓ instead of an empty card ✓.
pub fn stop(cx: &mut App) {
    let reader = cx.default_global::<StatsReader>();
    reader.task = None;
    reader.stop_reader();
    // The channel is closed ✓, so the thread that hands the samples over ends ✓.
    reader.sender = None;
    reader.memory = false;
}

/// Keeps the reader in step with what shows the traffic and the memory.
///
/// `memory` says whether something shows the memory of the core as well. The
/// memory is read and stopped on its own ✓, so the traffic keeps coming ✓ and
/// what was read is not thrown away ✓.
pub fn sync(cx: &mut App, wanted: bool, memory: bool) {
    let (reading, reading_memory) = {
        let reader = cx.default_global::<StatsReader>();
        (reader.task.is_some(), reader.memory)
    };
    match what_to_do(reading, reading_memory, wanted, memory) {
        Sync::Nothing => {}
        Sync::Start => start(cx, memory),
        Sync::StartMemory => start_memory(cx),
        Sync::StopMemory => stop_memory(cx),
        Sync::Stop => stop(cx),
    }
}

/// What the reader has to do when what shows the traffic and the memory
/// changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sync {
    /// Nothing has to change.
    Nothing,
    /// The streams have to be read from the start.
    Start,
    /// The memory has to be read as well ✓; the traffic keeps coming ✓.
    StartMemory,
    /// The memory is not needed any more ✓; the traffic keeps coming ✓.
    StopMemory,
    /// The streams have to be stopped.
    Stop,
}

/// What the reader has to do ✓, given what is read now ✓ and what is wanted ✓.
fn what_to_do(reading: bool, reading_memory: bool, wanted: bool, memory: bool) -> Sync {
    match (wanted, reading) {
        (false, true) => Sync::Stop,
        (false, false) => Sync::Nothing,
        (true, false) => Sync::Start,
        (true, true) => {
            if memory == reading_memory {
                Sync::Nothing
            } else if memory {
                Sync::StartMemory
            } else {
                Sync::StopMemory
            }
        }
    }
}

/// Starts reading the memory of the core, without disturbing the traffic.
fn start_memory(cx: &mut App) {
    let Ok(config_path) = crate::features::core_manager::runtime_config_path() else {
        return;
    };
    let reader = cx.default_global::<StatsReader>();
    let Some(sender) = reader.sender.clone() else {
        // Nothing is being read, so there is no channel to read into.
        return;
    };
    reader.read_memory(&config_path, sender.clone());
    reader.memory = true;
    // The core is asked once what it takes of memory right now ✓, so the
    // number is there at once ✓ instead of a second later ✓.
    fetch_the_memory_once(config_path, sender);
}

/// Stops reading the memory of the core; the traffic keeps coming.
fn stop_memory(cx: &mut App) {
    let reader = cx.default_global::<StatsReader>();
    if let Some(stop) = reader.memory_stop.take() {
        stop.store(true, Ordering::Relaxed);
    }
    reader.memory = false;
}

/// Asks the core once what it takes of memory right now.
///
/// The websocket of the memory sends a sample every second ✓; this is asked
/// once when the stream is opened ✓, so the number is there at once ✓.
/// A core that does not answer is no problem ✓: the websocket brings the
/// number a second later ✓.
fn fetch_the_memory_once(config_path: PathBuf, sender: Sender<StatsEvent>) {
    std::thread::spawn(move || {
        let Ok(controller) = crate::features::mihomo_controller::read_controller(&config_path)
        else {
            return;
        };
        let Ok(body) = crate::features::mihomo_controller::fetch_memory(&controller) else {
            return;
        };
        if let Ok(memory) = traffic::parse_memory(&body) {
            let _ = sender.send(StatsEvent::Memory(memory));
        }
    });
}

/// Waits a little before the reader connects again.
///
/// Returns whether the reader was told to stop while it waited.
fn wait_before_retry(stop: &AtomicBool) -> bool {
    for _ in 0..RETRY_DELAY.as_millis() / 100 {
        if stop.load(Ordering::Relaxed) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    stop.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::{
        refresh_due, repaint_interval, shown_rate, ConnectionsState, StatsState,
        MAX_CLOSED_CONNECTIONS, MAX_SAMPLES, REPAINT, REPAINT_SLOW,
    };
    use crate::features::core_stats::connections::Snapshot;
    use crate::features::core_stats::traffic::{Memory, Traffic};
    use std::time::{Duration, Instant};

    fn connection(start: &str) -> crate::features::core_stats::connections::Connection {
        crate::features::core_stats::connections::Connection {
            id: start.to_string(),
            start: start.to_string(),
            ..Default::default()
        }
    }

    /// The menu bar and the floating window show nothing under a kilobyte a
    /// second, and the same rate from there on.
    #[test]
    fn a_rate_below_a_kilobyte_is_nothing_for_the_always_on_displays() {
        assert_eq!(shown_rate(0), 0);
        assert_eq!(shown_rate(1), 0);
        assert_eq!(shown_rate(1023), 0);
        assert_eq!(shown_rate(1024), 1024);
        assert_eq!(shown_rate(1024 * 1024), 1024 * 1024);
    }

    #[test]
    fn the_newest_connection_is_first() {
        let mut state = ConnectionsState::default();
        state.apply(Snapshot {
            connections: vec![
                connection("2026-11-10T09:00:00Z"),
                connection("2026-11-10T09:30:00Z"),
            ],
            ..Default::default()
        });
        let starts: Vec<&str> = state
            .connections
            .iter()
            .map(|connection| connection.start.as_str())
            .collect();
        assert_eq!(starts, vec!["2026-11-10T09:30:00Z", "2026-11-10T09:00:00Z"]);
    }

    /// The core only reports the connections that are open, so a connection
    /// that is not in the snapshot any more is closed.
    #[test]
    fn a_connection_that_is_gone_is_closed() {
        let mut state = ConnectionsState::default();
        state.apply(Snapshot {
            connections: vec![
                connection("2026-11-10T09:00:00Z"),
                connection("2026-11-10T09:30:00Z"),
            ],
            ..Default::default()
        });
        state.apply(Snapshot {
            connections: vec![connection("2026-11-10T09:30:00Z")],
            ..Default::default()
        });
        assert_eq!(state.connections.len(), 1, "the open one stays");
        assert_eq!(state.closed.len(), 1, "the one that is gone is closed");
        assert_eq!(state.closed[0].id, "2026-11-10T09:00:00Z");
    }

    /// The list of the closed connections does not grow for ever: the oldest
    /// ones are dropped when there are too many.
    #[test]
    fn the_oldest_closed_connections_are_dropped() {
        let mut state = ConnectionsState::default();
        let connections: Vec<_> = (0..MAX_CLOSED_CONNECTIONS + 10)
            .map(|number| connection(&format!("{number:06}")))
            .collect();
        state.apply(Snapshot {
            connections,
            ..Default::default()
        });
        state.apply(Snapshot::default());
        assert_eq!(state.closed.len(), MAX_CLOSED_CONNECTIONS);
        assert_eq!(
            state.closed.first().unwrap().id,
            "000509",
            "the newest is first"
        );
        assert_eq!(
            state.closed.last().unwrap().id,
            "000010",
            "the oldest are gone"
        );
    }

    #[test]
    fn a_snapshot_puts_the_totals_in_place() {
        let mut state = ConnectionsState::default();
        state.apply(Snapshot {
            connections: Vec::new(),
            download_total: 100,
            upload_total: 50,
            memory: 4096,
        });
        assert_eq!(state.download_total, 100);
        assert_eq!(state.upload_total, 50);
        assert_eq!(state.memory, 4096);
    }

    /// What the reader sends goes into the state, and the same error twice is
    /// not news.
    #[test]
    fn what_the_reader_sends_goes_into_the_state() {
        let mut state = StatsState::default();
        assert!(state.apply(super::StatsEvent::Traffic(Traffic {
            up: 3,
            down: 4,
            ..Default::default()
        })));
        assert_eq!(
            state.traffic.last().map(|sample| (sample.up, sample.down)),
            Some((3, 4))
        );

        assert!(state.apply(super::StatsEvent::Error("内核没开".to_string())));
        assert!(!state.running);
        assert_eq!(state.error.as_deref(), Some("内核没开"));
        // The reader says the same thing every two seconds while the core is
        // not there.
        assert!(!state.apply(super::StatsEvent::Error("内核没开".to_string())));

        assert!(state.apply(super::StatsEvent::Connected));
        assert!(state.running);
        assert!(state.error.is_none());
        assert!(!state.apply(super::StatsEvent::Connected));
    }

    /// A curve gets a picture every second; two numbers are given one every
    /// other second, because a new picture is paid for whatever it shows.
    #[test]
    fn the_curve_gets_a_picture_more_often_than_two_numbers() {
        assert_eq!(repaint_interval(true), REPAINT);
        assert_eq!(repaint_interval(false), REPAINT_SLOW);
        assert!(REPAINT_SLOW > REPAINT);
    }

    /// A new picture is due when the interval has passed: the first sample
    /// always gets one, a sample before the interval does not, and a curve
    /// gets one after a second where two numbers wait two.
    #[test]
    fn a_new_picture_is_drawn_when_the_interval_passes() {
        let start = Instant::now();
        assert!(refresh_due(None, start, REPAINT));
        assert!(!refresh_due(
            Some(start),
            start + Duration::from_millis(999),
            REPAINT
        ));
        assert!(refresh_due(Some(start), start + REPAINT, REPAINT));
        assert!(!refresh_due(Some(start), start + REPAINT, REPAINT_SLOW));
        assert!(refresh_due(Some(start), start + REPAINT_SLOW, REPAINT_SLOW));
    }

    /// The events relayed by the host take the same road into the state of
    /// the main window as the events the host reads itself.
    #[gpui_kit::test]
    fn the_relayed_events_go_into_the_state_of_the_window(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::features::application_config::init(cx);
            super::accept_relayed(cx, super::StatsEvent::Connected);
            super::accept_relayed(
                cx,
                super::StatsEvent::Traffic(Traffic {
                    up: 7,
                    down: 8,
                    time: 9,
                    ..Default::default()
                }),
            );
            super::accept_relayed(
                cx,
                super::StatsEvent::Memory(Memory {
                    inuse: 4096,
                    time: 9,
                    ..Default::default()
                }),
            );
            super::accept_relayed(cx, super::StatsEvent::Error("内核没开".to_string()));
            // The same error again is not news, just as on the host.
            super::accept_relayed(cx, super::StatsEvent::Error("内核没开".to_string()));

            let reader = cx.default_global::<super::StatsReader>();
            assert_eq!(
                reader
                    .state
                    .traffic
                    .last()
                    .map(|sample| (sample.up, sample.down, sample.time)),
                Some((7, 8, 9))
            );
            assert_eq!(
                reader.state.memory.last().map(|sample| sample.inuse),
                Some(4096)
            );
            assert!(!reader.state.running);
            assert_eq!(reader.state.error.as_deref(), Some("内核没开"));
        });
    }

    /// The samples keep coming when there is no window at all: the speed on
    /// the icon of the menu bar and in the floating window is read from the
    /// state of the program.
    #[gpui_kit::test]
    fn the_samples_are_carried_without_a_window(cx: &mut gpui_kit::TestAppContext) {
        let (sender, samples) = futures::channel::mpsc::unbounded::<super::StatsEvent>();
        cx.update(|cx| {
            gpui_kit::init(cx);
            // The icon of the menu bar is painted when a sample arrives, and it
            // reads the settings of the program.
            crate::features::application_config::init(cx);
            // The task is kept, or it stops.
            let task = super::carry(samples, cx);
            cx.default_global::<super::StatsReader>().task = Some(task);
            sender
                .unbounded_send(super::StatsEvent::Traffic(Traffic {
                    up: 5,
                    down: 6,
                    ..Default::default()
                }))
                .expect("the sample is sent");
        });
        cx.run_until_parked();
        cx.update(|cx| {
            let state = &cx.default_global::<super::StatsReader>().state;
            assert_eq!(
                state.traffic.last().map(|sample| (sample.up, sample.down)),
                Some((5, 6)),
                "the sample did not arrive without a window"
            );
        });
    }

    /// Nothing is read while nothing shows the traffic and the memory ✓, but
    /// what was read stays ✓: whoever shows it again sees the last numbers ✓
    /// instead of an empty card ✓.
    #[gpui_kit::test]
    fn nothing_is_read_when_nothing_shows_it(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::features::application_config::init(cx);
            let (_sender, samples) = futures::channel::mpsc::unbounded::<super::StatsEvent>();
            let task = super::carry(samples, cx);
            let reader = cx.default_global::<super::StatsReader>();
            reader.task = Some(task);
            reader.state.push_traffic(Traffic {
                up: 1,
                down: 2,
                ..Default::default()
            });
            reader.traffic_stop = Some(std::sync::Arc::new(std::sync::atomic::AtomicBool::new(
                false,
            )));

            super::sync(cx, false, false);

            let reader = cx.default_global::<super::StatsReader>();
            assert!(
                reader.traffic_stop.is_none(),
                "the threads are told to stop"
            );
            assert!(reader.task.is_none(), "the task that carried them is gone");
            assert_eq!(reader.state.traffic.len(), 1, "what was read stays");
        });
    }

    /// The memory is switched on and off on its own ✓: the traffic keeps
    /// coming ✓, so opening the main window does not interrupt it ✓.
    #[test]
    fn the_memory_is_switched_without_the_traffic() {
        // The traffic is being read ✓ and the memory is not ✓: only the
        // memory starts ✓.
        assert_eq!(
            super::what_to_do(true, false, true, true),
            super::Sync::StartMemory
        );
        // The memory is being read ✓ and is not wanted any more ✓: only the
        // memory stops ✓.
        assert_eq!(
            super::what_to_do(true, true, true, false),
            super::Sync::StopMemory
        );
        // Nothing is being read yet ✓.
        assert_eq!(
            super::what_to_do(false, false, true, true),
            super::Sync::Start
        );
        // Nothing shows the traffic any more ✓.
        assert_eq!(
            super::what_to_do(true, true, false, false),
            super::Sync::Stop
        );
        // Nothing changes ✓.
        assert_eq!(
            super::what_to_do(true, true, true, true),
            super::Sync::Nothing
        );
        assert_eq!(
            super::what_to_do(false, false, false, false),
            super::Sync::Nothing
        );
    }

    #[test]
    fn the_oldest_samples_are_dropped_when_there_are_too_many() {
        let mut state = StatsState::default();
        for number in 0..MAX_SAMPLES + 10 {
            state.push_traffic(Traffic {
                up: number as u64,
                ..Default::default()
            });
            state.push_memory(Memory {
                inuse: number as u64,
                ..Default::default()
            });
        }
        assert_eq!(state.traffic.len(), MAX_SAMPLES);
        assert_eq!(state.traffic.first().unwrap().up, 10);
        assert_eq!(state.memory.len(), MAX_SAMPLES);
        assert_eq!(state.memory.first().unwrap().inuse, 10);
    }
}
