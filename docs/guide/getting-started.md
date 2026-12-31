# Getting started

This chapter takes you from installing GaussianCraft to opening the sample scene, flying around in 3D and inspecting a splat file.

## Install GaussianCraft

- **Windows installer (recommended)**: download and run the per-user `setup.exe` from GitHub Releases (no administrator rights needed).
- **Scripted install from a checkout (Windows)**:
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts\install-craft.ps1
  ```
  Add `-RegisterClients -ReadRoot <folder> -WriteRoot <folder>` to register `gaussiancraft-cli` as a folder-locked MCP server in your IDEs, or `-Mcpb` for Claude Desktop. See [INSTALL.md](../../INSTALL.md) for all install options.

## Open the sample scene or your own splat

![GaussianCraft window showing a 113,648-splat houseplant capture](../images/app-dark.png)

1. **Launch `gaussiancraft`**: the Welcome Screen lets you open the built-in **lighthouse sample scene** with one click, or open your own `.ply`, `.spz` or `.splat` file (or drag-and-drop onto the window; large files load in the background).
2. **Move around the 3D viewport**:
   - **Left-drag**: orbit camera
   - **Shift + drag**: pan view
   - **Mouse wheel**: zoom
   - **Double-click**: reset camera
   - **Click viewport, then `W A S D` and `Q E`**: fly freely
3. **Check external tools**: run `gaussiancraft-cli engines` to see which optional external tools (`ffmpeg`, `colmap`, `brush`, `ns-train`, `splat-transform`, `bunx`) are found on `PATH` or `GAUSSIANCRAFT_TOOLS` without executing any of them.
4. **Open Help or Chat**: press `F1` for in-app Help Topics or `Ctrl+J` for the local LLM chat dock.
