# Browser version

The game as WebAssembly with WebGL2. Needs a browser from about 2023 on
(Chrome/Edge 111, Firefox 113, Safari 16.4).

```sh
docker compose up -d --build bosco-web    # http://127.0.0.1:8090
```

or without Docker: `web/build.sh` writes `dist/`, which any web server can
serve over HTTPS or localhost. It needs the target
(`rustup target add wasm32-unknown-unknown`) and python3; ffmpeg (sounds as
FLAC/MP3) and wasm-opt make the download smaller.

- `web/nginx.conf`: files in `/a/` carry a hash in their name and are cached
  for good, everything else is checked each time. Compressed copies are made
  at build time.
- `/ws` goes to `bosco-mp-racing`, `-freestyle`, `-kamikaze` or `-dogfight` by
  `?mode=`. The page also works while they are down. Behind this proxy all
  players share one address: set `MP_TRUST_PROXY=1` on game servers that are
  only reachable through it.
- Only the machine running Docker can open the page by default. To reach it
  from other devices on the LAN (a NAS, TrueNAS, a home server), set the bind
  address before starting it:

  ```sh
  BOSCO_WEB_BIND=0.0.0.0:8090 docker compose up -d bosco-web
  ```

  or put `BOSCO_WEB_BIND=0.0.0.0:8090` in a `.env` file next to
  `docker-compose.yml`. A single LAN address such as `192.168.1.20:8090`
  limits it to that network card.
- To offer it on the internet put a reverse proxy with HTTPS in front, see
  [HTTPS](#https). Point the proxy (Caddy,
  nginx, Traefik, or a `cloudflared` tunnel) at `bosco-web` port 8090 for the
  whole site, `/ws` included, and let it pass WebSocket upgrades: the page
  connects back to `wss://<your host>/ws`, which `bosco-web` forwards to
  `bosco-mp-racing`. That server has a room for every mode, so pilots in the
  browser meet those who play the downloaded game on port 7777. With `cloudflared`, a public hostname with service
  `http://bosco-web:8080` (same Docker network) or `http://<host>:8090` is
  enough; Cloudflare passes WebSockets through by default. The proxy can
  then reach `bosco-web` while `BOSCO_WEB_BIND` stays on `127.0.0.1`.
- `.github/workflows/web.yml` publishes to GitHub Pages, only when started by
  hand, without multiplayer.

## Phones and tablets

- With a finger as the main pointer the page draws the menus itself, in the
  size of the device, and the game moves its display out from under the
  thumbs. On a laptop with a touchscreen this starts with the first touch and
  ends with the mouse.
- A stick starts where the thumb comes down, so nothing jumps. The throttle
  stays where it is left; a restart takes it down. OPTIONS > CONTROLS > TOUCH
  STICKS: mode 1-4, size, visibility, and the sharpness of the picture (up to
  2 pixels per point at first, up to 4 on request).
- Upright, the menus work and a flight waits until the phone is turned or
  "Fly like this" is tapped.
- The flight pauses when the page is hidden (a call, another tab) and when the
  controller in use goes away.
- Fullscreen: a button in the menu where the browser can do it. An iPhone
  has the whole screen after Share > Add to Home Screen.

### Try it without a phone

The page looks like on a phone when the **screen** of the browser is as small as
one, when it says it is one, or when it is told so. Keyboard and mouse go on
working, and the mouse can drag the sticks and press the buttons.

- **Firefox**: open the page, press Ctrl+Shift+M (Responsive Design Mode) and
  pick a phone, or type a size such as 844 x 390. The touch button in its bar
  is not needed. The button beside the size turns the phone.
- **Chrome, Edge**: F12, then Ctrl+Shift+M (device toolbar), and pick a phone.
- **Any browser**: add `?phone=1` to the address (`&phone=1` if there is a `?`
  already). It holds until the tab is closed; `?phone=0` is the opposite.
- **For good**: OPTIONS > CONTROLS > PHONE CONTROLS: AUTO, ON or OFF.

All of this also works while the page is open, without loading it again. A small
window on a normal screen stays the desktop version. Such a try shows menus,
sizes and controls. It doesn't show how fast a phone is, whether two thumbs
feel right, or what Safari on an iPhone does; Chrome can slow the page down
(F12 > Performance > CPU: 4x slowdown), but not its graphics.

### On a phone it starts lighter

