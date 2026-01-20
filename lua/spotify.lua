-- Spotify Neovim Plugin
-- Lua loader for the Rust shared library
---@diagnostic disable: undefined-global

local M = {}

-- Load the Rust library
local function load_lib()
  -- Check for library in plugin directory
  local script_path = debug.getinfo(1, "S").source:sub(2)
  local plugin_dir = vim.fn.fnamemodify(script_path, ":h:h")

  -- Possible locations for the library (Lua looks for .so files)
  local search_paths = {
    plugin_dir .. "/target/release/?.so",
    plugin_dir .. "/target/debug/?.so",
    plugin_dir .. "/?.so",
  }

  -- Add paths to cpath
  for _, path in ipairs(search_paths) do
    if not package.cpath:find(path, 1, true) then
      package.cpath = package.cpath .. ";" .. path
    end
  end

  -- Try to load the Rust library (exports as spotify_native)
  local ok, native = pcall(require, "spotify_native")
  if ok then
    return native
  end

  error("Could not load spotify-nvim library. Make sure to build with: cargo build --release\nThen create symlink: cd target/release && ln -sf libspotify_nvim.dylib spotify_native.so")
end

-- Initialize the module
local lib = nil

local function ensure_loaded()
  if lib == nil then
    lib = load_lib()
  end
  return lib
end

-- ============================================================================
-- Setup
-- ============================================================================

function M.setup(opts)
  local l = ensure_loaded()
  -- Convert opts table to boolean for keymaps
  local use_keymaps = true
  if opts and opts.keymaps ~= nil then
    use_keymaps = opts.keymaps
  end
  l.setup(use_keymaps)

  -- Register :Spotify command
  vim.api.nvim_create_user_command("Spotify", function(cmd_opts)
    local args = vim.split(cmd_opts.args, "%s+")
    local subcmd = args[1] or ""
    local arg = args[2]

    local commands = {
      play = function() M.play(arg) end,
      pause = function() M.pause() end,
      toggle = function() M.toggle() end,
      next = function() M.next() end,
      prev = function() M.previous() end,
      previous = function() M.previous() end,
      status = function() M.status() end,
      volume = function()
        if arg then M.volume_set(tonumber(arg)) else print("Usage: :Spotify volume <0-100>") end
      end,
      ["volume+"] = function() M.volume_up() end,
      ["volume-"] = function() M.volume_down() end,
      shuffle = function() M.shuffle_toggle() end,
      ["repeat"] = function() M.repeat_cycle() end,
      like = function() M.like() end,
      unlike = function() M.unlike() end,
      search = function()
        if arg then
          M.search(table.concat(args, " ", 2), nil)
        else
          M._search_prompt()
        end
      end,
      queue = function() M.queue() end,
      playlists = function() M.playlists() end,
      devices = function() M.devices() end,
      library = function() M.library() end,
      pins = function() M.pins() end,
      pin = function() M.pin_current() end,
      unpin = function() M.unpin() end,
      add = function() M.add_to_playlist(arg) end,
    }

    if subcmd == "" or subcmd == "help" then
      print("Spotify: play, pause, toggle, next, prev, status, volume <n>/+/-, shuffle, repeat, like, unlike, search, queue, playlists, devices, library, pins, pin, unpin, add")
    elseif commands[subcmd] then
      commands[subcmd]()
    else
      print("Unknown command: " .. subcmd .. ". Use :Spotify help")
    end
  end, {
    nargs = "*",
    complete = function(_, line)
      local cmds = {"play", "pause", "toggle", "next", "prev", "status", "volume", "volume+", "volume-", "shuffle", "repeat", "like", "unlike", "search", "queue", "playlists", "devices", "library", "pins", "pin", "unpin", "add", "help"}
      local args = vim.split(line, "%s+")
      if #args <= 2 then
        return vim.tbl_filter(function(c) return c:find(args[2] or "", 1, true) == 1 end, cmds)
      end
      return {}
    end,
  })
end

-- ============================================================================
-- Player Controls
-- ============================================================================

