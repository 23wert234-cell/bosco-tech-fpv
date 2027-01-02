# Install, update, remove

How to get the game on Linux, Windows and in the browser. Back to the [README](../README.md).

## Download (Linux x86_64)

Get
[Bosco-Tech-FPV-x86_64.AppImage](https://github.com/23wert234-cell/bosco-tech-fpv/releases/download/appimage-latest/Bosco-Tech-FPV-x86_64.AppImage),
then:

```sh
chmod +x Bosco-Tech-FPV-x86_64.AppImage
./Bosco-Tech-FPV-x86_64.AppImage
```

GitHub Actions rebuilds it on every push to `main`; a `v*` tag gets a release
of its own. Settings, ghosts and leaderboards are kept in
`~/.local/share/bosco-tech-fpv-appimage` (`BOSCO_SAVE_DIR` changes that). To
update, use HOME > UPDATE in the game.

While you fly or watch a ghost, and for three minutes after that or after using a
controller in the menus, the game keeps the screen from dimming and locking
(`org.freedesktop.ScreenSaver` on Linux, which KDE Plasma, GNOME and hypridle
have; a wake lock in the browser). Minimised or closed it lets go at once.

## Uninstall

For an installation by `install.sh`, run `uninstall.sh`. It asks before it
deletes your own files (options, records, ghosts, profile, own maps, photos and
videos). By default, and where nobody can answer, they stay in
`~/.local/share/bosco-tech-fpv`, where a later install finds them again.
`--keep-saves` and `--delete-saves` answer beforehand, `--help` tells more.

For the AppImage, delete the file; your files stay in the folder named above.

## Install with install.sh

```sh
git clone https://github.com/23wert234-cell/bosco-tech-fpv.git
cd bosco-tech-fpv
./install.sh
```

It works on Arch, Debian, Ubuntu, Fedora and systems made from them. The script

1. installs what the game needs, and asks for your password for that,
2. gets Rust 1.87 or newer if it is missing (it asks before it removes another Rust),
3. builds the game, which takes some minutes,
4. puts Bosco Tech FPV and Update Bosco Tech FPV into your app menu, and the command
   `~/.local/bin/bosco-tech-fpv`.

Keep the folder: the game runs from it. To update, use HOME > UPDATE in the game, the entry
in the app menu, or `~/.local/bin/bosco-tech-fpv --update`.

## Install and run

You need a 64-bit Linux with a desktop (X11 or Wayland), a Rust compiler and
a C compiler. Then copy-paste the block for your distribution.

Things you should already have on any normal desktop machine: `git` (to clone
and update this repo), `sudo` or `su` (to install packages — the commands
below use `sudo`; if your account can only `su`, run the install line as
`su -c '...'` or switch to root first), and network access. If one of those
is missing, that is the first thing to fix; everything in the distribution
blocks below is what this project actually adds.

The Rust toolchain itself must be **1.87 or newer**. Older toolchains fail
while compiling `fontdue` with `use of unstable library feature
integer_sign_cast`; `rustup update` (or a fresh `rustup` install) fixes it.

### Arch Linux (and Manjaro, EndeavourOS, …)

```sh
sudo pacman -S --needed rust cargo alsa-lib libx11 mesa libxkbcommon \
     libxi libxcursor libxinerama libxrandr libxss
git clone https://github.com/23wert234-cell/bosco-tech-fpv.git
cd bosco-tech-fpv
cargo run --release
```

### Debian / Ubuntu / Linux Mint

```sh
sudo apt install cargo build-essential libasound2-dev \
     libxkbcommon0 libxi6 libxcursor1 libxinerama1 libxrandr2 libxss1
git clone https://github.com/23wert234-cell/bosco-tech-fpv.git
cd bosco-tech-fpv
cargo run --release
```

If your apt says `libasound2-dev` is unknown (Ubuntu 24.04 renamed some
packages), use `libasound2t64` and `libasound2-dev` from the same release.

### Fedora

```sh
sudo dnf install cargo gcc alsa-lib-devel libX11-devel mesa-libGL-devel \
     libxkbcommon-devel libXi-devel libXcursor-devel libXinerama-devel \
     libXrandr-devel libXss-devel
git clone https://github.com/23wert234-cell/bosco-tech-fpv.git
cd bosco-tech-fpv
cargo run --release
```

### Other distributions

Same recipe with your package manager: a Rust compiler (`cargo`), a C
compiler (`gcc`), the ALSA development files (`alsa-lib-devel` or
`libasound2-dev`), and the X11 runtime libraries. The X11 ones are loaded by
name at startup: `libX11`, `libGL`, `libxkbcommon`, `libXi`, `libXcursor`,
`libXinerama`, `libXrandr`, `libXss`. If the game starts and prints
`LibraryNotFound(libxkbcommon…)` or similar, install exactly that library.

### Using Wayland

The game speaks X11 and runs through XWayland, which GNOME and KDE start
automatically. If yours is missing, install `xorg-xwayland` (Fedora) or
`xwayland` (Debian, Arch).

### If it panics with `XOpenDisplay() failed`

The panic means the game could not open an X connection — nothing is wrong
with the build. Triage with `echo $DISPLAY` (empty confirms the diagnosis)
and `echo $XDG_SESSION_TYPE`:

- **Wayland without XWayland:** install `xwayland` (Debian, Arch) or
  `xorg-xwayland` (Fedora), or log in to an X11 session from the login
  screen.
- **A root shell on a user's desktop:** root does not have the desktop
  user's X cookie. Run the game as the desktop user, or as that user run
  `xhost +local:` and then `sudo -E ./target/release/bosco-tech-fpv`, or
  `export XAUTHORITY=/home/<user>/.Xauthority DISPLAY=:0`.
- **Headless or plain SSH:** there is no X at all. Install Xvfb
  (`sudo apt install xvfb`) and run
  `xvfb-run -a ./target/release/bosco-tech-fpv`. Audio will not work there;
  rendering and the HUD are fine.

### Starting the game

```sh
cargo run --release          # builds into target/ and starts it
# or, once built:
./target/release/bosco-tech-fpv
```

### Windows

Requirements for building and running on Windows 10/11 (issue #233):

- **Toolchain**: Rust **1.87 or newer** via `rustup` with the MSVC toolchain (`x86_64-pc-windows-msvc`) and Git for Windows.
- **Build & run**:

```sh
git clone https://github.com/23wert234-cell/bosco-tech-fpv.git
cd bosco-tech-fpv
cargo run --release
```

- **Controllers & FPV radios**: `src/main.rs` includes a zero-dependency `winmm.dll` (`joyGetPosEx`) backend under `#[cfg(target_os = "windows")]` that polls USB HID gamepads and FPV radios (`JOYSTICKID1..15`), alongside the Linux `/dev/input/js*` backend.
- **Verification status**: Cross-platform `winmm.dll` support is compiled in. The whole crate (including the `cfg(target_os = "windows")` paths) also passes `cargo check --release --target x86_64-pc-windows-gnu` with zero warnings of our own, and the winmm backend now shares the unix pad-unplug bookkeeping. Full end-to-end verification on a physical Windows PC (DPI scaling, WASAPI audio, and live controller run) is still pending (#233).

### In the browser

`docker compose up -d --build bosco-web`, then open http://127.0.0.1:8090.
It also runs on phones and tablets, with sticks on the screen or a Bluetooth
controller. More in [web/README.md](../web/README.md).

### Updating the game

A green NEW at HOME > UPDATE means that there is a newer version. The page
behind it shows what changed, downloads the version GitHub has already built
(nothing is compiled), checks it and offers a restart; LATER uses it at the
next start. It works for the AppImage and for a clone on Linux x86_64 that is
on `main` without changes of its own; any other clone is left alone. The game
looks for new versions every few hours; UPDATE CHECK in OPTIONS > CLIPS & UPDATES
turns that off.

After such an update start the game with `./target/release/bosco-tech-fpv`:
`cargo run` would compile it again. To compile the newest version yourself,
which takes many minutes, run `./update.sh`, or:

```sh
git pull
cargo run --release
```

Your settings (`options.json`) and controller calibration
(`controller.json`, and a `controller-….json` for each device) survive updates.
