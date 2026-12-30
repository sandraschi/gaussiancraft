# Build log - GaussianCraft (formerly SplatCraft)

What went wrong while building releases, and what was changed. Newest first.
## 0.5.0 - 2026-12-30 (published)

- **Two security notices on the day of the release** (RUSTSEC-2026-0740 zbus, 0741 zvariant, Linux only).
  `cargo update -p zbus -p zvariant`; the exception for the older zbus notice was removed.
- **The Windows run on GitHub took 36 minutes** (14 before). There is no graphics card, so every test that draws is slow.
  It is not stuck; the limit is 60 minutes.
- Windows files from `scripts/release.ps1 -SkipGates` right after `xtask ci`, Linux package from
  `scripts/package-linux.sh` in WSL (Ubuntu 24.04), both from `90122e7` in a clean clone. The setup was not installed.


## 0.5.0 - 2026-12-26

- **The Linux package script stopped** (`target/release/GaussianCraft: No such file`). The rename had written the
  display name where the program name belongs. Fixed; the script was run again to the end.
- **MCP check failed ("parse error").** The release script ran in Windows PowerShell 5.1 on a UTF-8
  console, which sends a byte-order mark before piped text. Any client started that way was refused.
  The server now accepts the mark (test: `a_byte_order_mark_before_the_first_message_is_accepted`).
- **mcpb packing failed without network.** `bunx` asks the registry even for a cached version. The script
  now uses an installed `mcpb` of the pinned version first.
- **A Linux test failed now and then** (`mesh_box_is_in_gltf_frame_for_ply_and_spz`). Tests shared the
  agent folder limit of the process. Each test now has its own.
- **0.4.0 programs answered 0.3.0.** They had been staged without a rebuild. The script now always builds
  and compares `--version` with the workspace.
- **`target\release\splatcraft-cli.exe` locked** by running MCP servers. Set `CARGO_TARGET_DIR` to another
  folder; the script follows it.

Installer checklist (`TAURI_PRODUCTION_PITFALLS.md`): this is a plain NSIS installer without Tauri, WebView or
backend process, so only these points apply: per-user install, no developer path used at run time, user data
outside the install folder and kept on uninstall, missing programs stop the build. All four hold in the script. The
0.5.0 setup was built but not installed.
