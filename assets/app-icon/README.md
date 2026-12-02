# AlmostVector app icon

<img src="hicolor/256x256/apps/com.almostworks.almostvector.png" alt="AlmostVector app icon: the AlmostCAD swirl" width="128">

**Artwork:** the AlmostCAD swirl (the project owner's artwork), centre-cropped square and set on a rounded tile
(corner radius 21.9 % of the side). It replaced the original icon in this fork (FORK.md).
Licence: [LICENSE.txt](LICENSE.txt).

**Tile:** Windows and Linux icons use the full-bleed rounded tile. macOS icons put it on Apple's grid (an 824 px
body centred on a transparent 1024 px canvas). The source photo is 627 px square, so the 512 px and 1024 px
sizes are upscaled; replace them from a larger swirl master when there is one.

## Files

| File | What | Used by |
|---|---|---|
| `vectorcraft.svg` | the 512 px tile (a PNG embedded in an SVG wrapper) | source for the `hicolor/scalable` copy |
| `vectorcraft-small.svg` | the same tile at 128 px, for places where size matters | `hicolor/scalable` |
| `vectorcraft-1024.png` | 1024 px on Apple's grid | docs, store listings |
| `vectorcraft-macos-512.png` | the same at 512 px | runtime Dock icon (`apps/vectorcraft/src/main.rs`) |
| `vectorcraft.icns` | macOS icon set, 16 to 1024 px | `cargo xtask bundle` (`CFBundleIconFile`) |
| `vectorcraft.ico` | Windows icon, 16 to 256 px | `apps/vectorcraft/build.rs` (embedded in the `.exe`) |
| `hicolor/<size>/apps/com.almostworks.almostvector.png` | Linux theme icons, 16 to 512 px; the 256 one is also the runtime icon on Windows and Linux, the 128 one the mark in the app bar and About box (`crates/ui-egui/src/brand.rs`) | `packaging/linux/com.almostworks.almostvector.desktop` |
| `hicolor/scalable/apps/com.almostworks.almostvector.svg` | Linux scalable icon | as above |
| `vectorcraft-nightly.png` | the full tile, hue-shifted so a nightly never reads as the stable app, 1024 px | the Nightly feed's art |
| `vectorcraft-nightly-1024.png` | the same tile with Apple's margin, 1024 px | the Nightly `.app` master |
| `vectorcraft-nightly.ico` | Windows icons for the Nightly executable, 16 to 256 px | `apps/vectorcraft/build.rs` when built for `nightly-v1` |
| `vectorcraft-nightly.icns` | macOS icon set for the Nightly `.app`, 16 to 1024 px | `packaging/macos/nightly.sh` |

## How it reaches each OS

- **macOS:** the app sets the Dock / app-switcher icon at runtime (`ViewportBuilder::with_icon`); the
  `.app` from `cargo xtask bundle` carries `vectorcraft.icns`.
- **Windows:** `build.rs` embeds `vectorcraft.ico` and VERSIONINFO with `winresource` (taskbar, Start
  menu, Explorer, Alt-Tab); the runtime icon covers the title bar.
- **Linux:** install `packaging/linux/com.almostworks.almostvector.desktop` to `share/applications/` and
  `hicolor/` to `share/icons/`. The app sets its Wayland app ID / X11 class to
  `com.almostworks.almostvector`, so the dock matches the window to the launcher.

## Regenerate

The files here were made with ImageMagick from the swirl image (see above). `packaging/icons.sh` and
`packaging/nightly-icons.py` still describe the upstream vector pipeline and would restore a vector master only if
`vectorcraft.svg` is a real vector; `nightly-icons.py` also expects the upstream three-colour palette, which the swirl
does not have.
