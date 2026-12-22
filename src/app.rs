use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        mpsc::{channel, TryRecvError},
        Arc, RwLock,
    },
    time::Duration,
};

use gpui_kit::*;

use crate::{
    features::app_update,
    features::application_config::{ApplicationSettings, CoreAction},
    features::core_check,
    features::core_logs,
    features::core_manager::{
        self,
        download::{
            download_and_install, download_and_install_release, fetch_all_releases,
            fetch_latest_release_tag, DownloadError, InstallFailure, InstallOutcome, Release,
        },
        geodata::{self, GeodataProgress},
        process::{probe_recorded, start_managed, stop_recorded, CoreRunState},
        DownloadProgress, InitializationState,
    },
    features::core_service,
    features::core_stats,
    features::default_policy,
    features::exit_check,
    features::logging,
    features::mihomo_config::MihomoSettings,
    features::mihomo_controller::{self, CoreProvider, CoreProxy, DelayError},
    features::node_groups::{self, NodeGroup, NodeGroupsState},
    features::node_latency::{board, Latency},
    features::policy_groups::{self, PolicyGroup, PolicyGroupsState, PolicyMember},
    features::policy_presets,
    features::routing_rules::{self, RoutingRule, RoutingRulesState},
    features::runtime_config::{self, regenerate, ProviderHealthCheck},
    features::subscription_manager::{
        self, auto_update,
        download::fetch_subscription,
        model::{Subscription, SubscriptionListState, SubscriptionSettingsPatch},
        store::SubscriptionStore,
    },
    features::system_proxy,
    features::unlock_check,
    pages::{
        settings::{CoreUpdateState, ReleaseLoadState, SettingsState},
        Page,
    },
    ui::shell,
};

/// The proxy of the core, read from the runtime configuration.
///
/// The address is `http://127.0.0.1:<port>` of the mixed port of the core (or
/// of its HTTP port). Without one the requests go out directly.
fn core_proxy(runtime: &str) -> Option<String> {
    let document: serde_yaml::Value = serde_yaml::from_str(runtime).ok()?;
    let port = ["mixed-port", "port"]
        .iter()
        .find_map(|key| document.get(*key).and_then(|value| value.as_u64()))
        .filter(|port| *port > 0)?;
    Some(format!("http://127.0.0.1:{port}"))
}

/// How often the automatic update looks for subscriptions that are due.
///
/// The interval between two updates of a subscription is much longer; this is
/// only how often the program asks whether one of them is due.
const AUTO_UPDATE_CHECK_INTERVAL: Duration = Duration::from_secs(60);

/// How many times the core is asked which member every group has picked ✓.
///
/// A core that is reloading its configuration answers nothing for a moment ✓,
/// so the second question is the one that usually gets an answer ✓.
const SELECTION_ATTEMPTS: usize = 2;

/// How long the page waits before it asks the core again ✓.
const SELECTION_RETRY_DELAY: Duration = Duration::from_millis(1500);

/// The time between two automatic updates of a subscription, in hours.
///
/// The value comes from the program settings, so it is clamped here: a
/// duration that cannot be represented would panic.
fn auto_update_interval(hours: f64) -> Duration {
    const MAX_HOURS: f64 = 24.0 * 365.0 * 10.0;
    let hours = if hours.is_finite() {
        hours.clamp(0.0, MAX_HOURS)
    } else {
        MAX_HOURS
    };
    Duration::from_secs_f64(hours * 3600.0)
}

/// The current time in seconds since the epoch.
/// Starts the core ✓, with the rights it needs ✓.
///
/// The TUN interface can only be made by an administrator ✓, so a core with
/// the TUN on ✓ is started by the service ✓ (which runs as root ✓ ✓). The
/// service is installed the first time ✓ — the system asks for the password
/// then ✓ and remembers it afterwards ✓ ✓.
///
/// The result of asking the service to start the core ✓.
///
/// A start and a restart may overlap when the program starts while the
/// service is being restarted ✓: a core that is running is what the start was
/// for ✓, even when the service refused to start a second one ✓.
fn service_start_result(
    result: Result<(), String>,
    probe: impl FnOnce() -> CoreRunState,
) -> Result<u32, String> {
    let observed = probe();
    match (result, observed) {
        (_, CoreRunState::Running { pid }) => Ok(pid),
        (Ok(()), _) => Err("内核服务说它起了内核，可它不在跑".to_string()),
        (Err(error), _) => Err(error),
    }
}

