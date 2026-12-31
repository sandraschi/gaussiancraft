# Changelog

## Unreleased

New

- Worlds panel: **Expand idea** turns a few words into a full World Labs prompt, **Refine prompt** improves one you have.
  Both use the local model from Settings > LLM, cost nothing and refuse cloud models. Agents: `splat_prompts` with
  `expand` or `refine`.
- Stage panel: put pictures, videos, people, 3D models, portals to other worlds, sounds and notes into an open scene.
  The splat file does not change. Sky, weather and light can be set too.
- Walk through a scene (G) with floor and walls where there is a collider, measure distances, full screen (F11).
- Save views, play them as a tour (T) with texts read aloud, and save the tour as an MP4 film.
  Videos, sounds and films need FFmpeg, reading aloud needs eSpeak NG. The window plays no sound on Linux yet.
- Agents: `splat_stage`, and `splat_render` with `stage`. Command line: `stage`, `render --stage`.

## 0.5.2 - 2026-12-30

Fixed

- The chat, the LLM settings and `llm status` no longer open a black console window for a moment (Windows).

## 0.5.1 - 2026-12-30

Fixed

- The programs start on a Windows without the Visual C++ runtime. 0.5.0 stopped there with "VCRUNTIME140.dll was not found".
- No black console window opens while splat-transform, XRCraft, or Blender or Unity in the background are at work.
- Two windows started at the same moment no longer report that the data folder cannot be written.

Known: the chat and the LLM settings can still open a console window for a moment (Windows).

## 0.5.0 - 2026-12-30

The app is now called GaussianCraft, formerly SplatCraft. Your data folder, stored keys, settings, `SPLATCRAFT_*`
variables and Unity folders go on working. It is installed beside SplatCraft, which you can uninstall in Windows.
Agents (MCP clients) need the new program name, `gaussiancraft-cli.exe`.

The beta-readiness release: honest errors, no hidden downloads, a window that does what it says.

New

- Welcome screen with a sample scene, one click away: a lighthouse island drawn by GaussianCraft's own code.
- Open and save dialogs, drag and drop, "Open result", closing a scene, pictures from the current view.
- Pictures with a transparent background (`render --transparent`).
- `.splat` files are read and written by our own code.
- App icon.
- Move the view (Shift+drag, right or middle drag) and fly through a scene (click it, then W A S D, Q E).
- Edit steps for colour (exposure, brightness, contrast, saturation, hue), for opacity and for lone floaters.
- Scenes with view-dependent colour can be turned; that colour turns with them.
- Picture sequences, as numbered PNG files: a turntable or a camera path (`render --frames`, `--keyframes`).
- Compressed PLY (`.compressed.ply`) is read and written.
- Meshes as STL and 3MF, and a rough closed surface made of small cubes (`mesh --mode surface`). It is no
  smooth surface, may hold loose parts, and has not been tried on a real printer.

Changed

- Your data is kept in `%LOCALAPPDATA%\gaussiancraft` (and the usual places on Linux and macOS), not in a
  `data` folder where the program was started. An older folder is found and goes on being used.
- Nothing is downloaded without a clear yes. The version of splat-transform is pinned.
- No online checks before you ask for them.
- Loading and long calls no longer freeze the window.
- An agent (MCP) cannot leave its two folders through links, junctions, hard links or special names, and
  cannot raise the World Labs spend cap, change the tools folder or choose the server your Plex token is sent to.

Fixed

- The 0.4.0 programs reported 0.3.0. The release script now rebuilds and compares versions.
- SPZ moved splats that were far from the origin. Precision is now chosen per file; what does not fit is refused.
- Misspelt edit keys were ignored; a crop that left nothing counted as success. Both are errors now.
- Menu entries that only wrote a status text work now or are gone.
- The toolbar was cut off in the default window.
- Negative camera angles work on the command line.
- The MCP server refused the first message of clients started from Windows PowerShell 5.1 (byte-order mark).
- Libraries with known security faults were updated (the small web server and, on Linux, the desktop messaging).
- On macOS, every picture lost two or three splats and drew others twice.
- On macOS, scenes of more than 3840 splats could freeze or stay empty. The processor sorts them there now.

## 0.4.0 - 2026-12-24

Changes since v0.3.0 (commit subjects, newest first):

