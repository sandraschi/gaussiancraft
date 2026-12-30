# Handover - GaussianCraft 0.5.1 is published

- **Written:** 2026-12-30 19:20, by Claude
- Replaces the "Next step" of `HANDOVER_2026-12-30_1120_claude_v051-ready.md`.

## State

- Sandra's go: "Publish 0.5.1" (chat, 2026-12-30).
- Public: https://github.com/sandraschi/gaussiancraft/releases/tag/v0.5.1, seven files, tag on `3803792`.
- GitHub run 52803755516 passed on Windows, Linux and macOS. Files downloaded back and identical.
- The Linux package was built and tested in WSL, without a desktop window. Details: `BUILD_LOG.md`.

## Next step

1. The chat and the LLM settings still open a console window for a moment. Fix in `aicraft` (`chat.rs`, `keys.rs`,
   `providers.rs`: start `curl` and `nvidia-smi` with `CREATE_NO_WINDOW`), then new revisions in `craft-biz` and here,
   then 0.5.2. Needs Sandra's go to push those two repos.
2. Sandra sends the beta form; the text is in `docs/STORYTOLD_BETA_TODO.md`.

## Not checked

- The window on a Linux or macOS desktop. The `.mcpb` in Claude Desktop. Blender, Unity and XRCraft themselves.

## Watch out

- A push to `master` cancels a GitHub run that is still going. The Windows run takes 35 to 50 minutes.
- Drive C: was full for a short time at about 11:07; cause not found.
