//! Running one request/response turn over a pooled session.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use aura_types::{Response, StreamEvent};
use futures_util::StreamExt;
use tracing::{debug, warn};

use super::{PooledSession, SessionPool};
use crate::provider::{EventStream, ProviderError};

/// What a decoder made of one server frame.
#[derive(Debug, Default)]
pub struct TurnStep {
    /// Events to forward to the client, in order.
    pub events: Vec<StreamEvent>,
    /// True when this frame ended the turn. The session goes back to the
    /// pool and the stream ends after these events.
    pub done: bool,
}

impl TurnStep {
    /// A step that forwards `events` and keeps the turn open.
    pub fn events(events: Vec<StreamEvent>) -> Self {
        Self {
            events,
            done: false,
        }
    }

    /// A step that forwards `events` and ends the turn.
    pub fn finish(events: Vec<StreamEvent>) -> Self {
        Self { events, done: true }
    }
}

/// A frame the decoder could not turn into events.
#[derive(Debug)]
pub enum TurnDecodeError {
    /// The session can no longer serve this turn (e.g. it hit the
    /// provider's connection age limit). The runner retries once on a
    /// fresh session if no event has reached the client yet.
    Reconnect(ProviderError),
    /// The turn failed. The error goes to the client and the session is
    /// closed.
    Fatal(ProviderError),
}

/// Maps one provider's server frames to Open Responses events.
///
/// `Clone` lets the runner start over with a fresh decoder when it retries
/// a turn on a new session.
pub trait TurnDecoder: Clone + Send + 'static {
    /// Decode one server frame.
    fn decode(&mut self, frame: serde_json::Value) -> Result<TurnStep, TurnDecodeError>;
}

struct TurnState<D> {
    pool: Arc<SessionPool>,
    payload: serde_json::Value,
    initial_decoder: D,
    decoder: D,
    frame_timeout: Duration,
    session: Option<PooledSession>,
    pending: VecDeque<StreamEvent>,
    emitted_any: bool,
    retried: bool,
    finished: bool,
}

/// Run one turn: check out a session, send `payload`, and stream the
/// decoded events until the decoder reports the turn is done.
///
/// - A reused session that fails before any event was produced (it was
///   closed while idle, or the provider asked us to reconnect) is retried
///   once on a fresh session.
/// - Each frame must arrive within `frame_timeout`.
/// - Dropping the returned stream drops the session, closing the socket,
///   so a cancelled turn never leaves unread frames for the next one.
pub fn run_turn<D: TurnDecoder>(
    pool: Arc<SessionPool>,
    payload: serde_json::Value,
    decoder: D,
    frame_timeout: Duration,
) -> EventStream {
    let state = TurnState {
        pool,
        payload,
        initial_decoder: decoder.clone(),
        decoder,
        frame_timeout,
        session: None,
        pending: VecDeque::new(),
        emitted_any: false,
        retried: false,
        finished: false,
    };
    Box::pin(futures_util::stream::unfold(state, next_event))
}

impl<D: TurnDecoder> TurnState<D> {
    /// May the turn start over on a fresh session after `error`?
    fn can_retry(&self, reused: bool) -> bool {
        reused && !self.emitted_any && !self.retried
    }

    fn reset_for_retry(&mut self, error: &ProviderError) {
        warn!(error = %error, "Provider session failed before the turn started; retrying on a new connection");
        self.session = None;
        self.retried = true;
        self.decoder = self.initial_decoder.clone();
    }

    fn fail(&mut self, error: ProviderError) -> Option<Result<StreamEvent, ProviderError>> {
        self.finished = true;
        self.session = None;
        Some(Err(error))
    }

    /// Check out (or reconnect) a session and send the request frame.
    async fn start(&mut self) -> Result<(), ProviderError> {
        loop {
            let mut session = if self.retried {
                self.pool.connect_fresh().await?
            } else {
                self.pool.checkout().await?
            };
            match session.session().send(&self.payload).await {
                Ok(()) => {
                    self.session = Some(session);
                    return Ok(());
                }
                Err(e) if self.can_retry(session.is_reused()) => self.reset_for_retry(&e),
                Err(e) => return Err(e),
            }
        }
    }

