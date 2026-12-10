//! A small WebSocket client, enough to read the streams of mihomo.
//!
//! The core offers its log over `GET /logs`, its connections over
//! `GET /connections`, its traffic over `GET /traffic` and its memory over
//! `GET /memory`; with the WebSocket upgrade the same data is pushed as it
//! happens. Only the part of RFC 6455 the core uses is implemented: the
//! handshake, the unmasked text frames the server sends, the ping that has to
//! be answered, and the close frame.
//!
//! The connection runs over the same transports the rest of the program uses to
//! reach the core: the local socket when there is one, the address of the
//! controller otherwise.
//!
//! The client knows nothing about what the messages mean: each stream reads
//! them in its own way.

use std::io::{Read, Write};
use std::time::Duration;

use crate::features::mihomo_controller::{Controller, LocalEndpoint};

use super::sha1::{self, handshake_accept};

/// How long a read waits before the caller is asked whether it should stop.
///
/// The core sends nothing while it is quiet, so the read has to come back on
/// its own now and then; otherwise the thread could not be stopped. Three
/// seconds only make stopping slower, and every stream wakes the program once
/// less per second.
const READ_TIMEOUT: Duration = Duration::from_secs(3);

/// How long the handshake may take.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// The opcode of a text frame.
const OPCODE_TEXT: u8 = 0x1;
/// The opcode of a binary frame.
const OPCODE_BINARY: u8 = 0x2;
/// The opcode of a continuation frame.
const OPCODE_CONTINUATION: u8 = 0x0;
/// The opcode of a close frame.
const OPCODE_CLOSE: u8 = 0x8;
/// The opcode of a ping frame.
const OPCODE_PING: u8 = 0x9;
/// The opcode of a pong frame.
const OPCODE_PONG: u8 = 0xA;

/// What came out of the connection.
pub enum Message {
    /// A message arrived.
    Text(String),
    /// Nothing yet. The caller may check whether it should stop.
    Pending,
    /// The core closed the connection.
    Closed,
}

/// A connection to one of the stream interfaces of the core.
pub struct Socket {
    stream: Box<dyn Stream>,
    /// The nonce of the handshake, kept to check the answer of the core.
    key: String,
    /// The bytes that were read but not used yet.
    buffer: Vec<u8>,
    /// The message that is being put together, when it comes in parts.
    message: Vec<u8>,
    /// The opcode the message started with.
    message_opcode: u8,
    /// The key of the mask of the frames the client sends.
    mask: [u8; 4],
}

/// A byte stream the WebSocket can run over.
trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}

/// Opens a stream of the core.
///
/// `path` is the path and the query of the interface, e.g. `/logs`.
///
/// The local socket is the way the program talks to its own core: it needs no
/// network port, so the HTTP address of the controller is not used. The
/// network address is only for a core that was not started by the program.
pub fn connect(controller: &Controller, path: &str) -> Result<Socket, String> {
    if let Some(local) = &controller.local {
        return connect_over_local(local, controller, path);
    }
    connect_over_tcp(controller, path)
}

/// Opens the stream over the local socket of the core.
fn connect_over_local(
    endpoint: &LocalEndpoint,
    controller: &Controller,
    path: &str,
) -> Result<Socket, String> {
    match endpoint {
        #[cfg(unix)]
        LocalEndpoint::Unix(socket_path) => {
            use std::os::unix::net::UnixStream;
            let stream = UnixStream::connect(socket_path)
                .map_err(|error| format!("无法连接本地套接字：{error}"))?;
            stream
                .set_read_timeout(Some(READ_TIMEOUT))
                .map_err(|error| error.to_string())?;
            stream
                .set_write_timeout(Some(HANDSHAKE_TIMEOUT))
                .map_err(|error| error.to_string())?;
            handshake(Box::new(stream), "localhost", path, &controller.secret)
        }
        // No Unix socket on Windows ✓: the endpoint can only be a pipe there ✓.
        #[cfg(not(unix))]
        LocalEndpoint::Unix(socket_path) => {
            Err(format!("这个系统上没有 Unix 套接字：{socket_path}"))
        }
        LocalEndpoint::Pipe(pipe_path) => {
            use std::fs::OpenOptions;
            let pipe = OpenOptions::new()
                .read(true)
                .write(true)
                .open(pipe_path)
                .map_err(|error| format!("无法连接本地管道：{error}"))?;
            // A pipe cannot be read with a timeout, so the thread that reads
            // it cannot be interrupted while it waits.
            handshake(Box::new(pipe), "localhost", path, &controller.secret)
        }
    }
}

