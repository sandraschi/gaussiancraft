# Installing GaussianCraft

Windows x64 is the only tested platform. Pick the path that fits; Option A needs no manual steps.

## If you used SplatCraft

GaussianCraft is the new name of SplatCraft (0.4.0 and older). It is installed beside the old program, with its own
folder, Start menu entry and uninstaller. Nothing removes the old one: uninstall it in Windows under Settings > Apps
when you no longer need it. That leaves your data in place.

- **Data:** the folder SplatCraft used goes on being used, where it is. Do not delete it. Help > Diagnostics shows it.
- **Keys:** a World Labs key or Plex token you stored is still found.
- **Variables:** `SPLATCRAFT_*` still works; `GAUSSIANCRAFT_*` wins when both are set.
- **Looks:** the colour scheme and language are copied once. Old chat transcripts stay in `%LOCALAPPDATA%\splatcraft\chat`.
- **Unity:** a scene already in `Assets/SplatCraft` is updated there; new ones go to `Assets/GaussianCraft`.
- **Agents (MCP):** change this yourself. The program is now `gaussiancraft-cli.exe`, so replace the old entry
  in your client's config (Option E). The tool names (`splat_...`) are the same.

## Option A: tell your agent to install it (easiest)

Open any agentic IDE or CLI (Claude Code, Cursor, Antigravity, Zed, VS Code with Copilot agent mode,
Gemini CLI, Codex, OpenCode, Windsurf) and say:

> Install GaussianCraft from github sandraschi.

The agent should read this file and follow the "Agent install steps" section below. It prefers
the prebuilt executables and skips the build.

## Option B: prebuilt executables

