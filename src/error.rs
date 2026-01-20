//! Error types for the Spotify Neovim plugin

use thiserror::Error;

#[derive(Debug, Error)]
pub enum SpotifyError {
    #[error("Daemon not running. Start with: spotify-cli daemon start")]
    DaemonNotRunning,

    #[error("Connection failed: {0}")]
    Connection(#[from] std::io::Error),

    #[error("RPC error ({code}): {message}")]
    Rpc { code: i32, message: String },

    #[error("Invalid response: {0}")]
    InvalidResponse(String),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

/// Convert SpotifyError to nvim_oxi error
impl SpotifyError {
    #[allow(dead_code)]
    pub fn into_nvim_error(self) -> nvim_oxi::Error {
        nvim_oxi::api::Error::Other(self.to_string()).into()
    }
}
