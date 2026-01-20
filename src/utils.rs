//! Shared utilities for the Spotify Neovim plugin

use nvim_oxi::api;

/// Check if Neovim is running in headless mode
pub fn is_headless() -> bool {
    // In headless mode, nvim_list_uis() returns an empty list
    api::list_uis().count() == 0
}

/// Notify the user with an info message
pub fn notify(msg: &str) {
    // Use vim.notify with proper escaping
    let escaped = msg.replace('\\', "\\\\").replace('"', "\\\"");
    let lua_code = format!(r#"lua vim.notify("{}", vim.log.levels.INFO, {{title = "Spotify"}})"#, escaped);
    let _ = api::command(&lua_code);
}

/// Notify the user with an error message
pub fn notify_error(msg: &str) {
    let escaped = msg.replace('\\', "\\\\").replace('"', "\\\"");
    let lua_code = format!(r#"lua vim.notify("{}", vim.log.levels.ERROR, {{title = "Spotify"}})"#, escaped);
    let _ = api::command(&lua_code);
}

/// Notify the user with a warning message
#[allow(dead_code)]
pub fn notify_warn(msg: &str) {
    let escaped = msg.replace('\\', "\\\\").replace('"', "\\\"");
    let lua_code = format!(r#"lua vim.notify("{}", vim.log.levels.WARN, {{title = "Spotify"}})"#, escaped);
    let _ = api::command(&lua_code);
}

/// Handle play errors with friendly messages
pub fn handle_play_error(e: &crate::error::SpotifyError) {
    let msg = e.to_string();
    if msg.contains("404") {
        notify_error("No active device. Use <leader>sd to select one.");
    } else if msg.contains("403") {
        notify_error("Playback restricted (may need Premium)");
    } else {
        notify_error(&format!("Playback failed: {}", msg));
    }
}

/// Try to activate a device if none is active, returns true if successful
pub fn ensure_active_device() -> bool {
    // Get devices
    if let Ok(result) = crate::client::player_devices() {
        if let Some(devices) = result.get("payload")
            .and_then(|p| p.get("devices"))
            .and_then(|d| d.as_array())
        {
            // Find first device (prefer already active one)
            let device_name = devices.iter()
                .find(|d| d.get("is_active").and_then(|a| a.as_bool()).unwrap_or(false))
                .or_else(|| devices.first())
                .and_then(|d| d.get("name"))
                .and_then(|n| n.as_str());

            if let Some(name) = device_name {
                if crate::client::player_transfer(name).is_ok() {
                    return true;
                }
            }
        }
    }
    false
}
