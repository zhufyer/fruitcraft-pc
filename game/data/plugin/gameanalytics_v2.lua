-- Desktop stub for the mobile-only native plugin "plugin.gameanalytics_v2".
-- Every function the game calls exists and does nothing, so
-- require("plugin.gameanalytics_v2") never returns nil on the PC build.
local M = {}
setmetatable(M, {
  __index = function(t, key)
    if type(key) ~= "string" then return nil end
    local fn = function() return nil end
    rawset(t, key, fn)
    return fn
  end,
})
return M
