# Handover - SplatCraft 0.5.0, beta readiness

- **Written:** 2026-12-26 18:15, by Claude (claude-splatcraft)
- **Branch:** `master`, local only. Nothing pushed, tagged, released or changed on GitHub.
- **Commits:** `1db99a7` to the commit that adds this file, on top of `70fdcae`.

## What this was about

Make SplatCraft ready to submit to the Storytold beta. The work list was the audit of 2026-12-26 in
mcp-central-docs (`projects/craft-beta-readiness-2026-12-26/audit/D_3d_animation_games.md`, points S1 to S12).

## Done

Version 0.5.0: see `CHANGELOG.md` for the changes and `docs/STORYTOLD_BETA_TODO.md` for the form text, the open
items, the name question and what a rename would touch.

Checked on 2026-12-26:

- Windows: `cargo xtask ci`, all 7 steps; 233 tests passed, 11 ignored (Linux-only pictures, a local model, a real
  export).
- Linux (Ubuntu 24.04 in WSL, software graphics): 243 tests passed, 2 ignored, with the reference pictures.
- The programs from the portable zip, with an empty profile and from another folder: smoke, first start, sample
  scene (pictures looked at), transparent picture, MCP with 29 tools, a write outside the folders refused.
- The programs from the Linux package: smoke, sample scene, transparent picture. No window was opened there.

## Files, not in git

- `dist\`: the two programs, setup, portable zip, `.mcpb`, `SHA256SUMS.txt` for 0.5.0.
- `target\linux-pkg\splatcraft-0.5.0-linux-x64.tar.gz` (needs glibc 2.39, so Ubuntu 24.04 or newer). `release.ps1`
  does not know it: upload it by hand and add its checksum
  `13558994979af5b0e9632fb35e5b77ceb0d6d76fe8f3677831852465b33c783a`.
- `target\dist-0.4.0\`: the previous content of `dist`.

## Next step

Sandra decides on the name. Then push `master` and run, in a PowerShell with
`CARGO_TARGET_DIR` set to `target\release-pkg`: `scripts/release.ps1 -Publish`. It builds again, so the checksums change.

## Not done, not checked

- The setup was built but not run, so the installed icon and Start menu entry were not seen. The program file itself has
  no embedded icon; Explorer shows the default one.
- No full training run, no paid World Labs call, no Blender, Unity, Resonite or Overte hand-off.
- A PC without the development tools, a real Linux or macOS desktop, a screen reader.
- Camera paths ("splat to shot") were left out on purpose; the transparent picture was done instead.
- The 0.4.0 owner's manual (PDF, EPUB) does not describe the 0.5.0 window.
- The brochure (`docs/brochure`) and `docs/PRD.md`, `docs/UI_PARITY.md`, `docs/TIERED_PLAN.md` still describe older states.

## Watch out

- Two MCP servers of Sandra's own sessions run from `target\release\splatcraft-cli.exe` and lock it. Do not stop them;
  they are an older build and stay so until those sessions restart.
- `splatcraft-cli mcp` needs its two folders. `install-craft.ps1 -RegisterClients` now asks for them.
- The data folder moved. An old `data` folder is still found and used; see README, "Your data".
