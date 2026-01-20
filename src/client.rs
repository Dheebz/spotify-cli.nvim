//! RPC client for communicating with spotify-cli daemon

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::SpotifyError;

/// Global request ID counter
static REQUEST_ID: AtomicU64 = AtomicU64::new(1);

/// Socket path for the spotify-cli daemon
fn socket_path() -> std::path::PathBuf {
    // spotify-cli uses ~/.config/spotify-cli on all platforms
    dirs::home_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
        .join(".config")
        .join("spotify-cli")
        .join("daemon.sock")
}

/// JSON-RPC 2.0 request
#[derive(Debug, Serialize)]
struct RpcRequest<'a> {
    jsonrpc: &'static str,
    method: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    params: Option<Value>,
    id: u64,
}

/// JSON-RPC 2.0 response
#[derive(Debug, Deserialize)]
struct RpcResponse {
    #[allow(dead_code)]
    jsonrpc: String,
    result: Option<Value>,
    error: Option<RpcError>,
    #[allow(dead_code)]
    id: Value,
}

/// JSON-RPC 2.0 error
#[derive(Debug, Deserialize)]
struct RpcError {
    code: i32,
    message: String,
}

/// Result type for RPC calls
pub type Result<T> = std::result::Result<T, SpotifyError>;

/// RPC client for spotify-cli daemon
pub struct Client;

impl Client {
    /// Send an RPC request and get the response
    pub fn call(method: &str, params: Option<Value>) -> Result<Value> {
        let socket_path = socket_path();

        // Connect to daemon socket
        let mut stream = UnixStream::connect(&socket_path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound
                || e.kind() == std::io::ErrorKind::ConnectionRefused
            {
                SpotifyError::DaemonNotRunning
            } else {
                SpotifyError::Connection(e)
            }
        })?;

        // Set timeouts
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        stream.set_write_timeout(Some(Duration::from_secs(5)))?;

        // Build request
        let id = REQUEST_ID.fetch_add(1, Ordering::Relaxed);
        let request = RpcRequest {
            jsonrpc: "2.0",
            method,
            params,
            id,
        };

        // Send request (newline-delimited JSON)
        let request_json = serde_json::to_string(&request)?;
        writeln!(stream, "{}", request_json)?;
        stream.flush()?;

        // Read response
        let mut reader = BufReader::new(stream);
        let mut response_line = String::new();
        reader.read_line(&mut response_line)?;

        // Parse response
        let response: RpcResponse = serde_json::from_str(&response_line)?;

        // Check for errors
        if let Some(err) = response.error {
            return Err(SpotifyError::Rpc {
                code: err.code,
                message: err.message,
            });
        }

        response
            .result
            .ok_or_else(|| SpotifyError::InvalidResponse("Missing result".into()))
    }

    /// Convenience method for calls without params
    pub fn call_simple(method: &str) -> Result<Value> {
        Self::call(method, None)
    }

    /// Check if daemon is running
    pub fn is_daemon_running() -> bool {
        let socket_path = socket_path();
        UnixStream::connect(&socket_path).is_ok()
    }
}

// Convenience functions for common operations

/// Get current playback status
pub fn player_status(id_only: bool) -> Result<Value> {
    let params = if id_only {
        Some(serde_json::json!({"id_only": true}))
    } else {
        None
    };
    Client::call("player.status", params)
}

/// Play a URI or resume playback
pub fn player_play(uri: Option<&str>) -> Result<Value> {
    let params = uri.map(|u| serde_json::json!({"uri": u}));
    Client::call("player.play", params)
}

/// Play a track within a context (album/playlist) at a specific offset
pub fn player_play_in_context(context_uri: &str, offset_uri: &str) -> Result<Value> {
    let params = serde_json::json!({
        "context_uri": context_uri,
        "offset": {"uri": offset_uri}
    });
    Client::call("player.play", Some(params))
}

/// Pause playback
pub fn player_pause() -> Result<Value> {
    Client::call_simple("player.pause")
}

/// Toggle play/pause
pub fn player_toggle() -> Result<Value> {
    Client::call_simple("player.toggle")
}

/// Next track
pub fn player_next() -> Result<Value> {
    Client::call_simple("player.next")
}

/// Previous track
pub fn player_previous() -> Result<Value> {
    Client::call_simple("player.previous")
}

/// Set volume (0-100)
pub fn player_volume(percent: u8) -> Result<Value> {
    Client::call("player.volume", Some(serde_json::json!({"percent": percent})))
}

/// Set shuffle state
pub fn player_shuffle(state: &str) -> Result<Value> {
    Client::call("player.shuffle", Some(serde_json::json!({"state": state})))
}

/// Set repeat mode
pub fn player_repeat(mode: &str) -> Result<Value> {
    Client::call("player.repeat", Some(serde_json::json!({"mode": mode})))
}

