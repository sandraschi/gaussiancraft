# Target-app parity assessment (stub v0.1, 2026-12-07)

**Target:** the workflow of a browser-based Gaussian splat editor (load a capture, look at it,
clean it, crop it, adjust colour, frame a camera, export), as embodied by PlayCanvas
SuperSplat observed as a black box from its public documentation. GaussianCraft is a clean-room
implementation: no code from that project. It uses only openly documented file formats
(3DGS PLY, SPZ) and calls PlayCanvas's separately installed `splat-transform` tool for the
formats we do not decode ourselves.

**Goal:** a user who cleans captures in such an editor can finish one capture (load, clean,
crop, recolour, export to their target program) without leaving GaussianCraft, and can also make
the capture in GaussianCraft (DIY training or World Labs Marble), which the target does not do.

This is a stub. It lists what parity means and where GaussianCraft stands today; it is not a
measured parity report. `docs/gaps.md` has the detail per area.

## 1. Workflow parity

| Step | Target workflow | GaussianCraft | Status |
|---|---|---|---|
| Load | Drag in PLY, compressed PLY, SPZ, `.splat`, `.sog` | PLY, `.compressed.ply`, SPZ v2/v3/v4, `.splat` natively; `.sog`/`.ksplat`/GLB via `splat-transform` | partial |
| Inspect | Splat count, bounds | `inspect`: count, bounds, SH degree, opacity and scale ranges, non-finite count | done |
| View | Orbit, pan, fly, focus | Orbit, pan, fly (WASD/QE), zoom, reset | partial |
| Select | Brush, lasso, box, sphere selection | none | missing |
| Clean | Delete selected, delete floaters | Prune by opacity, max scale, box, or spatial neighbor-count floaters | partial |
| Crop | Interactive box | Numeric box, sphere and plane (`crop`, `crop_sphere`, `crop_plane`) | partial |
| Transform | Gizmo move, rotate, scale | Numeric translate, rotate (with SH bands 1-3), uniform scale | partial |
| Colour | Per-selection colour and opacity adjust | Recolour near-grey splats with a recipe; global or box/sphere-region exposure, brightness, contrast, saturation, hue and opacity scale | partial |
| Camera path | Keyframes, flythrough render | Turntable and keyframed PNG sequences (`render` with `frames`/`keyframes`) | partial |
| Merge | Multiple scenes in one document | `merge` 2 to 64 files | done |
| Export | PLY, compressed PLY, SPZ, viewer HTML | PLY, `.compressed.ply`, SPZ, `.splat`; GLB/STL/3MF meshes; Blender, Unity, Resonite and Overte hand-offs | partial |
| Undo | Full edit history | Path fields and last result only | partial |

## 2. Beyond the target

- **Two ways to make a splat:** DIY (FFmpeg, COLMAP, Brush, local and free) and World Labs
  Marble (cloud, paid, dry run by default, spend cap and ledger).
- **One bus:** every function is a `dispatch` op shared by the CLI, the MCP server and the
  desktop app, so an agent can do what the window does.
- **Collision mesh** generated from the splat (GLB box), and the hand-offs to game engines
  and social VR worlds.

## 3. Formats

| Format | Read | Write | How |
|---|---|---|---|
| 3DGS PLY (binary LE, SH 0 to 3) | yes | yes | own codec |
| SPZ v2, v3, v4 | yes | v3 (default), v4 | own codec |
| SPZ v1 | via tool | via tool | `splat-transform` |
| `.splat`, `.ksplat`, `.sog`, splat GLB | via tool | via tool | `splat-transform` |
| Compressed PLY | yes | yes | own codec |
| glTF/GLB mesh (collider) | yes (export) | yes | `gltf` crate |

## 4. Keyboard and accessibility (RFC-0014, Craft rule 21)

| Item | Status |
|---|---|
| Every panel action reachable by keyboard (egui focus order, Tab) | partial: egui widgets are focusable; not audited window by window |
| Keyboard camera in the viewport (click or Tab to focus, arrows orbit, Shift+arrows pan, WASD/QE fly, +/- zoom, Home resets) | done |
| Numeric entry for transform and crop | done (`edit` steps take numbers; the app uses number fields) |
| Text contrast 4.5:1, controls 3:1, high-contrast light skins | done for skins (test in `craft-biz-ui`: primary >= 7:1, secondary >= 4.5:1) |
| Viewport exposes role, name and state | partial (role and label since 2026-12-07; not checked with a screen reader) |
| Translations | missing |

## 5. Evidence still to collect

- One real DIY training run from an orbit capture.

Done 2026-12-07: viewport eye-check against `docs/screenshots/plant-front.png`, full-window
screenshots in `docs/images/`.
