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
-- Diagnostics: runtime errors, the player/load request, an empty stage.
-- ---------------------------------------------------------------------------
Runtime:addEventListener("unhandledError", function(event)
  local msg = tostring(event.errorMessage) .. "\n" .. tostring(event.stackTrace or "")
  fclog("ERROR", msg)
  alert_once("runtime-error", "خطا در اجرای بازی:\n" .. tostring(event.errorMessage) .. SEND_LOGS)
  return true -- handled: keep the game running instead of a second English dialog
end)

if type(network) == "table" and type(network.request) == "function" then
  local orig_request = network.request
  local failures = 0
  network.request = function(url, method, listener, params)
    local u = tostring(url)
    if not u:find("player/load", 1, true) or type(listener) ~= "function" then
      return orig_request(url, method, listener, params)
    end
    local function watched(event)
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
      end
      return listener(event)
    end
    fclog("net", tostring(method) .. " " .. u)
    return orig_request(url, method, watched, params)
  end
else
  fclog("WARN", "network library not available")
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

-- FRUITCRAFT_DEBUG=1: the game's own print()/log output goes to the log too.
if getenv("FRUITCRAFT_DEBUG") == "1" then
  local orig_print = print
  local lines = 0
  print = function(...)
    local parts = {}
    for i = 1, select("#", ...) do parts[#parts + 1] = tostring((select(i, ...))) end
    lines = lines + 1
    if lines <= 20000 then
      local text = table.concat(parts, "\t")
      if #text > 2000 then text = text:sub(1, 2000) .. " ...(" .. #text .. " bytes)" end
      fclog("print", text)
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
