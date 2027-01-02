# GaussianCraft gaps (2026-12-07)

What a user coming from a browser-based splat editor or a commercial capture app would miss,
and what in GaussianCraft is thinner than its menu suggests. Each line was checked against the
code on the date above. Status words: **missing** (not there), **partial** (works in a narrow
way), **untested** (code path exists, never run end to end on real data), **external** (works
only with a separately installed program).

## Loading and formats

| Area | Status | Detail |
|---|---|---|
| PLY | done | Binary little-endian 3DGS PLY, SH degree 0 to 3, read and write. ASCII and big-endian PLY return `unsupported`. |
| SPZ | partial | Versions 2, 3 and 4 read; version 3 written by default, version 4 (zstd) via spz_version 4. SH degree 4 returns `unsupported`. v1 goes through splat-transform. |
| `.splat` | done | Own reader and writer since 0.5.0 (2026-12-26). |
| `.ksplat`, `.sog`, splat GLB | external | Converted through PlayCanvas `splat-transform`, not by our own codec. Downloaded only after a yes. |
| Compressed PLY (quantised chunks) | done | Native `.compressed.ply` reader and writer (auto-detected by `ply::read`, written for `.compressed.ply` output; supports 12/18-float chunks and SH bands 0 to 3). |
| Very large scenes | partial | The viewport uses the adapter's real limits. `decimate` reduces splat count by visual importance (`max_count` or `ratio`). No level-of-detail streaming yet. |

## Viewing

| Area | Status | Detail |
|---|---|---|
| Orbit camera | partial | Orbit, pan (right/middle/Shift-drag and Shift+arrows), fly (WASD/QE in viewport), zoom, reset. No focus-on-point. |
| Keyboard camera | done | See `docs/target-app-parity.md` section 4; arrows orbit, Shift+arrows pan, WASD/QE fly, +/- zoom and Home resets. |
| Camera paths | partial | `render` supports turntable sweeps (`frames`, `sweep_deg`) and keyframed camera paths (`keyframes`, `frames`) as numbered PNG sequences uploaded once to the GPU. The tour of a stage is saved as MP4 (needs FFmpeg). No timeline editor. |
| Viewport vs headless render | done | Eye-checked 2026-12-07 with the same camera: same orientation and colours (`docs/images/app-dark.png` vs `docs/screenshots/plant-front.png`). Not a pixel comparison. |
| Measurement | done | Two clicks in the window (2026-12-31); metres depend on the stage's units per metre. |
| Grid, axes overlay | missing | |
| Things in a world (stage) | partial | Pictures, videos, figures, portals, sounds, notes, sky, weather, walking, tour, film (2026-12-31). No sound in the window on Linux, no VR headset, no gamepad; rain and snow are not hidden by splats; films have no positional sound. |

## Editing

| Area | Status | Detail |
|---|---|---|
| Crop | partial | Numeric box (`crop`), sphere (`crop_sphere`), and half-space plane (`crop_plane`) crops. No interactive viewport gizmo. |
| Selection | missing | No click, brush, lasso or box selection in the viewport. Every edit applies to the whole scene or a numeric box. |
| Delete selected / floaters | partial | `prune` by minimum opacity, max scale, box (`crop`), and spatial neighbor-count floater removal (`floater_radius`, `min_neighbors`). No viewport brush selection. |
| Transform | done | Translate, uniform scale, rotate about an axis (including real SH band rotation for degrees 1 to 3). |
| Colour | partial | `recolor` tints near-grey splats with a recipe; `color` adjusts exposure, brightness, contrast, saturation and hue globally or inside a box/sphere `region`. No viewport brush selection. |
| Opacity | done | `prune` by threshold and `opacity` step to scale linear opacity. |
| SH bands | done | `reduce_sh` to a lower degree. |
| Merge | done | 2 to 64 files, mixed formats and SH degrees. |
| Undo | partial | Undo and redo restore the window's path fields and last result. They do not undo a file that an op already wrote; outputs refuse to overwrite unless asked. |