/// The service writes the PID file ✓, so the pid is read from there ✓.
fn start_core_with_elevation(
    executable: &std::path::Path,
    data_dir: &std::path::Path,
    config: &std::path::Path,
    pid_path: &std::path::Path,
    log_path: &std::path::Path,
    needs_root: bool,
) -> Result<u32, String> {
    if !needs_root {
        // The core writes its log through the pipes of the process that
        // started it, and the log belongs to the host: the window process
        // asks the host to start the core. The core then stays running when
        // the main window is closed.
        if crate::role::is_window_process() {
            return crate::window_ipc::start_managed_core();
        }
        return start_managed(executable, data_dir, config, pid_path, log_path);
    }
    let result: Result<u32, String> = (|| {
        if !core_service::is_running(data_dir) {
            // The service is not there yet ✓: the system asks for the password ✓
            // and remembers it afterwards ✓ ✓.
            core_service::install(data_dir)?;
            // The service takes a moment to come up ✓.
            for _ in 0..100 {
                if core_service::is_running(data_dir) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
        let started = core_service::send(data_dir, "start");
        // The service wrote the PID file ✓.
        service_start_result(started, || {
            core_manager::process::probe_recorded(executable, pid_path, log_path)
        })
    })();
    // The host owns the system proxy and the PAC file; it is told that a core
    // runs now so it puts the proxy on the system again.
    if result.is_ok() && crate::role::is_window_process() {
        crate::window_ipc::send_to_host(&crate::window_ipc::ChildToHost::CoreRunning);
    }
    result
}

/// The mihomo settings the runtime configuration is built from ✓.
///
/// The TUN device of a core that was killed ✗ stays behind ✗, so the next
/// core cannot take it ✗ ("resource busy" ✓). The program picks a device name
/// that is free ✓ ✓ — unless the name the user wrote is free ✓ (then it stays
/// ✓).
fn runtime_settings(cx: &mut gpui_kit::App) -> serde_yaml::Value {
    let mut value = cx.global::<MihomoSettings>().runtime_value();
    let Some(device) = value
        .get("tun")
        .and_then(|tun| tun.get("device"))
        .and_then(|device| device.as_str())
        .map(str::to_string)
    else {
        return value;
    };
    let taken = core_service::tun_devices();
    if !taken.iter().any(|name| name == &device) {
        return value;
    }
    let free = core_service::free_tun_device();
    crate::features::logging::warn(
        "core",
        &format!("TUN 设备「{device}」已经被占用了，改用「{free}」"),
    );
    crate::features::config_support::set_value_at(
        &mut value,
        "tun.device",
        serde_yaml::Value::from(free),
        "改不了 TUN 设备的名字",
    );
    value
}

fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default()
}

/// The state of the automatic update, shared by the whole program.
///
/// The main window can be closed and opened again, and every window has an
/// application state of its own. The automatic update belongs to the program
/// and not to a window, so it lives here: the newest window takes it over
/// from the one before, and only one of them runs it.
#[derive(Default)]
struct AutoUpdateState {
    /// The task that watches for the rounds that are due.
    ///
    /// Replacing it cancels the task before it, so there is only ever one
    /// watch, however many windows the program has had.
    task: Option<Task<()>>,
}

impl Global for AutoUpdateState {}

/// The health check the core runs for a proxy group.
///
/// It follows the program's speed-test settings, so the group test and the
/// single node test use the same URL and timeout.
fn provider_health_check(cx: &gpui_kit::App) -> ProviderHealthCheck {
    ProviderHealthCheck {
        url: ApplicationSettings::speed_test_url(cx),
        timeout_ms: ApplicationSettings::speed_test_timeout(cx),
    }
}

/// What the core said about a change to the runtime configuration.
pub enum RuntimeCheck {
    /// The core accepted the change, so it was written.
    Saved,
    /// The core refused the change, with the reason it gave.
    Refused(String),
}

/// A change to the runtime configuration that the core has to accept first.
///
/// The node groups and the policy groups become proxy groups of the core, and
/// the routing rules become its rules, so a change to any of them can make the
/// runtime configuration unacceptable.
enum RuntimeChange {
    /// A node group, with the groups as they would be after the change.
    NodeGroup {
        group: NodeGroup,
        groups: Vec<NodeGroup>,
    },
    /// A few node groups at once ✓, with the groups as they would be after the
    /// change ✓.
    ///
    /// The preset groups come in a batch ✓, and the core is asked about the
    /// whole batch ✓ (a group it refuses ✓ keeps the rest out ✓).
    NodeGroups { groups: Vec<NodeGroup> },
    /// A policy group, with the policy groups as they would be after the change.
    PolicyGroup {
        group: PolicyGroup,
        policies: Vec<PolicyGroup>,
    },
    /// A routing rule, with the rules as they would be after the change.
    RoutingRule {
        rule: RoutingRule,
        rules: Vec<RoutingRule>,
    },
    /// The built-in group 漏网之鱼, with the group as it would be after the
    /// change.
    Fallback { group: PolicyGroup },
    /// A whole configuration of the policy: the exit groups, the policy groups
    /// and the rules, as they would be after the change.
    PolicyConfig {
        /// The name the configuration goes by.
        name: String,
        exit_groups: Vec<NodeGroup>,
        policy_groups: Vec<PolicyGroup>,
        rules: Vec<RoutingRule>,
    },
}

/// The theme that is shown while the pointer is over a theme in the picker.
///
/// The theme is not kept: when the pointer leaves the list, the theme that is
/// set comes back.
#[derive(Clone, Debug)]
pub struct ThemePreview {
    /// The theme being shown.
    pub name: String,
}

/// The page's state for the saved configurations of the policy.
#[derive(Clone, Debug, Default)]
pub struct PolicyPresetsState {
    /// The saved configurations.
    pub presets: Vec<policy_presets::store::Preset>,
    /// Why the last action failed.
    pub error: Option<String>,
    /// What the last action did.
    pub notice: Option<String>,
    /// An import that waits for the user to say whether to go on, because the
    /// geo settings of the file differ from the current ones.
    pub pending: Option<PendingImport>,
}

/// An import that is waiting for the user to confirm the settings that differ.
#[derive(Clone, Debug)]
pub struct PendingImport {
    /// The name the configuration is kept under.
    pub name: String,
    /// The configuration that was read.
    pub config: policy_presets::PolicyConfig,
    /// The geo settings that differ, so the user can pick a side for each one.
    pub differences: Vec<policy_presets::GeoDifference>,
    /// The DNS options that differ, so the user can pick a side for each one.
    pub dns_differences: Vec<policy_presets::DnsDifference>,
    /// The difference of the two settings, for the diff component.
    pub diff: Entity<gpui_kit::component::diff::DiffState>,
    /// Which side the user keeps, by the path of the setting.
    pub choices: std::collections::BTreeMap<String, policy_presets::MergeChoice>,
}

/// One proxy group the latency test covers.
struct ProviderGroup {
    /// The provider name, which is the subscription name.
    name: String,
    /// The runtime names of the nodes the group holds.
    nodes: Vec<String>,
}

/// The tab of the log page that shows the log file of the program.
pub const PROGRAM_LOG_TAB: usize = 0;

/// The tab of the log page that shows the live log of the core.
pub const CORE_LOG_TAB: usize = 1;

/// The tab of the connections page that shows the connections that are open.
pub const ACTIVE_CONNECTIONS_TAB: usize = 0;

/// The tab of the connections page that shows the connections that are gone.
pub const CLOSED_CONNECTIONS_TAB: usize = 1;

/// The state of the tests page.
#[derive(Clone, Debug, Default)]
pub struct TestsState {
    /// Which tab is shown: 0 is the exit check.
    pub tab: usize,
}

/// The state of the connections page.
#[derive(Clone, Debug, Default)]
pub struct ConnectionsPageState {
    /// Which tab is shown: 0 is the connections that are open, 1 is the ones
    /// that are gone.
    pub tab: usize,
    /// Whether the program is asking the core to close every connection ✓.
    ///
    /// The answer of the core takes a moment ✓, so the button is not taken
    /// twice ✓. The page says nothing about what came of it ✓: the rows that
    /// are gone are the answer ✓.
    pub closing: bool,
}

/// The state of the log page.
#[derive(Clone, Debug, Default)]
pub struct LogsState {
    /// Which tab is shown: 0 is the program log, 1 is the log of the core.
    pub tab: usize,
    /// The log file of the program.
    pub program: logging::LogFile,
}

/// Application-level navigation state.
/// Page contents live in `src/pages/`; the shell only composes the regions.
pub struct App {
    pub current_page: Page,
    pub initialization: InitializationState,
    pub settings: SettingsState,
    pub subscription_store: Option<SubscriptionStore>,
    pub subscriptions: SubscriptionListState,
    /// The nodes of the enabled subscriptions, read from the database.
    pub nodes: Vec<subscription_manager::nodes::NodeEntry>,
    /// The problems of the node page that the user closed ✓.
    ///
    /// The problems are worked out again every time the page is read ✓, so
    /// what the user closed is remembered here ✓.
    pub dismissed_node_problems: std::collections::HashSet<String>,
    pub node_groups: NodeGroupsState,
    pub policy_groups: PolicyGroupsState,
    pub routing_rules: RoutingRulesState,
    /// The saved configurations of the policy.
    pub policy_presets: PolicyPresetsState,
    /// The state of the connections page.
    pub connections: ConnectionsPageState,
    /// The state of the log page.
    pub logs: LogsState,
    /// The state of the check for a new version of the program ✓.
    pub app_update: app_update::UpdateState,
    /// The state of the tests page.
    pub tests: TestsState,
    /// The theme that is shown while the pointer is over a theme in the picker.
    pub theme_preview: Option<ThemePreview>,
    pub core_run: CoreRunState,
    /// The state of the service that runs the core as an administrator ✓.
    pub core_service: crate::pages::settings::CoreServiceState,
    pending_core_start: bool,
    _download_task: Option<Task<()>>,
    _releases_task: Option<Task<()>>,
    _core_update_task: Option<Task<()>>,
    _core_update_check_task: Option<Task<()>>,
    /// The task that reads the installed version of the core in the background.
    _version_task: Option<Task<()>>,
    /// The task that probes the state of the core in the background.
    _core_state_task: Option<Task<()>>,
    /// The tasks of the subscriptions that are being added or updated.
    ///
    /// Every one of them has a task of its own: a task that is dropped is
    /// cancelled, so a second subscription must not take the place of the
    /// first.
    _subscription_tasks: Vec<Task<()>>,
    /// The task of the round of the automatic update that is running.
    ///
    /// It has a slot of its own, so a manual update of one subscription does
    /// not cancel the round that is running.
    _subscription_round_task: Option<Task<()>>,
    /// The task that writes the runtime configuration.
    _runtime_task: Option<Task<()>>,
    /// The task that looks for a new version of the program ✓.
    _app_update_task: Option<Task<()>>,
    /// The task that downloads a new version of the program ✓.
    _app_install_task: Option<Task<()>>,
    /// The task that asks the core to close every connection ✓.
    _close_all_connections_task: Option<Task<()>>,
    _core_process_task: Option<Task<()>>,
    _core_probe_task: Option<Task<()>>,
    /// The task that reads the state of the service in the background.
    _core_service_status_task: Option<Task<()>>,
    /// The task that keeps the state of the service up to date.
    _core_service_watch_task: Option<Task<()>>,
    _latency_task: Option<Task<()>>,
    /// The task that puts the state of a latency test back when it takes too
    /// long, so the button does not keep saying that a test is running.
    _latency_watchdog: Option<Task<()>>,
    _node_speed_task: Option<Task<()>>,
    _node_list_task: Option<Task<()>>,
    /// The task that reads the nodes of the core again after it started.
    _node_refresh_task: Option<Task<()>>,
    /// The read of the member every group of the core points at.
    _policy_selections_task: Option<Task<()>>,
    _policy_page_task: Option<Task<()>>,
    /// The task that waits for the exit check to finish.
    _exit_check_task: Option<Task<()>>,
    /// The task that waits for the unlock check to finish.
    _unlock_check_task: Option<Task<()>>,
    /// The check of a change to the groups, run before it is saved.
    _group_check_task: Option<Task<()>>,
    /// Whether the core is checking a change to the groups.
    pub group_check_running: bool,
    /// Whether the card of the report is pointed at.
    ///
    /// The panel of the menu bar icon opens the overview and points at the card
    /// of the report, so the user sees which card the report is in.
    pub highlight_report: bool,
}

/// What the core says about its nodes.
///
/// The providers say which nodes the core knows ✓; the proxies say how fast
/// they are ✓ and what they can carry ✓.
struct CoreNodeAnswer {
    /// The proxy providers of the core.
    providers: Result<Vec<CoreProvider>, DelayError>,
    /// The proxies of the core.
    proxies: Result<Vec<CoreProxy>, DelayError>,
}

/// Maps the core's reply to the node page's state. Pure, so it can be tested.
///
/// The second value lists the subscriptions whose proxy provider the core does
/// not have, which happens when the runtime config changed and the core was not
/// restarted. It is written into the log only: the page does not show it.
fn node_source_from_core(
    subscription_nodes: &[subscription_manager::nodes::NodeEntry],
    result: Result<Vec<CoreProvider>, DelayError>,
) -> (subscription_manager::nodes::NodeSource, Vec<String>) {
    use subscription_manager::nodes::{match_core_nodes, missing_providers, NodeSource};
    match result {
        Ok(providers) => {
            let (matched, missing) = match_core_nodes(subscription_nodes, &providers);
            let nodes = matched
                .into_iter()
                .map(|node| {
                    let mut entry = node.entry;
                    entry.kind = node.kind;
                    entry
                })
                .collect();
            let problems = missing_providers(subscription_nodes, &providers)
                .into_iter()
                .map(|name| format!("订阅「{name}」的代理合集不在内核中，请重启内核后重试"))
                .collect();
            (NodeSource::Ready { nodes, missing }, problems)
        }
        Err(DelayError::CoreNotRunning) => (
            NodeSource::NotRunning {
                nodes: subscription_nodes.to_vec(),
            },
            Vec::new(),
        ),
        Err(error) => (NodeSource::Failed(error.message()), Vec::new()),
    }
}

impl Default for App {
    fn default() -> Self {
        Self::build_state(true)
    }
}

impl App {
    /// The app of the tests ✓.
    ///
    /// The machine is not read ✓: the core ✓, the subscriptions ✓ and the
    /// files of the program ✓ are left alone ✓, so a test that draws a page ✓
    /// does not touch the machine of the developer ✓.
    #[cfg(test)]
    pub fn build_for_test(page: Page) -> Self {
        let mut app = Self::build_state(false);
        app.current_page = page;
        app
    }

    /// Builds the state of the program ✓.
    ///
    /// `with_the_machine` ✓ says whether the machine is read ✓: the core ✓,
    /// the subscriptions ✓ and the files of the program ✓. A test that only
    /// draws a page ✓ does not need any of it ✓, so it builds the state
    /// without it ✓ — and the machine of the developer ✓ is left alone ✓.
    fn build_state(with_the_machine: bool) -> Self {
        let current_version = if with_the_machine {
            core_manager::installed_version()
                .unwrap_or_else(|error| format!("版本读取失败：{error}"))
        } else {
            "版本未知".to_string()
        };
        let settings = SettingsState {
            current_version,
            ..SettingsState::default()
        };
        let (current_page, initialization) =
            if with_the_machine && core_manager::is_mihomo_installed() {
                (Page::Dashboard, InitializationState::NotNeeded)
            } else if with_the_machine {
                (Page::Initialization, InitializationState::Checking)
            } else {
                (Page::Dashboard, InitializationState::NotNeeded)
            };
        let subscription_store = if with_the_machine {
            SubscriptionStore::from_app_data().ok()
        } else {
            None
        };
        let mut subscriptions = SubscriptionListState::default();
        match &subscription_store {
            Some(store) => match store.list() {
                Ok(items) => subscriptions.items = items,
                Err(error) => subscriptions.page_problem = Some(error),
            },
            None => {
                subscriptions.page_problem = Some("订阅数据库不可用".to_string());
            }
        }

        let core_run = if with_the_machine {
            match core_paths() {
                Ok((executable, pid_path, log_path)) => {
                    probe_recorded(&executable, &pid_path, &log_path)
                }
                Err(_) => CoreRunState::Stopped,
            }
        } else {
            CoreRunState::Stopped
        };

        let mut app = Self {
            core_service: Default::default(),
            dismissed_node_problems: Default::default(),
            current_page,
            initialization,
            settings,
            subscription_store,
            subscriptions,
            nodes: Vec::new(),
            node_groups: NodeGroupsState::default(),
            policy_groups: PolicyGroupsState::default(),
            routing_rules: RoutingRulesState::default(),
            policy_presets: PolicyPresetsState::default(),
            connections: ConnectionsPageState::default(),
            logs: LogsState {
                program: if with_the_machine {
                    logging::read_log_file(logging::APP_LOG_NAME)
                } else {
                    Default::default()
                },
                ..LogsState::default()
            },
            tests: TestsState::default(),
            app_update: app_update::UpdateState::default(),
            theme_preview: None,
            core_run,
            pending_core_start: false,
            _download_task: None,
            _releases_task: None,
            _core_update_task: None,
            _core_update_check_task: None,
            _version_task: None,
            _core_state_task: None,
            _subscription_tasks: Vec::new(),
            _subscription_round_task: None,
            _runtime_task: None,
            _app_update_task: None,
            _app_install_task: None,
            _close_all_connections_task: None,
            _core_process_task: None,
            _core_probe_task: None,
            _core_service_status_task: None,
            _core_service_watch_task: None,
            _latency_task: None,
            _latency_watchdog: None,
            _node_speed_task: None,
            _node_list_task: None,
            _node_refresh_task: None,
            _policy_selections_task: None,
            _policy_page_task: None,
            _exit_check_task: None,
            _unlock_check_task: None,
            _group_check_task: None,
            group_check_running: false,
            highlight_report: false,
        };
        // The nodes of the subscriptions that were added before the database
        // held them are written now.
        if with_the_machine {
            app.seed_default_policy();
            app.seed_exit_groups();
            app.sync_stored_nodes();
            app.import_legacy_groups();
            app.load_node_catalog();
            app.load_policy_groups();
            app.load_routing_rules();
        }
        app
    }
}

impl App {
    /// Starts the mihomo core download and installation flow if needed.
    /// Call this once after constructing the model.
    pub fn start_initialization(&mut self, cx: &mut Context<Self>) {
        if core_manager::is_mihomo_installed() {
            return;
        }

        self.initialization = InitializationState::Downloading {
            progress: DownloadProgress::default(),
            version: "最新版".to_string(),
        };
        cx.notify();

        let progress = Arc::new(RwLock::new(DownloadProgress::default()));
        let progress_for_task = Arc::clone(&progress);

        let (tx, rx) = channel::<Result<InstallOutcome, InstallFailure>>();

        std::thread::spawn(move || {
            let result = download_and_install(progress);
            let _ = tx.send(result);
        });

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let mut last_progress = DownloadProgress::default();

                loop {
                    if let Ok(p) = progress_for_task.read() {
                        if *p != last_progress {
                            last_progress = p.clone();
                            this.update(&mut cx, |app, cx| {
                                app.initialization = InitializationState::Downloading {
                                    progress: last_progress.clone(),
                                    version: last_progress.version.clone(),
                                };
                                cx.notify();
                            })
                            .ok();
                        }
                    }

                    match rx.try_recv() {
                        Ok(result) => {
                            match result {
                                Ok(outcome) => {
                                    this.update(&mut cx, |app, cx| {
                                        app.initialization = InitializationState::NotNeeded;
                                        app.settings.current_version = outcome.version;
                                        app.current_page = Page::Dashboard;
                                        app.check_core_update(cx);
                                        cx.notify();
                                    })
                                    .ok();
                                }
                                Err(e) => {
                                    this.update(&mut cx, |app, cx| {
                                        app.initialization =
                                            InitializationState::Failed(e.to_string());
                                        cx.notify();
                                    })
                                    .ok();
                                }
                            }
                            break;
                        }
                        Err(TryRecvError::Empty) => {}
                        Err(TryRecvError::Disconnected) => break,
                    }

                    cx.background_executor()
                        .timer(Duration::from_millis(100))
                        .await;
                }
            }
        });

        self._download_task = Some(task);
    }

    pub fn open_release_modal(&mut self, cx: &mut Context<Self>) {
        self.settings.release_modal_open = true;
        if matches!(self.settings.releases, ReleaseLoadState::Idle) {
            self.load_releases(cx);
        }
        cx.notify();
    }

    pub fn close_release_modal(&mut self, cx: &mut Context<Self>) {
        self.settings.release_modal_open = false;
        cx.notify();
    }

    pub fn check_core_update(&mut self, cx: &mut Context<Self>) {
        if !core_manager::is_mihomo_installed() {
            self.settings.update_available = None;
            return;
        }

        let current = self.settings.current_version.clone();
        let (tx, rx) = channel::<Result<String, DownloadError>>();
        std::thread::spawn(move || {
            let _ = tx.send(fetch_latest_release_tag());
        });

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        Ok(result) => {
                            this.update(&mut cx, |app, cx| {
                                app.settings.update_available = match result {
                                    Ok(latest)
                                        if core_manager::is_newer_version(&latest, &current) =>
                                    {
                                        Some(latest)
                                    }
                                    _ => None,
                                };
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => {
                            this.update(&mut cx, |app, cx| {
                                app.settings.update_available = None;
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                    }
                }
            }
        });
        self._core_update_check_task = Some(task);
    }

    pub fn load_releases(&mut self, cx: &mut Context<Self>) {
        if matches!(self.settings.releases, ReleaseLoadState::Loading) {
            return;
        }
        self.settings.releases = ReleaseLoadState::Loading;
        cx.notify();

        let (tx, rx) = channel::<Result<Vec<Release>, DownloadError>>();
        std::thread::spawn(move || {
            let _ = tx.send(fetch_all_releases());
        });

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        Ok(result) => {
                            this.update(&mut cx, |app, cx| {
                                app.settings.releases = match result {
                                    Ok(releases) => ReleaseLoadState::Loaded(releases),
                                    Err(error) => ReleaseLoadState::Failed(error.to_string()),
                                };
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => {
                            this.update(&mut cx, |app, cx| {
                                app.settings.releases = ReleaseLoadState::Failed(
                                    "版本加载任务意外中断，请重试".to_string(),
                                );
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                    }
                }
            }
        });
        self._releases_task = Some(task);
    }

    pub fn install_release(&mut self, release: Release, cx: &mut Context<Self>) {
        if self.settings.is_downloading() {
            return;
        }

        let version = release.tag_name.clone();
        let progress = Arc::new(RwLock::new(DownloadProgress {
            version: version.clone(),
            ..DownloadProgress::default()
        }));
        let progress_for_task = Arc::clone(&progress);
        self.settings.core_update = CoreUpdateState::Downloading {
            version: version.clone(),
            progress: DownloadProgress::default(),
        };
        cx.notify();

        let (tx, rx) = channel::<Result<InstallOutcome, InstallFailure>>();
        std::thread::spawn(move || {
            let _ = tx.send(download_and_install_release(&release, progress));
        });

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let mut last_progress = DownloadProgress::default();
                loop {
                    if let Ok(progress) = progress_for_task.read() {
                        if *progress != last_progress {
                            last_progress = progress.clone();
                            this.update(&mut cx, |app, cx| {
                                if let CoreUpdateState::Downloading { progress, .. } =
                                    &mut app.settings.core_update
                                {
                                    *progress = last_progress.clone();
                                }
                                cx.notify();
                            })
                            .ok();
                        }
                    }

                    match rx.try_recv() {
                        Ok(result) => {
                            this.update(&mut cx, |app, cx| {
                                // The installer stops the core to replace its
                                // file, so the core it stopped is started
                                // again: the new version takes effect at once,
                                // and a failed install does not leave the user
                                // without a core.
                                let stopped_core = match &result {
                                    Ok(outcome) => {
                                        app.refresh_installed_version(cx);
                                        app.settings.core_update =
                                            CoreUpdateState::Succeeded(outcome.version.clone());
                                        outcome.stopped_core
                                    }
                                    Err(failure) => {
                                        app.settings.core_update = CoreUpdateState::Failed {
                                            version: version.clone(),
                                            message: failure.error.to_string(),
                                        };
                                        failure.stopped_core
                                    }
                                };
                                if matches!(app.settings.core_update, CoreUpdateState::Succeeded(_))
                                {
                                    app.check_core_update(cx);
                                }
                                if stopped_core {
                                    // The core is started the way the page
                                    // starts it, so a core that needs an
                                    // administrator is started by the service.
                                    app.core_run = CoreRunState::Stopped;
                                    app.start_core(cx);
                                }
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => {
                            this.update(&mut cx, |app, cx| {
                                app.settings.core_update = CoreUpdateState::Failed {
                                    version: version.clone(),
                                    message: "下载任务意外中断，请重试".to_string(),
                                };
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                    }
                }
            }
        });
        self._core_update_task = Some(task);
    }

    /// Reads the log file of the program again.
    pub fn refresh_program_log(&mut self) {
        self.logs.program = logging::read_log_file(logging::APP_LOG_NAME);
    }

    /// Shows one of the tabs of the log page.
    ///
    /// The tab of the core starts the reader, so the log arrives while it is
    /// shown.
    pub fn select_log_tab(&mut self, tab: usize, cx: &mut Context<Self>) {
        self.logs.tab = tab;
        if tab == CORE_LOG_TAB {
            let running = cx
                .default_global::<core_logs::CoreLogReader>()
                .state
                .running;
            let broken = cx
                .default_global::<core_logs::CoreLogReader>()
                .state
                .error
                .is_some();
            if !running && !broken {
                self.start_core_log(cx);
            }
        } else {
            self.refresh_program_log();
        }
        cx.notify();
    }

    /// Refreshes the log of the tab that is shown.
    pub fn refresh_log(&mut self, tab: usize, cx: &mut Context<Self>) {
        if tab == CORE_LOG_TAB {
            self.refresh_core_log(cx);
        } else {
            self.refresh_program_log();
        }
        cx.notify();
    }

    /// Switches to another tab of the tests page.
    pub fn select_test_tab(&mut self, tab: usize, cx: &mut Context<Self>) {
        self.tests.tab = tab;
        cx.notify();
    }

    /// Switches to another tab of the connections page.
    ///
    /// The first tab shows the connections that are open, the second one the
    /// connections that are gone.
    pub fn select_connections_tab(&mut self, tab: usize, cx: &mut Context<Self>) {
        self.connections.tab = tab;
        cx.notify();
    }

    /// Asks the services whether they are available here.
    ///
    /// The requests go through the proxy port of the core, so what is measured
    /// is what the rules of the core do. Without a proxy port the requests go
    /// out directly, and the page says so.
    ///
    /// Every verdict is put in the state as it comes in, so the table shows the
    /// results while the check is still running.
    pub fn start_unlock_check(
        &mut self,
        targets: Vec<&'static unlock_check::Service>,
        cx: &mut Context<Self>,
    ) {
        if targets.is_empty() {
            return;
        }
        {
            let state = cx.default_global::<unlock_check::UnlockCheckState>();
            if state.running {
                return;
            }
            state.running = true;
            state.error = None;
            // The services that are asked now: the page shows that they are on
            // their way.
            let ids: Vec<String> = targets.iter().map(|target| target.id.to_string()).collect();
            state.pending = ids.clone();
            // The verdicts of last time are gone ✓: they are not true any more
            // ✓, so only the name and the group of the service stay ✓.
            state.clear(&ids);
        }
        cx.notify();
        // The proxy port is read from the runtime configuration: that is the
        // configuration the core was started with.
        let proxy = core_manager::app_data_dir()
            .ok()
            .map(|directory| directory.join("runtime.yaml"))
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| core_proxy(&text));
        {
            let state = cx.default_global::<unlock_check::UnlockCheckState>();
            state.through_core = proxy.is_some();
        }
        // How many services are asked at the same time ✓; one is a queue ✓.
        let concurrency = ApplicationSettings::test_concurrency(cx);
        let (tx, rx) = channel::<unlock_check::Message>();
        std::thread::spawn(move || {
            unlock_check::run(targets, proxy.as_deref(), concurrency, tx);
        });
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        // Every answer goes into the state right away, so the
                        // table fills up while the check is running.
                        Ok(unlock_check::Message::Verdict(verdict)) => {
                            this.update(&mut cx, |_app, cx| {
                                let state = cx.default_global::<unlock_check::UnlockCheckState>();
                                // The service is answered ✓, so it is not being
                                // asked any more ✓ and its time is shown ✓.
                                state.pending.retain(|id| id != &verdict.id);
                                let verdicts = &mut state.verdicts;
                                match verdicts.iter_mut().find(|old| old.id == verdict.id) {
                                    Some(old) => *old = verdict,
                                    None => verdicts.push(verdict),
                                }
                                cx.notify();
                            })
                            .ok();
                        }
                        // Every service was asked; the check is over.
                        Ok(unlock_check::Message::Done) => {
                            this.update(&mut cx, |_app, cx| {
                                let state = cx.default_global::<unlock_check::UnlockCheckState>();
                                state.running = false;
                                state.pending.clear();
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        // The thread is gone without an answer, so the check
                        // did not finish; the page says so.
                        Err(TryRecvError::Disconnected) => {
                            this.update(&mut cx, |_app, cx| {
                                let state = cx.default_global::<unlock_check::UnlockCheckState>();
                                state.running = false;
                                state.error = Some("检测没有跑完。".to_string());
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                    }
                }
            }
        });
        self._unlock_check_task = Some(task);
    }

    /// Asks the given sites which address they see.
    ///
    /// The requests go through the proxy port of the core, so what is measured
    /// is what the rules of the core do. Without a proxy port the requests go
    /// out directly, and the page says so.
    ///
    /// Every answer is put in the state as it comes in, so the table shows the
    /// results while the check is still running.
    pub fn start_exit_check(&mut self, targets: Vec<exit_check::Target>, cx: &mut Context<Self>) {
        if targets.is_empty() {
            return;
        }
        {
            let state = cx.default_global::<exit_check::ExitCheckState>();
            if state.running {
                return;
            }
            state.running = true;
            state.error = None;
            // The sites that are asked now: the page shows that they are on
            // their way.
            let names: Vec<String> = targets
                .iter()
                .map(|target| target.name.to_string())
                .collect();
            state.pending = names.clone();
            // The answers of last time are gone ✓: they are not true any more
            // ✓, so only the name and the group of the site stay ✓.
            state.report.clear(&names);
        }
        cx.notify();
        // The proxy port is read from the runtime configuration: that is the
        // configuration the core was started with.
        let proxy = core_manager::app_data_dir()
            .ok()
            .map(|directory| directory.join("runtime.yaml"))
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| core_proxy(&text));
        {
            let state = cx.default_global::<exit_check::ExitCheckState>();
            state.through_core = proxy.is_some();
        }
        // How many sites are asked at the same time ✓; one is a queue ✓.
        let concurrency = ApplicationSettings::test_concurrency(cx);
        let (tx, rx) = channel::<exit_check::Message>();
        std::thread::spawn(move || {
            // The end of the check is said too, so the program knows that the
            // check is over and not that it died.
            let done = tx.clone();
            exit_check::run(&targets, proxy.as_deref(), concurrency, tx);
            let _ = done.send(exit_check::Message::Done);
        });
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        // Every answer goes into the state right away, so the
                        // table fills up while the check is running.
                        Ok(exit_check::Message::Probe(probe)) => {
                            this.update(&mut cx, |_app, cx| {
                                let state = cx.default_global::<exit_check::ExitCheckState>();
                                // The site is answered ✓, so it is not being
                                // asked any more ✓ and its time is shown ✓.
                                state.pending.retain(|name| name != &probe.name);
                                state.report.put(probe);
                                cx.notify();
                            })
                            .ok();
                        }
                        // Every site was asked; the check is over.
                        Ok(exit_check::Message::Done) => {
                            this.update(&mut cx, |_app, cx| {
                                let state = cx.default_global::<exit_check::ExitCheckState>();
                                state.running = false;
                                state.pending.clear();
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        // The thread is gone without an answer, so the check
                        // did not finish; the page says so.
                        Err(TryRecvError::Disconnected) => {
                            this.update(&mut cx, |_app, cx| {
                                let state = cx.default_global::<exit_check::ExitCheckState>();
                                state.running = false;
                                state.error = Some("检测没有跑完。".to_string());
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                    }
                }
            }
        });
        self._exit_check_task = Some(task);
    }

    /// Starts reading the log of the core.
    ///
    /// The reader of the window before is stopped, so the core is only asked
    /// once, however many windows the program has had.
    pub fn start_core_log(&mut self, cx: &mut Context<Self>) {
        let Ok(config_path) = core_manager::runtime_config_path() else {
            let reader = cx.default_global::<core_logs::CoreLogReader>();
            reader.state.running = false;
            reader.state.error = Some("找不到内核的运行配置".to_string());
            return;
        };
        let receiver = cx
            .default_global::<core_logs::CoreLogReader>()
            .start(config_path);
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    let mut idle = true;
                    let mut changed = false;
                    while let Ok(event) = receiver.try_recv() {
                        idle = false;
                        let gone = this
                            .update(&mut cx, |_app, cx| {
                                let reader = cx.default_global::<core_logs::CoreLogReader>();
                                match event {
                                    core_logs::Event::Connected => {
                                        if !reader.state.running || reader.state.error.is_some() {
                                            reader.state.running = true;
                                            reader.state.error = None;
                                            changed = true;
                                        }
                                    }
                                    core_logs::Event::Line(line) => {
                                        reader.state.push(line);
                                        changed = true;
                                    }
                                    core_logs::Event::History(lines) => {
                                        reader.state.merge_history(lines);
                                        changed = true;
                                    }
                                    core_logs::Event::Error(reason) => {
                                        // The reader says the same thing
                                        // every two seconds while the core
                                        // is not there: that is not news.
                                        if reader.state.running
                                            || reader.state.error.as_deref()
                                                != Some(reason.as_str())
                                        {
                                            reader.state.running = false;
                                            reader.state.error = Some(reason);
                                            changed = true;
                                        }
                                    }
                                }
                            })
                            .is_err();
                        // The application is gone: there is nothing left to read.
                        if gone {
                            break;
                        }
                    }
                    // One repaint for the whole batch, and only for a page
                    // that shows the log. Every window is refreshed, not only
                    // the one of this application: the reader belongs to the
                    // program, and the window that is open may be another one.
                    if changed {
                        this.update(&mut cx, |app, cx| {
                            if app.current_page.shows_logs() {
                                cx.refresh_windows();
                            }
                        })
                        .ok();
                    }
                    let wait = if idle {
                        Duration::from_millis(500)
                    } else {
                        Duration::from_millis(50)
                    };
                    cx.background_executor().timer(wait).await;
                }
            }
        });
        cx.default_global::<core_logs::CoreLogReader>().task = Some(task);
    }

    /// Empties the log of the core and reads it again.
    pub fn refresh_core_log(&mut self, cx: &mut Context<Self>) {
        cx.default_global::<core_logs::CoreLogReader>()
            .state
            .clear();
        self.start_core_log(cx);
    }

    /// Starts reading the connections of the core.
    ///
    /// The reader of the window before is stopped, so the core is only asked
    /// once, however many windows the program has had.
    pub fn start_connections(&mut self, cx: &mut Context<Self>) {
        let Ok(config_path) = core_manager::runtime_config_path() else {
            let reader = cx.default_global::<core_stats::ConnectionsReader>();
            reader.state.running = false;
            reader.state.error = Some("找不到内核的运行配置".to_string());
            return;
        };
        let receiver = cx
            .default_global::<core_stats::ConnectionsReader>()
            .start(config_path);
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    let mut idle = true;
                    let mut changed = false;
                    while let Ok(event) = receiver.try_recv() {
                        idle = false;
                        let gone = this
                            .update(&mut cx, |_app, cx| {
                                let reader = cx.default_global::<core_stats::ConnectionsReader>();
                                match event {
                                    core_stats::ConnectionEvent::Connected => {
                                        if !reader.state.running || reader.state.error.is_some() {
                                            reader.state.running = true;
                                            reader.state.error = None;
                                            changed = true;
                                        }
                                    }
                                    core_stats::ConnectionEvent::Snapshot(snapshot) => {
                                        reader.state.apply(snapshot);
                                        changed = true;
                                    }
                                    core_stats::ConnectionEvent::Error(reason) => {
                                        // The reader says the same thing
                                        // every two seconds while the core
                                        // is not there: that is not news.
                                        if reader.state.running
                                            || reader.state.error.as_deref()
                                                != Some(reason.as_str())
                                        {
                                            reader.state.running = false;
                                            reader.state.error = Some(reason);
                                            changed = true;
                                        }
                                    }
                                }
                            })
                            .is_err();
                        // The application is gone: there is nothing left to read.
                        if gone {
                            break;
                        }
                    }
                    // One repaint for the whole batch, and only for a page
                    // that shows the connections.
                    if changed {
                        this.update(&mut cx, |app, cx| {
                            if app.current_page.shows_connections() {
                                cx.refresh_windows();
                            }
                        })
                        .ok();
                    }
                    let wait = if idle {
                        Duration::from_millis(500)
                    } else {
                        Duration::from_millis(50)
                    };
                    cx.background_executor().timer(wait).await;
                }
            }
        });
        cx.default_global::<core_stats::ConnectionsReader>().task = Some(task);
    }

    /// Pauses the collection of the log of the core, or lets it go on.
    ///
    /// The connection to the core stays open while the collection is paused,
    /// so nothing is lost when it goes on again.
    pub fn toggle_core_log_pause(&mut self, cx: &mut Context<Self>) {
        let reader = cx.default_global::<core_logs::CoreLogReader>();
        reader.state.paused = !reader.state.paused;
    }

    pub fn refresh_subscriptions(&mut self) {
        let Some(store) = &self.subscription_store else {
            self.subscriptions.page_problem = Some("订阅数据库不可用".to_string());
            return;
        };
        match store.list() {
            Ok(items) => self.subscriptions.items = items,
            Err(error) => self.subscriptions.page_problem = Some(error),
        }
    }

    /// Writes the runtime configuration ✓.
    ///
    /// The work happens on a thread of its own ✓: reading the database and
    /// writing the file are not quick ✓, and the interface should not wait for
    /// them ✓.
    ///
    /// When the file is written ✓, the core is told to read it again ✓, so
    /// the change takes effect ✓.
    fn regenerate_runtime(&mut self, cx: &mut Context<Self>) {
        self.regenerate_runtime_with(cx, CoreAction::Reload);
    }

    /// Writes the runtime configuration ✓ and does what the action says to the
    /// core ✓.
    ///
    /// A restart waits for the file ✓, so the new process reads the new
    /// configuration ✓.
    fn regenerate_runtime_with(&mut self, cx: &mut Context<Self>, action: CoreAction) {
        let Some(store) = self.subscription_store.clone() else {
            return;
        };
        let custom = runtime_settings(cx);
        let path = match core_manager::app_data_dir() {
            Ok(directory) => directory.join("runtime.yaml"),
            Err(error) => {
                self.subscriptions.page_problem = Some(format!("生成运行时配置失败：{error}"));
                return;
            }
        };
        let health_check = provider_health_check(cx);
        let (tx, rx) = channel::<(Result<Vec<String>, String>, Option<String>, CoreAction)>();
        std::thread::spawn(move || {
            let result = regenerate(&custom, &store, &path, &health_check);
            // The core does not watch the file ✓, so it is told ✓ — that
            // takes a moment ✓, so it happens here ✓ and not on the thread
            // of the interface ✓. A restart reads the file itself ✓, so it
            // is not told twice ✓.
            let reload = match action {
                CoreAction::Reload => mihomo_controller::reload_runtime_config().err(),
                _ => None,
            };
            let _ = tx.send((result, reload, action));
        });
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let (result, reload, action) = loop {
                    match rx.try_recv() {
                        Ok(result) => break result,
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(50))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => return,
                    }
                };
                this.update(&mut cx, |app, cx| {
                    // The warnings go into the log ✓; only a configuration
                    // that could not be written is shown on the page ✓.
                    if let Some(problem) = crate::features::runtime_config::problem_to_show(result)
                    {
                        app.subscriptions.page_problem = Some(problem);
                    }
                    // The core did not take the new configuration ✓, so the
                    // reason is written into the log ✓.
                    if let Some(error) = reload {
                        crate::features::logging::warn(
                            "core",
                            &format!("内核没有收下新的配置：{error}"),
                        );
                    }
                    // The core is restarted after the file is written ✓, so it
                    // reads the new configuration ✓.
                    if action == CoreAction::Restart {
                        app.restart_core(cx);
                    }
                    // The core reads the configuration again ✓, so the port of
                    // the proxy may be another one ✓: the PAC file is written
                    // again ✓, and the system proxy is put on the system again
                    // when the core is running ✓.
                    if let Err(error) = system_proxy::refresh(cx) {
                        crate::features::logging::error(
                            "system-proxy",
                            &format!("设置系统代理失败：{error}"),
                        );
                    }
                    cx.notify();
                })
                .ok();
            }
        });
        self._runtime_task = Some(task);
    }

    pub fn add_subscription(
        &mut self,
        url: String,
        user_agent: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.subscriptions.loading = true;
        // The dialog has done its work: it is not opened again.
        self.subscriptions.add_dialog_open = false;
        self.subscriptions.page_problem = None;
        self.subscriptions.problems.clear();
        // The card shows up right away, while the subscription is downloaded.
        let pending_id = self.subscriptions.begin_pending(&url);
        cx.notify();

        let Some(store) = self.subscription_store.clone() else {
            self.subscriptions.loading = false;
            self.subscriptions.finish_pending(&pending_id);
            self.subscriptions.page_problem = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        };
        let user_agent = user_agent
            .map(|user_agent| user_agent.trim().to_string())
            .filter(|user_agent| !user_agent.is_empty())
            .unwrap_or_else(|| subscription_manager::download::DEFAULT_USER_AGENT.to_string());
        let (tx, rx) = channel::<Result<(Subscription, usize), String>>();
        std::thread::spawn(move || {
            let result = fetch_subscription(&url, &user_agent).and_then(|payload| {
                let skipped = payload.skipped;
                store
                    .add(&url, &user_agent, &payload)
                    .map(|subscription| (subscription, skipped))
            });
            let _ = tx.send(result);
        });

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        Ok(result) => {
                            this.update(&mut cx, |app, cx| {
                                app.subscriptions.loading = false;
                                app.subscriptions.finish_pending(&pending_id);
                                match result {
                                    Ok((subscription, skipped)) => {
                                        app.subscriptions.page_problem = None;
                                        if skipped > 0 {
                                            app.subscriptions.problems.insert(
                                                subscription.id.clone(),
                                                format!(
                                                    "已添加订阅，但有 {skipped} 行无法转换，已跳过"
                                                ),
                                            );
                                        }
                                        crate::features::logging::info(
                                            "subscription",
                                            &format!("订阅已添加，跳过 {skipped} 行"),
                                        );
                                        app.refresh_subscriptions();
                                        app.regenerate_runtime(cx);
                                        // The subscription is on the
                                        // subscriptions page, so the user is
                                        // taken there to see it.
                                        app.enter_page(Page::Subscriptions, cx);
                                    }
                                    Err(error) => {
                                        crate::features::logging::error(
                                            "subscription",
                                            &format!("添加订阅失败：{error}"),
                                        );
                                        app.subscriptions.page_problem = Some(error);
                                        // The failure is on the subscriptions
                                        // page too, so the user is taken there
                                        // to see it.
                                        app.enter_page(Page::Subscriptions, cx);
                                    }
                                }
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => {
                            this.update(&mut cx, |app, cx| {
                                app.subscriptions.loading = false;
                                app.subscriptions.finish_pending(&pending_id);
                                app.subscriptions.page_problem =
                                    Some("添加订阅任务意外中断".to_string());
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                    }
                }
            }
        });
        self.keep_subscription_task(task);
    }

    /// The line the program log writes when a subscription was updated.
    ///
    /// The name of the subscription is in it, so the log says which one it
    /// was: a round updates several subscriptions, and the log has one line
    /// for each of them.
    fn subscription_updated_message(subscription: &Subscription) -> String {
        format!("订阅已更新：{}", subscription.name)
    }

    /// The line the program log writes when a subscription could not be
    /// updated.
    ///
    /// The name is in it, so the log says which subscription failed: a round
    /// updates several subscriptions, and each of them has its own line.
    fn subscription_failed_message(name: &str, error: &str) -> String {
        format!("更新订阅失败（{name}）：{error}")
    }

    pub fn update_subscription(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(subscription) = self
            .subscriptions
            .items
            .iter()
            .find(|item| item.id == id)
            .cloned()
        else {
            self.subscriptions.page_problem = Some("未找到要更新的订阅".to_string());
            cx.notify();
            return;
        };
        let Some(store) = self.subscription_store.clone() else {
            self.subscriptions.page_problem = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        };

        // The update starts with a clean card: the markers of the last update
        // are gone, so a card does not keep saying what happened last time
        // while the new update is running.
        self.subscriptions.page_problem = None;
        self.subscriptions.problems.remove(&id);
        if let Some(store) = &self.subscription_store {
            let _ = store.clear_error(&id);
        }
        // The list is read again, so the card does not keep saying what
        // happened last time while the new update is running.
        self.refresh_subscriptions();
        if !self.subscriptions.busy_ids.contains(&id) {
            self.subscriptions.busy_ids.push(id.clone());
        }
        cx.notify();

        let (tx, rx) = channel::<Result<Subscription, String>>();
        let update_id = id.clone();
        // The name is kept, so the log says which subscription failed.
        let name = subscription.name.clone();
        std::thread::spawn(move || {
            let result = fetch_subscription(&subscription.url, &subscription.user_agent)
                .and_then(|payload| store.mark_updated(&update_id, &payload))
                .inspect_err(|error| {
                    let _ = store.set_error(&update_id, error);
                });
            let _ = tx.send(result);
        });

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        Ok(result) => {
                            this.update(&mut cx, |app, cx| {
                                app.subscriptions.busy_ids.retain(|busy_id| busy_id != &id);
                                match result {
                                    Err(error) => {
                                        crate::features::logging::error(
                                            "subscription",
                                            &App::subscription_failed_message(&name, &error),
                                        );
                                        let _ = error;
                                    }
                                    Ok(subscription) => {
                                        crate::features::logging::info(
                                            "subscription",
                                            &App::subscription_updated_message(&subscription),
                                        );
                                    }
                                }
                                app.refresh_subscriptions();
                                // The nodes of the subscription changed ✓, so
                                // the members that point at the ones that are
                                // gone are left out ✓.
                                app.tidy_policy_groups();
                                // The nodes of the subscription changed ✓,
                                // so the core does what the settings say ✓.
                                app.regenerate_runtime_after_subscription(cx);
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => {
                            this.update(&mut cx, |app, cx| {
                                app.subscriptions.busy_ids.retain(|busy_id| busy_id != &id);
                                app.subscriptions
                                    .problems
                                    .insert(id.clone(), "更新订阅任务意外中断".to_string());
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                    }
                }
            }
        });
        self.keep_subscription_task(task);
    }

    /// Keeps the task of a subscription that is being added or updated.
    ///
    /// A task that is dropped is cancelled, so the tasks are kept until
    /// nothing is in flight any more; then every task that is still held has
    /// finished.
    fn keep_subscription_task(&mut self, task: Task<()>) {
        if self.subscriptions.pending.is_empty() && self.subscriptions.busy_ids.is_empty() {
            self._subscription_tasks.clear();
        }
        self._subscription_tasks.push(task);
    }

    /// Reads the runtime configuration the user wrote and gives it to the
    /// core.
    ///
    /// The user may edit the runtime configuration in the editor of the system
    /// and save it ✓; the program reads it back ✓, writes it into the
    /// configuration of the program ✓ (so the next time the runtime
    /// configuration is written, the change is still there ✓), and tells the
    /// core to read it again ✓.
    pub fn reload_runtime_config(&mut self, cx: &mut Context<Self>) {
        // The reason of the last try is gone ✓, so the page does not keep
        // saying it ✓.
        self.settings.runtime_config_error = None;
        let path = match core_manager::runtime_config_path() {
            Ok(path) => path,
            Err(error) => {
                self.report_runtime_problem(format!("找不到运行时配置：{error}"), cx);
                return;
            }
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                self.report_runtime_problem(format!("读运行时配置失败：{error}"), cx);
                return;
            }
        };
        let value: serde_yaml::Value = match serde_yaml::from_str(&text) {
            Ok(value) => value,
            Err(error) => {
                self.report_runtime_problem(format!("运行时配置不是对的 YAML：{error}"), cx);
                return;
            }
        };
        // The change goes into the configuration of the program ✓, so the next
        // time the runtime configuration is written, it is still there ✓.
        if let Err(error) = MihomoSettings::take_custom(cx, value) {
            self.report_runtime_problem(format!("配置没有存下：{error}"), cx);
            return;
        }
        let controller = match mihomo_controller::read_controller(&path) {
            Ok(controller) => controller,
            Err(error) => {
                self.report_runtime_problem(format!("找不到内核的接口：{error}"), cx);
                return;
            }
        };
        if let Err(error) = mihomo_controller::reload_config(&controller, &path) {
            self.report_runtime_problem(format!("内核没有收下新的配置：{error}"), cx);
            return;
        }
        crate::features::logging::info("core", "运行时配置已经重新加载");
        cx.notify();
    }

    /// Says that the runtime configuration could not be reloaded.
    fn report_runtime_problem(&mut self, message: String, cx: &mut Context<Self>) {
        crate::features::logging::error("core", &message);
        self.settings.runtime_config_error = Some(message);
        cx.notify();
    }

    /// Looks for a new version of the program ✓.
    ///
    /// The releases of the repository the configuration names ✓ are read from
    /// GitHub ✓. The work happens on a thread of its own ✓, so the interface
    /// does not wait for the network ✓.
    ///
    /// A network that does not answer ✓ is not a failure ✓: the page says
    /// that nothing was found ✓.
    pub fn check_app_update(&mut self, cx: &mut Context<Self>) {
        let repository = ApplicationSettings::update_repository(cx);
        let current = env!("CARGO_PKG_VERSION").to_string();
        self.app_update.checking = true;
        self.app_update.message = None;
        self.app_update.release = None;
        self.app_update.stage = app_update::UpdateStage::Idle;
        cx.notify();

        let (tx, rx) = channel::<Result<app_update::Release, String>>();
        std::thread::spawn(move || {
            let _ = tx.send(app_update::fetch_latest_release(&repository));
        });

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = loop {
                    match rx.try_recv() {
                        Ok(result) => break result,
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => return,
                    }
                };
                this.update(&mut cx, |app, cx| {
                    app.app_update.checking = false;
                    app.app_update.release = None;
                    app.app_update.message = Some(match result {
                        Ok(release) if app_update::is_newer(&release.tag_name, &current) => {
                            let tag = release.tag_name.clone();
                            app.app_update.release = Some(release);
                            format!("有新版本：{tag}")
                        }
                        Ok(_) => format!("已经是最新了（{current}）"),
                        // The network did not answer ✓: that is not a failure
                        // ✓, only that nothing was found ✓.
                        Err(_) => "没查到新版本（可能没有网，或仓库里还没有发布）".to_string(),
                    });
                    cx.notify();
                })
                .ok();
            }
        });
        self._app_update_task = Some(task);
    }

    /// Downloads the new version of the program and puts it in place of this
    /// one.
    ///
    /// The download runs on a thread of its own, and the page says how far it
    /// has come. On Windows the program is replaced and started again, so this
    /// one quits; on macOS the disk image is opened and the user moves the
    /// program into place.
    pub fn install_app_update(&mut self, cx: &mut Context<Self>) {
        if self.app_update.stage.is_running() {
            return;
        }
        let Some(release) = self.app_update.release.clone() else {
            return;
        };
        let platform = app_update::TargetPlatform::current();
        let (plan, asset) = app_update::plan_for(&release.assets, platform);
        let Some(asset) = asset else {
            let app_update::UpdatePlan::Unavailable(reason) = plan else {
                return;
            };
            self.app_update.stage = app_update::UpdateStage::Failed { message: reason };
            cx.notify();
            return;
        };

        let version = release.tag_name.clone();
        let progress = Arc::new(RwLock::new(app_update::UpdateProgress::default()));
        let progress_for_task = Arc::clone(&progress);
        self.app_update.stage = app_update::UpdateStage::Running(Default::default());
        cx.notify();

        let (tx, rx) =
            channel::<Result<app_update::install::Applied, app_update::install::InstallError>>();
        std::thread::spawn(move || {
            let _ = tx.send(app_update::install::apply(&asset, &plan, progress));
        });

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let mut last = app_update::UpdateProgress::default();
                loop {
                    if let Ok(progress) = progress_for_task.read() {
                        if *progress != last {
                            last = progress.clone();
                            this.update(&mut cx, |app, cx| {
                                app.app_update.stage =
                                    app_update::UpdateStage::Running(last.clone());
                                cx.notify();
                            })
                            .ok();
                        }
                    }

                    match rx.try_recv() {
                        Ok(result) => {
                            let mut restart = false;
                            this.update(&mut cx, |app, cx| {
                                app.app_update.stage = match result {
                                    Ok(app_update::install::Applied::Replaced { verified }) => {
                                        restart = true;
                                        app_update::UpdateStage::Done {
                                            version: version.clone(),
                                            message: if verified {
                                                format!("已更新到 {version}，程序正在用新版本重启")
                                            } else {
                                                format!(
                                                    "已更新到 {version}（这个版本没有校验和可对），程序正在用新版本重启"
                                                )
                                            },
                                        }
                                    }
                                    Ok(app_update::install::Applied::ImageOpened { path }) => {
                                        app_update::UpdateStage::Done {
                                            version: version.clone(),
                                            message: format!(
                                                "已下载 {version} 并打开镜像：把 ClashHub 拖进「应用程序」就装好了（{}）",
                                                path.display()
                                            ),
                                        }
                                    }
                                    Err(error) => app_update::UpdateStage::Failed {
                                        message: error.to_string(),
                                    },
                                };
                                cx.notify();
                                if restart {
                                    if crate::role::is_window_process() {
                                        // The new program is started once the
                                        // host has quit, so the tray and the
                                        // core are never run twice.
                                        crate::window_ipc::hand_over_to_new_program();
                                    } else {
                                        // The new program is already started:
                                        // this one goes away.
                                        cx.quit();
                                    }
                                }
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => {
                            this.update(&mut cx, |app, cx| {
                                app.app_update.stage = app_update::UpdateStage::Failed {
                                    message: "下载任务意外中断，请重试".to_string(),
                                };
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                    }
                }
            }
        });
        self._app_install_task = Some(task);
    }

    /// Opens the PAC file of the system proxy in the editor of the system.
    pub fn open_system_proxy_pac(&mut self, cx: &mut Context<Self>) {
        match system_proxy::pac_path() {
            Ok(path) => cx.open_with_system(&path),
            Err(error) => crate::features::logging::error(
                "system-proxy",
                &format!("找不到 PAC 文件：{error}"),
            ),
        }
    }

    /// Watches for the rounds of the automatic update that are due.
    ///
    /// The program-wide switch says whether subscriptions are updated at all;
    /// every subscription has a switch of its own that says whether it takes
    /// part in that. A subscription that has turned its own switch off is left
    /// out.
    pub fn start_subscription_auto_update(&mut self, cx: &mut Context<Self>) {
        crate::features::logging::info("subscription", "自动更新已启动");
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    cx.background_executor()
                        .timer(AUTO_UPDATE_CHECK_INTERVAL)
                        .await;
                    // The application is gone: there is nothing left to update.
                    if this
                        .update(&mut cx, |app, cx| app.update_due_subscriptions(cx))
                        .is_err()
                    {
                        break;
                    }
                }
            }
        });
        // The newest window takes the automatic update over from the one
        // before. Replacing the task cancels it, so there is only ever one
        // watch, however many windows the program has had.
        cx.default_global::<AutoUpdateState>().task = Some(task);
    }

    /// Runs the round of the automatic update, if one is due.
    ///
    /// The round is one for the whole set: every subscription that takes part
    /// is downloaded at the same time, and the runtime configuration is written
    /// once, when they are all done.
    fn update_due_subscriptions(&mut self, cx: &mut Context<Self>) {
        let program_wide = ApplicationSettings::subscription_auto_update(cx);
        let interval = auto_update_interval(ApplicationSettings::subscription_update_interval(cx));
        let now = now_seconds();

        let Some(store) = self.subscription_store.clone() else {
            self.subscriptions.page_problem = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        };
        let last_ran_at = match store.last_auto_update_round() {
            Ok(last_ran_at) => last_ran_at,
            Err(error) => {
                crate::features::logging::error(
                    "subscription",
                    &format!("读取定期更新时间失败：{error}"),
                );
                return;
            }
        };
        if !auto_update::round_due(program_wide, last_ran_at, now, interval) {
            return;
        }
        let members = auto_update::round_members(program_wide, &self.subscriptions.items);
        if members.is_empty() {
            return;
        }

        // The time of the round is remembered before it starts, so a slow round
        // does not make the next one run on top of it, and a round that fails
        // waits for another interval instead of being tried on every check.
        // Without the time there is no clock, so the round is not run at all:
        // it would be run again on every check.
        if let Err(error) = store.record_auto_update_round(now) {
            crate::features::logging::error(
                "subscription",
                &format!("记录定期更新时间失败：{error}"),
            );
            return;
        }
        crate::features::logging::info(
            "subscription",
            &format!("开始定期更新，共 {} 个订阅", members.len()),
        );
        self.update_subscriptions_in_round(members, cx);
    }

    /// Downloads the subscriptions of one round at the same time.
    ///
    /// Every subscription is fetched on a thread of its own, so one slow server
    /// does not hold up the others. When they are all done, the list is
    /// refreshed and the runtime configuration is written once for the whole
    /// round.
    fn update_subscriptions_in_round(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        let Some(store) = self.subscription_store.clone() else {
            self.subscriptions.page_problem = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        };
        // The subscriptions that were removed in the meantime are left out.
        let targets: Vec<Subscription> = ids
            .iter()
            .filter_map(|id| {
                self.subscriptions
                    .items
                    .iter()
                    .find(|subscription| &subscription.id == id)
                    .cloned()
            })
            .collect();
        if targets.is_empty() {
            return;
        }

        self.subscriptions.page_problem = None;
        self.subscriptions.problems.clear();
        for target in &targets {
            if !self.subscriptions.busy_ids.contains(&target.id) {
                self.subscriptions.busy_ids.push(target.id.clone());
            }
        }
        cx.notify();

        // The name of the subscription comes back with its result, so the log
        // says which one failed without looking it up again.
        let (tx, rx) = channel::<(String, String, Result<Subscription, String>)>();
        for target in targets {
            let tx = tx.clone();
            let store = store.clone();
            std::thread::spawn(move || {
                let id = target.id.clone();
                let name = target.name.clone();
                let result = fetch_subscription(&target.url, &target.user_agent)
                    .and_then(|payload| store.mark_updated(&id, &payload))
                    .inspect_err(|error| {
                        let _ = store.set_error(&id, error);
                    });
                let _ = tx.send((id, name, result));
            });
        }
        // The sender is dropped here, so the channel closes when the last
        // thread is done and the reader knows the round is over.
        drop(tx);

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let mut failed = 0usize;
                loop {
                    match rx.try_recv() {
                        Ok((id, name, result)) => {
                            let error = this
                                .update(&mut cx, |app, cx| {
                                    app.subscriptions.busy_ids.retain(|busy_id| busy_id != &id);
                                    let error = match result {
                                        Ok(subscription) => {
                                            crate::features::logging::info(
                                                "subscription",
                                                &App::subscription_updated_message(&subscription),
                                            );
                                            None
                                        }
                                        Err(error) => {
                                            crate::features::logging::error(
                                                "subscription",
                                                &App::subscription_failed_message(&name, &error),
                                            );
                                            Some(error)
                                        }
                                    };
                                    cx.notify();
                                    error
                                })
                                .unwrap_or(None);
                            if error.is_some() {
                                failed += 1;
                                // The error of the subscription is on its own
                                // card: the store keeps it.
                            }
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => break,
                    }
                }
                // The whole round is done: the list is refreshed and the
                // runtime configuration is written once.
                this.update(&mut cx, |app, cx| {
                    app.refresh_subscriptions();
                    // The nodes changed ✓, so the core does what the settings
                    // say ✓.
                    app.regenerate_runtime_after_subscription(cx);
                    crate::features::logging::info(
                        "subscription",
                        &format!("定期更新完成，{} 个订阅失败", failed),
                    );
                    cx.notify();
                })
                .ok();
            }
        });
        self._subscription_round_task = Some(task);
    }

    pub fn save_subscription_settings(
        &mut self,
        id: String,
        patch: SubscriptionSettingsPatch,
        cx: &mut Context<Self>,
    ) {
        let Some(store) = self.subscription_store.clone() else {
            self.subscriptions.page_problem = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        };
        match store.update_settings(&id, patch) {
            Ok(_) => {
                self.subscriptions.problems.remove(&id);
                self.close_subscription_editor();
            }
            Err(error) => {
                self.subscriptions.problems.insert(id, error);
            }
        }
        self.refresh_subscriptions();
        // A subscription that is off does not give its nodes to the core ✓,
        // so the members that point at them are left out ✓.
        self.tidy_policy_groups();
        self.regenerate_runtime(cx);
        cx.notify();
    }

    pub fn toggle_subscription(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(subscription) = self
            .subscriptions
            .items
            .iter()
            .find(|item| item.id == id)
            .cloned()
        else {
            self.subscriptions.page_problem = Some("未找到订阅".to_string());
            cx.notify();
            return;
        };
        let patch = SubscriptionSettingsPatch {
            enabled: Some(!subscription.enabled),
            ..SubscriptionSettingsPatch::default()
        };
        self.save_subscription_settings(id, patch, cx);
    }

    /// Opens the dialog that adds a subscription.
    pub fn open_add_subscription_dialog(&mut self, cx: &mut Context<Self>) {
        self.subscriptions.add_dialog_open = true;
        cx.notify();
    }

    /// Closes the dialog that adds a subscription.
    pub fn close_add_subscription_dialog(&mut self, cx: &mut Context<Self>) {
        self.subscriptions.add_dialog_open = false;
        cx.notify();
    }

    pub fn open_subscription_editor(&mut self, id: String, cx: &mut Context<Self>) {
        self.subscriptions.edit_target = self
            .subscriptions
            .items
            .iter()
            .find(|item| item.id == id)
            .cloned();
        self.subscriptions.edit_dialog_open = self.subscriptions.edit_target.is_some();
        cx.notify();
    }

    pub fn close_subscription_editor(&mut self) {
        self.subscriptions.edit_dialog_open = false;
        self.subscriptions.edit_target = None;
    }

    pub fn request_delete_subscription(&mut self, id: String, cx: &mut Context<Self>) {
        self.subscriptions.delete_target = self
            .subscriptions
            .items
            .iter()
            .find(|item| item.id == id)
            .cloned();
        self.subscriptions.delete_dialog_open = self.subscriptions.delete_target.is_some();
        cx.notify();
    }

    pub fn close_delete_subscription_dialog(&mut self, cx: &mut Context<Self>) {
        self.subscriptions.delete_dialog_open = false;
        self.subscriptions.delete_target = None;
        cx.notify();
    }

    pub fn confirm_delete_subscription(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.subscriptions.delete_target.clone() else {
            return;
        };
        if let Some(store) = &self.subscription_store {
            if let Err(error) = store.remove(&target.id) {
                self.subscriptions.problems.insert(target.id.clone(), error);
            }
        } else {
            self.subscriptions.page_problem = Some("订阅数据库不可用".to_string());
        }
        self.refresh_subscriptions();
        // The nodes of the subscription are gone ✓, so the members that
        // point at them are left out ✓.
        self.tidy_policy_groups();
        self.regenerate_runtime(cx);
        self.close_delete_subscription_dialog(cx);
        cx.notify();
    }

    pub fn start_core(&mut self, cx: &mut Context<Self>) {
        if self.core_run.is_busy() || self.core_run.running_pid().is_some() {
            return;
        }
        crate::features::logging::info("core", "开始启动内核");
        let (executable, pid_path, log_path) = match core_paths() {
            Ok(paths) => paths,
            Err(error) => {
                self.core_run = CoreRunState::Failed(error);
                cx.notify();
                return;
            }
        };
        if !executable.exists() {
            self.core_run = CoreRunState::Failed("内核未安装，请先安装 mihomo".to_string());
            cx.notify();
            return;
        }
        let custom = runtime_settings(cx);
        let health_check = provider_health_check(cx);
        let config = match core_manager::runtime_config_path() {
            Ok(path) => path,
            Err(error) => {
                self.core_run = CoreRunState::Failed(error.to_string());
                cx.notify();
                return;
            }
        };
        let Some(store) = self.subscription_store.clone() else {
            self.core_run =
                CoreRunState::Failed("订阅数据库不可用，无法生成运行时配置".to_string());
            cx.notify();
            return;
        };
        let data_dir = match core_manager::app_data_dir() {
            Ok(path) => path,
            Err(error) => {
                self.core_run = CoreRunState::Failed(error.to_string());
                cx.notify();
                return;
            }
        };

        self.core_run = CoreRunState::Starting { geodata: None };
        cx.notify();

        // The TUN interface can only be made by an administrator ✓, so a core
        // with the TUN on ✓ has to be started by the service ✓.
        let needs_root = core_service::needs_root(&custom);
        if needs_root {
            crate::features::logging::info(
                "core",
                "内核开着 TUN，需要管理员权限：内核由系统服务来起",
            );
        }
        let geodata_progress = Arc::new(RwLock::new(GeodataProgress::default()));
        let geodata_for_worker = Arc::clone(&geodata_progress);
        let (tx, rx) = channel::<Result<u32, String>>();
        std::thread::spawn(move || {
            let result = match geodata::download_missing(&data_dir, &geodata_for_worker) {
                Err(problem) => Err(problem),
                Ok(()) => match regenerate(&custom, &store, &config, &health_check) {
                    // The warnings are not a failure ✓: the configuration is
                    // written ✓, so the core starts ✓.
                    Ok(warnings) => {
                        if !warnings.is_empty() {
                            crate::features::logging::warn(
                                "core",
                                &format!("运行时配置有 {} 条提醒", warnings.len()),
                            );
                            for warning in warnings {
                                crate::features::logging::warn("core", &warning);
                            }
                        }
                        start_core_with_elevation(
                            &executable,
                            &data_dir,
                            &config,
                            &pid_path,
                            &log_path,
                            needs_root,
                        )
                    }
                    Err(problem) => Err(problem),
                },
            };
            let _ = tx.send(result);
        });

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        Ok(result) => {
                            this.update(&mut cx, |app, cx| {
                                app.core_run = match result {
                                    Ok(pid) => CoreRunState::Running { pid },
                                    Err(message) => CoreRunState::Failed(message),
                                };
                                match &app.core_run {
                                    CoreRunState::Running { pid } => {
                                        crate::features::logging::info(
                                            "core",
                                            &format!("内核已启动（PID {pid}）"),
                                        );
                                    }
                                    CoreRunState::Failed(message) => {
                                        crate::features::logging::error(
                                            "core",
                                            &format!("内核启动失败：{message}"),
                                        );
                                    }
                                    _ => {}
                                }
                                // The core runs with the configuration that
                                // has the port of the settings, so the PAC file is
                                // written again: it holds the port the core
                                // listens on.
                                if let Err(error) = system_proxy::refresh(cx) {
                                    crate::features::logging::error(
                                        "system-proxy",
                                        &format!("设置系统代理失败：{error}"),
                                    );
                                }
                                app._core_process_task = None;
                                app.start_core_watch(cx);
                                // The core runs with a new configuration, so
                                // what it has is read again: the nodes it knows
                                // are the ones the node page shows. The
                                // controller needs a moment to listen, so the
                                // read waits for it.
                                app.refresh_nodes_when_the_core_is_ready(cx);
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            let snapshot = geodata_progress
                                .read()
                                .ok()
                                .map(|p| p.clone())
                                .filter(|p| p.total_files > 0);
                            this.update(&mut cx, |app, cx| {
                                if let (CoreRunState::Starting { geodata }, Some(snapshot)) =
                                    (&mut app.core_run, snapshot)
                                {
                                    if geodata.as_ref() != Some(&snapshot) {
                                        *geodata = Some(snapshot);
                                        cx.notify();
                                    }
                                }
                            })
                            .ok();
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => break,
                    }
                }
            }
        });
        self._core_process_task = Some(task);
    }

    pub fn stop_core(&mut self, cx: &mut Context<Self>) {
        if self.core_run.is_busy() {
            return;
        }
        crate::features::logging::info("core", "开始停止内核");
        let (executable, pid_path, _) = match core_paths() {
            Ok(paths) => paths,
            Err(error) => {
                self.core_run = CoreRunState::Failed(error);
                cx.notify();
                return;
            }
        };

        self.core_run = CoreRunState::Stopping;
        cx.notify();

        let (tx, rx) = channel::<Result<bool, String>>();
        std::thread::spawn(move || {
            // A core the service runs ✓ is of root ✓, so the program cannot
            // stop it ✓ — the service does ✓.
            let result = match core_manager::app_data_dir() {
                Ok(data_dir) if core_service::is_running(&data_dir) => {
                    match core_service::send(&data_dir, "stop") {
                        Ok(()) => Ok(true),
                        Err(error) => Err(error),
                    }
                }
                _ => stop_recorded(&executable, &pid_path, std::time::Duration::from_secs(5)),
            };
            let _ = tx.send(result);
        });

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        Ok(result) => {
                            this.update(&mut cx, |app, cx| {
                                app._core_process_task = None;
                                match result {
                                    Ok(_) if app.pending_core_start => {
                                        app.pending_core_start = false;
                                        app.core_run = CoreRunState::Stopped;
                                        app.start_core(cx);
                                    }
                                    Ok(_) => app.core_run = CoreRunState::Stopped,
                                    Err(message) => {
                                        app.pending_core_start = false;
                                        app.core_run = CoreRunState::Failed(message);
                                    }
                                }
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => break,
                    }
                }
            }
        });
        self._core_process_task = Some(task);
    }

    pub fn restart_core(&mut self, cx: &mut Context<Self>) {
        if self.core_run.is_busy() {
            return;
        }
        crate::features::logging::info("core", "重启内核");
        self.pending_core_start = true;
        self.stop_core(cx);
    }

    /// Writes the runtime configuration after a subscription update ✓ and does
    /// what the setting says to the core ✓.
    ///
    /// The nodes of the subscription changed ✓, so the core has to read the
    /// configuration again ✓. The settings say how ✓: it reads it again
    /// without stopping ✓, or it is restarted ✓, or it is left alone ✓.
    fn regenerate_runtime_after_subscription(&mut self, cx: &mut Context<Self>) {
        let action = ApplicationSettings::core_after_update(cx);
        match action {
            CoreAction::Reload => {
                crate::features::logging::info("core", "订阅更新了，内核重读配置")
            }
            CoreAction::Restart => crate::features::logging::info("core", "订阅更新了，内核重启"),
            CoreAction::None => crate::features::logging::info("core", "订阅更新了，内核不动"),
        }
        self.regenerate_runtime_with(cx, action);
    }

    /// Reads the report of the address the machine goes out by again.
    ///
    /// The report belongs to the program and not to this window: the panel of
    /// the menu bar icon and the floating window show it, and they are there
    /// while the main window is closed. So the read is asked of the program,
    /// and the program reads the report again when the node the machine goes
    /// out by changes.
    ///
    /// This is the button on the card: the user asked, so a read of the day is
    /// spent even when the report is still fresh ✓.
    pub fn refresh_ip_report(&mut self, cx: &mut Context<Self>) {
        crate::features::ipok::refresh(cx);
    }

    /// Opens the overview and points at the card of the report.
    ///
    /// The panel of the menu bar icon calls this: clicking the report there
    /// opens the main window on the overview, and the card of the report is
    /// marked, so the user sees where the report is.
    pub fn show_report(&mut self, cx: &mut Context<Self>) {
        self.highlight_report = true;
        self.enter_page(Page::Dashboard, cx);
        // The mark fades after a while, so the card is not marked for good.
        cx.spawn(move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                cx.background_executor()
                    .timer(Duration::from_millis(2500))
                    .await;
                let _ = this.update(&mut cx, |app, cx| {
                    app.highlight_report = false;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Navigates to `page` and refreshes any state that page depends on.
    pub fn enter_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.current_page = page;
        if page == Page::Core {
            self.refresh_installed_version(cx);
            self.refresh_core_state(cx);
        }
        if page == Page::Dashboard {
            // The overview shows the report of the address the machine goes
            // out by. The report that is here is shown at once ✓, and the site
            // is asked only when it has aged ✓: opening the page does not spend
            // a read of the day ✓.
            crate::features::ipok::ensure_report(cx);
            // The traffic and the memory of the core are read in the background
            // all the time, so there is nothing to start here: the samples are
            // already there when the page opens.
        }
        if page.shows_connections() {
            // The connections of the core arrive over its WebSocket
            // interface. The policy view counts them on the links of its
            // diagram, so it reads them as well as the connections page.
            self.start_connections(cx);
        }
        if page == Page::Nodes || page == Page::PolicyGroups {
            self.refresh_nodes(cx);
        }
        if page == Page::PolicyGroups {
            // A policy group picks exit groups and nodes, so both have to be
            // known before the page is shown. The rules point at the policy
            // groups, so they are read as well. The saved configurations are
            // listed in the policy management. All of it is read on a thread
            // of its own: it takes a few hundred milliseconds.
            self.load_policy_page(cx);
            // The core says which member every group has picked, so the page
            // can show the delay of the node a group is really using.
            self.refresh_policy_selections(cx);
        }
        cx.notify();
    }

    /// Reads what the policy page shows, on a thread of its own.
    ///
    /// The page shows what it has until the answer is there: the window does not
    /// wait for the database.
    pub fn load_policy_page(&mut self, cx: &mut Context<Self>) {
        let Some(store) = self.subscription_store.clone() else {
            let reason = "订阅数据库不可用".to_string();
            self.node_groups.error = Some(reason.clone());
            self.policy_groups.error = Some(reason.clone());
            self.routing_rules.error = Some(reason);
            cx.notify();
            return;
        };
        let nodes = self.node_entries();
        let geo = Self::geo_settings(cx.global::<MihomoSettings>());
        let presets_dir = policy_presets::store::presets_dir().ok();
        let (tx, rx) = channel::<PolicyPageData>();
        std::thread::spawn(move || {
            let _ = tx.send(read_policy_page(
                &store,
                &nodes,
                geo,
                presets_dir.as_deref(),
            ));
        });
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        Ok(data) => {
                            this.update(&mut cx, |app, cx| app.apply_policy_page(data, cx))
                                .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(50))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => break,
                    }
                }
            }
        });
        self._policy_page_task = Some(task);
    }

    /// Puts what the thread read into the state of the page.
    fn apply_policy_page(&mut self, data: PolicyPageData, cx: &mut Context<Self>) {
        match data.node_groups {
            Ok(groups) => {
                self.node_groups.groups = groups;
                self.node_groups.error = None;
            }
            Err(error) => self.node_groups.error = Some(error),
        }
        self.node_groups.members = data.members;
        if let Some(error) = data.errors.into_iter().next() {
            self.node_groups.error = Some(error);
        }
        match data.policy_groups {
            Ok(groups) => {
                // The built-in group 漏网之鱼 is not one of the policy groups of
                // the list: it is the group the traffic that matches no rule goes
                // through.
                let mut fallback = None;
                let mut list = Vec::new();
                for group in groups {
                    if policy_groups::is_fallback_group(&group) {
                        fallback = Some(group);
                    } else {
                        list.push(group);
                    }
                }
                self.policy_groups.groups = list;
                self.policy_groups.fallback = fallback;
                self.policy_groups.error = None;
                if let Some(store) = self.subscription_store.clone() {
                    self.ensure_default_group(&store);
                }
            }
            Err(error) => self.policy_groups.error = Some(error),
        }
        match data.rules {
            Ok(rules) => {
                self.routing_rules.rules = rules;
                self.routing_rules.error = None;
            }
            Err(error) => self.routing_rules.error = Some(error),
        }
        self.policy_presets.presets = data.presets;
        cx.notify();
    }

    /// Writes the nodes of every group into the database.
    fn sync_group_members(&mut self, cx: &mut Context<Self>) {
        let Some(store) = &self.subscription_store else {
            return;
        };
        let groups = self.node_groups.groups.clone();
        let nodes = self.node_entries();
        // The names of the nodes of every group come back with the matching, so
        // they are not worked out twice.
        match node_groups::store::sync_members(store, &groups, &nodes) {
            Ok(members) => self.node_groups.members = members,
            Err(error) => self.node_groups.error = Some(error),
        }
        cx.notify();
    }

    /// Shows or hides the nodes of a group.
    /// Imports the groups of an earlier version from `node-groups.yaml`.
    ///
    /// The groups moved into the database. A file that is still there is read
    /// once and then set aside, so the groups of an existing installation are
    /// not lost.
    fn import_legacy_groups(&mut self) {
        let Some(store) = &self.subscription_store else {
            return;
        };
        let Ok(directory) = core_manager::app_data_dir() else {
            return;
        };
        let path = directory.join("node-groups.yaml");
        if !path.exists() {
            return;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            return;
        };
        #[derive(serde::Deserialize)]
        struct LegacyGroups {
            #[serde(default)]
            groups: Vec<NodeGroup>,
        }
        let legacy: LegacyGroups = match serde_yaml::from_str(&text) {
            Ok(legacy) => legacy,
            Err(_) => return,
        };
        for (position, mut group) in legacy.groups.into_iter().enumerate() {
            group.position = position as i64;
            if node_groups::store::save(store, &group).is_err() {
                return;
            }
        }
        let _ = std::fs::rename(&path, path.with_extension("yaml.migrated"));
    }

    /// Writes the default groups and rules into the database, when it is empty.
    ///
    /// A new installation has no groups and no rules of its own, so it starts
    /// with the ones of the default file. A database that holds something
    /// already is the user's, and it is left alone.
    fn seed_default_policy(&mut self) {
        let Some(store) = &self.subscription_store else {
            return;
        };
        match default_policy::seed(store) {
            Ok(true) => logging::info("app", "已写入默认的策略分组和路由规则"),
            Ok(false) => {}
            Err(error) => logging::error("app", &format!("写入默认策略失败：{error}")),
        }
    }

    /// Writes the exit groups the program ships with, when the machine has
    /// none.
    ///
    /// A new installation has no exit groups of its own ✓, so it starts with
    /// the ones the program ships with ✓. A machine that has groups of its own
    /// keeps them ✓: those are the user's ✓, and the preset ones are added
    /// when the user asks for them ✓ (the 导入预置分组 button ✓).
    fn seed_exit_groups(&mut self) {
        let Some(store) = &self.subscription_store else {
            return;
        };
        let existing = match node_groups::store::load(store) {
            Ok(groups) => groups,
            Err(error) => {
                logging::error("app", &format!("读取出口分组失败：{error}"));
                return;
            }
        };
        if !existing.is_empty() {
            return;
        }
        let presets = match node_groups::preset::groups() {
            Ok(presets) => presets,
            Err(error) => {
                logging::error("app", &format!("读取预置出口分组失败：{error}"));
                return;
            }
        };
        for (position, mut preset) in presets.into_iter().enumerate() {
            preset.position = position as i64;
            if let Err(error) = node_groups::store::save(store, &preset) {
                logging::error("app", &format!("写入预置出口分组失败：{error}"));
                return;
            }
        }
        logging::info("app", "已写入预置的出口分组");
    }

    /// Writes the nodes of the subscriptions that have none in the database.
    ///
    /// Subscriptions that were added before the database held the nodes are
    /// filled from their stored YAML, so an existing installation keeps its
    /// nodes without touching the subscriptions.
    fn sync_stored_nodes(&mut self) {
        let Some(store) = &self.subscription_store else {
            return;
        };
        let Ok(subscriptions) = store.list() else {
            return;
        };
        for subscription in subscriptions {
            if subscription.node_count > 0 {
                continue;
            }
            let Ok(yaml) = store.read_profile(&subscription) else {
                continue;
            };
            let nodes = subscription_manager::nodes::nodes_from_profile(&subscription.id, &yaml);
            if nodes.is_empty() {
                continue;
            }
            let _ = store.sync_nodes(&subscription.id, &nodes);
        }
    }

    /// The nodes of the enabled subscriptions, as the pages show them.
    fn node_entries(&self) -> Vec<subscription_manager::nodes::NodeEntry> {
        self.nodes.clone()
    }

    /// Reads the nodes and the delays that were measured before.
    ///
    /// The delays are stored in the database, so every page can show the last
    /// result even when the core is not running.
    fn load_node_catalog(&mut self) {
        if let Ok(nodes) = self.read_node_entries() {
            self.nodes = nodes;
        }
        let Some(store) = &self.subscription_store else {
            return;
        };
        let delays = match store.list_node_delays() {
            Ok(delays) => delays,
            Err(error) => {
                self.subscriptions.page_problem = Some(error);
                return;
            }
        };
        self.subscriptions.latency =
            subscription_manager::nodes::delays_by_runtime_name(&delays, &self.nodes);
        self.apply_board_latencies();
    }

    /// Writes the measured delays to the database.
    ///
    /// The results are keyed by the runtime name; the database knows the nodes by
    /// their own id.
    fn save_measured_delays(&mut self, results: &[(String, Latency)]) {
        let Some(store) = &self.subscription_store else {
            return;
        };
        let ids: HashMap<&str, &str> = self
            .nodes
            .iter()
            .map(|node| (node.runtime_name.as_str(), node.id.as_str()))
            .collect();
        let tested_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or_default();
        let mut delays = Vec::new();
        for (runtime_name, latency) in results {
            let Some(node_id) = ids.get(runtime_name.as_str()) else {
                continue;
            };
            let (delay, via) = match latency {
                Latency::Measured { rtt, via } => (Some(rtt.as_millis() as u64), via.clone()),
                Latency::Failed(reason) => (None, reason.clone()),
                Latency::Pending => continue,
            };
            delays.push(subscription_manager::store::NodeDelay {
                node_id: (*node_id).to_string(),
                delay,
                via,
                tested_at,
            });
        }
        if let Err(error) = store.save_node_delays(&delays) {
            self.subscriptions.page_problem = Some(error);
        }
    }

    /// Puts the shared latency board over the delays the pages show.
    ///
    /// The board holds the results measured through the delay interface, by the
    /// panel or by the window itself; they are newer than the delays kept in
    /// the database or the history of the core, so they win over those.
    fn apply_board_latencies(&mut self) {
        for record in board::snapshot() {
            self.subscriptions
                .latency
                .insert(record.name.clone(), record.latency());
        }
    }

    /// Takes the results another view measured into the pages' delays.
    fn apply_shared_latency(&mut self, records: &[board::Record]) {
        let results: Vec<(String, Latency)> = records
            .iter()
            .map(|record| (record.name.clone(), record.latency()))
            .collect();
        for (name, latency) in &results {
            self.subscriptions
                .latency
                .insert(name.clone(), latency.clone());
        }
        self.save_measured_delays(&results);
    }

    /// The node with the given runtime name, when it is known.
    /// The nodes of the subscriptions that are in use, or the reason they are
    /// missing.
    ///
    /// A database that cannot be read is reported instead of showing an empty
    /// list, so a broken query is not mistaken for "no nodes".
    ///
    /// The subscriptions that are in use are the ones the runtime configuration
    /// holds, so the list and the core agree on which nodes exist.
    fn read_node_entries(&self) -> Result<Vec<subscription_manager::nodes::NodeEntry>, String> {
        let names: HashMap<String, String> = self
            .subscriptions
            .items
            .iter()
            .map(|subscription| (subscription.id.clone(), subscription.name.clone()))
            .collect();
        let prefixes: HashMap<String, String> = self
            .subscriptions
            .items
            .iter()
            .map(|subscription| (subscription.id.clone(), subscription.name_prefix.clone()))
            .collect();
        let Some(store) = &self.subscription_store else {
            return Err("订阅数据库不可用".to_string());
        };
        let now = now_seconds();
        let enabled: Vec<String> = self
            .subscriptions
            .items
            .iter()
            .filter(|subscription| subscription.takes_part(now))
            .map(|subscription| subscription.id.clone())
            .collect();
        let records = store
            .list_nodes(&enabled)
            .map_err(|error| format!("读取节点失败：{error}"))?;
        Ok(subscription_manager::nodes::entries_from_records(
            &records, &names, &prefixes,
        ))
    }

    /// Saves a node group.
    ///
    /// The group is checked before it is written: the core is asked whether it
    /// accepts the runtime configuration the group would produce. The check runs
    /// on a worker thread, so the page stays responsive. `on_result` is called
    /// on the interface thread with the outcome: `Ok` when the core accepted
    /// the change and the group was written, `Err` with the reason when it did
    /// not.
    pub fn save_node_group(
        &mut self,
        group: NodeGroup,
        on_result: impl FnOnce(&mut Context<Self>, RuntimeCheck) + 'static,
        cx: &mut Context<Self>,
    ) {
        if let Err(reason) = node_groups::validate(&group) {
            self.node_groups.error = Some(reason.clone());
            on_result(cx, RuntimeCheck::Refused(reason));
            cx.notify();
            return;
        }
        if self.group_check_running {
            return;
        }
        let mut groups = self.node_groups.groups.clone();
        let mut group = group;
        match groups.iter().position(|existing| existing.id == group.id) {
            Some(index) => {
                group.position = groups[index].position;
                groups[index] = group.clone();
            }
            None => {
                group.position = groups.len() as i64;
                groups.push(group.clone());
            }
        }
        // The core is asked about the configuration the group would produce.
        // Only when it accepts it is the group written.
        let change = RuntimeChange::NodeGroup {
            group: group.clone(),
            groups: groups.clone(),
        };
        self.check_runtime_change(change, on_result, cx);
    }

    /// Asks the core whether it accepts a change to the groups.
    ///
    /// The runtime configuration the change would produce is built and checked
    /// with the core. The check runs on a worker thread, so the page stays
    /// responsive. When the core accepts the configuration the change is
    /// written; when it refuses it, the reason is shown on the page.
    fn check_runtime_change(
        &mut self,
        change: RuntimeChange,
        on_result: impl FnOnce(&mut Context<Self>, RuntimeCheck) + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(store) = self.subscription_store.clone() else {
            let reason = "订阅数据库不可用".to_string();
            self.node_groups.error = Some(reason.clone());
            on_result(cx, RuntimeCheck::Refused(reason));
            cx.notify();
            return;
        };
        let custom = runtime_settings(cx);
        let health_check = provider_health_check(cx);

        // The configuration the change would produce.
        let candidate = match self.candidate_runtime(&store, &change, &custom, &health_check) {
            Ok(value) => value,
            Err(reason) => {
                self.node_groups.error = Some(reason.clone());
                on_result(cx, RuntimeCheck::Refused(reason));
                cx.notify();
                return;
            }
        };

        self.group_check_running = true;
        cx.notify();

        let (tx, rx) = channel::<Result<(), String>>();
        std::thread::spawn(move || {
            let result = core_check::check(&candidate);
            let _ = tx.send(result);
        });

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = loop {
                    match rx.try_recv() {
                        Ok(result) => break result,
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(50))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => return,
                    }
                };
                this.update(&mut cx, |app, cx| {
                    app.group_check_running = false;
                    match result {
                        Ok(()) => {
                            app.commit_runtime_change(&change, cx);
                            on_result(cx, RuntimeCheck::Saved);
                        }
                        Err(reason) => {
                            app.node_groups.error = Some(reason.clone());
                            app.policy_groups.error = Some(reason.clone());
                            on_result(cx, RuntimeCheck::Refused(reason));
                        }
                    }
                    cx.notify();
                })
                .ok();
            }
        });
        self._group_check_task = Some(task);
    }

    /// The runtime configuration a change would produce.
    ///
    /// The change is not written to the database; the configuration is only
    /// built, so the core can be asked whether it accepts it.
    fn candidate_runtime(
        &self,
        store: &SubscriptionStore,
        change: &RuntimeChange,
        custom: &serde_yaml::Value,
        health_check: &ProviderHealthCheck,
    ) -> Result<serde_yaml::Value, String> {
        match change {
            RuntimeChange::NodeGroup { groups, .. } => runtime_config::candidate_runtime(
                custom,
                store,
                Some(groups),
                None,
                None,
                self.policy_groups.fallback.as_ref(),
                health_check,
            ),
            RuntimeChange::NodeGroups { groups } => runtime_config::candidate_runtime(
                custom,
                store,
                Some(groups),
                None,
                None,
                self.policy_groups.fallback.as_ref(),
                health_check,
            ),
            RuntimeChange::PolicyGroup { policies, .. } => runtime_config::candidate_runtime(
                custom,
                store,
                None,
                Some(policies),
                None,
                self.policy_groups.fallback.as_ref(),
                health_check,
            ),
            RuntimeChange::RoutingRule { rules, .. } => runtime_config::candidate_runtime(
                custom,
                store,
                None,
                None,
                Some(rules),
                self.policy_groups.fallback.as_ref(),
                health_check,
            ),
            RuntimeChange::Fallback { group } => runtime_config::candidate_runtime(
                custom,
                store,
                None,
                None,
                None,
                Some(group),
                health_check,
            ),
            RuntimeChange::PolicyConfig {
                exit_groups,
                policy_groups,
                rules,
                ..
            } => {
                // The two built-in groups stay in the database, so the core is
                // asked about the configuration that is really written.
                let (policies, fallback) = policy_presets::after_apply(store, policy_groups)?;
                runtime_config::candidate_runtime(
                    custom,
                    store,
                    Some(exit_groups),
                    Some(&policies),
                    Some(rules),
                    fallback.as_ref(),
                    health_check,
                )
            }
        }
    }

    /// Writes a change the core has accepted.
    fn commit_runtime_change(&mut self, change: &RuntimeChange, cx: &mut Context<Self>) {
        let Some(store) = self.subscription_store.clone() else {
            self.node_groups.error = Some("订阅数据库不可用".to_string());
            return;
        };
        match change {
            RuntimeChange::NodeGroup { group, groups } => {
                match node_groups::store::save(&store, group) {
                    Ok(()) => {
                        self.node_groups.groups = groups.clone();
                        self.node_groups.error = None;
                        self.sync_group_members(cx);
                        // A new exit group joins the built-in group with the
                        // exit groups ✓, so every policy group gets it ✓.
                        self.add_to_default_group(&store, &group.id);
                        // The node groups become the proxy groups of the core,
                        // so the runtime configuration has to follow the change.
                        self.regenerate_runtime(cx);
                    }
                    Err(error) => self.node_groups.error = Some(error),
                }
            }
            RuntimeChange::NodeGroups { groups } => {
                // Every group of the batch is written ✓; one that cannot be
                // written ✓ stops the rest ✓ and says why ✓.
                for group in groups {
                    if let Err(error) = node_groups::store::save(&store, group) {
                        self.node_groups.error = Some(error);
                        return;
                    }
                }
                self.node_groups.groups = groups.clone();
                self.node_groups.error = None;
                self.sync_group_members(cx);
                // The new exit groups join the built-in group with the exit
                // groups ✓, so every policy group gets them ✓.
                for group in groups {
                    self.add_to_default_group(&store, &group.id);
                }
                // The node groups become the proxy groups of the core ✓, so
                // the runtime configuration has to follow the change ✓.
                self.regenerate_runtime(cx);
            }
            RuntimeChange::PolicyGroup { group, policies } => {
                match policy_groups::store::save(&store, group) {
                    Ok(()) => {
                        self.policy_groups.groups = policies.clone();
                        self.policy_groups.error = None;
                        // The policy groups become the proxy groups of the core,
                        // so the runtime configuration has to follow the change.
                        self.regenerate_runtime(cx);
                    }
                    Err(error) => self.policy_groups.error = Some(error),
                }
            }
            RuntimeChange::Fallback { group } => {
                match policy_groups::store::save(&store, group) {
                    Ok(()) => {
                        self.policy_groups.fallback = Some(group.clone());
                        self.policy_groups.error = None;
                        // The built-in group is part of the runtime
                        // configuration, so it has to follow the change.
                        self.regenerate_runtime(cx);
                    }
                    Err(error) => self.policy_groups.error = Some(error),
                }
            }
            RuntimeChange::RoutingRule { rule, rules } => {
                match routing_rules::store::save(&store, rule) {
                    Ok(()) => {
                        self.routing_rules.rules = rules.clone();
                        self.routing_rules.error = None;
                        // The rules are part of the runtime configuration, so it
                        // has to follow the change.
                        self.regenerate_runtime(cx);
                    }
                    Err(error) => self.routing_rules.error = Some(error),
                }
            }
            RuntimeChange::PolicyConfig {
                name,
                exit_groups,
                policy_groups,
                rules,
            } => {
                match policy_presets::apply_to_store(&store, exit_groups, policy_groups, rules) {
                    Ok(()) => {
                        self.policy_presets.error = None;
                        self.policy_presets.notice = Some(format!("已应用「{name}」"));
                        self.node_groups.groups = exit_groups.clone();
                        self.routing_rules.rules = rules.clone();
                        self.node_groups.error = None;
                        self.routing_rules.error = None;
                        // The two built-in groups are the program's own and
                        // stayed in the database, so the list is read again:
                        // they are part of it, and `ensure_default_group` puts
                        // them in place.
                        self.load_policy_groups();
                        // The nodes of the exit groups follow the nodes that are
                        // there now.
                        self.sync_group_members(cx);
                        // The whole configuration is part of the runtime
                        // configuration, so it has to follow the change.
                        self.regenerate_runtime(cx);
                    }
                    Err(error) => self.policy_presets.error = Some(error),
                }
            }
        }
    }

    /// Removes an exit group.
    ///
    /// The exit groups become the proxy groups of the core, and a policy group
    /// may point at one, so the runtime configuration has to follow the change.
    pub fn delete_node_group(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(store) = self.subscription_store.clone() else {
            self.node_groups.error = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        };
        if let Err(error) = node_groups::store::delete(&store, id) {
            self.node_groups.error = Some(error);
            cx.notify();
            return;
        }
        self.node_groups.groups.retain(|group| group.id != id);
        self.node_groups.error = None;
        // The policy groups that held it do not hold it any more ✓, so the
        // runtime configuration has no member that is gone ✓.
        self.remove_exit_group_from_policy_groups(&store, id);
        self.regenerate_runtime(cx);
        cx.notify();
    }

    /// Takes an exit group out of the policy groups that held it.
    fn remove_exit_group_from_policy_groups(&mut self, store: &SubscriptionStore, id: &str) {
        let member = policy_groups::PolicyMember::Group { id: id.to_string() };
        let mut changed = Vec::new();
        for group in self.policy_groups.groups.iter_mut() {
            if !group.members.contains(&member) {
                continue;
            }
            group.members.retain(|picked| picked != &member);
            changed.push(group.clone());
        }
        for group in changed {
            if let Err(error) = policy_groups::store::save(store, &group) {
                self.policy_groups.error = Some(error);
                return;
            }
        }
    }

    /// Adds the exit groups the program ships with.
    ///
    /// The groups the machine already has by name ✓ are left alone ✓: a name
    /// the user gave comes first ✓.
    ///
    /// The core is asked about the configuration the groups would produce ✓
    /// first ✓ (the check runs on a worker thread ✓), so a group the core
    /// refuses ✓ keeps the whole batch out ✓.
    pub fn import_exit_group_presets(&mut self, cx: &mut Context<Self>) {
        if self.subscription_store.is_none() {
            self.node_groups.error = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        }
        let presets = match node_groups::preset::groups() {
            Ok(presets) => presets,
            Err(error) => {
                self.node_groups.error = Some(error);
                cx.notify();
                return;
            }
        };
        let mut groups = self.node_groups.groups.clone();
        let mut added = 0usize;
        for mut preset in node_groups::preset::missing(&presets, &groups) {
            preset.position = groups.len() as i64;
            groups.push(preset);
            added += 1;
        }
        if added == 0 {
            self.node_groups.notice = Some("这些预置分组机器上已经有了".to_string());
            cx.notify();
            return;
        }
        let count = added;
        let change = RuntimeChange::NodeGroups { groups };
        self.check_runtime_change(
            change,
            move |_cx, result| {
                if let RuntimeCheck::Refused(reason) = result {
                    crate::features::logging::error("node-groups", &reason);
                }
            },
            cx,
        );
        self.node_groups.notice = Some(format!("正在导入 {count} 个预置分组"));
        cx.notify();
    }

    /// Enables or disables an exit group.
    ///
    /// A disabled exit group does not become a proxy group of the core, so the
    /// runtime configuration has to follow the change.
    pub fn set_node_group_enabled(&mut self, id: &str, enabled: bool, cx: &mut Context<Self>) {
        let Some(store) = &self.subscription_store else {
            self.node_groups.error = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        };
        let mut groups = self.node_groups.groups.clone();
        let Some(group) = groups.iter_mut().find(|group| group.id == id) else {
            return;
        };
        group.enabled = enabled;
        let group = group.clone();
        if let Err(error) = node_groups::store::save(store, &group) {
            self.node_groups.error = Some(error);
            cx.notify();
            return;
        }
        self.node_groups.groups = groups;
        self.node_groups.error = None;
        self.regenerate_runtime(cx);
        cx.notify();
    }

    /// Tests every node of a group through the core.
    ///
    /// The nodes of a group can come from several subscriptions; each of those
    /// proxy providers is asked to test its nodes, which the core does in
    /// parallel. Only the nodes of the group are written to the results.
    pub fn measure_group_latency(&mut self, group_id: String, cx: &mut Context<Self>) {
        if self.subscriptions.latency_running {
            // One test at a time; the group that is being tested keeps its state.
            self.node_groups.error = Some("已有测速任务在进行，请稍候".to_string());
            cx.notify();
            return;
        }
        let members = self
            .node_groups
            .members
            .get(&group_id)
            .cloned()
            .unwrap_or_default();
        if members.is_empty() {
            return;
        }
        let group_name = self
            .node_groups
            .groups
            .iter()
            .find(|group| group.id == group_id)
            .map(|group| group.name.clone());
        let Some(group_name) = group_name else {
            return;
        };
        let config_path = match core_manager::runtime_config_path() {
            Ok(path) => path,
            Err(error) => {
                self.node_groups.error = Some(format!("无法定位运行时配置：{error}"));
                cx.notify();
                return;
            }
        };
        let test_url = ApplicationSettings::speed_test_url(cx);
        let timeout_ms = ApplicationSettings::speed_test_timeout(cx);
        // The member the group points at gives the delay of the group itself,
        // so the groups that point at this group show the same result.
        let selected = self
            .policy_groups
            .selections
            .get(&group_name)
            .and_then(|selection| selection.now.clone());
        self.subscriptions.latency_running = true;
        // Only the group that was clicked is marked as tested, so the other
        // groups keep their own state.
        self.node_groups.testing = Some(group_id.clone());
        self.node_groups.error = None;
        cx.notify();

        let (tx, rx) = channel::<Result<Vec<(String, Latency)>, String>>();
        std::thread::spawn(move || {
            let result = (|| {
                let controller = mihomo_controller::read_controller(&config_path)?;
                // The core tests every member of the group at once through
                // `GET /group/{name}/delay` and answers with the members that
                // answered; a member that is missing did not answer in time.
                let delays = mihomo_controller::test_group_delay(
                    &controller,
                    &group_name,
                    &test_url,
                    timeout_ms,
                )
                .map_err(|error| error.message())?;
                let via = format!("经 mihomo 测速（{test_url}，超时 {timeout_ms} ms）");
                let mut results: Vec<(String, Latency)> = members
                    .iter()
                    .map(|name| {
                        let latency = match delays.get(name) {
                            Some(delay) => Latency::Measured {
                                rtt: Duration::from_millis(*delay),
                                via: via.clone(),
                            },
                            None => Latency::Failed("节点不可达".to_string()),
                        };
                        (name.clone(), latency)
                    })
                    .collect();
                if let Some(current) = selected.as_deref() {
                    let latency = match delays.get(current) {
                        Some(delay) => Latency::Measured {
                            rtt: Duration::from_millis(*delay),
                            via: via.clone(),
                        },
                        None => Latency::Failed("节点不可达".to_string()),
                    };
                    results.push((group_name.clone(), latency));
                }
                Ok(results)
            })();
            let _ = tx.send(result);
        });

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        Ok(result) => {
                            this.update(&mut cx, |app, cx| {
                                match result {
                                    Ok(results) => {
                                        for (name, latency) in &results {
                                            app.subscriptions
                                                .latency
                                                .insert(name.clone(), latency.clone());
                                        }
                                        // The results are kept in the database, so
                                        // every page can show them later.
                                        app.save_measured_delays(&results);
                                        publish_to_board(&results);
                                    }
                                    Err(reason) => app.node_groups.error = Some(reason),
                                }
                                app.subscriptions.latency_running = false;
                                app.node_groups.testing = None;
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => {
                            this.update(&mut cx, |app, cx| {
                                app.subscriptions.latency_running = false;
                                app.node_groups.testing = None;
                                app.node_groups.error = Some("测速任务意外中断".to_string());
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                    }
                }
            }
        });
        self._latency_task = Some(task);
        // The test is not allowed to keep the button waiting for good: when the
        // task that reads the answer is gone, or the core never answers, the
        // state is put back once the request itself can no longer be running.
        let deadline =
            mihomo_controller::delay_request_timeout(timeout_ms) + Duration::from_secs(15);
        let watchdog = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                cx.background_executor().timer(deadline).await;
                let _ = this.update(&mut cx, |app, cx| {
                    if app.node_groups.testing.is_none() {
                        return;
                    }
                    app.subscriptions.latency_running = false;
                    app.node_groups.testing = None;
                    app.node_groups.error = Some("测速没有结束，已恢复按钮".to_string());
                    cx.notify();
                });
            }
        });
        self._latency_watchdog = Some(watchdog);
    }

    /// Moves an exit group to another place in the order.
    ///
    /// The exit groups become the proxy groups of the core, so their order is
    /// the order of the proxy groups and the runtime configuration follows.
    pub fn move_node_group(&mut self, id: &str, target: usize, cx: &mut Context<Self>) {
        let Some(store) = &self.subscription_store else {
            self.node_groups.error = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        };
        let mut groups = self.node_groups.groups.clone();
        if let Err(error) = node_groups::store::move_group(&mut groups, id, target) {
            self.node_groups.error = Some(error);
            cx.notify();
            return;
        }
        for group in &groups {
            if let Err(error) = node_groups::store::save(store, group) {
                self.node_groups.error = Some(error);
                cx.notify();
                return;
            }
        }
        self.node_groups.groups = groups;
        self.node_groups.error = None;
        self.regenerate_runtime(cx);
        cx.notify();
    }

    /// Asks the core to close one connection ✓.
    ///
    /// The work happens on a thread of its own ✓: the answer of the core takes
    /// a moment ✓. The connection is gone from the next snapshot on ✓; why it
    /// could not be closed goes into the log ✓.
    pub fn close_connection(&mut self, id: String) {
        std::thread::spawn(move || {
            if let Err(error) = mihomo_controller::close_connection_now(&id) {
                crate::features::logging::warn("connections", &format!("断开连接失败：{error}"));
            }
        });
    }

    /// Asks the core to close every connection it has ✓.
    ///
    /// One request does it ✓: `DELETE /connections` makes the core walk its
    /// own table of connections ✓, so the program does not send one request
    /// per row ✓ — and a connection the program has not seen in a snapshot
    /// yet is closed as well ✓. What is opened afterwards is matched by the
    /// rules again ✓.
    ///
    /// The work happens on a thread of its own ✓, because the answer of the
    /// core takes a moment ✓. The page says nothing about what came of it ✓ —
    /// the rows that are gone are the answer ✓ — and why it could not be done
    /// goes into the log ✓.
    pub fn close_all_connections(&mut self, cx: &mut Context<Self>) {
        if self.connections.closing {
            return;
        }
        self.connections.closing = true;
        cx.notify();

        let (tx, rx) = channel::<Result<(), String>>();
        std::thread::spawn(move || {
            let _ = tx.send(mihomo_controller::close_all_connections_now());
        });

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let result = loop {
                    match rx.try_recv() {
                        Ok(result) => break result,
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => return,
                    }
                };
                this.update(&mut cx, |app, cx| {
                    app.connections.closing = false;
                    if let Err(error) = result {
                        crate::features::logging::warn(
                            "connections",
                            &format!("断开全部连接失败：{error}"),
                        );
                    }
                    cx.notify();
                })
                .ok();
            }
        });
        self._close_all_connections_task = Some(task);
    }

    /// The members of a policy group, in the order the user picked them.
    /// Shows a theme while the pointer is over it.
    ///
    /// The theme is not kept: when the pointer leaves the list, the theme that
    /// is set comes back.
    pub fn preview_theme(&mut self, name: &str, cx: &mut Context<Self>) {
        if self
            .theme_preview
            .as_ref()
            .is_some_and(|preview| preview.name == name)
        {
            // The same theme is already shown.
            return;
        }
        self.theme_preview = Some(ThemePreview {
            name: name.to_string(),
        });
        ApplicationSettings::preview_theme(cx, name);
        cx.notify();
    }

    /// Puts the theme that is set back, when the pointer left the theme.
    ///
    /// Only the theme that is previewed is put back: the pointer may already
    /// be over another theme, whose preview stays.
    pub fn restore_theme(&mut self, name: &str, cx: &mut Context<Self>) {
        if !self
            .theme_preview
            .as_ref()
            .is_some_and(|preview| preview.name == name)
        {
            return;
        }
        self.theme_preview = None;
        ApplicationSettings::restore_theme(cx);
        cx.notify();
    }

    /// Puts the theme that is set back, whatever was previewed.
    ///
    /// The picker uses it when its list of themes closes: the option that was
    /// hovered is gone, so its preview is over.
    pub fn restore_previewed_theme(&mut self, cx: &mut Context<Self>) {
        if self.theme_preview.is_none() {
            return;
        }
        self.theme_preview = None;
        ApplicationSettings::restore_theme(cx);
        cx.notify();
    }

    /// The geo settings the rules depend on: where the geo files are
    /// downloaded from, and whether the core reads them as databases.
    pub fn current_geo_settings(cx: &gpui_kit::App) -> policy_presets::GeoSettings {
        Self::geo_settings(cx.global::<MihomoSettings>())
    }

    /// The geo settings the rules depend on: where the geo files are
    /// downloaded from, and whether the core reads them as databases.
    fn geo_settings(settings: &MihomoSettings) -> policy_presets::GeoSettings {
        let mut geox_url = std::collections::BTreeMap::new();
        for name in ["geoip", "geosite", "mmdb", "asn"] {
            let path = format!("geox-url.{name}");
            geox_url.insert(name.to_string(), settings.text_at(&path));
        }
        policy_presets::GeoSettings {
            geodata_mode: settings.bool_at("geodata-mode"),
            geodata_loader: settings.text_at("geodata-loader"),
            geosite_matcher: settings.text_at("geosite-matcher"),
            geo_auto_update: settings.bool_at("geo-auto-update"),
            geo_update_interval: settings.number_at("geo-update-interval") as u64,
            geox_url,
        }
    }

    /// The configuration of what is saved now.
    /// The DNS settings the routing depends on: the section of the mihomo
    /// configuration, without the nameservers the nodes are resolved with.
    pub fn current_dns_settings(cx: &gpui_kit::App) -> policy_presets::DnsSettings {
        Self::dns_settings(cx.global::<MihomoSettings>())
    }

    /// The DNS settings the routing depends on: the section of the mihomo
    /// configuration, without the nameservers the nodes are resolved with.
    fn dns_settings(settings: &MihomoSettings) -> policy_presets::DnsSettings {
        policy_presets::DnsSettings::capture(&settings.mapping_at("dns"))
    }

    /// The configuration of what is saved now.
    fn current_policy_config(
        &self,
        name: &str,
        settings: &MihomoSettings,
    ) -> policy_presets::PolicyConfig {
        let node_names: HashMap<String, String> = self
            .nodes
            .iter()
            .map(|node| (node.id.clone(), node.runtime_name.clone()))
            .collect();
        policy_presets::PolicyConfig::capture(
            name,
            Self::geo_settings(settings),
            Self::dns_settings(settings),
            &self.node_groups.groups,
            &self.policy_groups.groups,
            &self.routing_rules.rules,
            &node_names,
        )
    }

    /// Reads the saved configurations from the folder.
    ///
    /// The configuration that comes with the program ✓ is the first one ✓:
    /// it is the default policy ✓, so a machine that already has groups and
    /// rules of its own ✓ can take it ✓.
    pub fn load_policy_presets(&mut self, cx: &mut Context<Self>) {
        let geo = Self::geo_settings(cx.global::<MihomoSettings>());
        let built_in = policy_presets::store::Preset::built_in(geo).ok();
        let Ok(directory) = policy_presets::store::presets_dir() else {
            self.policy_presets.presets = built_in.into_iter().collect();
            return;
        };
        let mut presets = policy_presets::store::list(&directory);
        if let Some(built_in) = built_in {
            presets.insert(0, built_in);
        }
        self.policy_presets.presets = presets;
    }

    /// Writes the current configuration to a file, so it can be shared.
    pub fn export_policy_config(&mut self, name: String, path: String, cx: &mut Context<Self>) {
        self.policy_presets.error = None;
        self.policy_presets.notice = None;
        let config = self.current_policy_config(&name, cx.global::<MihomoSettings>());
        // The file is for someone else ✓, so it carries no node of this
        // machine ✓: the names and the ids belong to the user ✓.
        let text = match config.sharable().to_yaml() {
            Ok(text) => text,
            Err(error) => {
                self.policy_presets.error = Some(format!("生成配置文件失败：{error}"));
                cx.notify();
                return;
            }
        };
        let path = std::path::PathBuf::from(path);
        if let Err(error) = policy_presets::store::write(&path, &text) {
            self.policy_presets.error = Some(error);
        } else {
            self.policy_presets.notice = Some(format!("已导出到 {}", path.display()));
            self.load_policy_presets(cx);
        }
        cx.notify();
    }

    /// Writes a saved configuration to a file, so it can be shared.
    ///
    /// A configuration that was saved before is written out the way it was
    /// saved ✓, except for the nodes: it goes through the same sharing view as
    /// the configuration that is running ✓, so a preset that carries node
    /// names from this machine does not hand them to the file ✓.
    pub fn export_policy_preset(&mut self, name: String, path: String, cx: &mut Context<Self>) {
        self.policy_presets.error = None;
        self.policy_presets.notice = None;
        let preset = self
            .policy_presets
            .presets
            .iter()
            .find(|preset| preset.name == name)
            .cloned();
        let Some(preset) = preset else {
            self.policy_presets.error = Some(format!("没有找到「{name}」"));
            cx.notify();
            return;
        };
        let text = if preset.built_in {
            // The configuration that comes with the program ✓ has no file ✓,
            // so it is written out from the default policy ✓.
            let geo = Self::geo_settings(cx.global::<MihomoSettings>());
            match default_policy::preset(geo).and_then(|config| config.sharable().to_yaml()) {
                Ok(text) => text,
                Err(error) => {
                    self.policy_presets.error = Some(error);
                    cx.notify();
                    return;
                }
            }
        } else {
            let text = match policy_presets::store::read(&preset.path) {
                Ok(text) => text,
                Err(error) => {
                    self.policy_presets.error = Some(error);
                    cx.notify();
                    return;
                }
            };
            match policy_presets::PolicyConfig::from_yaml(&text)
                .and_then(|config| config.sharable().to_yaml())
            {
                Ok(text) => text,
                Err(error) => {
                    self.policy_presets.error =
                        Some(format!("「{}」无法导出：{error}", preset.name));
                    cx.notify();
                    return;
                }
            }
        };
        let path = std::path::PathBuf::from(path);
        if let Err(error) = policy_presets::store::write(&path, &text) {
            self.policy_presets.error = Some(error);
        } else {
            self.policy_presets.notice = Some(format!("已导出到 {}", path.display()));
        }
        cx.notify();
    }

    /// Reads a configuration from a file and keeps it in the policy
    /// management.
    ///
    /// The configuration is not applied: it waits in the policy management
    /// until the user applies it.
    pub fn import_policy_config(&mut self, name: String, path: String, cx: &mut Context<Self>) {
        self.policy_presets.error = None;
        self.policy_presets.notice = None;
        let path = std::path::PathBuf::from(path);
        let text = match policy_presets::store::read(&path) {
            Ok(text) => text,
            Err(error) => {
                self.policy_presets.error = Some(error);
                cx.notify();
                return;
            }
        };
        let config = match policy_presets::PolicyConfig::from_yaml(&text) {
            Ok(config) => config,
            Err(error) => {
                self.policy_presets.error = Some(format!("配置文件无法解析：{error}"));
                cx.notify();
                return;
            }
        };
        // The rules may name geo sets, and those are read from the geo files
        // the current configuration points at ✓. The DNS section answers those
        // names ✓, and it is the other half of the routing ✓. A file that says
        // something else asks first ✓.
        let current = Self::geo_settings(cx.global::<MihomoSettings>());
        let differences = config.geo.differences(&current);
        let current_dns = Self::dns_settings(cx.global::<MihomoSettings>());
        let dns_differences = config.dns.differences(&current_dns);
        if differences.is_empty() && dns_differences.is_empty() {
            self.keep_policy_config(name, &config, cx);
        } else {
            // The difference is shown with the diff component, so the user can
            // see what the file would change.
            let patch = policy_presets::diff::unified_diff(
                &policy_presets::settings_yaml(&current, &current_dns),
                &policy_presets::settings_yaml(&config.geo, &config.dns),
                "当前配置",
                "配置文件",
            );
            let files = gpui_kit::component::diff::DiffFile::parse(&patch).unwrap_or_default();
            let diff = cx.new(|cx| gpui_kit::component::diff::DiffState::new(files, cx));
            let mut choices = std::collections::BTreeMap::new();
            for difference in &differences {
                choices.insert(
                    difference.path.clone(),
                    policy_presets::MergeChoice::Current,
                );
            }
            for difference in &dns_differences {
                choices.insert(
                    difference.path.clone(),
                    policy_presets::MergeChoice::Current,
                );
            }
            self.policy_presets.pending = Some(PendingImport {
                name,
                config,
                differences,
                dns_differences,
                diff,
                choices,
            });
        }
        cx.notify();
    }

    /// Picks the side of a setting the user keeps.
    pub fn set_geo_choice(
        &mut self,
        path: String,
        choice: policy_presets::MergeChoice,
        cx: &mut Context<Self>,
    ) {
        if let Some(pending) = self.policy_presets.pending.as_mut() {
            pending.choices.insert(path, choice);
        }
        cx.notify();
    }

    /// Keeps an imported configuration in the policy management, even though
    /// its geo settings differ from the current ones.
    ///
    /// The settings the user took from the file are written to the Mihomo
    /// configuration, so the geo files are the ones the file was written with.
    pub fn confirm_policy_import(&mut self, cx: &mut Context<Self>) {
        let Some(pending) = self.policy_presets.pending.take() else {
            return;
        };
        for difference in &pending.differences {
            let choice = pending
                .choices
                .get(&difference.path)
                .copied()
                .unwrap_or_default();
            if choice != policy_presets::MergeChoice::Incoming {
                continue;
            }
            match difference.path.as_str() {
                "geodata-mode" | "geo-auto-update" => {
                    MihomoSettings::set_bool(cx, &difference.path, difference.incoming == "true");
                }
                "geo-update-interval" => {
                    if let Ok(hours) = difference.incoming.trim().parse::<f64>() {
                        MihomoSettings::set_number(cx, &difference.path, hours);
                    }
                }
                _ => {
                    MihomoSettings::set_text(cx, &difference.path, difference.incoming.clone());
                }
            }
        }
        // The DNS section is written as it is ✓: a mapping and a list of them
        // are what the file has ✓, and one option of it is not ✓.
        for difference in &pending.dns_differences {
            let choice = pending
                .choices
                .get(&difference.path)
                .copied()
                .unwrap_or_default();
            if choice != policy_presets::MergeChoice::Incoming {
                continue;
            }
            MihomoSettings::replace_at(cx, &difference.path, difference.value.clone());
        }
        // The runtime configuration carries the geo settings and the DNS.
        self.regenerate_runtime(cx);
        self.keep_policy_config(pending.name, &pending.config, cx);
        cx.notify();
    }

    /// Throws the import away.
    pub fn cancel_policy_import(&mut self, cx: &mut Context<Self>) {
        self.policy_presets.pending = None;
        cx.notify();
    }

    /// Keeps a configuration in the policy management.
    fn keep_policy_config(
        &mut self,
        name: String,
        config: &policy_presets::PolicyConfig,
        cx: &mut Context<Self>,
    ) {
        let directory = match policy_presets::store::presets_dir() {
            Ok(directory) => directory,
            Err(error) => {
                self.policy_presets.error = Some(error);
                return;
            }
        };
        let path = policy_presets::store::path_of(&directory, &name);
        let text = match config.to_yaml() {
            Ok(text) => text,
            Err(error) => {
                self.policy_presets.error = Some(format!("生成配置文件失败：{error}"));
                return;
            }
        };
        if let Err(error) = policy_presets::store::write(&path, &text) {
            self.policy_presets.error = Some(error);
            return;
        }
        self.policy_presets.error = None;
        self.policy_presets.notice = Some(format!("「{name}」已存入策略管理，还没有生效"));
        self.load_policy_presets(cx);
    }

    /// Saves the current configuration into the policy management.
    pub fn save_current_policy_config(&mut self, name: String, cx: &mut Context<Self>) {
        self.policy_presets.error = None;
        self.policy_presets.notice = None;
        if name.trim() == policy_presets::store::BUILTIN_NAME {
            self.policy_presets.error = Some("这个名字是内置的配置，换一个".to_string());
            cx.notify();
            return;
        }
        let config = self.current_policy_config(&name, cx.global::<MihomoSettings>());
        self.keep_policy_config(name, &config, cx);
        cx.notify();
    }

    /// Removes a configuration from the policy management.
    pub fn delete_policy_preset(&mut self, name: String, cx: &mut Context<Self>) {
        self.policy_presets.error = None;
        self.policy_presets.notice = None;
        if self
            .policy_presets
            .presets
            .iter()
            .any(|preset| preset.name == name && preset.built_in)
        {
            // The configuration that comes with the program ✓ is not a file ✓.
            self.policy_presets.error = Some("内置的配置不能删除".to_string());
            cx.notify();
            return;
        }
        let path = self
            .policy_presets
            .presets
            .iter()
            .find(|preset| preset.name == name)
            .map(|preset| preset.path.clone())
            .unwrap_or_else(|| {
                let Ok(directory) = policy_presets::store::presets_dir() else {
                    return PathBuf::new();
                };
                policy_presets::store::path_of(&directory, &name)
            });
        if let Err(error) = policy_presets::store::delete(&path) {
            self.policy_presets.error = Some(error);
        } else {
            self.policy_presets.notice = Some(format!("已删除「{name}」"));
            self.load_policy_presets(cx);
        }
        cx.notify();
    }

    /// Applies a configuration from the policy management.
    ///
    /// The core is asked about the configuration the change would produce
    /// first: it refuses a configuration with a rule it cannot resolve, and
    /// then nothing is written.
    pub fn apply_policy_preset(&mut self, name: String, cx: &mut Context<Self>) {
        self.policy_presets.error = None;
        self.policy_presets.notice = None;
        let Some(preset) = self
            .policy_presets
            .presets
            .iter()
            .find(|preset| preset.name == name)
            .cloned()
        else {
            self.policy_presets.error = Some(format!("没有找到「{name}」"));
            cx.notify();
            return;
        };
        let config = if preset.built_in {
            // The configuration that comes with the program ✓: the default
            // policy ✓.
            let geo = Self::geo_settings(cx.global::<MihomoSettings>());
            match default_policy::preset(geo) {
                Ok(config) => config,
                Err(error) => {
                    self.policy_presets.error = Some(error);
                    cx.notify();
                    return;
                }
            }
        } else {
            let text = match policy_presets::store::read(&preset.path) {
                Ok(text) => text,
                Err(error) => {
                    self.policy_presets.error = Some(error);
                    cx.notify();
                    return;
                }
            };
            match policy_presets::PolicyConfig::from_yaml(&text) {
                Ok(config) => config,
                Err(error) => {
                    self.policy_presets.error = Some(format!("配置文件无法解析：{error}"));
                    cx.notify();
                    return;
                }
            }
        };
        // The node members point at the nodes of this machine.
        let resolved = config.resolve(&self.nodes);
        if resolved.missing_nodes > 0 {
            self.policy_presets.notice = Some(format!(
                "有 {} 个节点成员这台机器上没有，应用后它们会被排除",
                resolved.missing_nodes
            ));
        }
        let change = RuntimeChange::PolicyConfig {
            name: name.clone(),
            exit_groups: resolved.exit_groups,
            policy_groups: resolved.policy_groups,
            rules: resolved.rules,
        };
        self.check_runtime_change(change, |_cx, _result| {}, cx);
    }

    /// The node with the given id, when it is known.
    /// The exit group with the given id, when it is known.
    ///
    /// The built-in group 漏网之鱼 is not stored, so it is answered here.
    /// Reads the policy groups from the database.
    ///
    /// The built-in group 漏网之鱼 is not stored; it is added when the list is
    /// shown and always comes last.
    pub fn load_policy_groups(&mut self) {
        let Some(store) = self.subscription_store.clone() else {
            self.policy_groups.error = Some("订阅数据库不可用".to_string());
            return;
        };
        match policy_groups::store::load(&store) {
            Ok(groups) => {
                // The built-in group 漏网之鱼 is not one of the policy groups
                // of the list ✓: it is the group the traffic that matches no
                // rule goes through ✓.
                let mut fallback = None;
                let mut list = Vec::new();
                for group in groups {
                    if policy_groups::is_fallback_group(&group) {
                        fallback = Some(group);
                    } else {
                        list.push(group);
                    }
                }
                self.policy_groups.groups = list;
                self.policy_groups.fallback = fallback;
                self.policy_groups.error = None;
                self.ensure_default_group(&store);
            }
            Err(error) => self.policy_groups.error = Some(error),
        }
    }

    /// Saves the built-in group 漏网之鱼.
    ///
    /// The group is checked before it is written ✓: the core is asked whether
    /// it accepts the runtime configuration the change would produce ✓. The
    /// check runs on a worker thread ✓, so the page stays responsive ✓.
    pub fn save_fallback_group(
        &mut self,
        group: PolicyGroup,
        on_result: impl FnOnce(&mut Context<Self>, RuntimeCheck) + 'static,
        cx: &mut Context<Self>,
    ) {
        // The built-in group keeps its name.
        if group.name != node_groups::FALLBACK_EXIT_NAME {
            let reason = "「漏网之鱼」是内置的，不能改名".to_string();
            self.policy_groups.error = Some(reason.clone());
            on_result(cx, RuntimeCheck::Refused(reason));
            cx.notify();
            return;
        }
        if self.group_check_running {
            return;
        }
        let change = RuntimeChange::Fallback { group };
        self.check_runtime_change(change, on_result, cx);
    }

    /// Adds an exit group to the built-in group with the exit groups.
    ///
    /// The group holds the exit groups ✓, so a new one is in every policy
    /// group ✓ right away ✓.
    fn add_to_default_group(&mut self, store: &SubscriptionStore, exit_group_id: &str) {
        let Some(index) = self
            .policy_groups
            .groups
            .iter()
            .position(policy_groups::is_default_group)
        else {
            return;
        };
        let member = policy_groups::PolicyMember::Group {
            id: exit_group_id.to_string(),
        };
        if self.policy_groups.groups[index].members.contains(&member) {
            return;
        }
        self.policy_groups.groups[index].members.push(member);
        let group = self.policy_groups.groups[index].clone();
        if let Err(error) = policy_groups::store::save(store, &group) {
            self.policy_groups.error = Some(error);
        }
    }

    /// Remembers which node of the tree of the policy groups is picked.
    pub fn set_policy_tree_selection(&mut self, selection: Option<String>, cx: &mut Context<Self>) {
        if self.policy_groups.tree_selected == selection {
            return;
        }
        self.policy_groups.tree_selected = selection;
        cx.notify();
    }

    /// Remembers which node of the tree of the exit groups is picked.
    pub fn set_exit_tree_selection(&mut self, selection: Option<String>, cx: &mut Context<Self>) {
        if self.node_groups.tree_selected == selection {
            return;
        }
        self.node_groups.tree_selected = selection;
        cx.notify();
    }

    /// Puts a member of a policy group where another one is.
    ///
    /// The members are listed in the order the user arranged them, so the group
    /// is written again and the runtime configuration follows the change. The
    /// built-in group 漏网之鱼 is kept apart from the list, so it is written
    /// through its own place.
    pub fn move_policy_member(
        &mut self,
        group_id: &str,
        moved: PolicyMember,
        target: PolicyMember,
        after: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(store) = self.subscription_store.clone() else {
            self.policy_groups.error = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        };
        // The two built-in groups stay where they are: they are not moved and
        // nothing is moved onto them.
        let built_in = |member: &PolicyMember| {
            matches!(member, PolicyMember::Group { id }
                if id == policy_groups::DEFAULT_GROUP_ID || id == node_groups::FALLBACK_EXIT_ID)
        };
        if built_in(&moved) || built_in(&target) {
            self.policy_groups.error = Some("内置分组不能调整位置".to_string());
            cx.notify();
            return;
        }
        if group_id == node_groups::FALLBACK_EXIT_ID {
            let Some(mut group) = self.policy_groups.fallback.clone() else {
                return;
            };
            if !policy_groups::move_member_to(&mut group.members, &moved, &target, after) {
                return;
            }
            match policy_groups::store::save(&store, &group) {
                Ok(()) => {
                    self.policy_groups.fallback = Some(group);
                    self.policy_groups.error = None;
                    self.regenerate_runtime(cx);
                }
                Err(error) => self.policy_groups.error = Some(error),
            }
            cx.notify();
            return;
        }
        let Some(index) = self
            .policy_groups
            .groups
            .iter()
            .position(|group| group.id == group_id)
        else {
            return;
        };
        let mut group = self.policy_groups.groups[index].clone();
        if !policy_groups::move_member_to(&mut group.members, &moved, &target, after) {
            return;
        }
        match policy_groups::store::save(&store, &group) {
            Ok(()) => {
                self.policy_groups.groups[index] = group;
                self.policy_groups.error = None;
                self.regenerate_runtime(cx);
            }
            Err(error) => self.policy_groups.error = Some(error),
        }
        cx.notify();
    }

    /// Says whether the policy view draws only the links that carry a
    /// connection.
    pub fn set_view_only_active(&mut self, only_active: bool, cx: &mut Context<Self>) {
        if self.policy_groups.only_active() == only_active {
            return;
        }
        self.policy_groups.view_only_active = Some(only_active);
        cx.notify();
    }

    /// Ticks or unticks several exit groups at once.
    pub fn set_exit_groups_ticked(&mut self, ids: &[String], ticked: bool, cx: &mut Context<Self>) {
        for id in ids {
            let there = self.node_groups.selected.iter().any(|picked| picked == id);
            if ticked && !there {
                self.node_groups.selected.push(id.clone());
            } else if !ticked && there {
                self.node_groups.selected.retain(|picked| picked != id);
            }
        }
        cx.notify();
    }

    /// Ticks an exit group for the batch action, or unticks it ✓.
    pub fn toggle_exit_group_selection(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(place) = self
            .node_groups
            .selected
            .iter()
            .position(|picked| picked == id)
        {
            self.node_groups.selected.remove(place);
        } else {
            self.node_groups.selected.push(id.to_string());
        }
        cx.notify();
    }

    /// Forgets the ticked exit groups ✓.
    pub fn clear_exit_group_selection(&mut self, cx: &mut Context<Self>) {
        self.node_groups.selected.clear();
        cx.notify();
    }

    /// Adds exit groups to policy groups ✓.
    ///
    /// The groups are written without asking the core first ✓: adding members
    /// cannot make the core refuse a group ✓, and the runtime configuration
    /// follows the change ✓.
    pub fn add_exits_to_policy_groups(
        &mut self,
        exit_ids: &[String],
        group_ids: &[String],
        cx: &mut Context<Self>,
    ) {
        let Some(store) = self.subscription_store.clone() else {
            self.policy_groups.error = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        };
        let added = policy_groups::all_exit_members(exit_ids);
        let mut filled = 0usize;
        for id in group_ids {
            let Some(index) = self
                .policy_groups
                .groups
                .iter()
                .position(|group| &group.id == id)
            else {
                continue;
            };
            // The built-in group holds the exit groups itself ✓.
            if policy_groups::is_default_group(&self.policy_groups.groups[index]) {
                continue;
            }
            let members = policy_groups::with_default_member(policy_groups::add_members(
                &self.policy_groups.groups[index].members,
                &added,
            ));
            if members == self.policy_groups.groups[index].members {
                continue;
            }
            self.policy_groups.groups[index].members = members;
            let group = self.policy_groups.groups[index].clone();
            if let Err(error) = policy_groups::store::save(&store, &group) {
                self.policy_groups.error = Some(error);
                cx.notify();
                return;
            }
            filled += 1;
        }
        self.policy_groups.error = None;
        self.node_groups.notice = Some(format!(
            "已把 {} 个出口分组加进 {} 个策略组",
            exit_ids.len(),
            filled
        ));
        self.node_groups.selected.clear();
        self.regenerate_runtime(cx);
        cx.notify();
    }

    /// Makes sure the built-in group with the exit groups is there.
    ///
    /// The group is the first one ✓ and holds the exit groups ✓: the ones
    /// that are gone are left out ✓ and the ones that are there now are added
    /// ✓ — it is the way every other group reaches them ✓.
    fn ensure_default_group(&mut self, store: &SubscriptionStore) {
        // The icons of the two built-in groups are the program's own ✓: the
        // default policy file has one for each of them ✓.
        let default_icon =
            crate::features::default_policy::builtin_icon(policy_groups::DEFAULT_GROUP_NAME);
        let fallback_icon =
            crate::features::default_policy::builtin_icon(node_groups::FALLBACK_EXIT_NAME);
        let exists = self
            .policy_groups
            .groups
            .iter()
            .any(policy_groups::is_default_group);
        if !exists {
            // The exit groups are read from the database ✓, because they may
            // not be loaded yet ✓.
            let exit_groups = node_groups::store::load(store).unwrap_or_default();
            let members: Vec<policy_groups::PolicyMember> = exit_groups
                .iter()
                .map(|group| policy_groups::PolicyMember::Group {
                    id: group.id.clone(),
                })
                .collect();
            let mut group =
                policy_groups::PolicyGroup::new(policy_groups::DEFAULT_GROUP_NAME.to_string());
            group.id = policy_groups::DEFAULT_GROUP_ID.to_string();
            group.icon = default_icon.clone();
            group.members = members;
            group.position = 0;
            if let Err(error) = policy_groups::store::save(store, &group) {
                self.policy_groups.error = Some(error);
                return;
            }
            self.policy_groups.groups.insert(0, group);
        }
        // The built-in group is always the first one ✓.
        let Some(index) = self
            .policy_groups
            .groups
            .iter()
            .position(policy_groups::is_default_group)
        else {
            return;
        };
        if index != 0 {
            let group = self.policy_groups.groups.remove(index);
            self.policy_groups.groups.insert(0, group);
            for (position, group) in self.policy_groups.groups.iter_mut().enumerate() {
                group.position = position as i64;
            }
        }
        // The built-in group 漏网之鱼 holds the exit groups and the built-in
        // policy group ✓, so the traffic that matches no rule has a way out ✓.
        if self.policy_groups.fallback.is_none() {
            let exit_groups = node_groups::store::load(store).unwrap_or_default();
            let mut members = vec![policy_groups::PolicyMember::Group {
                id: policy_groups::DEFAULT_GROUP_ID.to_string(),
            }];
            members.extend(
                exit_groups
                    .iter()
                    .map(|group| policy_groups::PolicyMember::Group {
                        id: group.id.clone(),
                    }),
            );
            let mut group =
                policy_groups::PolicyGroup::new(node_groups::FALLBACK_EXIT_NAME.to_string());
            group.id = node_groups::FALLBACK_EXIT_ID.to_string();
            group.icon = fallback_icon.clone();
            group.members = members;
            if let Err(error) = policy_groups::store::save(store, &group) {
                self.policy_groups.error = Some(error);
                return;
            }
            self.policy_groups.fallback = Some(group);
        }
        // The built-in group 漏网之鱼 that is already there gets its icon ✓,
        // when it has none ✓: the icon belongs to the program ✓.
        if let Some(group) = self.policy_groups.fallback.clone() {
            if group.icon.is_none() {
                if let Some(icon) = fallback_icon.clone() {
                    let mut group = group;
                    group.icon = Some(icon);
                    if let Err(error) = policy_groups::store::save(store, &group) {
                        self.policy_groups.error = Some(error);
                        return;
                    }
                    self.policy_groups.fallback = Some(group);
                }
            }
        }
        // Every other policy group holds the built-in group first ✓, and
        // nobody holds a member that is gone ✓.
        let exit_ids = node_groups::store::load(store).ok().map(|groups| {
            groups
                .iter()
                .map(|group| group.id.clone())
                .collect::<Vec<String>>()
        });
        // The nodes the core knows ✓: a subscription that is off does not
        // give its nodes to the core ✓, so the members that point at them
        // are left out ✓.
        let node_ids = node_ids_the_core_knows(store);
        let mut changed = Vec::new();
        for group in self.policy_groups.groups.iter_mut() {
            let members = policy_groups::existing_members(
                &group.members,
                exit_ids.as_deref(),
                node_ids.as_deref(),
            );
            let members = if policy_groups::is_default_group(group) {
                members
            } else {
                policy_groups::with_default_member(members)
            };
            let mut dirty = false;
            if members != group.members {
                group.members = members;
                dirty = true;
            }
            // The icon of the built-in group belongs to the program ✓: the
            // file has one ✓, so a group that has none gets it ✓.
            if policy_groups::is_default_group(group)
                && group.icon.is_none()
                && default_icon.is_some()
            {
                group.icon = default_icon.clone();
                dirty = true;
            }
            if dirty {
                changed.push(group.clone());
            }
        }
        for group in changed {
            if let Err(error) = policy_groups::store::save(store, &group) {
                self.policy_groups.error = Some(error);
                return;
            }
        }
        // Every policy group lists every exit group itself ✓: the built-in
        // group holds them ✓, but a group of the user's own does not have to
        // go through it ✓. The groups that changed are written ✓.
        if let Some(exit_ids) = exit_ids.as_deref() {
            let filled = policy_groups::with_every_exit_group(&self.policy_groups.groups, exit_ids);
            for group in &filled {
                if let Some(place) = self
                    .policy_groups
                    .groups
                    .iter_mut()
                    .find(|existing| existing.id == group.id)
                {
                    *place = group.clone();
                }
            }
            for group in filled {
                if let Err(error) = policy_groups::store::save(store, &group) {
                    self.policy_groups.error = Some(error);
                    return;
                }
            }
            // The built-in fallback is a group the traffic goes through ✓, so
            // it lists them too ✓.
            if let Some(fallback) = self.policy_groups.fallback.clone() {
                let members = policy_groups::add_members(
                    &fallback.members,
                    &policy_groups::all_exit_members(exit_ids),
                );
                if members != fallback.members {
                    let mut fallback = fallback;
                    fallback.members = members;
                    if let Err(error) = policy_groups::store::save(store, &fallback) {
                        self.policy_groups.error = Some(error);
                        return;
                    }
                    self.policy_groups.fallback = Some(fallback);
                }
            }
        }
        // The built-in group holds no member that is gone ✓ either ✓.
        if let Some(fallback) = self.policy_groups.fallback.clone() {
            let members = policy_groups::existing_members(
                &fallback.members,
                exit_ids.as_deref(),
                node_ids.as_deref(),
            );
            if members != fallback.members {
                let mut fallback = fallback;
                fallback.members = members;
                if let Err(error) = policy_groups::store::save(store, &fallback) {
                    self.policy_groups.error = Some(error);
                    return;
                }
                self.policy_groups.fallback = Some(fallback);
            }
        }
    }

    /// Cleans the policy groups up: the members that are gone are left out.
    ///
    /// The members that point at an exit group or a node that is not there
    /// any more are left out ✓, and the change is written ✓. The built-in
    /// group is made if it is not there ✓, and every other group holds it
    /// first ✓.
    fn tidy_policy_groups(&mut self) {
        let Some(store) = self.subscription_store.clone() else {
            return;
        };
        self.ensure_default_group(&store);
    }

    /// Reads what the running core says about every group.
    ///
    /// The core says which member a group has picked, so the page can show
    /// the delay of the node a group is really using. The core is asked on a
    /// background thread, and a question it did not answer is asked once more ✓
    /// after a moment ✓; when it never answers, the page says it does not know
    /// which node is picked ✓ rather than that there is none ✓.
    pub fn refresh_policy_selections(&mut self, cx: &mut Context<Self>) {
        let Ok(config_path) = core_manager::runtime_config_path() else {
            return;
        };
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                // The core reloads its configuration when something else
                // changed it ✓, and it answers nothing while it does ✓: a
                // question that failed is asked once more ✓.
                for attempt in 0..SELECTION_ATTEMPTS {
                    if attempt > 0 {
                        cx.background_executor().timer(SELECTION_RETRY_DELAY).await;
                    }
                    let (tx, rx) =
                        channel::<Result<Vec<CoreProxy>, mihomo_controller::DelayError>>();
                    let path = config_path.clone();
                    std::thread::spawn(move || {
                        let result = match mihomo_controller::read_controller(&path) {
                            Ok(controller) => mihomo_controller::fetch_proxies(&controller),
                            Err(reason) => Err(mihomo_controller::DelayError::BadResponse(reason)),
                        };
                        let _ = tx.send(result);
                    });
                    let mut answered = false;
                    loop {
                        match rx.try_recv() {
                            Ok(result) => {
                                // What the core says about every group is kept
                                // as it is ✓, so the page can show the member a
                                // group points at ✓.
                                let selections = result
                                    .as_ref()
                                    .ok()
                                    .map(|proxies| policy_groups::selections_from_proxies(proxies));
                                answered = selections.is_some();
                                this.update(&mut cx, |app, cx| {
                                    if let Some(selections) = selections {
                                        app.policy_groups.selections = selections;
                                    }
                                    cx.notify();
                                })
                                .ok();
                                break;
                            }
                            Err(TryRecvError::Empty) => {
                                cx.background_executor()
                                    .timer(Duration::from_millis(100))
                                    .await;
                            }
                            Err(TryRecvError::Disconnected) => break,
                        }
                    }
                    if answered {
                        break;
                    }
                }
            }
        });
        self._policy_selections_task = Some(task);
    }

    /// Tells the core that a group should use another member.
    ///
    /// The member is picked by hand ✓: the user clicks the card of the member
    /// it wants ✓, and the traffic of that group goes through it ✓ from then
    /// on ✓.
    ///
    /// The core is asked on a worker thread ✓, so the page stays responsive
    /// ✓. When the core is not running ✓, the reason is shown on the page ✓.
    pub fn select_group_member(&mut self, group: String, member: String, cx: &mut Context<Self>) {
        let Ok(config_path) = core_manager::runtime_config_path() else {
            self.policy_groups.error = Some("找不到内核的运行配置".to_string());
            cx.notify();
            return;
        };
        let (tx, rx) = channel::<Result<(), String>>();
        std::thread::spawn(move || {
            let result = match mihomo_controller::read_controller(&config_path) {
                Ok(controller) => mihomo_controller::select_member(&controller, &group, &member),
                Err(reason) => Err(reason),
            };
            let _ = tx.send(result);
        });
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        Ok(result) => {
                            this.update(&mut cx, |app, cx| {
                                match result {
                                    Ok(()) => {
                                        app.policy_groups.error = None;
                                        // The core says which member every
                                        // group points at now ✓.
                                        app.refresh_policy_selections(cx);
                                        // The machine goes out by another node
                                        // now ✓, so the report of the address
                                        // is read again ✓ — unless it was read
                                        // a moment ago ✓, and then the change is
                                        // written down and read soon ✓.
                                        crate::features::ipok::auto_refresh(cx);
                                        // A connection that is already on its
                                        // way keeps the member it was made with
                                        // ✓; when the user asks for it ✓, they
                                        // are dropped so the ones that come back
                                        // are matched by the member in use now ✓.
                                        if ApplicationSettings::close_connections_on_policy_change(
                                            cx,
                                        ) {
                                            app.close_all_connections(cx);
                                        }
                                    }
                                    Err(reason) => {
                                        app.policy_groups.error = Some(reason);
                                    }
                                }
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(50))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => break,
                    }
                }
            }
        });
        self._policy_selections_task = Some(task);
    }

    /// Installs the service that runs the core as an administrator.
    ///
    /// The TUN interface can only be made by an administrator ✓, so a core
    /// with the TUN on ✓ is started by the service ✓. The system asks for the
    /// password once ✓ and remembers it ✓ ✓.
    ///
    /// The work happens on a worker thread ✓, because the authorization frame
    /// of the system waits for the user ✓.
    pub fn install_core_service(&mut self, cx: &mut Context<Self>) {
        if self.core_service.is_busy() {
            return;
        }
        self.core_service.action = crate::pages::settings::CoreServiceAction::Installing;
        self.core_service.error = None;
        cx.notify();
        let (tx, rx) = channel::<Result<(), String>>();
        std::thread::spawn(move || {
            let result = match core_manager::app_data_dir() {
                Ok(data_dir) => core_service::install(&data_dir),
                Err(error) => Err(error.to_string()),
            };
            let _ = tx.send(result);
        });
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        Ok(result) => {
                            this.update(&mut cx, |app, cx| {
                                app.core_service.action =
                                    crate::pages::settings::CoreServiceAction::Idle;
                                match result {
                                    Ok(()) => {
                                        app.core_service.error = None;
                                        crate::features::logging::info(
                                            "core",
                                            "内核服务装好了，内核由它来起",
                                        );
                                    }
                                    Err(reason) => {
                                        app.core_service.error = Some(reason.clone());
                                        crate::features::logging::error(
                                            "core",
                                            &format!("装内核服务失败：{reason}"),
                                        );
                                    }
                                }
                                // What the system says now ✓ is read again ✓.
                                app.refresh_core_service_status(cx);
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(50))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => break,
                    }
                }
            }
        });
        self._core_process_task = Some(task);
    }

    /// Removes the service that runs the core as an administrator.
    ///
    /// The core is stopped first ✓ (the service runs it as root ✓, so the
    /// program cannot stop it ✓). The system asks for the password again ✓.
    pub fn uninstall_core_service(&mut self, cx: &mut Context<Self>) {
        if self.core_service.is_busy() {
            return;
        }
        self.core_service.action = crate::pages::settings::CoreServiceAction::Uninstalling;
        self.core_service.error = None;
        cx.notify();
        let (tx, rx) = channel::<Result<(), String>>();
        std::thread::spawn(move || {
            // The core is the service's ✓, so the service stops it ✓.
            let stopped = match core_manager::app_data_dir() {
                Ok(data_dir) if core_service::is_running(&data_dir) => {
                    core_service::send(&data_dir, "stop").is_ok()
                }
                _ => true,
            };
            let result = if stopped {
                core_service::uninstall()
            } else {
                Err("内核服务还在跑内核，先把它停下来".to_string())
            };
            let _ = tx.send(result);
        });
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        Ok(result) => {
                            this.update(&mut cx, |app, cx| {
                                app.core_service.action =
                                    crate::pages::settings::CoreServiceAction::Idle;
                                match result {
                                    Ok(()) => {
                                        app.core_service.error = None;
                                        crate::features::logging::info(
                                            "core",
                                            "内核服务卸掉了，内核改回用自己的身份跑",
                                        );
                                    }
                                    Err(reason) => {
                                        app.core_service.error = Some(reason.clone());
                                        crate::features::logging::error(
                                            "core",
                                            &format!("卸内核服务失败：{reason}"),
                                        );
                                    }
                                }
                                // What the system says now ✓ is read again ✓.
                                app.refresh_core_service_status(cx);
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(50))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => break,
                    }
                }
            }
        });
        self._core_process_task = Some(task);
    }

    /// Closes one of the problems of the node page ✓.
    ///
    /// The problems are worked out again every time the page is read ✓, so
    /// what was closed is remembered ✓ ✓.
    pub fn dismiss_node_problem(&mut self, problem: String, cx: &mut Context<Self>) {
        self.dismissed_node_problems.insert(problem);
        cx.notify();
    }

    /// Saves a policy group.
    ///
    /// The group is checked before it is written. A group that cannot be saved
    /// leaves the saved groups untouched and the reason is shown on the page.
    pub fn save_policy_group(
        &mut self,
        group: PolicyGroup,
        on_result: impl FnOnce(&mut Context<Self>, RuntimeCheck) + 'static,
        cx: &mut Context<Self>,
    ) {
        let mut group = group;
        // A member that points at the group itself is ignored ✓: the core
        // refuses a group that reaches itself ✓.
        group.members = policy_groups::without_itself(&group);
        // The built-in group keeps its name.
        if policy_groups::is_default_group(&group)
            && group.name != policy_groups::DEFAULT_GROUP_NAME
        {
            let reason = "「默认节点」是内置的，不能改名".to_string();
            self.policy_groups.error = Some(reason.clone());
            on_result(cx, RuntimeCheck::Refused(reason));
            cx.notify();
            return;
        }
        // The built-in group 漏网之鱼 is kept apart from the list, so it is
        // saved through its own place.
        if group.id == node_groups::FALLBACK_EXIT_ID {
            self.save_fallback_group(group, on_result, cx);
            return;
        }
        if let Err(reason) = policy_groups::validate(&group) {
            self.policy_groups.error = Some(reason.clone());
            on_result(cx, RuntimeCheck::Refused(reason));
            cx.notify();
            return;
        }
        if self.group_check_running {
            return;
        }
        let mut groups = self.policy_groups.groups.clone();
        // Every policy group holds the built-in group first ✓.
        if !policy_groups::is_default_group(&group) {
            group.members = policy_groups::with_default_member(group.members);
        }
        match groups.iter().position(|existing| existing.id == group.id) {
            Some(index) => {
                group.position = groups[index].position;
                groups[index] = group.clone();
            }
            None => {
                group.position = groups.len() as i64;
                groups.push(group.clone());
            }
        }
        // The core is asked about the configuration the group would produce.
        // Only when it accepts it is the group written.
        let change = RuntimeChange::PolicyGroup {
            group: group.clone(),
            policies: groups.clone(),
        };
        self.check_runtime_change(change, on_result, cx);
    }

    /// Removes a policy group.
    ///
    /// A group that a routing rule points at cannot be removed: the rule
    /// would point at a proxy group the core does not have, and the core
    /// refuses to start with such a rule.
    pub fn delete_policy_group(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(store) = &self.subscription_store else {
            self.policy_groups.error = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        };
        if self
            .policy_groups
            .groups
            .iter()
            .any(|group| group.id == id && policy_groups::is_default_group(group))
        {
            self.policy_groups.error = Some("「默认节点」是内置的，不能删除".to_string());
            cx.notify();
            return;
        }
        if let Some(reason) = self.policy_group_in_use(id) {
            self.policy_groups.error = Some(reason);
            cx.notify();
            return;
        }
        if let Err(error) = policy_groups::store::delete(store, id) {
            self.policy_groups.error = Some(error);
            cx.notify();
            return;
        }
        self.policy_groups.groups.retain(|group| group.id != id);
        self.policy_groups.error = None;
        self.regenerate_runtime(cx);
        cx.notify();
    }

    /// Enables or disables a policy group.
    ///
    /// A group that a routing rule points at cannot be disabled: the rule
    /// would point at a proxy group the core does not have.
    pub fn set_policy_group_enabled(&mut self, id: &str, enabled: bool, cx: &mut Context<Self>) {
        let Some(store) = &self.subscription_store else {
            self.policy_groups.error = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        };
        if !enabled {
            if let Some(reason) = self.policy_group_in_use(id) {
                self.policy_groups.error = Some(reason);
                cx.notify();
                return;
            }
        }
        let mut groups = self.policy_groups.groups.clone();
        let Some(group) = groups.iter_mut().find(|group| group.id == id) else {
            return;
        };
        group.enabled = enabled;
        let group = group.clone();
        if let Err(error) = policy_groups::store::save(store, &group) {
            self.policy_groups.error = Some(error);
            cx.notify();
            return;
        }
        self.policy_groups.groups = groups;
        self.policy_groups.error = None;
        self.regenerate_runtime(cx);
        cx.notify();
    }

    /// Shows or hides the members of a policy group.
    /// Moves a policy group to another place in the order.
    pub fn move_policy_group(&mut self, id: &str, target: usize, cx: &mut Context<Self>) {
        let Some(store) = &self.subscription_store else {
            self.policy_groups.error = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        };
        let mut groups = self.policy_groups.groups.clone();
        // The built-in group is always the first one ✓, so it is not moved ✓.
        if groups
            .iter()
            .any(|group| group.id == id && policy_groups::is_default_group(group))
        {
            return;
        }
        if let Err(error) = policy_groups::move_group(&mut groups, id, target) {
            self.policy_groups.error = Some(error);
            cx.notify();
            return;
        }
        for group in &groups {
            if let Err(error) = policy_groups::store::save(store, group) {
                self.policy_groups.error = Some(error);
                cx.notify();
                return;
            }
        }
        self.policy_groups.groups = groups;
        self.policy_groups.error = None;
        self.regenerate_runtime(cx);
        cx.notify();
    }

    /// Reads the routing rules from the database.
    pub fn load_routing_rules(&mut self) {
        let Some(store) = &self.subscription_store else {
            self.routing_rules.error = Some("订阅数据库不可用".to_string());
            return;
        };
        match routing_rules::store::load(store) {
            Ok(rules) => {
                self.routing_rules.rules = rules;
                self.routing_rules.error = None;
            }
            Err(error) => self.routing_rules.error = Some(error),
        }
    }

    /// Saves a routing rule.
    ///
    /// The rule is checked before it is written. A rule that cannot be saved
    /// leaves the saved rules untouched and the reason is shown on the page.
    pub fn save_routing_rule(
        &mut self,
        rule: RoutingRule,
        on_result: impl FnOnce(&mut Context<Self>, RuntimeCheck) + 'static,
        cx: &mut Context<Self>,
    ) {
        if let Err(reason) = routing_rules::validate(&rule) {
            self.routing_rules.error = Some(reason.clone());
            on_result(cx, RuntimeCheck::Refused(reason));
            cx.notify();
            return;
        }
        if self.group_check_running {
            return;
        }
        let mut rules = self.routing_rules.rules.clone();
        let mut rule = rule;
        match rules.iter().position(|existing| existing.id == rule.id) {
            Some(index) => {
                rule.position = rules[index].position;
                rules[index] = rule.clone();
            }
            None => {
                rule.position = rules.len() as i64;
                rules.push(rule.clone());
            }
        }
        // The core is asked about the configuration the rule would produce.
        // Only when it accepts it is the rule written.
        let change = RuntimeChange::RoutingRule {
            rule: rule.clone(),
            rules: rules.clone(),
        };
        self.check_runtime_change(change, on_result, cx);
    }

    /// Removes a routing rule.
    pub fn delete_routing_rule(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(store) = &self.subscription_store else {
            self.routing_rules.error = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        };
        if let Err(error) = routing_rules::store::delete(store, id) {
            self.routing_rules.error = Some(error);
            cx.notify();
            return;
        }
        self.routing_rules.rules.retain(|rule| rule.id != id);
        self.routing_rules.error = None;
        self.regenerate_runtime(cx);
        cx.notify();
    }

    /// Enables or disables a routing rule.
    pub fn set_routing_rule_enabled(&mut self, id: &str, enabled: bool, cx: &mut Context<Self>) {
        let Some(store) = &self.subscription_store else {
            self.routing_rules.error = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        };
        let mut rules = self.routing_rules.rules.clone();
        let Some(rule) = rules.iter_mut().find(|rule| rule.id == id) else {
            return;
        };
        rule.enabled = enabled;
        let rule = rule.clone();
        if let Err(error) = routing_rules::store::save(store, &rule) {
            self.routing_rules.error = Some(error);
            cx.notify();
            return;
        }
        self.routing_rules.rules = rules;
        self.routing_rules.error = None;
        self.regenerate_runtime(cx);
        cx.notify();
    }

    /// Moves a routing rule to another place in the order.
    ///
    /// The rules are tried from the top down, so the order is the priority.
    pub fn move_routing_rule(&mut self, id: &str, target: usize, cx: &mut Context<Self>) {
        let Some(store) = &self.subscription_store else {
            self.routing_rules.error = Some("订阅数据库不可用".to_string());
            cx.notify();
            return;
        };
        let mut rules = self.routing_rules.rules.clone();
        if let Err(error) = routing_rules::move_rule(&mut rules, id, target) {
            self.routing_rules.error = Some(error);
            cx.notify();
            return;
        }
        for rule in &rules {
            if let Err(error) = routing_rules::store::save(store, rule) {
                self.routing_rules.error = Some(error);
                cx.notify();
                return;
            }
        }
        self.routing_rules.rules = rules;
        self.routing_rules.error = None;
        self.regenerate_runtime(cx);
        cx.notify();
    }

    /// Why a policy group cannot be removed or disabled, if it cannot.
    ///
    /// A policy group that a routing rule points at cannot be removed or
    /// disabled: the rule would point at a proxy group the core does not
    /// have, and the core refuses to start with such a rule.
    ///
    /// A disabled rule holds the group back as well: the rule still names it,
    /// so enabling the rule later would point at a group that is gone.
    fn policy_group_in_use(&self, id: &str) -> Option<String> {
        let rules: Vec<&RoutingRule> = self
            .routing_rules
            .rules
            .iter()
            .filter(|rule| rule.target == id)
            .collect();
        if rules.is_empty() {
            return None;
        }
        let name = self
            .policy_groups
            .groups
            .iter()
            .find(|group| group.id == id)
            .map(|group| group.name.clone())
            .unwrap_or_else(|| "该策略组".to_string());
        let first = rules[0];
        Some(format!(
            "策略组「{name}」被路由规则「{} {}」使用，请先改掉这条规则",
            first.kind.config_name(),
            if first.kind.needs_value() {
                first.value.clone()
            } else {
                String::new()
            }
        ))
    }

    pub fn select_node_tab(&mut self, tab: Option<String>, cx: &mut Context<Self>) {
        self.subscriptions.node_tab = tab;
        cx.notify();
    }

    /// Runs the mihomo speed test for one node through the running core.
    ///
    /// The core is addressed by the node's runtime name. The controller address and
    /// secret are read from `runtime.yaml` on the background thread, so a missing or
    /// unreadable file is reported on the node instead of blocking the UI.
    ///
    /// `provider` is the subscription the node belongs to: the core keeps the nodes
    /// of a provider out of its proxy list, so they are addressed through it.
    pub fn measure_node_speed(
        &mut self,
        provider: String,
        runtime_name: String,
        cx: &mut Context<Self>,
    ) {
        if self.subscriptions.latency_running {
            return;
        }
        let config_path = match core_manager::runtime_config_path() {
            Ok(path) => path,
            Err(error) => {
                self.subscriptions.latency.insert(
                    runtime_name,
                    Latency::Failed(format!("无法定位运行时配置：{error}")),
                );
                cx.notify();
                return;
            }
        };
        let test_url = ApplicationSettings::speed_test_url(cx);
        let timeout_ms = ApplicationSettings::speed_test_timeout(cx);
        self.subscriptions.latency_running = true;
        self.subscriptions.latency_target = Some(runtime_name.clone());
        self.subscriptions.latency_error = None;
        cx.notify();

        let (tx, rx) = channel::<(String, Latency)>();
        let node = runtime_name.clone();
        std::thread::spawn(move || {
            let latency = match mihomo_controller::read_controller(&config_path) {
                Ok(controller) => {
                    match mihomo_controller::test_node_delay(
                        &controller,
                        Some(&provider),
                        &node,
                        &test_url,
                        timeout_ms,
                    ) {
                        Ok(delay) => Latency::Measured {
                            rtt: Duration::from_millis(delay),
                            via: format!("经 mihomo 测速（{test_url}，超时 {timeout_ms} ms）"),
                        },
                        Err(error) => Latency::Failed(error.message()),
                    }
                }
                Err(error) => Latency::Failed(error),
            };
            let _ = tx.send((node, latency));
        });

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        Ok((node, latency)) => {
                            this.update(&mut cx, |app, cx| {
                                if app
                                    .subscriptions
                                    .node_source
                                    .nodes()
                                    .iter()
                                    .any(|n| n.runtime_name == node)
                                {
                                    let results = [(node.clone(), latency.clone())];
                                    app.subscriptions.latency.insert(node, latency);
                                    // The result is kept in the database, so every
                                    // page can show it later.
                                    app.save_measured_delays(&results);
                                    publish_to_board(&results);
                                }
                                app.subscriptions.latency_running = false;
                                app.subscriptions.latency_target = None;
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => {
                            this.update(&mut cx, |app, cx| {
                                app.subscriptions.latency_running = false;
                                app.subscriptions.latency_target = None;
                                app.subscriptions.latency_error =
                                    Some("节点测速任务意外中断".to_string());
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                    }
                }
            }
        });
        self._node_speed_task = Some(task);
    }

    /// Saves the speed-test URL and timeout from the node page.
    ///
    /// Both values are checked before either is written, so a bad timeout does not
    /// leave a new URL saved next to an old timeout.
    pub fn save_speed_test_settings(
        &mut self,
        url: &str,
        timeout_text: &str,
        cx: &mut Context<Self>,
    ) {
        let result = (|| {
            let timeout_ms: u64 = timeout_text
                .trim()
                .parse()
                .map_err(|_| format!("超时必须是整数毫秒：{}", timeout_text.trim()))?;
            let url = crate::features::application_config::normalize_speed_test_url(url)?;
            let timeout_ms =
                crate::features::application_config::normalize_speed_test_timeout(timeout_ms)?;
            Ok::<_, String>((url, timeout_ms))
        })();
        let saved = result.and_then(|(url, timeout_ms)| {
            ApplicationSettings::set_speed_test_url(cx, &url)?;
            ApplicationSettings::set_speed_test_timeout(cx, timeout_ms)
        });
        match saved {
            Ok(()) => {
                self.subscriptions.speed_test_error = None;
                // The proxy groups carry the test URL and timeout, so the runtime
                // configuration has to follow the new values.
                self.regenerate_runtime(cx);
            }
            Err(error) => self.subscriptions.speed_test_error = Some(error),
        }
        cx.notify();
    }

    pub fn set_node_sort(
        &mut self,
        sort: subscription_manager::nodes::NodeSort,
        cx: &mut Context<Self>,
    ) {
        self.subscriptions.node_sort = sort;
        // The sort is a preference of the program, so it is kept in the
        // program configuration and is still there the next time it starts.
        ApplicationSettings::set_node_sort(cx, sort.key());
        cx.notify();
    }

    /// Tests every node of the selected proxy groups through the core.
    ///
    /// The core tests the nodes of one group at a time, ten in parallel, so a
    /// group with many nodes takes a while. The page shows "测试中…" meanwhile.
    /// Results come back through a channel and are stored by runtime name.
    pub fn measure_providers_latency(&mut self, cx: &mut Context<Self>) {
        if self.subscriptions.latency_running {
            return;
        }
        let groups = self.selected_provider_groups();
        if groups.is_empty() {
            return;
        }
        let config_path = match core_manager::runtime_config_path() {
            Ok(path) => path,
            Err(error) => {
                self.subscriptions.latency_error = Some(format!("无法定位运行时配置：{error}"));
                cx.notify();
                return;
            }
        };
        let test_url = ApplicationSettings::speed_test_url(cx);
        let timeout_ms = ApplicationSettings::speed_test_timeout(cx);
        self.subscriptions.latency_running = true;
        // The groups are tested as a whole, so the button that starts them
        // waits for them. Testing a single node does not.
        self.subscriptions.group_test_running = true;
        self.subscriptions.latency_error = None;
        cx.notify();

        let (tx, rx) = channel::<Result<Vec<(String, Latency)>, String>>();
        std::thread::spawn(move || {
            let result = (|| {
                let controller = mihomo_controller::read_controller(&config_path)?;
                let via = format!("经 mihomo 测速（{test_url}，超时 {timeout_ms} ms）");
                let mut results = Vec::new();
                for group in &groups {
                    // Every node is tested through `GET /proxies/{name}/delay`,
                    // ten at a time like the core's own health check.
                    let measured = mihomo_controller::test_nodes_delay(
                        &controller,
                        Some(&group.name),
                        &group.nodes,
                        &test_url,
                        timeout_ms,
                        10,
                    );
                    for (name, outcome) in measured {
                        let latency = match outcome {
                            Ok(delay) => Latency::Measured {
                                rtt: Duration::from_millis(delay),
                                via: via.clone(),
                            },
                            Err(error) => Latency::Failed(error.message()),
                        };
                        results.push((name, latency));
                    }
                }
                Ok(results)
            })();
            let _ = tx.send(result);
        });

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        Ok(result) => {
                            this.update(&mut cx, |app, cx| {
                                match result {
                                    Ok(results) => {
                                        for (name, latency) in &results {
                                            app.subscriptions
                                                .latency
                                                .insert(name.clone(), latency.clone());
                                        }
                                        // The results are kept in the database, so
                                        // every page can show them later.
                                        app.save_measured_delays(&results);
                                        publish_to_board(&results);
                                        app.subscriptions.latency_error = None;
                                    }
                                    Err(reason) => {
                                        app.subscriptions.latency_error = Some(reason);
                                    }
                                }
                                app.subscriptions.latency_running = false;
                                app.subscriptions.group_test_running = false;
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => {
                            this.update(&mut cx, |app, cx| {
                                app.subscriptions.latency_running = false;
                                app.subscriptions.group_test_running = false;
                                app.subscriptions.latency_error =
                                    Some("延迟测试任务意外中断".to_string());
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                    }
                }
            }
        });
        self._latency_task = Some(task);
    }

    /// The proxy groups the latency test covers.
    ///
    /// The "全部" tab tests every group; a subscription tab tests only that
    /// group. A tab whose subscription is gone falls back to every group, the
    /// same way the node page falls back to the "全部" tab. Each entry carries
    /// how many nodes the group holds, which decides how long the core may
    /// need.
    fn selected_provider_groups(&self) -> Vec<ProviderGroup> {
        let nodes = self.subscriptions.node_source.nodes();
        let selected = self
            .subscriptions
            .node_tab
            .as_deref()
            .filter(|tab| nodes.iter().any(|node| node.subscription == *tab));
        let mut groups: Vec<ProviderGroup> = Vec::new();
        for node in nodes {
            if selected.is_some_and(|source| source != node.subscription) {
                continue;
            }
            match groups
                .iter_mut()
                .find(|group| group.name == node.subscription)
            {
                Some(group) => group.nodes.push(node.runtime_name.clone()),
                None => groups.push(ProviderGroup {
                    name: node.subscription.clone(),
                    nodes: vec![node.runtime_name.clone()],
                }),
            }
        }
        groups
    }

    /// Rebuilds the node list from the stored YAML of every enabled subscription.
    /// Loads the node page's list from the running core's `/proxies`.
    ///
    /// The subscription YAML is read first, to know which subscription each node
    /// belongs to and which runtime name to look for. The core is then asked on a
    /// background thread. If the core is not running the page shows that, not the
    /// subscription's own list.
    pub fn refresh_nodes(&mut self, cx: &mut Context<Self>) {
        if self.subscription_store.is_none() {
            self.subscriptions.node_source =
                subscription_manager::nodes::NodeSource::Failed("订阅数据库不可用".to_string());
            return;
        }
        // The nodes come from the database; the core only says which of them it
        // knows and how fast they are.
        let subscription_nodes = match self.read_node_entries() {
            Ok(nodes) => nodes,
            Err(error) => {
                self.subscriptions.node_source =
                    subscription_manager::nodes::NodeSource::Failed(error.clone());
                self.subscriptions.node_problems = vec![error];
                cx.notify();
                return;
            }
        };
        self.nodes = subscription_nodes.clone();

        let config_path = match core_manager::runtime_config_path() {
            Ok(path) => path,
            Err(error) => {
                self.subscriptions.node_source = subscription_manager::nodes::NodeSource::Failed(
                    format!("无法定位运行时配置：{error}"),
                );
                cx.notify();
                return;
            }
        };
        self.subscriptions.node_source = subscription_manager::nodes::NodeSource::Loading;
        cx.notify();

        // The core is asked for its providers and for its proxies in one
        // go ✓: the providers say which nodes the core knows ✓ and the
        // proxies say how fast they are ✓ and what they can carry ✓.
        let (tx, rx) = channel::<CoreNodeAnswer>();
        std::thread::spawn(move || {
            let (providers, proxies) = match mihomo_controller::read_controller(&config_path) {
                Ok(controller) => (
                    mihomo_controller::fetch_providers(&controller),
                    mihomo_controller::fetch_proxies(&controller),
                ),
                Err(reason) => (
                    Err(DelayError::BadResponse(reason.clone())),
                    Err(DelayError::BadResponse(reason)),
                ),
            };
            let _ = tx.send(CoreNodeAnswer { providers, proxies });
        });

        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        Ok(answer) => {
                            this.update(&mut cx, |app, cx| {
                                app.apply_core_providers(
                                    &subscription_nodes,
                                    answer.providers,
                                    answer.proxies,
                                );
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(100))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => {
                            this.update(&mut cx, |app, cx| {
                                app.subscriptions.node_source =
                                    subscription_manager::nodes::NodeSource::Failed(
                                        "节点列表任务意外中断".to_string(),
                                    );
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                    }
                }
            }
        });
        self._node_list_task = Some(task);
    }

    /// Reads the nodes of the core again, once the core is ready for it.
    ///
    /// The core needs a moment to open its controller after it starts, so the
    /// read waits for it. Without the wait the read would find no core and
    /// the page would say the core is not running while it is.
    fn refresh_nodes_when_the_core_is_ready(&mut self, cx: &mut Context<Self>) {
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                this.update(&mut cx, |app, cx| app.refresh_nodes(cx)).ok();
            }
        });
        self._node_refresh_task = Some(task);
    }

    /// Stores the core's answer as the node page's list.
    ///
    /// The providers say which nodes the core knows ✓; the proxies say how
    /// fast they are ✓ and what they can carry ✓.
    fn apply_core_providers(
        &mut self,
        subscription_nodes: &[subscription_manager::nodes::NodeEntry],
        result: Result<Vec<CoreProvider>, DelayError>,
        proxies: Result<Vec<CoreProxy>, DelayError>,
    ) {
        // What every node can carry is a fact about the core, so it is read
        // from the answer of `/proxies`.
        self.subscriptions.node_caps = match &proxies {
            Ok(proxies) => subscription_manager::nodes::caps_by_runtime_name(proxies),
            Err(_) => std::collections::HashMap::new(),
        };
        // The delay the core measured last is newer than the one in the
        // database ✓, so it wins ✓. A proxy the core has not measured keeps
        // the value that is stored ✓.
        if let Ok(proxies) = &proxies {
            for proxy in proxies {
                let Some(delay) = proxy.delay else {
                    continue;
                };
                let via = proxy.provider.clone().unwrap_or_else(|| "内核".to_string());
                self.subscriptions.latency.insert(
                    proxy.name.clone(),
                    Latency::Measured {
                        rtt: Duration::from_millis(delay),
                        via,
                    },
                );
            }
        }
        let (source, problems) = node_source_from_core(subscription_nodes, result);
        if let subscription_manager::nodes::NodeSource::Ready { nodes, .. } = &source {
            let current: std::collections::HashSet<String> =
                nodes.iter().map(|node| node.runtime_name.clone()).collect();
            self.subscriptions
                .latency
                .retain(|name, _| current.contains(name));
        }
        // The shared board holds the results measured through the delay
        // interface; they are newer than the history of the core. The board
        // also knows the policy groups, which are not subscription nodes, so
        // it is put over the delays after the list was trimmed to the nodes.
        self.apply_board_latencies();
        // The nodes the core does not have are only written into the log: the
        // program knows it, and the page does not need a banner for it.
        if let subscription_manager::nodes::NodeSource::Ready { missing, .. } = &source {
            if *missing > 0 {
                logging::warn(
                    "nodes",
                    &format!(
                        "有 {missing} 个订阅节点未在内核中找到，可能需要重新生成运行时配置（重启内核或更新订阅）。"
                    ),
                );
            }
        }
        for problem in &problems {
            logging::warn("nodes", problem);
        }
        self.subscriptions.node_problems.clear();
        self.subscriptions.node_source = source;
    }

    /// Re-reads the installed core version without blocking the UI thread.
    ///
    /// `mihomo -v` starts a process, which takes a moment; the page keeps the
    /// version it has until the new one has been read.
    pub fn refresh_installed_version(&mut self, cx: &mut Context<Self>) {
        let (tx, rx) = channel::<String>();
        std::thread::spawn(move || {
            let _ = tx.send(
                core_manager::installed_version()
                    .unwrap_or_else(|error| format!("版本读取失败：{error}")),
            );
        });
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        Ok(version) => {
                            this.update(&mut cx, |app, cx| {
                                app.settings.current_version = version;
                                cx.notify();
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(50))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => break,
                    }
                }
            }
        });
        self._version_task = Some(task);
    }

    /// Opens the runtime configuration in the editor of the system.
    ///
    /// The user writes the file and saves it ✓; the program reads it again
    /// when the user asks it to reload ✓.
    pub fn open_runtime_config_in_editor(&mut self, cx: &mut Context<Self>) {
        match core_manager::runtime_config_path() {
            Ok(path) if path.exists() => cx.open_with_system(&path),
            Ok(_) => self.report_runtime_problem(
                "还没有生成运行时配置，请先保存 Mihomo 配置或修改订阅".to_string(),
                cx,
            ),
            Err(error) => {
                self.report_runtime_problem(format!("无法确定运行时配置路径：{error}"), cx)
            }
        }
    }

    /// Watches a running core and reports an unexpected exit.
    ///
    /// The loop ends when the state leaves `Running`, so it never runs while the
    /// core is stopped or busy.
    fn start_core_watch(&mut self, cx: &mut Context<Self>) {
        let Ok((executable, pid_path, log_path)) = core_paths() else {
            return;
        };
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    cx.background_executor().timer(Duration::from_secs(2)).await;
                    let (tx, rx) = channel::<CoreRunState>();
                    let (executable, pid_path, log_path) =
                        (executable.clone(), pid_path.clone(), log_path.clone());
                    std::thread::spawn(move || {
                        let _ = tx.send(probe_recorded(&executable, &pid_path, &log_path));
                    });
                    let observed = loop {
                        match rx.try_recv() {
                            Ok(state) => break Some(state),
                            Err(TryRecvError::Empty) => {
                                cx.background_executor()
                                    .timer(Duration::from_millis(50))
                                    .await;
                            }
                            Err(TryRecvError::Disconnected) => break None,
                        }
                    };
                    let Some(observed) = observed else {
                        break;
                    };
                    let keep_watching = this
                        .update(&mut cx, |app, cx| {
                            if !matches!(app.core_run, CoreRunState::Running { .. }) {
                                app._core_probe_task = None;
                                return false;
                            }
                            if observed != app.core_run {
                                app.core_run = observed;
                                app._core_probe_task = None;
                                cx.notify();
                                return false;
                            }
                            true
                        })
                        .unwrap_or(false);
                    if !keep_watching {
                        break;
                    }
                }
            }
        });
        self._core_probe_task = Some(task);
    }

    /// Reads whether the service is installed and running, in the background ✓.
    ///
    /// The answer takes a moment (on Windows it starts `schtasks`) ✓, so it is
    /// never asked while a page is drawn ✓: the page shows what was read
    /// last ✓.
    pub fn refresh_core_service_status(&mut self, cx: &mut Context<Self>) {
        let (tx, rx) = channel::<(bool, bool)>();
        std::thread::spawn(move || {
            let status = match core_manager::app_data_dir() {
                Ok(data_dir) => core_service::status(&data_dir),
                Err(_) => (false, false),
            };
            let _ = tx.send(status);
        });
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let status = loop {
                    match rx.try_recv() {
                        Ok(status) => break Some(status),
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(50))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => break None,
                    }
                };
                let Some((installed, running)) = status else {
                    return;
                };
                this.update(&mut cx, |app, cx| {
                    // A repaint is only worth it when something changed ✓.
                    if app.core_service.installed != installed
                        || app.core_service.running != running
                    {
                        app.core_service.installed = installed;
                        app.core_service.running = running;
                        cx.notify();
                    }
                })
                .ok();
            }
        });
        self._core_service_status_task = Some(task);
    }

    /// Keeps the state of the service up to date ✓.
    ///
    /// The service can be installed or removed outside the program ✓, so the
    /// state is read again every few seconds ✓ — in the background ✓, so the
    /// window never waits for it ✓.
    fn start_core_service_watch(&mut self, cx: &mut Context<Self>) {
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_secs(10))
                        .await;
                    let updated = this.update(&mut cx, |app, cx| {
                        app.refresh_core_service_status(cx);
                    });
                    if updated.is_err() {
                        break;
                    }
                }
            }
        });
        self._core_service_watch_task = Some(task);
    }

    pub fn open_core_directory(&mut self, cx: &mut Context<Self>) {
        match core_manager::core_dir() {
            Ok(path) => cx.open_with_system(&path),
            Err(error) => {
                self.core_run = CoreRunState::Failed(format!("无法确定内核目录：{error}"));
                cx.notify();
            }
        }
    }

    /// Reads the state of the core again, without blocking the UI thread.
    ///
    /// The probe asks the system about the process; on Unix that starts `ps`,
    /// so it runs on a thread of its own and the answer is written back when
    /// it is there.
    pub fn refresh_core_state(&mut self, cx: &mut Context<Self>) {
        if self.core_run.is_busy() {
            return;
        }
        let Ok((executable, pid_path, log_path)) = core_paths() else {
            return;
        };
        let (tx, rx) = channel::<CoreRunState>();
        std::thread::spawn(move || {
            let _ = tx.send(probe_recorded(&executable, &pid_path, &log_path));
        });
        let task = cx.spawn(move |this: WeakEntity<App>, cx: &mut AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    match rx.try_recv() {
                        Ok(state) => {
                            this.update(&mut cx, |app, cx| {
                                // A start or a stop that began while the probe
                                // ran owns the state now.
                                if !app.core_run.is_busy() {
                                    app.core_run = state;
                                    cx.notify();
                                }
                            })
                            .ok();
                            break;
                        }
                        Err(TryRecvError::Empty) => {
                            cx.background_executor()
                                .timer(Duration::from_millis(50))
                                .await;
                        }
                        Err(TryRecvError::Disconnected) => break,
                    }
                }
            }
        });
        self._core_state_task = Some(task);
    }
}

