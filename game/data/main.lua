-- ============================================================================
--  Fruitcraft PC - desktop bootstrap (Lua 5.1, Solar2D 2026)
--
--  This file is the only Lua entry point the engine sees. It prepares the
--  desktop environment and then runs the ORIGINAL game bytecode (main.lu and
--  the other *.lu chunks extracted from the APK) unmodified.
--
--  Environment variables set by the launchers (all optional):
--    FRUITCRAFT_SERVER     "mycountry" (iran.fruitcraft.ir) | "global"
--                          (global.fruitcraft.co). Unset: keep the game's own
--                          choice from config.lu (based on the timezone).
--    FRUITCRAFT_LOGDIR     folder for fruitcraft-engine.log
--    FRUITCRAFT_PROFILE    launcher profile id (1, 2, 3, ...)
--    FRUITCRAFT_PROFILE_ISOLATION
--                          "1": every profile is its own game account: own
--                          save folder and own device id (used on Windows,
--                          where all profiles share one engine sandbox; the
--                          Linux launcher gives each profile its own Wine
--                          prefix instead). See "Profile isolation" below.
--    FRUITCRAFT_PROFILE_INFO / FRUITCRAFT_PROFILE_IMPORT
--                          launcher <-> bootstrap files (see below)
--    FRUITCRAFT_WINDOW     "fullscreen" | "windowed" (logged; the launcher
--                          places the borderless window itself)
--
--  Proven desktop fixes kept from 0.1.x (do not "simplify" them away):
--    * Lua 5.1 engine: loadstring + read("*a") (no load(string), no read("a"))
--    * no resource.car in the data folder (its 320x480 config forced portrait)
--    * config.lu is executed (it defines _serverType, _profanityList,
--      application.metadata, ...) and the landscape content block is
--      re-applied afterwards
--    * _mainLang = "fa": the game's native Persian data set, not the timezone
--    * real plugin stubs in plugin/*.lua (require "plugin.x" must not be nil)
-- ============================================================================

local loadstring = loadstring or load
local getenv = os.getenv or function() return nil end

-- ---------------------------------------------------------------------------
-- Folder of this file (the engine changes cwd, so resolve it from debug info)
-- ---------------------------------------------------------------------------
local ROOT
do
  local info = debug.getinfo(1, "S") or {}
  local src = (info.source or ""):match("^@(.*)$") or ""
  ROOT = src:match("^(.*)[/\\][^/\\]*$")
  if not ROOT or ROOT == "" then ROOT = "." end
end

local function read_file(path)
  local f = io.open(path, "rb")
  if not f then return nil end
  local data = f:read("*a")
  f:close()
  return data
end

-- ---------------------------------------------------------------------------
-- Log: fruitcraft-engine.log (launcher folder, else game folder, else sandbox)
-- ---------------------------------------------------------------------------
local function writable(dir)
  if not dir or dir == "" then return false end
  local probe = dir .. "/.fruitcraft-write-test"
  local f = io.open(probe, "w")
  if not f then return false end
  f:close()
  os.remove(probe)
  return true
end

local LOG_PATH
do
  local dir = getenv("FRUITCRAFT_LOGDIR")
  if not writable(dir) then
    dir = nil
    if writable(ROOT) then
      dir = ROOT
    else
      local ok, p = pcall(system.pathForFile, "", system.DocumentsDirectory)
      if ok and p and p ~= "" then dir = p end
    end
  end
  LOG_PATH = (dir or ".") .. "/fruitcraft-engine.log"
  -- keep the log small: start a fresh one when it grew past 1 MB
  local f = io.open(LOG_PATH, "rb")
  if f then
    local size = f:seek("end") or 0
    f:close()
    if size > 1024 * 1024 then
      os.remove(LOG_PATH .. ".old")
      os.rename(LOG_PATH, LOG_PATH .. ".old")
    end
  end
end

function fclog(tag, msg)
  local f = io.open(LOG_PATH, "a")
  if f then
    f:write(os.date("%Y-%m-%d %H:%M:%S"), " [", tostring(tag), "] ", tostring(msg), "\n")
    f:close()
  end
end

local alerted = {}
local function alert_once(key, text)
  if alerted[key] then return end
  alerted[key] = true
  fclog("alert", key)
  pcall(native.showAlert, "Fruitcraft", text, { "باشه" })
end

local SEND_LOGS = "\n\nفایل‌های fruitcraft.log و fruitcraft-engine.log را برای پشتیبانی بفرست."

fclog("boot", "bootstrap start, root=" .. ROOT)

-- ---------------------------------------------------------------------------
-- Module loader for the original bytecode chunks.
-- The APK stores modules flat with dots ("Scenes.Loading.lu"); our own stubs
-- live in folders ("plugin/notifications/v2.lua").
-- ---------------------------------------------------------------------------
local function lu_searcher(name)
  local slashed = name:gsub("%.", "/")
  local candidates = {
    ROOT .. "/" .. name .. ".lu",
    ROOT .. "/" .. slashed .. ".lu",
    ROOT .. "/" .. slashed .. ".lua",
  }
  for _, path in ipairs(candidates) do
    local data = read_file(path)
    if data then
      local fn, err = loadstring(data, "@" .. path)
      if not fn then
        fclog("ERROR", "cannot compile " .. path .. ": " .. tostring(err))
        error("bad Lua chunk for module '" .. name .. "': " .. tostring(err), 2)
      end
      return fn
    end
  end
  return "\n\tno Fruitcraft chunk '" .. name .. "'"
end
table.insert(package.loaders or package.searchers, 2, lu_searcher)

pcall(native.setWindowTitle, "Fruitcraft")

local DESKTOP_CONTENT = type(application) == "table" and application.content or nil
-- ---------------------------------------------------------------------------
-- Game settings: run the archive's config.lu, then the desktop overrides.
-- ---------------------------------------------------------------------------
do
  local data = read_file(ROOT .. "/config.lu")
  if data then
    local fn, err = loadstring(data, "@config.lu")
    if fn then
      local ok, run_err = pcall(fn)
      if not ok then fclog("ERROR", "config.lu: " .. tostring(run_err)) end
    else
      fclog("ERROR", "config.lu does not compile: " .. tostring(err))
    end
  else
    fclog("WARN", "config.lu not found")
  end
end

_G._mainLang = "fa"
_G._ignoresDeviceLang = true

local SERVER_HOSTS = { mycountry = "iran.fruitcraft.ir", global = "global.fruitcraft.co" }
do
  local wanted = getenv("FRUITCRAFT_SERVER")
  if wanted == "global" then
    _G._serverType, _G._isMyCountry = "global", false
  elseif wanted == "mycountry" then
    _G._serverType, _G._isMyCountry = "mycountry", true
  elseif wanted and wanted ~= "" then
    fclog("WARN", "unknown FRUITCRAFT_SERVER=" .. wanted .. ", keeping the game's choice")
  end
  fclog("boot", "server=" .. tostring(_G._serverType) .. " (FRUITCRAFT_SERVER=" .. tostring(wanted) .. ")")
end

-- config.lu replaced `application` with its phone settings; put back the
-- desktop content block from our config.lua (what the engine really uses).
application = application or {}
application.content = DESKTOP_CONTENT or application.content

-- ---------------------------------------------------------------------------
-- Profile isolation (Windows launcher): every launcher profile is its own
-- game account.
--   * profile 1 keeps the plain Documents folder (saves from 0.1.x/0.2.x stay
--     where they were), profile N >= 2 uses Documents/fruitcraft-profile-N
--   * every engine API that takes system.DocumentsDirectory is redirected
--     (pathForFile, newImage(Rect), loadRemoteImage, network.download, ...)
--   * device id: kept per profile in fruitcraft-pc-device.txt inside the
--     profile folder, so a backup restores the same account on another PC.
--     First run: profile 1 and existing 0.2.x profiles keep the id they had,
--     a brand-new profile gets a fresh random one (= a new account).
--   * FRUITCRAFT_PROFILE_IMPORT: folder with files restored from a launcher
--     backup; they are moved into the profile folder before the game starts
--   * FRUITCRAFT_PROFILE_INFO: file the bootstrap writes for the launcher
--     (profile folder and device id), so it can show the recovery code
-- ---------------------------------------------------------------------------
local DEVICE_FILE = "fruitcraft-pc-device.txt"
local PROFILE_FOLDER, PROFILE_DEVICE -- the profile's save folder and device id (isolation)
do
  local profile = tonumber(getenv("FRUITCRAFT_PROFILE") or "")
  fclog("boot", "profile=" .. tostring(profile) .. " window=" .. tostring(getenv("FRUITCRAFT_WINDOW")))
  if getenv("FRUITCRAFT_PROFILE_ISOLATION") == "1" and profile and profile >= 1 and profile == math.floor(profile) then
    local ok, err = pcall(function()
      local DOCS = system.DocumentsDirectory
      local orig_path = system.pathForFile
      local root = orig_path("", DOCS) or ""
      root = root:gsub("[/\\]+$", "")
      local sub = profile >= 2 and ("fruitcraft-profile-" .. profile) or ""
      local folder = root
      if sub ~= "" then
        local lfs = require("lfs")
        lfs.mkdir(root .. "/" .. sub)
        folder = root .. "/" .. sub
      end
      local function prefixed(name)
        if sub == "" then return name end
        if name == nil or name == "" then return sub end
        return sub .. "/" .. name
      end

      -- restored backup files (written by the launcher) go in first
      local import = getenv("FRUITCRAFT_PROFILE_IMPORT")
      if import and import ~= "" then
        local lfs = require("lfs")
        local moved = 0
        local okd, iter, state = pcall(lfs.dir, import)
        if okd then
          for name in iter, state do
            if name ~= "." and name ~= ".." and not name:find("[/\\]") then
              local data = read_file(import .. "/" .. name)
              if data then
                local f = io.open(folder .. "/" .. name, "wb")
                if f then
                  f:write(data)
                  f:close()
                  os.remove(import .. "/" .. name)
                  moved = moved + 1
                end
              end
            end
          end
          os.remove(import)
        end
        fclog("boot", "restored " .. moved .. " file(s) from the launcher backup")
      end

      if sub ~= "" then
        system.pathForFile = function(name, base)
          if base == DOCS then return orig_path(prefixed(name), base) end
          return orig_path(name, base)
        end
        -- any other call that names the Documents folder: the argument right
        -- before it is the file name ({filename=, baseDir=} tables too)
        local function rewrite(...)
          local n = select("#", ...)
          local args = { ... }
          for i = 1, n do
            local v = args[i]
            if v == DOCS and i > 1 and type(args[i - 1]) == "string" then
              args[i - 1] = prefixed(args[i - 1])
            elseif type(v) == "table" and v.baseDir == DOCS and type(v.filename) == "string" then
              local copy = {}
              for k, x in pairs(v) do copy[k] = x end
              copy.filename = prefixed(v.filename)
              args[i] = copy
            end
          end
          return n, args
        end
        local function wrap(lib, name)
          local t = _G[lib]
          local fn = type(t) == "table" and t[name] or nil
          if type(fn) ~= "function" then return end
          t[name] = function(...)
            local n, args = rewrite(...)
            return fn(unpack(args, 1, n))
          end
        end
        for _, pair in ipairs({
          { "display", "newImage" }, { "display", "newImageRect" }, { "display", "loadRemoteImage" },
          { "display", "save" }, { "graphics", "newImageSheet" }, { "graphics", "newMask" },
          { "audio", "loadSound" }, { "audio", "loadStream" }, { "media", "playSound" },
          { "media", "playVideo" }, { "network", "download" },
        }) do
          wrap(pair[1], pair[2])
        end
        if type(network) == "table" and type(network.request) == "function" then
          local orig_request = network.request
          network.request = function(url, method, listener, params)
            local r = type(params) == "table" and params.response or nil
            if type(r) == "table" and r.baseDirectory == DOCS and type(r.filename) == "string" then
              local p2, r2 = {}, {}
              for k, x in pairs(params) do p2[k] = x end
              for k, x in pairs(r) do r2[k] = x end
              r2.filename = prefixed(r.filename)
              p2.response = r2
              params = p2
            end
            return orig_request(url, method, listener, params)
          end
        end
      end

      -- the profile's device id
      local orig_info = system.getInfo
      local real = orig_info("deviceID")
      real = type(real) == "string" and real or ""
      local id = (read_file(folder .. "/" .. DEVICE_FILE) or ""):match("^%s*(.-)%s*$")
      if id == "" or #id > 200 or id:find("[\r\n]") then id = nil end
      local origin = "file"
      if not id then
        local crypto = package.loaded.crypto or rawget(_G, "crypto")
        if type(crypto) ~= "table" then
          local okc, c = pcall(require, "crypto")
          crypto = okc and c or nil
        end
        local function md5(s)
          if crypto and crypto.digest then return crypto.digest(crypto.md5, s) end
          return nil
        end
        local had_save = read_file(folder .. "/settings.txt") ~= nil
        if profile == 1 then
          id, origin = real, "engine"
        elseif had_save then
          id, origin = md5(real .. "|fruitcraft-pc-profile-" .. profile), "0.2.x"
        else
          math.randomseed(os.time() + math.floor((os.clock() * 1000000) % 1000000))
          id = md5(table.concat({ real, profile, os.time(), os.clock(), tostring({}), math.random(), math.random() }, "|"))
          origin = "new"
        end
        if id and id ~= "" then
          local f = io.open(folder .. "/" .. DEVICE_FILE, "wb")
          if f then f:write(id) f:close() end
        end
      end
      if id and id ~= "" and id ~= real then
        system.getInfo = function(key, ...)
          if key == "deviceID" then return id end
          return orig_info(key, ...)
        end
      end
      fclog("boot", "profile " .. profile .. " folder " .. folder .. ", device id from " .. origin)
      PROFILE_FOLDER, PROFILE_DEVICE = folder, id

      local info_path = getenv("FRUITCRAFT_PROFILE_INFO")
      if info_path and info_path ~= "" then
        local f = io.open(info_path, "wb")
        if f then
          f:write("profile=", profile, "\n", "folder=", folder, "\n", "root=", root, "\n",
            "device=", tostring(id), "\n")
          f:close()
        end
      end
    end)
    fclog("boot", "profile isolation " .. (ok and "on" or ("FAILED: " .. tostring(err))))
  end
end

fclog("boot", string.format("content %sx%s, pixels %sx%s, platform %s %s",
  tostring(display.contentWidth), tostring(display.contentHeight),
  tostring(display.pixelWidth), tostring(display.pixelHeight),
  tostring(system.getInfo("platform") or system.getInfo("platformName")),
  tostring(system.getInfo("platformVersion"))))

-- ---------------------------------------------------------------------------
-- Debug mode (OFF by default): debug.config next to the launcher files.
--   FRUITCRAFT_DEBUG_CONFIG  path of debug.config (else <game>/../debug.config)
--   FRUITCRAFT_DEBUG_LOG     live debug stream the launcher's console tails
--                            (else fruitcraft-debug.log beside the engine log)
-- Line format: "HH:MM:SS.mmm|KIND|text" (KIND: NET> NET< VAL SCENE ERROR
-- PRINT INFO). Secrets (tokens, passwords, restore keys, device ids) are
-- masked unless mask_secrets = 0.
-- ---------------------------------------------------------------------------
local DEBUG = {
  enabled = false, console = true, network = true, network_bodies = false,
  values = true, scenes = true, errors = true, print = false,
  log_to_file = true, verbose = 1, mask_secrets = true,
}
local DEBUG_LOG
do
  local path = getenv("FRUITCRAFT_DEBUG_CONFIG")
  if not path or path == "" then path = ROOT .. "/../debug.config" end
  local text = read_file(path)
  if text then
    for line in (text .. "\n"):gmatch("([^\r\n]*)\r?\n") do
      line = line:gsub("[#;].*$", "")
      local k, v = line:match("^%s*([%w_]+)%s*=%s*(.-)%s*$")
      if k and DEBUG[k] ~= nil then
        if type(DEBUG[k]) == "number" then
          local n = tonumber(v)
          if n then DEBUG[k] = math.max(0, math.min(3, math.floor(n))) end
        else
          local l = v:lower()
          if l == "1" or l == "true" or l == "on" or l == "yes" then DEBUG[k] = true
          elseif l == "0" or l == "false" or l == "off" or l == "no" then DEBUG[k] = false end
        end
      end
    end
  end
  if DEBUG.enabled then
    DEBUG_LOG = getenv("FRUITCRAFT_DEBUG_LOG")
    if not DEBUG_LOG or DEBUG_LOG == "" then
      DEBUG_LOG = LOG_PATH:gsub("fruitcraft%-engine%.log$", "fruitcraft-debug.log")
    end
    if not DEBUG.log_to_file then
      local f = io.open(DEBUG_LOG, "w") -- session-only stream: start empty
      if f then f:close() end
    else
      local f = io.open(DEBUG_LOG, "rb")
      if f then
        local size = f:seek("end") or 0
        f:close()
        if size > 8 * 1024 * 1024 then
          os.remove(DEBUG_LOG .. ".old")
          os.rename(DEBUG_LOG, DEBUG_LOG .. ".old")
        end
      end
    end
  end
  fclog("boot", "debug mode " .. (DEBUG.enabled and ("on, stream " .. tostring(DEBUG_LOG)) or "off")
    .. " (config " .. path .. (text and "" or ", not found") .. ")")
end

local SECRET_VALUES = {}
local SECRET_KEYS = { "token", "password", "passwd", "pass", "secret", "restore", "udid", "device",
  "auth", "cookie", "session", "key", "signature", "hash", "email", "mobile", "phone" }
local function secret_key(k)
  k = tostring(k):lower()
  for _, s in ipairs(SECRET_KEYS) do
    if k:find(s, 1, true) then return true end
  end
  return false
end
local function remember_secret(v)
  if type(v) == "string" and #v >= 6 then SECRET_VALUES[v] = true end
end

local function mask(s)
  s = tostring(s)
  if not DEBUG.mask_secrets then return s end
  for v in pairs(SECRET_VALUES) do
    local i = 1
    while true do
      local a, b = s:find(v, i, true)
      if not a then break end
      s = s:sub(1, a - 1) .. "***" .. s:sub(b + 1)
      i = a + 3
    end
  end
  s = s:gsub('"([%w_%-]+)"(%s*:%s*)"([^"]*)"', function(k, sep, v)
    if secret_key(k) and v ~= "" then return '"' .. k .. '"' .. sep .. '"***"' end
  end)
  s = s:gsub('"([%w_%-]+)"(%s*:%s*)(%d%d%d%d%d%d+)', function(k, sep, v)
    if secret_key(k) then return '"' .. k .. '"' .. sep .. '"***"' end
  end)
  s = s:gsub("([?&])([%w_%-]+)=([^&%s]*)", function(p, k, v)
    if secret_key(k) and v ~= "" then return p .. k .. "=***" end
  end)
  return s
end

remember_secret(PROFILE_DEVICE)
do
  local ok, real = pcall(system.getInfo, "deviceID")
  if ok then remember_secret(real) end
end

local BODY_LIMIT = { [0] = 200, [1] = 1000, [2] = 8000, [3] = 65536 }
local debug_lines = 0
local function dlog(kind, text)
  if not DEBUG_LOG then return end
  debug_lines = debug_lines + 1
  if debug_lines > 200000 then return end
  local ms = 0
  local okt, t = pcall(system.getTimer)
  if okt and type(t) == "number" then ms = math.floor(t) % 1000 end
  text = mask(text):gsub("\r?\n", " \\n ")
  local f = io.open(DEBUG_LOG, "a")
  if f then
    f:write(os.date("%H:%M:%S"), string.format(".%03d", ms), "|", kind, "|", text, "\n")
    f:close()
  end
end
_G.fruitcraftDebugLog = dlog -- for the console's own tests

local function body_text(v)
  if v == nil then return "" end
  local s = tostring(v)
  local limit = BODY_LIMIT[DEBUG.verbose] or 1000
  if #s > limit then s = s:sub(1, limit) .. " …(" .. #s .. " bytes)" end
  return s
end

if DEBUG_LOG then
  dlog("INFO", string.format("debug stream start: profile=%s server=%s verbose=%d network=%s bodies=%s values=%s scenes=%s errors=%s print=%s",
    tostring(getenv("FRUITCRAFT_PROFILE")), tostring(_G._serverType), DEBUG.verbose,
    tostring(DEBUG.network), tostring(DEBUG.network_bodies), tostring(DEBUG.values),
    tostring(DEBUG.scenes), tostring(DEBUG.errors), tostring(DEBUG.print)))
end

-- ---------------------------------------------------------------------------
-- Profile snapshot for the launcher's account card: profile-snapshot.json in
-- the profile's save folder, written from the game's own parsed player
-- (_G.mainPlayer, filled by Models.Player from the player/load answer) after
-- every player/load and on scene changes. Read-only: nothing in the game is
-- changed. Card / hero names come from the game's own Data.BaseCards and
-- Data.BaseFruits tables when the game has loaded them.
-- ---------------------------------------------------------------------------
local function json_encode(v, depth)
  depth = depth or 0
  if depth > 12 then return "null" end
  local t = type(v)
  if t == "nil" then return "null" end
  if t == "boolean" then return v and "true" or "false" end
  if t == "number" then
    if v ~= v or v == math.huge or v == -math.huge then return "null" end
    if v == math.floor(v) and math.abs(v) < 2 ^ 53 then return string.format("%d", v) end
    return string.format("%.6g", v)
  end
  if t == "string" then
    return '"' .. v:gsub('[%c"\\]', function(c)
      if c == '"' then return '\\"' elseif c == "\\" then return "\\\\"
      elseif c == "\n" then return "\\n" elseif c == "\r" then return "\\r" elseif c == "\t" then return "\\t" end
      return string.format("\\u%04x", c:byte())
    end) .. '"'
  end
  if t == "table" then
    local n = #v
    local is_array = n > 0
    if is_array then
      for k in pairs(v) do
        if type(k) ~= "number" or k < 1 or k > n or k ~= math.floor(k) then is_array = false break end
      end
    end
    local parts = {}
    if is_array then
      for i = 1, n do parts[#parts + 1] = json_encode(v[i], depth + 1) end
      return "[" .. table.concat(parts, ",") .. "]"
    end
    local keys = {}
    for k in pairs(v) do if type(k) == "string" or type(k) == "number" then keys[#keys + 1] = k end end
    table.sort(keys, function(a, b) return tostring(a) < tostring(b) end)
    for _, k in ipairs(keys) do
      parts[#parts + 1] = json_encode(tostring(k)) .. ":" .. json_encode(v[k], depth + 1)
    end
    return "{" .. table.concat(parts, ",") .. "}"
  end
  return "null"
end
_G.fruitcraftJsonEncode = json_encode

local function snapshot_folder()
  if PROFILE_FOLDER then return PROFILE_FOLDER end
  local ok, p = pcall(system.pathForFile, "", system.DocumentsDirectory)
  if ok and type(p) == "string" and p ~= "" then return (p:gsub("[/\\]+$", "")) end
  return nil
end

local function field(t, ...)
  if type(t) ~= "table" then return nil end
  for i = 1, select("#", ...) do
    local key = select(i, ...)
    local ok, v = pcall(function() return t[key] end)
    if ok and v ~= nil and type(v) ~= "function" and type(v) ~= "userdata" then return v end
  end
  return nil
end

local function plain(v)
  local t = type(v)
  if t == "string" or t == "number" or t == "boolean" then return v end
  return nil
end

local function icon_for(card, fruits)
  local fid = field(card, "fruitId")
  local fruit = fid and type(fruits) == "table" and fruits[fid] or nil
  local small = field(fruit, "smallImage")
  if type(small) == "string" then return "Assets-SD/Cards/" .. small end
  local image = field(card, "image")
  if type(image) == "string" then return "Assets-SD/Cards/fruits/" .. image:gsub(" lvl%d+$", "") .. ".png" end
  return nil
end

local last_snapshot
-- the last player/load answer's data (decoded in memory, never sent anywhere):
-- the building levels live there until the game builds its Building models
-- (it does so only when a buildings screen opens)
local last_load
local function write_snapshot(reason)
  local p = rawget(_G, "mainPlayer")
  if type(p) ~= "table" then return false end
  local folder = snapshot_folder()
  if not folder then return false end
  local base = package.loaded["Data.BaseCards"]
  local fruits = package.loaded["Data.BaseFruits"]
  base = type(base) == "table" and base or {}
  fruits = type(fruits) == "table" and fruits or {}

  local cards_by_base, hero_cards, card_total = {}, {}, 0
  local cards = field(p, "cards")
  if type(cards) == "table" then
    for cid, c in pairs(cards) do
      if type(c) == "table" then
        card_total = card_total + 1
        local bid = tonumber(field(c, "baseId", "base_card_id")) or -1
        local b = base[bid]
        local hero = tonumber(field(b, "hero_type") or 0) or 0
        local power = tonumber(field(c, "power")) or tonumber(field(b, "power"))
        if hero ~= 0 then
          hero_cards[bid] = { card_id = plain(field(c, "id")) or plain(cid), power = power }
        end
        local e = cards_by_base[bid]
        if not e then
          e = { base_id = bid, count = 0, name = plain(field(b, "name")), image = plain(field(b, "image")),
                icon = icon_for(b, fruits), rarity = plain(field(b, "rarity")), hero = hero ~= 0 }
          cards_by_base[bid] = e
        end
        e.count = e.count + 1
        if power and (not e.power or power > e.power) then e.power = power end
      end
    end
  end
  local list = {}
  for _, e in pairs(cards_by_base) do if not e.hero then list[#list + 1] = e end end
  table.sort(list, function(a, b)
    if (a.rarity or 0) ~= (b.rarity or 0) then return (a.rarity or 0) > (b.rarity or 0) end
    return a.base_id < b.base_id
  end)

  local heroes, seen = {}, {}
  local function add_hero(bid, info)
    bid = tonumber(bid)
    if not bid or seen[bid] then return end
    seen[bid] = true
    local b = base[bid]
    local items = field(info, "items")
    local n_items = 0
    if type(items) == "table" then for _ in pairs(items) do n_items = n_items + 1 end end
    local cid = field(info, "cardId", "card_id")
    local power = field(info, "power")
    if not power and cid and type(cards) == "table" and type(cards[cid]) == "table" then
      power = field(cards[cid], "power")
    end
    heroes[#heroes + 1] = {
      base_id = bid, name = plain(field(b, "name")), image = plain(field(b, "image")),
      icon = icon_for(b, fruits), power = tonumber(power) or tonumber(field(b, "power")),
      items = n_items, potion = tonumber(field(info, "potion")),
      active = tonumber(field(p, "activeHeroID")) == bid,
    }
  end
  local set = field(p, "heroSet")
  if type(set) == "table" then for bid, info in pairs(set) do add_hero(bid, info) end end
  for bid, info in pairs(hero_cards) do add_hero(bid, info) end
  table.sort(heroes, function(a, b) return a.base_id < b.base_id end)

  local unlocked, total = 0, 0
  local ach = field(p, "achievements")
  local got = {}
  if type(ach) == "table" then
    for k, v in pairs(ach) do
      unlocked = unlocked + 1
      local id = type(v) == "table" and tonumber(field(v, "id", "achievement_id", "achievementId")) or nil
      if not id and (v == true or type(v) == "table") then id = tonumber(k) end
      if not id then id = tonumber(v) end
      if id then got[id] = true end
    end
  end
  -- every achievement of the game (Data.BaseAchievements: id, localized name /
  -- description, image "Achievements/X.png", recieved) with the player's state
  local achievement_list = {}
  local all = package.loaded["Data.BaseAchievements"]
  if type(all) == "table" then
    for _, a in pairs(all) do
      if type(a) == "table" then
        total = total + 1
        local id = tonumber(field(a, "id"))
        local image = plain(field(a, "image"))
        achievement_list[#achievement_list + 1] = {
          id = id, name = plain(field(a, "name")), description = plain(field(a, "description")),
          image = type(image) == "string" and ("Assets-SD/" .. image:gsub("^Assets[^/]*/", "")) or nil,
          set = tonumber(field(a, "baseAchievementsSet")), limit = tonumber(field(a, "limit")),
          unlocked = (id and got[id]) or field(a, "recieved") == true or false,
        }
      end
    end
    table.sort(achievement_list, function(a, b) return (a.id or 0) < (b.id or 0) end)
  end

  -- buildings (Models.Building: name, level, maxLevel, buildingType, image,
  -- assignedCards): the player's gold mine and bank (mainPlayer.goldBuilding /
  -- bankBuilding from player/load gold_building_level / bank_building_level)
  -- and the tribe's buildings (Models.Tribe: mainhall / defensive / offensive /
  -- cooldown) when the player is in a tribe
  local BUILDING_ART = {
    gold = "Buildings/FC-mine.png", bank = "Buildings/FC-bank.png",
    mainhall = "Buildings/FC-tribe.png", defense = "Buildings/FC-Defence.png",
    offense = "Buildings/FC-Attack.png", cooldown = "Buildings/FC-cooldown.png",
  }
  local buildings = {}
  local function add_building(key, b, owner)
    if type(b) ~= "table" then return end
    local level = tonumber(field(b, "level"))
    local n_cards = 0
    local assigned = field(b, "assignedCards")
    if type(assigned) == "table" then for _ in pairs(assigned) do n_cards = n_cards + 1 end end
    local image = plain(field(b, "image"))
    if type(image) ~= "string" or not image:find("%.png$") or image:find("missing") then image = nil end
    image = image and ("Assets-SD/" .. image:gsub("^Assets[^/]*/", "")) or ("Assets-SD/" .. BUILDING_ART[key])
    buildings[#buildings + 1] = {
      key = key, owner = owner, name = plain(field(b, "name")), type = plain(field(b, "buildingType")),
      level = level, max_level = tonumber(field(b, "maxLevel")), cards = n_cards, image = image,
    }
  end
  add_building("gold", field(p, "goldBuilding"), "player")
  add_building("bank", field(p, "bankBuilding"), "player")
  local tribe_for_buildings = field(p, "tribe")
  add_building("mainhall", field(tribe_for_buildings, "mainhallBuilding"), "tribe")
  add_building("defense", field(tribe_for_buildings, "defensiveBuilding"), "tribe")
  add_building("offense", field(tribe_for_buildings, "offensiveBuilding"), "tribe")
  add_building("cooldown", field(tribe_for_buildings, "cooldownBuilding"), "tribe")
  -- not built yet: the levels from player/load (gold_building_level, ...;
  -- tribe.mainhall_building_level, ...) with the game's own building art
  local have = {}
  for _, b in ipairs(buildings) do have[b.key] = true end
  local function add_raw(key, level, assigned, owner)
    level = tonumber(level)
    if have[key] or not level then return end
    local n_cards = 0
    if type(assigned) == "table" then for _ in pairs(assigned) do n_cards = n_cards + 1 end end
    buildings[#buildings + 1] = { key = key, owner = owner, level = level, cards = n_cards,
      image = "Assets-SD/" .. BUILDING_ART[key], source = "player/load" }
    have[key] = true
  end
  if type(last_load) == "table" then
    local raw = last_load
    add_raw("gold", field(raw, "gold_building_level"), field(raw, "gold_building_assigned_cards"), "player")
    add_raw("bank", field(raw, "bank_building_level"), nil, "player")
    local rt = field(raw, "tribe")
    if type(rt) == "table" then
      add_raw("mainhall", field(rt, "mainhall_building_level"), nil, "tribe")
      add_raw("defense", field(rt, "defense_building_level"), field(raw, "defense_building_assigned_cards"), "tribe")
      add_raw("offense", field(rt, "offense_building_level"), field(raw, "offense_building_assigned_cards"), "tribe")
      add_raw("cooldown", field(rt, "cooldown_building_level"), nil, "tribe")
    end
  end

  -- the avatar the player picked: player/load "avatar_id" -> Models.Player sets
  -- mainPlayer.avatar = Data.Avatars.getAvatarByID(avatar_id), a Models.Avatar
  -- {id, image = Constants.Path_Assets .. "Avatars/Avatar<id>.png", name}
  local av = field(p, "avatar")
  local avatar_id = tonumber(field(av, "id"))
  local avatar_image = plain(field(av, "image"))
  if type(avatar_image) ~= "string" and avatar_id then
    avatar_image = "Assets-SD/Avatars/Avatar" .. string.format("%d", avatar_id == 0 and 1 or avatar_id) .. ".png"
  end

  local tribe = field(p, "tribe")
  local restore = plain(field(p, "restoreKey"))
  local settings = field(p, "settings")
  if not restore then restore = plain(field(settings, "restoreKey")) end
  remember_secret(restore)

  local snap = {
    format = 1,
    reason = reason,
    synced_at = os.time(),
    synced_at_text = os.date("%Y-%m-%d %H:%M:%S"),
    profile = tonumber(getenv("FRUITCRAFT_PROFILE") or ""),
    server = plain(rawget(_G, "_serverType")),
    player = {
      id = plain(field(p, "id")), name = plain(field(p, "name")),
      name_is_temporary = plain(field(p, "isNameTemp")),
      level = tonumber(field(p, "level")), xp = tonumber(field(p, "xp")),
      rank = tonumber(field(p, "rank")), power = tonumber(field(p, "power")),
      gold = tonumber(field(p, "gold")), nectar = tonumber(field(p, "nectar")),
      league_rank = tonumber(field(p, "leagueRank")), league_id = tonumber(field(p, "leagueId")),
      won_battles = tonumber(field(p, "wonBattleNum")), lost_battles = tonumber(field(p, "lostBattleNum")),
      tribe = plain(field(tribe, "name")),
      tribe_rank = tonumber(field(tribe, "rank")),
      bank = tonumber(field(p, "bankAccountBalance", "bank_account_balance")),
      avatar_id = avatar_id,
    },
    avatar = (avatar_id or avatar_image) and {
      id = avatar_id, image = avatar_image, name = plain(field(av, "name")),
      source = "mainPlayer.avatar (player/load avatar_id)",
    } or nil,
    restore_key = restore,
    achievements = { unlocked = unlocked, total = total },
    achievement_list = achievement_list,
    buildings = buildings,
    cards_total = card_total,
    cards = list,
    heroes = heroes,
    catalog = { cards = next(base) ~= nil, fruits = next(fruits) ~= nil },
  }
  local without_time = json_encode({ snap.player, snap.cards, snap.heroes, snap.achievements, restore,
    snap.avatar, buildings, achievement_list })
  if without_time == last_snapshot then
    if reason ~= "periodic" then fclog("snapshot", tostring(reason) .. ": unchanged") end
    return true
  end
  local text = json_encode(snap)
  local path = folder .. "/profile-snapshot.json"
  local f = io.open(path .. ".tmp", "wb")
  if not f then return false end
  f:write(text)
  f:close()
  os.remove(path)
  local ok = os.rename(path .. ".tmp", path)
  if ok then
    last_snapshot = without_time
    local bl = {}
    for _, b in ipairs(buildings) do bl[#bl + 1] = b.key .. "=" .. tostring(b.level) end
    fclog("snapshot", string.format("%s: name=%s level=%s avatar=%s (%s) cards=%d (%d kinds) heroes=%d achievements=%d/%d (list %d) buildings=%d [%s] gold=%s nectar=%s",
      tostring(reason), tostring(snap.player.name), tostring(snap.player.level), tostring(avatar_id),
      tostring(avatar_image), card_total, #list, #heroes, unlocked, total, #achievement_list, #buildings,
      table.concat(bl, ","), tostring(snap.player.gold), tostring(snap.player.nectar)))
    dlog("INFO", "profile snapshot written (" .. tostring(reason) .. ")")
  end
  return ok
end
_G.fruitcraftWriteSnapshot = write_snapshot

local snapshot_pending = false
local function snapshot_soon(reason, delay)
  if snapshot_pending then return end
  snapshot_pending = true
  local ok = pcall(timer.performWithDelay, delay or 400, function()
    snapshot_pending = false
    local okw, err = pcall(write_snapshot, reason)
    if not okw then fclog("ERROR", "snapshot: " .. tostring(err)) end
  end)
  if not ok then snapshot_pending = false end
end

-- ---------------------------------------------------------------------------
-- Debug workbench bridge (debug mode only; nothing here runs otherwise).
-- The launcher listens on 127.0.0.1 and passes FRUITCRAFT_DEVBRIDGE_PORT and a
-- random FRUITCRAFT_DEVBRIDGE_TOKEN; the bootstrap connects as a client
-- (LuaSocket, non-blocking, polled every frame) and speaks one JSON object
-- per line: request / response events for the inspector, answers to the
-- console (eval, completion) and to the inspector's tools (tables, scenes,
-- re-sync, fetch fresh data, clear cache).
--
-- Server side read-only: the workbench only repeats the game's own READ
-- requests (READ_ENDPOINTS, the same list as the launcher's), unchanged.
-- While console code runs (or a function it defined is on the stack) any
-- request to another endpoint is refused and reported as BLOCKED. Once Lua
-- eval is on, the guard covers the whole game process until it exits
-- (server_lock): every non-read request is BLOCKED at the network layer
-- whoever sends it (a game function the console scheduled with a timer, a
-- listener it added, ...), network.upload is refused, network.download only
-- fetches plain files, and LuaSocket connections may only reach 127.0.0.1 or
-- (chat) subscribe/keep-alive, never publish. The wrappers hide their
-- originals from debug.getupvalue / setupvalue.
-- Lua eval runs in this local game process only and is off unless the
-- launcher turned it on (debug.config lua_console = 1 or the console button).
-- ---------------------------------------------------------------------------
local BRIDGE
local console_depth = 0
local server_lock = false -- set for the rest of this process once Lua eval is on
local GUARDED = setmetatable({}, { __mode = "k" }) -- guard functions hidden from debug.*upvalue
local dgetinfo = debug.getinfo
local READ_ENDPOINTS = {}
for _, e in ipairs({ "player/load", "player/getplayerinfo", "cards/cardsjsonexport", "cards/fruitsjsonexport",
  "cards/heroitemsjsonexport", "device/constants", "error/messages", "message/systemmessages",
  "store/getshopitems", "ranking/global", "ranking/league", "ranking/leaguehistory", "ranking/local",
  "ranking/rising", "ranking/tribe", "tribe/members", "tribe/find", "tribe/recommended" }) do
  READ_ENDPOINTS[e] = true
end

local function endpoint_of(url)
  local s = tostring(url)
  local path = s:match("^%a[%w+.-]*://[^/]*(/[^?#]*)") or s:match("^([^?#]*)") or s
  local a, b = path:match("([^/]+)/([^/]+)/*$")
  if a then return (a .. "/" .. b):lower() end
  return (path:match("([^/]+)/*$") or path):lower()
end
local function is_read(url) return READ_ENDPOINTS[endpoint_of(url)] == true end
-- a GET of a plain file (picture, sound, ...) rather than an API endpoint
local FILE_EXT = { png = true, jpg = true, jpeg = true, gif = true, webp = true, mp3 = true, ogg = true, wav = true,
  m4a = true, ttf = true, otf = true, json = true, txt = true, zip = true }
local function plain_file(url, method)
  local m = tostring(method or "GET"):upper()
  if m ~= "GET" then return false end
  local s = tostring(url)
  local path = s:match("^%a[%w+.-]*://[^/]*(/[^?#]*)") or s:match("^([^?#]*)") or s
  if s:find("?", 1, true) then return false end
  local ext = path:match("%.([%w]+)$")
  return ext ~= nil and FILE_EXT[ext:lower()] == true
end
_G.fruitcraftIsReadRequest = is_read

-- true when console code (or a function it defined) is running
local function from_console()
  if console_depth > 0 then return true end
  for level = 2, 40 do
    local ok, info = pcall(dgetinfo, level, "S")
    if not ok or not info then break end
    if info.source == "=console" then return true end
  end
  return false
end

local function now_text()
  local ms = 0
  local okt, t = pcall(system.getTimer)
  if okt and type(t) == "number" then ms = math.floor(t) % 1000 end
  return os.date("%H:%M:%S") .. string.format(".%03d", ms)
end

local function clock_ms()
  local okt, t = pcall(system.getTimer)
  if okt and type(t) == "number" then return t end
  return os.clock() * 1000
end

local function bridge_close(why)
  if not BRIDGE then return end
  pcall(function() BRIDGE.sock:close() end)
  BRIDGE = nil
  fclog("bridge", "closed: " .. tostring(why))
end

local function bridge_flush()
  local b = BRIDGE
  if not b then return end
  while b.out[1] do
    local s = b.out[1]
    local last, err, partial = b.sock:send(s, b.sent + 1)
    last = last or partial or b.sent
    if last >= #s then
      table.remove(b.out, 1)
      b.queued = b.queued - #s
      b.sent = 0
    else
      b.sent = last
      if err == "closed" then bridge_close("send: closed") end
      return
    end
  end
end

local function bsend(t)
  local b = BRIDGE
  if not b then return end
  local line = json_encode(t) .. "\n"
  if b.queued + #line > 64 * 1024 * 1024 then return end -- the launcher stopped reading
  b.out[#b.out + 1] = line
  b.queued = b.queued + #line
  bridge_flush()
end

-- turns the whole-process server lock on (Lua eval on); never turned off
local function lock_server(why)
  if server_lock then return end
  server_lock = true
  fclog("bridge", "server side locked read-only for this game session (" .. tostring(why) .. ")")
  bsend({ t = "lock", why = tostring(why) })
end

-- minimal JSON reader for the launcher's commands (flat objects)
local function decode_flat(s)
  local i, n = 1, #s
  local function ws() i = s:find("[^ \t\r\n]", i) or n + 1 end
  local function str()
    local out = {}
    i = i + 1
    while i <= n do
      local c = s:sub(i, i)
      if c == '"' then i = i + 1 return table.concat(out) end
      if c == "\\" then
        local e = s:sub(i + 1, i + 1)
        if e == "u" then
          local cp = tonumber(s:sub(i + 2, i + 5), 16) or 63
          if cp >= 0xD800 and cp <= 0xDBFF and s:sub(i + 6, i + 7) == "\\u" then
            local lo = tonumber(s:sub(i + 8, i + 11), 16) or 0xDC00
            cp = 0x10000 + (cp - 0xD800) * 0x400 + (lo - 0xDC00)
            i = i + 6
          end
          if cp < 0x80 then out[#out + 1] = string.char(cp)
          elseif cp < 0x800 then out[#out + 1] = string.char(0xC0 + math.floor(cp / 64), 0x80 + cp % 64)
          elseif cp < 0x10000 then
            out[#out + 1] = string.char(0xE0 + math.floor(cp / 4096), 0x80 + math.floor(cp / 64) % 64, 0x80 + cp % 64)
          else
            out[#out + 1] = string.char(0xF0 + math.floor(cp / 262144), 0x80 + math.floor(cp / 4096) % 64,
              0x80 + math.floor(cp / 64) % 64, 0x80 + cp % 64)
          end
          i = i + 6
        else
          local map = { n = "\n", r = "\r", t = "\t", b = "\b", f = "\f" }
          out[#out + 1] = map[e] or e
          i = i + 2
        end
      else
        local j = s:find('[\\"]', i) or n + 1
        out[#out + 1] = s:sub(i, j - 1)
        i = j
      end
    end
    return nil
  end
  ws()
  if s:sub(i, i) ~= "{" then return nil end
  i = i + 1
  local obj = {}
  while true do
    ws()
    local c = s:sub(i, i)
    if c == "}" then return obj end
    if c == "," then i = i + 1 ws() c = s:sub(i, i) end
    if c ~= '"' then return nil end
    local k = str()
    ws()
    if s:sub(i, i) ~= ":" then return nil end
    i = i + 1
    ws()
    c = s:sub(i, i)
    local v
    if c == '"' then v = str()
    elseif s:sub(i, i + 3) == "true" then v = true i = i + 4
    elseif s:sub(i, i + 4) == "false" then v = false i = i + 5
    elseif s:sub(i, i + 3) == "null" then v = nil i = i + 4
    else
      local num = s:match("^-?%d+%.?%d*[eE]?[-+]?%d*", i)
      if not num or num == "" then return nil end
      v = tonumber(num)
      i = i + #num
    end
    if k == nil then return nil end
    obj[k] = v
  end
end
_G.fruitcraftDecodeFlat = decode_flat

-- readable view of a value (console results, dump())
local function dump(v, depth, indent, seen)
  depth = depth or 2
  indent = indent or ""
  seen = seen or {}
  local t = type(v)
  if t == "string" then return string.format("%q", v) end
  if t ~= "table" then return tostring(v) end
  if seen[v] then return "<cycle " .. tostring(v) .. ">" end
  local keys = {}
  for k in pairs(v) do keys[#keys + 1] = k end
  if depth <= 0 then return "{… " .. #keys .. " keys}" end
  seen[v] = true
  pcall(table.sort, keys, function(a, b)
    local ta, tb = type(a), type(b)
    if ta ~= tb then return ta < tb end
    if ta == "number" or ta == "string" then return a < b end
    return tostring(a) < tostring(b)
  end)
  local parts = {}
  for idx, k in ipairs(keys) do
    if idx > 200 then parts[#parts + 1] = indent .. "  … " .. (#keys - 200) .. " more" break end
    local ks = (type(k) == "string" and k:match("^[%a_][%w_]*$")) and k or ("[" .. dump(k, 0, "", seen) .. "]")
    parts[#parts + 1] = indent .. "  " .. ks .. " = " .. dump(rawget(v, k), depth - 1, indent .. "  ", seen)
  end
  seen[v] = nil
  local mt = getmetatable(v)
  local cls = type(mt) == "table" and type(rawget(mt, "__index")) == "table" and " -- has a class (keys(x) lists it)" or ""
  if #parts == 0 then return "{}" .. cls end
  return "{\n" .. table.concat(parts, ",\n") .. "\n" .. indent .. "}" .. cls
end

local function members(t, out)
  local seen, depth = {}, 0
  while type(t) == "table" and depth < 6 and not seen[t] do
    seen[t] = true
    for k, v in pairs(t) do
      if type(k) == "string" and out[k] == nil then out[k] = type(v) end
    end
    local mt = getmetatable(t)
    local idx = type(mt) == "table" and rawget(mt, "__index") or nil
    t = type(idx) == "table" and idx or nil
    depth = depth + 1
  end
  return out
end

local DATA_PROXY = setmetatable({}, {
  __index = function(_, k) return package.loaded["Data." .. tostring(k)] end,
})

local HELPERS = {}
local console_env = setmetatable({}, {
  __index = function(_, k)
    local h = HELPERS[k]
    if h ~= nil then return h end
    local g = _G[k]
    if g ~= nil then return g end
    if k == "Data" then return DATA_PROXY end
    return nil
  end,
  __newindex = function(_, k, v) _G[k] = v end,
})

HELPERS.dump = function(x, depth) return dump(x, depth or 2) end
HELPERS.keys = function(x)
  local list = {}
  for k, ty in pairs(members(x, {})) do list[#list + 1] = k .. " (" .. ty .. ")" end
  table.sort(list)
  return table.concat(list, "\n")
end
HELPERS.scene = function()
  local okc, composer = pcall(require, "composer")
  if not okc then return "composer not loaded" end
  return "scene " .. tostring(composer.getSceneName("current")) .. ", overlay " .. tostring(composer.getSceneName("overlay"))
end
HELPERS.snapshot = function() return write_snapshot("console") end
HELPERS.find = function(text)
  text = tostring(text or ""):lower()
  local hits = {}
  for k in pairs(_G) do if type(k) == "string" and k:lower():find(text, 1, true) then hits[#hits + 1] = k end end
  for k in pairs(package.loaded) do
    if type(k) == "string" and k:match("^Data%.") and k:lower():find(text, 1, true) then hits[#hits + 1] = k end
  end
  table.sort(hits)
  return table.concat(hits, "\n")
end

local function resolve(path)
  if type(path) ~= "string" or path == "" then return nil end
  if path:match("^Data%.[%w_]+$") and package.loaded[path] ~= nil then return package.loaded[path] end
  local v = console_env
  for part in path:gmatch("[^%.:]+") do
    if type(v) ~= "table" then return nil end
    local ok, x = pcall(function() return v[part] end)
    if not ok then return nil end
    v = x
  end
  return v
end

local LUA_WORDS = { "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "if", "in",
  "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while" }

local function complete(text)
  local chain = tostring(text or ""):match("[%w_%.:]*$") or ""
  local base, last = chain:match("^(.*)[%.:]([%w_]*)$")
  local names = {}
  if base then
    local obj = resolve(base)
    if type(obj) == "table" then members(obj, names) end
    if base == "Data" then
      for k in pairs(package.loaded) do
        if type(k) == "string" and k:match("^Data%.[%w_]+$") then names[k:sub(6)] = "table" end
      end
    end
  else
    last = chain
    members(_G, names)
    for k, v in pairs(HELPERS) do names[k] = type(v) end
    names.Data = names.Data or "table"
    for _, w in ipairs(LUA_WORDS) do names[w] = names[w] or "keyword" end
  end
  local items = {}
  for k, ty in pairs(names) do
    if k:sub(1, #last) == last then items[#items + 1] = k .. (ty == "function" and "(" or "") end
  end
  if #items == 0 then
    local low = last:lower()
    for k, ty in pairs(names) do
      if k:lower():sub(1, #low) == low then items[#items + 1] = k .. (ty == "function" and "(" or "") end
    end
  end
  table.sort(items)
  while #items > 80 do table.remove(items) end
  return chain, items
end

local function run_eval(code)
  local out = {}
  local function cprint(...)
    local parts = {}
    for i = 1, select("#", ...) do parts[#parts + 1] = tostring((select(i, ...))) end
    out[#out + 1] = table.concat(parts, "\t")
  end
  local fn, err = loadstring("return " .. code, "=console")
  if not fn then fn, err = loadstring(code, "=console") end
  if not fn then return false, out, nil, tostring(err) end
  setfenv(fn, console_env)
  local old_print = _G.print
  _G.print = cprint
  console_depth = console_depth + 1
  local res = { n = 0 }
  local function pack(...) res = { n = select("#", ...), ... } end
  pack(pcall(fn))
  console_depth = console_depth - 1
  _G.print = old_print
  if not res[1] then return false, out, nil, tostring(res[2]) end
  local vals = {}
  for i = 2, res.n do vals[#vals + 1] = dump(res[i], 2) end
  return true, out, (#vals > 0) and table.concat(vals, ",\n") or nil, nil
end

-- tables for the inspector
local asset_seen = {}
local function asset_exists(p)
  if asset_seen[p] == nil then
    local f = io.open(ROOT .. "/" .. p, "rb")
    asset_seen[p] = f ~= nil
    if f then f:close() end
  end
  return asset_seen[p]
end

local function image_for(rec)
  local base = package.loaded["Data.BaseCards"]
  local fruits = package.loaded["Data.BaseFruits"]
  local src = rec
  local bid = tonumber(field(rec, "baseId", "base_card_id"))
  if bid and type(base) == "table" and type(base[bid]) == "table" then src = base[bid] end
  local cands = {}
  if field(src, "fruitId") then
    local ic = icon_for(src, fruits)
    if ic then cands[#cands + 1] = ic end
  end
  for _, key in ipairs({ "smallImage", "icon", "image", "picture" }) do
    local v = field(src, key)
    if type(v) == "string" and v ~= "" then
      v = v:gsub("^Assets[^/]*/", "")
      if not v:find("%.png$") then v = v .. ".png" end
      cands[#cands + 1] = "Assets-SD/" .. v
      cands[#cands + 1] = "Assets-SD/Cards/" .. v
    end
  end
  local aid = tonumber(field(src, "avatar_id"))
  if aid then cands[#cands + 1] = string.format("Assets-SD/Avatars/Avatar%d.png", aid) end
  for _, c in ipairs(cands) do if asset_exists(c) then return c end end
  return ""
end

local function sort_keys(list)
  pcall(table.sort, list, function(a, b)
    local ta, tb = type(a[1]), type(b[1])
    if ta ~= tb then return ta == "number" end
    if ta == "number" or ta == "string" then return a[1] < b[1] end
    return tostring(a[1]) < tostring(b[1])
  end)
end

local function build_table(source)
  local t = resolve(source)
  if type(t) ~= "table" then
    return { columns = { "value" }, rows = { { tostring(t) } }, images = { "" }, note = "not a table" }
  end
  local list, recs, n = {}, 0, 0
  for k, v in pairs(t) do
    n = n + 1
    if type(v) == "table" then recs = recs + 1 end
    list[#list + 1] = { k, v }
  end
  sort_keys(list)
  local columns, rows, images = { "key" }, {}, {}
  local note = n .. " entries"
  if recs > 0 and recs * 2 >= n then
    local count = {}
    for _, kv in ipairs(list) do
      if type(kv[2]) == "table" then
        for fk, fv in pairs(kv[2]) do
          local ft = type(fv)
          if type(fk) == "string" and (ft == "string" or ft == "number" or ft == "boolean") then
            count[fk] = (count[fk] or 0) + 1
          end
        end
      end
    end
    local first = { id = 1, name = 2, level = 3, power = 4, rarity = 5 }
    local cols = {}
    for k in pairs(count) do cols[#cols + 1] = k end
    table.sort(cols, function(a, b)
      local pa, pb = first[a] or 99, first[b] or 99
      if pa ~= pb then return pa < pb end
      if count[a] ~= count[b] then return count[a] > count[b] end
      return a < b
    end)
    local base = package.loaded["Data.BaseCards"]
    local with_base = false
    for _, kv in ipairs(list) do
      if type(kv[2]) == "table" and field(kv[2], "baseId", "base_card_id") and not field(kv[2], "name") then with_base = true break end
    end
    if with_base then columns[#columns + 1] = "base name" end
    for i = 1, math.min(#cols, 22) do columns[#columns + 1] = cols[i] end
    for _, kv in ipairs(list) do
      if #rows >= 5000 then note = note .. " (first 5000 shown)" break end
      local rec = kv[2]
      if type(rec) == "table" then
        local row = { type(kv[1]) == "number" and kv[1] or tostring(kv[1]) }
        for c = 2, #columns do
          local name = columns[c]
          local v
          if name == "base name" then
            local b = type(base) == "table" and base[tonumber(field(rec, "baseId", "base_card_id")) or -1]
            v = plain(field(b, "name"))
          else
            v = plain(rawget(rec, name))
          end
          if v == nil then v = "" end
          row[#row + 1] = v
        end
        rows[#rows + 1] = row
        images[#images + 1] = image_for(rec)
      end
    end
  else
    columns = { "key", "type", "value" }
    for _, kv in ipairs(list) do
      if #rows >= 5000 then break end
      local v = kv[2]
      local shown = plain(v)
      if shown == nil then shown = (type(v) == "table") and dump(v, 0) or tostring(v) end
      rows[#rows + 1] = { type(kv[1]) == "number" and kv[1] or tostring(kv[1]), type(v), shown }
      images[#images + 1] = ""
    end
  end
  return { columns = columns, rows = rows, images = images, note = note }
end

local function table_sources()
  local items = { "mainPlayer", "mainPlayer.cards", "mainPlayer.heroSet", "mainPlayer.achievements", "mainPlayer.tribe" }
  local data = {}
  for name, mod in pairs(package.loaded) do
    if type(name) == "string" and name:match("^Data%.[%w_]+$") and type(mod) == "table" then data[#data + 1] = name end
  end
  table.sort(data)
  for _, d in ipairs(data) do items[#items + 1] = d end
  return items
end

local function scene_list()
  local items, seen = {}, {}
  for name in pairs(package.loaded) do
    if type(name) == "string" and name:match("^Scenes%.") then seen[name] = true end
  end
  local okl, lfs = pcall(require, "lfs")
  if okl and type(lfs) == "table" and lfs.dir then
    local okd, iter, state = pcall(lfs.dir, ROOT)
    if okd then
      for f in iter, state do
        local s = type(f) == "string" and f:match("^(Scenes%.[%w_%.]+)%.lu$")
        if s then seen[s] = true end
      end
    end
  end
  for s in pairs(seen) do items[#items + 1] = s end
  table.sort(items)
  local cur, over = "", ""
  local okc, composer = pcall(require, "composer")
  if okc and type(composer) == "table" then
    cur = tostring(composer.getSceneName("current") or "")
    over = tostring(composer.getSceneName("overlay") or "")
  end
  return cur, over, items
end

local function clear_cache()
  local removed, kept = 0, 0
  local okl, lfs = pcall(require, "lfs")
  if not okl or type(lfs) ~= "table" then return 0, "lfs missing" end
  for _, base in ipairs({ system.TemporaryDirectory, system.CachesDirectory }) do
    if base ~= nil then
      local okp, dir = pcall(system.pathForFile, "", base)
      if okp and type(dir) == "string" and dir ~= "" then
        dir = dir:gsub("[/\\]+$", "")
        local okd, iter, state = pcall(lfs.dir, dir)
        if okd then
          for f in iter, state do
            if f ~= "." and f ~= ".." then
              local p = dir .. "/" .. f
              local attr = lfs.attributes and lfs.attributes(p, "mode")
              if attr ~= "directory" and os.remove(p) then removed = removed + 1 else kept = kept + 1 end
            end
          end
        end
      end
    end
  end
  return removed, kept .. " kept"
end

local bridge_replay -- set by the network wrapper below
local HANDLERS = {}
HANDLERS.ping = function(c) bsend({ t = "pong", seq = c.seq }) end
HANDLERS.evalon = function(c)
  BRIDGE.eval = true
  lock_server("Lua eval turned on")
  fclog("bridge", "Lua eval turned on by the launcher")
  bsend({ t = "evalon", seq = c.seq })
end
HANDLERS.eval = function(c)
  if not BRIDGE.eval then
    bsend({ t = "evalres", seq = c.seq, ok = false, err = "Lua eval is off (debug.config: lua_console = 0)" })
    return
  end
  local ok, out, ret, err = run_eval(tostring(c.code or ""))
  for i, l in ipairs(out) do out[i] = mask(l) end
  bsend({ t = "evalres", seq = c.seq, ok = ok, out = out, ret = ret and mask(ret) or nil, err = err and mask(err) or nil })
end
HANDLERS.complete = function(c)
  local target, items = complete(c.text)
  bsend({ t = "completions", seq = c.seq, target = target, items = items })
end
HANDLERS.sources = function(c) bsend({ t = "sources", seq = c.seq, items = table_sources() }) end
HANDLERS.table = function(c)
  local tb = build_table(tostring(c.source or ""))
  for _, row in ipairs(tb.rows) do
    for i, v in ipairs(row) do if type(v) == "string" then row[i] = mask(v) end end
  end
  tb.t, tb.seq, tb.source = "table", c.seq, c.source
  bsend(tb)
end
HANDLERS.resync = function(c)
  local ok, res = pcall(write_snapshot, "workbench")
  bsend({ t = "done", seq = c.seq, what = "resync", ok = ok and res == true, note = ok and "" or tostring(res) })
end
HANDLERS.refetch = function(c)
  local ok, note = false, "not ready"
  if bridge_replay then ok, note = bridge_replay(tostring(c.endpoint or "player/load")) end
  bsend({ t = "done", seq = c.seq, what = "refetch", ok = ok, note = note })
end
HANDLERS.scenes = function(c)
  local cur, over, items = scene_list()
  bsend({ t = "scenes", seq = c.seq, current = cur, overlay = over, items = items })
end
HANDLERS.clearcache = function(c)
  local n, note = clear_cache()
  bsend({ t = "done", seq = c.seq, what = "clearcache", ok = true, note = n .. " file(s) removed, " .. tostring(note) })
end

local function bridge_poll()
  local b = BRIDGE
  if not b then return end
  bridge_flush()
  if not BRIDGE then return end
  for _ = 1, 20 do
    local line, err, partial = b.sock:receive("*l")
    if line then
      line = b.buf .. line
      b.buf = ""
      local cmd = decode_flat(line)
      local h = cmd and HANDLERS[cmd.t]
      if h then
        local ok, e = pcall(h, cmd)
        if not ok then bsend({ t = "error", seq = cmd.seq, err = mask(tostring(e)) }) end
      end
      if not BRIDGE then return end
    else
      if partial and partial ~= "" then b.buf = b.buf .. partial end
      if err == "closed" then bridge_close("closed by the launcher") end
      return
    end
  end
end
_G.fruitcraftBridgePoll = bridge_poll -- tests

do
  local port = tonumber(getenv("FRUITCRAFT_DEVBRIDGE_PORT") or "")
  local token = getenv("FRUITCRAFT_DEVBRIDGE_TOKEN")
  if DEBUG.enabled and port and token and #token >= 16 then
    local oks, socket = pcall(require, "socket")
    if oks and type(socket) == "table" and type(socket.tcp) == "function" then
      local s = socket.tcp()
      s:settimeout(2)
      local okc, err = s:connect("127.0.0.1", port)
      if okc then
        s:settimeout(0)
        pcall(s.setoption, s, "tcp-nodelay", true)
        BRIDGE = { sock = s, out = {}, sent = 0, queued = 0, buf = "", eval = getenv("FRUITCRAFT_LUA_EVAL") == "1" }
        bsend({ t = "hello", token = token, version = 1, lua = _VERSION,
          profile = tonumber(getenv("FRUITCRAFT_PROFILE") or ""), server = plain(rawget(_G, "_serverType")) })
        Runtime:addEventListener("enterFrame", bridge_poll)
        fclog("bridge", "connected to the workbench on 127.0.0.1:" .. port .. " (Lua eval " .. (BRIDGE.eval and "on" or "off") .. ")")
        if BRIDGE.eval then lock_server("lua_console = 1") end
      else
        fclog("bridge", "cannot connect to 127.0.0.1:" .. port .. ": " .. tostring(err))
      end
    else
      fclog("bridge", "LuaSocket not available: " .. tostring(socket))
    end
  end
end

-- ---------------------------------------------------------------------------
-- Diagnostics: runtime errors, every request (debug), player/load (snapshot,
-- server-down hint), an empty stage.
-- ---------------------------------------------------------------------------
Runtime:addEventListener("unhandledError", function(event)
  local msg = tostring(event.errorMessage) .. "\n" .. tostring(event.stackTrace or "")
  fclog("ERROR", msg)
  if DEBUG.errors then dlog("ERROR", msg) end
  alert_once("runtime-error", "خطا در اجرای بازی:\n" .. tostring(event.errorMessage) .. SEND_LOGS)
  return true -- handled: keep the game running instead of a second English dialog
end)

local function key_list(t)
  local keys = {}
  if type(t) == "table" then
    for k, v in pairs(t) do keys[#keys + 1] = tostring(k) .. ":" .. type(v) end
  end
  table.sort(keys)
  return table.concat(keys, ",")
end

-- ---------------------------------------------------------------------------
-- Readable traffic (debug mode only; nothing here runs otherwise).
-- The game does not send its API calls in the clear. Utils.Network builds the
-- body as  edata=<urlEncode(xorEncrypt(json.encode(params)))>&version=2  and
-- runs every answer from its API host through xorDecrypt before json.decode;
-- both live in Utils.Toolbox (a repeating-key XOR with a key built into the
-- game, wrapped in base64). The original bytecode stays untouched: once the
-- game has loaded Utils.Toolbox its two functions are wrapped here, so
--   * a request is captured BEFORE encryption: the plain JSON the game handed
--     to xorEncrypt, paired with the wire body only when xorEncrypt's output is
--     exactly the body's edata (anything else falls back to the game's own
--     xorDecrypt of the edata);
--   * an answer is captured AFTER decryption: what the game's xorDecrypt
--     returned while that request's listener ran (or the decoded event.response
--     the game's handler left behind).
-- The workbench gets both views: decoded and raw (wire). Decoded texts are
-- masked for real secrets only (tokens, passwords, restore keys, device ids,
-- cookies); the unmasked copy stays in this process (last 200 requests) and
-- is sent to the local workbench only when its "show secrets" toggle asks.
-- The wrappers return exactly what the originals return.
-- ---------------------------------------------------------------------------
local TRAFFIC = { hooked = false, in_dec = 0, pending = nil, active = nil, plain = {}, order = {}, done = {} }
local REAL_SECRET_KEYS = { "token", "password", "passwd", "secret", "restore", "udid", "device_id", "deviceid",
  "auth", "cookie", "session", "sessid", "pin_code", "otp" }
local function real_secret_key(k)
  k = tostring(k):lower()
  for _, s in ipairs(REAL_SECRET_KEYS) do
    if k:find(s, 1, true) then return true end
  end
  return false
end

-- masks only real secrets in a decoded text; secret values found are
-- remembered, so they are masked everywhere else too
local function mask_plain(s)
  s = tostring(s)
  if not DEBUG.mask_secrets then return s end
  s = s:gsub('"([%w_%-]+)"(%s*:%s*)"([^"]*)"', function(k, sep, v)
    if real_secret_key(k) and v ~= "" then
      remember_secret(v)
      return '"' .. k .. '"' .. sep .. '"***"'
    end
  end)
  s = s:gsub('"([%w_%-]+)"(%s*:%s*)(%d%d%d%d%d%d+)', function(k, sep, v)
    if real_secret_key(k) then remember_secret(v) return '"' .. k .. '"' .. sep .. '"***"' end
  end)
  s = s:gsub("([?&])([%w_%-]+)=([^&%s]*)", function(p, k, v)
    if real_secret_key(k) and v ~= "" then return p .. k .. "=***" end
  end)
  for v in pairs(SECRET_VALUES) do
    local i = 1
    while true do
      local a, b = s:find(v, i, true)
      if not a then break end
      s = s:sub(1, a - 1) .. "***" .. s:sub(b + 1)
      i = a + 3
    end
  end
  return s
end

-- valid UTF-8 only (the launcher reads text lines): bad bytes become "?"
local function utf8_clean(s)
  if not s:find("[\128-\255]") then return s end
  local out, i, n = {}, 1, #s
  while i <= n do
    local c = s:byte(i)
    local len = c < 0x80 and 1 or (c >= 0xC2 and c <= 0xDF) and 2 or (c >= 0xE0 and c <= 0xEF) and 3
      or (c >= 0xF0 and c <= 0xF4) and 4 or 0
    local ok = len > 0 and i + len - 1 <= n
    if ok then
      for j = i + 1, i + len - 1 do
        local d = s:byte(j)
        if d < 0x80 or d > 0xBF then ok = false break end
      end
    end
    if ok then
      out[#out + 1] = s:sub(i, i + len - 1)
      i = i + len
    else
      out[#out + 1] = "?"
      i = i + 1
    end
  end
  return table.concat(out)
end

-- text a person can read (JSON or words), not leftover cipher bytes
local function readable(d)
  if type(d) ~= "string" or d == "" then return false end
  if d:find("[%z\1-\8\11\12\14-\31]") then return false end
  return true
end

local function url_unescape(s)
  return (s:gsub("%%(%x%x)", function(h) return string.char(tonumber(h, 16)) end))
end

local COOKIE_ATTR = { path = true, domain = true, expires = true, ["max-age"] = true, samesite = true,
  secure = true, httponly = true, priority = true }
-- header table -> "Name: value" lines (sorted); masked = real secrets hidden
local function headers_text(h, masked)
  if type(h) ~= "table" then return nil end
  local keys = {}
  for k in pairs(h) do keys[#keys + 1] = tostring(k) end
  table.sort(keys)
  local lines = {}
  for _, k in ipairs(keys) do
    local v = tostring(h[k])
    if masked and DEBUG.mask_secrets then
      local lk = k:lower()
      if lk == "cookie" or lk == "set-cookie" or lk == "authorization" or real_secret_key(lk) then
        -- every cookie value; Set-Cookie attributes (path, expires, ...) stay readable
        v = v:gsub("([^;,%s=]+)=([^;,]*)", function(n, x)
          if COOKIE_ATTR[n:lower()] or x == "" then return nil end
          remember_secret(x)
          return n .. "=***"
        end)
        if not v:find("=", 1, true) and v ~= "" then v = "***" end
      else
        v = mask_plain(v)
      end
    end
    lines[#lines + 1] = k .. ": " .. v
  end
  return utf8_clean(table.concat(lines, "\n"))
end

-- the game's own xorDecrypt on a cipher text (base64); nil when it is not one
local function game_decrypt(text)
  local dec = TRAFFIC.orig_dec
  if not dec or type(text) ~= "string" or #text < 4 or not text:find("^[%w+/=\r\n]+$") then return nil end
  TRAFFIC.in_dec = TRAFFIC.in_dec + 1
  local ok, d = pcall(dec, text)
  TRAFFIC.in_dec = TRAFFIC.in_dec - 1
  if ok and readable(d) then return d end
  return nil
end

-- wraps Utils.Toolbox.xorEncrypt / xorDecrypt (once)
local function hook_toolbox(tb)
  if TRAFFIC.hooked or not DEBUG.enabled or type(tb) ~= "table" then return end
  local enc, dec = rawget(tb, "xorEncrypt"), rawget(tb, "xorDecrypt")
  if type(enc) ~= "function" or type(dec) ~= "function" then return end
  TRAFFIC.hooked, TRAFFIC.orig_enc, TRAFFIC.orig_dec = true, enc, dec
  local function after_enc(plain, ...)
    local out = ...
    -- xorDecrypt calls xorEncrypt itself (XOR both ways): not a request
    if TRAFFIC.in_dec == 0 and type(plain) == "string" and type(out) == "string" then
      TRAFFIC.pending = { plain = plain, out = out }
    end
    return ...
  end
  tb.xorEncrypt = function(s, ...) return after_enc(s, enc(s, ...)) end
  local function after_dec(...)
    TRAFFIC.in_dec = math.max(0, TRAFFIC.in_dec - 1)
    local out = ...
    local id = TRAFFIC.active
    if id and type(out) == "string" then
      TRAFFIC.active = nil
      TRAFFIC.on_res_decoded(id, out, "xorDecrypt")
    end
    return ...
  end
  tb.xorDecrypt = function(s, ...)
    TRAFFIC.in_dec = TRAFFIC.in_dec + 1
    return after_dec(dec(s, ...))
  end
  GUARDED[tb.xorEncrypt] = true
  GUARDED[tb.xorDecrypt] = true
  fclog("net", "readable traffic: the game's xorEncrypt / xorDecrypt are watched (debug mode)")
end
if DEBUG.enabled then
  local orig_require = require
  _G.require = function(name, ...)
    local m = orig_require(name, ...)
    if not TRAFFIC.hooked and name == "Utils.Toolbox" then pcall(hook_toolbox, m) end
    return m
  end
end
local function ensure_hooks()
  if not TRAFFIC.hooked and DEBUG.enabled then pcall(hook_toolbox, package.loaded["Utils.Toolbox"]) end
end

-- the plain JSON of a wire body ("edata=...&version=2"), and how it was found
local function decode_request(body)
  if type(body) ~= "string" then return nil end
  local ed = body:match("^edata=([^&]*)") or body:match("&edata=([^&]*)")
  local p = TRAFFIC.pending
  TRAFFIC.pending = nil
  if not ed then return nil end
  local enc = url_unescape(ed)
  if p and (p.out == enc or p.out == ed) and readable(p.plain) then return p.plain, "xorEncrypt" end
  local d = game_decrypt(enc)
  if d then return d, "xorDecrypt" end
  return nil
end

-- unmasked copies for the workbench's "show secrets" (memory only)
local function keep_plain(id, field, value)
  local p = TRAFFIC.plain[id]
  if not p then
    p = {}
    TRAFFIC.plain[id] = p
    TRAFFIC.order[#TRAFFIC.order + 1] = id
    if #TRAFFIC.order > 200 then
      local old = table.remove(TRAFFIC.order, 1)
      TRAFFIC.plain[old], TRAFFIC.done[old] = nil, nil
    end
  end
  p[field] = value
end

TRAFFIC.on_res_decoded = function(id, text, via)
  if TRAFFIC.done[id] then return end
  TRAFFIC.done[id] = true
  if not readable(text) then return end
  local clean = utf8_clean(text)
  keep_plain(id, "res", clean)
  bsend({ t = "resdec", id = id, via = via, bytes = #text, body = mask_plain(clean):sub(1, 1048576) })
  if DEBUG_LOG and DEBUG.network and DEBUG.network_bodies then
    dlog("NET<", string.format("#%d decoded (%s): %s", id, via, body_text(mask_plain(clean))))
  end
end

HANDLERS.reveal = function(c)
  local id = tonumber(c.id)
  local p = id and TRAFFIC.plain[id]
  if not p then
    bsend({ t = "revealed", seq = c.seq, id = id or -1, ok = false })
    return
  end
  fclog("bridge", "secrets shown in the workbench for request #" .. id .. " (local only)")
  bsend({ t = "revealed", seq = c.seq, id = id, ok = true, url = p.url, req = p.req, res = p.res,
    reqh = p.reqh, resh = p.resh })
end
_G.fruitcraftTraffic = TRAFFIC -- tests

if type(network) == "table" and type(network.request) == "function" then
  local orig_request = network.request
  local failures = 0
  local schema_logged = false
  local seq = 0
  -- the game's last read requests (memory only), repeated unchanged by the
  -- workbench's "fetch fresh data"
  local last_reads = {}
  -- one request event for the workbench: raw (wire) body plus the decoded one
  local function send_req(n, u, method, params, replay)
    local body = type(params) == "table" and params.body or nil
    local dec, via = nil, nil
    if type(body) == "string" then dec, via = decode_request(body) end
    if dec then dec = utf8_clean(dec) end
    local headers = type(params) == "table" and params.headers or nil
    keep_plain(n, "url", u)
    keep_plain(n, "req", dec)
    keep_plain(n, "reqh", headers_text(headers, false))
    bsend({ t = "req", id = n, replay = replay or nil, time = now_text(), method = tostring(method or "GET"), url = mask(u),
      body = body ~= nil and utf8_clean(mask(tostring(body)):sub(1, 65536)) or nil,
      dec = dec and mask_plain(dec):sub(1, 262144) or nil, via = via,
      headers = headers_text(headers, true) })
    return dec, via
  end
  local function send_res(n, event, started)
    local resp = event and event.response
    local text = type(resp) == "string" and resp or (resp ~= nil and ("<" .. type(resp) .. ">") or "")
    keep_plain(n, "resh", headers_text(event and event.responseHeaders, false))
    bsend({ t = "res", id = n, status = tonumber(event and event.status) or -1, error = (event and event.isError) and true or false,
      ms = math.floor(clock_ms() - started + 0.5), bytes = #text, body = utf8_clean(mask(text):sub(1, 262144)),
      headers = headers_text(event and event.responseHeaders, true) })
    return text
  end
  network.request = function(url, method, listener, params)
    local u = tostring(url)
    if BRIDGE and not is_read(u) and (from_console() or (server_lock and not plain_file(u, method))) then
      seq = seq + 1
      TRAFFIC.pending = nil
      fclog("bridge", "BLOCKED (" .. (server_lock and "session read-only" or "console code") .. ", not a read endpoint): "
        .. tostring(method) .. " " .. endpoint_of(u))
      dlog("ERROR", "BLOCKED console request " .. tostring(method) .. " " .. u)
      bsend({ t = "blocked", id = seq, time = now_text(), method = tostring(method or "GET"), url = mask(u) })
      return nil
    end
    local is_load = u:find("player/load", 1, true) ~= nil
    local net_debug = DEBUG_LOG and DEBUG.network
    if not is_load and not net_debug and not BRIDGE then
      return orig_request(url, method, listener, params)
    end
    ensure_hooks()
    TRAFFIC.in_dec = 0
    seq = seq + 1
    local n = seq
    local started = clock_ms()
    local dec, via
    if BRIDGE then
      if is_read(u) then last_reads[endpoint_of(u)] = { url = url, method = method, params = params } end
      dec, via = send_req(n, u, method, params)
    elseif net_debug and DEBUG.network_bodies and type(params) == "table" then
      dec, via = decode_request(params.body)
    else
      TRAFFIC.pending = nil
    end
    if net_debug then
      local line = string.format("#%d %s %s", n, tostring(method), u)
      if DEBUG.network_bodies and type(params) == "table" and params.body ~= nil then
        line = line .. "  body=" .. body_text(params.body)
        if dec then line = line .. "  decoded(" .. via .. ")=" .. body_text(mask_plain(dec)) end
      end
      dlog("NET>", line)
    end
    local function watched(event)
      local raw = event and event.response
      if BRIDGE then send_res(n, event, started) end
      if net_debug then
        local line = string.format("#%d %s status=%s%s %s", n, u, tostring(event and event.status),
          (event and event.isError) and " ERROR" or "",
          event and event.response and ("(" .. #tostring(event.response) .. " bytes)") or "")
        if DEBUG.network_bodies and event and event.response ~= nil then
          line = line .. "  response=" .. body_text(event.response)
        end
        dlog("NET<", line)
      end
      local result
      if type(listener) == "function" then
        -- the game's xorDecrypt during its own handler is this answer, decoded
        TRAFFIC.active = n
        result = listener(event)
        if TRAFFIC.active == n then TRAFFIC.active = nil end
        local now = event and event.response
        if not TRAFFIC.done[n] and type(now) == "string" and now ~= raw then
          TRAFFIC.on_res_decoded(n, now, "handler")
        end
      end
      if is_load then
        local bad = event == nil or event.isError or (tonumber(event.status) or 0) <= 0
        if bad then
          failures = failures + 1
          fclog("net", string.format("player/load failed (%d) status=%s", failures, tostring(event and event.status)))
          if failures == 3 then
            local host = SERVER_HOSTS[_G._serverType] or "fruitcraft"
            alert_once("net-down",
              "بازی نمی‌تواند به سرور خودش وصل شود (" .. host .. ").\n\n" ..
              "اینترنت را بررسی کن. اگر در ایران هستی سرور «ایران» و اگر خارج از ایران " ..
              "یا با فیلترشکن هستی سرور «جهانی» را در لانچر انتخاب کن." .. SEND_LOGS)
          end
        else
          failures = 0
          fclog("net", "player/load ok, status=" .. tostring(event.status))
          local okj, json = pcall(require, "json")
          local okd, data = false, nil
          if okj and type(json) == "table" and type(event.response) == "string" then
            okd, data = pcall(json.decode, event.response)
          end
          if okd and type(data) == "table" and type(data.data) == "table" then
            last_load = data.data
          end
          if not schema_logged then
            schema_logged = true
            -- the answer's shape (key names and types only, never values)
            if okd and type(data) == "table" then
              fclog("schema", "player/load: " .. key_list(data))
              if type(data.data) == "table" then
                fclog("schema", "player/load data: " .. key_list(data.data))
                fclog("schema", "player/load data.avatar_id = " .. tostring(data.data.avatar_id))
              end
            else
              fclog("schema", "player/load answer is not plain JSON (" .. #tostring(event.response) .. " bytes)")
            end
            local mp = rawget(_G, "mainPlayer")
            if type(mp) == "table" then fclog("schema", "mainPlayer: " .. key_list(mp)) end
          end
          snapshot_soon("player/load", 500)
        end
      end
      return result
    end
    if not is_load then
      fclog("net", tostring(method) .. " " .. (u:match("^[^?]*") or u))
    else
      fclog("net", tostring(method) .. " " .. u)
    end
    return orig_request(url, method, watched, params)
  end
  -- repeats the game's own last read request of an endpoint, unchanged; the
  -- answer goes to the workbench only (a player/load answer also refreshes the
  -- buildings data and the profile snapshot)
  bridge_replay = function(ep)
    local r = last_reads[ep]
    if not r then return false, "the game has not sent " .. tostring(ep) .. " yet" end
    if not is_read(r.url) then return false, "not a read endpoint" end
    seq = seq + 1
    local n = seq
    local started = clock_ms()
    local u = tostring(r.url)
    TRAFFIC.pending = nil
    send_req(n, u, r.method, r.params, true)
    fclog("bridge", "fetch fresh: repeating the game's " .. ep .. " request")
    orig_request(r.url, r.method, function(event)
      local text = send_res(n, event, started)
      -- no game handler runs for a repeat: its answer is decoded with the
      -- game's own xorDecrypt here
      local plain = game_decrypt(text)
      if plain then TRAFFIC.on_res_decoded(n, plain, "xorDecrypt") end
      fclog("bridge", "fetch fresh " .. ep .. ": status " .. tostring(event and event.status))
      if ep == "player/load" and event and not event.isError then
        local okj, json = pcall(require, "json")
        if okj and type(json) == "table" then
          local okd, data = pcall(json.decode, plain or text)
          if okd and type(data) == "table" and type(data.data) == "table" then last_load = data.data end
        end
        snapshot_soon("fetch fresh", 300)
      end
    end, r.params)
    return true, "sent " .. ep
  end
else
  fclog("WARN", "network library not available")
end

-- Debug session only: the read-only guard at the network layer (see the
-- bridge header). network.request is guarded above; here network.upload,
-- network.download, LuaSocket and the debug library's upvalue access.
if BRIDGE then
  local seqb = 0
  local function blocked(kind, method, u, why)
    seqb = seqb + 1
    fclog("bridge", "BLOCKED (" .. why .. "): " .. kind .. " " .. tostring(method) .. " " .. endpoint_of(u))
    bsend({ t = "blocked", id = 1000000 + seqb, time = now_text(), method = tostring(method or kind), url = mask(tostring(u)) })
  end
  local function guarded_now() return server_lock or from_console() end
  if type(network) == "table" then
    if type(network.request) == "function" then GUARDED[network.request] = true end
    if bridge_replay then GUARDED[bridge_replay] = true end
    local up = network.upload
    if type(up) == "function" then
      network.upload = function(url, method, ...)
        if guarded_now() then return blocked("upload", method, url, "uploads are off while the console is on") end
        return up(url, method, ...)
      end
      GUARDED[network.upload] = true
    end
    local down = network.download
    if type(down) == "function" then
      network.download = function(url, method, ...)
        if not is_read(url) and guarded_now() and not plain_file(url, method) then
          return blocked("download", method, url, "not a read endpoint")
        end
        return down(url, method, ...)
      end
      GUARDED[network.download] = true
    end
  end
  -- LuaSocket: while guarded, a connection may only reach this machine, and on
  -- any other connection only chat subscribe / keep-alive lines are sent
  local loopback = setmetatable({}, { __mode = "k" })
  local function is_loop(h) h = tostring(h) return h == "127.0.0.1" or h == "localhost" or h == "::1" end
  local function safe_line(data)
    local d = tostring(data)
    return d:find("^__SUBSCRIBE__") ~= nil or d:find("^__UNSUBSCRIBE__") ~= nil or d == "" or d:find("^%s+$") ~= nil
  end
  local patched = {}
  local function patch_class(obj)
    local okm, mt = pcall(debug.getmetatable, obj)
    if not okm or type(mt) ~= "table" or type(mt.__index) ~= "table" or patched[mt] then return end
    patched[mt] = true
    local idx = mt.__index
    local c, sd = idx.connect, idx.send
    if type(c) == "function" then
      idx.connect = function(self, host, ...)
        if guarded_now() and not is_loop(host) then
          fclog("bridge", "BLOCKED (session read-only): socket connect to " .. tostring(host))
          return nil, "blocked by the workbench (server side read-only)"
        end
        loopback[self] = is_loop(host)
        return c(self, host, ...)
      end
      GUARDED[idx.connect] = true
    end
    if type(sd) == "function" then
      idx.send = function(self, data, ...)
        if guarded_now() and loopback[self] ~= true then
          if loopback[self] == nil then
            local okp, h = pcall(self.getpeername, self)
            loopback[self] = okp and is_loop(h) or false
          end
          if not loopback[self] and not safe_line(data) then
            fclog("bridge", "BLOCKED (session read-only): socket send of " .. #tostring(data) .. " bytes")
            return nil, "blocked by the workbench (server side read-only)"
          end
        end
        return sd(self, data, ...)
      end
      GUARDED[idx.send] = true
    end
  end
  local oks, socket = pcall(require, "socket")
  if oks and type(socket) == "table" then
    pcall(patch_class, BRIDGE.sock) -- the connected (client) class
    loopback[BRIDGE.sock] = true
    if type(socket.tcp) == "function" then
      local okt, t = pcall(socket.tcp)
      if okt and t then pcall(patch_class, t) pcall(function() t:close() end) end -- the master class
    end
    local sconnect = socket.connect
    if type(sconnect) == "function" then
      socket.connect = function(host, ...)
        if guarded_now() and not is_loop(host) then
          fclog("bridge", "BLOCKED (session read-only): socket.connect to " .. tostring(host))
          return nil, "blocked by the workbench (server side read-only)"
        end
        local s2, e = sconnect(host, ...)
        if s2 then pcall(patch_class, s2) loopback[s2] = is_loop(host) end
        return s2, e
      end
      GUARDED[socket.connect] = true
    end
  end
  -- the originals stay out of reach of debug.getupvalue / setupvalue
  local gu, su = debug.getupvalue, debug.setupvalue
  if type(gu) == "function" then
    debug.getupvalue = function(f, i)
      if GUARDED[f] then return nil end
      return gu(f, i)
    end
    GUARDED[debug.getupvalue] = true
  end
  if type(su) == "function" then
    debug.setupvalue = function(f, i, v)
      if GUARDED[f] then return nil end
      return su(f, i, v)
    end
    GUARDED[debug.setupvalue] = true
  end
end

-- Scene changes (debug stream + snapshot refresh) and value changes.
do
  local okc, composer = pcall(require, "composer")
  if okc and type(composer) == "table" then
    for _, name in ipairs({ "gotoScene", "showOverlay", "hideOverlay" }) do
      local fn = composer[name]
      if type(fn) == "function" then
        composer[name] = function(...)
          local target = select(1, ...)
          if DEBUG_LOG and DEBUG.scenes then
            dlog("SCENE", name .. "(" .. (type(target) == "string" and target or "") .. ")")
          end
          if BRIDGE then bsend({ t = "scene", call = name, target = type(target) == "string" and target or "" }) end
          if name == "gotoScene" and rawget(_G, "mainPlayer") then snapshot_soon("scene " .. tostring(target), 1500) end
          return fn(...)
        end
      end
    end
  end
  if DEBUG_LOG and DEBUG.values then
    local WATCH = { "name", "level", "xp", "rank", "power", "gold", "nectar", "leagueRank", "leagueId",
      "activeHeroID", "isNameTemp", "potionAmount", "newMessageNumber", "wonBattleNum", "lostBattleNum",
      "restoreKey", "tutorial_id", "tutorial_index" }
    local last = {}
    local last_cards
    local function poll()
      local p = rawget(_G, "mainPlayer")
      if type(p) == "table" then
        for _, k in ipairs(WATCH) do
          local v = plain(field(p, k))
          if k == "restoreKey" then remember_secret(v) end
          if v ~= last[k] then
            if last[k] ~= nil or v ~= nil then
              dlog("VAL", "mainPlayer." .. k .. ": " .. tostring(last[k]) .. " -> " .. tostring(v))
            end
            last[k] = v
          end
        end
        local cards = field(p, "cards")
        local n = 0
        if type(cards) == "table" then for _ in pairs(cards) do n = n + 1 end end
        if n ~= last_cards then
          dlog("VAL", "mainPlayer.cards: " .. tostring(last_cards) .. " -> " .. n .. " cards")
          last_cards = n
        end
      end
      local back = rawget(_G, "_backAction")
      back = type(back) == "string" and back or type(back)
      if back ~= last._backAction then
        dlog("VAL", "_backAction: " .. tostring(last._backAction) .. " -> " .. tostring(back))
        last._backAction = back
      end
    end
    pcall(timer.performWithDelay, 1000, function() pcall(poll) end, 0)
  end
  -- keep the snapshot fresh while playing (only rewritten when it changed)
  pcall(timer.performWithDelay, 60000, function() if rawget(_G, "mainPlayer") then snapshot_soon("periodic", 10) end end, 0)
end

do
  local ticks = 0
  local function watch()
    ticks = ticks + 1
    local ok, n = pcall(function() return display.getCurrentStage().numChildren end)
    n = ok and n or -1
    if ticks == 2 or ticks == 6 then
      fclog("watch", string.format("t=%ds stage children=%d", ticks * 5, n))
    end
    if n == 0 and ticks == 6 then
      alert_once("empty-stage",
        "بازی بعد از ۳۰ ثانیه هنوز چیزی نکشیده است.\n\n" ..
        "درایور کارت گرافیک را به‌روز کن (بازی به OpenGL 2.1 نیاز دارد)." .. SEND_LOGS)
    end
    if ticks < 6 then timer.performWithDelay(5000, watch) end
  end
  timer.performWithDelay(5000, watch)
end

-- ---------------------------------------------------------------------------
-- Desktop stand-ins for what the phone builds provide natively.
-- ---------------------------------------------------------------------------

-- FRUITCRAFT_DEBUG=1: the game's own print()/log output goes to the log too
-- (debug.config print = 1: to the debug stream).
if getenv("FRUITCRAFT_DEBUG") == "1" or (DEBUG_LOG and DEBUG.print) then
  local to_engine_log = getenv("FRUITCRAFT_DEBUG") == "1"
  local orig_print = print
  local lines = 0
  print = function(...)
    local parts = {}
    for i = 1, select("#", ...) do parts[#parts + 1] = tostring((select(i, ...))) end
    lines = lines + 1
    if lines <= 20000 then
      local text = table.concat(parts, "\t")
      if #text > 2000 then text = text:sub(1, 2000) .. " ...(" .. #text .. " bytes)" end
      if to_engine_log then fclog("print", text) end
      if DEBUG_LOG and DEBUG.print then dlog("PRINT", text) end
    end
    return orig_print(...)
  end
end

-- todNative: the bridge object TOD Studio's Android/iOS shells inject into
-- Lua (Firebase, AppMetrica, Metrix, Tapsell, Myket, Crisp, ...). Without it
-- main.lu stops with "Invalid Build". On the PC every SDK call is a no-op;
-- "Get..." operations answer with a plain string, callback setters keep the
-- callback (it is never called: there is no native side to answer).
do
  local function device_id()
    local ok, id = pcall(system.getInfo, "deviceID")
    return (ok and type(id) == "string") and id or ""
  end
  local answers = {
    GetDeviceId = device_id,
    GetAnalyticsInstallationId = device_id,
    GetAppInstanceId = device_id,
  }
  local callbacks = {}
  local logged = {}
  local function call(name, params)
    local op = type(params) == "table" and params.operation or nil
    local key = name .. ":" .. tostring(op)
    if not logged[key] then
      logged[key] = true
      fclog("todNative", key)
    end
    if type(params) == "function" then
      callbacks[name] = params
      return nil
    end
    if op and answers[op] then return answers[op]() end
    if op and op:match("^Get") then return "" end
    return nil
  end
  local bridge = setmetatable({ desktop = true, callbacks = callbacks }, {
    __index = function(t, name)
      if type(name) ~= "string" then return nil end
      local fn = function(params, ...) return call(name, params, ...) end
      rawset(t, name, fn)
      return fn
    end,
  })
  if _G.todNative == nil then _G.todNative = bridge end
end

-- "store" (in-app purchases) only exists on the phone runtimes. The game
-- requires it at start-up; on the PC it reports "no store".
do
  local ok, mod = pcall(require, "store")
  if not ok or type(mod) ~= "table" then
    package.loaded.store = nil
    package.preload.store = function()
      local noop = function() end
      return {
        availableStores = {}, target = "none", isActive = false,
        canMakePurchases = false, canLoadProducts = false,
        init = noop, loadProducts = noop, purchase = noop, restore = noop,
        finishTransaction = noop, consumePurchase = noop,
      }
    end
    fclog("boot", "store library missing, desktop stand-in installed")
  end
end

-- Back button: the game listens for the Android "back" key only on Android.
-- On the PC the Escape key does the same thing (same rules as main.lu's
-- handler; "exit" is ignored so Escape never closes the game).
Runtime:addEventListener("key", function(event)
  if event.keyName ~= "escape" or event.phase ~= "up" then return false end
  local action = _G._backAction
  fclog("key", "escape -> back (" .. tostring(action) .. ")")
  if action == nil or action == "exit" then return true end
  local ok, err = pcall(function()
    local composer = require("composer")
    if action == "hideOverlay" then
      composer.hideOverlay()
    elseif type(action) == "string" then
      composer.gotoScene(action)
    elseif type(action) == "function" then
      action()
    end
  end)
  if not ok then fclog("ERROR", "back action: " .. tostring(err)) end
  return true
end)

-- ---------------------------------------------------------------------------
-- Run the original game.
-- ---------------------------------------------------------------------------
local function fatal(text)
  fclog("FATAL", text)
  local shown = pcall(native.showAlert, "Fruitcraft", text, { "باشه" }, function()
    native.requestExit()
  end)
  if not shown then native.requestExit() end
end

local main_data = read_file(ROOT .. "/main.lu")
if not main_data then
  fatal("فایل‌های بازی پیدا نشد (main.lu).\n\nکل پوشهٔ بازی را از فایل zip دوباره استخراج کن.\n\nمسیر: " .. ROOT)
  return
end
local main_fn, compile_err = loadstring(main_data, "@main.lu")
if not main_fn then
  fatal("بایت‌کد اصلی بازی (main.lu) خوانده نشد:\n" .. tostring(compile_err) .. SEND_LOGS)
  return
end
local ok, run_err = pcall(main_fn)
if not ok then
  fclog("ERROR", "main.lu: " .. tostring(run_err))
  alert_once("boot-error", "خطا در شروع بازی:\n" .. tostring(run_err) .. SEND_LOGS)
end

-- FRUITCRAFT_DEBUG=1: log every scene / overlay change (used by the CI run).
if getenv("FRUITCRAFT_DEBUG") == "1" then
  local last
  timer.performWithDelay(1000, function()
    local okc, composer = pcall(require, "composer")
    if not okc then return end
    local state = string.format("scene=%s overlay=%s back=%s",
      tostring(composer.getSceneName("current")), tostring(composer.getSceneName("overlay")),
      tostring(_G._backAction))
    if state ~= last then
      last = state
      fclog("scene", state)
    end
  end, 0)
end
