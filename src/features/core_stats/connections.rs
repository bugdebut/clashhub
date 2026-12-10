//! One connection of the core, as `GET /connections` describes it.
//!
//! The core sends a snapshot of all its active connections; every entry is a
//! `TrackerInfo` with the metadata of the connection in it. See
//! <https://wiki.metacubex.one/api/#connections>.

use serde::Deserialize;

/// One active connection of the core.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Connection {
    /// The id the core knows the connection by.
    pub id: String,
    /// The network the connection runs on: `tcp` or `udp`.
    pub network: String,
    /// The kind of the connection, e.g. `HTTP` or `Vmess`.
    pub kind: String,
    /// Where the connection comes from.
    pub source: String,
    /// Where the connection goes to.
    pub destination: String,
    /// The name the connection was made for, when there is one.
    pub host: String,
    /// The program that opened the connection, when the core found out.
    pub process: String,
    /// The chain of proxies the connection went through.
    pub chains: Vec<String>,
    /// The rule that matched the connection.
    pub rule: String,
    /// What the rule matched.
    pub rule_payload: String,
    /// How much was sent over the connection.
    pub upload: u64,
    /// How much was received over the connection.
    pub download: u64,
    /// When the connection was made, as the core writes it.
    pub start: String,
}

/// The shape of one connection in the snapshot of the core.
#[derive(Deserialize)]
struct ConnectionBody {
    #[serde(default)]
    id: String,
    #[serde(default)]
    metadata: MetadataBody,
    #[serde(default)]
    upload: u64,
    #[serde(default)]
    download: u64,
    #[serde(default)]
    start: String,
    #[serde(default)]
    chains: Vec<String>,
    #[serde(default)]
    rule: String,
    #[serde(default, rename = "rulePayload")]
    rule_payload: String,
}

/// The shape of the metadata of a connection.
///
/// The core writes the names of the fields the way it writes them in its
/// source: `sourceIP` and not `source_ip`, so every field that is not a plain
/// word is renamed.
#[derive(Default, Deserialize)]
struct MetadataBody {
    #[serde(default)]
    network: String,
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default, rename = "sourceIP")]
    source_ip: String,
    #[serde(default, rename = "sourcePort")]
    source_port: String,
    #[serde(default, rename = "destinationIP")]
    destination_ip: String,
    #[serde(default, rename = "destinationPort")]
    destination_port: String,
    #[serde(default)]
    host: String,
    #[serde(default)]
    process: String,
}

impl ConnectionBody {
    /// Reads the connection the core describes.
    fn into_connection(self) -> Connection {
        let source = join_address(&self.metadata.source_ip, &self.metadata.source_port);
        let destination = join_address(
            &self.metadata.destination_ip,
            &self.metadata.destination_port,
        );
        Connection {
            id: self.id,
            network: self.metadata.network,
            kind: self.metadata.kind,
            source,
            destination,
            host: self.metadata.host,
            process: self.metadata.process,
            chains: self.chains,
            rule: self.rule,
            rule_payload: self.rule_payload,
            upload: self.upload,
            download: self.download,
            start: self.start,
        }
    }
}

/// The shape of the snapshot the core sends.
#[derive(Deserialize)]
struct SnapshotBody {
    #[serde(default)]
    connections: Option<Vec<ConnectionBody>>,
    #[serde(default, rename = "downloadTotal")]
    download_total: u64,
    #[serde(default, rename = "uploadTotal")]
    upload_total: u64,
    #[serde(default)]
    memory: u64,
}

/// A snapshot of the connections of the core.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// The active connections.
    pub connections: Vec<Connection>,
    /// How much was downloaded since the core started.
    pub download_total: u64,
    /// How much was uploaded since the core started.
    pub upload_total: u64,
    /// How much memory the core takes.
    pub memory: u64,
}

/// Puts an address and a port together, as `1.2.3.4:80`.
///
/// The core writes the ports as strings, so they are already what a port
/// should look like; an address without a port is left as it is.
fn join_address(address: &str, port: &str) -> String {
    if address.is_empty() {
        return String::new();
    }
    if port.is_empty() {
        return address.to_string();
    }
    format!("{address}:{port}")
}

/// Reads a snapshot of the connections out of what the core sent.
///
/// A body that is not the documented shape is an error, never an empty list:
/// an empty list would say the core has no connections, which is a different
/// thing from not understanding the answer.
pub fn parse_snapshot(body: &str) -> Result<Snapshot, String> {
    let parsed: SnapshotBody =
        serde_json::from_str(body).map_err(|error| format!("无法解析内核的连接数据：{error}"))?;
    Ok(Snapshot {
        connections: parsed
            .connections
            .unwrap_or_default()
            .into_iter()
            .map(ConnectionBody::into_connection)
            .collect(),
        download_total: parsed.download_total,
        upload_total: parsed.upload_total,
        memory: parsed.memory,
    })
}

#[cfg(test)]
mod tests {
    use super::{parse_snapshot, Snapshot};

