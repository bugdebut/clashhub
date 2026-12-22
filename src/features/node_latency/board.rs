//! The delays every view of the program shares.
//!
//! The panel runs in the host process and the main window in a process of its
//! own, so each process holds a copy of the board. A result measured in one
//! process is published to the board there and handed to the other process
//! over the pipe between them (`window_ipc`). Every record carries the moment
//! it was measured, so an older copy that arrives late never overwrites a
//! newer result.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::Latency;

/// One measured delay, as the board and the pipe carry it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// The name the core knows the node or group member by.
    pub name: String,
    /// Round trip in milliseconds; `None` when the last test failed.
    pub rtt_ms: Option<u64>,
    /// Why the last test failed; empty when it succeeded.
    #[serde(default)]
    pub reason: String,
    /// Which test measured it.
    #[serde(default)]
    pub via: String,
    /// Milliseconds since the UNIX epoch when it was measured.
    pub at_ms: u64,
}

impl Record {
    /// A node that answered in `rtt_ms` milliseconds, measured now.
    pub fn measured(name: impl Into<String>, rtt_ms: u64, via: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            rtt_ms: Some(rtt_ms),
            reason: String::new(),
            via: via.into(),
            at_ms: now_ms(),
        }
    }

    /// A node that was tested and could not be reached, measured now.
    pub fn failed(name: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            rtt_ms: None,
            reason: reason.into(),
            via: String::new(),
            at_ms: now_ms(),
        }
    }

    /// The same result in the shape the pages show.
    pub fn latency(&self) -> Latency {
        match self.rtt_ms {
            Some(ms) => Latency::Measured {
                rtt: Duration::from_millis(ms),
                via: self.via.clone(),
            },
            None => Latency::Failed(self.reason.clone()),
        }
    }
}

/// The current time in milliseconds since the UNIX epoch.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or_default()
}

/// The records for a list of test results; pending entries are left out.
pub fn from_results(results: &[(String, Latency)]) -> Vec<Record> {
    results
        .iter()
        .filter_map(|(name, latency)| match latency {
            Latency::Measured { rtt, via } => Some(Record::measured(
                name.clone(),
                rtt.as_millis() as u64,
                via.clone(),
            )),
            Latency::Failed(reason) => Some(Record::failed(name.clone(), reason.clone())),
            Latency::Pending => None,
        })
        .collect()
}

/// The delays both processes share.
static BOARD: OnceLock<Mutex<HashMap<String, Record>>> = OnceLock::new();

/// The map behind the board.
fn entries() -> &'static Mutex<HashMap<String, Record>> {
    BOARD.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Every record of the board, ordered by name.
pub fn snapshot() -> Vec<Record> {
    let map = entries().lock().unwrap_or_else(|error| error.into_inner());
    let mut records: Vec<Record> = map.values().cloned().collect();
    records.sort_by(|left, right| left.name.cmp(&right.name));
    records
}

/// The record of one node, when it was measured.
#[cfg(test)]
pub fn get(name: &str) -> Option<Record> {
    let map = entries().lock().unwrap_or_else(|error| error.into_inner());
    map.get(name).cloned()
}

/// Keeps the results measured in this process, and hands them back so they can
/// be sent to the other process.
///
/// A result measured here is always the newest one, so it replaces whatever
/// the board held for that name.
pub fn publish(records: Vec<Record>) -> Vec<Record> {
    if records.is_empty() {
        return records;
    }
    let mut map = entries().lock().unwrap_or_else(|error| error.into_inner());
    for record in &records {
        map.insert(record.name.clone(), record.clone());
    }
    records
}

/// Keeps the results that arrived from the other process.
///
/// A record is taken only when the board has nothing for that name or holds an
/// older result (`at_ms` is later). Returns the records that were taken; the
/// caller does not send them back, so the two processes never send a result
/// back and forth.
pub fn merge(records: Vec<Record>) -> Vec<Record> {
    let mut accepted = Vec::new();
    let mut map = entries().lock().unwrap_or_else(|error| error.into_inner());
    for record in records {
        let newer = match map.get(&record.name) {
            Some(existing) => record.at_ms > existing.at_ms,
            None => true,
        };
        if newer {
            map.insert(record.name.clone(), record.clone());
            accepted.push(record);
        }
    }
    accepted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, rtt_ms: Option<u64>, at_ms: u64) -> Record {
        Record {
            name: name.to_string(),
            rtt_ms,
            reason: if rtt_ms.is_none() {
                "超时".to_string()
            } else {
                String::new()
            },
            via: "test".to_string(),
            at_ms,
        }
    }

    #[test]
    fn a_record_becomes_the_latency_the_pages_show() {
        let measured = named("board-node-a", Some(88), 10);
        assert_eq!(
            measured.latency(),
            Latency::Measured {
                rtt: Duration::from_millis(88),
                via: "test".to_string(),
            }
        );
        let failed = named("board-node-b", None, 10);
        assert_eq!(failed.latency(), Latency::Failed("超时".to_string()));
    }

    #[test]
    fn the_results_of_a_test_become_records_and_pending_is_left_out() {
        let results = vec![
            (
                "board-result-a".to_string(),
                Latency::Measured {
                    rtt: Duration::from_millis(120),
                    via: "经 mihomo 测速".to_string(),
                },
            ),
            (
                "board-result-b".to_string(),
                Latency::Failed("节点不可达".to_string()),
            ),
            ("board-result-c".to_string(), Latency::Pending),
        ];
        let records = from_results(&results);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].name, "board-result-a");
        assert_eq!(records[0].rtt_ms, Some(120));
        assert_eq!(records[0].via, "经 mihomo 测速");
        assert_eq!(records[1].name, "board-result-b");
        assert_eq!(records[1].rtt_ms, None);
        assert_eq!(records[1].reason, "节点不可达");
        assert!(records[0].at_ms > 1_600_000_000_000);
    }

    #[test]
    fn a_newer_result_from_the_other_process_wins_over_an_older_one() {
        let name = "board-merge-node";
        publish(vec![named(name, Some(50), 200)]);
        let rejected = merge(vec![named(name, Some(90), 100)]);
        assert!(rejected.is_empty(), "an older result is not taken");
        assert_eq!(get(name).unwrap().rtt_ms, Some(50));

        let accepted = merge(vec![named(name, Some(70), 300)]);
        assert_eq!(accepted.len(), 1);
        assert_eq!(get(name).unwrap().rtt_ms, Some(70));

        // The same moment is not newer: it does not overwrite.
        let same = merge(vec![named(name, Some(10), 300)]);
        assert!(same.is_empty());
        assert_eq!(get(name).unwrap().rtt_ms, Some(70));
    }

    #[test]
    fn a_local_result_replaces_what_the_board_held() {
        let name = "board-local-node";
        publish(vec![named(name, Some(80), 500)]);
        let published = publish(vec![named(name, Some(40), 400)]);
        assert_eq!(published.len(), 1);
        assert_eq!(get(name).unwrap().rtt_ms, Some(40));
    }

    #[test]
    fn the_snapshot_is_ordered_and_holds_every_name() {
        publish(vec![
            named("board-snap-b", Some(20), 10),
            named("board-snap-a", Some(10), 10),
        ]);
        let names: Vec<String> = snapshot()
            .into_iter()
            .map(|record| record.name)
            .filter(|name| name.starts_with("board-snap-"))
            .collect();
        assert_eq!(names, vec!["board-snap-a", "board-snap-b"]);
    }
}
