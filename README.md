# Harbor

See every program using a port on your computer, and stop it.

Harbor is a small Linux app that lists your open TCP ports with the program behind each one. On GNOME it is a menu in the top bar (can still float). On other desktops it is a tray icon with a small window.

## Features

- Name, folder, CPU and memory of each program, updated while Harbor is open
- Full command, address, process ID and running time when you click a row
- Stop or force stop, one program or several at once
- Open a port in your browser, or copy its command
- System ports are shown but can't be stopped, and neither can programs your desktop needs
- Follows your light or dark theme, and blurs what's behind it
- Works fully from the keyboard

## Install

```sh
curl -fsSL https://akarikev.github.io/harbor/install.sh | sh
```

The script finds your system, adds Harbor's signed package source and installs it. You can [read it first](install.sh).

**On GNOME,** log out and back in, then open Harbor from the applications menu. **On other desktops,** open it from the applications menu. It starts by itself from the next login.

### Supported systems

| | |
|---|---|
| **Ubuntu, Debian** | Ubuntu 24.04+, Debian 13+, Mint 22+, Pop!_OS 24.04+ |
| **Fedora** | 43+ |
| **openSUSE** | Tumbleweed |
| **Arch** | Arch, Manjaro, CachyOS, Omarchy |
| **Desktops** | GNOME 46 to 51, KDE Plasma 6, Cinnamon |
| **Processors** | Intel, AMD and 64-bit ARM |

Xfce, COSMIC, Hyprland, niri and Sway should work but aren't tested yet. The last three need a bar with a tray.

Other systems with glibc 2.39 or newer get an AppImage, except on GNOME. It doesn't start at login.

### Update

Harbor updates with the rest of your system:

| System | Command |
|---|---|
| Ubuntu, Debian | `sudo apt update && sudo apt upgrade` |
| Fedora | `sudo dnf upgrade` |
| openSUSE | `sudo zypper dup` |
| Arch | `sudo pacman -Syu` |
| AppImage | Run the install command again |

Packages are also on the [Releases](https://github.com/Akarikev/harbor/releases/latest) page.

### Remove

| System | Command |
|---|---|
| Ubuntu, Debian | `sudo apt purge harbor` |
| Fedora | `sudo dnf remove harbor` |
| openSUSE | `sudo zypper remove harbor` |
| Arch | `sudo pacman -Rn harbor` |
| AppImage | `rm ~/.local/bin/harbor` |

## Use

| To | Do this |
|---|---|
| See details | Click a row |
| Stop a program | Click the X, then Stop. Use Force stop if it doesn't respond |
| Select several | Ctrl+click, or Shift+click for a range |
| See system ports | Turn on System |
| Move Harbor on GNOME | Click the pin, then drag the header |
| Close | Press Escape or click elsewhere |

## Build from source

Requires [Rust](https://rustup.rs).

```sh
git clone https://github.com/Akarikev/harbor.git
cd harbor
cargo dev                       # the app, rebuilt when you save a file
cargo dev gnome                 # the GNOME menu in a window (needs mutter-dev-bin)
packaging/build-in-docker.sh    # all packages, in dist/
```

See [TESTING.md](TESTING.md) for tests and releases, and [CHANGELOG.md](CHANGELOG.md) for what changed.

## Acknowledgements

Harbor was inspired by [Ports](https://ports-app.com) for macOS, built by [Alex Tapper](https://x.com/ABTapper). See [the original tweet](https://x.com/ABTapper/status/2068587240670843083) that sparked the idea. Harbor is an independent Linux project and isn't affiliated with Ports or Cursor.

## License

MIT, see [LICENSE](LICENSE).
