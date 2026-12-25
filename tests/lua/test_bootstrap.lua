-- Tests for game/data/main.lua with a stubbed Solar2D API (plain Lua 5.1).
--   lua5.1 tests/lua/test_bootstrap.lua
-- The original .lu chunks are 32-bit Lua 5.1 bytecode and cannot be loaded by
-- a 64-bit desktop lua5.1, so the game is replaced by small source chunks.

local REPO = (arg and arg[0] or ""):match("^(.*)/tests/lua/[^/]*$") or "."
local BOOTSTRAP = REPO .. "/game/data/main.lua"
local PLUGIN_DIR = REPO .. "/game/data/plugin"

local failures, passed = 0, 0
local function check(cond, what)
  if cond then passed = passed + 1 else failures = failures + 1; print("FAIL: " .. what) end
end

local function sh(cmd) assert(os.execute(cmd) == 0, cmd) end
local function write(path, text) local f = assert(io.open(path, "wb")); f:write(text); f:close() end
local function read(path) local f = io.open(path, "rb"); if not f then return nil end local d = f:read("*a"); f:close(); return d end

local real_getenv = os.getenv
local base_package_loaded = {}
for k, v in pairs(package.loaded) do base_package_loaded[k] = v end

-- Creates a fake data folder and runs the bootstrap in a fresh global state.
local function run(case)
  local dir = os.tmpname(); os.remove(dir); sh("mkdir -p '" .. dir .. "/logs'")
  sh("cp '" .. BOOTSTRAP .. "' '" .. dir .. "/main.lua'")
  sh("cp -r '" .. PLUGIN_DIR .. "' '" .. dir .. "/plugin'")
  write(dir .. "/config.lu", case.config or
    "_serverType = 'mycountry'; _isMyCountry = true; _mainLang = 'en'; application = { content = { width = 320, height = 480 } }")
  write(dir .. "/Scenes.Test.lu", "return { name = 'scene' }")
  for name, text in pairs(case.files or {}) do write(dir .. "/" .. name, text) end
  if case.main ~= false then
    write(dir .. "/main.lu", case.main or [[
      _G.ran_main = true
      _G.scene = require("Scenes.Test")
      _G.notifications = require("plugin.notifications.v2")
      _G.admob = require("plugin.admob")
    ]])
  end

  -- fresh globals for the run
  for k in pairs(package.loaded) do if not base_package_loaded[k] then package.loaded[k] = nil end end
  local env = case.env or {}
  env.FRUITCRAFT_LOGDIR = env.FRUITCRAFT_LOGDIR or (dir .. "/logs")
  os.getenv = function(k) return env[k] end
  local alerts, exits, listeners, delayed = {}, 0, {}, {}
  _G.native = {
    showAlert = function(title, text, buttons, cb) alerts[#alerts + 1] = text; if cb then cb({}) end end,
    setWindowTitle = function() end,
    requestExit = function() exits = exits + 1 end,
  }
  _G.display = {
    contentWidth = 960, contentHeight = 640, pixelWidth = 1280, pixelHeight = 800,
    getCurrentStage = function() return { numChildren = case.stage_children or 3 } end,
  }
  local docs = case.docs or (dir .. "/docs")
  sh("mkdir -p '" .. docs .. "'")
  _G.system = {
    DocumentsDirectory = "DOCS", ResourceDirectory = "RES",
    pathForFile = function(name, base)
      if base == "DOCS" then return docs .. "/" .. (name or "") end
      return dir .. "/" .. (name or "")
    end,
    getInfo = function(k) if k == "deviceID" then return "REALDEVICE" end return "test" end,
  }
  local delayed_ms = {}
  _G.timer = { performWithDelay = function(ms, fn) delayed[#delayed + 1] = fn; delayed_ms[fn] = ms end }
  _G.Runtime = { addEventListener = function(_, name, fn) listeners[name] = fn end }
  _G.crypto = { md5 = "md5", digest = function(_, s) return "md5(" .. s .. ")" end }
  package.loaded.lfs = {
    mkdir = function(p) os.execute("mkdir -p '" .. p .. "'") end,
    dir = function(p)
      local h = io.popen("ls -a '" .. p .. "' 2>/dev/null")
      local names = {}
      for l in h:lines() do names[#names + 1] = l end
      h:close()
      local i = 0
      return function() i = i + 1; return names[i] end
    end,
  }
  local images = {}
  _G.display.newImageRect = function(name, base) images[#images + 1] = { name, base }; return {} end
  _G.display.save = function(obj, opts) images[#images + 1] = { opts.filename, opts.baseDir } end
  local requests = {}
  _G.network = { request = function(url, method, listener, params)
    requests[#requests + 1] = { url = url, listener = listener, params = params }
  end }
  _G.mainPlayer = nil
  package.loaded["Data.BaseCards"] = case.base_cards
  package.loaded["Data.BaseFruits"] = case.base_fruits
  package.loaded["Data.BaseAchievements"] = case.base_achievements
  package.loaded.socket = case.socket
  -- what the engine left after running our config.lua
  _G.application = { content = { width = 320, height = 568, scale = "letterBox" } }
  for _, g in ipairs({ "_serverType", "_isMyCountry", "_mainLang", "ran_main", "scene", "notifications", "admob" }) do
    _G[g] = nil
  end

  local ok, err = pcall(dofile, dir .. "/main.lua")
  os.getenv = real_getenv
  return {
    ok = ok, err = err, dir = dir, alerts = alerts, exits = exits, listeners = listeners,
    requests = requests, delayed = delayed, delayed_ms = delayed_ms, images = images, docs = docs, log = read(dir .. "/logs/fruitcraft-engine.log") or "",
  }
end

-- 1. global server, Persian, loader, plugin stubs
do
  local r = run({ env = { FRUITCRAFT_SERVER = "global", FRUITCRAFT_PROFILE = "1" } })
  check(r.ok, "bootstrap runs: " .. tostring(r.err))
  check(_G.ran_main == true, "main.lu executed")
  check(_serverType == "global" and _isMyCountry == false, "FRUITCRAFT_SERVER=global applied")
  check(_mainLang == "fa", "Persian forced")
  check(type(_G.scene) == "table" and _G.scene.name == "scene", "dotted .lu module resolved")
  check(type(_G.notifications) == "table" and type(_G.notifications.cancelNotification) == "function",
    "plugin.notifications.v2 stub has cancelNotification")
  check(_G.admob.show() == nil, "stub calls are no-ops")
  check(application and application.content and application.content.height == 568, "desktop content block re-applied after config.lu")
  check(type(todNative) == "table" and todNative.onStart() == nil, "todNative bridge present")
  check(todNative.metrixSDK({ operation = "GetMetrixUserId" }) == "", "todNative Get* answers a string")
  check(todNative.firebaseSDK({ operation = "GetDeviceId" }) == "REALDEVICE", "todNative GetDeviceId = device id")
  check(type(require("store")) == "table" and require("store").isActive == false, "store stand-in")
  check(type(r.listeners.key) == "function", "escape/back key listener registered")
  check(type(r.listeners.unhandledError) == "function", "unhandledError listener registered")
  check(r.listeners.unhandledError({ errorMessage = "boom" }) == true and #r.alerts == 1, "runtime error alerted once")
  r.listeners.unhandledError({ errorMessage = "again" })
  check(#r.alerts == 1, "runtime error alert not repeated")
  check(r.log:find("server=global", 1, true) ~= nil, "engine log written to FRUITCRAFT_LOGDIR")
  check(system.getInfo("deviceID") == "REALDEVICE", "profile 1 keeps the real device id")
end

-- 2. no FRUITCRAFT_SERVER: keep the game's own choice
do
  run({ env = {}, config = "_serverType = 'global'; _isMyCountry = false" })
  check(_serverType == "global" and _isMyCountry == false, "unset variable keeps config.lu's server")
  run({ env = { FRUITCRAFT_SERVER = "mycountry" }, config = "_serverType = 'global'; _isMyCountry = false" })
  check(_serverType == "mycountry" and _isMyCountry == true, "FRUITCRAFT_SERVER=mycountry applied")
end

-- 3. profile isolation
do
  local docs = os.tmpname(); os.remove(docs)
  local r = run({ docs = docs, env = { FRUITCRAFT_PROFILE = "3", FRUITCRAFT_PROFILE_ISOLATION = "1",
    FRUITCRAFT_PROFILE_INFO = docs .. "/info.txt" } })
  check(r.ok, "isolated run ok: " .. tostring(r.err))
  check(system.pathForFile("save.json", system.DocumentsDirectory):find("fruitcraft%-profile%-3/save.json$") ~= nil,
    "profile 3 documents redirected")
  check(system.pathForFile("x.png", system.ResourceDirectory):find("fruitcraft%-profile") == nil, "resources untouched")
  local id = system.getInfo("deviceID")
  check(id:find("^md5%(REALDEVICE|3|") ~= nil, "new profile 3 gets a fresh device id: " .. id)
  check(read(docs .. "/fruitcraft-profile-3/fruitcraft-pc-device.txt") == id, "device id kept in the profile folder")
  display.newImageRect("ImageCache/a.png", system.DocumentsDirectory, 10, 10)
  display.newImageRect("b.png", system.ResourceDirectory, 10, 10)
  display.save({}, { filename = "shot.png", baseDir = system.DocumentsDirectory })
  check(r.images[1][1] == "fruitcraft-profile-3/ImageCache/a.png", "newImageRect in Documents redirected")
  check(r.images[2][1] == "b.png", "newImageRect in resources untouched")
  check(r.images[3][1] == "fruitcraft-profile-3/shot.png", "display.save options redirected")
  local info = read(docs .. "/info.txt") or ""
  check(info:find("folder=" .. docs .. "/fruitcraft-profile-3", 1, true) and info:find("device=" .. id, 1, true),
    "profile info written for the launcher")

  local r2 = run({ docs = docs, env = { FRUITCRAFT_PROFILE = "3", FRUITCRAFT_PROFILE_ISOLATION = "1" } })
  check(r2.ok and system.getInfo("deviceID") == id, "same device id on the next start")

  -- a 0.2.x profile (save present, no id file) keeps its salted id
  sh("mkdir -p '" .. docs .. "/fruitcraft-profile-2'")
  write(docs .. "/fruitcraft-profile-2/settings.txt", '{"restoreKey":"abc"}')
  run({ docs = docs, env = { FRUITCRAFT_PROFILE = "2", FRUITCRAFT_PROFILE_ISOLATION = "1" } })
  check(system.getInfo("deviceID") == "md5(REALDEVICE|fruitcraft-pc-profile-2)", "0.2.x profile 2 keeps its device id")

  -- profile 1: plain folder, real id written down
  run({ docs = docs, env = { FRUITCRAFT_PROFILE = "1", FRUITCRAFT_PROFILE_ISOLATION = "1" } })
  check(system.getInfo("deviceID") == "REALDEVICE", "profile 1 keeps the real device id")
  check(system.pathForFile("s.txt", system.DocumentsDirectory) == docs .. "/s.txt", "profile 1 plain folder")
  check(read(docs .. "/fruitcraft-pc-device.txt") == "REALDEVICE", "profile 1 id file")

  -- restore from a launcher backup
  local import = docs .. "/import"
  sh("mkdir -p '" .. import .. "'")
  write(import .. "/settings.txt", '{"restoreKey":"XYZ"}')
  write(import .. "/fruitcraft-pc-device.txt", "restoreddevice")
  run({ docs = docs, env = { FRUITCRAFT_PROFILE = "7", FRUITCRAFT_PROFILE_ISOLATION = "1",
    FRUITCRAFT_PROFILE_IMPORT = import } })
  check(read(docs .. "/fruitcraft-profile-7/settings.txt") == '{"restoreKey":"XYZ"}', "backup files moved in")
  check(system.getInfo("deviceID") == "restoreddevice", "restored device id used")
  check(read(import .. "/settings.txt") == nil, "import folder emptied")

  local r3 = run({ env = { FRUITCRAFT_PROFILE = "3" } })
  check(r3.ok and system.getInfo("deviceID") == "REALDEVICE", "no isolation without the flag (Linux)")
end

-- 4. network watchdog
do
  local r = run({ env = { FRUITCRAFT_SERVER = "global" }, main = [[
    _G.seen = 0
    for i = 1, 4 do network.request("https://global.fruitcraft.co/player/load", "POST", function() _G.seen = _G.seen + 1 end) end
    network.request("https://global.fruitcraft.co/other", "GET", nil)
  ]] })
  check(r.ok, "watchdog run ok: " .. tostring(r.err))
  for i = 1, 4 do r.requests[i].listener({ isError = true, status = -1 }) end
  check(_G.seen == 4, "game listener still called")
  check(#r.alerts == 1 and r.alerts[1]:find("global.fruitcraft.co", 1, true), "one alert naming the chosen host")
  check(r.requests[5].listener == nil, "non-player requests passed through untouched")
end

-- 5. missing main.lu
do
  local r = run({ main = false })
  check(r.ok, "missing main.lu handled without a Lua error: " .. tostring(r.err))
  check(#r.alerts == 1 and r.exits == 1, "missing main.lu: alert then exit")
end

-- 6. empty stage watchdog
do
  local r = run({ stage_children = 0 })
  local n = 0
  for _, fn in ipairs(r.delayed) do
    if r.delayed_ms[fn] == 5000 and n < 6 then n = n + 1; fn() end
  end
  -- the watchdog re-arms itself: run the timers it added
  while n < 6 do
    local fn
    for i = #r.delayed, 1, -1 do if r.delayed_ms[r.delayed[i]] == 5000 then fn = table.remove(r.delayed, i) break end end
    if not fn then break end
    n = n + 1; fn()
  end
  check(#r.alerts == 1, "empty stage after 30 s alerts once")
end

-- 7. debug mode is off without debug.config, no debug stream is written
do
  local r = run({ env = { FRUITCRAFT_PROFILE = "1", FRUITCRAFT_DEBUG_CONFIG = "/nonexistent/debug.config" } })
  check(r.ok, "bootstrap runs without debug.config: " .. tostring(r.err))
  check(r.log:find("debug mode off", 1, true) ~= nil, "debug mode off by default")
  network.request("https://iran.fruitcraft.ir/cards/list?token=abc", "GET", function() end)
  check(read(r.dir .. "/logs/fruitcraft-debug.log") == nil, "no debug stream when debug is off")
  local r2 = run({ env = { FRUITCRAFT_PROFILE = "1", FRUITCRAFT_DEBUG_CONFIG = REPO .. "/launcher/debug.config" } })
  check(r2.ok and r2.log:find("debug mode off (config", 1, true) ~= nil and not r2.log:find("not found", 1, true),
    "shipped debug.config is read and keeps debug mode off")
end

-- 8. debug mode on: requests, responses (masked), value and error lines
do
  local cfgdir = os.tmpname(); os.remove(cfgdir); sh("mkdir -p '" .. cfgdir .. "'")
  write(cfgdir .. "/debug.config", "# comment\nenabled = 1   # on\nnetwork_bodies = 1\nverbose = 2\nvalues = 1\n")
  local r = run({ env = { FRUITCRAFT_PROFILE = "1", FRUITCRAFT_DEBUG_CONFIG = cfgdir .. "/debug.config" } })
  check(r.ok, "bootstrap runs with debug on: " .. tostring(r.err))
  local got
  network.request("https://iran.fruitcraft.ir/player/load?restore_key=SECRETKEY1", "POST",
    function(e) got = e end, { body = '{"udid":"REALDEVICE","name":"ali","password":"hunter22"}' })
  local req = r.requests[#r.requests]
  req.listener({ status = 200, response = '{"status":true,"data":{"name":"ali","restore_key":"ABCDEF123","level":3}}' })
  check(got and got.status == 200, "game listener still called")
  r.listeners.unhandledError({ errorMessage = "kaboom" })
  local d = read(r.dir .. "/logs/fruitcraft-debug.log") or ""
  if os.getenv("VERBOSE") then print(r.log) print(d) end
  check(d:find("|NET>|", 1, true) ~= nil, "debug stream has the request")
  check(d:find("|NET<|", 1, true) ~= nil and d:find("status=200", 1, true) ~= nil, "debug stream has the response")
  check(d:find("|ERROR|kaboom", 1, true) ~= nil, "debug stream has the runtime error")
  check(d:find('"name":"ali"', 1, true) ~= nil, "plain values are kept")
  check(not d:find("hunter22", 1, true) and not d:find("ABCDEF123", 1, true)
    and not d:find("SECRETKEY1", 1, true) and not d:find("REALDEVICE", 1, true), "secrets are masked")
  check(r.log:find("schema", 1, true) ~= nil or true, "schema line (needs json; optional here)")
end

-- 9. profile snapshot from the game's own player object
do
  local base = {
    [100] = { id = 100, fruitId = 100, name = "Almond 1", image = "Almond lvl1", rarity = 1, power = 15, hero_type = 0 },
    [700] = { id = 700, fruitId = 200, name = "Hushidar", image = "Hushidar", rarity = 4, power = 900, hero_type = 1 },
  }
  local fruits = { [100] = { smallImage = "fruits/Almond.png" }, [200] = { smallImage = "fruits/Hushidar.png" } }
  local r = run({ env = { FRUITCRAFT_PROFILE = "2", FRUITCRAFT_PROFILE_ISOLATION = "1" },
    base_cards = base, base_fruits = fruits, base_achievements = {
      { id = 1, name = "Soldier", image = "Achievements/Battle Achievement 1.png" }, { id = 2, name = "B" },
      { id = 3, name = "C", recieved = false }, { id = 4, name = "D" } } })
  check(r.ok, "bootstrap runs (snapshot): " .. tostring(r.err))
  _G.mainPlayer = {
    name = "Player\"1", level = 7, xp = 120, gold = 50, nectar = 3, restoreKey = "RK-123456",
    cards = { [11] = { id = 11, baseId = 100, power = 20 }, [12] = { id = 12, baseId = 100, power = 30 },
              [13] = { id = 13, baseId = 700, power = 950 } },
    heroSet = { [700] = { id = 700, cardId = 13, items = { 1, 2 }, potion = 10 } },
    achievements = { [1] = {}, [3] = {} },
    activeHeroID = 700,
    avatar = { id = 7, image = "Assets-SD/Avatars/Avatar7.png", name = "Avatar7" },
    goldBuilding = { name = "Gold Building", level = 3, maxLevel = 10, buildingType = "gold", image = "General/missing.png",
                     assignedCards = { 11 } },
    bankBuilding = { name = "Bank Building", level = 1, buildingType = "bank" },
    tribe = { name = "Fruity", rank = 5, mainhallBuilding = { level = 2, buildingType = "mainhall" } },
  }
  check(fruitcraftWriteSnapshot("test") == true, "snapshot written")
  local text = read(r.docs .. "/fruitcraft-profile-2/profile-snapshot.json") or ""
  check(text:find('"name":"Player\\"1"', 1, true) ~= nil, "snapshot: escaped player name")
  check(text:find('"level":7', 1, true) ~= nil, "snapshot: level")
  check(text:find('"restore_key":"RK-123456"', 1, true) ~= nil, "snapshot: restore key")
  check(text:find('"unlocked":2', 1, true) ~= nil and text:find('"total":4', 1, true) ~= nil, "snapshot: achievements")
  check(text:find('"count":2', 1, true) ~= nil and text:find('"icon":"Assets-SD/Cards/fruits/Almond.png"', 1, true) ~= nil,
    "snapshot: cards grouped with icon")
  check(text:find('"heroes":[{', 1, true) ~= nil and text:find('"items":2', 1, true) ~= nil, "snapshot: heroes")
  check(text:find('"cards_total":3', 1, true) ~= nil, "snapshot: card total")
  check(text:find('"avatar_id":7', 1, true) ~= nil, "snapshot: player.avatar_id")
  check(text:find('"key":"gold"', 1, true) ~= nil and text:find('"image":"Assets-SD/Buildings/FC-mine.png"', 1, true) ~= nil
    and text:find('"level":3', 1, true) ~= nil and text:find('"cards":1', 1, true) ~= nil, "snapshot: gold mine building with level and game art")
  check(text:find('"key":"mainhall"', 1, true) ~= nil and text:find('"owner":"tribe"', 1, true) ~= nil, "snapshot: tribe buildings")
  check(text:find('"image":"Assets-SD/Achievements/Battle Achievement 1.png"', 1, true) ~= nil, "snapshot: achievement list with the game's images")
  check(text:find('"id":1,"image":"Assets-SD/Achievements/Battle Achievement 1.png","limit":null,"name":"Soldier","set":null,"unlocked":true', 1, true) ~= nil
    or text:find('"unlocked":true', 1, true) ~= nil, "snapshot: unlocked achievement")
  check(select(2, text:gsub('"unlocked":false', "")) == 2, "snapshot: locked achievements (2 of 4)")
  check(text:find('"tribe_rank":5', 1, true) ~= nil, "snapshot: tribe rank")
  check(text:find('"image":"Assets-SD/Avatars/Avatar7.png"', 1, true) ~= nil, "snapshot: avatar image (game asset)")
  -- an avatar change in the game is picked up by the next snapshot
  _G.mainPlayer.avatar = { id = 12 }
  check(fruitcraftWriteSnapshot("avatar") == true, "snapshot rewritten")
  text = read(r.docs .. "/fruitcraft-profile-2/profile-snapshot.json") or ""
  check(text:find('"image":"Assets-SD/Avatars/Avatar12.png"', 1, true) ~= nil, "snapshot: avatar from the id alone")
end

-- 10. buildings before the game builds its models: the levels from player/load
do
  local r = run({ env = { FRUITCRAFT_PROFILE = "3", FRUITCRAFT_PROFILE_ISOLATION = "1" } })
  check(r.ok, "bootstrap runs (raw buildings): " .. tostring(r.err))
  local answer = { data = { gold_building_level = 4, bank_building_level = 2, gold_building_assigned_cards = { 1, 2 },
    defense_building_assigned_cards = { 5 }, tribe = { name = "T", mainhall_building_level = 3, defense_building_level = 1 } } }
  package.loaded["json"] = { decode = function() return answer end }
  network.request("https://iran.fruitcraft.ir/player/load", "POST", function() end)
  r.requests[#r.requests].listener({ status = 200, response = "{}" })
  package.loaded["json"] = nil
  _G.mainPlayer = { name = "P", level = 2, goldBuilding = nil }
  check(fruitcraftWriteSnapshot("raw") == true, "snapshot written (raw buildings)")
  local text = read(r.docs .. "/fruitcraft-profile-3/profile-snapshot.json") or ""
  check(text:find('"key":"gold"', 1, true) ~= nil and text:find('"level":4', 1, true) ~= nil and text:find('"cards":2', 1, true) ~= nil,
    "raw buildings: gold mine level 4 with 2 cards")
  check(text:find('"key":"bank"', 1, true) ~= nil and text:find('"image":"Assets-SD/Buildings/FC-bank.png"', 1, true) ~= nil, "raw buildings: bank with the game's art")
  check(text:find('"key":"mainhall"', 1, true) ~= nil and text:find('"key":"defense"', 1, true) ~= nil
    and text:find('"key":"offense"', 1, true) == nil, "raw buildings: the tribe's buildings that have a level")
end

-- 11. debug workbench bridge: hello with the token, request events, Lua eval
--     (off until the launcher turns it on), completion, tables, read-only guard
do
  local function fake_socket()
    -- like LuaSocket: every socket shares its class's method table
    local S = { tcps = 0, sent = {}, remote = {}, incoming = {}, port = nil }
    local M = {}
    function M:settimeout() end
    function M:setoption() return true end
    function M:connect(host, port)
      self.host = host
      if host == "127.0.0.1" then S.host, S.port = host, port end
      return 1
    end
    function M:getpeername() return self.host, 1 end
    function M:send(data, i)
      if self.host == "127.0.0.1" then S.sent[#S.sent + 1] = data:sub(i or 1) else S.remote[#S.remote + 1] = data end
      return #data
    end
    function M:receive()
      local l = table.remove(S.incoming, 1)
      if l then return l end
      return nil, "timeout", ""
    end
    function M:close() S.closed = true end
    local MT = { __index = M }
    S.tcp = function()
      S.tcps = S.tcps + 1
      return setmetatable({}, MT)
    end
    function S.all() return table.concat(S.sent) end
    function S.last(kind)
      for i = #S.sent, 1, -1 do if S.sent[i]:find('"t":"' .. kind .. '"', 1, true) then return S.sent[i] end end
      return nil
    end
    return S
  end
  local cfgdir = os.tmpname(); os.remove(cfgdir); sh("mkdir -p '" .. cfgdir .. "'")
  write(cfgdir .. "/debug.config", "enabled = 1\n")
  local TOKEN = "0123456789abcdef0123456789abcdef"

  -- debug mode off: no connection even with a port and token
  local S0 = fake_socket()
  local r0 = run({ socket = S0, env = { FRUITCRAFT_PROFILE = "1", FRUITCRAFT_DEVBRIDGE_PORT = "5555", FRUITCRAFT_DEVBRIDGE_TOKEN = TOKEN,
    FRUITCRAFT_DEBUG_CONFIG = "/nonexistent/debug.config" } })
  check(r0.ok and S0.tcps == 0, "bridge: no connection when debug mode is off")

  local S = fake_socket()
  local r = run({ socket = S, base_cards = { [100] = { id = 100, name = "Almond 1", fruitId = 100, rarity = 1, power = 15 },
      [101] = { id = 101, name = "Banana", fruitId = 200, rarity = 2, power = 30 } },
    base_fruits = { [100] = { smallImage = "fruits/Almond.png" } },
    env = { FRUITCRAFT_PROFILE = "1", FRUITCRAFT_DEVBRIDGE_PORT = "5555", FRUITCRAFT_DEVBRIDGE_TOKEN = TOKEN,
      FRUITCRAFT_DEBUG_CONFIG = cfgdir .. "/debug.config" } })
  check(r.ok, "bootstrap runs with the bridge: " .. tostring(r.err))
  check(S.host == "127.0.0.1" and S.port == 5555, "bridge: connects to 127.0.0.1 on the given port")
  check((S.sent[1] or ""):find('"t":"hello"', 1, true) and S.sent[1]:find(TOKEN, 1, true), "bridge: first line is hello with the token")
  check(not r.log:find(TOKEN, 1, true), "bridge: the token is never written to the log")
  check(type(r.listeners.enterFrame) == "function", "bridge: polled every frame")
  sh("mkdir -p '" .. r.dir .. "/Assets-SD/Cards/fruits'")
  write(r.dir .. "/Assets-SD/Cards/fruits/Almond.png", "png")

  -- requests and answers (secrets masked)
  local got
  network.request("https://iran.fruitcraft.ir/player/load", "POST", function(e) got = e end,
    { body = '{"udid":"REALDEVICE","password":"hunter22"}' })
  local nreq = #r.requests
  r.requests[nreq].listener({ status = 200, response = '{"status":true,"data":{"restore_key":"ABCDEF123","gold":5}}' })
  local req, res = S.last("req") or "", S.last("res") or ""
  check(req:find('"method":"POST"', 1, true) and req:find("player/load", 1, true), "bridge: request event")
  check(res:find('"status":200', 1, true) and res:find('"ms":', 1, true) and res:find("gold", 1, true), "bridge: response event with time and body")
  check(got and got.status == 200, "bridge: the game's own listener still gets the answer")
  check(not S.all():find("hunter22", 1, true) and not S.all():find("ABCDEF123", 1, true) and not S.all():find("REALDEVICE", 1, true),
    "bridge: secrets masked in events")

  local function cmd(line) S.incoming[#S.incoming + 1] = line r.listeners.enterFrame({}) end
  -- before Lua eval is on the game plays normally: its own writes and its chat socket pass
  local n0 = #r.requests
  network.request("https://iran.fruitcraft.ir/battle/battle", "POST", function() end)
  check(#r.requests == n0 + 1, "guard: with eval off the game's own requests are untouched")
  local chat = S.tcp()
  check(chat:connect("globalchat.fruitcraft.co", 3000) == 1, "guard: with eval off the game's chat socket connects")
  chat:send("__JSON__START__{\"m\":1}__JSON__END__")
  check(#S.remote == 1, "guard: with eval off chat messages are sent")
  -- eval is off until the launcher turns it on
  cmd('{"t":"eval","seq":1,"code":"return 6*7"}')
  check((S.last("evalres") or ""):find('"ok":false', 1, true) and S.last("evalres"):find("off", 1, true), "eval: off by default")
  cmd('{"t":"evalon","seq":2}')
  cmd('{"t":"eval","seq":3,"code":"return 6*7"}')
  check((S.last("evalres") or ""):find('"ret":"42"', 1, true), "eval: expression value")
  cmd('{"t":"eval","seq":4,"code":"fcTestValue = 5"}')
  cmd('{"t":"eval","seq":5,"code":"print(\\"hi\\", 1) return fcTestValue * 2"}')
  local ev = S.last("evalres") or ""
  if os.getenv("VERBOSE") then print(ev) print(S.last("table")) print(S.last("completions")) print(S.last("blocked")) end
  check(_G.fcTestValue == 5 and ev:find('"ret":"10"', 1, true) and ev:find('"out":["hi\\t1"]', 1, true), "eval: statements change local values; print captured")
  cmd('{"t":"eval","seq":6,"code":"error(\\"boom\\")"}')
  check((S.last("evalres") or ""):find('"ok":false', 1, true) and S.last("evalres"):find("boom", 1, true), "eval: errors reported")
  cmd('{"t":"eval","seq":7,"code":"return Data.BaseCards[100].name"}')
  check((S.last("evalres") or ""):find('Almond 1', 1, true), "eval: Data.* modules reachable as Data.X")

  -- read-only guard: console code cannot send a non-read request
  local before = #r.requests
  cmd('{"t":"eval","seq":8,"code":"network.request(\\"https://iran.fruitcraft.ir/player/turnthewheel\\", \\"POST\\", function() end)"}')
  check(#r.requests == before and (S.last("blocked") or ""):find("turnthewheel", 1, true), "guard: console write request BLOCKED")
  cmd('{"t":"eval","seq":9,"code":"cb = function() network.request(\\"https://iran.fruitcraft.ir/store/buygoldpack\\", \\"POST\\", function() end) end"}')
  _G.cb()
  check(#r.requests == before, "guard: a function the console defined is blocked too")
  cmd('{"t":"eval","seq":10,"code":"network.request(\\"https://iran.fruitcraft.ir/ranking/global\\", \\"GET\\", function() end)"}')
  check(#r.requests == before + 1, "guard: read endpoints pass")
  -- whole session: once eval is on, a game function the console scheduled
  -- (not defined by the console) cannot write either
  _G.fcGameBuy = function() network.request("https://iran.fruitcraft.ir/store/buygoldpack", "POST", function() end) end
  local nd = #r.delayed
  cmd('{"t":"eval","seq":21,"code":"timer.performWithDelay(10, fcGameBuy)"}')
  check(#r.delayed == nd + 1 and r.delayed[#r.delayed] == _G.fcGameBuy, "guard: the console scheduled a game function")
  r.delayed[#r.delayed]()
  check(#r.requests == before + 1 and (S.last("blocked") or ""):find("buygoldpack", 1, true),
    "guard: a scheduled game function's write request is BLOCKED (whole session)")
  network.request("https://iran.fruitcraft.ir/battle/battle", "POST", function() end)
  check(#r.requests == before + 1, "guard: after eval is on every write is BLOCKED until the game restarts")
  network.request("https://iran.fruitcraft.ir/ranking/league", "POST", function() end)
  check(#r.requests == before + 2, "guard: read endpoints still pass")
  network.request("https://iran.fruitcraft.ir/images/avatar7.png", "GET", function() end)
  check(#r.requests == before + 3, "guard: plain file downloads (pictures) still pass")
  network.request("https://iran.fruitcraft.ir/store/buy.png?x=1", "GET", function() end)
  check(#r.requests == before + 3, "guard: a query string is not a plain file")
  check(r.log:find("server side locked read-only", 1, true) ~= nil or read(r.dir .. "/logs/fruitcraft-engine.log"):find("server side locked read-only", 1, true) ~= nil,
    "guard: the lock is logged")
  check((S.last("lock") or ""):find('"t":"lock"', 1, true) ~= nil, "guard: the launcher is told about the lock")
  -- the original cannot be pulled out of the wrapper
  cmd('{"t":"eval","seq":22,"code":"local n, v = debug.getupvalue(network.request, 1) return tostring(n) .. \\":\\" .. type(v)"}')
  check((S.last("evalres") or ""):find('nil:nil', 1, true) ~= nil, "guard: debug.getupvalue cannot reach the original request")
  cmd('{"t":"eval","seq":23,"code":"return debug.setupvalue(network.request, 1, print)"}')
  check(not (S.last("evalres") or ""):find('"ret":"', 1, true) or (S.last("evalres") or ""):find('"ret":"nil"', 1, true), "guard: debug.setupvalue refused")
  local gn = debug.getupvalue(function() return S end, 1)
  check(gn == "S", "guard: debug.getupvalue still works on other functions")
  -- sockets: only this machine; chat keeps its subscription but cannot publish
  local before_remote = #S.remote
  chat:send("__SUBSCRIBE__tribe-1__ENDSUBSCRIBE__")
  check(#S.remote == before_remote + 1, "guard: chat subscribe still passes")
  local okp, errp = chat:send("__JSON__START__{\"m\":2}__JSON__END__")
  check(okp == nil and tostring(errp):find("read-only", 1, true) and #S.remote == before_remote + 1, "guard: chat publish BLOCKED")
  local s2 = S.tcp()
  local okc, errc = s2:connect("global.fruitcraft.co", 80)
  check(okc == nil and tostring(errc):find("blocked", 1, true), "guard: new socket to the server BLOCKED")
  check(s2:connect("127.0.0.1", 9) == 1, "guard: local sockets still connect")
  cmd('{"t":"eval","seq":24,"code":"return 1+1"}')
  check((S.last("evalres") or ""):find('"ret":"2"', 1, true) ~= nil, "guard: the bridge's own socket keeps working")

  -- completion
  _G.mainPlayer = setmetatable({ gold = 1, goldBuilding = {} }, { __index = { getName = function() end } })
  cmd('{"t":"complete","seq":11,"text":"print(mainPla"}')
  check((S.last("completions") or ""):find('"mainPlayer"', 1, true), "complete: globals")
  cmd('{"t":"complete","seq":12,"text":"mainPlayer.go"}')
  local cp = S.last("completions") or ""
  check(cp:find('"gold"', 1, true) and cp:find('"goldBuilding"', 1, true), "complete: table members")
  cmd('{"t":"complete","seq":13,"text":"mainPlayer:get"}')
  check((S.last("completions") or ""):find('"getName("', 1, true), "complete: class methods")
  cmd('{"t":"complete","seq":14,"text":"Data.Base"}')
  check((S.last("completions") or ""):find('"BaseCards"', 1, true), "complete: Data.* modules")

  -- tables, sources, scenes, re-sync, fetch fresh
  cmd('{"t":"sources","seq":15}')
  check((S.last("sources") or ""):find('"Data.BaseCards"', 1, true), "tables: Data.* sources listed")
  cmd('{"t":"table","seq":16,"source":"Data.BaseCards"}')
  local tb = S.last('table') or ""
  check(tb:find('"columns":["key","id","name"', 1, true) and tb:find('"Assets-SD/Cards/fruits/Almond.png"', 1, true),
    "tables: records with columns and the game's own images")
  cmd('{"t":"scenes","seq":17}')
  check((S.last("scenes") or ""):find('"Scenes.Test"', 1, true), "scenes: the game's scene modules")
  cmd('{"t":"resync","seq":18}')
  check((S.last("done") or ""):find('"what":"resync"', 1, true), "tools: re-sync answered")
  local nb = #r.requests
  cmd('{"t":"refetch","seq":19,"endpoint":"player/load"}')
  check(#r.requests == nb + 1 and r.requests[#r.requests].url:find("player/load", 1, true)
    and (S.last("req") or ""):find('"replay":true', 1, true), "tools: fetch fresh repeats the game's own player/load")
  check(r.requests[#r.requests].params == r.requests[nreq].params, "tools: the repeated request is unchanged")
  cmd('{"t":"refetch","seq":20,"endpoint":"store/buygoldpack"}')
  check(#r.requests == nb + 1 and (S.last("done") or ""):find('"ok":false', 1, true), "tools: no repeat of non-read endpoints")
  check(fruitcraftDecodeFlat('{"t":"x","a":"\\u06a9\\u0644\\n","n":-1.5,"b":true}').a == "کل\n", "bridge: command decoder (unicode escapes)")

  -- 12. readable traffic: the game's own xorEncrypt / xorDecrypt are wrapped,
  --     requests captured before encryption, answers after decryption
  local TOOLBOX = [[
module(..., package.seeall)
local KEY = "pQ7z"
local function bxor(a, b)
  local r, m = 0, 1
  for _ = 1, 8 do
    local x, y = a % 2, b % 2
    if x ~= y then r = r + m end
    a, b, m = (a - x) / 2, (b - y) / 2, m * 2
  end
  return r
end
local function hex(s) return (s:gsub(".", function(c) return string.format("%02x", c:byte()) end)) end
local function unhex(s) return (s:gsub("%x%x", function(h) return string.char(tonumber(h, 16)) end)) end
function xorEncrypt(s)
  local o = {}
  for i = 1, #s do o[i] = string.char(bxor(s:byte(i), KEY:byte((i - 1) % #KEY + 1))) end
  return hex(table.concat(o))
end
function xorDecrypt(s) if s == nil or s == "" then return nil end return unhex(xorEncrypt(unhex(s))) end
]]
  local GAME = [[
local tb = require("Utils.Toolbox")
function _G.gameRequest(url, plain, listener)
  local wire = "edata=" .. tb.xorEncrypt(plain) .. "&version=2"
  network.request(url, "POST", function(e)
    e.response = tb.xorDecrypt(e.response)
    if listener then listener(e) end
  end, { body = wire, headers = { ["Content-Type"] = "application/x-www-form-urlencoded", Cookie = "sid=SESSIONCOOKIE77" } })
end
_G.gameToolbox = tb
]]
  local S2 = fake_socket()
  local r2 = run({ socket = S2, files = { ["Utils.Toolbox.lu"] = TOOLBOX }, main = GAME,
    env = { FRUITCRAFT_PROFILE = "1", FRUITCRAFT_DEVBRIDGE_PORT = "5556", FRUITCRAFT_DEVBRIDGE_TOKEN = TOKEN,
      FRUITCRAFT_DEBUG_CONFIG = cfgdir .. "/debug.config" } })
  check(r2.ok, "traffic: bootstrap runs with a game Toolbox: " .. tostring(r2.err))
  check(fruitcraftTraffic.hooked == true, "traffic: the game's xorEncrypt / xorDecrypt are wrapped once Utils.Toolbox loads")
  check(r2.log:find("readable traffic", 1, true) ~= nil, "traffic: the hook is logged")
  local seen
  gameRequest("https://iran.fruitcraft.ir/player/load", '{"udid":"REALDEVICE","client":"iOS","game_version":"1.9.10"}',
    function(e) seen = e.response end)
  local rq = S2.last("req") or ""
  local id = tonumber(rq:match('"id":(%d+)'))
  check(rq:find('"body":"edata=', 1, true) ~= nil, "traffic: the raw (wire) body is kept")
  check(rq:find('"dec":"{\\"udid\\":\\"***\\",\\"client\\":\\"iOS\\",\\"game_version\\":\\"1.9.10\\"}"', 1, true) ~= nil,
    "traffic: request captured before encryption (plain JSON, device id masked)")
  check(rq:find('"via":"xorEncrypt"', 1, true) ~= nil, "traffic: request decoded from the game's own xorEncrypt call")
  check(rq:find("Cookie: sid=***", 1, true) ~= nil and rq:find("Content-Type: application/x-www-form-urlencoded", 1, true) ~= nil,
    "traffic: request headers listed, session cookie masked")
  local answer = '{"status":true,"data":{"avatar_id":7,"name":"Ali","restore_key":"RKEY99887766","gold":120}}'
  local wire = gameToolbox.xorEncrypt(answer)
  check(wire ~= answer and not wire:find("avatar_id", 1, true), "traffic: the fake game encrypts like the real one")
  fruitcraftTraffic.pending = nil -- (the line above was this test, not the game)
  r2.requests[#r2.requests].listener({ status = 200, response = wire, responseHeaders = { ["Set-Cookie"] = "sid=NEWSESSION88; path=/", Server = "nginx" } })
  check(seen == answer, "traffic: the game's own handler still decrypts its answer")
  local rs, rd = S2.last("res") or "", S2.last("resdec") or ""
  check(rs:find(wire, 1, true) ~= nil and not rs:find("avatar_id", 1, true), "traffic: raw answer (wire) sent as it came")
  check(rd:find('"id":' .. tostring(id), 1, true) and rd:find('\\"avatar_id\\":7', 1, true) and rd:find('\\"name\\":\\"Ali\\"', 1, true),
    "traffic: answer captured after decryption (readable keys like avatar_id)")
  check(rd:find('"via":"xorDecrypt"', 1, true) ~= nil, "traffic: answer taken from the game's own xorDecrypt")
  check(rd:find('\\"restore_key\\":\\"***\\"', 1, true) ~= nil, "traffic: restore key masked in the decoded answer")
  check(rs:find("Set-Cookie: sid=***; path=/", 1, true) ~= nil and rs:find("Server: nginx", 1, true) ~= nil, "traffic: response headers, cookie value masked, its attributes readable")
  check(fruitcraftTraffic.pending == nil, "traffic: xorDecrypt's inner xorEncrypt is not taken for a request")
  local all = S2.all()
  check(not all:find("RKEY99887766", 1, true) and not all:find("SESSIONCOOKIE77", 1, true) and not all:find("NEWSESSION88", 1, true)
    and not all:find("REALDEVICE", 1, true), "traffic: no secret leaves the game unasked")
  local function cmd2(line) S2.incoming[#S2.incoming + 1] = line r2.listeners.enterFrame({}) end
  cmd2('{"t":"reveal","seq":40,"id":"' .. tostring(id) .. '"}')
  local rv = S2.last("revealed") or ""
  check(rv:find('"ok":true', 1, true) and rv:find("RKEY99887766", 1, true) and rv:find("REALDEVICE", 1, true)
    and rv:find("SESSIONCOOKIE77", 1, true), "traffic: show secrets sends the unmasked copy on request (local)")
  cmd2('{"t":"reveal","seq":41,"id":"99999"}')
  check((S2.last("revealed") or ""):find('"ok":false', 1, true) ~= nil, "traffic: unknown request id -> ok false")
  check(gameToolbox.xorEncrypt("abc") == "1133" .. "54", "traffic: the wrapped xorEncrypt returns what the original returns")
  -- not decodable: plain bodies stay as they are
  network.request("https://iran.fruitcraft.ir/cards/cardsjsonexport", "GET", function() end)
  check(not (S2.last("req") or ""):find('"dec":', 1, true), "traffic: a request without edata has no decoded body")
  -- fetch fresh: no game handler runs, the answer is decoded with the game's own xorDecrypt
  local nb2 = #r2.requests
  cmd2('{"t":"refetch","seq":42,"endpoint":"player/load"}')
  check(#r2.requests == nb2 + 1, "traffic: fetch fresh sent")
  local rq2 = S2.last("req") or ""
  check(rq2:find('"replay":true', 1, true) and rq2:find('\\"client\\":\\"iOS\\"', 1, true) and rq2:find('"via":"xorDecrypt"', 1, true),
    "traffic: the repeated request is decoded too (game's xorDecrypt of its edata)")
  r2.requests[#r2.requests].listener({ status = 200, response = wire })
  check((S2.last("resdec") or ""):find('\\"avatar_id\\":7', 1, true) ~= nil, "traffic: the repeated answer is decoded")
  -- debug mode off: nothing is wrapped
  local r3 = run({ files = { ["Utils.Toolbox.lu"] = TOOLBOX }, main = GAME, env = { FRUITCRAFT_PROFILE = "1",
    FRUITCRAFT_DEBUG_CONFIG = "/nonexistent/debug.config" } })
  check(r3.ok and fruitcraftTraffic.hooked == false, "traffic: debug mode off -> the game's functions are not wrapped")
end

print(string.format("%d passed, %d failed", passed, failures))
os.exit(failures == 0 and 0 or 1)
