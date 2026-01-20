# spotify.nvim

A Neovim plugin for controlling Spotify directly from your editor. Built on top of [spotify-cli](https://github.com/Dheebz/spotify-cli).

## Requirements

- Neovim 0.10+
- [spotify-cli](https://github.com/Dheebz/spotify-cli) daemon running
- Spotify Premium account (required for playback control)
- Optional: [telescope.nvim](https://github.com/nvim-telescope/telescope.nvim) for enhanced picker UI

## Installation

### Step 1: Install spotify-cli

The plugin requires `spotify-cli` to be installed and its daemon running. Choose one of the following methods:

#### Option A: Install from crates.io (Recommended)

```bash
cargo install spotify-cli
```

#### Option B: Build from source

```bash
git clone https://github.com/Dheebz/spotify-cli.git
cd spotify-cli
cargo build --release
# Binary will be at ./target/release/spotify-cli
# Move it to a directory in your PATH
cp ./target/release/spotify-cli ~/.local/bin/
```

#### Option C: Download pre-built binaries

Download the latest release for your platform from the [GitHub releases page](https://github.com/Dheebz/spotify-cli/releases).

### Step 2: Authenticate with Spotify

Before using the plugin, you need to set up Spotify API credentials:

#### 1. Create a Spotify Developer Application

1. Go to the [Spotify Developer Dashboard](https://developer.spotify.com/dashboard)
2. Log in with your Spotify account
3. Click **Create App**
4. Fill in the details:
   - **App name**: Any name (e.g., "spotify-cli")
   - **App description**: Any description
   - **Redirect URI**: `http://localhost:8888/callback`
5. Check the **Web API** checkbox
6. Accept the terms and click **Save**
7. Click on your new app, then **Settings**
8. Note your **Client ID** and **Client Secret**

#### 2. Configure spotify-cli

Create the config file at `~/.config/spotify-cli/config.toml`:

```toml
[auth]
client_id = "your_client_id_here"
client_secret = "your_client_secret_here"
```

#### 3. Authenticate

Run the following command to authenticate:

```bash
spotify-cli auth login
```

This will open your browser for Spotify authorization. After granting access, you'll be redirected back and authentication will be complete.

#### 4. Start the daemon

The plugin communicates with Spotify through the spotify-cli daemon:

```bash
spotify-cli daemon start
```

You may want to add this to your shell startup file or system services.

### Step 3: Install the Neovim Plugin

#### Using lazy.nvim

```lua
{
  "Dheebz/spotify-cli_nvim",
  build = "cargo build --release",
  config = function()
    require("spotify").setup()
  end,
}
```

#### Using packer.nvim

```lua
use {
  "Dheebz/spotify-cli_nvim",
  run = "cargo build --release",
  config = function()
    require("spotify").setup()
  end,
}
```

#### Manual Installation

```bash
git clone https://github.com/Dheebz/spotify-cli_nvim.git ~/.local/share/nvim/site/pack/plugins/start/spotify-cli_nvim
cd ~/.local/share/nvim/site/pack/plugins/start/spotify-cli_nvim
cargo build --release
```

## Configuration

### Basic Setup

```lua
require("spotify").setup({
  keymaps = true,  -- Enable default keybindings (default: true)
})
```

### Without Default Keybindings

```lua
require("spotify").setup({
  keymaps = false,
})

-- Define your own keybindings
vim.keymap.set("n", "<leader>pp", require("spotify").toggle, { desc = "Spotify: Play/Pause" })
vim.keymap.set("n", "<leader>pn", require("spotify").next, { desc = "Spotify: Next" })
-- etc.
```

### Statusline Integration

Add Spotify track info to your statusline:

```lua
-- For lualine.nvim
require("lualine").setup({
  sections = {
    lualine_x = {
      {
        function()
          return require("spotify").statusline.get()
        end,
        cond = function()
          return require("spotify").statusline.is_active()
        end,
      },
    },
  },
})
```

## Default Keybindings

All keybindings use `<leader>s` as the prefix.

### Playback Controls

| Keybind | Action |
|---------|--------|
| `<leader>sp` | Play/Pause toggle |
| `<leader>sn` | Next track |
| `<leader>sb` | Previous track |
| `<leader>si` | Show playback status |

### Volume

| Keybind | Action |
|---------|--------|
| `<leader>s+` | Volume up (10%) |
| `<leader>s-` | Volume down (10%) |

### Playback Modes

| Keybind | Action |
|---------|--------|
| `<leader>ss` | Toggle shuffle |
| `<leader>sr` | Cycle repeat mode (off -> track -> context) |

### Library

| Keybind | Action |
|---------|--------|
| `<leader>sl` | Like current track |
| `<leader>sm` | Show metadata/contents of current context |

### Pickers

| Keybind | Action |
|---------|--------|
| `<leader>sq` | Show queue |
| `<leader>sP` | Show playlists |
| `<leader>sd` | Show devices |
| `<leader>sL` | Show Liked Songs |
| `<leader>sI` | Show pins |
| `<leader>sa` | Add current track to playlist |

### Search

| Keybind | Action |
|---------|--------|
| `<leader>s/` | Search with type picker |
| `<leader>s//` | Search all types |
| `<leader>s/t` | Search tracks |
| `<leader>s/a` | Search albums |
| `<leader>s/r` | Search artists |
| `<leader>s/p` | Search playlists |
| `<leader>s/s` | Search shows/podcasts |
| `<leader>s/e` | Search episodes |
| `<leader>s/b` | Search audiobooks |

## Commands

The plugin also provides a `:Spotify` command:

```vim
:Spotify play [uri]      " Resume playback or play a specific URI
:Spotify pause           " Pause playback
:Spotify toggle          " Play/Pause toggle
:Spotify next            " Next track
:Spotify prev            " Previous track
:Spotify status          " Show playback status
:Spotify volume [0-100]  " Set volume
:Spotify volume+         " Volume up
:Spotify volume-         " Volume down
:Spotify shuffle         " Toggle shuffle
:Spotify repeat          " Cycle repeat mode
:Spotify like            " Like current track
:Spotify unlike          " Unlike current track
:Spotify search [query]  " Search Spotify
:Spotify queue           " Show queue
:Spotify playlists       " Show playlists
:Spotify devices         " Show/select devices
:Spotify library         " Show Liked Songs
:Spotify pins            " Show pinned items
:Spotify pin             " Pin current track
:Spotify unpin           " Remove a pin
:Spotify add             " Add to playlist
:Spotify help            " Show help
```

## Lua API

All functions are available via `require("spotify")`:

```lua
local spotify = require("spotify")

-- Playback
spotify.play(uri)       -- Play URI or resume
spotify.pause()         -- Pause
spotify.toggle()        -- Play/Pause toggle
spotify.next()          -- Next track
spotify.previous()      -- Previous track
spotify.status()        -- Show status notification

-- Volume
spotify.volume_up()     -- +10%
spotify.volume_down()   -- -10%
spotify.volume_set(50)  -- Set to 50%

-- Modes
spotify.shuffle_toggle()
spotify.repeat_cycle()

-- Library
spotify.like()
spotify.unlike()

-- Pickers
spotify.queue()
spotify.playlists()
spotify.devices()
spotify.library()
spotify.metadata()

-- Search
spotify.search(query, type)  -- type: "track", "album", "artist", "playlist", etc.
spotify.search_all()
spotify.search_tracks()
spotify.search_albums()
spotify.search_artists()
spotify.search_playlists()

-- Pins
spotify.pins()
spotify.pin_current()
spotify.unpin()

-- Track info
spotify.current_track()      -- Returns "Track - Artist"
spotify.current_track_uri()  -- Returns Spotify URI

-- Statusline
spotify.statusline.get()       -- Get track info string
spotify.statusline.is_active() -- Check if playing
```

## Troubleshooting

### "Daemon not running" error

Make sure the spotify-cli daemon is running:

```bash
spotify-cli daemon start
```

### "No active device" error

Ensure Spotify is open on at least one device. Use `<leader>sd` or `:Spotify devices` to select a device.

### Authentication issues

Re-authenticate with:

```bash
spotify-cli auth login
```

### Playback control not working

Spotify Premium is required for playback control features. Free accounts can only view status and search.

## License

MIT OR Apache-2.0
