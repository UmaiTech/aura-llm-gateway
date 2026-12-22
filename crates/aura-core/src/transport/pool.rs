//! A small pool of idle provider sessions.
//!
//! A turn checks a session out, owns it exclusively while the provider
//! streams the response, and hands it back with [`PooledSession::release`]
//! only when the turn ended cleanly. A session that is dropped instead
//! (the client went away, the turn failed, the frame was malformed) is
//! closed, so a half-read response can never leak into the next turn.

use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use tracing::debug;

use super::{Session, SessionConnector};
use crate::provider::ProviderError;

/// Pool limits.
#[derive(Debug, Clone)]
pub struct SessionPoolConfig {
    /// Most idle sessions kept open. Extra released sessions are closed.
    pub max_idle: usize,
    /// Retire a session this long after it was opened. Set it below the
    /// provider's hard connection limit so a turn never straddles it.
    pub max_age: Duration,
    /// Close a session that has sat idle this long.
    pub idle_timeout: Duration,
    /// Timeout for opening a new session.
    pub connect_timeout: Duration,
}

impl Default for SessionPoolConfig {
    fn default() -> Self {
        Self {
            max_idle: 8,
            max_age: Duration::from_secs(50 * 60),
            idle_timeout: Duration::from_secs(5 * 60),
            connect_timeout: Duration::from_secs(10),
        }
    }
}

struct IdleSession {
    session: Box<dyn Session>,
    opened_at: Instant,
    idle_since: Instant,
}

type IdleList = Mutex<Vec<IdleSession>>;

/// Keeps idle [`Session`]s from one connector warm between turns.
pub struct SessionPool {
    connector: Arc<dyn SessionConnector>,
    config: SessionPoolConfig,
    idle: Arc<IdleList>,
}