1. Open [Releases](https://github.com/sandraschi/gaussiancraft/releases/latest).
2. Download `gaussiancraft.exe` (desktop app), `gaussiancraft-cli.exe` (CLI and MCP server,
   `gaussiancraft-cli.exe mcp` with its two folders) and `SHA256SUMS.txt`, verify the hashes.
3. Put both in one folder of your choice. They are self-contained; nothing to unpack.

Stable download URLs: `https://github.com/sandraschi/gaussiancraft/releases/latest/download/gaussiancraft-cli.exe`
(same pattern for `gaussiancraft.exe` and `SHA256SUMS.txt`).

## Option C: MCPB drag and drop (Claude Desktop)

mcpb is not Python-only: its manifest supports `binary` servers, and GaussianCraft uses that.
The bundle wraps the Rust `gaussiancraft-cli.exe`, no Python or Node is involved at runtime.

1. Download `gaussiancraft-v*.mcpb` from the release page (or build it, see Option D).
2. In Claude Desktop settings, use the install-from-file option for extensions and pick the file (menu names vary by Desktop version).

Status: the bundle passes `mcpb validate` and packs, but installing it in Claude Desktop has
not been tested yet. If Desktop rejects it, use Option E and tell us.

## Option D: build from source

Needs Git, the Rust toolchain (rustup, stable, MSVC build tools) and, for `render` and the
app viewport, a GPU with a current driver.

```
git clone https://github.com/sandraschi/gaussiancraft
cd gaussiancraft
cargo build --release --workspace
```

Binaries land in `target\release\`. To build the release assets and the `.mcpb` yourself:
`pwsh -NoProfile -File scripts\release.ps1` (builds only; it never tags or uploads without
`-Publish`).

## Option E: register the MCP server by hand (any agentic IDE)

Every host launches the same thing: `gaussiancraft-cli.exe mcp` with the two folders the agent may
use (MCP over stdio). Only the config file and its shape differ. In the examples, replace
`C:/path/to/gaussiancraft-cli.exe` with the real absolute path (forward slashes work on Windows
and avoid JSON escaping). `GAUSSIANCRAFT_TOOLS` is optional and only matters for `train`.
Restart or reload the host after editing, then check that the tools list shows
`splat_inspect`, `splat_train` and the rest.

| Host | Config file | Top-level key |
|---|---|---|
| Claude Code | managed by `claude mcp add` | n/a |
| Claude Desktop | `%APPDATA%\Claude\claude_desktop_config.json` (or the `.mcpb`, Option C) | `mcpServers` |
| Cursor | `~/.cursor/mcp.json` (global) or `.cursor/mcp.json` (project) | `mcpServers` |
| VS Code (Copilot agent mode) | `.vscode/mcp.json` (project) or the user `mcp.json` | `servers`, needs `"type": "stdio"` |
| Zed | `settings.json` | `context_servers`, `command` is an object |
| Antigravity (IDE, CLI, 2.0) | `~/.gemini/config/mcp_config.json` (global) or `.agents/mcp_config.json` (project) | `mcpServers` |
| Gemini CLI | `~/.gemini/settings.json` or `.gemini/settings.json` | `mcpServers` |
| Codex CLI / IDE extension | `~/.codex/config.toml` or `.codex/config.toml` | `[mcp_servers.<name>]` (TOML) |
| OpenCode | `opencode.json` in the project, or `~/.config/opencode/opencode.json` | `mcp`, `command` is an array |
| Windsurf | `~/.codeium/windsurf/mcp_config.json` (legacy Cascade; docs have moved, verify) | `mcpServers` |

Hosts that follow the common `mcpServers` shape (Claude Desktop, Cursor, Antigravity, Gemini
CLI, Windsurf, Cline and most others):

```json
{
  "mcpServers": {
    "gaussiancraft": {
      "command": "C:/path/to/gaussiancraft-cli.exe",
      "args": ["mcp", "--automation-read-root", "C:/path/to/splats", "--automation-write-root", "C:/path/to/splats/out"],
      "env": { "GAUSSIANCRAFT_TOOLS": "C:/path/to/tools" }
    }
  }
}
```

Claude Code:

```
claude mcp add gaussiancraft -- C:/path/to/gaussiancraft-cli.exe mcp --automation-read-root C:/path/to/splats --automation-write-root C:/path/to/splats/out
```

VS Code (`servers`, explicit `type`):

```json
{
  "servers": {
    "gaussiancraft": {
      "type": "stdio",
      "command": "C:/path/to/gaussiancraft-cli.exe",
      "args": ["mcp", "--automation-read-root", "C:/path/to/splats", "--automation-write-root", "C:/path/to/splats/out"]
    }
  }
}
```

Zed (`context_servers`; `command` is an object with `path`, `args`, `env`; no `type` field):

```json
{
  "context_servers": {
    "gaussiancraft": {
      "source": "custom",
      "command": {
        "path": "C:/path/to/gaussiancraft-cli.exe",
        "args": ["mcp", "--automation-read-root", "C:/path/to/splats", "--automation-write-root", "C:/path/to/splats/out"],
        "env": { "GAUSSIANCRAFT_TOOLS": "C:/path/to/tools" }
      }
    }
  }
}
```

Codex CLI (`codex mcp add gaussiancraft -- C:/path/to/gaussiancraft-cli.exe mcp --automation-read-root ... --automation-write-root ...` also works):

```toml
[mcp_servers.gaussiancraft]
command = "C:/path/to/gaussiancraft-cli.exe"
args = ["mcp", "--automation-read-root", "C:/path/to/splats", "--automation-write-root", "C:/path/to/splats/out"]
env = { GAUSSIANCRAFT_TOOLS = "C:/path/to/tools" }
```

OpenCode (`mcp` key, `type: "local"`, `command` is one array, env key is `environment`):

```json
{
  "$schema": "https://opencode.ai/config.json",
  "mcp": {
    "gaussiancraft": {
      "type": "local",
      "command": ["C:/path/to/gaussiancraft-cli.exe", "mcp", "--automation-read-root", "C:/path/to/splats", "--automation-write-root", "C:/path/to/splats/out"],
      "enabled": true,
      "environment": { "GAUSSIANCRAFT_TOOLS": "C:/path/to/tools" }
    }
  }
}
```

The two roots are required: `gaussiancraft-cli mcp` refuses to start without both, and both
must be existing folders. An agent can then read files only inside either folder and write
only inside the write folder (relative paths land in the write folder). The app's own data
folder (settings, jobs, ledger, downloads it keeps for itself) is not a user path and is not
limited by them. The roots apply to MCP only; the CLI and the desktop app are not confined
unless `GAUSSIANCRAFT_ROOT` is set.

Notes: these formats were taken from each tool's current documentation, but hosts change
them often. If a host rejects the entry, read that host's own MCP docs rather than guessing,
and tell the owner. Antigravity docs currently give the global file as
`~/.gemini/config/mcp_config.json`; older setups used a folder under `~/.gemini/antigravity`,
so edit whichever file the host actually loads (its MCP manager can open the raw config).
Project-scoped configs (`.cursor`, `.vscode`, `.agents`, `.codex`, `opencode.json`) may need
approval or a trusted workspace before they load.

## External engines (only for `train`)

Everything except `train` works with the GaussianCraft binaries alone. Training needs three
external programs that are not bundled:

| Tool | Used for | Where |
|---|---|---|
| ffmpeg | frame extraction | any build on PATH (scoop, winget) |
| COLMAP 4.x | structure from motion | github.com/colmap/colmap releases (`colmap-x64-windows-cuda.zip` for NVIDIA, `-nocuda` otherwise) |
| Brush | the trainer (Rust) | github.com/ArthurBrussee/brush releases (`brush-app-x86_64-pc-windows-msvc.zip`) |

Unzip COLMAP and Brush into subfolders of one tools directory (for example
`brush\brush_app.exe`, `colmap\bin\colmap.exe`) and set `GAUSSIANCRAFT_TOOLS` to that directory.
Per-tool overrides (`GAUSSIANCRAFT_BRUSH`, `GAUSSIANCRAFT_COLMAP`, `GAUSSIANCRAFT_FFMPEG`) win over it.
Check with `gaussiancraft-cli engines`. Nerfstudio is detected but unused.

## API keys (only for `worlds`)

Marble world generation needs a World Labs API key. Store it once, yourself, in the Windows
Credential Manager: in the app under **Settings > World Labs** (`Ctrl+,`, masked field, Save,
then Check account for the live credit balance), or from a terminal:

```
gaussiancraft-cli secret set worlds
```

It prompts with hidden input, so the key never appears in a config file, a shell history or a
chat. `gaussiancraft-cli secret status` shows whether it is set and from where (never the value).
The environment variable `WORLDLABS_API_KEY` still overrides the stored key. Agents must not
ask for the key or paste it anywhere; see docs/SECRETS_STANDARD.md.

## Export targets (only for `export`)

`export target=blender` writes a `.blend` with the splat (as a point cloud) and its `.glb`
collider, using background Blender. Install Blender (4.x, blender.org); GaussianCraft finds it
via `GAUSSIANCRAFT_BLENDER`, PATH, the tools folder, or the newest install under
`C:\Program Files\Blender Foundation`. No Blender add-on is needed; with a Gaussian-splat
add-on installed you can render the splat properly. Check with `gaussiancraft-cli engines`.
`export target=unity3d project=<Unity project>` copies the splat (as PLY) and its `.glb`
collider into `Assets/GaussianCraft/<name>/`. Add `--add-gltfast` so the collider imports as a
model (it adds Unity glTFast to the project's `Packages/manifest.json`), `--verify` to run
Unity headless on the project and check the import (close the project in the editor first),
`--open` to open it in Unity. GaussianCraft finds the editor version the project asks for in Unity
Hub, or uses `GAUSSIANCRAFT_UNITY`. Unity cannot render the splat by itself: install a Gaussian-splat
package (for example aras-p/UnityGaussianSplatting) and create its asset from the `.ply`.
Resonite and Overte go through XRCraft (github.com/sandraschi/xrcraft): put `xrcraft-mcp` on PATH,
in the tools folder, or set `GAUSSIANCRAFT_XRCRAFT`. `export target=resonite` starts the asset server and
returns `splat_url`: paste it into your Resonite world (Ctrl+V) and Resonite imports the splat; the
collider is placed through ResoniteLink (host a world and enable ResoniteLink in its session
settings first; `--autostart` starts Resonite through Steam). `export target=overte` places the
collider `.glb` as a Model (and `--pano` as a skybox) in a local Overte domain; `--autostart`
starts domain-server and assignment-client if none runs. Overte cannot show splats. All URLs
are 127.0.0.1, so only apps on this computer can load them.

`gaussiancraft-cli hub launch --project <marble-adventure folder>` starts the Marble Adventure Godot hub
(Godot from `GAUSSIANCRAFT_GODOT`, PATH, the tools folder or `~/.local/bin`).

## Local asset server (optional, off by default)

Apps such as Resonite and Overte load assets from a URL. `gaussiancraft-cli serve start`
(or Settings > Data > Start server) serves GaussianCraft's data folder at
`http://127.0.0.1:11093/files/`. It listens on 127.0.0.1 only, so nothing outside this
computer can reach it; it is read-only, lists no folders and sends no CORS header, so web
pages in a browser cannot read it. `serve url --path FILE` prints the URL for a file in the
data folder; add `--share` to copy a file from elsewhere into `<data>/share` first.
`serve stop` ends it; `serve status` reports it. The status bar says when it is on.
Its log is `<data>/serve.log`. Use `--port` if 11093 is taken.

## Agent install steps

For an AI agent asked to install gaussiancraft. Follow in order, stop and report on any failure,
and do not improvise around errors.

1. Ask the user where to install (a folder of their choice) and whether they want training support (the external
   engines, roughly 550 MB). Do not download engines unless they say yes.
2. Check for a published release: `gh release view --repo sandraschi/gaussiancraft` or the
   GitHub releases page. If one exists, download `gaussiancraft.exe`, `gaussiancraft-cli.exe` and
   `SHA256SUMS.txt` into the install folder, verify the SHA-256 of both exes, and skip to step 5. If none exists, continue to step 3.
3. Check prerequisites: `git --version`, `cargo --version`. If Rust is missing, tell the user
   and install it with rustup only after they agree. MSVC build tools are required on Windows.
4. `git clone https://github.com/sandraschi/gaussiancraft <dir>`, then in that directory
   `cargo build --release --workspace`. A first build takes a few minutes.
5. Register the MCP server using the absolute path to `gaussiancraft-cli.exe` and the host you
   are running in (Option E has the exact file and shape for Claude Code, Claude Desktop,
   Cursor, VS Code, Zed, Antigravity, Gemini CLI, Codex CLI, OpenCode and Windsurf). Use your own
   host's native mechanism, keep any existing servers in the file, and tell the user to
   restart or reload the host. If you are not sure which host you are in, ask.
6. If the user wants training: download COLMAP and Brush from the release pages above, verify
   checksums where the project publishes them, unpack into a tools directory, and set
   `GAUSSIANCRAFT_TOOLS`. Do not put them on PATH.
7. Verify: run `gaussiancraft-cli.exe status` and `gaussiancraft-cli.exe engines` and report which
   engines are up. Run `gaussiancraft.exe --smoke` if a GPU is expected.
8. Never ask for, read or write a World Labs API key. If the user wants Marble, tell them to run
   `gaussiancraft-cli secret set worlds` themselves. Never run `worlds generate` with
   `confirm_spend` true; it costs real money.
9. Report exactly what was installed, where, and what was not verified.
