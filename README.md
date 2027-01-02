# BOSCO TECH FPV

**Fly FPV drones and planes: race, do tricks, fight and build your own maps.**
A game for Linux, written in Rust. It also runs in a browser, on phones too.

**[Download for Linux](https://github.com/23wert234-cell/bosco-tech-fpv/releases/download/appimage-latest/Bosco-Tech-FPV-x86_64.AppImage)**
· [How to play](docs/PLAYING.md) · [Multiplayer](docs/MULTIPLAYER.md) · [Install from source](docs/INSTALL.md)

![Nine of the 24 maps](docs/maps.jpg)

## What's in it

- **24 maps.** Nine are real places built from open survey data, such as Paris around the
  Eiffel Tower, Petra and the Landwasser Viaduct ([all maps](docs/PLACES.md)).
- **24 aircraft:** 19 multirotors from a 65 mm whoop to a 10" cinelifter, and five planes.
- **Races** with medals, ghosts and a clock that starts at GO, and **freestyle** with points for tricks.
- **Dogfight and Kamikaze,** online, and Dogfight against bots too.
- **Five mini games:** ribbon cutting, drone ball, goat herding, drift chase and dirt bikes.
- **A map editor.** Share your maps as a file or as a text for a chat.
- **Real flight physics:** measured motor curves, a battery that sags, wind, prop wash and crashes.
- **Keyboard, gamepad, touch sticks or your own FPV radio** (EdgeTX and OpenTX).

## Start

Download the [AppImage](https://github.com/23wert234-cell/bosco-tech-fpv/releases/download/appimage-latest/Bosco-Tech-FPV-x86_64.AppImage)
(64-bit Linux), then:

```sh
chmod +x Bosco-Tech-FPV-x86_64.AppImage
./Bosco-Tech-FPV-x86_64.AppImage
```

1. Say what you fly with: GAMEPAD, FPV RADIO or SKIP for the keyboard.
2. New to FPV? Take HOME > TRAINING.
3. Newer versions are under HOME > UPDATE.

[Build it yourself](docs/INSTALL.md#install-and-run) on Arch, Debian, Fedora and others.
Windows can be built from source, but nobody has tested it fully on a real PC yet.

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

## Race gates

![The start gate before and now, by day and at night](docs/pr/gates.jpg)

## Aircraft

Sizes, weights and measurements are in [DRONES.md](docs/DRONES.md).

![All aircraft](docs/drones/all.jpg)

## Mini games

![The five mini games](docs/pr/minigames.jpg)

## Map editor

Choose a landscape, click gates onto the ground, add buildings and ramps, and press `F5` to fly it.
[Your first track in 6 steps](docs/CUSTOM_MAPS.md).

![The map editor](docs/pr/editor.jpg)

## Your own server

```sh
docker compose up -d --build
```

This starts the game servers and the browser version. Settings and ports are in
[MULTIPLAYER.md](docs/MULTIPLAYER.md), the browser version in [web/README.md](web/README.md).

## More to read

| | |
|---|---|
| [How to play](docs/PLAYING.md) | controls, menus, settings, races, crashes, planes |
| [Multiplayer](docs/MULTIPLAYER.md) | Dogfight, guns, bots, servers |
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
