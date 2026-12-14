# <img width="48" height="48" alt="switchcraft" src="https://github.com/user-attachments/assets/755cac4d-c0aa-4ea6-985f-6a6e601953b8" /> Switchcraft

<!-- Core project info -->
[![Download](https://img.shields.io/badge/Download-latest-blue)](https://github.com/kem-a/switchcraft/releases/latest)
[![Release](https://img.shields.io/github/v/release/kem-a/switchcraft?semver)](https://github.com/kem-a/switchcraft/releases/latest)
[![License](https://img.shields.io/github/license/kem-a/switchcraft)](https://github.com/kem-a/switchcraft/blob/main/LICENSE)
[![AnyLinux](https://img.shields.io/badge/AnyLinux-compatible-green?logo=linux&logoColor=white)](https://pkgforge-dev.github.io/Anylinux-AppImages/)
![GTK 4](https://img.shields.io/badge/GTK-4-blue?logo=gtk)
![Rust](https://img.shields.io/badge/Rust-language-orange?logo=rust)
[![Stars](https://img.shields.io/github/stars/kem-a/switchcraft?style=social)](https://github.com/kem-a/switchcraft/stargazers)

A small utility for GNOME and KDE Plasma that makes the whole desktop follow the light and dark style. It is written in Rust with GTK 4 and libadwaita. Each time the style changes, it runs your shell commands and applies per-theme settings such as icons, wallpaper, GTK, shell and Kvantum themes. It can also switch the style for you at sunset and sunrise, or at times you pick.

> This AppImage bundles everything and it should work on any Linux distro, including old and musl-based ones.

Kiwi Weather doesn't require FUSE to run, thanks to the [uruntime](https://github.com/VHSgunzo/uruntime)

## Preview

<img width="967" height="737" alt="Switchcraft with its list of light and dark commands" src="https://github.com/user-attachments/assets/36fb4e97-45f7-4c1d-bc4c-ebff35c124e9" />

## Commands

Every command belongs to either the light or the dark style, and Switchcraft runs the matching list when the desktop switches. You can type any shell command, or use a built-in one: pick a setting and a value from a list instead of writing the command yourself. Only the built-ins for the running desktop show up:

- GNOME: color scheme, accent color, icon, GTK, cursor and shell theme, wallpaper, Night Light.
- KDE Plasma: global theme, color scheme, Plasma style, icon and cursor theme, wallpaper.
- Any desktop: Kvantum theme, when Kvantum is installed.

Commands can be edited, turned off or deleted, and a delete can be undone. Drag rows to reorder them. One toggle moves a command from light to dark or back.

Constants save you from repeating long values. Define one once and use it in any command as `$NAME` or `${NAME}`.

To take your setup to another machine, export the commands and constants to a zip file and import it there.

## Background monitor

The Monitor switch in the header starts the background monitor and adds it to autostart. After that the window can stay closed. Edits apply on the next switch, without a restart.

## Automatic switching

Switchcraft can change the style at sunset and sunrise, or at custom times. Turn it on in Preferences → Automatic Switching. The location comes from GeoClue when you allow it, otherwise from the system time zone.

On KDE Plasma it only runs your light or dark commands, so the global theme changes only if you add a Global Theme command. It also stays off while Plasma's own automatic switching is on.

<details> <summary> <H4>Examples</H4> <b>(click to open)</b> </summary>

Switch the legacy GTK theme to dark:

```sh
gsettings set org.gnome.desktop.interface gtk-theme 'adw-gtk3-dark'
```

Switch the icon theme to light:

```sh
gsettings set org.gnome.desktop.interface icon-theme 'MacTahoe-light'
```

Change the Dash2Dock Lite background with the style. First add two constants:

```sh
D2DL_SCHEMADIR="$HOME/.local/share/gnome-shell/extensions/dash2dock-lite@icedman.github.com/schemas"
D2DL_SCHEMA="org.gnome.shell.extensions.dash2dock-lite"
```

Then one command for light:

```sh
gsettings --schemadir $D2DL_SCHEMADIR set $D2DL_SCHEMA background-color '(0.063, 0.1216, 0.1882, 1.0)'
```

And one for dark:

```sh
gsettings --schemadir $D2DL_SCHEMADIR set $D2DL_SCHEMA background-color '(0.3373, 0.4392, 0.5294, 1.0)'
```

</details>

## Installing

Switchcraft ships as an [AppImage](https://github.com/kem-a/switchcraft/releases). Download it, enable execute and run it or use [AppManager](https://github.com/kem-a/AppManager) to seemlesly integrate with your linux desktop.

## Development

You need Rust 1.92 or newer with `cargo`, a C compiler, `make`, `pkg-config`, `gettext`, `glib-compile-resources` and `glib-compile-schemas`. You also need GTK 4, libadwaita 1.8+ and GLib 2.66+ (with GIO) and their development files. If your distribution ships an older Rust, get a newer one from [rustup](https://rustup.rs).

```sh
# Debian, Ubuntu
sudo apt install build-essential cargo rustc pkg-config gettext \
  libglib2.0-dev libgtk-4-dev libadwaita-1-dev

# Fedora
sudo dnf install gcc make cargo rust pkgconf-pkg-config gettext \
  glib2-devel gtk4-devel libadwaita-devel

# Arch, Manjaro (base-devel brings the compiler, make and pkgconf)
sudo pacman -S --needed base-devel rust gettext glib2 gtk4 libadwaita
```

Build and install for your user:

```sh
make
make install PREFIX=$HOME/.local
```

To uninstall, use the same `PREFIX`:

```sh
make uninstall PREFIX=$HOME/.local
```

For a system-wide install, leave out `PREFIX` (it defaults to `/usr/local`) and run the install and uninstall steps with `sudo`. `make install` only copies files, so `sudo` never runs `cargo`. `make check` runs the tests.

At runtime Switchcraft calls `gsettings`, and `pkill` to stop the monitor script left behind by versions before 2.0. The rest is optional: GeoClue with location services on for exact sunrise and sunset times, Plasma's `plasma-apply-*` tools for the KDE built-ins, and `kvantummanager` for the Kvantum one.

### AppImage

```sh
scripts/make-anyimage.sh   # portable AppImage, long build
scripts/make-appimage.sh   # quick AppImage from the make build
```

`make-anyimage.sh` builds inside an Arch Linux container, so all you need is podman. The result ends up in `build-anyimage/dist/`.

`make-appimage.sh` packages your `make` build and uses the GTK and libadwaita installed on the host. It needs `bash` and `appimagetool`, which it downloads if missing. The AppImage it makes needs FUSE to run.

## Translations

The UI uses gettext. [po/README.md](po/README.md) explains the workflow. To refresh the template without touching the existing `.po` files, run `./scripts/translations.sh --pot-only`.
