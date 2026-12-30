# Formats

- **PLY**: the standard training output, full precision, large. GaussianCraft writes it in the
  3DGS convention (right, down, front).
- **Compressed PLY** (`.compressed.ply`): the PlayCanvas format, about a quarter of the size. Lossy:
  8-bit colour, positions and sizes rounded per group of 256 splats. Read and written.
- **SPZ**: Niantic's compressed format, about 10 times smaller. Lossy by design (8-bit
  colour, fixed-point positions). Versions 2, 3 and 4 are read; version 3 is
  written by default and version 4 (zstd) with spz_version 4. SH degree 4
  is not supported and says so.
- **SPLAT**: the simple 32-byte format of early web viewers. No view-dependent colour, 8-bit
  colour and rotation. Read and written.
- **SOG, KSPLAT, splat GLB**: need the separate program splat-transform by PlayCanvas. If it is
  not installed, GaussianCraft asks before anything is downloaded.
- **GLB**: the collider mesh that comes with Marble worlds, or that `mesh` builds. Y up.
- **STL, 3MF**: mesh files for 3D printing, written by `mesh`.

`convert` turns one splat format into the other. It writes atomically and does not
overwrite an existing file unless you allow it. When the new format cannot hold everything, the
reply says what was lost; splats too far from the origin for SPZ are refused, not moved.