/// The ids of the nodes the core knows.
///
/// Only the subscriptions that are on are counted ✓: a subscription that is
/// off does not give its nodes to the core ✓, so a member that points at one
/// of them points at nothing ✓ and is left out ✓.
///
/// A subscription that is on but whose traffic is used up keeps its nodes ✓,
/// because it may come back ✓.
///
/// `None` means that the ids could not be read ✓: the caller then leaves the
/// members alone ✓, because a member that is there may look like one that is
/// gone ✓.
fn node_ids_the_core_knows(store: &SubscriptionStore) -> Option<Vec<String>> {
    let subscriptions = store.list().ok()?;
    let ids: Vec<String> = subscriptions
        .iter()
        .filter(|subscription| subscription.enabled)
        .map(|subscription| subscription.id.clone())
        .collect();
    let records = store.list_nodes(&ids).ok()?;
    Some(records.into_iter().map(|record| record.id).collect())
}

/// Everything the policy page reads from the machine, in one piece.
struct PolicyPageData {
    /// The exit groups, or why they could not be read.
    node_groups: Result<Vec<NodeGroup>, String>,
    /// The nodes of every exit group, by the id of the group.
    members: HashMap<String, Vec<String>>,
    /// The policy groups, or why they could not be read.
    policy_groups: Result<Vec<PolicyGroup>, String>,
    /// The routing rules, or why they could not be read.
    rules: Result<Vec<RoutingRule>, String>,
    /// The saved configurations, the one that comes with the program first.
    presets: Vec<policy_presets::store::Preset>,
    /// What went wrong while the groups were brought up to date.
    errors: Vec<String>,
}

