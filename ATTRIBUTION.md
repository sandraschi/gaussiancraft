# Asset attribution

Every non-code asset in this repository is listed here with its author, source and licence.
`cargo xtask assets` (part of `cargo xtask ci`) fails if an asset file is missing from this
table.

**Policy:** GaussianCraft contains no proprietary vendor iconography, images, templates, themes,
sounds, fonts or other assets. Rust crate licences are checked by `cargo xtask deny` against
`deny.toml` (the Storytold SPDX allowlist).

| Asset | Author | Source | Licence | Notes |
|---|---|---|---|---|
| `docs/screenshots/plant-front.png` | Marcel Padilla (capture); render by GaussianCraft | headless render by GaussianCraft, 2026-11-14, of Marcel Padilla's houseplant capture (`github.com/marcelpadilla/splats`, `plant.splat`) | CC-BY-4.0 (the capture) | evidence image, not shipped in installers. Corrected 2026-12-07: an earlier row said the capture was the owner's own |
| `docs/images/sample.png`, `docs/images/welcome.png` | GaussianCraft contributors | GaussianCraft `--screenshot` of its own window with its own sample scene, 2026-12-26 | MIT OR Apache-2.0 | evidence image, not shipped in installers |
| `docs/images/app-dark.png` | Marcel Padilla (capture); window by GaussianCraft | GaussianCraft `--screenshot` of its own window with Marcel Padilla's houseplant capture (`github.com/marcelpadilla/splats`, `plant.splat`) loaded, 2026-12-26 | CC-BY-4.0 (the capture) | evidence image, not shipped in installers |
| `docs/images/app-light.png` | Marcel Padilla (capture); window by GaussianCraft | as above, light skin | CC-BY-4.0 (the capture) | evidence image, not shipped in installers |
| `docs/brochure/splatcraft-brochure.pdf` | GaussianCraft contributors | compiled with BookCraft from the brochure HTML in the same folder, 2026-11-09 | MIT OR Apache-2.0 | not shipped in installers |
| `crates/gaussiancraft-app/tests/snapshots/chat_dock_light.png` | GaussianCraft contributors | rendered by GaussianCraft's own snapshot test | MIT OR Apache-2.0 | test golden |
| `crates/gaussiancraft-app/tests/snapshots/help_exports_light.png` | GaussianCraft contributors | rendered by GaussianCraft's own snapshot test (egui_kittest, Mesa lavapipe) | MIT OR Apache-2.0 | test golden |
| `crates/gaussiancraft-app/tests/snapshots/settings_appearance_dark.png` | GaussianCraft contributors | rendered by GaussianCraft's own snapshot test | MIT OR Apache-2.0 | test golden |
| `crates/gaussiancraft-app/tests/snapshots/settings_appearance_light.png` | GaussianCraft contributors | rendered by GaussianCraft's own snapshot test | MIT OR Apache-2.0 | test golden |
| `crates/gaussiancraft-app/tests/snapshots/settings_data_light.png` | GaussianCraft contributors | rendered by GaussianCraft's own snapshot test | MIT OR Apache-2.0 | test golden |
| `crates/gaussiancraft-app/tests/snapshots/settings_engines_light.png` | GaussianCraft contributors | rendered by GaussianCraft's own snapshot test | MIT OR Apache-2.0 | test golden |
| `crates/gaussiancraft-app/tests/snapshots/settings_worldlabs_dark.png` | GaussianCraft contributors | rendered by GaussianCraft's own snapshot test | MIT OR Apache-2.0 | test golden |
| `crates/gaussiancraft-app/tests/snapshots/settings_worldlabs_light.png` | GaussianCraft contributors | rendered by GaussianCraft's own snapshot test | MIT OR Apache-2.0 | test golden |
| `assets/icon.png` | GaussianCraft contributors | drawn by `crates/splat-view/examples/make_icon.rs` | MIT OR Apache-2.0 | app icon |
| `assets/icon.ico` | GaussianCraft contributors | drawn by `crates/splat-view/examples/make_icon.rs` | MIT OR Apache-2.0 | app icon |
| `crates/gaussiancraft-app/tests/snapshots/wizard_engines_light.png` | GaussianCraft contributors | rendered by GaussianCraft's own snapshot test | MIT OR Apache-2.0 | test golden |

## Third-party programs GaussianCraft can call (not bundled)

GaussianCraft starts these only when the user has installed them; none is shipped:
ffmpeg, COLMAP, GLOMAP, Brush, Apple ml-sharp, TRELLIS.2, Blender, Unity, Godot, Overte,
Resonite (through XRCraft). Their licences apply to those programs, not to GaussianCraft.

## Release documentation assets

- `docs/booklet/cover_preview.png` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/splatcraft-manual-v0.2.0.designcraft` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/splatcraft-manual-v0.2.0.epub` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/splatcraft-manual-v0.2.0.pdf` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/splatcraft-manual-v0.3.0.designcraft` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/splatcraft-manual-v0.3.0.epub` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/splatcraft-manual-v0.3.0.pdf` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/splatcraft-manual-v0.4.0.designcraft` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/splatcraft-manual-v0.4.0.epub` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/splatcraft-manual-v0.4.0.pdf` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/splatcraft-manual-v0.5.2.designcraft` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/splatcraft-manual-v0.5.2.epub` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/splatcraft-manual-v0.5.2.pdf` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
