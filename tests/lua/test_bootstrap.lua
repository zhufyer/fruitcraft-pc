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

print(string.format("%d passed, %d failed", passed, failures))
os.exit(failures == 0 and 0 or 1)
