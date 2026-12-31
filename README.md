# GaussianCraft

Formerly SplatCraft.

**View and edit Gaussian splats on your own PC.** Open PLY, SPZ and SPLAT files, look around, crop, clean up, merge, convert, and save pictures, also with a transparent background.

Making a *new* splat from photos, video or text is not built in: GaussianCraft plans and runs separate programs for it (FFmpeg, COLMAP, Brush, ml-sharp, TRELLIS.2, which you install yourself) or sends the job to World Labs, a paid online service. No full training run has been completed with it yet.

**[Download for Windows](https://github.com/sandraschi/gaussiancraft/releases/latest)** (free, open source, no account; the `setup.exe` needs no admin rights)

![GaussianCraft window with the sample scene: a striped lighthouse on a green island, made of splats](docs/images/sample.png)

*The sample scene. It is drawn by GaussianCraft's own code and opens with one click from the welcome screen.*

![GaussianCraft window with a photorealistic potted plant made of 113,648 splats, tools on the left, inspector on the right](docs/images/app-dark.png)

*Houseplant capture by Marcel Padilla (CC-BY-4.0), opened in gaussiancraft.*

![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)
![Rust 1.90+](https://img.shields.io/badge/rust-1.90%2B-orange?logo=rust)
![MCP stdio](https://img.shields.io/badge/MCP-stdio-purple)
![ArtCraft harness](https://img.shields.io/badge/ArtCraft-harness-green)

> **User Guide & Owner's Manual**: Start with the task-oriented [**User Guide**](docs/guide/index.md), or download the offline [**EPUB 3 e-book**](https://github.com/sandraschi/splatcraft/releases/download/v0.4.0/splatcraft-manual-v0.4.0.epub) (Apple Books, Kindle, Kobo, Calibre) or [**Print-Ready A5 PDF**](https://github.com/sandraschi/splatcraft/releases/download/v0.4.0/splatcraft-manual-v0.4.0.pdf) ([source files](docs/booklet/)).

Pure-Rust toolkit for Gaussian splats, built on the ArtCraft 3-tier pattern.

## Install

Tell Claude, Cursor, Antigravity, or OpenCode: **Install GaussianCraft from github sandraschi.**

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\install-craft.ps1
```

Installs the Windows app and the CLI (Start Menu shortcut, CLI on the user PATH). `-RegisterClients -ReadRoot <folder> -WriteRoot <folder>` also registers the MCP exe with the IDEs that are installed; an agent can use only those two folders. `-Clients cursor,claude-desktop` limits that list. `-Mcpb` installs the Claude Desktop extension bundle.

More paths: [INSTALL.md](INSTALL.md).

Other ways, all detailed in [INSTALL.md](INSTALL.md): prebuilt zip, MCPB bundle for Claude
Desktop, build from source, manual MCP config. mcpb is not Python-only; its manifest supports
`binary` servers and GaussianCraft's bundle wraps the Rust `gaussiancraft-cli.exe` (validated and
packed, not yet install-tested in Claude Desktop). Training additionally needs ffmpeg, COLMAP
and Brush, which are not bundled.

**Status: beta, used and tested on Windows.** The tests also run on Linux. A published 113,648-splat capture has been rendered to PNG. A first local training run is still pending. What works today, and
nothing else is claimed:

- Read and write binary PLY (3DGS layout, SH degree 0 to 3).
- Read SPZ v2, v3 and v4, write SPZ v3 (default) or v4 (zstd, via spz_version 4). SH degree 4 returns a clear unsupported error.
- Read and write compressed PLY (`.compressed.ply`, about a quarter of the size, lossy).
- Read and write `.splat` (the 32-byte web format, degree 0) with our own code.
- `inspect`: count, bounding box, SH degree, opacity and scale stats, non-finite count.
- `convert`: between PLY, SPZ and SPLAT, atomic write, no overwrite unless asked. It warns when the
  target format loses something, and refuses positions that SPZ cannot hold. `.sog`, `.ksplat` and
  splat `.glb` need the separate program splat-transform. Nothing is ever downloaded for that
  without a clear yes: a question in the window, `--allow-download` on the command line.
- `engine_status`: honest up/down for brush, ns-train, colmap, ffmpeg, splat-transform, bunx.
  Looks at env overrides, PATH and the tools dir; nothing is executed or version-checked.
- `edit`: ordered step pipeline: `crop` (box, optional invert), `prune` (min opacity, max scale,
  non-finite, lone floaters), `opacity`, `color` (exposure, brightness, contrast, saturation, hue),
  `transform` (translate, uniform scale, axis-angle rotation; view-dependent colour turns too), `reduce_sh`.
  A misspelt key and a step that leaves nothing are errors.
  Edits run in RDF.
- `merge`: 2 to 64 files, mixed PLY/SPZ, frames unified, SH reduced to the lowest degree.
- `render`: headless GPU PNG still, or a numbered sequence (`--frames` for a turntable,
  `--keyframes` for a camera path) (wgpu-3dgs-viewer, auto-framed orbit camera, black or
  transparent background). Reports `unsupported` when no GPU adapter exists. On 2026-11-14 this drew
  Marcel Padilla's houseplant capture (CC-BY-4.0, 113,648 splats) to
  `docs/screenshots/plant-front.png`. That file is a published capture rendered here, not a
  scan trained on this machine.

  The live window with the same capture, dark and light skin (taken with
  `gaussiancraft --open plant.ply --screenshot out.png --skin dark|light --view 18,-8`):
  [`docs/images/app-dark.png`](docs/images/app-dark.png),
  [`docs/images/app-light.png`](docs/images/app-light.png).
- `stage`: things placed in a world, kept beside the splat file, which never changes: pictures, videos, a built-in
  figure or your .glb models, portals to other splats, positional sounds, notes; sky, weather and light; saved
  views, a tour of them with texts read aloud, and that tour as an MP4 film. In the window you can also walk (with
  the world's collider, if it has one) and measure. Videos, sounds and films need FFmpeg, reading aloud needs
  eSpeak NG. Not there: sound in the window on Linux, VR headsets, positional sound in films.
  See [docs/help/stage.md](docs/help/stage.md).
- `worlds`: World Labs Marble client (absorbs worldlabs-mcp): `ledger`, `credits`, `generate`,
  `status` (optional wait), `fetch` (SPZ splats, collider mesh, pano, thumbnail), `list`.
  Request shapes follow the working Python bridge. Tested against a scripted fake transport
  only: no live call has been made yet, and the file upload path (prepare_upload then PUT) is
  untested against the real service.
- `train`: video, image folder or COLMAP dataset to splat (absorbs splatmaker-mcp). Actions
  `plan` (dry run, shows every stage), `start`, `status`, `log`, `cancel`, `list`. Details below.
- `mesh`: a box collider, or with `--mode surface` a rough closed mesh of small cubes (no smooth
  surface), as GLB, STL or 3MF. For 3D printing set `--scale` (one unit is one millimetre) and turn
  the model, its Y points up. Not tried on a real printer. Marble's downloaded
  collider is a separate fetch asset.
- `recolor`: tints near-grey splats with `pastoral`, `cyberpunk`, or `ova` and writes a
  texturecraft bridge JSON beside the output. Saturated splats are unchanged.
- `recipe`: offline democraft runs `info`, `convert`, `collider`, and `recolor`.
- `trellis`: one object photo to a TRELLIS.2 textured GLB (`plan` is dry, `start` is a detached job). Resolution 512, 1024, or 1536. This is a mesh, not a splat, so the viewport does not open it. The official model install is Linux with a 24GB NVIDIA GPU. `GAUSSIANCRAFT_TRELLIS2` can point at another runner with the same arguments. fal.ai is not used.
- Desktop app: open and save with the system dialogs or drop files on the window, drag to orbit,
  wheel to zoom, double-click to reset. Large files load in the background. It draws through an egui-wgpu paint callback using the same
  `LiveScene` code as the headless `render`. Its pictures were
  checked by eye. Shift+drag pans, W A S D and Q E fly once the viewport is clicked.
- MCP stdio server and CLI over one dispatch bus; egui host with `--smoke`.

Spend guard for `worlds`: `generate` is a dry run unless `confirm_spend` is true. Each
confirmed submit (about 1500 API credits for `marble-1.1`) is appended to
`marble-ledger.jsonl` in the data folder (`GAUSSIANCRAFT_DATA`, default `%LOCALAPPDATA%\gaussiancraft`) only after the POST
succeeds. A cumulative cap (`GAUSSIANCRAFT_MARBLE_CAP`, default 4500) refuses further submits;
a per-call `max_credits` can lower it but never raise it. The key comes from
`WORLDLABS_API_KEY` or, if that is unset, from the Windows Credential Manager (store it with
`gaussiancraft-cli secret set worlds`, which prompts with hidden input). `secret status` shows
whether a key is set and where from, never the value. There is no MCP tool or bus op that can
read or write secrets, and the key is never returned or logged. See docs/SECRETS_STANDARD.md. API credits are separate from the
marble.worldlabs.ai web credits (check platform.worldlabs.ai).

## Training (`train`)

The Rust code plans, launches and supervises; the heavy work is done by external programs:
ffmpeg (frame extraction), COLMAP (structure from motion) and Brush (the trainer, Rust).
Nerfstudio (Python) and splat-transform are only detected, never required.

- Inputs: exactly one of `video`, `images_dir`, `dataset`. Plus `output` (.ply or .spz),
  `name`, `overwrite`, `target_frames` (150), `max_resolution` (1600), `iters` (10000),
  `max_splats` (2000000), `sh_degree` (3), `quality` ("medium").
- Flags are discovered from each tool's `--help` and only seen flags are emitted, so Brush
  builds with `--total-steps` (v0.3.x) and newer ones with `--total-train-iters` both plan.
- `start` spawns a detached supervisor (`gaussiancraft-cli job-run`) that runs the stages with no
  shell, per-stage timeouts, a heartbeat every 5 s and a cancel marker. Jobs survive the
  caller exiting. A job whose heartbeat is stale for 45 s reports `lost`; one still queued
  after 60 s reports `not_started`.
- Layout: `<data>/jobs/<id>/{job.json,log.txt,cancel}`, event log `<data>/jobs.jsonl`, work
  dirs `<data>/work/<name>-<unix>`.
- Status: planning, process control, timeout kill and cancel are tested with real processes.
  No real video-to-splat run has completed yet. Plan against real Brush v0.3.0 and COLMAP
  4.2.1 resolves correctly. Orbit footage of a real object is needed; generated or animated
  clips will most likely fail at the COLMAP sparse-model check. Brush wants VRAM headroom.

Where the tools are found (first hit wins): env override `GAUSSIANCRAFT_BRUSH`, `_NS_TRAIN`,
`_COLMAP`, `_FFMPEG`, `_FFPROBE`, `_SPLAT_TRANSFORM`, `_BUNX` (a set but wrong override means
"not found", no fallback), then PATH, then the tools dir `GAUSSIANCRAFT_TOOLS` (default
`tools` beside the program; `<tool>/bin` then `<tool>`), which can also be set in Settings.
`GAUSSIANCRAFT_CLI` overrides the supervisor binary.

`mesh` writes a box or surface mesh from the positions in a splat file. `recolor`
tints near-grey splats with `pastoral`, `cyberpunk`, or `ova` and writes a texturecraft
bridge JSON beside the output. `recipe info|convert|collider|recolor` are the offline
democraft runs. See the plan below.

## Use

```
just ci                                   # fmt, clippy, tests
cargo run -p gaussiancraft-mcp -- inspect --path scene.ply
cargo run -p gaussiancraft-mcp -- convert --input scene.ply --output scene.spz
cargo run -p gaussiancraft-mcp -- engines
cargo run -p gaussiancraft-mcp -- edit --input a.ply --output b.spz --steps "@steps.json"
cargo run -p gaussiancraft-mcp -- merge --inputs a.ply b.spz --output m.ply
cargo run -p gaussiancraft-mcp -- render --input a.ply --output a.png --yaw-deg 30
cargo run -p gaussiancraft-mcp -- worlds --args "@dry.json"   # {"action":"generate","prompt":"...","...":"..."} is a dry run
cargo run -p gaussiancraft-mcp -- mesh --input a.ply --output a.glb
cargo run -p gaussiancraft-mcp -- mesh --input a.ply --output a.stl --mode surface --resolution 64 --scale 10
cargo run -p gaussiancraft-mcp -- render --input a.ply --output turn --frames 36
cargo run -p gaussiancraft-mcp -- recolor --input a.ply --output tinted.ply --recipe pastoral
cargo run -p gaussiancraft-mcp -- recipe collider --out ./out
cargo run -p gaussiancraft-mcp -- train --args "@plan.json"   # {"action":"plan","video":"clip.mp4","output":"out.ply"}
cargo run -p gaussiancraft-mcp -- trellis --args "@photo.json" # {"action":"plan","image":"object.png","resolution":512}
cargo run -p gaussiancraft-mcp -- synth --scene lighthouse --path sample.spz
cargo run -p gaussiancraft-mcp -- render --input sample.spz --output a.png --pitch-deg -18 --transparent
cargo run -p gaussiancraft-mcp -- mcp --automation-read-root in --automation-write-root out  # MCP stdio server
cargo run -p gaussiancraft --bin gaussiancraft  # desktop host
```

`--steps` and `--args` take inline JSON or `@file.json` (use the file form in PowerShell,
which strips inner double quotes).

MCP tools: `splat_inspect`, `splat_convert`, `splat_edit`, `splat_merge`, `splat_render`,
`splat_worlds`, `splat_train`, `splat_engine_status`, `splat_mesh`, `splat_recolor`,
`splat_recipe`, `splat_trellis`, `splat_synth`, `splat_stage` and 16 more.
The server does not start without its two folders. An agent reads only inside them and writes only
inside the write folder, also when a link points elsewhere. `GAUSSIANCRAFT_ROOT` confines the command
line in the same way.

## Your data

Settings, jobs, fetched worlds and the spend ledger are kept in `%LOCALAPPDATA%\gaussiancraft`
(Linux `~/.local/share/gaussiancraft`, macOS `~/Library/Application Support/gaussiancraft`).
Up to 0.4.0 it was a `data` folder beside the program or the current folder. When GaussianCraft finds
such a folder and the new place is empty, it goes on using the old one; nothing is moved or deleted.
Uninstalling leaves your data in place.

If you used SplatCraft, its data folder goes on being used, stored keys are found, `SPLATCRAFT_*` variables still
work, and your colour scheme is copied over. The new program is installed beside the old one; see
[INSTALL.md](INSTALL.md#if-you-used-splatcraft).

## Plan (one row is about an hour of agent work)

| Day | Scope |
|---|---|
| 1 | Workspace, PLY and SPZ codecs, inspect, convert, engine probe, gates (done) |
| 2 | Edit ops (crop, transform, merge, prune), headless render (done); live egui viewport (done, needs a look by eye) |
| 3 | Marble client (absorbs worldlabs-mcp), spend ledger (done, offline-tested; first live read-only check pending) |
| 4 | Brush trainer adapter, ffmpeg and COLMAP prep, job ledger (done, tested with real processes); first real video-to-splat run pending a proper orbit clip |
| 5 | Collision mesh, texturecraft bridge, recolor recipes, democraft recipes (done) |

## License

MIT OR Apache-2.0.
