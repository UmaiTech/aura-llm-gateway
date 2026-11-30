//! A generic WebSocket [`Session`] that exchanges JSON text frames.
//!
//! Providers configure a [`WebSocketConnector`] with their URL and headers;
//! nothing here is provider-specific.

use std::fmt;
use std::sync::Arc;

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{HeaderName, HeaderValue};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};
use tokio_tungstenite::{Connector, MaybeTlsStream, WebSocketStream};
use tracing::debug;

use super::{Session, SessionConnector};
use crate::provider::ProviderError;

/// Largest frame we accept from a provider (responses with big tool
/// arguments or encrypted reasoning can be large).
const MAX_MESSAGE_BYTES: usize = 64 * 1024 * 1024;

/// Opens JSON WebSocket sessions to one URL with fixed headers.
#[derive(Clone)]
pub struct WebSocketConnector {
    provider: String,
    url: String,
    headers: Vec<(String, String)>,
    tls: Arc<rustls::ClientConfig>,
}

impl fmt::Debug for WebSocketConnector {
    // Headers carry credentials, so they are never printed.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebSocketConnector")
            .field("provider", &self.provider)
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

impl WebSocketConnector {
    /// A connector for `url` (`wss://` or `ws://`).
    pub fn new(provider: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            provider: provider.into(),
            url: url.into(),
            headers: Vec::new(),
            tls: default_tls_config(),
        }
    }

    /// Add a header sent with the opening handshake.
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    /// The URL sessions connect to.
    pub fn url(&self) -> &str {
        &self.url
    }
}

/// TLS config with the Mozilla root store and the `ring` provider. Built
/// explicitly so it never depends on a process-wide default provider.
fn default_tls_config() -> Arc<rustls::ClientConfig> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("ring supports the default TLS protocol versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    Arc::new(config)
}

#[async_trait]
impl SessionConnector for WebSocketConnector {
    fn provider(&self) -> &str {
        &self.provider
    }

    async fn connect(&self) -> Result<Box<dyn Session>, ProviderError> {
        let mut request = self
            .url
            .as_str()
            .into_client_request()
            .map_err(|e| ProviderError::internal(format!("invalid WebSocket URL: {e}")))?;
        for (name, value) in &self.headers {
            let name = HeaderName::from_bytes(name.as_bytes())
                .map_err(|e| ProviderError::internal(format!("invalid header name: {e}")))?;
            let value = HeaderValue::from_str(value)
                .map_err(|_| ProviderError::internal(format!("invalid value for header {name}")))?;
            request.headers_mut().insert(name, value);
        }

        let mut config = WebSocketConfig::default();
        config.max_message_size = Some(MAX_MESSAGE_BYTES);
        config.max_frame_size = Some(MAX_MESSAGE_BYTES);

        let (stream, response) = tokio_tungstenite::connect_async_tls_with_config(
            request,
            Some(config),
            true,
            Some(Connector::Rustls(self.tls.clone())),
        )
        .await
        .map_err(handshake_error)?;
        debug!(
            provider = %self.provider,
            status = %response.status(),
            "WebSocket session opened"
        );
        Ok(Box::new(WebSocketSession { stream }))
    }
}

/// Map a failed handshake to the provider error the HTTP path would give.
fn handshake_error(error: WsError) -> ProviderError {
    match error {
        WsError::Http(response) => {
            let status = response.status().as_u16();
            let body = response
                .body()
                .as_ref()
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .unwrap_or_default();
            let message = if body.is_empty() {
                format!("WebSocket handshake rejected with HTTP {status}")
            } else {
                body
            };
            match status {
                401 | 403 => ProviderError::authentication(message),
                429 => ProviderError::rate_limit(message),
                502..=504 => ProviderError::service_unavailable(message),
                _ => ProviderError::from_provider(status, message),
            }
        }
        other => ProviderError::network(format!("WebSocket connect failed: {other}")),
    }
}

/// An open WebSocket that carries one JSON object per text frame.
pub struct WebSocketSession {
    stream: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

#[async_trait]
impl Session for WebSocketSession {
    async fn send(&mut self, frame: &serde_json::Value) -> Result<(), ProviderError> {
        let text = serde_json::to_string(frame)
            .map_err(|e| ProviderError::internal(format!("failed to encode frame: {e}")))?;
        self.stream
            .send(Message::Text(text.into()))
            .await
            .map_err(|e| ProviderError::network(format!("WebSocket send failed: {e}")))
    }

    async fn recv(&mut self) -> Option<Result<serde_json::Value, ProviderError>> {
        loop {
            let message = match self.stream.next().await? {
                Ok(message) => message,
                Err(WsError::ConnectionClosed) | Err(WsError::AlreadyClosed) => return None,
                Err(e) => {
                    return Some(Err(ProviderError::network(format!(
                        "WebSocket receive failed: {e}"
                    ))))
                }
            };
            let bytes = match &message {
                Message::Text(text) => text.as_bytes(),
                Message::Binary(bytes) => bytes.as_ref(),
                // tungstenite answers pings itself; nothing to surface.
                Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => continue,
                Message::Close(_) => return None,
            };
            return Some(serde_json::from_slice(bytes).map_err(|e| {
                ProviderError::parse_error(format!("invalid JSON frame from provider: {e}"))
            }));
        }
    }

    async fn close(&mut self) {
        let _ = self.stream.close(None).await;
    }
}
