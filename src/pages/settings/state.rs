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
#[derive(Clone, Debug, Default)]
pub struct CoreServiceState {
    /// Whether the program is installing or removing the service ✓.
    pub busy: bool,
    /// Why it could not be installed or removed ✓.
    pub error: Option<String>,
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
