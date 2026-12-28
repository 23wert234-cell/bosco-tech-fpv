# UI SIZE and OSD SIZE

OPTIONS > UI SIZE leads to both (they are rows of HUD SETTINGS). Ctrl with + and - goes a step
up or down from anywhere, Ctrl+0 back to AUTO; in a browser these keys zoom the page and the
game goes with it. `src/scale.rs` works it out, macroquad (`set_screen_scale`) applies it: one
factor for the size of the screen, the mouse and all flat drawing. Letters are made at
the size they are seen at. The 3D picture has nothing to do with it, nor has the drawn mouse
pointer (`src/pointer.rs`): it goes with the window only.

100 % is a pixel per unit times what the desktop asks for (`Xft.dpi`; `devicePixelRatio` in a
browser). Steps go from 70 to 200 %, as far as they fit: the menus need 1180 x 720 units, and a
smaller window shows all of it smaller. So a window of 1920x1080 ends at 150 %.

## AUTO

| Screen | Menus | Flight display |
| --- | --- | --- |
| 24" 1920x1080 on a desk | 100 % | 100 % |
| 15.6" 1920x1080 laptop | 126 % | 116 % |
| 14" 1920x1080 laptop | 140 % | 124 % |
| 14" 1366x768 laptop | 100 % | 100 % |
| 2560x1440 on a desk | 133 % | 120 % |
| 3840x2160 on a desk | 200 % | 160 % |

- The size of the screen comes from RandR's millimetres. They are not believed if they are
  missing, come to exactly 96 dots per inch in both directions (made up), don't have the shape
  of the picture or make a screen of under 9 or over 120 inches.
- Under 18.6 inches it counts as a laptop: by its dots per inch, less a fifth because one sits
  nearer. Without a size a connector named eDP, LVDS or DSI does, or a battery in
  `/sys/class/power_supply` unless the screen hangs on HDMI, DP, DVI or VGA; then it is taken
  for one of 14.5 inches.
- Other screens go by their pixels, 1920x1080 being 100 %.
- What the desktop asks for is the least, and never multiplied on top. A desktop that enlarges
  windows itself shows them fewer pixels, which comes to the same size.
- The flight display takes 60 % of what AUTO adds, and less if elements of the player's own
  layout would come to lie on each other. Their places are shares of the window and stay.
- In a browser there are only the size of the window and `devicePixelRatio`, so a laptop with
  neither a scale nor zoom gets 100 %.
- On phones and tablets the page draws the menus; UI SIZE is the size of its letters there.

## Moving between screens

The screen under the window is looked at when the window changes its size, and every three
seconds. AUTO then follows. What the desktop asks for (`Xft.dpi`) is read only at the start:
if two screens have different scales, or it is changed while the game runs, the game keeps the
old one until it is started again. Ctrl + / - corrects it meanwhile. X11 has only one such
value for all screens anyway.
