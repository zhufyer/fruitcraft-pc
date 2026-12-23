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
--    FRUITCRAFT_PROFILE    launcher profile number 1..4 (logged)
--    FRUITCRAFT_PROFILE_ISOLATION
--                          "1": profiles 2..4 get their own save folder and
--                          device id (used on Windows, where all profiles
--                          share one engine sandbox; the Linux launcher gives
--                          each profile its own Wine prefix instead).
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

application = application or {}
application.content = {
  width = 960, height = 640, scale = "letterbox", fps = 60,
  xAlign = "center", yAlign = "center",
  imageSuffix = { ["@2x"] = 1.5, ["@3x"] = 2.5 },
  antialias = true,
}

-- ---------------------------------------------------------------------------
-- Profile isolation (Windows launcher): profiles 2..4 get their own save
-- folder inside the engine's Documents directory and their own device id.
-- Profile 1 keeps the plain folder and id, so saves from 0.1.x stay intact.
-- ---------------------------------------------------------------------------
do
  local profile = tonumber(getenv("FRUITCRAFT_PROFILE") or "")
  fclog("boot", "profile=" .. tostring(profile))
  if getenv("FRUITCRAFT_PROFILE_ISOLATION") == "1" and profile and profile >= 2 and profile <= 4 then
    local ok, err = pcall(function()
      local docs = system.pathForFile("", system.DocumentsDirectory)
      local sub = "fruitcraft-profile-" .. profile
      local lfs = require("lfs")
      lfs.mkdir(docs .. "/" .. sub)

      local orig_path = system.pathForFile
      system.pathForFile = function(name, base)
        if base == system.DocumentsDirectory then
          if name == nil or name == "" then
            return orig_path(sub, base)
          end
          return orig_path(sub .. "/" .. name, base)
        end
        return orig_path(name, base)
      end

      local orig_info = system.getInfo
      local salted
      system.getInfo = function(key, ...)
        local v = orig_info(key, ...)
        if key == "deviceID" and type(v) == "string" then
          if not salted then
            salted = crypto.digest(crypto.md5, v .. "|fruitcraft-pc-profile-" .. profile)
          end
          return salted
        end
        return v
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