function M.play(uri)
  ensure_loaded().play(uri)
end

function M.pause()
  ensure_loaded().pause()
end

function M.toggle()
  ensure_loaded().toggle()
end

function M.next()
  ensure_loaded().next()
end

function M.previous()
  ensure_loaded().previous()
end

function M.status()
  return ensure_loaded().status()
end

-- ============================================================================
-- Volume
-- ============================================================================

function M.volume_up()
  ensure_loaded().volume_up()
end

function M.volume_down()
  ensure_loaded().volume_down()
end

function M.volume_set(percent)
  ensure_loaded().volume_set(percent)
end

-- ============================================================================
-- Playback Modes
-- ============================================================================

function M.shuffle_toggle()
  ensure_loaded().shuffle_toggle()
end

function M.repeat_cycle()
  ensure_loaded().repeat_cycle()
end

-- ============================================================================
-- Library
-- ============================================================================

function M.like()
  ensure_loaded().like()
end

function M.unlike()
  ensure_loaded().unlike()
end

-- ============================================================================
-- Info
-- ============================================================================

function M.current_track()
  return ensure_loaded().current_track()
end

-- ============================================================================
-- Pickers (Telescope if available, fallback to vim.ui.select)
-- ============================================================================

local has_telescope = pcall(require, "telescope")
local pickers, finders, conf, actions, action_state, themes
if has_telescope then
  pickers = require("telescope.pickers")
  finders = require("telescope.finders")
  conf = require("telescope.config").values
  actions = require("telescope.actions")
  action_state = require("telescope.actions.state")
  themes = require("telescope.themes")
end

-- Helper to format item for display (table-like with spacing)
local function format_item(item)
  local display = item.display or ""
  local secondary = item.secondary
  -- Handle nil/userdata from JSON null
  if type(secondary) == "string" and secondary ~= "" then
    return string.format("%s   %s", display, secondary)
  end
  return display
end

-- Helper to parse JSON from Rust
local function parse_json(json_str)
  local ok, data = pcall(vim.json.decode, json_str)
  if not ok or data.error then
    vim.notify(data and data.error or "Failed to parse data", vim.log.levels.ERROR)
    return nil
  end
  return data
end

-- Helper to strip icon prefix from display name
local function strip_icon(display)
  return display:gsub("^[♪◉♫☰🎙📻📖✦📌▶] ", "")
end

-- Floating input helper
local function floating_input(opts, on_submit)
  local buf = vim.api.nvim_create_buf(false, true)
  local width = opts.width or 40
  local height = 1

  local ui = vim.api.nvim_list_uis()[1]
  local row = math.floor((ui.height - height) / 2) - 2
  local col = math.floor((ui.width - width) / 2)

  local win = vim.api.nvim_open_win(buf, true, {
    relative = "editor",
    width = width,
    height = height,
    row = row,
    col = col,
    style = "minimal",
    border = "rounded",
    title = " " .. (opts.prompt or "Input") .. " ",
    title_pos = "center",
  })

  vim.cmd("startinsert")

  -- Submit on Enter
  vim.keymap.set("i", "<CR>", function()
    local text = vim.api.nvim_buf_get_lines(buf, 0, 1, false)[1]
    vim.api.nvim_win_close(win, true)
    vim.cmd("stopinsert")
    if text and text ~= "" then
      on_submit(text)
    end
  end, { buffer = buf })

  -- Cancel on Escape
  vim.keymap.set({ "i", "n" }, "<Esc>", function()
    vim.api.nvim_win_close(win, true)
    vim.cmd("stopinsert")
  end, { buffer = buf })
end

