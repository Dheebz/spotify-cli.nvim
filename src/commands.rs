//! Neovim command implementations
//!
//! Each function here is exported to Lua and can be called from Neovim.

use nvim_oxi::api;
use serde_json::Value;

use crate::client;
use crate::utils::{notify, notify_error};

/// Extract track info from status payload
fn format_track_info(payload: &Value) -> String {
    if let Some(item) = payload.get("item") {
        let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("Unknown");
        let artists = item
            .get("artists")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_else(|| "Unknown".to_string());
        format!("{} - {}", name, artists)
    } else {
        "No track playing".to_string()
    }
}

// ============================================================================
// Player Controls
// ============================================================================

/// Resume playback or play a URI
pub fn play(uri: Option<String>) {
    match client::player_play(uri.as_deref()) {
        Ok(val) => {
            let msg = val
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("Playing");
            notify(msg);
        }
        Err(e) => notify_error(&e.to_string()),
    }
}

/// Pause playback
pub fn pause() {
    match client::player_pause() {
        Ok(_) => notify("Paused"),
        Err(e) => notify_error(&e.to_string()),
    }
}

/// Toggle play/pause
pub fn toggle() {
    match client::player_toggle() {
        Ok(val) => {
            let msg = val
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("Toggled");
            notify(msg);
        }
        Err(e) => notify_error(&e.to_string()),
    }
}

/// Skip to next track
pub fn next() {
    match client::player_next() {
        Ok(_) => {
            // Brief delay for Spotify to update
            std::thread::sleep(std::time::Duration::from_millis(125));
            // Show what's now playing
            if let Ok(val) = client::player_status(false) {
                if let Some(payload) = val.get("payload") {
                    let track_info = format_track_info(payload);
                    notify(&format!("▶ {}", track_info));
                    return;
                }
            }
            notify("Next track");
        }
        Err(e) => notify_error(&e.to_string()),
    }
}

/// Go to previous track
pub fn previous() {
    match client::player_previous() {
        Ok(_) => {
            // Brief delay for Spotify to update
            std::thread::sleep(std::time::Duration::from_millis(125));
            // Show what's now playing
            if let Ok(val) = client::player_status(false) {
                if let Some(payload) = val.get("payload") {
                    let track_info = format_track_info(payload);
                    notify(&format!("◀ {}", track_info));
                    return;
                }
            }
            notify("Previous track");
        }
        Err(e) => notify_error(&e.to_string()),
    }
}

/// Get playback status
pub fn status() -> String {
    match client::player_status(false) {
        Ok(val) => {
            if let Some(payload) = val.get("payload") {
                let track_info = format_track_info(payload);
                let is_playing = payload
                    .get("is_playing")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let status_icon = if is_playing { ">" } else { "||" };
                let info = format!("[{}] {}", status_icon, track_info);
                notify(&info);
                info
            } else {
                notify("No playback");
                "No playback".to_string()
            }
        }
        Err(e) => {
            notify_error(&e.to_string());
            e.to_string()
        }
    }
}

// ============================================================================
// Volume Controls
// ============================================================================

/// Increase volume by 10%
pub fn volume_up() {
    // Get current volume first
    let current_vol = client::player_status(false)
        .ok()
        .and_then(|v| v.get("payload")?.get("device")?.get("volume_percent")?.as_u64())
        .unwrap_or(50) as u8;

    let new_vol = (current_vol + 10).min(100);
    match client::player_volume(new_vol) {
        Ok(_) => notify(&format!("Volume: {}%", new_vol)),
        Err(e) => notify_error(&e.to_string()),
    }
}

/// Decrease volume by 10%
pub fn volume_down() {
    // Get current volume first
    let current_vol = client::player_status(false)
        .ok()
        .and_then(|v| v.get("payload")?.get("device")?.get("volume_percent")?.as_u64())
        .unwrap_or(50) as u8;

    let new_vol = current_vol.saturating_sub(10);
    match client::player_volume(new_vol) {
        Ok(_) => notify(&format!("Volume: {}%", new_vol)),
        Err(e) => notify_error(&e.to_string()),
    }
}

/// Set volume to specific level (0-100)
pub fn volume_set(percent: u8) {
    match client::player_volume(percent.min(100)) {
        Ok(_) => notify(&format!("Volume: {}%", percent)),
        Err(e) => notify_error(&e.to_string()),
    }
}

// ============================================================================
// Playback Modes
// ============================================================================

/// Toggle shuffle on/off
pub fn shuffle_toggle() {
    // Get current shuffle state
    let shuffle_on = client::player_status(false)
        .ok()
        .and_then(|v| v.get("payload")?.get("shuffle_state")?.as_bool())
        .unwrap_or(false);

    let new_state = if shuffle_on { "off" } else { "on" };
    match client::player_shuffle(new_state) {
        Ok(_) => notify(&format!("Shuffle: {}", new_state)),
        Err(e) => notify_error(&e.to_string()),
    }
}