/// Opens the stream over the address of the controller.
fn connect_over_tcp(controller: &Controller, path: &str) -> Result<Socket, String> {
    let host = controller
        .base
        .host_str()
        .ok_or_else(|| "控制器地址无效".to_string())?;
    let port = controller
        .base
        .port_or_known_default()
        .ok_or_else(|| "控制器地址没有端口".to_string())?;
    let address = format!("{host}:{port}");
    let stream = std::net::TcpStream::connect(&address)
        .map_err(|error| format!("无法连接内核控制器 {address}：{error}"))?;
    stream
        .set_read_timeout(Some(READ_TIMEOUT))
        .map_err(|error| error.to_string())?;
    stream
        .set_write_timeout(Some(HANDSHAKE_TIMEOUT))
        .map_err(|error| error.to_string())?;
    let host = match controller.base.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    };
    handshake(Box::new(stream), &host, path, &controller.secret)
}

/// Sends the handshake and checks the answer.
fn handshake(
    mut stream: Box<dyn Stream>,
    host: &str,
    path: &str,
    secret: &str,
) -> Result<Socket, String> {
    use base64::Engine as _;

    let key = base64::engine::general_purpose::STANDARD.encode(nonce());
    let request = handshake_request(host, path, &key, secret);
    stream
        .write_all(request.as_bytes())
        .map_err(|error| format!("发送握手请求失败：{error}"))?;
    stream
        .flush()
        .map_err(|error| format!("发送握手请求失败：{error}"))?;

    let mut socket = Socket {
        stream,
        key: key.clone(),
        buffer: Vec::new(),
        message: Vec::new(),
        message_opcode: OPCODE_TEXT,
        mask: [0x37, 0xfa, 0x21, 0x3d],
    };
    socket.read_handshake()?;
    Ok(socket)
}

/// The handshake the client sends.
fn handshake_request(host: &str, path: &str, key: &str, secret: &str) -> String {
    format!(
        "GET {path} HTTP/1.1\r\n\
         Host: {host}\r\n\
         Upgrade: websocket\r\n\
         Connection: Upgrade\r\n\
         Sec-WebSocket-Key: {key}\r\n\
         Sec-WebSocket-Version: 13\r\n\
         {}\r\n",
        if secret.is_empty() {
            String::new()
        } else {
            format!("Authorization: Bearer {secret}\r\n")
        }
    )
}

