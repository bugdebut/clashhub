//! A small in-process signal that the saved configuration changed.
//!
//! The settings live in a file shared by the host and the main-window
//! process. The window process is the one that saves them while it runs, so it
//! tells the host through the pipe; the host reloads the file and brings its
//! tray, floating window and guards in step.

use std::sync::{Arc, Mutex, OnceLock};

type Listener = Arc<dyn Fn() + Send + Sync>;

static LISTENER: OnceLock<Mutex<Option<Listener>>> = OnceLock::new();

/// Installs the listener that is told after a configuration is written.
///
/// The host installs none; the main-window process installs the one that sends
/// the event over its pipe.
pub fn watch(listener: impl Fn() + Send + Sync + 'static) {
    let slot = LISTENER.get_or_init(|| Mutex::new(None));
    if let Ok(mut slot) = slot.lock() {
        *slot = Some(Arc::new(listener));
    }
}

/// Tells the listener that a configuration file was written.
pub fn notify() {
    let Some(slot) = LISTENER.get() else {
        return;
    };
    let listener = slot.lock().ok().and_then(|slot| slot.clone());
    if let Some(listener) = listener {
        listener();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNT: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn the_listener_is_told_when_the_configuration_changed() {
        COUNT.store(0, Ordering::Relaxed);
        watch(|| {
            COUNT.fetch_add(1, Ordering::Relaxed);
        });
        notify();
        notify();
        assert!(COUNT.load(Ordering::Relaxed) >= 2);
    }
}
