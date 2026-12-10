//! Giving memory back to the system.
//!
//! The allocator of the program is mimalloc (ADR 0041). It keeps the pages a
//! freed block was in, so they are at hand for the next allocation and the
//! system is not told that they are free. That is what keeps the working set
//! steady while the program draws, but it also means that closing the main
//! window leaves what the window held in the process: the window is gone, and
//! the footprint of the program stays where it was.
//!
//! `mi_collect(true)` makes mimalloc hand the free pages back to the system.
//! It is expensive, so it is only asked for when nothing is drawn any more:
//! when the main window is closed.

use std::time::Duration;

/// How long to wait before the memory is given back.
///
/// The framework says that the window was closed before it lets the window go,
/// so what the window held is not free yet when the program is told; a moment
/// later it is.
const WAIT: Duration = Duration::from_millis(500);

/// How long to wait before the memory is given back a second time.
///
/// What the framework drew is dropped in its own time, and the readers of the
/// log and of the connections stop on a thread of their own; the second round
/// catches what the first one was too early for.
const WAIT_AGAIN: Duration = Duration::from_secs(3);

// The declaration is here and not taken from `libmimalloc-sys`: the crate
// only offers `mi_collect` behind its `extended` feature, which brings
// another crate (`cty`) along. The library itself is linked into the program
// all the same (the `mimalloc` crate builds it), so the function is there; a
// name the library does not have would not link.
unsafe extern "C" {
    /// Eagerly frees memory; with `force` it is returned to the system.
    fn mi_collect(force: bool);
}

/// Gives the free memory of the program back to the system.
pub fn give_back() {
    // SAFETY: the function belongs to the mimalloc the program is linked with.
    // It takes a plain value and gives nothing back, so there is nothing to
    // keep in step with it.
    unsafe { mi_collect(true) }
}

/// Gives the free memory back a moment after it is asked for.
///
/// The wait happens on a thread of its own, so the program does not stop while
/// the memory is given back.
pub fn give_back_later() {
    std::thread::spawn(|| {
        std::thread::sleep(WAIT);
        give_back();
        std::thread::sleep(WAIT_AGAIN);
        give_back();
    });
}

#[cfg(test)]
mod tests {
    /// The memory is given back without the program falling over: the function
    /// is there, and it takes the same argument the library declares.
    #[test]
    fn the_free_memory_can_be_given_back() {
        super::give_back();
    }
}
