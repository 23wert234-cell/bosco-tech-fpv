# BOSCO TECH FPV

**Fly FPV drones and planes: race, do tricks, fight and build your own maps.**
A game for Linux, written in Rust. It also runs in a browser, on phones too.

**[Download for Linux](https://github.com/23wert234-cell/bosco-tech-fpv/releases/download/appimage-latest/Bosco-Tech-FPV-x86_64.AppImage)**
· [How to play](docs/PLAYING.md) · [Install](#install) · [Multiplayer](docs/MULTIPLAYER.md) · [Host a server](docs/SERVER.md)

![Nine of the 24 maps](docs/maps.jpg)

## What's in it

- **24 maps.** Nine are real places built from open survey data, such as Paris around the
  Eiffel Tower, Petra and the Landwasser Viaduct ([all maps](docs/PLACES.md)).
- **24 aircraft:** 19 multirotors from a 65 mm whoop to a 10" cinelifter, and five planes.
- **Races** with medals, ghosts and a clock that starts at GO, and **freestyle** with points for tricks.
- **Dogfight and Kamikaze,** online or against bots. In Kamikaze Front two sides push a front line,
  with jammers, nets, supply trucks and drones on radio or fibre.
- **Five mini games:** ribbon cutting, drone ball, goat herding, drift chase and dirt bikes.
- **A map editor.** Share your maps as a file or as a text for a chat.
- **Real flight physics:** measured motor curves, a battery that sags, wind, prop wash and crashes.
- **Keyboard, gamepad, touch sticks or your own FPV radio** (EdgeTX and OpenTX).

## Install

There are two ways. Both end with the same game, and both update under HOME > UPDATE.

### Option 1: download it

For any 64-bit Linux, nothing to compile. Get the
[AppImage](https://github.com/23wert234-cell/bosco-tech-fpv/releases/download/appimage-latest/Bosco-Tech-FPV-x86_64.AppImage), then:

```sh
chmod +x Bosco-Tech-FPV-x86_64.AppImage
./Bosco-Tech-FPV-x86_64.AppImage
```

### Option 2: git clone and install.sh

For Arch, Debian, Ubuntu and Fedora. It installs what is needed, builds the game and puts it
into your app menu:

```sh
git clone https://github.com/23wert234-cell/bosco-tech-fpv.git
cd bosco-tech-fpv
./install.sh
```

Other systems, building by hand, Windows and removing: [INSTALL.md](docs/INSTALL.md).

### First flight

1. Say what you fly with: GAMEPAD, FPV RADIO or SKIP for the keyboard.
2. New to FPV? Take HOME > TRAINING.

## Controls

| | Keyboard | Gamepad or radio (Mode 2) |
|---|---|---|
| Throttle | `W` `S` | left stick, up and down |
| Yaw | `A` `D` | left stick, sideways |
| Pitch and roll | arrow keys | right stick |
| FPV or chase camera | `C` | |
| Angle or acro | `V` | |
| Fire in Dogfight | `Space` | button 5; with a radio the guns fire by themselves |
| Return to home | `H` | |
| Back to the start after a crash | hold `Backspace` | hold the left shoulder button |
| Pause | `Esc` | |

Everything can be changed in OPTIONS > CONTROLS. More in [How to play](docs/PLAYING.md).

**FPV radio:** plug it in, choose USB JOYSTICK (HID) on its screen and set the USB joystick
mode to CLASSIC ([details](docs/PLAYING.md#first-launch)).

## Aircraft

Sizes, weights and measurements are in [DRONES.md](docs/DRONES.md).

![All aircraft](docs/drones/all.jpg)

## Kamikaze Front

![Kamikaze before, and the Front: under a net, next to a jammer, a supply truck, trenches, the end of a round](docs/pr/front.jpg)

The rules are in [FRONT.md](docs/FRONT.md).

## Mini games

![The five mini games](docs/pr/minigames.jpg)

## Map editor

Choose a landscape, click gates onto the ground, add buildings and ramps, and press `F5` to fly it.
[Your first track in 6 steps](docs/CUSTOM_MAPS.md).

![The map editor](docs/pr/editor.jpg)

## Host your own server

You need Linux, `git` and [Docker with Compose](https://docs.docker.com/compose/install/).
This clones the game into a folder called `bosco-mp` and starts everything from there:

```sh
git clone https://github.com/23wert234-cell/bosco-tech-fpv.git bosco-mp
cd bosco-mp
docker compose up -d --build
```

| | Address |
|---|---|
| Downloaded game | MULTIPLAYER > SERVER ADDRESS: `your-server:7777`, for all modes |
| Browser | `http://127.0.0.1:8090` on the server itself |

**Update it later,** in the same folder:

```sh
cd bosco-mp
git pull origin main
docker compose up -d --build --force-recreate --remove-orphans
```

Opening it to friends, the browser version on other devices, bots, all settings and what to do
if it doesn't work: **[the server guide](docs/SERVER.md)**.

## More to read

| | |
|---|---|
| [How to play](docs/PLAYING.md) | controls, menus, settings, races, crashes, planes |
| [Multiplayer](docs/MULTIPLAYER.md) | Dogfight, guns, bots |
| [Host a server](docs/SERVER.md) | start, join, update, settings |
| [Kamikaze Front](docs/FRONT.md) | rules and numbers |
| [Mini games](docs/MINIGAMES.md) | rules, and how to add a place |
| [Custom maps](docs/CUSTOM_MAPS.md) | the editor, keys, file format |
| [Maps](docs/PLACES.md) | every map, its data and its sources |
| [Aircraft](docs/DRONES.md) | figures of every drone and plane |
| [Medals](docs/MEDALS.md) | how the times are made |
| [Install](docs/INSTALL.md) | all systems, updating, removing |
| [For developers](docs/CODE.md) | test hooks and how things work; also [light](docs/LIGHT.md), [look](docs/LOOK.md), [network](docs/PROTOCOL.md) |
| [History](docs/HISTORY.md) | notes from the first weeks |

## Credits

Where every sound, picture and model comes from: [docs/ASSETS.md](docs/ASSETS.md).

Map data of the real places: © OpenStreetMap contributors (ODbL); Source:
Federal Office of Topography swisstopo; IGN – LiDAR HD, BD TOPO and BD ORTHO (Licence Ouverte 2.0);
© GeoBasis-DE / LGB, dl-de/by-2-0, data changed;
© Kartverket (Norway), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), data changed;
Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH
2014-2018, provided under COPERNICUS by the European Union and ESA; all rights
reserved. Details in [docs/PLACES.md](docs/PLACES.md) and, for the scanned
materials (CC0) of Quarry Valley, [docs/LOOK.md](docs/LOOK.md).

### Where the game began

The project began in December 2026 as a fan-made remake of another game,
TRYP FPV, and at first used files taken from it: sounds, textures, terrain and
placements. All of those files have been replaced by work of our own or open
data since. What each file is and where it comes from, and the few values that
are still the same, is in [docs/ASSETS.md](docs/ASSETS.md).
