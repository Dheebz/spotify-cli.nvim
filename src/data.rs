//! Data fetching functions that return JSON for Lua to consume

use serde_json::{json, Value};
use crate::client;

/// Item structure for picker display
#[derive(serde::Serialize)]
pub struct PickerItem {
    pub display: String,
    pub id: String,
    pub item_type: String,
    pub secondary: Option<String>,
}

/// Get queue data as JSON
pub fn get_queue() -> String {
    let result = match client::queue_list() {
        Ok(r) => r,
        Err(e) => return json!({"error": e.to_string()}).to_string(),
    };

    let payload = match result.get("payload") {
        Some(p) => p,
        None => return json!({"items": []}).to_string(),
    };

    let mut items = Vec::new();
    let mut position = 0;

    // Currently playing
    if let Some(track) = payload.get("currently_playing") {
        if let Some(item) = parse_track(track, position, true) {
            items.push(item);
            position += 1;
        }
    }

    // Queue items
    if let Some(queue) = payload.get("queue").and_then(|q| q.as_array()) {
        for track in queue {
            if let Some(item) = parse_track(track, position, false) {
                items.push(item);
                position += 1;
            }
        }
    }

    json!({"items": items}).to_string()
}

/// Get search results as JSON
pub fn get_search(query: &str, search_type: &str) -> String {
    // Determine which types to search
    let types: Vec<&str> = if search_type == "all" {
        vec!["track", "album", "artist", "playlist", "show", "episode", "audiobook"]
    } else {
        vec![search_type]
    };

    let result = match client::search(query, types, Some(50)) {
        Ok(r) => r,
        Err(e) => return json!({"error": e.to_string()}).to_string(),
    };

    let payload = match result.get("payload") {
        Some(p) => p,
        None => return json!({"items": []}).to_string(),
    };

    // Results are nested under "spotify" key
    let spotify_results = payload.get("spotify").unwrap_or(payload);

    let items = if search_type == "all" {
        // Combine all results with type prefixes
        let mut all_items = Vec::new();
        all_items.extend(parse_tracks_with_icon(spotify_results));
        all_items.extend(parse_albums_with_icon(spotify_results));
        all_items.extend(parse_artists_with_icon(spotify_results));
        all_items.extend(parse_search_playlists_with_icon(spotify_results));
        all_items.extend(parse_shows(spotify_results));
        all_items.extend(parse_episodes(spotify_results));
        all_items.extend(parse_audiobooks(spotify_results));
        all_items
    } else {
        match search_type {
            "track" => parse_tracks(spotify_results),
            "album" => parse_albums(spotify_results),
            "artist" => parse_artists(spotify_results),
            "playlist" => parse_search_playlists(spotify_results),
            "show" => parse_shows(spotify_results),
            "episode" => parse_episodes(spotify_results),
            "audiobook" => parse_audiobooks(spotify_results),
            _ => Vec::new(),
        }
    };

    json!({"items": items, "search_type": search_type}).to_string()
}

/// Get current playback context info as JSON
pub fn get_context() -> String {
    let result = match client::player_status(false) {
        Ok(r) => r,
        Err(e) => return json!({"error": e.to_string()}).to_string(),
    };

    let payload = match result.get("payload") {
        Some(p) => p,
        None => return json!({"error": "No playback"}).to_string(),
    };

    // Get context URI (album, playlist, show, etc.)
    let context_uri = payload
        .get("context")
        .and_then(|c| c.get("uri"))
        .and_then(|u| u.as_str())
        .unwrap_or("");

    // Get item info
    let item = payload.get("item");
    let item_type = item
        .and_then(|i| i.get("type"))
        .and_then(|t| t.as_str())
        .unwrap_or("");
    let item_uri = item
        .and_then(|i| i.get("uri"))
        .and_then(|u| u.as_str())
        .unwrap_or("");
    let item_name = item
        .and_then(|i| i.get("name"))
        .and_then(|n| n.as_str())
        .unwrap_or("");

    // Get album URI for tracks
    let album_uri = item
        .and_then(|i| i.get("album"))
        .and_then(|a| a.get("uri"))
        .and_then(|u| u.as_str())
        .unwrap_or("");
    let album_name = item
        .and_then(|i| i.get("album"))
        .and_then(|a| a.get("name"))
        .and_then(|n| n.as_str())
        .unwrap_or("");

    // Get show URI for episodes
    let show_uri = item
        .and_then(|i| i.get("show"))
        .and_then(|s| s.get("uri"))
        .and_then(|u| u.as_str())
        .unwrap_or("");
    let show_name = item
        .and_then(|i| i.get("show"))
        .and_then(|s| s.get("name"))
        .and_then(|n| n.as_str())
        .unwrap_or("");

    json!({
        "context_uri": context_uri,
        "item_type": item_type,
        "item_uri": item_uri,
        "item_name": item_name,
        "album_uri": album_uri,
        "album_name": album_name,
        "show_uri": show_uri,
        "show_name": show_name,
    }).to_string()
}

