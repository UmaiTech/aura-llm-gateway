//! Persistent session transports for providers.
//!
//! Most providers are reached with one HTTPS request per turn. Some also
//! offer a persistent, bidirectional session (OpenAI's WebSocket mode for
//! the Responses API is the first one we support). Keeping that connection
//! open across turns removes per-turn connection setup and lets the
//! provider keep recent turn state warm.
//!
//! This module holds the provider-agnostic pieces:
//!
//! - [`Session`] / [`SessionConnector`]: one open JSON-frame session and
//!   the thing that opens it. [`WebSocketConnector`] is a generic
//!   implementation that takes a URL and headers, so a provider usually
//!   only configures it.
//! - [`SessionPool`]: keeps idle sessions warm, checks one out per turn,
//!   and ages them out before the provider's connection limit.
//! - [`TurnDecoder`] + [`run_turn`]: send one request frame, map the
//!   provider's server frames to Open Responses [`StreamEvent`]s, and
//!   return the session to the pool when the turn finishes cleanly.
//!
//! A provider plugs in by supplying a connector, a payload builder and a
//! decoder; see `provider/openai_ws.rs` for the OpenAI implementation.
//!
//! [`StreamEvent`]: aura_types::StreamEvent

mod pool;
mod turn;
mod websocket;

pub use pool::{PooledSession, SessionPool, SessionPoolConfig};
pub use turn::{collect_response, run_turn, TurnDecodeError, TurnDecoder, TurnStep};
pub use websocket::{WebSocketConnector, WebSocketSession};

use crate::provider::ProviderError;
use async_trait::async_trait;
use std::fmt;
use std::str::FromStr;

/// How a provider sends requests upstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransportMode {
    /// One HTTPS request per turn (the default for every provider).
    #[default]
    Http,
    /// A pooled, persistent WebSocket session.
    WebSocket,
}

impl TransportMode {
    /// The value used in configuration (`http` / `websocket`).
    pub fn as_str(&self) -> &'static str {
        match self {
            TransportMode::Http => "http",
            TransportMode::WebSocket => "websocket",
        }
    }
}

impl fmt::Display for TransportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for TransportMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "http" | "https" => Ok(TransportMode::Http),
            "websocket" | "ws" | "wss" => Ok(TransportMode::WebSocket),
            other => Err(format!(
                "unknown transport '{other}' (expected 'http' or 'websocket')"
            )),
        }
    }
}

/// One open, bidirectional session that exchanges JSON frames.
#[async_trait]
pub trait Session: Send {
    /// Send one JSON frame.
    async fn send(&mut self, frame: &serde_json::Value) -> Result<(), ProviderError>;

    /// Receive the next JSON frame. `None` means the peer closed the session.
    ///
    /// Must be cancellation-safe: dropping the future loses no frame that
    /// a later call would have returned.
    async fn recv(&mut self) -> Option<Result<serde_json::Value, ProviderError>>;

    /// Close the session gracefully. Errors are ignored.
    async fn close(&mut self);
}

/// Opens new [`Session`]s to one provider.
#[async_trait]
pub trait SessionConnector: Send + Sync {
    /// Provider name, for logs and metrics.
    fn provider(&self) -> &str;

    /// Open a new session.
    async fn connect(&self) -> Result<Box<dyn Session>, ProviderError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_mode_parses_config_values() {
        assert_eq!("http".parse::<TransportMode>(), Ok(TransportMode::Http));
        assert_eq!("".parse::<TransportMode>(), Ok(TransportMode::Http));
        assert_eq!(
            " WebSocket ".parse::<TransportMode>(),
            Ok(TransportMode::WebSocket)
        );
        assert_eq!("ws".parse::<TransportMode>(), Ok(TransportMode::WebSocket));
        assert!("grpc".parse::<TransportMode>().is_err());
        assert_eq!(TransportMode::default(), TransportMode::Http);
        assert_eq!(TransportMode::WebSocket.to_string(), "websocket");
    }
}
