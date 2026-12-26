# Storytold Beta Readiness TODO - SplatCraft

**Target:** https://getartcraft.com/beta (four fields: app name, email, repo, description)
**First audited:** 2026-11-21 (11.5k LOC, 128 tests). **State below:** 2026-12-26, version 0.5.0.
**Reference:** `mcp-central-docs/integrations/storytold-artcraft/BETA_CANDIDATES.md`

**Status 2026-12-26** (version 0.5.0, committed locally, not pushed and not released):

- **Closed:**
  - the programs report the version of the release; the release script checks it;
  - nothing is downloaded without a clear yes;
  - welcome screen on the 3-3-1 pattern with a sample scene of our own, one click away;
  - real open and save dialogs, drag and drop, menu entries that do what they say;
  - loading and long calls do not block the window;
  - your data is in the usual per-user folder, not where the program was started;
  - an agent cannot leave its two folders through links or special names;
  - our own `.splat` reader and writer, pictures with a transparent background, an app icon.
- **Still open:**
  - the name (see "The name" below), push, release and Submit (Sandra);
  - a first full local training run;
  - a PC without the development tools, a screen reader check, the window on Linux and macOS;
  - packages for macOS; the Linux package is built by hand with `scripts/package-linux.sh`.

---

## The request (ready to paste once the name is decided and 0.5.0 is released)

**App name:** SplatCraft

**Email:** (Sandra fills this in)

**Repo:** https://github.com/sandraschi/splatcraft

**Description:**

> SplatCraft is a desktop app in pure Rust for viewing, editing and converting Gaussian splats, the 3D scenes made of soft coloured dots that come out of photo and video captures. It reads and writes PLY, SPZ (versions 2 to 4) and SPLAT files with its own code. You can turn a scene in the window, crop it, remove stray dots, move, scale and merge it, build a simple collision mesh, and save pictures, also with a transparent background for compositing. A sample scene opens with one click from the welcome screen. Making a new splat from video, photos or text is not built in: SplatCraft plans and supervises separate programs that you install yourself (FFmpeg, COLMAP, Brush), or sends the job to World Labs, a paid service, behind a spending limit and a confirmation. No full training run has been completed with it yet. The window, the command line and the MCP server share the same functions, and an agent only gets the two folders you name. Nothing is downloaded without asking. MIT OR Apache-2.0, more than 200 automated tests. Beta: used and tested on Windows; the tests also run on Linux, but the window has not been tried on a Linux or macOS desktop yet.

## The name

Another project already uses this name: `fabianfreund/SplatCraft` on GitHub (created 2026-11-18, 23 stars on
2026-12-26), also a desktop studio for Gaussian splats. Nothing has been renamed here; that is the owner's decision.

Candidates without a hit on 2026-12-26 (GitHub repository search, crates.io, general web search):

- **StippleCraft**: stippling is drawing with dots.
- **DabCraft**: a dab is one soft touch of paint; short.
- **SpeckCraft**
- **DaubCraft**
- **PointilleCraft**: exact, but hard to spell.

This was no trademark check. Already used by others: GaussCraft, SplatSmith, BlobCraft, FuzzCraft.

A rename would touch:

- **Crates and programs:** `splatcraft-core`, `splatcraft-mcp`, `splatcraft-app`, the programs `splatcraft` and
  `splatcraft-cli` (75 files under `crates/` contain the name). The `splat-*` crates can keep their names.
- **Things people already have, which need a move or a fallback:** the data folder (`datadir.rs`), the service
  name of stored API keys (`secrets.rs`), saved settings of the shared UI crate (skin, chat, language model), the
  `SPLATCRAFT_*` environment variables, `Assets/SplatCraft` in Unity projects (`export_unity.rs`), the window's
  saved state.
- **Packaging:** `packaging/env.sh` (app id `io.github.sandraschi.splatcraft`), `scripts/craft.config.psd1`,
  `scripts/release.ps1`, `scripts/package-linux.sh`, `mcpb/manifest.json`, the installer's folder, Start menu entry
  and uninstall key (an old installation would stay beside the new one).
