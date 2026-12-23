-- Desktop stub for the mobile-only native plugin "plugin.pasteboard".
-- Every function the game calls exists and does nothing, so
-- require("plugin.pasteboard") never returns nil on the PC build.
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
