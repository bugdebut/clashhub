//! The time it takes to open the connection to a site.
//!
//! The checks ask the sites how long they take ✓, but the answer of a site
//! says more about the site than about the route ✓. The delay of a route is
//! the time the connection needs ✓: the proxy opens the tunnel ✓ and the
//! handshake with the site is done ✓.
//!
//! This is the way other clients measure their delay ✓ (clash-verge does the
//! same ✓, in `src-tauri/src/feat/clash.rs` ✓), so the numbers here and there
//! mean the same thing ✓.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore};
use rustls_native_certs::load_native_certs;

/// How long the connection may take.
pub const TIMEOUT: Duration = Duration::from_secs(5);

/// The time it takes to open the connection to the address.
///
/// The address is written as `https://www.example.com/path` ✓. A https
/// address is asked with a TLS handshake ✓ (the whole handshake ✓, so the
/// answer of the site is not in it ✓); a http address is asked with a HEAD
/// request ✓.
///
/// The proxy is the address of the proxy port of the core ✓
/// (`http://127.0.0.1:7890` ✓); without one the address is asked directly ✓.
pub fn connection_time(proxy: Option<&str>, url: &str) -> Option<Duration> {
    let address = Address::parse(url)?;
    let started = Instant::now();
    let mut stream = open(proxy, &address)?;
    if address.https {
        handshake(&mut stream, &address.host)?;
    } else {
        head(&mut stream, &address.host)?;
    }
    Some(started.elapsed())
}

/// The parts of an address.
struct Address {
    /// Whether the address speaks TLS.
    https: bool,
    /// The name of the host.
    host: String,
    /// The port of the host.
    port: u16,
}

impl Address {
    /// Reads an address.
    ///
    /// The address is written as `https://www.example.com/path` ✓; the port
    /// is the one of the scheme when it is not written ✓.
    fn parse(url: &str) -> Option<Self> {
        let (scheme, rest) = url.split_once("://")?;
        let rest = rest.split(['/', '?', '#']).next()?;
        // The host may be in brackets, when it is an IPv6 address ✓.
        let (host, port) = match rest.strip_prefix('[') {
            Some(rest) => {
                let (host, port) = rest.split_once(']')?;
                (
                    host.to_string(),
                    port.strip_prefix(':').and_then(|p| p.parse().ok()),
                )
            }
            None => match rest.rsplit_once(':') {
                Some((host, port)) => (host.to_string(), port.parse().ok()),
                None => (rest.to_string(), None),
            },
        };
        if host.is_empty() {
            return None;
        }
        let https = scheme.eq_ignore_ascii_case("https");
        Some(Self {
            https,
            host,
            port: port.unwrap_or(if https { 443 } else { 80 }),
        })
    }
}

/// Opens the tunnel to the address.
///
/// The proxy answers the tunnel at once ✓, so the time of the tunnel itself
/// is not the round trip ✓; what the target needs to answer the handshake is
/// ✓.
fn open(proxy: Option<&str>, address: &Address) -> Option<TcpStream> {
    let stream = match proxy {
        Some(proxy) => {
            let (host, port) = split_proxy(proxy)?;
            let target = resolve(&host, port)?;
            let mut stream = TcpStream::connect_timeout(&target, TIMEOUT).ok()?;
            let request = format!(
                "CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n\r\n",
                host = address.host,
                port = address.port,
            );
            stream.write_all(request.as_bytes()).ok()?;
            let answer = read_head(&mut stream)?;
            if !answer.starts_with("HTTP/1.1 200") && !answer.starts_with("HTTP/1.0 200") {
                // The proxy did not open the tunnel ✓.
                return None;
            }
            stream
        }
        None => {
            let target = resolve(&address.host, address.port)?;
            TcpStream::connect_timeout(&target, TIMEOUT).ok()?
        }
    };
    stream.set_read_timeout(Some(TIMEOUT)).ok()?;
    stream.set_write_timeout(Some(TIMEOUT)).ok()?;
    Some(stream)
}

