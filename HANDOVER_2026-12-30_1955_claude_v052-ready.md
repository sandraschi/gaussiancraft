# Handover - GaussianCraft 0.5.2 is ready, Sandra decides about publishing

- **Written:** 2026-12-30 19:55, by Claude
- Replaces the "Next step" of `HANDOVER_2026-12-30_1920_claude_v051-published.md`.

## State

- Sandra's go: "Fix and push" (chat, 2026-12-30), for the fix in aicraft and craft-biz. Both are pushed: aicraft `02c58fa`,
  craft-biz `26017bf`. Each push also carried one older local commit of another session (the script contract hook).
- 0.5.2 is built and tested, committed here, NOT pushed, tagged or published. The tag `v0.5.2` belongs on `860f3e6`.
- All seven files with checksums: `D:\Dev\_relbuild\gc052-pub`. Checks: `BUILD_LOG.md`.

## Next step, only after Sandra's go

1. Push `master`, wait for the GitHub run (35 to 50 minutes on Windows).
2. Tag `v0.5.2` on `860f3e6`, hidden draft with the seven files. Notes: `CHANGELOG_LATEST.md` down to the first `---`, plus
   the Linux paragraph as in the 0.5.1 release.
3. Download and compare, make it public, then update `docs/STORYTOLD_BETA_TODO.md` and `BUILD_LOG.md`.

## Open

- Other window apps with the shared chat need the new craft-biz revision and a release to get the fix.
- The GitHub run of craft-biz has failed since 2026-12-27 (`confine.rs`: a lint of Rust 1.101 and a test with a short temp
  path). Older than this change; proposed as a task of its own.

## Not checked

- The window on a Linux or macOS desktop. The `.mcpb` in Claude Desktop. `nvidia-smi` in the sandbox (not there).