impl SessionPool {
    /// Create a pool over `connector`.
    pub fn new(connector: Arc<dyn SessionConnector>, config: SessionPoolConfig) -> Self {
        Self {
            connector,
            config,
            idle: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// The pool's limits.
    pub fn config(&self) -> &SessionPoolConfig {
        &self.config
    }

    /// Number of idle sessions currently held.
    pub fn idle_count(&self) -> usize {
        self.idle.lock().map(|idle| idle.len()).unwrap_or(0)
    }

    /// Check out a session: the most recently used live idle one, or a
    /// new one when none is left.
    pub async fn checkout(&self) -> Result<PooledSession, ProviderError> {
        if let Some(reused) = self.take_idle() {
            return Ok(reused);
        }
        self.connect_fresh().await
    }

    /// Open a brand-new session, bypassing the idle list.
    pub async fn connect_fresh(&self) -> Result<PooledSession, ProviderError> {
        let timeout = self.config.connect_timeout;
        let session = tokio::time::timeout(timeout, self.connector.connect())
            .await
            .map_err(|_| ProviderError::Timeout {
                timeout_ms: timeout.as_millis() as u64,
            })??;
        debug!(
            provider = %self.connector.provider(),
            "Opened new provider session"
        );
        Ok(PooledSession {
            session,
            opened_at: Instant::now(),
            reused: false,
            idle: Arc::downgrade(&self.idle),
            config: self.config.clone(),
        })
    }

    fn take_idle(&self) -> Option<PooledSession> {
        let mut idle = self.idle.lock().ok()?;
        let now = Instant::now();
        // Drop expired sessions; their sockets close when they drop.
        idle.retain(|s| {
            now.duration_since(s.opened_at) < self.config.max_age
                && now.duration_since(s.idle_since) < self.config.idle_timeout
        });
        // LIFO: the most recently used session is the most likely alive.
        let entry = idle.pop()?;
        Some(PooledSession {
            session: entry.session,
            opened_at: entry.opened_at,
            reused: true,
            idle: Arc::downgrade(&self.idle),
            config: self.config.clone(),
        })
    }
}

/// A session checked out of a [`SessionPool`].
///
/// Call [`release`](Self::release) after a clean turn to return it;
/// dropping it closes the connection.
pub struct PooledSession {
    session: Box<dyn Session>,
    opened_at: Instant,
    reused: bool,
    idle: Weak<IdleList>,
    config: SessionPoolConfig,
}

impl PooledSession {
    /// The underlying session.
    pub fn session(&mut self) -> &mut dyn Session {
        self.session.as_mut()
    }

    /// True when this session served an earlier turn. A reused session may
    /// have been closed by the server while idle, so callers retry once on
    /// a fresh session when it fails before producing anything.
    pub fn is_reused(&self) -> bool {
        self.reused
    }

    /// How long ago the session was opened.
    pub fn age(&self) -> Duration {
        self.opened_at.elapsed()
    }

    /// Return the session to its pool for the next turn. It is closed
    /// instead when it is too old, the pool is full, or the pool is gone.
    pub fn release(self) {
        if self.age() >= self.config.max_age {
            return;
        }
        let Some(idle) = self.idle.upgrade() else {
            return;
        };
        let Ok(mut idle) = idle.lock() else {
            return;
        };
        if idle.len() >= self.config.max_idle {
            return;
        }
        idle.push(IdleSession {
            session: self.session,
            opened_at: self.opened_at,
            idle_since: Instant::now(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct NullSession;

    #[async_trait]
    impl Session for NullSession {
        async fn send(&mut self, _frame: &serde_json::Value) -> Result<(), ProviderError> {
            Ok(())
        }
        async fn recv(&mut self) -> Option<Result<serde_json::Value, ProviderError>> {
            None
        }
        async fn close(&mut self) {}
    }

    #[derive(Default)]
    struct CountingConnector {
        opened: AtomicUsize,
    }

    #[async_trait]
    impl SessionConnector for CountingConnector {
        fn provider(&self) -> &str {
            "test"
        }
        async fn connect(&self) -> Result<Box<dyn Session>, ProviderError> {
            self.opened.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(NullSession))
        }
    }

    fn pool(config: SessionPoolConfig) -> (Arc<CountingConnector>, SessionPool) {
        let connector = Arc::new(CountingConnector::default());
        let pool = SessionPool::new(connector.clone(), config);
        (connector, pool)
    }

    #[tokio::test]
    async fn released_session_is_reused() {
        let (connector, pool) = pool(SessionPoolConfig::default());
        let first = pool.checkout().await.expect("checkout");
        assert!(!first.is_reused());
        first.release();
        assert_eq!(pool.idle_count(), 1);

        let second = pool.checkout().await.expect("checkout");
        assert!(second.is_reused());
        assert_eq!(connector.opened.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn dropped_session_is_not_returned() {
        let (connector, pool) = pool(SessionPoolConfig::default());
        drop(pool.checkout().await.expect("checkout"));
        assert_eq!(pool.idle_count(), 0);
        let next = pool.checkout().await.expect("checkout");
        assert!(!next.is_reused());
        assert_eq!(connector.opened.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn expired_sessions_are_not_reused() {
        let (_, pool) = pool(SessionPoolConfig {
            idle_timeout: Duration::ZERO,
            ..SessionPoolConfig::default()
        });
        pool.checkout().await.expect("checkout").release();
        assert!(!pool.checkout().await.expect("checkout").is_reused());

        let (_, pool) = pool_with_age_zero();
        pool.checkout().await.expect("checkout").release();
        assert_eq!(pool.idle_count(), 0, "over-age session is closed");
    }

    fn pool_with_age_zero() -> (Arc<CountingConnector>, SessionPool) {
        pool(SessionPoolConfig {
            max_age: Duration::ZERO,
            ..SessionPoolConfig::default()
        })
    }

    #[tokio::test]
    async fn pool_keeps_at_most_max_idle() {
        let (_, pool) = pool(SessionPoolConfig {
            max_idle: 1,
            ..SessionPoolConfig::default()
        });
        let a = pool.checkout().await.expect("checkout");
        let b = pool.checkout().await.expect("checkout");
        a.release();
        b.release();
        assert_eq!(pool.idle_count(), 1);
    }
}
