# Handover - GaussianCraft: the picture tests on GitHub

- **Written:** 2026-12-31 17:21, updated 17:45, by Claude (session 833d6fe0)
- Replaces `HANDOVER_2026-12-30_1955_claude_v052-ready.md`: 0.5.2 is published, see `BUILD_LOG.md`.

## State

- Sandra asked for the `splat-view` crash in GitHub's Linux check to be found and fixed ("Yes, fix it"). Both are done and
  committed locally, NOT pushed: all pictures share one graphics device (`SharedGpu` in `crates/splat-view/src/lib.rs`).
- Cause of the crash, the proof and two traps while reproducing it: `BUILD_LOG.md`, first entry.
- The same change is meant to shorten the Windows check, which was cut off twice at 60 minutes.

## Next step, only after Sandra's go

1. Push `master`. Then compare the Windows time of the `splat-view` tests on GitHub with 41 minutes.

## For Sandra to decide

- Windows PCs without Vulkan use DirectX 12 and Microsoft's old shader compiler. On this PC that way fails completely
  ("The parameter is incorrect"), with the newer compiler (`dxcompiler.dll`) it works in seconds. Shipping it makes the
  download larger and needs a release. Details: `BUILD_LOG.md`, probe: `D:\Dev\_relbuild\svprobe`.

## Not checked

- The time on GitHub's Windows machine after the change. Other PCs with DirectX 12 only.
- Whether the released programs can crash the same way. The call that crashed is made by debug builds; not tried.
