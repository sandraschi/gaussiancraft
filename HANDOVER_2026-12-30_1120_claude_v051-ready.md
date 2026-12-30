# Handover - GaussianCraft 0.5.1 is ready, Sandra decides about publishing

- **Written:** 2026-12-30 11:20, by Claude
- Replaces the "Next step" of `HANDOVER_2026-12-30_0326_claude_v050-published.md` only where it is about releases.

## State

- 0.5.1 is built and tested on Windows. Not pushed, not tagged, not published. The packages were built from `3803792`;
  the tag `v0.5.1` belongs on that commit. They are in `D:\Dev\_relbuild\src\gaussiancraft\dist`. Checks: `BUILD_LOG.md`.
- Reason: the published 0.5.0 does not start on a Windows without the Visual C++ runtime (BUG-141).

## Still open: a console window from the chat

The chat and the LLM settings still open a black console window for a moment. Measured with 0.5.0 and 0.5.1:
`llm status` started without a console opens one for `curl.exe`. The cause is in the shared crate `craft-ai-core`
(repo `aicraft`): `chat.rs:627`, `keys.rs` `curl()` and `providers.rs` `gpu_vram()` start `curl` and `nvidia-smi`
without `CREATE_NO_WINDOW`. This app takes the crate from GitHub by revision, directly and through `craft-biz-ui`, so the
fix needs a pushed commit in `aicraft`, then one in `craft-biz`, then new revisions here. It is named in the release
notes and in `docs/gaps.md`.

## Next step, only after Sandra's go

1. Push `master`, tag `v0.5.1` on `3803792`, create a hidden draft with the files from `dist`.
2. Linux package: `scripts/package-linux.sh` in WSL. Not built: drive C: was full (see below). 0.5.0 had one.
3. Download and compare all files, wait for the GitHub run, then make it public.
4. `docs/STORYTOLD_BETA_TODO.md` still names 0.5.0; change it after publishing.

## Not checked

- Linux and macOS with this version. The `.mcpb` in Claude Desktop (its program answers and lists 29 tools).
- Blender, Unity and XRCraft themselves. The hidden console was measured with a stand-in for splat-transform; the
  other three use the same call.

## Watch out

- Drive C: of Goliath had 0 bytes free at about 11:07 and 21 GB shortly after. What filled it is not known. The disk of
  WSL is on C:, so look at the free space before a Linux build.
- The sandbox test can be used again: `D:\Dev\_relbuild\gc-sandbox` (`test.wsb`, `in\test.ps1`, results in `out`).
