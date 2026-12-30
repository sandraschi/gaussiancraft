# Handover - GaussianCraft 0.5.0 is published

- **Written:** 2026-12-30 03:26, by Claude
- **Branch:** `master`, tag `v0.5.0` on `90122e7`, both on GitHub.
- **Release:** https://github.com/sandraschi/gaussiancraft/releases/tag/v0.5.0 (seven files, latest)

## What this was about

Sandra asked for the 10 feature commits of 2026-12-28 and 2026-12-29 to be tried in the finished program first, then 0.5.0 to be
published with them. Done.

## What the test of the new features found, all fixed before the release

- Surface meshes were not watertight (9 to 2890 bad edges). Cubes that touch along an edge only are joined now.
- A picture sequence kept every picture in memory: 923 MB for 60 full HD ones, now 407 MB.
- A link under the name of the unfinished file was written through, so a file outside the agent's folder could be overwritten.
- A misspelt key in a camera path was ignored.
- Two buttons of the toolbox were cut off ("Surface mesh", "Add opacity step").
- A compressed PLY was handed to Blender as it is. The command line did not have the new options.
- Help, README and the agent guide still said that rotation with view-dependent colour is refused.

## Checked

- `cargo run -p xtask -- ci`: 277 passed, 0 failed, 11 ignored. GitHub run 52656344836 green on Windows, Linux and macOS.
- The release programs: 58 checks of the new features, 29 MCP tools, agent folders; the window with a build of the same code.
- Compressed PLY against PlayCanvas splat-transform 3.13.1: both readers agree on every splat, for files from either side.
- All release files downloaded again and compared.

## Not checked

- The setup was not installed; the `.mcpb` was not tried in Claude Desktop; no clean PC.
- No real Mac (GitHub's virtual ones only) and no macOS package. No window on Linux.
- No mesh was printed. Blender with a compressed PLY was tested only as far as the choice of the file.
- On a Windows PC without a graphics card, the tests that draw end with "Parent device is lost" (tried with the software
  graphics of Goliath, debug build). The program reports an error there and draws nothing.

## Next step

1. Sandra: email and Submit; the text is in `docs/STORYTOLD_BETA_TODO.md`.
2. Sandra: change `splatcraft-cli.exe` to `gaussiancraft-cli.exe` in Claude Desktop and add the two folder arguments.
3. The Windows run on GitHub takes 36 minutes of the 60 allowed, 25 of them the drawing tests without a graphics card.
   Smaller test pictures would help before more such tests are added.
4. The GitHub branch `mac-probe` was for the macOS diagnosis only. Delete it once Sandra agrees.

## Watch out

Build releases in a clean clone, not here: the scheduled task Craft-Freshness replaces the files in `dist`.
