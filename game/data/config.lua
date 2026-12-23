-- Fruitcraft PC: content area chosen exactly like the game's own config.lu
-- (320 x 480/512/568 points, landscape, "letterBox"), from the window shape.
local w, h = tonumber(display and display.pixelWidth) or 0, tonumber(display and display.pixelHeight) or 0
local long, short = math.max(w, h), math.min(w, h)
local ratio = short > 0 and long / short or 16 / 9
local height = 568
if ratio == 1.5 then
  height = 480
elseif ratio <= 1.72 then
  height = 512
end
application = {
  content = {
    width = 320,
    height = height,
    scale = "letterBox",
    xAlign = "center",
    yAlign = "center",
    imageSuffix = { ["@2x"] = 1.5 },
    antialias = true,
    fps = 60,
  },
}