- feat(llm): five LLM tools over MCP and CLI, keys in the credential store
- feat(app): chat dock and LLM settings (Tier 9)
- feat(core): one tool table for MCP and the chat, plus a bundled skill
- fix(deny): allow the aicraft git source that craft-biz-ui now needs
- fix(scripts): make Get-FileHash resolve under Windows PowerShell 5.1
- fix(mcp): negotiate protocolVersion on initialize instead of hardcoding 2026-07-28
- deps: craft-biz-ui v0.3.6 (shared chat dock)
- deps: craft-biz-ui v0.3.5 (skins in the suite shell)
- deps: craft-biz-ui v0.3.4 (Help Center Markdown renderer)
- docs(help): HELP.md gets the seven Help Center sections

## 0.3.0 - 2026-12-12

Changes since v0.2.0 (commit subjects, newest first):

- fix(deny): ignore RUSTSEC-2026-0344 for the splats dev-dep tree
- docs(spz): v4 read/write instead of v4-rejected
- feat(spz): wire v4 through convert, CLI, MCP and worlds
- feat(spz): native v4 (zstd) codec in splat-formats

Details on SPZ v4 in 0.3.0:

- feat(spz): read and write SPZ v4 (zstd container) with the pure-Rust ruzstd
  crate; v3 stays the default write version (`convert` takes spz_version 3|4,
  CLI `--spz-version`). SH degree 4 and exotic coordinate systems return a
  clear unsupported error instead of misreading. Verified against the
  nianticlabs/spz C++ reference and its sample scenes, plus the `splats`
  0.1.1 crate in both directions.

## 0.2.0 - 2026-12-08

Changes since v0.1.0 (commit subjects, newest first):

- fix(deps): serde_json 1.0.154 -> 1.0.157 for three new advisories
- docs(gaps): list what is missing for meshes of real objects
- feat(app): add Media Sources panel for Plex and Paintings (Tier 8c)
- docs: viewport eye-check done, screenshots attributed, Tier 11 and beta TODO ticked
- docs: real app window, dark and light, with the houseplant capture
- app: --screenshot mode for real-window evidence, keyboard hint in the viewport
- ci: install the wasm32 target that xtask's wasm step needs
- docs: shared Craft agent rules, feature names, gaps and parity
- Craft rules: MCP automation roots, no script host, own feature names
- fix(launch): Windows-only helpers compiled only on Windows and in tests
- storytold: NOTICE, ATTRIBUTION, xtask ci, cargo-deny, CI workflow, packaging
- release: per-user NSIS setup.exe beside the plain exes
- test(onboarding): golden for the welcome wizard (engines step, light skin)
- onboarding: welcome wizard, diagnostics, ONBOARDING.md
- test(help): golden for the help browser (Exports topic, light skin)
- help: lists instead of wide tables (table cells do not wrap)
- help: give topic tables the full width (forced wrap squeezed them)
- test(help): let the markdown table settle before the snapshot
- help: topic browser (F1 opens the topic for what is in front)
- test(app): re-render Settings goldens after the craft-biz-ui bump
- board: splat work board (core op, CLI, MCP, app kanban window)
- media: paintings and plex sources for World Labs generation
- export: resonite and overte via XRCraft, Marble Adventure hub, autostart
- export: unity3d target (files into a Unity project, glTFast, headless verify)
- engines: opt-in version check per tool
- train: fail at the Brush step when Brush trains nothing
- docs: tick the Settings > Data golden
- test(app): Settings > Data snapshot golden with the asset server card
- docs: correct the launcher verification note
- launch: start job-run and serve-run without inheriting the caller's pipes
- serve: local asset server for Resonite/Overte hand-offs (Tier 8a)
- docs: Blender export in plan, parity, INSTALL and AGENTS; Settings key entry in INSTALL; ops list current
- feat(app): Blender button on each Unified Library row
- feat(export): export a splat and its collider to Blender (.blend via background Blender)
- fix(mesh): build the GLB box in glTF's Y-up frame for .ply input too
- test(app): Settings snapshot goldens for the cap editor and the DIY Engines tab
- feat(app): Settings edits the spend cap and tools folder; account check uses worlds account
- fix(core): no silent fallbacks in settings and account check; library uses the shared tools lookup; tests for prompts, sharp, gallery
- feat(worlds,app): add public Marble gallery, credit chip, and live operation polling
- feat(app,docs): add dual-track New Splat wizard, glomap/account UI, and update Tier 7 docs
- ... and 28 more commits (see git log v0.1.0..HEAD)

