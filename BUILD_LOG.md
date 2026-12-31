# Build log - GaussianCraft (formerly SplatCraft)

What went wrong while building releases, and what was changed. Newest first.
## Unreleased - 2026-12-31: the picture tests on GitHub

- **Windows took 41 of 60 minutes for `splat-view`** (28 the day before), and two runs were cut off at the limit. Without
  Vulkan, wgpu compiles shaders with Microsoft's old compiler (FXC). wgpu keeps compiled shaders per device, and
  `open_gpu()` opened a new device for every picture. Now all pictures share one; a lost device is replaced.
  How much time that saves on GitHub is known only after the next run there.
- **DirectX 12 without Vulkan is not good for users either.** Measured here with `WGPU_BACKEND=dx12`: with FXC, no scene can
  be prepared on this PC (RTX 4090 and software renderer: "The parameter is incorrect", 0x80070057; cause not found). With
  `dxcompiler.dll` (DXC) on the PATH both work, in seconds. Not changed: shipping DXC is a decision about the release.
- **Linux: `splat-view` crashed now and then on GitHub** (SIGSEGV, 2 of 5 runs). Cause: a race in the Vulkan loader
  (1.4.341). While one thread lists the graphics cards, the loader takes drivers without a card off a list
  (`vkEnumeratePhysicalDevices`) that another thread reads under a different lock (`loader_get_icd_and_device`, called to
  name an object). It needs several installed drivers and several devices opened at once; each picture opened its own.
  Sharing one device ends that for `splat-view`. Ubuntu 26.04, GitHub's driver packages, four cores: old code 2 of 7 test
  runs and 2 of 3 stress runs crashed, new code 0 of 7 and 0 of 3 (and 0 of 26 in other set-ups).
  Trap: with `VK_ICD_FILENAMES` set to one driver it never crashes. `LP_NATIVE_VECTOR_WIDTH=512` crashes too, but
  inside Mesa's compiler; that is another fault and not what GitHub had.
- **The first run after that change (53002902113) crashed again on Linux**, in the app's tests: egui's test tool also opens a
  device per test. Same place in the loader (backtrace), 1 of 10 runs here with all drivers, 0 of 27 with only the software
  driver. The Linux check now loads only that one (`VK_DRIVER_FILES` in `ci.yml`).
- `a_lost_device_is_replaced` opens devices of its own and is therefore ignored by default; run it alone.

## 0.5.2 - 2026-12-30 (published 2026-12-31)

- **Published** at 02:34 UTC on 2026-12-31, tag `v0.5.2` on `568922e`. The Linux package (built from the tag) and
  `SHA256SUMS.txt` were added later that day; the Windows files were not replaced. All seven files were downloaded again
  and match the list. The Windows files were tested on this PC only: Windows Sandbox did not start that day (0x80070005).
- **Reason:** the chat, the LLM settings and `llm status` opened a console window for `curl` and `nvidia-smi`. Fixed in the
  shared code: aicraft `02c58fa` (`process::quiet_command`, four places, a test keeps it so), craft-biz `26017bf`.
- **First built from** `860f3e6` in clean clones: Windows with `scripts/release.ps1 -SkipGates`, Linux with
  `scripts/package-linux.sh` in WSL. Before that all 7 steps of `xtask ci`: 277 passed, 0 failed, 11 ignored.
- **Windows Sandbox:** all checks of 0.5.1 again, and `llm status` and `llm test` started without a console: 0.5.1 shows a
  window for `curl.exe` (control), 0.5.2 none. `nvidia-smi` is not in the sandbox; it is started by the same function.
- **Linux:** smoke, command line, a rendered picture, MCP. No desktop window opened.
- **craft-biz 0.3.12 came with it** (0.3.11 before). Its new agent connection belongs to the shared window shell, which
  GaussianCraft does not use.

## 0.5.1 - 2026-12-30 (published)

- **Reason:** the 0.5.0 programs needed `VCRUNTIME140.dll` (BUG-141). The C runtime is built in now
  (`.cargo/config.toml`), and `scripts/release.ps1` stops when a program still needs it.
- **Built from** `3803792` in a clean clone with `scripts/release.ps1 -SkipGates`, after `xtask ci`: 7 of 7 steps,
  277 passed, 0 failed, 11 ignored.
- **Clean PC:** Windows Sandbox without the runtime. Setup, start from the start menu, command line, a rendered picture,
  MCP `initialize` and uninstalling work; no console window beside the app. The published 0.5.0 opens no window there
  (0xC0000135).
- **Console windows of helpers:** a stand-in for splat-transform opens one with 0.5.0 and none with 0.5.1. `curl`, started
  by the shared `craft-ai-core` for the chat, still opens one (see `docs/gaps.md`).
- **A test failed in the first gate run** (`the_data_folder_was_really_written_to`; 3 of 23 runs when repeated). Every
  check wrote and deleted the same file. Each has its own name now: 0 of 22.
- **The first release build stopped** (LNK1108): drive C: was full. Built again with `TEMP` on D:.
- **Linux package** from `scripts/package-linux.sh` in WSL (Ubuntu 24.04), same commit, 6 minutes. Unpacked and tested: smoke,
  command line, a rendered picture, MCP. The window was not opened on a Linux desktop.
- **Published** at 19:18 after GitHub passed on Windows, Linux and macOS (run 52803755516, on the documentation commit after
  the tag). All seven files downloaded back and identical.
- **Files** (`dist/`): `gaussiancraft.exe` (29.9 MB), `gaussiancraft-cli.exe` (20.3 MB), `gaussiancraft-0.5.1-setup.exe`
  (13.1 MB), `gaussiancraft-0.5.1-windows-x64-portable.zip`, `gaussiancraft-v0.5.1.mcpb` (7.3 MB), `SHA256SUMS.txt`.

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