/// Does the TLS handshake with the host.
///
/// The whole handshake is done ✓, so the time of the certificate and the time
/// the host needs to sign it are in it ✓ — that is the delay of the route ✓.
fn handshake(stream: &mut TcpStream, host: &str) -> Option<()> {
    let name = ServerName::try_from(host).ok()?.to_owned();
    let mut connection = ClientConnection::new(Arc::new(client_config()), name).ok()?;
    while connection.is_handshaking() {
        connection.complete_io(stream).ok()?;
    }
    Some(())
}

/// Asks the host with a HEAD request and waits for the first byte.
///
/// This is what a http address is measured with ✓.
fn head(stream: &mut TcpStream, host: &str) -> Option<()> {
    let request = format!("HEAD / HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).ok()?;
    let mut byte = [0u8; 1];
    // The first byte of the answer is enough ✓.
    let read = stream.read(&mut byte).ok()?;
    if read == 0 {
        // The host did not answer ✓.
        return None;
    }
    Some(())
}

/// Reads the head of the answer of the proxy.
fn read_head(stream: &mut TcpStream) -> Option<String> {
    let mut answer = Vec::new();
    let mut byte = [0u8; 1];
    while answer.len() < 4096 {
        let read = stream.read(&mut byte).ok()?;
        if read == 0 {
            break;
        }
        answer.push(byte[0]);
        if answer.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    Some(String::from_utf8_lossy(&answer).to_string())
}

/// The host and the port of the proxy address.
///
/// The address is written as `http://127.0.0.1:7890` ✓; the scheme is of no
/// use here ✓.
fn split_proxy(proxy: &str) -> Option<(String, u16)> {
    let without_scheme = proxy
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(proxy);
    let (host, port) = without_scheme.rsplit_once(':')?;
    Some((host.trim().to_string(), port.trim().parse().ok()?))
}

/// The address of a host.
fn resolve(host: &str, port: u16) -> Option<SocketAddr> {
    (host, port).to_socket_addrs().ok()?.next()
}

/// The TLS configuration, read once.
///
/// The certificates of the system are read once ✓, so every measurement does
/// not read them again ✓.
fn client_config() -> ClientConfig {
    static CONFIG: LazyLock<ClientConfig> = LazyLock::new(|| {
        // The provider is the one reqwest uses ✓, so the two share it ✓.
        let _ = rustls::crypto::ring::default_provider().install_default();
        let mut roots = RootCertStore::empty();
        let certificates = load_native_certs();
        // The certificates that could not be read are left out ✓; the sites
        // whose certificate is not there then fail the handshake ✓.
        roots.add_parsable_certificates(certificates.certs);
        ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth()
    });
    CONFIG.clone()
}

#[cfg(test)]
mod tests {
    use super::{split_proxy, Address};

    #[test]
    fn the_proxy_address_is_split_into_host_and_port() {
        assert_eq!(
            split_proxy("http://127.0.0.1:7890"),
            Some(("127.0.0.1".to_string(), 7890))
        );
        assert_eq!(
            split_proxy("127.0.0.1:7890"),
            Some(("127.0.0.1".to_string(), 7890))
        );
        assert_eq!(split_proxy("http://127.0.0.1"), None);
    }

    #[test]
    fn an_address_is_read() {
        let address = Address::parse("https://www.example.com/cdn-cgi/trace").unwrap();
        assert!(address.https);
        assert_eq!(address.host, "www.example.com");
        assert_eq!(address.port, 443);

        let address = Address::parse("http://www.example.com").unwrap();
        assert!(!address.https);
        assert_eq!(address.port, 80);

        let address = Address::parse("https://www.example.com:8443/path").unwrap();
        assert_eq!(address.port, 8443);

        assert!(Address::parse("not an address").is_none());
    }
}
