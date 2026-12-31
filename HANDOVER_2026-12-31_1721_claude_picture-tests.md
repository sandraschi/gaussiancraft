# Handover - GaussianCraft: the picture tests on GitHub

- **Written:** 2026-12-31 17:21, updated 18:08, by Claude (session 833d6fe0)
- Replaces `HANDOVER_2026-12-30_1955_claude_v052-ready.md`: 0.5.2 is published, see `BUILD_LOG.md`.

## State

- Sandra asked for the `splat-view` crash in GitHub's Linux check to be found and fixed ("Yes, fix it"), then approved the push
  of `d2610a0` and `b58d1c9` ("Yes, push"). Both are on GitHub: all pictures share one graphics device.
- Run 53002902113 on `b58d1c9`: macOS passed. Linux crashed again, now in the app's tests, which use egui's test tool.
  Same fault in the Vulkan loader. Fixed in `.github/workflows/ci.yml`: the Linux check loads only the software driver.
  That commit is local, NOT pushed.
- Cause, proof and two traps while reproducing it: `BUILD_LOG.md`, first entry.

## Next step, only after Sandra's go

1. Wait until the Windows job of 53002902113 has finished: a push cancels it. Compare its time with 60 minutes.
2. Push the `ci.yml` commit. When Linux has passed, delete `/srv/ubuntu2604-test` and `/srv/ubuntu2604-download` in WSL.

## For Sandra to decide

- Windows PCs without Vulkan use DirectX 12 and Microsoft's old shader compiler. On this PC that way fails completely
  ("The parameter is incorrect"), with the newer compiler (`dxcompiler.dll`) it works in seconds. Shipping it makes the
  download larger and needs a release. Details: `BUILD_LOG.md`, probe: `D:\Dev\_relbuild\svprobe`.

## Not checked

- The time on GitHub's Windows machine after the change. Other PCs with DirectX 12 only.
- Whether the released programs can crash the same way. The call that crashed is made by debug builds; not tried.