/// Reads what the policy page shows.
///
/// This is the slow part of opening the page: the database is read, the nodes
/// of every exit group are matched and written back, and the saved
/// configurations are parsed. It runs on a thread of its own, never while a
/// page is drawn.
fn read_policy_page(
    store: &SubscriptionStore,
    nodes: &[subscription_manager::nodes::NodeEntry],
    geo: policy_presets::GeoSettings,
    presets_dir: Option<&std::path::Path>,
) -> PolicyPageData {
    let mut errors = Vec::new();
    let node_groups = node_groups::store::load(store);
    let mut members = HashMap::new();
    if let Ok(groups) = &node_groups {
        // The names of the nodes of every group come back with the matching,
        // so they are not worked out twice.
        match node_groups::store::sync_members(store, groups, nodes) {
            Ok(matched) => members = matched,
            Err(error) => errors.push(error),
        }
    }
    let mut presets = presets_dir.map_or_else(Vec::new, policy_presets::store::list);
    if let Ok(built_in) = policy_presets::store::Preset::built_in(geo) {
        presets.insert(0, built_in);
    }
    PolicyPageData {
        node_groups,
        members,
        policy_groups: policy_groups::store::load(store),
        rules: routing_rules::store::load(store),
        presets,
        errors,
    }
}

/// Stops the readers only the main window shows, and drops what they hold.
///
/// The log of the core and its connections are shown in the main window only:
/// while it is closed nothing reads them, so the lines and the connections
/// they hold are given back. The traffic and the memory stay, because the
/// panel of the tray icon shows them. A window that opens again starts the
/// readers anew.
pub fn stop_window_readers(cx: &mut gpui_kit::App) {
    let log = cx.default_global::<core_logs::CoreLogReader>();
    log.task = None;
    log.stop_reader();
    // The pause the user chose is kept; the lines are not.
    let paused = log.state.paused;
    log.state = core_logs::CoreLogState {
        paused,
        ..core_logs::CoreLogState::default()
    };
    let connections = cx.default_global::<core_stats::ConnectionsReader>();
    connections.task = None;
    connections.stop_reader();
    connections.state = core_stats::ConnectionsState::default();
}