/// Get album tracks as JSON
pub fn get_album_tracks(album_id: &str) -> String {
    let result = match client::album_tracks(album_id, Some(50)) {
        Ok(r) => r,
        Err(e) => return json!({"error": e.to_string()}).to_string(),
    };

    let payload = match result.get("payload") {
        Some(p) => p,
        None => return json!({"items": []}).to_string(),
    };

    let items = payload
        .get("items")
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .enumerate()
                .filter_map(|(idx, track)| {
                    let name = track.get("name")?.as_str()?;
                    let uri = track.get("uri")?.as_str()?;
                    let artists = get_artists(track);
                    let duration = track
                        .get("duration_ms")
                        .and_then(|d| d.as_u64())
                        .map(|ms| format!("{}:{:02}", ms / 60000, (ms % 60000) / 1000))
                        .unwrap_or_default();
                    let track_num = track
                        .get("track_number")
                        .and_then(|n| n.as_u64())
                        .unwrap_or((idx + 1) as u64);

                    Some(PickerItem {
                        display: format!("{}. {}", track_num, name),
                        id: uri.to_string(),
                        item_type: "track".to_string(),
                        secondary: Some(format_columns(&[&artists, &duration])),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    json!({"items": items}).to_string()
}

/// Get playlist tracks as JSON
pub fn get_playlist_tracks(playlist_id: &str) -> String {
    let result = match client::playlist_get(playlist_id) {
        Ok(r) => r,
        Err(e) => return json!({"error": e.to_string()}).to_string(),
    };

    let payload = match result.get("payload") {
        Some(p) => p,
        None => return json!({"items": []}).to_string(),
    };

    let items = payload
        .get("tracks")
        .and_then(|t| t.get("items"))
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .enumerate()
                .filter_map(|(idx, item)| {
                    let track = item.get("track")?;
                    let name = track.get("name")?.as_str()?;
                    let uri = track.get("uri")?.as_str()?;
                    let artists = get_artists(track);
                    let duration = track
                        .get("duration_ms")
                        .and_then(|d| d.as_u64())
                        .map(|ms| format!("{}:{:02}", ms / 60000, (ms % 60000) / 1000))
                        .unwrap_or_default();

                    Some(PickerItem {
                        display: format!("{}. {}", idx + 1, name),
                        id: uri.to_string(),
                        item_type: "track".to_string(),
                        secondary: Some(format_columns(&[&artists, &duration])),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    json!({"items": items}).to_string()
}

/// Get show episodes as JSON
pub fn get_show_episodes(show_id: &str) -> String {
    let result = match client::show_episodes(show_id, Some(50)) {
        Ok(r) => r,
        Err(e) => return json!({"error": e.to_string()}).to_string(),
    };

    let payload = match result.get("payload") {
        Some(p) => p,
        None => return json!({"items": []}).to_string(),
    };

    let items = payload
        .get("items")
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|episode| {
                    let name = episode.get("name")?.as_str()?;
                    let uri = episode.get("uri")?.as_str()?;
                    let duration = episode
                        .get("duration_ms")
                        .and_then(|d| d.as_u64())
                        .map(|ms| format!("{}m", ms / 60000))
                        .unwrap_or_default();
                    let release = episode
                        .get("release_date")
                        .and_then(|d| d.as_str())
                        .unwrap_or("");

                    Some(PickerItem {
                        display: format!("📻 {}", name),
                        id: uri.to_string(),
                        item_type: "episode".to_string(),
                        secondary: Some(format_columns(&[release, &duration])),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    json!({"items": items}).to_string()
}

/// Get audiobook chapters as JSON
pub fn get_audiobook_chapters(audiobook_id: &str) -> String {
    let result = match client::audiobook_chapters(audiobook_id, Some(50)) {
        Ok(r) => r,
        Err(e) => return json!({"error": e.to_string()}).to_string(),
    };

    let payload = match result.get("payload") {
        Some(p) => p,
        None => return json!({"items": []}).to_string(),
    };

    let items = payload
        .get("items")
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .enumerate()
                .filter_map(|(idx, chapter)| {
                    let name = chapter.get("name")?.as_str()?;
                    let uri = chapter.get("uri")?.as_str()?;
                    let duration = chapter
                        .get("duration_ms")
                        .and_then(|d| d.as_u64())
                        .map(|ms| format!("{}m", ms / 60000))
                        .unwrap_or_default();
                    let chapter_num = chapter
                        .get("chapter_number")
                        .and_then(|n| n.as_u64())
                        .unwrap_or((idx + 1) as u64);

                    Some(PickerItem {
                        display: format!("{}. {}", chapter_num, name),
                        id: uri.to_string(),
                        item_type: "chapter".to_string(),
                        secondary: Some(duration),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    json!({"items": items}).to_string()
}

/// Get user's playlists as JSON
pub fn get_playlists() -> String {
    let result = match client::playlist_list(Some(50), None) {
        Ok(r) => r,
        Err(e) => return json!({"error": e.to_string()}).to_string(),
    };

    let payload = match result.get("payload") {
        Some(p) => p,
        None => return json!({"items": []}).to_string(),
    };

    let items = payload
        .get("items")
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|playlist| {
                    let name = playlist.get("name")?.as_str()?;
                    let id = playlist.get("id")?.as_str()?;
                    let track_count = playlist
                        .get("tracks")
                        .and_then(|t| t.get("total"))
                        .and_then(|t| t.as_u64())
                        .map(|n| format!("{} tracks", n));

                    Some(PickerItem {
                        display: name.to_string(),
                        id: id.to_string(),
                        item_type: "playlist".to_string(),
                        secondary: track_count,
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    json!({"items": items}).to_string()
}

/// Get devices as JSON
pub fn get_devices() -> String {
    let result = match client::player_devices() {
        Ok(r) => r,
        Err(e) => return json!({"error": e.to_string()}).to_string(),
    };

    let payload = match result.get("payload") {
        Some(p) => p,
        None => return json!({"items": []}).to_string(),
    };

    let items = payload
        .get("devices")
        .and_then(|d| d.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|device| {
                    let name = device.get("name")?.as_str()?;
                    let _id = device.get("id")?.as_str()?;  // Not used, we pass name for transfer
                    let device_type = device.get("type")?.as_str().unwrap_or("Unknown");
                    let is_active = device.get("is_active").and_then(|a| a.as_bool()).unwrap_or(false);
                    let volume = device
                        .get("volume_percent")
                        .and_then(|v| v.as_u64())
                        .map(|v| format!("{}%", v));

                    let display = if is_active {
                        format!("[active] {}", name)
                    } else {
                        name.to_string()
                    };

                    Some(PickerItem {
                        display,
                        id: name.to_string(),  // Use name for transfer, not device ID
                        item_type: "device".to_string(),
                        secondary: Some(format!("{} {}", device_type, volume.unwrap_or_default())),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    json!({"items": items}).to_string()
}

/// Get liked songs as JSON
pub fn get_library() -> String {
    let result = match client::library_list(Some(50), None) {
        Ok(r) => r,
        Err(e) => return json!({"error": e.to_string()}).to_string(),
    };

    let payload = match result.get("payload") {
        Some(p) => p,
        None => return json!({"items": []}).to_string(),
    };

    let items = payload
        .get("items")
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let track = item.get("track")?;
                    let name = track.get("name")?.as_str()?;
                    let uri = track.get("uri")?.as_str()?;
                    let artists = track
                        .get("artists")
                        .and_then(|a| a.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                                .collect::<Vec<_>>()
                                .join(", ")
                        });

                    Some(PickerItem {
                        display: name.to_string(),
                        id: uri.to_string(),
                        item_type: "track".to_string(),
                        secondary: artists,
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    json!({"items": items}).to_string()
}

// Helper functions

fn parse_track(track: &Value, position: usize, is_current: bool) -> Option<PickerItem> {
    let name = track.get("name")?.as_str()?;
    let uri = track.get("uri")?.as_str()?;
    let artists = track
        .get("artists")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                .collect::<Vec<_>>()
                .join(", ")
        });

    let display = if is_current {
        format!("▶ {}", name)
    } else {
        name.to_string()
    };

    // Encode position in ID for queue skipping
    let id = format!("{}:{}", position, uri);

    Some(PickerItem {
        display,
        id,
        item_type: "track".to_string(),
        secondary: artists,
    })
}

fn parse_tracks(payload: &Value) -> Vec<PickerItem> {
    payload
        .get("tracks")
        .and_then(|t| t.get("items"))
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|track| {
                    let name = track.get("name")?.as_str()?;
                    let uri = track.get("uri")?.as_str()?;
                    let artists = get_artists(track);
                    let album = track.get("album")
                        .and_then(|a| a.get("name"))
                        .and_then(|n| n.as_str())
                        .unwrap_or("");
                    let year = get_year(track.get("album"));

                    // Track · Artist · Album · Year
                    let secondary = format_columns(&[&artists, album, &year]);

                    Some(PickerItem {
                        display: name.to_string(),
                        id: uri.to_string(),
                        item_type: "track".to_string(),
                        secondary: Some(secondary),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_albums(payload: &Value) -> Vec<PickerItem> {
    payload
        .get("albums")
        .and_then(|a| a.get("items"))
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|album| {
                    let name = album.get("name")?.as_str()?;
                    let uri = album.get("uri")?.as_str()?;
                    let artists = get_artists(album);
                    let year = get_year(Some(album));

                    // Album · Artist · Year
                    let secondary = format_columns(&[&artists, &year]);

                    Some(PickerItem {
                        display: name.to_string(),
                        id: uri.to_string(),
                        item_type: "album".to_string(),
                        secondary: Some(secondary),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_artists(payload: &Value) -> Vec<PickerItem> {
    payload
        .get("artists")
        .and_then(|a| a.get("items"))
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|artist| {
                    let name = artist.get("name")?.as_str()?;
                    let uri = artist.get("uri")?.as_str()?;

                    // Artist (just name, no secondary)
                    Some(PickerItem {
                        display: name.to_string(),
                        id: uri.to_string(),
                        item_type: "artist".to_string(),
                        secondary: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_search_playlists(payload: &Value) -> Vec<PickerItem> {
    payload
        .get("playlists")
        .and_then(|p| p.get("items"))
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|playlist| {
                    let name = playlist.get("name")?.as_str()?;
                    let uri = playlist.get("uri")?.as_str()?;
                    let owner = playlist
                        .get("owner")
                        .and_then(|o| o.get("display_name"))
                        .and_then(|n| n.as_str())
                        .unwrap_or("");

                    // Playlist · Owner
                    Some(PickerItem {
                        display: name.to_string(),
                        id: uri.to_string(),
                        item_type: "playlist".to_string(),
                        secondary: if owner.is_empty() { None } else { Some(owner.to_string()) },
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

// ============================================================================
// Helper functions
// ============================================================================

/// Extract artists as comma-separated string
fn get_artists(item: &Value) -> String {
    item.get("artists")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

/// Extract year from release_date (album or track's album)
fn get_year(album: Option<&Value>) -> String {
    album
        .and_then(|a| a.get("release_date"))
        .and_then(|d| d.as_str())
        .and_then(|d| d.split('-').next())
        .map(String::from)
        .unwrap_or_default()
}

/// Format multiple columns with consistent separator
fn format_columns(cols: &[&str]) -> String {
    cols.iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join("   ")
}

// ============================================================================
// With icon variants for "all" search (to distinguish types)
// ============================================================================

fn parse_tracks_with_icon(payload: &Value) -> Vec<PickerItem> {
    payload
        .get("tracks")
        .and_then(|t| t.get("items"))
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|track| {
                    let name = track.get("name")?.as_str()?;
                    let uri = track.get("uri")?.as_str()?;
                    let artists = get_artists(track);
                    let album = track.get("album")
                        .and_then(|a| a.get("name"))
                        .and_then(|n| n.as_str())
                        .unwrap_or("");
                    let year = get_year(track.get("album"));

                    Some(PickerItem {
                        display: format!("♪ {}", name),
                        id: uri.to_string(),
                        item_type: "track".to_string(),
                        secondary: Some(format_columns(&[&artists, album, &year])),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_albums_with_icon(payload: &Value) -> Vec<PickerItem> {
    payload
        .get("albums")
        .and_then(|a| a.get("items"))
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|album| {
                    let name = album.get("name")?.as_str()?;
                    let uri = album.get("uri")?.as_str()?;
                    let artists = get_artists(album);
                    let year = get_year(Some(album));

                    Some(PickerItem {
                        display: format!("◉ {}", name),
                        id: uri.to_string(),
                        item_type: "album".to_string(),
                        secondary: Some(format_columns(&[&artists, &year])),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_artists_with_icon(payload: &Value) -> Vec<PickerItem> {
    payload
        .get("artists")
        .and_then(|a| a.get("items"))
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|artist| {
                    let name = artist.get("name")?.as_str()?;
                    let uri = artist.get("uri")?.as_str()?;

                    Some(PickerItem {
                        display: format!("♫ {}", name),
                        id: uri.to_string(),
                        item_type: "artist".to_string(),
                        secondary: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_search_playlists_with_icon(payload: &Value) -> Vec<PickerItem> {
    payload
        .get("playlists")
        .and_then(|p| p.get("items"))
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|playlist| {
                    let name = playlist.get("name")?.as_str()?;
                    let uri = playlist.get("uri")?.as_str()?;
                    let owner = playlist
                        .get("owner")
                        .and_then(|o| o.get("display_name"))
                        .and_then(|n| n.as_str())
                        .unwrap_or("");

                    Some(PickerItem {
                        display: format!("☰ {}", name),
                        id: uri.to_string(),
                        item_type: "playlist".to_string(),
                        secondary: if owner.is_empty() { None } else { Some(owner.to_string()) },
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_shows(payload: &Value) -> Vec<PickerItem> {
    payload
        .get("shows")
        .and_then(|s| s.get("items"))
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|show| {
                    let name = show.get("name")?.as_str()?;
                    let uri = show.get("uri")?.as_str()?;

                    // Show (just name)
                    Some(PickerItem {
                        display: format!("🎙 {}", name),
                        id: uri.to_string(),
                        item_type: "show".to_string(),
                        secondary: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_episodes(payload: &Value) -> Vec<PickerItem> {
    payload
        .get("episodes")
        .and_then(|e| e.get("items"))
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|episode| {
                    let name = episode.get("name")?.as_str()?;
                    let uri = episode.get("uri")?.as_str()?;

                    // Get show name (try multiple paths)
                    let show_name = episode
                        .get("show")
                        .and_then(|s| s.get("name"))
                        .and_then(|n| n.as_str())
                        .or_else(|| episode.get("show_name").and_then(|n| n.as_str()))
                        .unwrap_or("");

                    // Get duration
                    let duration = episode
                        .get("duration_ms")
                        .and_then(|d| d.as_u64())
                        .map(|ms| format!("{}m", ms / 60000))
                        .unwrap_or_default();

                    // Episode   Show   Duration
                    let secondary = format_columns(&[show_name, &duration]);

                    Some(PickerItem {
                        display: format!("📻 {}", name),
                        id: uri.to_string(),
                        item_type: "episode".to_string(),
                        secondary: if secondary.is_empty() { None } else { Some(secondary) },
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_audiobooks(payload: &Value) -> Vec<PickerItem> {
    payload
        .get("audiobooks")
        .and_then(|a| a.get("items"))
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|book| {
                    let name = book.get("name")?.as_str()?;
                    let uri = book.get("uri")?.as_str()?;
                    let authors = book
                        .get("authors")
                        .and_then(|a| a.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                                .collect::<Vec<_>>()
                                .join(", ")
                        })
                        .unwrap_or_default();

                    // Audiobook · Author
                    Some(PickerItem {
                        display: format!("📖 {}", name),
                        id: uri.to_string(),
                        item_type: "audiobook".to_string(),
                        secondary: if authors.is_empty() { None } else { Some(authors) },
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Get pins as JSON
pub fn get_pins() -> String {
    let result = match client::pin_list(None) {
        Ok(r) => r,
        Err(e) => return json!({"error": e.to_string()}).to_string(),
    };

    let payload = match result.get("payload") {
        Some(p) => p,
        None => return json!({"items": []}).to_string(),
    };

    // Pins are in payload.pins array
    let items = payload
        .get("pins")
        .and_then(|p| p.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|pin| {
                    let alias = pin.get("alias")?.as_str()?;
                    let resource_type = pin.get("type")?.as_str()?;
                    let tags = pin
                        .get("tags")
                        .and_then(|t| t.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|t| t.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        })
                        .filter(|s| !s.is_empty());

                    // Type indicator without unicode icons (avoids Telescope highlight bugs)
                    let type_indicator = match resource_type {
                        "track" => "[track]",
                        "album" => "[album]",
                        "artist" => "[artist]",
                        "playlist" => "[playlist]",
                        "show" => "[show]",
                        "episode" => "[episode]",
                        "audiobook" => "[audiobook]",
                        _ => "[pin]",
                    };

                    // Put type at the end with tags
                    let secondary_text = match tags {
                        Some(t) => format!("{}  {}", type_indicator, t),
                        None => type_indicator.to_string(),
                    };

                    Some(PickerItem {
                        display: alias.to_string(),
                        id: alias.to_string(),
                        item_type: resource_type.to_string(),
                        secondary: Some(secondary_text),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    json!({"items": items}).to_string()
}
