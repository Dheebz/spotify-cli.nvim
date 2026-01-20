//! Spotify Neovim Plugin
//!
//! Control Spotify from Neovim via spotify-cli daemon RPC.

mod client;
mod commands;
mod data;
mod error;
mod utils;

use nvim_oxi as oxi;
use nvim_oxi::Function;

/// Plugin initialization - exports all Lua-callable functions
#[oxi::plugin]
fn spotify_native() -> oxi::Result<oxi::Dictionary> {
    // Build the module table with all exported functions
    let mut module = oxi::Dictionary::new();

    // =========================================================================
    // Player controls
    // =========================================================================
    module.insert("play", Function::<Option<String>, ()>::from_fn(commands::play));
    module.insert("pause", Function::<(), ()>::from_fn(|()| commands::pause()));
    module.insert("toggle", Function::<(), ()>::from_fn(|()| commands::toggle()));
    module.insert("next", Function::<(), ()>::from_fn(|()| commands::next()));
    module.insert("previous", Function::<(), ()>::from_fn(|()| commands::previous()));
    module.insert("status", Function::<(), String>::from_fn(|()| commands::status()));

    // =========================================================================
    // Volume controls
    // =========================================================================
    module.insert("volume_up", Function::<(), ()>::from_fn(|()| commands::volume_up()));
    module.insert("volume_down", Function::<(), ()>::from_fn(|()| commands::volume_down()));
    module.insert("volume_set", Function::<u8, ()>::from_fn(commands::volume_set));

    // =========================================================================
    // Playback modes
    // =========================================================================
    module.insert("shuffle_toggle", Function::<(), ()>::from_fn(|()| commands::shuffle_toggle()));
    module.insert("repeat_cycle", Function::<(), ()>::from_fn(|()| commands::repeat_cycle()));

    // =========================================================================
    // Library
    // =========================================================================
    module.insert("like", Function::<(), ()>::from_fn(|()| commands::like()));
    module.insert("unlike", Function::<(), ()>::from_fn(|()| commands::unlike()));

    // =========================================================================
    // Info
    // =========================================================================
    module.insert("current_track", Function::<(), String>::from_fn(|()| commands::current_track()));
    module.insert("current_track_uri", Function::<(), String>::from_fn(|()| commands::current_track_uri()));
    module.insert("get_user_id", Function::<(), String>::from_fn(|()| {
        match client::user_me() {
            Ok(val) => val.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            Err(_) => String::new(),
        }
    }));

    // =========================================================================
    // Data fetching (returns JSON for Lua to use with vim.ui.select)
    // =========================================================================
    module.insert("get_queue", Function::<(), String>::from_fn(|()| data::get_queue()));
    module.insert("get_search", Function::<(String, String), String>::from_fn(|(query, search_type)| {
        data::get_search(&query, &search_type)
    }));
    module.insert("get_playlists", Function::<(), String>::from_fn(|()| data::get_playlists()));
    module.insert("get_devices", Function::<(), String>::from_fn(|()| data::get_devices()));
    module.insert("get_library", Function::<(), String>::from_fn(|()| data::get_library()));

    // Metadata functions
    module.insert("get_context", Function::<(), String>::from_fn(|()| data::get_context()));
    module.insert("get_album_tracks", Function::<String, String>::from_fn(|id| {
        data::get_album_tracks(&id)
    }));
    module.insert("get_playlist_tracks", Function::<String, String>::from_fn(|id| {
        data::get_playlist_tracks(&id)
    }));
    module.insert("get_show_episodes", Function::<String, String>::from_fn(|id| {
        data::get_show_episodes(&id)
    }));
    module.insert("get_audiobook_chapters", Function::<String, String>::from_fn(|id| {
        data::get_audiobook_chapters(&id)
    }));

    // Pins
    module.insert("get_pins", Function::<(), String>::from_fn(|()| data::get_pins()));
    module.insert("play_pin", Function::<String, ()>::from_fn(|alias| {
        match client::player_play_pin(&alias) {
            Ok(_) => utils::notify(&format!("▶ {}", alias)),
            Err(e) if e.to_string().contains("404") => {
                if utils::ensure_active_device() {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    match client::player_play_pin(&alias) {
                        Ok(_) => utils::notify(&format!("▶ {}", alias)),
                        Err(e2) => utils::handle_play_error(&e2),
                    }
                } else {
                    utils::handle_play_error(&e);
                }
            }
            Err(e) => utils::handle_play_error(&e),
        }
    }));
    module.insert("pin_add", Function::<(String, String, String), ()>::from_fn(|(resource_type, id, alias)| {
        match client::pin_add(&resource_type, &id, &alias, None) {
            Ok(_) => utils::notify(&format!("📌 Pinned: {}", alias)),
            Err(e) => utils::notify_error(&format!("Failed to pin: {}", e)),
        }
    }));
    module.insert("pin_remove", Function::<String, ()>::from_fn(|alias| {
        match client::pin_remove(&alias) {
            Ok(_) => utils::notify(&format!("Unpinned: {}", alias)),
            Err(e) => utils::notify_error(&format!("Failed to unpin: {}", e)),
        }
    }));

    // =========================================================================
    // Actions (called after vim.ui.select selection)
    // =========================================================================
    module.insert("play_uri", Function::<String, ()>::from_fn(|uri| {
        match client::player_play(Some(&uri)) {
            Ok(_) => {}
            Err(e) if e.to_string().contains("404") => {
                // Try to activate device and retry
                if utils::ensure_active_device() {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    if let Err(e2) = client::player_play(Some(&uri)) {
                        utils::handle_play_error(&e2);
                    }
                } else {
                    utils::handle_play_error(&e);
                }
            }
            Err(e) => utils::handle_play_error(&e),
        }
    }));
    module.insert("play_in_context", Function::<(String, String), ()>::from_fn(|(context_uri, offset_uri)| {
        match client::player_play_in_context(&context_uri, &offset_uri) {
            Ok(_) => {}
            Err(e) if e.to_string().contains("404") => {
                if utils::ensure_active_device() {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    if let Err(e2) = client::player_play_in_context(&context_uri, &offset_uri) {
                        utils::handle_play_error(&e2);
                    }
                } else {
                    utils::handle_play_error(&e);
                }
            }
            Err(e) => utils::handle_play_error(&e),
        }
    }));
    module.insert("queue_skip_to", Function::<usize, ()>::from_fn(|skips| {
        for i in 0..skips {
            if let Err(e) = client::player_next() {
                utils::notify_error(&format!("Failed to skip: {}", e));
                return;
            }
            if i < skips - 1 {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(125));
        if let Ok(val) = client::player_status(false) {
            if let Some(payload) = val.get("payload") {
                if let Some(track) = payload.get("item") {
                    let name = track.get("name").and_then(|v| v.as_str()).unwrap_or("Unknown");
                    utils::notify(&format!("▶ {}", name));
                }
            }
        }
    }));
    module.insert("transfer_playback", Function::<String, ()>::from_fn(|device_name| {
        if let Err(e) = client::player_transfer(&device_name) {
            utils::notify_error(&format!("Failed to transfer: {}", e));
        } else {
            utils::notify(&format!("Playing on: {}", device_name));
        }
    }));
    module.insert("add_to_queue", Function::<String, ()>::from_fn(|uri| {
        if let Err(e) = client::queue_add(&uri) {
            utils::notify_error(&format!("Failed to add to queue: {}", e));
        } else {
            utils::notify("Added to queue");
        }
    }));
    module.insert("playlist_add_track", Function::<(String, String), ()>::from_fn(|(playlist_id, track_uri)| {
        if let Err(e) = client::playlist_add(&playlist_id, vec![&track_uri]) {
            utils::notify_error(&format!("Failed to add: {}", e));
        } else {
            utils::notify("Added to playlist");
        }
    }));
    module.insert("remove_from_library", Function::<String, ()>::from_fn(|uri| {
        let id = uri.split(':').next_back().unwrap_or(&uri);
        if let Err(e) = client::library_remove(Some(vec![id]), false) {
            utils::notify_error(&format!("Failed to remove: {}", e));
        } else {
            utils::notify("Removed from library");
        }
    }));

    // =========================================================================
    // Setup
    // =========================================================================
    module.insert("setup", Function::<(Option<bool>,), ()>::from_fn(|(use_keymaps,)| commands::setup(use_keymaps)));

    Ok(module)
}
