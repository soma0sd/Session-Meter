use thiserror::Error;

/// Application-level error. Commands convert this to a `String` for IPC.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("session expired")]
    Unauthorized,
    #[error("not signed in")]
    NoSession,
    #[error("Antigravity CLI unavailable")]
    NotRunning,
    #[error("CLI not installed")]
    NotInstalled,
    #[error("CLI timed out")]
    CliTimeout,
    #[error("unexpected response: {0}")]
    Parse(String),
    #[error("{0}")]
    Other(String),
}

impl AppError {
    pub fn cli_io(error: std::io::Error) -> Self {
        AppError::Other(format!("CLI process I/O failed: {error}"))
    }
}