- **Agents:** the MCP server name in every client configuration. The tool names (`splat_*`) can stay.
- **Documents:** README, HELP, INSTALL, AGENTS, ATTRIBUTION, CHANGELOG, `docs/` (18 files), the pictures, and the
  0.4.0 owner's manual, which exists only as a release file.
- **GitHub:** the repository name (GitHub redirects the old address until someone else uses it), fixed download
  links, the About text.
- **Other repositories that name it:** craft-biz (`craft-biz-ui/src/skins.rs`), craft-showcase (catalog files),
  democraft-mcp, devcraft, makercraft, xrcraft, travelcraft, wikicraft, mcp-central-docs.

A rename is cheapest before 0.5.0 is published.

## Decisions only Sandra can make

- Keep the name or rename, before the release.
- Push, tag and release 0.5.0; whether the 0.4.0 release, whose programs report 0.3.0, gets a note.
- Whether to add a release workflow for macOS and Linux packages.
- Email and Submit.

---
## Already In Place
- [x] `LICENSE-MIT`, `LICENSE-APACHE`, `AGENTS.md`
- [x] Zero external `../sibling` path dependencies (fresh-clone safe)
- [x] 128 unit/integration tests + sample render (`plant-front.png`)

---

## P0 - Hard Submission Blockers (Must Complete Before Beta Form)

- [x] **Legal & governance files** (93f8ea1, 2026-12-06)
  - [x] Add `NOTICE` (explicit non-affiliation disclaimer).
  - [x] Add `ATTRIBUTION.md` (all Rust crate and sample-splat/asset licenses).
  - [x] Verify every dependency in `Cargo.lock` matches Storytold `standards/licences.md` SPDX allowlist (`deny.toml`, cargo-deny in `cargo xtask ci`).
- [x] **Add `xtask` (`cargo xtask ci`)** (vendored template; fmt, clippy, test, assets, layers, wasm, deny): `fmt --check`, `clippy --all-targets -- -D warnings` (with `#![forbid(unsafe_code)]`, `unwrap_used`, `expect_used`, `panic`), `cargo test`, crate layering check, and license allowlist check.
- [x] **CI workflow** `.github/workflows/ci.yml`: matrix on `ubuntu-latest`, `macos-latest`, `windows-latest`, runs `cargo xtask ci`.
- [ ] **Release workflow** not added (2026-12-26: `scripts/package-linux.sh` builds the Linux package by hand): releases are built and uploaded locally by `scripts/release.ps1` (exes, NSIS setup, `.mcpb`, `SHA256SUMS.txt`). A second release path in Actions would conflict with it; the owner decides whether to add one (Windows-only today, no macOS or Linux binaries).
- [x] **Add `packaging/env.sh`** (app ID, display name, binary names).

## P1 - Documentation, Naming & Feature Honesty

- [x] **Add `docs/feature-names.md`** (2026-12-07: recipe `ghibli` to `pastoral`, starship skin labels in craft-biz-ui; naming gate test).
- [x] **Add `docs/target-app-parity.md` and `docs/gaps.md`** (2026-12-07).
- [x] **Sync `AGENTS.md`** with `storytold/craft-contrib/standards/app-agents.md` (main, 2026-12-07). Following its rules also brought: `splatcraft-cli mcp` requires `--automation-read-root` and `--automation-write-root` (rule 18), and helpers start without PowerShell (rule 20, standards/processes.md).

## P2 - Polish, Accessibility & Evidence

- [x] (2026-12-07, `docs/images/app-dark.png`, `app-light.png`) **Real desktop UI screenshots (dark + light modes)** in `docs/images/` linked from `README.md` (full app window showing viewport + scene controls, not only standalone render).
- [ ] **Accessibility check (RFC-0014)**: keyboard camera (done 2026-12-07: arrows, +/-, Home, focus frame), numeric entry for transform and crop (done), high-contrast light skins (done, tested in craft-biz-ui), viewport role and name (done). Open: a window-by-window keyboard pass and a screen reader check.
- [ ] **Clean fresh-clone build**: verify `cargo xtask ci` and `--smoke` on a fresh checkout with zero warnings.
- [ ] **Submit** 4-field form at https://getartcraft.com/beta (App name, Email, Repo URL, Description).
