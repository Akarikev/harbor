# Changed libraries

Four libraries with fixes Harbor needs, used through `[patch.crates-io]` in `Cargo.toml`.

| Library | Version | Change |
|---|---|---|
| `cosmic-text` | 0.15.0 | Variable fonts use the right weight |
| `iced_tiny_skia` | 0.14.1 | Boxes draw faster and leave no lines behind |
| `iced_winit` | 0.14.1 | Resizing applies at once; no title bar font lookup; one deprecated call replaced |
| `softbuffer` | 0.4.8 | Transparent windows on Wayland |

To update one, copy in the new release and apply its change again. `diff -r` against `~/.cargo/registry/src` shows it.