/// Whether anything shows the traffic of the core right now, and whether
/// anything shows its memory.
///
/// The main window shows both in its status bar, the panel shows both on the
/// desktop, and the floating window and the icon of the menu bar show the speed
/// alone. On the host the main window is a child process of its own, so the
/// child being there counts as the main window showing them. While none of them
/// is there nothing has to be read.
pub fn stats_are_wanted(cx: &mut gpui_kit::App) -> (bool, bool) {
    let main_window = crate::main_window::is_open(cx);
    let window_child = crate::window_process::is_running(cx);
    let panel = crate::panel::is_open(cx);
    let floating = crate::floating_window::is_open(cx);
    let menu_bar_speed = ApplicationSettings::menu_bar_speed(cx);
    stats_wanted(main_window, window_child, panel, floating, menu_bar_speed)
}

/// What has to be read, given every place that can show the stats.
///
/// `main_window` is this process being the main window with its window open;
/// `window_child` is this process being the host with the main-window child
/// running. The memory is shown by the main window and the panel alone; the
/// floating window and the menu bar icon show the speed alone.
fn stats_wanted(
    main_window: bool,
    window_child: bool,
    panel: bool,
    floating: bool,
    menu_bar_speed: bool,
) -> (bool, bool) {
    let main = main_window || window_child;
    (main || panel || floating || menu_bar_speed, main || panel)
}

