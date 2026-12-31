# Handover - GaussianCraft: the picture tests on GitHub

- **Written:** 2026-12-31 17:21, by Claude (session 833d6fe0)
- Replaces `HANDOVER_2026-12-30_1955_claude_v052-ready.md`: 0.5.2 is published, see `BUILD_LOG.md`.

## State

- Sandra asked for the `splat-view` crash in GitHub's Linux check to be found and fixed ("Yes, fix it").
- **Done:** all pictures share one graphics device (`SharedGpu` in `crates/splat-view/src/lib.rs`), with two tests. Reason:
  on GitHub's Windows machine every picture compiled the same shaders again; 41 of 60 minutes, two runs cut off.
- **Not done:** the crash on Linux (SIGSEGV, runs 52970275975 and 52811561250). Its cause is unknown. Sharing the device also
  ends the opening and closing of devices at the same time, which is one suspect, but nobody has shown that this is the cause.

## Next step

1. Sandra's yes in the session: download `ubuntu-base-26.04.1-base-amd64.tar.gz` (cdimage.ubuntu.com, 35 MB) and Ubuntu's
   Mesa and gdb packages into one folder in WSL. Run the OLD test program there (`~/splat_view_test` in WSL) until it
   crashes, read the backtrace, then the new one (`~/splat_view_new`) as often.
2. Push only after Sandra's go. Then compare the Windows time on GitHub with 41 minutes.

## For Sandra to decide

- Windows PCs without Vulkan use DirectX 12 and Microsoft's old shader compiler. On this PC that way fails completely
  ("The parameter is incorrect"), with the newer compiler (`dxcompiler.dll`) it works in seconds. Shipping it makes the
  download larger and needs a release. Details and probe: `BUILD_LOG.md`, `D:\Dev\_relbuild\svprobe`.

## Not checked

- The time on GitHub's Windows machine after the change. Other PCs with DirectX 12 only.