/// Cycle through repeat modes: off -> track -> context -> off
pub fn repeat_cycle() {
    // Get current repeat state
    let repeat_state = client::player_status(false)
        .ok()
        .and_then(|v| v.get("payload")?.get("repeat_state")?.as_str().map(String::from))
        .unwrap_or_else(|| "off".to_string());

    let new_mode = match repeat_state.as_str() {
        "off" => "track",
        "track" => "context",
        _ => "off",
    };

    match client::player_repeat(new_mode) {
        Ok(_) => {
            let display = match new_mode {
                "off" => "Off",
                "track" => "Track",
                "context" => "Context",
                _ => new_mode,
            };
            notify(&format!("Repeat: {}", display));
        }
        Err(e) => notify_error(&e.to_string()),
    }
}

// ============================================================================
// Library
// ============================================================================

/// Like the current track (save to library)
pub fn like() {
    match client::library_save(None, true) {
        Ok(_) => notify("Added to Liked Songs"),
        Err(e) => notify_error(&e.to_string()),
    }
}

/// Unlike the current track (remove from library)
pub fn unlike() {
    match client::library_remove(None, true) {
        Ok(_) => notify("Removed from Liked Songs"),
        Err(e) => notify_error(&e.to_string()),
    }
}

// ============================================================================
// Info
// ============================================================================

/// Get current track info as a formatted string
pub fn current_track() -> String {
    match client::player_status(false) {
        Ok(val) => {
            if let Some(payload) = val.get("payload") {
                format_track_info(payload)
            } else {
                "No track playing".to_string()
            }
        }
        Err(e) => e.to_string(),
    }
}

/// Get current track URI
pub fn current_track_uri() -> String {
    match client::player_status(false) {
        Ok(val) => {
            val.get("payload")
                .and_then(|p| p.get("item"))
                .and_then(|i| i.get("uri"))
                .and_then(|u| u.as_str())
                .unwrap_or("")
                .to_string()
        }
        Err(_) => String::new(),
    }
}

// ============================================================================
// Setup
// ============================================================================

/// Setup function - configures keymaps and options
pub fn setup(use_keymaps: Option<bool>) {
    let use_keymaps = use_keymaps.unwrap_or(true);

    if use_keymaps {
        if let Err(e) = setup_keymaps() {
            notify_error(&format!("Failed to setup keymaps: {}", e));
            return;
        }
    }

    // Check daemon status on setup (only notify in interactive mode)
    if !crate::utils::is_headless() {
        if !client::Client::is_daemon_running() {
            notify_error("spotify-cli daemon not running. Start with: spotify-cli daemon start");
        } else {
            notify("Spotify plugin loaded");
        }
    }
}

/// Setup default keymaps
fn setup_keymaps() -> Result<(), String> {
    // Helper to set keymap
    let set_keymap = |key: &str, lua_fn: &str, desc: &str| -> Result<(), String> {
        let opts = api::opts::SetKeymapOpts::builder()
            .silent(true)
            .noremap(true)
            .desc(desc)
            .build();
        let cmd = format!("<cmd>lua require('spotify').{}()<cr>", lua_fn);
        api::set_keymap(api::types::Mode::Normal, key, &cmd, &opts)
            .map_err(|e| e.to_string())
    };

    // Player controls
    set_keymap("<leader>sp", "toggle", "Spotify: Play/Pause")?;
    set_keymap("<leader>sn", "next", "Spotify: Next track")?;
    set_keymap("<leader>sb", "previous", "Spotify: Previous track")?;
    set_keymap("<leader>si", "status", "Spotify: Show status")?;

    // Volume
    set_keymap("<leader>s+", "volume_up", "Spotify: Volume up")?;
    set_keymap("<leader>s-", "volume_down", "Spotify: Volume down")?;

    // Modes
    set_keymap("<leader>ss", "shuffle_toggle", "Spotify: Toggle shuffle")?;
    set_keymap("<leader>sr", "repeat_cycle", "Spotify: Cycle repeat")?;

    // Library
    set_keymap("<leader>sl", "like", "Spotify: Like track")?;

    // Metadata
    set_keymap("<leader>sm", "metadata", "Spotify: Show metadata/contents")?;

    // Pickers
    set_keymap("<leader>sq", "queue", "Spotify: Queue")?;
    set_keymap("<leader>sP", "playlists", "Spotify: Playlists")?;
    set_keymap("<leader>sd", "devices", "Spotify: Devices")?;
    set_keymap("<leader>sL", "library", "Spotify: Library")?;
    set_keymap("<leader>sI", "pins", "Spotify: Pins")?;
    set_keymap("<leader>sa", "add_to_playlist", "Spotify: Add to playlist")?;

    // Search by type
    set_keymap("<leader>s//", "search_all", "Spotify: Search all")?;
    set_keymap("<leader>s/t", "search_tracks", "Spotify: Search tracks")?;
    set_keymap("<leader>s/a", "search_albums", "Spotify: Search albums")?;
    set_keymap("<leader>s/r", "search_artists", "Spotify: Search artists")?;
    set_keymap("<leader>s/p", "search_playlists", "Spotify: Search playlists")?;
    set_keymap("<leader>s/s", "search_shows", "Spotify: Search shows")?;
    set_keymap("<leader>s/e", "search_episodes", "Spotify: Search episodes")?;
    set_keymap("<leader>s/b", "search_audiobooks", "Spotify: Search audiobooks")?;
    set_keymap("<leader>s/", "_search_prompt", "Spotify: Search (pick type)")?;

    Ok(())
}