/// Keeps the reader of the traffic and of the memory in step with what shows
/// them.
/// Whether the traffic is drawn as a curve right now.
///
/// The main window and the panel draw the traffic of the core as a line plot,
/// so a new picture every second is what they are there for. The floating
/// window and the icon of the menu bar only write the two numbers, and a new
/// picture is paid for whatever it shows.
///
/// On the systems where the main window lives in a process of its own, the
/// host learns that it is open from the child it started: while the child is
/// there the floating window of the host keeps the same one-second beat as the
/// status bar of the window, so the two readings follow the same sample; once
/// the window is closed the host goes back to the slower beat.
pub fn traffic_is_drawn_as_a_curve(cx: &mut gpui_kit::App) -> bool {
    crate::main_window::is_open(cx)
        || crate::window_process::is_running(cx)
        || crate::panel::is_open(cx)
}

pub fn sync_core_stats(cx: &mut gpui_kit::App) {
    // The host is the only reader of the streams of the core: the main-window
    // process gets the samples over the pipe from it and opens no stream of
    // its own.
    if crate::role::is_window_process() {
        return;
    }
    let (wanted, memory) = stats_are_wanted(cx);
    core_stats::sync(cx, wanted, memory);
}

#[cfg(test)]
mod stats_wanted_tests {
    use super::stats_wanted;