-- Telescope picker helper (dropdown theme)
local function telescope_select(items, opts, on_select)
  if not has_telescope then
    -- Fallback to vim.ui.select
    vim.ui.select(items, {
      prompt = opts.prompt,
      format_item = format_item,
    }, on_select)
    return
  end

  pickers.new(themes.get_dropdown({
    layout_config = {
      width = 0.6,
      height = 0.5,
    },
    borderchars = {
      { "─", "│", "─", "│", "╭", "╮", "╯", "╰" },
      prompt = { "─", "│", " ", "│", "╭", "╮", "│", "│" },
      results = { "─", "│", "─", "│", "├", "┤", "╯", "╰" },
      preview = { "─", "│", "─", "│", "╭", "╮", "╯", "╰" },
    },
  }), {
    prompt_title = opts.prompt or "Spotify",
    finder = finders.new_table({
      results = items,
      entry_maker = function(item)
        local secondary = type(item.secondary) == "string" and item.secondary or ""
        return {
          value = item,
          display = format_item(item),
          ordinal = (item.display or "") .. " " .. secondary,
        }
      end,
    }),
    sorter = conf.generic_sorter({}),
    attach_mappings = function(prompt_bufnr)
      actions.select_default:replace(function()
        actions.close(prompt_bufnr)
        local selection = action_state.get_selected_entry()
        if selection then
          on_select(selection.value)
        end
      end)
      return true
    end,
  }):find()
end

function M.search(query, search_type)
  local l = ensure_loaded()
  local data = parse_json(l.get_search(query, search_type or "all"))
  if not data or #data.items == 0 then
    vim.notify("No results found", vim.log.levels.INFO)
    return
  end

  telescope_select(data.items, { prompt = "♪ " .. query }, function(item)
    l.play_uri(item.id)
    vim.notify("▶ " .. strip_icon(item.display), vim.log.levels.INFO)
  end)
end

function M.queue()
  local l = ensure_loaded()
  local data = parse_json(l.get_queue())
  if not data or #data.items == 0 then
    vim.notify("Queue is empty", vim.log.levels.INFO)
    return
  end

  telescope_select(data.items, { prompt = "♪ Queue" }, function(item)
    -- Parse position from ID (format: "position:uri")
    local pos = tonumber(item.id:match("^(%d+):"))
    if pos and pos > 0 then
      l.queue_skip_to(pos)
    end
  end)
end

function M.playlists()
  local l = ensure_loaded()
  local data = parse_json(l.get_playlists())
  if not data or #data.items == 0 then
    vim.notify("No playlists found", vim.log.levels.INFO)
    return
  end

  telescope_select(data.items, { prompt = "☰ Playlists" }, function(item)
    l.play_uri("spotify:playlist:" .. item.id)
    vim.notify("▶ " .. item.display, vim.log.levels.INFO)
  end)
end

function M.devices()
  local l = ensure_loaded()
  local data = parse_json(l.get_devices())
  if not data or #data.items == 0 then
    vim.notify("No devices found", vim.log.levels.INFO)
    return
  end

  telescope_select(data.items, { prompt = "Devices" }, function(item)
    l.transfer_playback(item.id)  -- id contains the clean device name
  end)
end

function M.library()
  local l = ensure_loaded()
  local data = parse_json(l.get_library())
  if not data or #data.items == 0 then
    vim.notify("Library is empty", vim.log.levels.INFO)
    return
  end

  -- Get user ID for collection context URI
  local user_id = l.get_user_id()
  local collection_uri = user_id ~= "" and ("spotify:user:" .. user_id .. ":collection") or nil

  telescope_select(data.items, { prompt = "♥ Liked Songs" }, function(item)
    if collection_uri then
      l.play_in_context(collection_uri, item.id)
    else
      l.play_uri(item.id)
    end
    vim.notify("▶ " .. item.display, vim.log.levels.INFO)
  end)
end

function M.pins()
  local l = ensure_loaded()
  local data = parse_json(l.get_pins())
  if not data or #data.items == 0 then
    vim.notify("No pins found", vim.log.levels.INFO)
    return
  end

  telescope_select(data.items, { prompt = "Pins" }, function(item)
    l.play_pin(item.id)
  end)
end

