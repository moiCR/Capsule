use std::sync::OnceLock;
use tokio::sync::Mutex;
use zbus::Connection;

static SESSION_CONN: OnceLock<Mutex<Option<Connection>>> = OnceLock::new();
static SYSTEM_CONN: OnceLock<Mutex<Option<Connection>>> = OnceLock::new();

fn session_mutex() -> &'static Mutex<Option<Connection>> {
    SESSION_CONN.get_or_init(|| Mutex::new(None))
}

fn system_mutex() -> &'static Mutex<Option<Connection>> {
    SYSTEM_CONN.get_or_init(|| Mutex::new(None))
}

/// Returns a shared, persistent D-Bus Session connection.
/// Holds the async lock while connecting so concurrent startup callers share one connection.
pub async fn get_shared_session_conn() -> Option<Connection> {
    let mut guard = session_mutex().lock().await;
    if let Some(ref conn) = *guard
        && !conn.is_closed()
    {
        return Some(conn.clone());
    }

    let conn = if tokio::runtime::Handle::try_current().is_ok() {
        Connection::session().await.ok()
    } else {
        crate::tokio_handle()
            .spawn(async { Connection::session().await.ok() })
            .await
            .ok()
            .flatten()
    };

    if let Some(ref conn) = conn {
        *guard = Some(conn.clone());
    }

    conn
}

/// Returns a shared, persistent D-Bus System connection.
/// Holds the async lock while connecting so concurrent startup callers share one connection.
pub async fn get_shared_system_conn() -> Option<Connection> {
    let mut guard = system_mutex().lock().await;
    if let Some(ref conn) = *guard
        && !conn.is_closed()
    {
        return Some(conn.clone());
    }

    let conn = if tokio::runtime::Handle::try_current().is_ok() {
        Connection::system().await.ok()
    } else {
        crate::tokio_handle()
            .spawn(async { Connection::system().await.ok() })
            .await
            .ok()
            .flatten()
    };

    if let Some(ref conn) = conn {
        *guard = Some(conn.clone());
    }

    conn
}