    /// Every place that shows the stats asks for what it needs: the main
    /// window (even as a child of the host) and the panel ask for the memory
    /// as well, the floating window and the menu bar icon ask for the speed
    /// alone, and with nothing open nothing is read.
    #[test]
    fn the_wanted_streams_follow_the_places_that_show_them() {
        // Nothing shows anything.
        assert_eq!(
            stats_wanted(false, false, false, false, false),
            (false, false)
        );
        // Only the floating window or only the menu bar icon: speed alone.
        assert_eq!(
            stats_wanted(false, false, false, true, false),
            (true, false)
        );
        assert_eq!(
            stats_wanted(false, false, false, false, true),
            (true, false)
        );
        assert_eq!(stats_wanted(false, false, false, true, true), (true, false));
        // The panel shows the speed and the memory.
        assert_eq!(stats_wanted(false, false, true, false, false), (true, true));
        // The main window itself reads both; on the host the child process of
        // the window counts as the window being open.
        assert_eq!(stats_wanted(true, false, false, false, false), (true, true));
        assert_eq!(stats_wanted(false, true, false, false, false), (true, true));
        // The child and the floating window together: still both.
        assert_eq!(stats_wanted(false, true, false, true, false), (true, true));
    }
}

/// Forgets what only the main window shows.
///
/// The pictures of the icons and of the flags, the icon set and the results of
/// the two checks are held for the pages of the main window: while it is closed
/// nothing shows them, so they are given back. What the panel and the floating
/// window read stays.
pub fn forget_window_caches(cx: &mut gpui_kit::App) {
    crate::features::icons::forget(cx);
    crate::features::flags::forget(cx);
    crate::features::exit_check::forget(cx);
    crate::features::unlock_check::forget(cx);
}

