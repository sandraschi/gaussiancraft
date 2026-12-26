# The choice of a new name (record)

Moved here from docs/STORYTOLD_BETA_TODO.md. Sandra decided on GaussianCraft on 2026-12-26.

## The name

Another project already uses this name: `fabianfreund/SplatCraft` on GitHub (created 2026-11-18, 23 stars on
2026-12-26), also a desktop studio for Gaussian splats. Nothing has been renamed here; that is the owner's decision.

Candidates without a hit on 2026-12-26 (GitHub repository search, crates.io, general web search):

- **StippleCraft**: stippling is drawing with dots.
- **DabCraft**: a dab is one soft touch of paint; short.
- **SpeckCraft**
- **DaubCraft**
- **PointilleCraft**: exact, but hard to spell.

This was no trademark check. Already used by others: GaussCraft, SplatSmith, BlobCraft, FuzzCraft.

A rename would touch:

- **Crates and programs:** `splatcraft-core`, `splatcraft-mcp`, `splatcraft-app`, the programs `splatcraft` and
  `splatcraft-cli` (75 files under `crates/` contain the name). The `splat-*` crates can keep their names.
- **Things people already have, which need a move or a fallback:** the data folder (`datadir.rs`), the service
  name of stored API keys (`secrets.rs`), saved settings of the shared UI crate (skin, chat, language model), the
  `SPLATCRAFT_*` environment variables, `Assets/SplatCraft` in Unity projects (`export_unity.rs`), the window's
  saved state.
- **Packaging:** `packaging/env.sh` (app id `io.github.sandraschi.splatcraft`), `scripts/craft.config.psd1`,
  `scripts/release.ps1`, `scripts/package-linux.sh`, `mcpb/manifest.json`, the installer's folder, Start menu entry
  and uninstall key (an old installation would stay beside the new one).
- **Agents:** the MCP server name in every client configuration. The tool names (`splat_*`) can stay.
- **Documents:** README, HELP, INSTALL, AGENTS, ATTRIBUTION, CHANGELOG, `docs/` (18 files), the pictures, and the
  0.4.0 owner's manual, which exists only as a release file.
- **GitHub:** the repository name (GitHub redirects the old address until someone else uses it), fixed download
  links, the About text.
- **Other repositories that name it:** craft-biz (`craft-biz-ui/src/skins.rs`), craft-showcase (catalog files),
  democraft-mcp, devcraft, makercraft, xrcraft, travelcraft, wikicraft, mcp-central-docs.

A rename is cheapest before 0.5.0 is published.