    async fn step(&mut self) -> Option<Result<StreamEvent, ProviderError>> {
        loop {
            if let Some(event) = self.pending.pop_front() {
                self.emitted_any = true;
                return Some(Ok(event));
            }
            if self.finished {
                return None;
            }
            let Some(session) = self.session.as_mut() else {
                if let Err(e) = self.start().await {
                    return self.fail(e);
                }
                continue;
            };
            let reused = session.is_reused();

            let frame =
                match tokio::time::timeout(self.frame_timeout, session.session().recv()).await {
                    Err(_) => {
                        return self.fail(ProviderError::Timeout {
                            timeout_ms: self.frame_timeout.as_millis() as u64,
                        })
                    }
                    Ok(None) => Err(ProviderError::stream_error(
                        "provider closed the session before the response finished",
                    )),
                    Ok(Some(frame)) => frame,
                };

            let frame = match frame {
                Ok(frame) => frame,
                Err(e) if self.can_retry(reused) => {
                    self.reset_for_retry(&e);
                    continue;
                }
                Err(e) => return self.fail(e),
            };

            match self.decoder.decode(frame) {
                Ok(step) => {
                    self.pending.extend(step.events);
                    if step.done {
                        self.finished = true;
                        if let Some(session) = self.session.take() {
                            debug!(
                                age_s = session.age().as_secs(),
                                "Turn finished; returning session to pool"
                            );
                            session.release();
                        }
                    }
                }
                Err(TurnDecodeError::Reconnect(e)) if self.can_retry(true) => {
                    // The provider told us to reconnect; that applies to
                    // fresh sessions too, so `reused` is not required here.
                    self.reset_for_retry(&e);
                }
                Err(TurnDecodeError::Reconnect(e)) | Err(TurnDecodeError::Fatal(e)) => {
                    return self.fail(e)
                }
            }
        }
    }
}

async fn next_event<D: TurnDecoder>(
    mut state: TurnState<D>,
) -> Option<(Result<StreamEvent, ProviderError>, TurnState<D>)> {
    let item = state.step().await?;
    Some((item, state))
}