/// Save track to library (like)
pub fn library_save(ids: Option<Vec<&str>>, now_playing: bool) -> Result<Value> {
    let mut params = serde_json::json!({});
    if let Some(ids) = ids {
        params["ids"] = serde_json::json!(ids);
    }
    if now_playing {
        params["now_playing"] = serde_json::json!(true);
    }
    Client::call("library.save", Some(params))
}

/// Remove track from library (unlike)
pub fn library_remove(ids: Option<Vec<&str>>, now_playing: bool) -> Result<Value> {
    let mut params = serde_json::json!({});
    if let Some(ids) = ids {
        params["ids"] = serde_json::json!(ids);
    }
    if now_playing {
        params["now_playing"] = serde_json::json!(true);
    }
    Client::call("library.remove", Some(params))
}

/// Search Spotify
pub fn search(query: &str, types: Vec<&str>, limit: Option<u32>) -> Result<Value> {
    let mut params = serde_json::json!({
        "query": query,
        "types": types,
    });
    if let Some(limit) = limit {
        params["limit"] = serde_json::json!(limit);
    }
    Client::call("search", Some(params))
}

/// Get queue
pub fn queue_list() -> Result<Value> {
    Client::call_simple("queue.list")
}

/// Add to queue
pub fn queue_add(uri: &str) -> Result<Value> {
    Client::call("queue.add", Some(serde_json::json!({"uri": uri})))
}

/// List liked songs (library)
pub fn library_list(limit: Option<u32>, offset: Option<u32>) -> Result<Value> {
    let mut params = serde_json::json!({});
    if let Some(limit) = limit {
        params["limit"] = serde_json::json!(limit);
    }
    if let Some(offset) = offset {
        params["offset"] = serde_json::json!(offset);
    }
    Client::call("library.list", Some(params))
}

/// List user's playlists
pub fn playlist_list(limit: Option<u32>, offset: Option<u32>) -> Result<Value> {
    let mut params = serde_json::json!({});
    if let Some(limit) = limit {
        params["limit"] = serde_json::json!(limit);
    }
    if let Some(offset) = offset {
        params["offset"] = serde_json::json!(offset);
    }
    Client::call("playlist.list", Some(params))
}

/// Get playlist details
pub fn playlist_get(id: &str) -> Result<Value> {
    Client::call("playlist.get", Some(serde_json::json!({"id": id})))
}

/// Add track to playlist
#[allow(dead_code)]
pub fn playlist_add(playlist_id: &str, uris: Vec<&str>) -> Result<Value> {
    Client::call(
        "playlist.add",
        Some(serde_json::json!({
            "id": playlist_id,
            "uris": uris,
        })),
    )
}

/// List available devices
pub fn player_devices() -> Result<Value> {
    Client::call_simple("player.devices")
}

/// Get album tracks
pub fn album_tracks(id: &str, limit: Option<u32>) -> Result<Value> {
    let mut params = serde_json::json!({"id": id});
    if let Some(limit) = limit {
        params["limit"] = serde_json::json!(limit);
    }
    Client::call("album.tracks", Some(params))
}

/// Get show episodes
pub fn show_episodes(id: &str, limit: Option<u32>) -> Result<Value> {
    let mut params = serde_json::json!({"id": id});
    if let Some(limit) = limit {
        params["limit"] = serde_json::json!(limit);
    }
    Client::call("show.episodes", Some(params))
}

/// Get audiobook chapters
pub fn audiobook_chapters(id: &str, limit: Option<u32>) -> Result<Value> {
    let mut params = serde_json::json!({"id": id});
    if let Some(limit) = limit {
        params["limit"] = serde_json::json!(limit);
    }
    Client::call("audiobook.chapters", Some(params))
}

/// Transfer playback to device
pub fn player_transfer(device: &str) -> Result<Value> {
    Client::call(
        "player.transfer",
        Some(serde_json::json!({"device": device})),
    )
}

/// Get current user's profile
pub fn user_me() -> Result<Value> {
    Client::call_simple("me")
}

/// List pins (optionally filtered by type)
pub fn pin_list(resource_type: Option<&str>) -> Result<Value> {
    let params = resource_type.map(|t| serde_json::json!({"type": t}));
    Client::call("pin.list", params)
}

/// Add a pin
pub fn pin_add(resource_type: &str, id: &str, alias: &str, tags: Option<&str>) -> Result<Value> {
    let mut params = serde_json::json!({
        "type": resource_type,
        "id": id,
        "alias": alias,
    });
    if let Some(tags) = tags {
        params["tags"] = serde_json::json!(tags);
    }
    Client::call("pin.add", Some(params))
}

/// Remove a pin by alias or ID
pub fn pin_remove(alias_or_id: &str) -> Result<Value> {
    Client::call("pin.remove", Some(serde_json::json!({"id": alias_or_id})))
}

/// Play a pin by alias
pub fn player_play_pin(alias: &str) -> Result<Value> {
    Client::call("player.play", Some(serde_json::json!({"pin": alias})))
}
