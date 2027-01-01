# Testing and releasing

Tests use their own settings and test servers, never yours.

| Command | Checks |
|---|---|
| `./test.sh` | Everything, on your GNOME. Needs GNOME Shell and bubblewrap |
| `packaging/test-install.sh fedora:43` | The package installs, works and removes cleanly on that system. A second argument upgrades from an older package |
| `packaging/test-repo.sh fedora:43` | The install command, updates, and that changed downloads are refused. Run `test-install.sh` first |
| `packaging/test-gnome.sh debian:13` | The package under that system's GNOME |
| `python3 tests/bench_service.py`, `python3 tests/bench_menu.py` | Speed and memory |

The packaging tests need Docker and packages in `dist/`, plus a later version for `test-repo.sh`:

```sh
packaging/build-in-docker.sh
packaging/build-in-docker.sh 999.0.0 dist/next
```

`HARBOR_SHOTS=/some/folder ./test.sh` saves a picture of each screen.

## Trying a new desktop

Install the package in a virtual machine and run `python3 -m http.server 8000`. Then check that:

1. A click on the tray icon opens the window, and a second click closes it.
2. Opening Harbor from the applications menu shows the same window, with no second icon.
3. Port 8000 is listed, opens in the browser, and stops.
4. Escape or a click outside closes the window. Dragging the header moves it.
5. After logging in again, the icon is there and no window opens.
6. Quit removes the icon.

Report the desktop, its version, and what failed.

## Releasing

1. Once: run `packaging/make-key.sh` and follow its steps, then set GitHub Pages to deploy from GitHub Actions.
2. Set the version in `Cargo.toml` and add it to `CHANGELOG.md`.
3. Push a tag such as `v0.4.0`. GitHub tests, publishes the updates and makes the release.
