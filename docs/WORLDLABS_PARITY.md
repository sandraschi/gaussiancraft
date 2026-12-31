# World Labs parity: worldlabs-mcp -> GaussianCraft

Goal: everything worldlabs-mcp does is available in GaussianCraft (app, CLI and MCP), so
GaussianCraft has two ways to make splats: **DIY** (local capture -> ffmpeg/COLMAP -> Brush,
free) and **World Labs Marble** (cloud generation at worldlabs.ai, paid API credits).

worldlabs-mcp stays untouched until every row below is Have or N/A and Sandra decides to
retire it.

Source inventory taken 2026-12-02 from `worldlabs-mcp/src/worldlabs_mcp/server.py` (MCP
tools) and `api_bridge.py` (webapp REST routes). Status legend: **Have** (in GaussianCraft
today), **Partial**, **Missing**, **N/A** (replaced by the native app), **Inspect** (purpose
not yet read closely enough to plan).

Note: World Labs API credits (platform.worldlabs.ai) are separate from marble.worldlabs.ai
web-app credits. Every place that shows a balance must say so.

Last reviewed: 2026-12-31, against the code of both repos.

## What still stands between here and retiring worldlabs-mcp

- **No live call with a key yet.** Everything under Generation, Operations and `credits` is tested
  against a fake server only. The public gallery works live (2026-12-31; it needs no key).
  Open: store a key, run `account` (free), then one paid world.
- **Web viewer extras** (avatars, world TV, spatial audio, narration, baked scenes): built 2026-12-31 as the
  `stage` op, in the native viewport instead of a web page.
- **Marble Adventure** lives in `worldlabs-mcp/competition/`; `hub` only starts it.
- **godot-mcp** makes and fetches worlds through worldlabs-mcp (`http://127.0.0.1:10865`).

## Account and key

| worldlabs-mcp | GaussianCraft today | Status | Tier |
|---|---|---|---|
| `GET /credits` live balance | `splat_worlds action=credits`, `client.credits()` | Have | - |
| Local credit tally | ledger (`action=ledger`, spend vs cap, default cap 4500) | Have | - |
| One-shot account check (key source, key valid, balance, spent vs cap, API reachable, models and prices) | `splat_worlds action=account`, Worlds panel `account` | Have | 7 |
| `/settings/...` key entry in the UI | Settings > World Labs tab (`craft-secrets`) | Have | 6 |
| 401 / 402 messages (web credits vs API credits) | `map_status` in client.rs | Have (wording to check) | 7 |

## Generation

| worldlabs-mcp | GaussianCraft today | Status | Tier |
|---|---|---|---|
| `generate_world_from_text`, `/generate/text` | `generate` kind text | Have | - |
| `generate_world_from_image`, `/generate/image` | `generate` kind image | Have | - |
| `generate_world_from_multi_image` | `generate` multi-image | Have | - |
| `generate_world_from_video`, `/generate/video` | `generate` kind video | Have | - |
| `upload_and_generate`, `prepare_media_upload`, `/generate/upload` | `client.upload()` via `media-assets:prepare_upload` | Have | - |
| `generate_world_from_media_asset`, `/media-assets/{id}` | `generate` with `media_asset_id` (CLI, MCP, Worlds panel) | Have | 7 |
| Model choice `marble-1.1` / `marble-1.1-plus` | worlds panel combo | Have | - |
| Spend guard | dry run unless `confirm_spend=true`, cumulative cap | Have | - |

## Operations, worlds and assets

| worldlabs-mcp | GaussianCraft today | Status | Tier |
|---|---|---|---|
| `get_operation`, `/operations/{id}` | `status` | Have | - |
| `wait_for_world` | `status` with wait | Have | - |
| `/operations/{id}/stream` live progress | polling in CLI/MCP + background `Poll live (5s)` progress bar in Worlds panel | Have | 7 |
| `list_worlds`, `/history/remote` (account-wide) | `list` | Have (pagination to verify) | 7 |
| `/history` local | ledger + unified library panel | Partial | 7 |
| `get_world`, `/worlds/{id}` | `get` | Have | - |
| `delete_world` | `delete`, dry run unless `confirm_delete=true` | Have | - |
| `/worlds/{id}/download` | `fetch` (spz 100k/500k/full, collider mesh, pano, thumbnail) | Have | - |
| `/local-assets` local asset listing | unified library panel | Have | - |

## Prompts, gallery and help

| worldlabs-mcp | GaussianCraft today | Status | Tier |
|---|---|---|---|
| `/prompts` saved prompt library (list, save, delete) | `splat_prompts` / `gaussiancraft-cli prompts` (`<data>/prompts.json`) | Have | 7 |
| `gallery_explore`, `/gallery`, `/gallery/search` (public worlds by tag: curated, stylized, realism, interior, hq, fantasy, sci-fi) | `worlds action=gallery` / `gallery_fetch` (CLI, MCP, Worlds panel) | Have | 7 |
| `generate_world_prompt` (idea -> Marble-optimized prompt) | `splat_prompts action=expand` (CLI, MCP, **Expand idea** in the Worlds panel). Local model only; the original asked the host LLM through MCP sampling first | Have | 9 |
| `refine_with_local_llm`, `/llm/refine` | `splat_prompts action=refine` (CLI, MCP, **Refine prompt** in the Worlds panel) | Have | 9 |
| `worldlabs_help` | Help topic `docs/help/worldlabs.md` | Have | 10 |
| `show_worlds_card`, `show_world_card` (prefab cards) | native Worlds / Library panels | N/A | - |