    const BODY: &str = r#"{
        "downloadTotal": 100,
        "uploadTotal": 50,
        "memory": 4096,
        "connections": [{
            "id": "abc",
            "metadata": {
                "network": "tcp",
                "type": "HTTP",
                "sourceIP": "10.0.0.2",
                "sourcePort": "54321",
                "destinationIP": "93.184.216.34",
                "destinationPort": "443",
                "host": "example.com",
                "process": "curl"
            },
            "upload": 12,
            "download": 34,
            "start": "2026-11-10T09:30:00Z",
            "chains": ["DIRECT", "Proxy"],
            "rule": "DOMAIN-SUFFIX",
            "rulePayload": "example.com"
        }]
    }"#;

    #[test]
    fn a_connection_is_read_with_its_metadata() {
        let snapshot = parse_snapshot(BODY).unwrap();
        assert_eq!(snapshot.connections.len(), 1);
        let connection = &snapshot.connections[0];
        assert_eq!(connection.id, "abc");
        assert_eq!(connection.network, "tcp");
        assert_eq!(connection.kind, "HTTP");
        assert_eq!(connection.source, "10.0.0.2:54321");
        assert_eq!(connection.destination, "93.184.216.34:443");
        assert_eq!(connection.host, "example.com");
        assert_eq!(connection.process, "curl");
        assert_eq!(connection.chains, vec!["DIRECT", "Proxy"]);
        assert_eq!(connection.rule, "DOMAIN-SUFFIX");
        assert_eq!(connection.rule_payload, "example.com");
        assert_eq!(connection.upload, 12);
        assert_eq!(connection.download, 34);
        assert_eq!(connection.start, "2026-11-10T09:30:00Z");
    }

    #[test]
    fn the_totals_of_the_snapshot_are_read() {
        let snapshot = parse_snapshot(BODY).unwrap();
        assert_eq!(snapshot.download_total, 100);
        assert_eq!(snapshot.upload_total, 50);
        assert_eq!(snapshot.memory, 4096);
    }

    #[test]
    fn a_core_without_connections_has_an_empty_list() {
        // The core writes `null` when it has no connections at all.
        let snapshot =
            parse_snapshot(r#"{"downloadTotal":0,"uploadTotal":0,"connections":null,"memory":0}"#)
                .unwrap();
        assert!(snapshot.connections.is_empty());
    }

    #[test]
    fn a_connection_without_metadata_is_still_read() {
        let snapshot =
            parse_snapshot(r#"{"connections":[{"id":"x","upload":1,"download":2}]}"#).unwrap();
        assert_eq!(snapshot.connections.len(), 1);
        assert_eq!(snapshot.connections[0].source, "");
        assert_eq!(snapshot.connections[0].upload, 1);
    }

    #[test]
    fn a_body_that_is_not_the_shape_of_the_core_is_an_error() {
        assert!(parse_snapshot("not json").is_err());
        assert!(parse_snapshot(r#"{"connections":"nope"}"#).is_err());
    }

    /// A body as the core writes it, taken from a running core.
    ///
    /// The names of the fields are the ones of the source of the core, so
    /// `sourceIP` and not `source_ip`; a parser that expects the other spelling
    /// reads a connection without an address.
    #[test]
    fn a_body_of_a_running_core_is_read() {
        let body = r#"{
            "downloadTotal": 24210,
            "uploadTotal": 5453,
            "memory": 42221568,
            "connections": [{
                "id": "5551c374-58a8-441a-96b9-3c33a2ed3fe8",
                "metadata": {
                    "network": "tcp",
                    "type": "HTTPS",
                    "sourceIP": "127.0.0.1",
                    "sourcePort": "51172",
                    "destinationIP": "198.18.0.9",
                    "destinationPort": "443",
                    "host": "www.gstatic.com",
                    "process": ""
                },
                "upload": 325,
                "download": 0,
                "start": "2026-11-10T04:53:05.471529+08:00",
                "chains": ["DIRECT"],
                "rule": "",
                "rulePayload": ""
            }]
        }"#;
        let snapshot = parse_snapshot(body).unwrap();
        assert_eq!(snapshot.download_total, 24210);
        assert_eq!(snapshot.upload_total, 5453);
        assert_eq!(snapshot.memory, 42221568);
        let connection = &snapshot.connections[0];
        assert_eq!(connection.source, "127.0.0.1:51172");
        assert_eq!(connection.destination, "198.18.0.9:443");
        assert_eq!(connection.host, "www.gstatic.com");
        assert_eq!(connection.network, "tcp");
        assert_eq!(connection.kind, "HTTPS");
        assert_eq!(connection.chains, vec!["DIRECT"]);
        assert_eq!(connection.upload, 325);
        assert_eq!(connection.start, "2026-11-10T04:53:05.471529+08:00");
    }

    #[test]
    fn the_snapshot_is_empty_by_default() {
        assert_eq!(
            Snapshot::default(),
            Snapshot {
                connections: Vec::new(),
                download_total: 0,
                upload_total: 0,
                memory: 0,
            }
        );
    }
}