fn core_paths() -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let executable = core_manager::mihomo_path().map_err(|error| error.to_string())?;
    let pid_path = core_manager::pid_path().map_err(|error| error.to_string())?;
    let log_path = core_manager::log_path().map_err(|error| error.to_string())?;
    Ok((executable, pid_path, log_path))
}

impl Render for App {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        ApplicationSettings::sync_system_appearance(window, cx);
        // The layer of the text selection ✓: it is the first child of the root
        // ✓, so the text of the tables can be selected and copied ✓.
        div()
            .size_full()
            .child(gpui_kit::base::TextSelectionLayer)
            .child(crate::timed::timed(
                "shell",
                shell::render(self.current_page, self, window, cx),
            ))
    }
}

/// Builds the application: its state and the work that starts with it.
///
/// Publishes the results measured in this process to the shared latency board
/// and hands them to the host, whose panel shows the same results.
fn publish_to_board(results: &[(String, Latency)]) {
    let changed = board::publish(board::from_results(results));
    if !changed.is_empty() {
        crate::window_ipc::send_to_host(&crate::window_ipc::ChildToHost::Latency {
            records: changed,
        });
    }
}

/// Brings the results the panel measured into the open window.
///
/// The records go into the shared board first; a window that is not open yet
/// picks them up from the board when it is built. This is only called in the
/// main-window process, where the command arrives over the pipe (`window_ipc`).
pub fn accept_latency_records(cx: &mut gpui_kit::App, records: Vec<board::Record>) {
    let accepted = board::merge(records);
    if accepted.is_empty() {
        return;
    }
    let Some(app) = crate::main_window::app_entity(cx) else {
        return;
    };
    app.update(cx, |app, cx| {
        app.apply_shared_latency(&accepted);
        cx.notify();
    });
}

/// The window and the tray icon both open the application, so the work is here
/// and not in one of them.
pub fn build(cx: &mut Context<App>) -> App {
    let mut app = App::default();
    // The sort of the node list is a preference of the program, so it comes
    // back from the program configuration.
    app.subscriptions.node_sort =
        subscription_manager::nodes::NodeSort::from_key(&ApplicationSettings::node_sort(cx));
    app.start_initialization(cx);
    app.check_core_update(cx);
    // The overview shows the report of the address the machine goes out by.
    // The answer of the last run is picked up first ✓, so starting the program
    // does not spend a read of the day on an address read an hour ago ✓.
    crate::features::ipok::ensure_report(cx);
    // Whether the service that runs the core as an administrator is there:
    // read once now ✓, so the page does not say 「没装上」 for the first
    // seconds ✓, and kept up to date afterwards ✓.
    app.refresh_core_service_status(cx);
    app.start_core_service_watch(cx);
    // The subscriptions that are due are updated on their own.
    app.start_subscription_auto_update(cx);
    if crate::features::application_config::ApplicationSettings::core_auto_start(cx) {
        app.start_core(cx);
    }
    app.apply_board_latencies();
    app
}

#[cfg(test)]
mod auto_update_tests {
    use super::auto_update_interval;

    #[test]
    fn the_interval_of_the_settings_becomes_a_duration() {
        assert_eq!(auto_update_interval(1.0).as_secs(), 3600);
        assert_eq!(auto_update_interval(24.0).as_secs(), 24 * 3600);
    }

    #[test]
    fn an_interval_that_cannot_be_represented_does_not_panic() {
        // A duration that does not fit would panic while it is made.
        assert!(auto_update_interval(f64::NAN).as_secs() > 0);
        assert!(auto_update_interval(f64::INFINITY).as_secs() > 0);
        assert!(auto_update_interval(f64::NEG_INFINITY).as_secs() > 0);
        assert!(auto_update_interval(1e300).as_secs() > 0);
        assert!(auto_update_interval(-5.0).as_secs() == 0);
    }
}

#[cfg(test)]
mod subscription_log_tests {
    use super::App;
    use crate::features::subscription_manager::model::Subscription;

    fn subscription(name: &str) -> Subscription {
        Subscription {
            id: "id".to_string(),
            name: name.to_string(),
            url: "https://example.com/config.yaml".to_string(),
            user_agent: "clash.mate".to_string(),
            enabled: true,
            auto_update: true,
            file_name: "id.yaml".to_string(),
            usage: Default::default(),
            updated_at: 0,
            created_at: 0,
            name_prefix: String::new(),
            last_error: None,
            node_count: 0,
        }
    }

    #[test]
    fn the_line_about_an_updated_subscription_names_it() {
        let message = App::subscription_updated_message(&subscription("网际快车"));
        assert!(message.contains("网际快车"), "{message}");
        assert!(message.contains("订阅已更新"), "{message}");
    }

    #[test]
    fn the_line_about_a_failed_subscription_names_it() {
        let message = App::subscription_failed_message("白月光", "下载订阅失败：HTTP 500");
        assert!(message.contains("白月光"), "{message}");
        assert!(message.contains("下载订阅失败"), "{message}");
    }
}

#[cfg(test)]
mod node_ids_tests {
    use super::node_ids_the_core_knows;
    use crate::features::subscription_manager::model::{
        SubscriptionPayload, SubscriptionSettingsPatch, SubscriptionUsage,
    };
    use crate::features::subscription_manager::store::SubscriptionStore;

    /// A store with two subscriptions: one is on, the other one is off.
    fn store_with_an_off_subscription() -> (SubscriptionStore, std::path::PathBuf) {
        // The name has to be unique for every call: two tests that run at the
        // same time would otherwise open the same database.
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "clashhub-node-ids-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        ));
        let store =
            SubscriptionStore::new(root.join("subscriptions.sqlite3"), root.join("subscribes"))
                .unwrap();
        let payload = SubscriptionPayload {
            name: Some("测试订阅".to_string()),
            usage: SubscriptionUsage {
                upload: 0,
                download: 0,
                total: 0,
                expire: None,
            },
            profile_text: "proxies:\n  - name: 示例节点\n    type: socks5\n    server: 127.0.0.1\n    port: 1080\n".to_string(),
            skipped: 0,
        };
        store.add("https://example.com", "ua", &payload).unwrap();
        // A second subscription, which is off ✓.
        store.add("https://example.org", "ua", &payload).unwrap();
        let subscriptions = store.list().unwrap();
        let off = subscriptions
            .iter()
            .find(|subscription| subscription.id != subscriptions[0].id)
            .unwrap();
        store
            .update_settings(
                &off.id,
                SubscriptionSettingsPatch {
                    enabled: Some(false),
                    ..SubscriptionSettingsPatch::default()
                },
            )
            .unwrap();
        (store, root)
    }

    #[test]
    fn the_nodes_of_a_subscription_that_is_off_are_not_the_nodes_the_core_knows() {
        let (store, root) = store_with_an_off_subscription();
        let subscriptions = store.list().unwrap();
        let on = subscriptions
            .iter()
            .find(|subscription| subscription.enabled)
            .unwrap();
        let off = subscriptions
            .iter()
            .find(|subscription| !subscription.enabled)
            .unwrap();
        let ids = node_ids_the_core_knows(&store).unwrap();
        // The nodes of the subscription that is on are there ✓.
        assert!(ids.contains(&format!("{}/示例节点", on.id)), "{ids:?}");
        // The nodes of the subscription that is off are not ✓: the core does
        // not get them ✓.
        assert!(!ids.contains(&format!("{}/示例节点", off.id)), "{ids:?}");
        let _ = std::fs::remove_dir_all(root);
    }
}

#[cfg(test)]
mod node_source_tests {
    use super::{node_source_from_core, CoreProvider, DelayError};
    use crate::features::subscription_manager::nodes::{NodeEntry, NodeSource};

    fn subscription_nodes() -> Vec<NodeEntry> {
        vec![NodeEntry {
            id: "sub/a".to_string(),
            subscription: "s".to_string(),
            node: "a".to_string(),
            runtime_name: "a".to_string(),
            kind: "ss".to_string(),
            server: "node.example.com".to_string(),
            port: Some(443),
        }]
    }

    fn provider(name: &str, proxies: &[(&str, &str)]) -> CoreProvider {
        CoreProvider {
            name: name.to_string(),
            proxies: proxies
                .iter()
                .map(
                    |(name, kind)| crate::features::mihomo_controller::ProviderProxy {
                        name: name.to_string(),
                        kind: kind.to_string(),
                        delay: Some(70),
                        alive: true,
                        udp: false,
                        xudp: false,
                    },
                )
                .collect(),
        }
    }

    #[test]
    fn stopped_core_maps_to_not_running_not_to_subscription_nodes() {
        let (source, problems) =
            node_source_from_core(&subscription_nodes(), Err(DelayError::CoreNotRunning));
        assert_eq!(
            source,
            NodeSource::NotRunning {
                nodes: subscription_nodes()
            }
        );
        assert!(problems.is_empty());
    }

    #[test]
    fn rejected_secret_maps_to_failed_with_the_reason() {
        let (source, _) =
            node_source_from_core(&subscription_nodes(), Err(DelayError::Unauthorized));
        match source {
            NodeSource::Failed(reason) => assert!(reason.contains("密钥"), "{reason}"),
            other => panic!("expected Failed, got {other:?}"),
        }
    }

    #[test]
    fn answer_maps_to_ready_with_only_matched_nodes() {
        let providers = vec![provider("s", &[("a", "Shadowsocks")])];
        let (source, problems) = node_source_from_core(&subscription_nodes(), Ok(providers));
        assert!(problems.is_empty());
        match source {
            NodeSource::Ready { nodes, missing } => {
                assert_eq!(missing, 0);
                assert_eq!(nodes.len(), 1);
                assert_eq!(nodes[0].kind, "Shadowsocks");
            }
            other => panic!("expected Ready, got {other:?}"),
        }
    }

    #[test]
    fn a_provider_the_core_does_not_have_is_reported() {
        let providers = vec![provider("other", &[])];
        let (source, problems) = node_source_from_core(&subscription_nodes(), Ok(providers));
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("重启内核"), "{:?}", problems);
        match source {
            NodeSource::Ready { missing, .. } => assert_eq!(missing, 1),
            other => panic!("expected Ready, got {other:?}"),
        }
    }
}

#[cfg(test)]
mod window_readers_tests {
    use gpui_kit::TestAppContext;

    use super::stop_window_readers;
    use crate::features::core_logs::{CoreLogLine, CoreLogReader};
    use crate::features::core_stats::connections::Connection;
    use crate::features::core_stats::ConnectionsReader;

    /// Closing the window drops the lines and the connections the readers
    /// hold, and keeps the pause the user chose ✓.
    #[gpui_kit::test]
    fn closing_the_window_drops_what_the_readers_hold(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            let log = cx.default_global::<CoreLogReader>();
            log.state.push(CoreLogLine {
                time: None,
                level: "info".to_string(),
                message: "a line".to_string(),
            });
            log.state.paused = true;
            let connections = cx.default_global::<ConnectionsReader>();
            connections.state.connections.push(Connection::default());

            stop_window_readers(cx);

            let log = cx.default_global::<CoreLogReader>();
            assert!(log.state.lines.is_empty(), "the lines are gone");
            assert!(log.state.paused, "the pause stays");
            assert!(log.task.is_none(), "the task that read the log is gone");
            let connections = cx.default_global::<ConnectionsReader>();
            assert!(
                connections.state.connections.is_empty(),
                "the connections are gone"
            );
            assert!(
                connections.task.is_none(),
                "the task that read them is gone"
            );
        });
    }
}

#[cfg(test)]
mod window_caches_tests {
    use gpui_kit::TestAppContext;

    use super::forget_window_caches;
    use crate::features::exit_check::{ExitCheckState, Probe, Status};
    use crate::features::icons::IconSet;
    use crate::features::unlock_check::{
        Category, How, Status as UnlockStatus, UnlockCheckState, Verdict,
    };

    /// Closing the window forgets what only the window shows, and keeps what
    /// the panel and the floating window read.
    #[gpui_kit::test]
    fn closing_the_window_forgets_what_only_the_window_shows(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            // What the pages drew.
            crate::features::flags::flag("HK", cx);
            let picture = std::env::temp_dir().join(format!(
                "clashhub-window-caches-{}.svg",
                std::process::id()
            ));
            std::fs::write(
                &picture,
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"8\" height=\"8\"><rect width=\"8\" height=\"8\"/></svg>",
            )
            .expect("the picture is written");
            crate::features::icons::drawn_svg("window-caches", &picture, 16., cx);
            cx.set_global(IconSet::bundled());
            let _ = std::fs::remove_file(&picture);

            // What the two checks answered.
            let exit = cx.default_global::<ExitCheckState>();
            exit.running = true;
            exit.pending = vec!["a".to_string()];
            exit.report.put(Probe {
                name: "a".to_string(),
                category: "c".to_string(),
                status: Status::Ok,
                ip: Some("203.0.113.7".to_string()),
                loc: None,
                colo: None,
                reason: None,
                handshake: None,
            });
            let unlock = cx.default_global::<UnlockCheckState>();
            unlock.running = true;
            unlock.pending = vec!["netflix".to_string()];
            unlock.verdicts.push(Verdict {
                id: "netflix".to_string(),
                name: "Netflix".to_string(),
                category: Category::Video,
                status: UnlockStatus::Ok,
                cc: Some("HK".to_string()),
                how: How::Api,
                handshake: None,
                reason: None,
            });

            forget_window_caches(cx);

            assert_eq!(
                crate::features::flags::drawn_count(cx),
                0,
                "the flags are forgotten"
            );
            assert_eq!(
                crate::features::icons::drawn_count(cx),
                0,
                "the pictures of the icons are forgotten"
            );
            assert!(
                cx.global::<IconSet>().icons.is_empty(),
                "the icon set is forgotten"
            );
            let exit = cx.default_global::<ExitCheckState>();
            assert!(exit.report.probes.is_empty(), "the answers are forgotten");
            assert!(exit.running, "a check that is running keeps going");
            assert_eq!(exit.pending, vec!["a".to_string()]);
            let unlock = cx.default_global::<UnlockCheckState>();
            assert!(unlock.verdicts.is_empty(), "the verdicts are forgotten");
            assert!(unlock.running, "a check that is running keeps going");
        });
    }
}

#[cfg(test)]
mod policy_page_tests {
    use crate::features::node_groups::NodeGroup;
    use crate::features::policy_groups::PolicyGroup;
    use crate::features::policy_presets::GeoSettings;
    use crate::features::subscription_manager::nodes::NodeEntry;
    use crate::features::subscription_manager::store::SubscriptionStore;

    use super::read_policy_page;

    fn node(name: &str) -> NodeEntry {
        NodeEntry {
            id: format!("sub/{name}"),
            subscription: "sub".to_string(),
            node: name.to_string(),
            runtime_name: name.to_string(),
            kind: "vless".to_string(),
            server: String::new(),
            port: None,
        }
    }

    #[test]
    fn the_policy_page_is_read_from_the_stores() {
        let directory =
            std::env::temp_dir().join(format!("clashhub-policy-page-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("the folder is made");
        let store = SubscriptionStore::new(
            directory.join("subscriptions.sqlite3"),
            directory.join("subscribes"),
        )
        .expect("the store opens");

        let mut group = NodeGroup::new("香港".to_string());
        group.nodes = vec!["香港 01".to_string()];
        crate::features::node_groups::store::save(&store, &group).expect("the group is saved");
        let policy = PolicyGroup::new("国外".to_string());
        crate::features::policy_groups::store::save(&store, &policy).expect("the group is saved");

        let nodes = vec![node("香港 01"), node("日本 01")];
        let data = read_policy_page(&store, &nodes, GeoSettings::default(), None);

        let groups = data.node_groups.expect("the exit groups are read");
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].name, "香港");
        // The nodes of every group are worked out with the nodes that are
        // there, so the page does not have to match them again.
        assert_eq!(
            data.members.get(&group.id).map(Vec::as_slice),
            Some(["香港 01".to_string()].as_slice())
        );
        assert_eq!(
            data.policy_groups
                .expect("the policy groups are read")
                .len(),
            1
        );
        assert!(data.rules.expect("the rules are read").is_empty());
        // The configuration that comes with the program is always the first.
        assert_eq!(data.presets.len(), 1);
        assert!(data.presets[0].built_in);
        assert_eq!(data.errors, Vec::<String>::new());

        let _ = std::fs::remove_dir_all(&directory);
    }
}

#[cfg(test)]
mod service_start_result_tests {
    use super::service_start_result;
    use crate::features::core_manager::process::CoreRunState;

    #[test]
    fn a_started_core_is_reported_by_its_pid() {
        let result = service_start_result(Ok(()), || CoreRunState::Running { pid: 42 });
        assert_eq!(result, Ok(42));
    }

    #[test]
    fn a_start_that_left_no_core_running_is_an_error() {
        let result = service_start_result(Ok(()), || CoreRunState::Stopped);
        assert!(matches!(result, Err(message) if message.contains("可它不在跑")));
    }

    #[test]
    fn a_core_that_is_already_running_counts_as_started() {
        let result = service_start_result(
            Err("内核服务没有做这件事：错".to_string()),
            || CoreRunState::Running { pid: 7 },
        );
        assert_eq!(result, Ok(7));
    }

    #[test]
    fn a_failed_start_without_a_running_core_keeps_the_reason() {
        let result = service_start_result(Err("连不上内核服务".to_string()), || {
            CoreRunState::Stopped
        });
        assert!(matches!(result, Err(message) if message.contains("连不上内核服务")));
    }
}
