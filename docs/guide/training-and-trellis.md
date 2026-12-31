# DIY training pipeline and TRELLIS.2

Making a new splat from photos, video or text is not built into GaussianCraft's own binary. Instead, GaussianCraft plans, launches and supervises external tools you install yourself (or routes jobs to World Labs Marble).

## Local video-to-splat training (`train`)

GaussianCraft orchestrates **FFmpeg** (frame extraction) -> **COLMAP** (structure from motion) -> **Brush** (Rust 3DGS trainer):

1. **Always dry-run first (`plan`)**:
   ```powershell
   gaussiancraft-cli train --args '{"action":"plan","video":"clip.mp4","output":"out.ply"}'
   ```
   `plan` discovers supported flags from each installed tool's `--help` and shows every stage without executing anything.
2. **Start & monitor**: `start` spawns a detached supervisor (`gaussiancraft-cli job-run`). Track progress with `status`, `log`, `list` or `cancel`.
3. **Inputs & options**: pass exactly one of `video`, `images_dir` or `dataset`, plus `output` (`.ply` or `.spz`), `target_frames` (default `150`), `max_resolution` (default `1600`), `iters` (default `10000`), `max_splats` (default `2000000`), `sh_degree` (`3`) and `quality` (`medium`).
4. *Status note:* no full local training run has been completed end-to-end yet; verify your tool paths with `gaussiancraft-cli engines` first.

## TRELLIS.2 photo-to-mesh sidecar (`trellis`)

Plans (`plan`) and launches (`start`) detached TRELLIS.2 jobs converting a single object photo into a textured GLB mesh (`512`, `1024` or `1536`). Because TRELLIS.2 outputs a mesh rather than a splat, GaussianCraft's splat viewport does not open it. Official TRELLIS.2 requires Linux + 24 GB NVIDIA GPU (or point `GAUSSIANCRAFT_TRELLIS2` at a compatible runner).
