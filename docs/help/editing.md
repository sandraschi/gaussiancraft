# Editing

Edits are steps applied in order and written to a new file; the original stays untouched.

- **crop**: keep (or with invert, drop) the splats inside a box.
- **prune**: drop faint or oversized splats (opacity and scale thresholds), and floaters: splats with
  fewer than "min neighbors" others within the "floater radius" (in scene units).
- **opacity**: multiply the opacity of all splats.
- **color**: exposure (in stops), brightness, contrast, saturation and hue of all splats.
- **transform**: move, rotate and scale the whole splat.
- **reduce_sh**: lower the spherical-harmonics degree (smaller files, flatter colour).
- **merge**: combine several splats into one.

When you rotate a splat, colour that depends on the viewing angle (spherical harmonics) turns too.

**Mesh and recolor**: `mesh` builds a simple box collider from a splat (for games and VR), or a rough
closed surface of small cubes as GLB, STL or 3MF. It is no smooth surface and may hold loose parts.
For 3D printing one unit is one millimetre, so set a scale; Y points up, so turn the model by 90
degrees in the printing program.
`recolor` applies a colour recipe.

Undo (Ctrl+Z) restores the previous paths, edit steps and result in the window. It does not
change files on disk.

A step with a misspelt key, a number that is none, or a crop that leaves nothing is an error; no
file is written then.
