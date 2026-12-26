# Getting started

GaussianCraft makes, edits, views and hands over Gaussian splats: 3D scenes made of
millions of small coloured blobs instead of triangles. It reads and writes `.ply`, `.spz`
and `.splat` files.

## First steps

1. **Open a splat.** File > Open (Ctrl+O), or drop a file on the window. File > Open Sample
   Scene shows a small lighthouse island that GaussianCraft draws itself. Drag to orbit, scroll to zoom, double-click to reset the camera.
   Ctrl + mouse wheel zooms the whole window.
2. **Save a copy or a picture.** File > Save Copy As converts between the formats. File >
   Export Picture saves a PNG from where you look now; the toolbox has a transparent background.
3. **Check the separate programs.** Only needed to make new splats. Settings (Ctrl+,) > DIY
   Engines shows which ones GaussianCraft found (ffmpeg, COLMAP, Brush ...). Check versions runs
   each found one once.
4. **Pick a way to make splats.** See *Two ways to make splats*.
5. **Keep track.** View > Work Board shows training jobs, World Labs generations and your
   library in one board.

## Where things are kept

Files you save go where you choose. What GaussianCraft keeps for itself (settings, the sample,
fetched worlds, training jobs, the spend ledger, the board, clips) is in its data folder:
`%LOCALAPPDATA%\gaussiancraft` on Windows, `~/.local/share/gaussiancraft` on Linux. Help > Diagnostics
shows the exact place, and the variable `GAUSSIANCRAFT_DATA` moves it. A `data` folder from version
0.4.0 or older, or the folder of SplatCraft (the former name), goes on being used; when both exist, the status command names the unused one.

## Command line and agents

Every function in the window also exists as `gaussiancraft-cli <command>` and as an MCP tool
(`gaussiancraft-cli mcp`), so an agent can drive GaussianCraft the same way you do.
