-- Fruitcraft PC: desktop content area (landscape 960x640).
-- main.lua re-applies the same block after the game's own config.lu ran.
application = {
  content = {
    width = 960,
    height = 640,
    scale = "letterbox",
    fps = 60,
    imageSuffix = { ["@2x"] = 1.5, ["@3x"] = 2.5 },
  },
}
