//! The WebSocket client the streams of mihomo are read over.
//!
//! The client is in [`ws`]: it does the handshake and reads the frames, and it
//! does not know what the messages mean. Each stream of the core — the log, the
//! connections, the traffic and the memory — reads the messages in its own
//! way.

pub mod sha1;
pub mod ws;