## Making splats

| Area | Status | Detail |
|---|---|---|
| DIY training (video, images, COLMAP dataset to splat) | untested | Planner, supervisor, dataset and output checks are tested with fake tools. No real capture has been trained on Goliath yet (Tier 11). Needs FFmpeg, COLMAP and Brush. |
| World Labs Marble generate | done, costs money | Dry run unless `confirm_spend`; cumulative cap; ledger. Needs the owner's key. |
| Single photo to object (TRELLIS.2) or splat (SHARP) | external | Needs the separately installed model runners. |

## Export

| Area | Status | Detail |
|---|---|---|
| Blender | done | Verified against a real Marble collider (0.16 m median alignment). |
| Unity | partial | Copy, glTFast install and batch import verified with Unity 6000.2. Splat rendering inside Unity needs a splat renderer package the user chooses; not verified. |
| Resonite | untested | Needs a hosted world with ResoniteLink enabled. |
| Overte | partial | Collider model spawned and read back on a headless domain. Overte has no splat renderer; the splat itself is not shown there. Rendering in Interface not eye-checked. |
| Plex clip to world | untested | Needs a Plex token. |

## Interface and polish

| Area | Status | Detail |
|---|---|---|
| Translations | missing | English only; no translation system yet (Craft rule 16). |
| Screen reader names on the viewport | partial | The viewport reports a role and label since 2026-12-07; panels use egui's built-in widget names. Not checked with a screen reader. |
| Real app screenshots | done | `docs/images/app-dark.png`, `app-light.png` (`gaussiancraft --screenshot`). |
| LLM chat | partial | Dock (Ctrl+J) and Settings > LLM since 2026-12-22, from the shared craft-biz-ui. Replies are not streamed and show as plain text. No skills over MCP, transcripts only on Windows. |

## Meshes for making real objects (added 2026-12-08)

Found while planning object reversing in ReverseCraft ("reverse this figurine", "reverse this
broken table leg": photos to a mesh to a 3D printer or a CNC machine). Background:
mcp-central-docs `projects/REVERSECRAFT_BUILD_PLAN_2026-12-08.md`, sections 9 and 11.6. Checked
by reading the README and searching the source on the date above, not by running each command.
To be filled later; no particular model is needed for this work.

| Area | Status | Detail |
|---|---|---|
| Surface mesh from a trained splat | partial | `mesh` supports `mode="box"` (bounding box collider) and `mode="surface"` (watertight voxel-hull surface mesh from splats above `min_opacity`, 8 to 128 resolution, with `keep_largest=true` and optional `smooth_iters` volume-preserving Taubin smoothing). No Poisson reconstruction yet. |
| Printable output (STL, 3MF) | done | `mesh` writes binary `.glb`, binary `.stl` and `.3mf` packages (with optional `scale` factor). |
| Watertight check and repair | partial | `mesh` runs an oriented 2-manifold half-edge check and reports `watertight`, `boundary_edges`, `non_manifold_edges` and `signed_volume`. The surface mesh is closed by construction (cubes that touch along an edge only are joined). No repair of other meshes. |
| Real-world scale | partial | `edit` step `scale_to_size` scales a scene uniformly so a chosen axis (or longest axis) matches a typed real-world dimension (e.g. millimetres), and `center` aligns to origin or ground `Y = 0`. No automatic ruler/marker detection in photos yet. |
| Measured versus generated meshes | missing | `trellis` makes a textured GLB from one photo, so the sides the photo did not show are invented by the model. Good for a look-alike, wrong for a part that has to fit. Nothing in the output or its metadata says which kind a mesh is. |
| World Labs collider mesh | partial | `fetch` downloads Marble's collider. It is coarse, made for collision, and comes from a generated scene, not an object scan. Not a route to a printable part. |
| Profile of a turned part | missing | No way to get the outline curve of a rotational object (a table leg, a knob) from a silhouette photo as DXF or SVG. Possibly out of scope for GaussianCraft; listed so the decision is made on purpose. |
