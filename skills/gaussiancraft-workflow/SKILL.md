---
name: gaussiancraft-workflow
description: Use when working with 3D Gaussian splats in GaussianCraft - inspect, convert, edit, merge, render, make splats (local or World Labs) and export them.
---

# GaussianCraft workflow

A splat is a 3D scene stored as many small coloured blobs (Gaussians) in a `.ply` or `.spz`
file. GaussianCraft inspects, edits, renders and makes them. Every function is one tool; every
result is JSON with `success`. When `success` is false, tell the user the `error` text as it is.

## Rules

- Use the file the user has open (see "Open in the window") when they say "this splat".
- Look before you change: `splat_inspect` first, then edit.
- Edits never change the input. They write a new file and refuse to overwrite one unless
  `overwrite` is true. Pick a clear new name beside the input.
- Give full paths. Never invent a path; ask, or find the file with `splat_library`.
- Long work (training, photo to splat) runs as a job. Start it, report the `job_id`, and check
  later with action `status`. Do not wait in a loop.

## Everyday jobs

| The user wants | Call |
|---|---|
| Facts about a file: count, size, SH degree | `splat_inspect` |
| Their files | `splat_library` |
| PLY to SPZ (smaller, lossy) or back | `splat_convert` |
| Crop, remove faint or huge splats or lone floaters, colour, opacity, move, turn, scale | `splat_edit` with `steps` |
| Combine files | `splat_merge` |
| A picture | `splat_render` |
| A turntable or camera path, as numbered pictures | `splat_render` with `frames` or `keyframes`; `output` is a folder |
| Put a picture, video, figure, portal, sound or note into a world; sky, weather, light | `splat_stage`; find positions with `pick`, then look with `splat_render` and `stage` true |
| A tour or a video file (MP4) | `splat_stage`: `view_save` each view, then `film`; without views it is one full turn |
| Tell something to whoever has the world open | `splat_stage` with action `say` |
| Tint a grey scene | `splat_recolor` |
| A box collider | `splat_mesh` |
| A rough mesh for 3D printing | `splat_mesh` with `mode` "surface", `.stl` or `.3mf`, and a `scale` (one unit is one millimetre) |
| Blender, Unity, Resonite, Overte | `splat_export`; try `plan` true first |

`splat_edit` steps run in order. Coordinates are x right, y down, z front. Usual cleaning:
`[{"op":"prune","min_opacity":0.05,"drop_non_finite":true}]`. Lone
floaters: `{"op":"prune","floater_radius":R,"min_neighbors":3}`; R is in scene units, so look at the
bounds first and start near one hundredth of the scene size.

## Two ways to make a splat

1. **On this computer, free:** `splat_train` turns a video, a photo folder (8 or more) or a
   COLMAP dataset into a splat. Run action `plan` first: it checks the engines and shows the
   commands. `splat_sharp` makes a splat from one photo. `splat_trellis` makes a mesh, not a
   splat, from one photo. Missing engines: `splat_engine_status`.
2. **World Labs Marble, costs real money:** `splat_worlds` makes a whole world from text, an
   image or a video.

## World Labs costs money

- `splat_worlds` with action `generate` is a dry run: it shows the request and the credits and
  sends nothing. Always do this first and tell the user the estimate.
- Better prompt first: `splat_prompts` with action `expand` (an idea) or `refine` (a prompt) uses
  the local model and is free. Show the text to the user before generating.
- Set `confirm_spend` only after the user has seen the estimate and clearly said to spend it.
  The same holds for `splat_paintings` and `splat_plex` with action `generate`.
- Balance and spend so far: action `account`. Never raise the spending cap on your own.
- `confirm_delete` removes a world for good. Only when the user names that world.

## What this app cannot do

- Select splats by hand or with a lasso.

- Make a smooth surface from a splat; the surface mesh is made of small cubes.
- Read or set API keys. Send the user to Settings > World Labs or Settings > LLM.
