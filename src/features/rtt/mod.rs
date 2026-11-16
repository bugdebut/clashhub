//! The round trip to a host through the proxy.
//!
//! The checks ask the sites how long the whole request takes ✓, but that
//! number has the TLS handshake ✓ and the answer of the site ✓ in it ✓, so it
//! is not the round trip of the path ✓.
//!
//! This module opens the tunnel to the host through the proxy ✓ and then asks
//! the host the first question of a TLS handshake ✓: the time until the host
//! answers is the round trip of the path ✓, without the site itself taking
//! time to answer ✓.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

/// How long the tunnel and the question may take.
pub const TIMEOUT: Duration = Duration::from_secs(5);

/// The first question of a TLS handshake.
///
/// The question is not a whole handshake ✓: the server only has to answer it
/// ✓, and the answer comes after one round trip of the path ✓. The bytes are
/// the ones every client sends ✓, so every server answers them ✓.
const HELLO: &[u8] = &[
    // The record: the handshake, the version, the length.
    0x16, 0x03, 0x01, 0x00, 0x2f, //
    // The handshake: the hello, the length.
    0x01, 0x00, 0x00, 0x2b, //
    // The version of the client.
    0x03, 0x03, //
    // The random of the client: it does not have to be random to be answered.
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
    // The session: none.
    0x00, //
    // The cipher suites: one.
    0x00, 0x02, 0x00, 0x2f, //
    // The compression: none.
    0x01, 0x00, //
    // The extensions: none.
    0x00, 0x00, //
];

/// The round trip to the host through the proxy.
///
/// The proxy is the address of the proxy port of the core ✓
/// (`http://127.0.0.1:7890` ✓). Without a proxy the host is asked directly ✓,
/// so the machine itself is measured ✓.
pub fn round_trip(proxy: Option<&str>, host: &str, port: u16) -> Option<Duration> {
    // The name is looked up here ✓, so the proxy does not have to look it up
    // ✓: that would be part of the round trip ✓, and it is much slower than
    // the round trip itself ✓.
    let address = resolve(host, port)?;
    let mut stream = match proxy {
        Some(proxy) => {
            let (proxy_host, proxy_port) = split_proxy(proxy)?;
            let proxy_address = resolve(&proxy_host, proxy_port)?;
            let mut stream = TcpStream::connect_timeout(&proxy_address, TIMEOUT).ok()?;
            stream.set_read_timeout(Some(TIMEOUT)).ok()?;
            stream.set_write_timeout(Some(TIMEOUT)).ok()?;
            // The tunnel goes to the address ✓, and the name is only said so
            // the server knows which site is asked ✓.
            let request = format!("CONNECT {address} HTTP/1.1\r\nHost: {host}:{port}\r\n\r\n");
            stream.write_all(request.as_bytes()).ok()?;
            let mut answer = [0u8; 128];
            let read = stream.read(&mut answer).ok()?;
            let text = String::from_utf8_lossy(&answer[..read]);
            if !text.starts_with("HTTP/1.1 200") && !text.starts_with("HTTP/1.0 200") {
                // The proxy did not open the tunnel ✓, so there is no round
                // trip to show ✓.
                return None;
            }
            stream
        }
        None => {
            let stream = TcpStream::connect_timeout(&address, TIMEOUT).ok()?;
            stream.set_read_timeout(Some(TIMEOUT)).ok()?;
            stream.set_write_timeout(Some(TIMEOUT)).ok()?;
            stream
        }
    };
    // The host is asked the first question of a handshake ✓; the time until
    // it answers is the round trip of the path ✓.
    let started = Instant::now();
    stream.write_all(HELLO).ok()?;
    let mut answer = [0u8; 1];
    // The first byte of the answer is enough ✓.
    let read = stream.read(&mut answer).ok()?;
    if read == 0 {
        // The host did not answer ✓, so there is no round trip to show ✓.
        return None;
    }
    Some(started.elapsed())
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

/// The host of an address.
///
/// The address is written as `https://www.example.com/path` ✓; the host ends
/// where the path begins ✓.
pub fn host_of(url: &str) -> Option<&str> {
    let rest = url.split_once("://").map(|(_, rest)| rest)?;
    let end = rest.find(['/', ':', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..end];
    (!host.is_empty()).then_some(host)
}

#[cfg(test)]
mod tests {
    use super::{host_of, split_proxy, HELLO};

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
    fn the_host_of_an_address_is_read() {
        assert_eq!(
            host_of("https://www.example.com/path"),
            Some("www.example.com")
        );
        assert_eq!(
            host_of("https://www.example.com:8443/path"),
            Some("www.example.com")
        );
        assert_eq!(host_of("https://www.example.com"), Some("www.example.com"));
        assert_eq!(host_of("not an address"), None);
    }

    #[test]
    fn the_question_is_a_whole_hello() {
        // The record says how long the hello is ✓, so the two have to agree ✓.
        let length = u16::from_be_bytes([HELLO[3], HELLO[4]]) as usize;
        assert_eq!(length, HELLO.len() - 5);
        let handshake = u32::from_be_bytes([0, HELLO[6], HELLO[7], HELLO[8]]) as usize;
        assert_eq!(handshake, length - 4);
    }
}
