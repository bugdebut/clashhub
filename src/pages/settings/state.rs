use crate::features::core_manager::{download::Release, DownloadProgress};

#[derive(Clone, Debug, Default)]
pub enum ReleaseLoadState {
    #[default]
    Idle,
    Loading,
    Loaded(Vec<Release>),
    Failed(String),
}

#[derive(Clone, Debug, Default)]
pub enum CoreUpdateState {
    #[default]
    Idle,
    Downloading {
        version: String,
        progress: DownloadProgress,
    },
    Failed {
        version: String,
        message: String,
    },
    Succeeded(String),
}

/// The state of the service that runs the core as an administrator.
///
/// The TUN interface can only be made by an administrator ✓, so a core with
/// the TUN on ✓ is started by that service ✓.
/// What the program is doing to the service right now ✓.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CoreServiceAction {
    /// Nothing is being done ✓.
    #[default]
    Idle,
    /// The service is being installed ✓ (the system asks for the password ✓).
    Installing,
    /// The service is being removed ✓.
    Uninstalling,
    /// The service is restarting the core it runs ✓.
    Restarting,
}

#[derive(Clone, Debug, Default)]
pub struct CoreServiceState {
    /// What the program is doing to the service right now ✓.
    pub action: CoreServiceAction,
    /// Why it could not be installed or removed ✓.
    pub error: Option<String>,
    /// Whether the service is installed ✓.
    ///
    /// This is read in the background ✓: asking the system takes a moment ✓
    /// (on Windows it starts `schtasks`) ✓, and the thread that draws the
    /// window must not wait for it ✓.
    pub installed: bool,
    /// Whether the service is running ✓ (also read in the background ✓).
    pub running: bool,
}

impl CoreServiceState {
    /// Whether the program is installing or removing the service ✓.
    pub fn is_busy(&self) -> bool {
        self.action != CoreServiceAction::Idle
    }
}

#[derive(Clone, Debug, Default)]
pub struct SettingsState {
    pub current_version: String,
    pub release_modal_open: bool,
    pub releases: ReleaseLoadState,
    pub release_open: Option<usize>,
    pub core_update: CoreUpdateState,
    pub update_available: Option<String>,
    /// Why the runtime configuration could not be reloaded.
    pub runtime_config_error: Option<String>,
}

impl SettingsState {
    pub fn is_downloading(&self) -> bool {
        matches!(self.core_update, CoreUpdateState::Downloading { .. })
    }
}
