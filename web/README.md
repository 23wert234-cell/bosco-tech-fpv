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
- `/ws` goes to `bosco-mp-racing`, `-freestyle` or `-kamikaze` by
  `?mode=`. The page also works while they are down. Behind this proxy all
  players share one address: set `MP_TRUST_PROXY=1` on game servers that are
  only reachable through it.
- To offer it on the internet put a reverse proxy with HTTPS in front;
  fullscreen, controllers and recording need it.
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

`platform::Link` reconnects by itself and speaks binary messages. For
`src/net.rs`:

```rust
#[cfg(target_arch = "wasm32")]
use crate::platform::std;

#[cfg(target_arch = "wasm32")]
mod link {
    use super::*;
    use crate::platform::{Link as Ws, LinkEvent};
    pub struct Link(Ws);
    impl Link {
        /// the page's own server passes `/ws` on, whatever `host` says
        pub fn open(_host: &str, mode: u8) -> Link {
            Link(Ws::open(&format!("/ws?mode={}", mode_name(mode))))
        }
        pub fn send(&self, m: Vec<u8>) {
            self.0.send(&m);
        }
        pub fn recv(&self) -> Option<Ev> {
            self.0.recv().map(|e| match e {
                LinkEvent::Open => Ev::Open,
                LinkEvent::Msg(at, m) => Ev::Msg(at, m),
                LinkEvent::Down(why) => Ev::Down(why.into()),
            })
        }
    }
}
```

and `random()` there should return `crate::platform::random()`.
