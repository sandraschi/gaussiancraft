# Formats, editing and rendering

## Supported splat formats and conversion

- **Binary PLY (3DGS, SH degree 0-3)**: full read and write.
- **Compressed PLY (`.compressed.ply`)**: lossy, roughly a quarter of the size; read and write.
- **SPZ**: read v2, v3 and v4; write v3 (default) or v4 (`spz_version 4`, zstd). Much smaller than PLY for sharing.
- **`.splat`**: 32-byte web format (SH degree 0); read and write in pure Rust.
- **`.sog`, `.ksplat`, splat `.glb`**: requires external `splat-transform` (never downloaded without your explicit yes in the window or `--allow-download` on CLI).
- `convert` writes atomically, refuses to overwrite unless requested, warns on lossy conversions, and refuses out-of-range coordinates that SPZ cannot represent.

## Ordered edit pipeline and merging

Run non-destructive step pipelines via the GUI or `gaussiancraft-cli edit --input a.ply --output b.spz --steps "@steps.json"`:
- **`crop`**: bounding-box crop (with optional invert)
- **`prune`**: remove low opacity, oversized splats, non-finite values and lone floaters
- **`opacity` & `color`**: exposure, brightness, contrast, saturation and hue
- **`transform`**: translate, uniform scale and axis-angle rotation (view-dependent SH degree 1-3 colors rotate properly with the scene)
- **`reduce_sh`**: drop spherical harmonics degree to shrink file size
- **`merge`**: combine 2 to 64 mixed PLY/SPZ files with unified coordinate frames and lowest common SH degree.

## Headless GPU rendering, meshes and recolor

- **`render`**: draws headless `wgpu` PNG stills or numbered turntable/keyframe sequences (`--frames`, `--keyframes`) with black or transparent background.
- **`mesh`**: writes a box collider or rough voxel-surface closed mesh (`--mode surface`) as GLB, STL or 3MF (set `--scale` for 3D printing).
- **`recolor`**: tints near-grey splats (`pastoral`, `cyberpunk`, `ova`) and emits a companion TextureCraft bridge JSON.