## LLM layer (worldlabs-mcp has its own)

| worldlabs-mcp | GaussianCraft today | Status | Tier |
|---|---|---|---|
| `/llm/discover`, `/llm/models`, `/llm/loaded`, `/llm/gpus` | Settings > LLM, `splat_llm_status`, `splat_llm_list_models` | Have | 9 |
| `/llm/providers`, `/settings/llm`, `/settings/llm/key` | Settings > LLM, `splat_llm_select`; keys only in the window, never through a tool | Have | 9 |
| `/llm/chat`, `/llm/chat/stream`, `/llm/test` | chat dock (Ctrl+J), `splat_llm_test`. Replies are not streamed | Partial | 9 |
| `/llm/unload` (VRAM switch) | `splat_llm_evict`, Settings > LLM | Have | 9 |
| `/llm/onboarding`, `/llm/install`, `/llm/install/status` | the setup guide finds Ollama and LM Studio; it does not install them | Partial | 10 |

## Exports and hand-off to other apps

| worldlabs-mcp | GaussianCraft today | Status | Tier |
|---|---|---|---|
| `/export/blender` (spz + glb, then blender-mcp) | `export target=blender`: .blend via background Blender (CLI, MCP `splat_export`, Library button). The original posted to blender-mcp routes that do not exist, so GaussianCraft's version is the first working one | Have | 8 |
| `/export/unity3d` (posted to unity3d-mcp `/api/worldlabs/import`, a route that does not exist) | `export target=unity3d`: files into `Assets/GaussianCraft/<name>/`, optional glTFast, headless verify | Have | 8 |
| `/export/resonite` (OSC to a receiver Resonite does not have) | `export target=resonite` via XRCraft: splat URL to paste, collider via ResoniteLink mesh-JSON | Have (live run pending) | 8 |
| `/export/overte`, `/export/overte/status` | `export target=overte` via XRCraft: Model entity from the asset server, panorama Zone (no splat renderer in Overte) | Have (live-tested headless) | 8 |
| `/marble-adventure/launch`, `/status` (Godot hub) | `hub action=launch|status` | Have (live-tested) | 8 |
| DCC autostart (`dcc_launcher.py`) | `autostart` for overte (local domain) and resonite (Steam), Unity `open`, hub `launch` | Have | 8 |
| `/handoff` CORS proxy for the Spark web viewer | native wgpu viewport; a localhost asset server is still needed for Resonite/Overte | N/A + Have (`serve`, 127.0.0.1:11093, no CORS by design) | 8 |

## VR / spatial and media sources

| worldlabs-mcp | GaussianCraft today | Status | Tier |
|---|---|---|---|
| `/avatars/place`, `/avatars/status`, `spawn_agent_avatar` | `splat_stage` kind `figure`: a built-in person or a .glb with its movements (VRM files are not read) | Have | 8 |
| `place_world_tv` | `splat_stage` kind `screen`: a video file with sound from where it stands | Have | 8 |
| `broadcast_spatial_audio`, `broadcast_spatial_notification` | `splat_stage` kind `sound`, and action `say` with a position. In the window, not on Linux | Have | 8 |
| `/plex/*` (browse Plex, Plex video -> world) | `plex` op: browse, clip (ffmpeg, 60 s max), generate (gated) + Media Sources panel | Have (needs a stored token) | 8 |
| `/paintings`, `/paintings/generate` (painting collection -> world) | `paintings` op: list, generate (gated) + Media Sources panel | Have | 8 |
| `/narration`, `/narration/stream`, `/tts/*` | texts of notes, messages and tour views read aloud by eSpeak NG on this computer; one robotic voice engine, no cloud voices | Have | 8 (low) |
| `/adb/devices` | - | Dropped (no use in GaussianCraft) | - |
| `/scenes`, `/scenes/bake` | the stage is kept per splat; `export` and `import` as .json, `film` as MP4. The things are not merged into the splat file | Have | 8 |
| `/default-agent` | the built-in person of kind `figure` | Have | 8 |

## Service plumbing

| worldlabs-mcp | GaussianCraft today | Status | Tier |
|---|---|---|---|
| `/health`, `/status`, `/v1/status`, `/v1/diagnostics`, `/system`, `/system/stats`, `/capabilities`, `/skills` | `status`, engine probe, `--smoke` | Partial | 10 |
| `/logs/stream` | - | N/A (native app log view in Help) | - |
| `worldlabs_shutdown`, `/shutdown` | stdio MCP exits with the client | N/A | - |
