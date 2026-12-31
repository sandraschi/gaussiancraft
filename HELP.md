# GaussianCraft Help & Operator Guide

Pure-Rust Gaussian splat toolkit (`PLY`, `SPZ v2/v3/v4`, `SPLAT`), edit pipeline, headless & live `wgpu` 3DGS renderer, World Labs Marble client with hard spend cap, detached video-to-splat training supervisor (`ffmpeg` -> `COLMAP` -> `Brush`), and TRELLIS.2 sidecar planner.

## Help topics

The same topics open inside the app with F1 or Help > Help Topics.

- [Getting started](docs/help/getting-started.md)
- [Two ways to make splats](docs/help/two-ways.md)
- [DIY pipeline](docs/help/diy-pipeline.md)
- [World Labs credits and costs](docs/help/worldlabs.md)
- [Editing](docs/help/editing.md)
- [Formats](docs/help/formats.md)
- [Exports and VR hand-offs](docs/help/exports.md)
- [Stage: put things into a world](docs/help/stage.md)
- [Work Board](docs/help/board.md)
- [LLM and chat](docs/help/llm.md)
- [Troubleshooting](docs/help/troubleshooting.md)
- [Keyboard shortcuts](docs/help/shortcuts.md)

## 1. Get Started

1. **Check External Tools**: Run `gaussiancraft-cli engines` (or `cargo run -p gaussiancraft-mcp -- engines`) to check presence of `brush`, `colmap`, `ffmpeg`, `ns-train`, `splat-transform`, and `bunx` (set `GAUSSIANCRAFT_TOOLS` if tools live outside `PATH`).
2. **Inspect & Convert a Splat**:
   ```powershell
   gaussiancraft-cli inspect --path scene.ply
   gaussiancraft-cli convert --input scene.ply --output scene.spz
   ```
3. **Edit & Render**:
   ```powershell
   gaussiancraft-cli edit --input a.ply --output b.spz --steps "@steps.json"
   gaussiancraft-cli render --input a.ply --output a.png --yaw-deg 30
   ```
4. **Open the Live 3D Viewport**: Run `gaussiancraft` (`cargo run -p gaussiancraft --bin gaussiancraft`), press **Open...** or drop a `.ply`, `.spz` or `.splat` file on the window, drag to orbit, scroll to zoom, double-click to reset.
5. **Plan a Training Run (Dry Run First)**:
   ```powershell
   gaussiancraft-cli train --args "@plan.json"   # {"action":"plan","video":"clip.mp4","output":"out.ply"}
   ```

## 2. Safety & Spend Guards

- **World Labs Marble Spend Cap**: `worlds` `generate` is a dry run unless `confirm_spend: true`. Confirmed submits are logged to `marble-ledger.jsonl` and capped by `GAUSSIANCRAFT_MARBLE_CAP` (default `4500` credits).
- **Secret Isolation (`craft-secrets`)**: API keys come from `WORLDLABS_API_KEY` or Windows Credential Manager (`gaussiancraft-cli secret set worlds`). No MCP tool can read or write secrets.
- **Turning a splat**: view-dependent colour (SH degree 1 to 3) turns along with the scene.
- **Path Confinement**: Set `GAUSSIANCRAFT_ROOT` to restrict all file reads/writes beneath one directory. An agent (MCP) always gets one folder to read and one to write, and links out of them are refused.
- **No Silent Download**: `.sog`, `.ksplat` and splat `.glb` need the separate program splat-transform. It is downloaded only after your yes in the window or with `--allow-download`.
- **No Overwrite by Default**: `convert` writes atomically and refuses to overwrite unless explicitly requested.

## 3. Crate Documentation

- Core & Codecs: [gaussiancraft-core](crates/gaussiancraft-core/README.md) | [splat-formats](crates/splat-formats/README.md) | [splat-ops](crates/splat-ops/README.md) | [craft-secrets](crates/craft-secrets/README.md)
- Rendering, Training & Worlds: [splat-view](crates/splat-view/README.md) | [splat-train](crates/splat-train/README.md) | [splat-worlds](crates/splat-worlds/README.md)
- CLI, MCP & Desktop: [gaussiancraft-mcp](crates/gaussiancraft-mcp/README.md) | [gaussiancraft-app](crates/gaussiancraft-app/README.md)

## 4. Functions

- **Formats**: read and write binary PLY (SH degree 0-3), compressed PLY and SPLAT; read SPZ v2, v3 and v4, write v3 (v4 on
  request).
- **Inspect and convert** splats, atomically and without overwriting.
- **Edit**: crop, prune (also lone floaters), opacity, colour, transform, reduce SH degree; **merge** 2-64 files.
- **Render** stills and numbered picture sequences (turntable or camera path) headless, black or transparent
  background, and a live 3D viewport in the window.
- **Train** from video: a planned and supervised ffmpeg, COLMAP and Brush run.
- **Stage**: pictures, videos, figures, portals, sounds and notes in a world; sky and weather; walking; a tour of
  saved views, also as an MP4 film.
- **World Labs Marble**: generate worlds behind a spend cap and a ledger.
- **Studio**: box collider and rough surface mesh (GLB, STL, 3MF), recolor of grey splats, exports and VR hand-offs.
- **Work Board** and **library** of your splats.

## 5. Usage (GUI, CLI & MCP)

### In the window

Run `gaussiancraft`. The welcome screen opens the sample scene or a file of yours (later: Ctrl+O). Drag to orbit, scroll to zoom, double-click
to reset. F1 opens the help topics listed above.

### CLI

```powershell
gaussiancraft-cli inspect --path scene.ply
gaussiancraft-cli convert --input scene.ply --output scene.spz
gaussiancraft-cli engines
```

### MCP

`gaussiancraft-cli mcp` serves tools such as `splat_inspect`, `splat_convert`, `splat_edit`,
`splat_render`, `splat_train` and `splat_worlds`. No MCP tool can read or write secrets.

## 6. Tips & Tricks

- Run `engines` first; it shows which external tools were found without running any.
- Plan a training run before you start it; the plan shows each step.
- Shift+drag moves the view; click the viewport, then W A S D and Q E fly.
- Set `GAUSSIANCRAFT_TOOLS` when brush, colmap and ffmpeg live outside `PATH`.
- SPZ is much smaller than PLY for sharing.

## 7. Planned Extensions

Open items in `docs/TIERED_PLAN.md` (as of 2026-12-31):

- The first real local training run (needs an orbit capture).
- Bundled skills over MCP. The chat dock itself is there (Ctrl+J, see
  [LLM and chat](docs/help/llm.md)).
- Sound in the window on Linux.

## 8. Other Crafts

- **TextureCraft**: recolor writes a bridge file beside the output for TextureCraft to apply.
- **democraft-mcp** calls the offline `recipe` command for demos.
- No other craft exchanges data with GaussianCraft (as of 2026-12-13).
