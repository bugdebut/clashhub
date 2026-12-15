//! What this process is for.
//!
//! One executable plays more than one role: the host keeps the tray, the
//! floating window, the panel and the background services; `--main-window`
//! starts the process that owns the main window; `--core-service` is the
//! elevated service that runs the core.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};

/// What this process was started as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role {
    /// The long-lived program: tray, floating window, panel, background work.
    Host,
    /// The process that owns the main window.
    MainWindow,
    /// The service that runs the core as root (macOS) or with the highest
    /// rights (Windows).
    CoreService(PathBuf),
}

impl Role {
    /// Reads the role out of the arguments after the program name.
    ///
    /// The core service wins over every other flag: it is started by launchd
    /// or the scheduled task with its data directory, and must never open a
    /// window or a tray icon.
    pub fn parse<I>(arguments: I) -> Role
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        let arguments: Vec<String> = arguments
            .into_iter()
            .map(|argument| argument.as_ref().to_string())
            .collect();
        for pair in arguments.windows(2) {
            if pair[0] == "--core-service" {
                return Role::CoreService(PathBuf::from(&pair[1]));
            }
        }
        if arguments.iter().any(|argument| argument == "--main-window") {
            return Role::MainWindow;
        }
        Role::Host
    }
}

static KIND: AtomicU8 = AtomicU8::new(0);

/// Writes the role of this process once, at the start of `main`.
pub fn set(role: &Role) {
    let kind = match role {
        Role::Host => 0,
        Role::MainWindow => 1,
        Role::CoreService(_) => 2,
    };
    KIND.store(kind, Ordering::Relaxed);
}

/// Whether this process is the one that owns the main window.
pub fn is_window_process() -> bool {
    KIND.load(Ordering::Relaxed) == 1
}

#[cfg(test)]
mod tests {
    use super::Role;
    use std::path::PathBuf;

    #[test]
    fn no_argument_is_the_host() {
        assert_eq!(Role::parse(std::iter::empty::<&str>()), Role::Host);
    }

    #[test]
    fn the_main_window_flag_starts_the_window_process() {
        assert_eq!(Role::parse(["--main-window"]), Role::MainWindow);
    }

    #[test]
    fn the_core_service_wins_over_the_window_flag() {
        assert_eq!(
            Role::parse(["--main-window", "--core-service", "/data"]),
            Role::CoreService(PathBuf::from("/data"))
        );
    }

    #[test]
    fn the_core_service_needs_its_directory() {
        assert_eq!(Role::parse(["--core-service"]), Role::Host);
    }
}
