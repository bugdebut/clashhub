//! The result of a node latency test.
//!
//! The measurement itself is done by the core: the single node test asks
//! `GET /proxies/{name}/delay` and the group test `GET /group/{name}/delay`.
//! This module holds the result the pages show and the board both processes
//! share (`board`).

pub mod board;

use std::time::Duration;

/// Shown as green below this round-trip time.
pub const FAST_BELOW: Duration = Duration::from_millis(100);
/// Shown as red above this round-trip time; between the two it is orange.
pub const SLOW_ABOVE: Duration = Duration::from_millis(500);

/// Latency result of one node. Only kept in memory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Latency {
    /// Not tested yet.
    Pending,
    /// Time taken to reach the node, and which test measured it.
    Measured { rtt: Duration, via: String },
    /// The node could not be reached; the message says why.
    Failed(String),
}

/// Colour band of a measured round-trip time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    Fast,
    Medium,
    Slow,
}

/// Fast is below 100 ms, Medium is 100 to 500 ms inclusive, Slow is above 500 ms.
pub fn band(rtt: Duration) -> Band {
    if rtt < FAST_BELOW {
        Band::Fast
    } else if rtt <= SLOW_ABOVE {
        Band::Medium
    } else {
        Band::Slow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_boundaries_match_the_colour_thresholds() {
        assert_eq!(band(Duration::from_millis(99)), Band::Fast);
        assert_eq!(band(Duration::from_millis(100)), Band::Medium);
        assert_eq!(band(Duration::from_millis(500)), Band::Medium);
        assert_eq!(band(Duration::from_millis(501)), Band::Slow);
    }
}