function M.pin_current()
  local l = ensure_loaded()
  local uri = l.current_track_uri()
  if uri == "" then
    vim.notify("No track playing", vim.log.levels.ERROR)
    return
  end

  floating_input({ prompt = "📌 Pin as", width = 40 }, function(alias)
    if alias and alias ~= "" then
      l.pin_add("track", uri, alias)
    end
  end)
end

function M.unpin()
  local l = ensure_loaded()
  local data = parse_json(l.get_pins())
  if not data or #data.items == 0 then
    vim.notify("No pins to remove", vim.log.levels.INFO)
    return
  end

  telescope_select(data.items, { prompt = "Unpin" }, function(item)
    l.pin_remove(item.id)
  end)
end

-- ============================================================================
-- Metadata (show contents of what's playing)
-- ============================================================================

function M.metadata()
  local l = ensure_loaded()
  local ctx = parse_json(l.get_context())
  if not ctx or ctx.error then
    vim.notify(ctx and ctx.error or "No playback", vim.log.levels.ERROR)
    return
  end

  local context_uri = ctx.context_uri or ""
  local item_type = ctx.item_type or ""

  -- Determine what to show based on context
  local data, prompt, play_context_uri

  -- Extract ID from URI (spotify:type:id)
  local function extract_id(uri)
    return uri:match("spotify:[^:]+:(.+)") or uri
  end

  if context_uri:match("spotify:playlist:") then
    -- Playing from a playlist
    local id = extract_id(context_uri)
    data = parse_json(l.get_playlist_tracks(id))
    prompt = "☰ Playlist Tracks"
    play_context_uri = context_uri
  elseif context_uri:match("spotify:album:") or (ctx.album_uri and ctx.album_uri ~= "") then
    -- Playing from an album
    local album_uri = ctx.album_uri ~= "" and ctx.album_uri or context_uri
    local id = extract_id(album_uri)
    data = parse_json(l.get_album_tracks(id))
    prompt = "◉ " .. (ctx.album_name ~= "" and ctx.album_name or "Album Tracks")
    play_context_uri = album_uri
  elseif context_uri:match("spotify:show:") or (ctx.show_uri and ctx.show_uri ~= "") then
    -- Playing from a show/podcast
    local show_uri = ctx.show_uri ~= "" and ctx.show_uri or context_uri
    local id = extract_id(show_uri)
    data = parse_json(l.get_show_episodes(id))
    prompt = "🎙 " .. (ctx.show_name ~= "" and ctx.show_name or "Show Episodes")
    play_context_uri = show_uri
  elseif item_type == "episode" and ctx.show_uri ~= "" then
    -- Currently playing an episode
    local id = extract_id(ctx.show_uri)
    data = parse_json(l.get_show_episodes(id))
    prompt = "🎙 " .. (ctx.show_name ~= "" and ctx.show_name or "Show Episodes")
    play_context_uri = ctx.show_uri
  elseif item_type == "track" and ctx.album_uri ~= "" then
    -- Currently playing a track, show album
    local id = extract_id(ctx.album_uri)
    data = parse_json(l.get_album_tracks(id))
    prompt = "◉ " .. (ctx.album_name ~= "" and ctx.album_name or "Album Tracks")
    play_context_uri = ctx.album_uri
  else
    vim.notify("Cannot get metadata for current playback", vim.log.levels.INFO)
    return
  end

  if not data or not data.items or #data.items == 0 then
    vim.notify("No items found", vim.log.levels.INFO)
    return
  end

  telescope_select(data.items, { prompt = prompt }, function(item)
    if play_context_uri then
      l.play_in_context(play_context_uri, item.id)
    else
      l.play_uri(item.id)
    end
    vim.notify("▶ " .. strip_icon(item.display or ""), vim.log.levels.INFO)
  end)
end

function M.add_to_playlist(track_uri)
  local l = ensure_loaded()

  -- If no URI provided, get current track URI
  local uri = track_uri
  if not uri then
    uri = l.current_track_uri()
    if uri == "" then
      vim.notify("No track playing", vim.log.levels.ERROR)
      return
    end
  end

  local data = parse_json(l.get_playlists())
  if not data or #data.items == 0 then
    vim.notify("No playlists found", vim.log.levels.INFO)
    return
  end

  local track_name = l.current_track()

  telescope_select(data.items, { prompt = "☰ Add to Playlist" }, function(item)
    l.playlist_add_track(item.id, uri)
    vim.notify("Added " .. track_name .. " to " .. item.display, vim.log.levels.INFO)
  end)
end

-- Search with prompt (for keybinding)
function M._search_prompt()
  -- Step 1: Get search query with floating input
  floating_input({ prompt = "♪ Search Spotify", width = 40 }, function(query)
    -- Step 2: Pick search type (all is default)
    local types = {
      { display = "✦ All", value = "all" },
      { display = "♪ Tracks", value = "track" },
      { display = "◉ Albums", value = "album" },
      { display = "♫ Artists", value = "artist" },
      { display = "☰ Playlists", value = "playlist" },
      { display = "🎙 Shows", value = "show" },
      { display = "📻 Episodes", value = "episode" },
      { display = "📖 Audiobooks", value = "audiobook" },
    }

    if has_telescope then
      pickers.new(themes.get_dropdown({
        layout_config = { width = 0.3, height = 0.4 },
        borderchars = {
          { "─", "│", "─", "│", "╭", "╮", "╯", "╰" },
          prompt = { "─", "│", " ", "│", "╭", "╮", "│", "│" },
          results = { "─", "│", "─", "│", "├", "┤", "╯", "╰" },
          preview = { "─", "│", "─", "│", "╭", "╮", "╯", "╰" },
        },
      }), {
        prompt_title = "Search Type",
        finder = finders.new_table({
          results = types,
          entry_maker = function(item)
            return {
              value = item.value,
              display = item.display,
              ordinal = item.display,
            }
          end,
        }),
        sorter = conf.generic_sorter({}),
        attach_mappings = function(prompt_bufnr)
          actions.select_default:replace(function()
            actions.close(prompt_bufnr)
            local selection = action_state.get_selected_entry()
            if selection then
              M.search(query, selection.value)
            end
          end)
          return true
        end,
      }):find()
    else
      -- Fallback to vim.ui.select
      vim.ui.select(types, {
        prompt = "Search type:",
        format_item = function(item) return item.display end,
      }, function(item)
        if item then
          M.search(query, item.value)
        end
      end)
    end
  end)
end

-- Direct search by type (with floating input for query)
local function search_type(type_name, prompt_icon)
  floating_input({ prompt = prompt_icon .. " Search", width = 40 }, function(query)
    M.search(query, type_name)
  end)
end

function M.search_all() search_type("all", "✦") end
function M.search_tracks() search_type("track", "♪") end
function M.search_albums() search_type("album", "◉") end
function M.search_artists() search_type("artist", "♫") end
function M.search_playlists() search_type("playlist", "☰") end
function M.search_shows() search_type("show", "🎙") end
function M.search_episodes() search_type("episode", "📻") end
function M.search_audiobooks() search_type("audiobook", "📖") end

-- ============================================================================
-- Statusline
-- ============================================================================

M.statusline = {}

-- Check if there's an active track playing
function M.statusline.is_active()
  local ok, l = pcall(ensure_loaded)
  if not ok then
    return false
  end
  local track = l.current_track()
  return track and track ~= "" and track ~= "No track playing" and not track:match("^Daemon")
end

-- Get current track for statusline (full)
function M.statusline_full()
  local ok, l = pcall(ensure_loaded)
  if not ok then
    return ""
  end
  return l.current_track() or ""
end

-- Get current track for statusline (compact, with max length)
function M.statusline_compact(max_len)
  max_len = max_len or 30
  local track = M.statusline_full()
  if track == "" or track == "No track playing" then
    return ""
  end
  if #track > max_len then
    return track:sub(1, max_len - 1) .. "…"
  end
  return track
end

-- Get statusline with icon
function M.statusline.get()
  local track = M.statusline_compact(25)
  if track == "" then
    return ""
  end
  return " " .. track
end

return M
