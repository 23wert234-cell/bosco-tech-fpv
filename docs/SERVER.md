# Host your own server

Your friends join with the downloaded game or in a browser, and all meet in the same rooms.
Back to the [README](../README.md).

You need a 64-bit Linux machine with `git` and
[Docker with Compose](https://docs.docker.com/compose/install/). The first start compiles the
server and the browser version, which takes a while.

## 1. Get it and start it

```sh
git clone https://github.com/23wert234-cell/bosco-tech-fpv.git bosco-mp
cd bosco-mp
docker compose up -d --build
```

The first line clones into a folder called `bosco-mp`. **Run all commands on this page in that
folder:** `docker-compose.yml` is in there.

Look whether it runs:

```sh
docker compose ps
docker compose logs bosco-mp-racing
```

The log should say `Bosco Tech FPV multiplayer server, protocol ..., listening on 0.0.0.0:7777`.

## 2. What is running

| Service | Port | |
|---|---|---|
| `bosco-mp-racing` | 7777 | **all modes:** racing, freestyle, Kamikaze, Dogfight, mini games |
| `bosco-mp-freestyle` | 7778 | the same server once more, freestyle unless a game asks for something else |
| `bosco-mp-kamikaze` | 7779 | the same, Kamikaze |
| `bosco-mp-dogfight` | 7780 | the same, Dogfight |
| `bosco-web` | 8090 | the game in the browser, only for this machine at first |

Port 7777 is enough for everything, and the browser version uses it too. To run just these two:

```sh
docker compose up -d --build bosco-mp-racing bosco-web
```

## 3. Join

**Downloaded game:** MULTIPLAYER > SERVER ADDRESS, type the address of the server with its port,
for example `192.168.1.20:7777`, then pick a mode. All pilots need the same address.

**Browser:** open `http://127.0.0.1:8090` on the server itself. To open it for other devices, make
a file called `.env` in the folder `bosco-mp`:

```sh
BOSCO_WEB_BIND=0.0.0.0:8090
```

Run `docker compose up -d` again and open `http://192.168.1.20:8090`, with the address of your server.

**Over the internet:**

- Downloaded game: forward TCP port 7777 of your router to the server. Friends type your public
  address or domain, with `:7777`.
- Browser: put a proxy with HTTPS or a `cloudflared` tunnel in front of port 8090. It has to let
  WebSockets through at `/ws`. Examples are in [web/README.md](../web/README.md#https).
- Open only the ports you need.

## 4. Update

```sh
cd bosco-mp
git pull origin main
docker compose up -d --build --force-recreate --remove-orphans
```

This restarts the servers, so pilots lose their connection for a moment.
Games and servers of different versions work together, but a new mode needs a new server.

## 5. Settings

Put them into the file `.env` in the folder `bosco-mp`, one per line, then run
`docker compose up -d`:

```sh
MP_BOTS=4
MP_MINI_BOTS=4
MP_BOT_LEVEL=MIXED
BOSCO_WEB_BIND=0.0.0.0:8090
```

| In `.env` | |
|---|---|
| `MP_BOTS` | Dogfight: bots join until there are this many pilots, 0 (none, as set at first) to 8 |
| `MP_MINI_BOTS` | the same for the mini games, 4 at first, 0 for none |
| `MP_FRONT_BOTS` | Kamikaze Front: bots fill both sides up to so many pilots together, 12 at first, 0 for none |
| `MP_BOT_LEVEL` | `EASY`, `MEDIUM`, `HARD`, `ACE` or `MIXED` (as set at first) |
| `MP_CHECK` | `on` (as set at first): shots through walls and impossible movements don't count; `log`: they are only noted in the log; `off` |
| `MP_MAX_PER_IP` | connections from one address to port 7777, 256 at first |
| `BOSCO_WEB_BIND` | address and port of the browser version, `127.0.0.1:8090` at first |

These belong to the server program itself. With Docker they go under `environment:` in
`docker-compose.yml`:

| Variable | |
|---|---|
| `MP_BIND` | address and port, `0.0.0.0:7777` |
| `MP_MODE` | mode of clients that don't ask for one (never `DOGFIGHT` or the mini games) |
| `MP_WEB_DIR` | also serve these files, e.g. the browser version |
| `MP_MAX_CONNS` | 512 connections in all |
| `MP_MAX_PER_IP` | 32 per address without Docker |
| `MP_TRUST_PROXY=1` | take addresses from `X-Forwarded-For`; only behind a proxy |

## 6. Stop and remove

```sh
docker compose stop      # stop, keep everything
docker compose down      # remove the containers
```

The server keeps no files: scores and votes are gone after a restart. Records, settings and
ghosts are with the pilots.

## If something doesn't work

| | |
|---|---|
| `no configuration file provided` | you are not in the folder `bosco-mp` |
| `port is already allocated` | another program uses the port: change the number on the left in `docker-compose.yml`, `"7787:7777"` |
| the game doesn't connect | is the port in the address? Does the firewall of the server let TCP 7777 through? |
| the page opens, multiplayer doesn't | `bosco-mp-racing` has to run too, and a proxy has to pass `/ws` on |
| the page doesn't open on another device | `BOSCO_WEB_BIND` is not set, see [Join](#3-join) |
| still the old version after an update | `git log -1` shows what you have; then the command under [Update](#4-update) once more |

`docker compose logs -f` shows what the servers say, `Ctrl+C` ends it.

## Without Docker

With Rust 1.87 or newer ([how to get it](INSTALL.md#install-and-run)), in the folder `bosco-mp`:

```sh
MP_BIND=0.0.0.0:7777 cargo run --release --manifest-path server/Cargo.toml
```

How game and server talk is in [PROTOCOL.md](PROTOCOL.md).