/// Drain an event stream into the final [`Response`].
///
/// Returns the response carried by the terminal `response.completed`,
/// `response.incomplete`, `response.failed` or `response.cancelled` event,
/// and turns a stream `error` event into a [`ProviderError`].
pub async fn collect_response(mut stream: EventStream) -> Result<Response, ProviderError> {
    while let Some(event) = stream.next().await {
        match event? {
            StreamEvent::ResponseCompleted { response }
            | StreamEvent::ResponseIncomplete { response }
            | StreamEvent::ResponseFailed { response }
            | StreamEvent::ResponseCancelled { response } => return Ok(response),
            StreamEvent::Error { error } => {
                return Err(ProviderError::ProviderError {
                    status_code: 400,
                    message: error.message,
                    error_type: Some(error.code),
                })
            }
            _ => {}
        }
    }
    Err(ProviderError::stream_error(
        "stream ended without a terminal response event",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::{Session, SessionConnector, SessionPoolConfig};
    use async_trait::async_trait;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    /// A session that answers every request with a scripted list of frames.
    /// `None` in the script simulates the server closing the socket.
    struct ScriptedSession {
        script: VecDeque<Option<serde_json::Value>>,
        sent: Arc<Mutex<Vec<serde_json::Value>>>,
    }

    #[async_trait]
    impl Session for ScriptedSession {
        async fn send(&mut self, frame: &serde_json::Value) -> Result<(), ProviderError> {
            self.sent
                .lock()
                .expect("sent lock poisoned")
                .push(frame.clone());
            Ok(())
        }
        async fn recv(&mut self) -> Option<Result<serde_json::Value, ProviderError>> {
            self.script.pop_front().flatten().map(Ok)
        }
        async fn close(&mut self) {}
    }

    struct ScriptedConnector {
        scripts: Mutex<VecDeque<Vec<Option<serde_json::Value>>>>,
        opened: AtomicUsize,
        sent: Arc<Mutex<Vec<serde_json::Value>>>,
    }

    impl ScriptedConnector {
        fn new(scripts: Vec<Vec<Option<serde_json::Value>>>) -> Arc<Self> {
            Arc::new(Self {
                scripts: Mutex::new(scripts.into()),
                opened: AtomicUsize::new(0),
                sent: Arc::default(),
            })
        }
    }

    #[async_trait]
    impl SessionConnector for ScriptedConnector {
        fn provider(&self) -> &str {
            "scripted"
        }
        async fn connect(&self) -> Result<Box<dyn Session>, ProviderError> {
            self.opened.fetch_add(1, Ordering::SeqCst);
            let script = self
                .scripts
                .lock()
                .expect("scripts lock poisoned")
                .pop_front()
                .ok_or_else(|| ProviderError::network("no more scripted sessions"))?;
            Ok(Box::new(ScriptedSession {
                script: script.into(),
                sent: self.sent.clone(),
            }))
        }
    }

    /// Decodes `{"text": ".."}` as a delta and `{"done": true}` as the end;
    /// `{"reconnect": true}` asks for a new connection.
    #[derive(Clone)]
    struct TestDecoder;

    impl TurnDecoder for TestDecoder {
        fn decode(&mut self, frame: serde_json::Value) -> Result<TurnStep, TurnDecodeError> {
            if frame.get("reconnect").is_some() {
                return Err(TurnDecodeError::Reconnect(ProviderError::network(
                    "reconnect",
                )));
            }
            if frame.get("fatal").is_some() {
                return Err(TurnDecodeError::Fatal(ProviderError::invalid_request(
                    "bad",
                )));
            }
            if frame.get("done").is_some() {
                let response = Response::builder("resp_1", "m").completed().build();
                return Ok(TurnStep::finish(vec![StreamEvent::response_completed(
                    response,
                )]));
            }
            let text = frame["text"].as_str().unwrap_or_default().to_string();
            Ok(TurnStep::events(vec![StreamEvent::output_text_delta(
                0, 0, text,
            )]))
        }
    }

    fn turn(text: &str) -> Vec<Option<serde_json::Value>> {
        vec![Some(json!({"text": text})), Some(json!({"done": true}))]
    }

    fn run(pool: &Arc<SessionPool>) -> EventStream {
        run_turn(
            pool.clone(),
            json!({"type": "request"}),
            TestDecoder,
            Duration::from_secs(5),
        )
    }

    async fn drain(stream: EventStream) -> Vec<Result<StreamEvent, ProviderError>> {
        stream.collect().await
    }

    #[tokio::test]
    async fn completed_turn_returns_session_to_pool() {
        let mut script = turn("a");
        script.extend(turn("b"));
        let connector = ScriptedConnector::new(vec![script]);
        let pool = Arc::new(SessionPool::new(
            connector.clone(),
            SessionPoolConfig::default(),
        ));

        let first = drain(run(&pool)).await;
        assert_eq!(first.len(), 2);
        assert!(first.iter().all(|e| e.is_ok()));
        assert_eq!(pool.idle_count(), 1);

        let second = drain(run(&pool)).await;
        assert!(matches!(
            &second[0],
            Ok(StreamEvent::OutputTextDelta { delta, .. }) if delta == "b"
        ));
        assert_eq!(connector.opened.load(Ordering::SeqCst), 1, "one socket");
        assert_eq!(connector.sent.lock().expect("lock").len(), 2);
    }

    #[tokio::test]
    async fn stale_reused_session_retries_on_fresh_one() {
        // First session serves one turn, then is closed by the server.
        let mut first = turn("a");
        first.push(None);
        let connector = ScriptedConnector::new(vec![first, turn("b")]);
        let pool = Arc::new(SessionPool::new(
            connector.clone(),
            SessionPoolConfig::default(),
        ));

        drain(run(&pool)).await;
        let second = drain(run(&pool)).await;
        assert!(second.iter().all(|e| e.is_ok()), "{second:?}");
        assert_eq!(connector.opened.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn reconnect_request_retries_once() {
        let connector =
            ScriptedConnector::new(vec![vec![Some(json!({"reconnect": true}))], turn("x")]);
        let pool = Arc::new(SessionPool::new(
            connector.clone(),
            SessionPoolConfig::default(),
        ));
        let events = drain(run(&pool)).await;
        assert!(events.iter().all(|e| e.is_ok()), "{events:?}");
        assert_eq!(connector.opened.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn close_mid_turn_is_an_error_and_session_is_dropped() {
        let connector = ScriptedConnector::new(vec![vec![Some(json!({"text": "partial"})), None]]);
        let pool = Arc::new(SessionPool::new(
            connector.clone(),
            SessionPoolConfig::default(),
        ));
        let events = drain(run(&pool)).await;
        assert!(events[0].is_ok());
        assert!(matches!(events[1], Err(ProviderError::StreamError { .. })));
        assert_eq!(pool.idle_count(), 0);
    }

    #[tokio::test]
    async fn fatal_decode_error_ends_turn() {
        let connector = ScriptedConnector::new(vec![vec![Some(json!({"fatal": true}))]]);
        let pool = Arc::new(SessionPool::new(
            connector.clone(),
            SessionPoolConfig::default(),
        ));
        let events = drain(run(&pool)).await;
        assert_eq!(events.len(), 1);
        assert!(matches!(
            events[0],
            Err(ProviderError::InvalidRequest { .. })
        ));
        assert_eq!(pool.idle_count(), 0);
    }

    #[tokio::test]
    async fn collect_response_returns_terminal_response() {
        let connector = ScriptedConnector::new(vec![turn("hi")]);
        let pool = Arc::new(SessionPool::new(connector, SessionPoolConfig::default()));
        let response = collect_response(run(&pool)).await.expect("response");
        assert_eq!(response.id, "resp_1");
    }
}