- The menu comes without a map behind it; the first map is loaded when a flight
  starts.
- Graphics start on LOW. OPTIONS > PICTURE offers every level, but the
  higher ones need more memory than many phones give to a page.

### Bluetooth controllers

Pair it in the Bluetooth settings of the phone or computer, come back to the
page, press a button. The system then passes it on as an ordinary controller
([Gamepad API](https://developer.mozilla.org/en-US/docs/Web/API/Gamepad_API)),
and the sticks on the screen disappear until the next touch.

- Xbox, PlayStation, Switch Pro and others with the standard layout work at
  once, in the menus too. On a phone: A arms, B starts over, X angle/acro, Y
  camera, Menu pauses, cross up flies home, cross down repairs, RB fires.
- Radios in Bluetooth joystick mode (EdgeTX, ExpressLRS and others) are taken
  as AETR with a throttle that stays put. Systems number the channels
  differently; if a stick does the wrong thing, OPTIONS > CONTROLS >
  RECALIBRATE. Every controller keeps its own calibration.
- The page cannot pair a controller itself. Web Bluetooth would be the only
  way, and it [blocks HID](https://github.com/WebBluetoothCG/registries/blob/master/gatt_blocklist.txt),
  the service controllers use; Safari and Firefox
  [do not have it](https://developer.mozilla.org/en-US/docs/Web/API/Web_Bluetooth_API#browser_compatibility).

## HTTPS

Touch, sticks and controllers also work over plain `http://` (tried with
Chromium 161; other browsers may differ). Browsers
[keep the screen on](https://developer.mozilla.org/en-US/docs/Web/API/Screen_Wake_Lock_API)
in flight only over HTTPS or on localhost, so for phones use the reverse proxy
or tunnel you already have. nginx, for example:

```nginx
map $http_upgrade $connection_upgrade { default upgrade; "" close; }
server {
    listen 443 ssl;
    server_name example.org;
    ssl_certificate     /etc/ssl/example.org/fullchain.pem;
    ssl_certificate_key /etc/ssl/example.org/privkey.pem;
    location / {
        proxy_pass http://127.0.0.1:8090;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        # for /ws, the multiplayer connection
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection $connection_upgrade;
        proxy_read_timeout 90s;
    }
}
```

Caddy passes WebSockets on by itself (`reverse_proxy 127.0.0.1:8090`), and so
does a tunnel with the service `http://127.0.0.1:8090`.

A page from HTTPS may only open `wss://`. The preset server address has no
such port, so there the game plays on the server of the page,
`wss://example.org/ws`. Another address typed in is tried with `wss://`.

## How it works

- `src/platform.rs` has the browser's side of files, clocks, controllers and
  sockets under the names of `std`, so the game code is the same.
  `src/capture_web.rs` does the same for screenshots, recording and replay.
- `web/platform.js` loads the game and implements the imports. It comes after
  `vendor-miniquad/js/gl.js` and `vendor-qnds/js/audio.js` in one script and
  may replace functions of both.
- `web/touch.js` has everything for fingers: menus, sticks, buttons, dialogs,
  and controllers in the menus. The game tells it once a frame what is on the
  screen and gets the taps back (`src/touch.rs`). Presets for controllers and
  radios are in `src/pads.rs`. `node --test web/touch.test.js` tests the sums.
- `web/pack.py` puts what the menu needs into one pack; ground textures and
  heights load with their world, the rock only with worlds that have cliffs.
  The aircraft in use comes with the game, the others and the sounds in the
  background. With `brotli` installed the program is packed that way as well.
- Settings, records and ghosts are in `localStorage` as `bosco:<file>`.

`?debug` prints the game's messages to the console and fills
`window.game_stats`. `BOSCO_...` hooks work as URL parameters. `?ws_echo=<url>`
tests the socket against an echo server.

## Multiplayer

The browser version plays on the server its page came from, over a WebSocket to
`/ws` (`docs/PROTOCOL.md`), together with the native game. Either run
`bosco-web` next to the game servers of `docker-compose.yml`, or let one server
do both: `MP_WEB_DIR=<dist>`. `net::link` in `src/net.rs` sits on
`platform::Link`, which reconnects by itself.

## Block World

There is no meshing thread here: the world is made behind the loading bar, and
in flight chunks are meshed for about 3 ms a frame, nearest first.
