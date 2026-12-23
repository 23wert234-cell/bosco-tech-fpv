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
- To offer it on the internet put a reverse proxy with HTTPS in front;
  fullscreen, controllers and recording need it. Point the proxy (Caddy,
  nginx, Traefik, or a `cloudflared` tunnel) at `bosco-web` port 8090 for the
  whole site, `/ws` included, and let it pass WebSocket upgrades: the page
  connects back to `wss://<your host>/ws`, which `bosco-web` forwards to the
  game servers. With `cloudflared`, a public hostname with service
  `http://bosco-web:8080` (same Docker network) or `http://<host>:8090` is
  enough; Cloudflare passes WebSockets through by default. The proxy can
  then reach `bosco-web` while `BOSCO_WEB_BIND` stays on `127.0.0.1`.
- `.github/workflows/web.yml` publishes to GitHub Pages, only when started by
  hand, without multiplayer.

## How it works

- `src/platform.rs` has the browser's side of files, clocks, controllers and
  sockets under the names of `std`, so the game code is the same.
  `src/capture_web.rs` does the same for screenshots, recording and replay.
- `web/platform.js` loads the game and implements the imports. It comes after
  `vendor-miniquad/js/gl.js` and `vendor-qnds/js/audio.js` in one script and
  may replace functions of both.
- `web/pack.py` puts what the menu needs into one pack; ground textures and
  heights load with their world, sounds in the background.
- Settings, records and ghosts are in `localStorage` as `bosco:<file>`.

`?debug` prints the game's messages to the console and fills
`window.game_stats`. `TRYP_...` hooks work as URL parameters. `?ws_echo=<url>`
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
