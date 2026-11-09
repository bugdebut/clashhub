//! The traffic and the memory of the core, as its interfaces describe them.
//!
//! The core sends the rate of the traffic every second and how much memory it
//! takes. See <https://wiki.metacubex.one/api/#traffic> and
//! <https://wiki.metacubex.one/api/#memory>.

use serde::Deserialize;

/// One sample of the traffic of the core.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Traffic {
    /// How much is sent per second, in bytes.
    pub up: u64,
    /// How much is received per second, in bytes.
    pub down: u64,
    /// How much was sent since the core started, in bytes.
    pub up_total: u64,
    /// How much was received since the core started, in bytes.
    pub down_total: u64,
    /// When the sample was taken, in seconds since the epoch.
    ///
    /// The core does not say when it took the sample, so the reader notes it.
    pub time: u64,
}

/// The shape of the traffic the core sends.
#[derive(Deserialize)]
struct TrafficBody {
    #[serde(default)]
    up: u64,
    #[serde(default)]
    down: u64,
    #[serde(default, rename = "upTotal")]
    up_total: u64,
    #[serde(default, rename = "downTotal")]
    down_total: u64,
}

/// One sample of the memory of the core.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    /// How much memory the core takes, in bytes.
    pub inuse: u64,
    /// The limit the system sets, which the core always reports as zero.
    pub oslimit: u64,
    /// When the sample was taken, in seconds since the epoch.
    ///
    /// The core does not say when it took the sample, so the reader notes it.
    pub time: u64,
}

/// The shape of the memory the core sends.
#[derive(Deserialize)]
struct MemoryBody {
    #[serde(default)]
    inuse: u64,
    #[serde(default)]
    oslimit: u64,
}

/// Reads a sample of the traffic out of what the core sent.
///
/// The time of the sample is the moment the answer was read, because the core
/// does not say when it took the sample.
pub fn parse_traffic(body: &str) -> Result<Traffic, String> {
    let parsed: TrafficBody =
        serde_json::from_str(body).map_err(|error| format!("无法解析内核的流量数据：{error}"))?;
    Ok(Traffic {
        up: parsed.up,
        down: parsed.down,
        up_total: parsed.up_total,
        down_total: parsed.down_total,
        time: now_seconds(),
    })
}

/// Reads a sample of the memory out of what the core sent.
///
/// The time of the sample is the moment the answer was read, because the core
/// does not say when it took the sample.
pub fn parse_memory(body: &str) -> Result<Memory, String> {
    let parsed: MemoryBody =
        serde_json::from_str(body).map_err(|error| format!("无法解析内核的内存数据：{error}"))?;
    Ok(Memory {
        inuse: parsed.inuse,
        oslimit: parsed.oslimit,
        time: now_seconds(),
    })
}

/// The current time in seconds since the epoch.
fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{parse_memory, parse_traffic};

    #[test]
    fn the_traffic_is_read_with_its_rate_and_its_totals() {
        let traffic =
            parse_traffic(r#"{"up":100,"down":200,"upTotal":3000,"downTotal":4000}"#).unwrap();
        assert_eq!(traffic.up, 100);
        assert_eq!(traffic.down, 200);
        assert_eq!(traffic.up_total, 3000);
        assert_eq!(traffic.down_total, 4000);
    }

    #[test]
    fn the_memory_is_read_with_its_use() {
        let memory = parse_memory(r#"{"inuse":42221568,"oslimit":0}"#).unwrap();
        assert_eq!(memory.inuse, 42221568);
        assert_eq!(memory.oslimit, 0);
    }

    #[test]
    fn a_body_without_the_fields_is_read_as_zero() {
        let traffic = parse_traffic("{}").unwrap();
        assert_eq!(traffic.up, 0);
        assert_eq!(traffic.down, 0);
        let memory = parse_memory("{}").unwrap();
        assert_eq!(memory.inuse, 0);
    }

    #[test]
    fn a_body_that_is_not_the_shape_of_the_core_is_an_error() {
        assert!(parse_traffic("not json").is_err());
        assert!(parse_memory(r#"{"inuse":"a lot"}"#).is_err());
    }
}
