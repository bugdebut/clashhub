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
//! The system allocator has zones of its own as well — the text system, the
//! windows of the framework — which mimalloc knows nothing about;
//! `malloc_zone_pressure_relief` asks those of macOS to give back every page
//! they can spare. Both are expensive, so they are only asked for when nothing
//! is drawn any more: when the main window is closed.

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

// The system allocator of macOS has zones of its own, and this asks all of
// them at once to give back what they can spare: a null zone means every
// zone, and a goal of zero as much as they can.
#[cfg(target_os = "macos")]
unsafe extern "C" {
    /// Asks the malloc zones of the system to give back their free pages and
    /// returns how many bytes they gave back.
    fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
}

/// Gives the free memory of the program back to the system.
pub fn give_back() {
    // SAFETY: the functions belong to the allocators the program uses: the
    // mimalloc it is linked with and, on macOS, the C library of the system.
    // They take plain values and give nothing back that has to be kept in
    // step with them.
    unsafe {
        mi_collect(true);
        #[cfg(target_os = "macos")]
        {
            malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
        }
    }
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
