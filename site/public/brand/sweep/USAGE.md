# kuizer / Sweep

Sweep is the orange broom of kuizer. It exists as a vector app icon with a light and a dark tile, and as a 3D model.

| Folder      | Use                                                                                                                           |
| ----------- | ----------------------------------------------------------------------------------------------------------------------------- |
| `marks`     | The broom without a tile, in color and in black, white and orange                                                             |
| `mascot`    | Transparent 1024 pixel renders of the 3D model in three poses, and the model as `kuizer.glb`                                  |
| `wordmarks` | Outlined IBM Plex Mono typography in black, white and orange                                                                  |
| `logos`     | Horizontal and stacked logos for light and dark backgrounds                                                                   |
| `icons`     | App PNGs from 16 to 1024 pixels with a light tile (`app-`) and a dark tile (`app-dark-`), maskable web icons and a macOS ICNS |
| `favicons`  | Multi-resolution ICO, PNGs, theme-specific SVGs and Apple touch icon                                                          |
| `social`    | Open Graph 1200 × 630, square 1200 × 1200, GitHub 1280 × 640, banner 1500 × 500 and README 1280 × 320                         |
| `tray`      | macOS menu bar template images, Linux tray PNGs and a symbolic SVG                                                            |
| `email`     | Transparent email signatures at 600 × 180                                                                                     |
| `source`    | Vector sources, mascot renders, outlined typography and the font license                                                      |

Logos ending in `light` use dark lettering for a light background. Logos ending in `dark` use white lettering for a dark background. Favicons and app icons are named after their tile. PNG and WebP logos have transparent backgrounds. Social images have an opaque background.

Use the light app icon by default and the dark one in dark surroundings. Icons of 48 pixels and smaller use a simplified drawing with fewer bristles and no blocks. Use a single-color mark when color is unavailable. Keep the broom whole, preserve its proportions and leave the width of its handle free around it.

`manifest.json` lists file dimensions, formats and SHA-256 hashes. Regenerate the exports from the site directory with `bun scripts/build-brand.mjs`. The exporter uses Sharp and the system `zip` and `fc-match` commands. The social images need the Inter Display and IBM Plex Mono Text fonts installed, and the exporter stops if either is missing.

The model is a Blender script, `packaging/mascot/mascot.py` in the repository. After a change, render it again from the repository root, then run the exporter:

```sh
blender -b --factory-startup -P packaging/mascot/mascot.py -- /tmp/mascot stills 1400
blender -b --factory-startup -P packaging/mascot/mascot.py -- /tmp/mascot sweep 384
python3 packaging/mascot/sprites.py /tmp/mascot
```

`sprites.py` needs Pillow. It also writes the pictures the desktop app uses.
