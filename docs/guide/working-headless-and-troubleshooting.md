# Working headless, CLI, MCP and shortcuts

## CLI (`gaussiancraft-cli`)

```powershell
# Inspect external tools and splat metadata
gaussiancraft-cli engines
gaussiancraft-cli inspect --path scene.ply

# Convert, edit and render headless PNG
gaussiancraft-cli convert --input scene.ply --output scene.spz
gaussiancraft-cli edit --input a.ply --output b.spz --steps "@steps.json"
gaussiancraft-cli render --input a.ply --output a.png --yaw-deg 30

# Launch GUI directly onto a capture or screenshot
gaussiancraft --open plant.ply --screenshot out.png --skin dark --view 18,-8
gaussiancraft --smoke
```

## MCP stdio server (`gaussiancraft-cli mcp`)

Exposes tools including `splat_inspect`, `splat_convert`, `splat_edit`, `splat_render`, `splat_train` and `splat_worlds` over JSON-RPC stdio, strictly confined to the read/write roots you approve. No MCP tool can read or write API secrets.

## Troubleshooting

- **`render` returns `unsupported`**: no compatible GPU adapter was found on the machine.
- **External tools not found**: set `GAUSSIANCRAFT_TOOLS` to the folder holding `ffmpeg`, `colmap` and `brush`, then re-check with `gaussiancraft-cli engines`.
- **Overwrite refused**: `convert` refuses to clobber existing output files unless overwrite is explicitly requested.

## Viewport and keyboard shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + O` | Open splat file (`.ply`, `.spz`, `.splat`) |
| Left-drag | Orbit 3D camera |
| `Shift` + drag | Pan camera |
| Mouse wheel | Zoom |
| Double-click | Reset camera |
| `W A S D` / `Q E` | Fly camera (after clicking viewport) |
| `F1` | Open Help Topics |
| `Ctrl + J` | Toggle local LLM chat dock |