/// The bytes of the nonce of the handshake.
fn nonce() -> [u8; 16] {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let mut seed = Vec::new();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    seed.extend_from_slice(&now.to_le_bytes());
    seed.extend_from_slice(&std::process::id().to_le_bytes());
    seed.extend_from_slice(&COUNTER.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    // The address of the block adds a little more, so two handshakes in the
    // same nanosecond do not get the same nonce.
    let block = [0u8; 32];
    seed.extend_from_slice(&(&block as *const u8 as usize).to_le_bytes());
    let digest = sha1::sha1(&seed);
    let mut key = [0u8; 16];
    key.copy_from_slice(&digest[..16]);
    key
}

impl Socket {
    /// Reads the answer of the handshake and checks it.
    fn read_handshake(&mut self) -> Result<(), String> {
        let head = loop {
            if let Some(end) = find_header_end(&self.buffer) {
                let head = String::from_utf8_lossy(&self.buffer[..end]).to_string();
                self.buffer.drain(..end + 4);
                break head;
            }
            let mut chunk = [0u8; 1024];
            match self.stream.read(&mut chunk) {
                Ok(0) => return Err("内核在握手时关闭了连接".to_string()),
                Ok(count) => self.buffer.extend_from_slice(&chunk[..count]),
                Err(error) => return Err(format!("读取握手响应失败：{error}")),
            }
        };

        let mut lines = head.lines();
        let status_line = lines.next().unwrap_or_default();
        let status = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse::<u16>().ok())
            .ok_or_else(|| "内核的握手响应格式无效".to_string())?;
        if status != 101 {
            return Err(match status {
                401 | 403 => "内核拒绝了密钥".to_string(),
                404 => "内核没有这个接口".to_string(),
                code => format!("内核的握手响应是 {code}"),
            });
        }

        let mut upgraded = false;
        let mut accept = None;
        for line in lines {
            let Some((name, value)) = line.split_once(':') else {
                continue;
            };
            let name = name.trim().to_ascii_lowercase();
            let value = value.trim();
            match name.as_str() {
                "upgrade" if value.eq_ignore_ascii_case("websocket") => upgraded = true,
                "sec-websocket-accept" => accept = Some(value.to_string()),
                _ => {}
            }
        }
        if !upgraded {
            return Err("内核没有把连接升级成 WebSocket".to_string());
        }
        // The answer has to prove that the other side understood the nonce.
        let Some(accept) = accept else {
            return Err("内核的握手响应里没有 WebSocket 校验值".to_string());
        };
        if accept != handshake_accept(&self.key) {
            return Err("内核的 WebSocket 校验值不对".to_string());
        }
        Ok(())
    }

    /// Reads the next message.
    pub fn next_message(&mut self) -> Result<Message, String> {
        loop {
            if let Some(message) = self.take_frame()? {
                return Ok(message);
            }
            let mut chunk = [0u8; 8192];
            match self.stream.read(&mut chunk) {
                Ok(0) => return Ok(Message::Closed),
                Ok(count) => self.buffer.extend_from_slice(&chunk[..count]),
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    return Ok(Message::Pending)
                }
                Err(error) => return Err(format!("读取内核数据失败：{error}")),
            }
        }
    }

    /// Takes a message out of the buffer, when there is a whole one.
    fn take_frame(&mut self) -> Result<Option<Message>, String> {
        while self.buffer.len() >= 2 {
            let first = self.buffer[0];
            let second = self.buffer[1];
            let finished = first & 0x80 != 0;
            let opcode = first & 0x0F;
            let masked = second & 0x80 != 0;
            let mut length = (second & 0x7F) as usize;
            let mut offset = 2;

            if length == 126 {
                if self.buffer.len() < 4 {
                    return Ok(None);
                }
                length = u16::from_be_bytes([self.buffer[2], self.buffer[3]]) as usize;
                offset = 4;
            } else if length == 127 {
                if self.buffer.len() < 10 {
                    return Ok(None);
                }
                let mut bytes = [0u8; 8];
                bytes.copy_from_slice(&self.buffer[2..10]);
                length = u64::from_be_bytes(bytes) as usize;
                offset = 10;
            }

            let mask_length = if masked { 4 } else { 0 };
            if self.buffer.len() < offset + mask_length + length {
                return Ok(None);
            }
            let mut payload =
                self.buffer[offset + mask_length..offset + mask_length + length].to_vec();
            if masked {
                let mask = &self.buffer[offset..offset + 4];
                for (index, byte) in payload.iter_mut().enumerate() {
                    *byte ^= mask[index % 4];
                }
            }
            self.buffer.drain(..offset + mask_length + length);

            match opcode {
                OPCODE_TEXT | OPCODE_BINARY => {
                    if finished {
                        return Ok(Some(Message::Text(
                            String::from_utf8_lossy(&payload).to_string(),
                        )));
                    }
                    // The message comes in parts; the rest follows in
                    // continuation frames.
                    self.message = payload;
                    self.message_opcode = opcode;
                }
                OPCODE_CONTINUATION => {
                    self.message.extend_from_slice(&payload);
                    if finished {
                        let message = String::from_utf8_lossy(&self.message).to_string();
                        self.message.clear();
                        return Ok(Some(Message::Text(message)));
                    }
                }
                OPCODE_PING => {
                    self.write_frame(OPCODE_PONG, &payload)?;
                }
                OPCODE_PONG => {}
                OPCODE_CLOSE => return Ok(Some(Message::Closed)),
                _ => {}
            }
        }
        Ok(None)
    }

    /// Sends a frame to the core.
    fn write_frame(&mut self, opcode: u8, payload: &[u8]) -> Result<(), String> {
        let mut frame = Vec::new();
        frame.push(0x80 | opcode);
        let length = payload.len();
        if length < 126 {
            frame.push(0x80 | length as u8);
        } else if length <= u16::MAX as usize {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(length as u16).to_be_bytes());
        } else {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(length as u64).to_be_bytes());
        }
        frame.extend_from_slice(&self.mask);
        frame.extend(
            payload
                .iter()
                .enumerate()
                .map(|(index, byte)| byte ^ self.mask[index % 4]),
        );
        self.stream
            .write_all(&frame)
            .map_err(|error| format!("发送 WebSocket 帧失败：{error}"))?;
        self.stream
            .flush()
            .map_err(|error| format!("发送 WebSocket 帧失败：{error}"))
    }
}

/// Finds where the head of a response ends.
fn find_header_end(buffer: &[u8]) -> Option<usize> {
    buffer.windows(4).position(|window| window == b"\r\n\r\n")
}

#[cfg(test)]
mod tests {
    use super::{find_header_end, handshake_request};

    #[test]
    fn the_head_ends_at_the_empty_line() {
        // The head is everything before the empty line.
        assert_eq!(find_header_end(b"HTTP/1.1 101\r\n\r\nbody"), Some(12));
        assert_eq!(
            find_header_end(b"HTTP/1.1 101\r\nUpgrade: x\r\n\r\n"),
            Some(24)
        );
        assert_eq!(find_header_end(b"HTTP/1.1 101\r\n"), None);
    }

    #[test]
    fn the_request_carries_the_key_and_the_secret() {
        let request = handshake_request("localhost", "/logs", "KEY", "SECRET");
        assert!(request.starts_with("GET /logs HTTP/1.1\r\n"), "{request}");
        assert!(request.contains("Sec-WebSocket-Key: KEY\r\n"), "{request}");
        assert!(
            request.contains("Sec-WebSocket-Version: 13\r\n"),
            "{request}"
        );
        assert!(
            request.contains("Authorization: Bearer SECRET\r\n"),
            "{request}"
        );
    }

    #[test]
    fn a_request_without_a_secret_has_no_authorization() {
        let request = handshake_request("localhost", "/logs", "KEY", "");
        assert!(!request.contains("Authorization"), "{request}");
    }
}
