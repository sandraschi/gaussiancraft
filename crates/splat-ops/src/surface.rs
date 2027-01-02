//! Surface meshes from splats, binary STL and GLB writers, and watertight checks.
//!
//! Produces closed, outward-oriented triangle meshes in glTF Y-up (RUB) coordinates.
//! `voxel_surface` builds a voxel-hull surface from splat positions above an
//! opacity threshold; `check_watertight` verifies closed oriented 2-manifold
//! topology (every directed half-edge has an exact opposite); `write_stl_binary`
//! writes binary STL suitable for 3D-printing slicers.

use std::collections::HashMap;

use splat_formats::{Coords, FormatError, Result, Splats};

use crate::mesh::BoxBounds;

/// Indexed triangle mesh in Y-up coordinates.
#[derive(Clone, Debug)]
pub struct TriMesh {
    pub vertices: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

/// Topological manifold and watertightness check for a [`TriMesh`].
#[derive(Clone, Copy, Debug)]
pub struct MeshCheck {
    pub watertight: bool,
    pub boundary_edges: usize,
    pub non_manifold_edges: usize,
    pub degenerate_triangles: usize,
    pub signed_volume: f64,
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross64(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot64(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn face_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let ab = sub(b, a);
    let ac = sub(c, a);
    let n = cross64(
        [f64::from(ab[0]), f64::from(ab[1]), f64::from(ab[2])],
        [f64::from(ac[0]), f64::from(ac[1]), f64::from(ac[2])],
    );
    let len = dot64(n, n).sqrt();
    if len > 1e-12 && len.is_finite() {
        [
            (n[0] / len) as f32,
            (n[1] / len) as f32,
            (n[2] / len) as f32,
        ]
    } else {
        [0.0, 0.0, 0.0]
    }
}

/// Check whether `m` is a closed, outward-oriented 2-manifold (watertight).
pub fn check_watertight(m: &TriMesh) -> MeshCheck {
    let mut half_edges: HashMap<(u32, u32), usize> = HashMap::with_capacity(m.triangles.len() * 3);
    let mut degenerate = 0usize;
    let mut vol6 = 0.0f64;

    for &[i0, i1, i2] in &m.triangles {
        if i0 == i1
            || i1 == i2
            || i2 == i0
            || (i0 as usize) >= m.vertices.len()
            || (i1 as usize) >= m.vertices.len()
            || (i2 as usize) >= m.vertices.len()
        {
            degenerate += 1;
            continue;
        }
        for (u, v) in [(i0, i1), (i1, i2), (i2, i0)] {
            *half_edges.entry((u, v)).or_insert(0) += 1;
        }
        let v0 = m.vertices[i0 as usize];
        let v1 = m.vertices[i1 as usize];
        let v2 = m.vertices[i2 as usize];
        let a = [f64::from(v0[0]), f64::from(v0[1]), f64::from(v0[2])];
        let b = [f64::from(v1[0]), f64::from(v1[1]), f64::from(v1[2])];
        let c = [f64::from(v2[0]), f64::from(v2[1]), f64::from(v2[2])];
        vol6 += dot64(a, cross64(b, c));
    }

    let mut boundary_edges = 0usize;
    let mut non_manifold_edges = 0usize;
    for (&(u, v), &count) in &half_edges {
        if count > 1 {
            non_manifold_edges += 1;
        }
        let opp = half_edges.get(&(v, u)).copied().unwrap_or(0);
        if opp == 0 {
            boundary_edges += 1;
        } else if opp > 1 {
            non_manifold_edges += 1;
        }
    }

    let watertight = !m.triangles.is_empty()
        && degenerate == 0
        && boundary_edges == 0
        && non_manifold_edges == 0;
    MeshCheck {
        watertight,
        boundary_edges,
        non_manifold_edges,
        degenerate_triangles: degenerate,
        signed_volume: vol6 / 6.0,
    }
}

/// Outward-oriented closed box mesh (8 vertices, 12 triangles).
pub fn box_mesh(bounds: &BoxBounds) -> TriMesh {
    let min = bounds.min;
    let max = bounds.max;
    let vertices = vec![
        [min[0], min[1], min[2]],
        [max[0], min[1], min[2]],
        [max[0], max[1], min[2]],
        [min[0], max[1], min[2]],
        [min[0], min[1], max[2]],
        [max[0], min[1], max[2]],
        [max[0], max[1], max[2]],
        [min[0], max[1], max[2]],
    ];
    let triangles = vec![
        [0, 3, 2],
        [0, 2, 1], // z min
        [4, 5, 6],
        [4, 6, 7], // z max
        [0, 1, 5],
        [0, 5, 4], // y min
        [3, 7, 6],
        [3, 6, 2], // y max
        [0, 4, 7],
        [0, 7, 3], // x min
        [1, 2, 6],
        [1, 6, 5], // x max
    ];
    TriMesh {
        vertices,
        triangles,
    }
}

/// Fill one voxel wherever two touch along an edge only. Four faces would meet
/// in such an edge, and a slicer cannot tell inside from outside there. Filling
/// can make a new such edge, so it goes on until there is none.
/// The outermost voxels must be empty; they stay empty.
fn close_diagonals(occ: &mut [bool], row: usize, layer: usize) {
    let mut again = true;
    while again {
        again = false;
        for (a, b) in [(1, row), (1, layer), (row, layer)] {
            for i in 0..occ.len().saturating_sub(a + b) {
                match (occ[i], occ[i + a], occ[i + b], occ[i + a + b]) {
                    (true, false, false, true) => occ[i + a] = true,
                    (false, true, true, false) => occ[i] = true,
                    _ => continue,
                }
                again = true;
            }
        }
    }
}

/// Keep only the largest 6-connected component of occupied voxels in `occ`,
/// dropping detached floating islands before meshing.
fn keep_largest_component(occ: &mut [bool], nx: usize, ny: usize, nz: usize) {
    let idx = |x: usize, y: usize, z: usize| (z * ny + y) * nx + x;
    let mut visited = vec![false; occ.len()];
    let mut best: Vec<usize> = Vec::new();
    let mut queue = Vec::new();

    for z in 1..(nz - 1) {
        for y in 1..(ny - 1) {
            for x in 1..(nx - 1) {
                let start = idx(x, y, z);
                if !occ[start] || visited[start] {
                    continue;
                }
                visited[start] = true;
                queue.clear();
                queue.push((x, y, z));
                let mut comp = Vec::new();
                while let Some((cx, cy, cz)) = queue.pop() {
                    comp.push(idx(cx, cy, cz));
                    for (ax, ay, az) in [
                        (cx - 1, cy, cz),
                        (cx + 1, cy, cz),
                        (cx, cy - 1, cz),
                        (cx, cy + 1, cz),
                        (cx, cy, cz - 1),
                        (cx, cy, cz + 1),
                    ] {
                        let ni = idx(ax, ay, az);
                        if occ[ni] && !visited[ni] {
                            visited[ni] = true;
                            queue.push((ax, ay, az));
                        }
                    }
                }
                if comp.len() > best.len() {
                    best = comp;
                }
            }
        }
    }
    occ.fill(false);
    for i in best {
        occ[i] = true;
    }
}

/// Build a closed voxel-hull surface mesh from splat positions in Y-up (RUB)
/// coordinates, keeping splats with `sigmoid(opacity) >= min_opacity`.
/// `resolution` (8..=128) sets the voxel count along the longest axis; `scale`
/// multiplies coordinates (e.g. for millimetre export).
pub fn voxel_surface(
    splats: &Splats,
    resolution: u32,
    min_opacity: f32,
    scale: f32,
) -> Result<TriMesh> {
    voxel_surface_filtered(splats, resolution, min_opacity, scale, false)
}

/// Like [`voxel_surface`], with optional `keep_largest` to drop detached floating
/// voxel islands so the output is one single printable solid.
pub fn voxel_surface_filtered(
    splats: &Splats,
    resolution: u32,
    min_opacity: f32,
    scale: f32,
    keep_largest: bool,
) -> Result<TriMesh> {
    if !(8..=128).contains(&resolution) {
        return Err(FormatError::Invalid(
            "surface resolution must be in 8..=128".into(),
        ));
    }
    if !(0.0..1.0).contains(&min_opacity) || !min_opacity.is_finite() {
        return Err(FormatError::Invalid("min_opacity must be in [0, 1)".into()));
    }
    if !(scale.is_finite() && scale > 0.0) {
        return Err(FormatError::Invalid(
            "scale must be a finite positive number".into(),
        ));
    }

    let rub = splats.to_coords(Coords::Rub);
    let mut pts = Vec::new();
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for i in 0..rub.len() {
        let p = rub.positions[i];
        if !p.iter().all(|v| v.is_finite()) || !rub.opacities[i].is_finite() {
            continue;
        }
        if sigmoid(rub.opacities[i]) < min_opacity {
            continue;
        }
        let sp = [p[0] * scale, p[1] * scale, p[2] * scale];
        for k in 0..3 {
            min[k] = min[k].min(sp[k]);
            max[k] = max[k].max(sp[k]);
        }
        pts.push(sp);
    }
    if pts.is_empty() {
        return Err(FormatError::Invalid(
            "no finite splats above min_opacity to build a surface mesh".into(),
        ));
    }

    let extent = [
        (max[0] - min[0]).max(1e-4),
        (max[1] - min[1]).max(1e-4),
        (max[2] - min[2]).max(1e-4),
    ];
    let longest = extent[0].max(extent[1]).max(extent[2]);
    let voxel = longest / resolution as f32;
    let inv = 1.0 / voxel;

    // Padded by 1 empty voxel on all 6 sides so outer boundary faces are always closed.
    let nx = ((extent[0] * inv).ceil() as usize).clamp(1, resolution as usize) + 2;
    let ny = ((extent[1] * inv).ceil() as usize).clamp(1, resolution as usize) + 2;
    let nz = ((extent[2] * inv).ceil() as usize).clamp(1, resolution as usize) + 2;
    let mut occ = vec![false; nx * ny * nz];
    let idx = |x: usize, y: usize, z: usize| (z * ny + y) * nx + x;

    for p in &pts {
        let ix = (((p[0] - min[0]) * inv).floor() as usize).min(nx - 3) + 1;
        let iy = (((p[1] - min[1]) * inv).floor() as usize).min(ny - 3) + 1;
        let iz = (((p[2] - min[2]) * inv).floor() as usize).min(nz - 3) + 1;
        occ[idx(ix, iy, iz)] = true;
    }
    if keep_largest {
        keep_largest_component(&mut occ, nx, ny, nz);
    }
    close_diagonals(&mut occ, nx, nx * ny);

    let origin = [min[0] - voxel, min[1] - voxel, min[2] - voxel];
    let mut vert_map: HashMap<(u32, u32, u32), u32> = HashMap::new();
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();

    let mut get_vert = |gx: usize, gy: usize, gz: usize| -> u32 {
        let key = (gx as u32, gy as u32, gz as u32);
        if let Some(&id) = vert_map.get(&key) {
            return id;
        }
        let id = vertices.len() as u32;
        vertices.push([
            origin[0] + gx as f32 * voxel,
            origin[1] + gy as f32 * voxel,
            origin[2] + gz as f32 * voxel,
        ]);
        vert_map.insert(key, id);
        id
    };

    // Six outward-oriented faces of unit voxel (x, y, z).
    for z in 1..(nz - 1) {
        for y in 1..(ny - 1) {
            for x in 1..(nx - 1) {
                if !occ[idx(x, y, z)] {
                    continue;
                }
                let faces = [
                    // -X
                    (
                        !occ[idx(x - 1, y, z)],
                        [(x, y, z), (x, y, z + 1), (x, y + 1, z + 1), (x, y + 1, z)],
                    ),
                    // +X
                    (
                        !occ[idx(x + 1, y, z)],
                        [
                            (x + 1, y, z),
                            (x + 1, y + 1, z),
                            (x + 1, y + 1, z + 1),
                            (x + 1, y, z + 1),
                        ],
                    ),
                    // -Y
                    (
                        !occ[idx(x, y - 1, z)],
                        [(x, y, z), (x + 1, y, z), (x + 1, y, z + 1), (x, y, z + 1)],
                    ),
                    // +Y
                    (
                        !occ[idx(x, y + 1, z)],
                        [
                            (x, y + 1, z),
                            (x, y + 1, z + 1),
                            (x + 1, y + 1, z + 1),
                            (x + 1, y + 1, z),
                        ],
                    ),
                    // -Z
                    (
                        !occ[idx(x, y, z - 1)],
                        [(x, y, z), (x, y + 1, z), (x + 1, y + 1, z), (x + 1, y, z)],
                    ),
                    // +Z
                    (
                        !occ[idx(x, y, z + 1)],
                        [
                            (x, y, z + 1),
                            (x + 1, y, z + 1),
                            (x + 1, y + 1, z + 1),
                            (x, y + 1, z + 1),
                        ],
                    ),
                ];
                for (emit, corners) in faces {
                    if !emit {
                        continue;
                    }
                    let c0 = get_vert(corners[0].0, corners[0].1, corners[0].2);
                    let c1 = get_vert(corners[1].0, corners[1].1, corners[1].2);
                    let c2 = get_vert(corners[2].0, corners[2].1, corners[2].2);
                    let c3 = get_vert(corners[3].0, corners[3].1, corners[3].2);
                    triangles.push([c0, c1, c2]);
                    triangles.push([c0, c2, c3]);
                }
            }
        }
    }

    Ok(TriMesh {
        vertices,
        triangles,
    })
}

/// Volume-preserving Taubin smoothing (`lambda = 0.5`, `mu = -0.53`) on a
/// [`TriMesh`]. Moves vertices in place without altering connectivity, so
/// watertightness is preserved while voxel stair-steps soften into smooth forms.
pub fn taubin_smooth(m: &mut TriMesh, iters: u32) -> Result<()> {
    if iters > 64 {
        return Err(FormatError::Invalid(
            "smooth_iters must be in 0..=64".into(),
        ));
    }
    if iters == 0 || m.vertices.is_empty() || m.triangles.is_empty() {
        return Ok(());
    }
    let n = m.vertices.len();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &[a, b, c] in &m.triangles {
        let (a, b, c) = (a as usize, b as usize, c as usize);
        if a >= n || b >= n || c >= n {
            continue;
        }
        for (u, v) in [(a, b), (b, c), (c, a)] {
            if !adj[u].contains(&v) {
                adj[u].push(v);
            }
            if !adj[v].contains(&u) {
                adj[v].push(u);
            }
        }
    }
    let mut next = vec![[0.0f32; 3]; n];
    let pass = |verts: &mut [[f32; 3]], buf: &mut [[f32; 3]], factor: f32| {
        for (i, nbrs) in adj.iter().enumerate() {
            if nbrs.is_empty() {
                buf[i] = verts[i];
                continue;
            }
            let inv = 1.0 / nbrs.len() as f32;
            let mut avg = [0.0f32; 3];
            for &j in nbrs {
                avg[0] += verts[j][0];
                avg[1] += verts[j][1];
                avg[2] += verts[j][2];
            }
            let v = verts[i];
            buf[i] = [
                v[0] + factor * (avg[0] * inv - v[0]),
                v[1] + factor * (avg[1] * inv - v[1]),
                v[2] + factor * (avg[2] * inv - v[2]),
            ];
        }
        verts.copy_from_slice(buf);
    };
    for _ in 0..iters {
        pass(&mut m.vertices, &mut next, 0.5);
        pass(&mut m.vertices, &mut next, -0.53);
    }
    Ok(())
}

/// Write a binary STL file (80-byte header + u32 count + 50 bytes per triangle).
pub fn write_stl_binary(m: &TriMesh, label: &str) -> Result<Vec<u8>> {
    let tri_count = u32::try_from(m.triangles.len())
        .map_err(|_| FormatError::Limit("triangle count exceeds STL limit".into()))?;
    let mut out = Vec::with_capacity(84 + m.triangles.len() * 50);
    // Binary STL headers must not start with "solid".
    let mut header = [b' '; 80];
    let text = format!("gaussiancraft {label}");
    let clean: Vec<u8> = text
        .bytes()
        .map(|b| {
            if b.is_ascii_graphic() || b == b' ' {
                b
            } else {
                b'_'
            }
        })
        .take(80)
        .collect();
    header[..clean.len()].copy_from_slice(&clean);
    out.extend_from_slice(&header);
    out.extend_from_slice(&tri_count.to_le_bytes());

    for &[i0, i1, i2] in &m.triangles {
        let a = *m
            .vertices
            .get(i0 as usize)
            .ok_or_else(|| FormatError::Invalid("triangle vertex index out of bounds".into()))?;
        let b = *m
            .vertices
            .get(i1 as usize)
            .ok_or_else(|| FormatError::Invalid("triangle vertex index out of bounds".into()))?;
        let c = *m
            .vertices
            .get(i2 as usize)
            .ok_or_else(|| FormatError::Invalid("triangle vertex index out of bounds".into()))?;
        let n = face_normal(a, b, c);
        for v in [n, a, b, c] {
            for coord in v {
                out.extend_from_slice(&coord.to_le_bytes());
            }
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    Ok(out)
}

/// Write any [`TriMesh`] as a binary glTF 2.0 (`.glb`) using u32 indices.
pub fn write_glb_mesh(m: &TriMesh, name: &str) -> Result<Vec<u8>> {
    if m.vertices.is_empty() || m.triangles.is_empty() {
        return Err(FormatError::Invalid("cannot write an empty mesh".into()));
    }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    let pos_bytes = m.vertices.len() * 12;
    let idx_bytes = m.triangles.len() * 12;
    let mut bin = Vec::with_capacity(pos_bytes + idx_bytes);
    for v in &m.vertices {
        for k in 0..3 {
            min[k] = min[k].min(v[k]);
            max[k] = max[k].max(v[k]);
            bin.extend_from_slice(&v[k].to_le_bytes());
        }
    }
    for tri in &m.triangles {
        for i in tri {
            bin.extend_from_slice(&i.to_le_bytes());
        }
    }
    let json = format!(
        concat!(
            "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"gaussiancraft\"}},",
            "\"scene\":0,\"scenes\":[{{\"nodes\":[0]}}],\"nodes\":[{{\"mesh\":0}}],",
            "\"meshes\":[{{\"name\":\"{name}\",\"primitives\":[{{\"attributes\":{{\"POSITION\":0}},\"indices\":1,\"mode\":4}}]}}],",
            "\"accessors\":[",
            "{{\"bufferView\":0,\"componentType\":5126,\"count\":{vcount},\"type\":\"VEC3\",\"min\":[{min0:.6},{min1:.6},{min2:.6}],\"max\":[{max0:.6},{max1:.6},{max2:.6}]}},",
            "{{\"bufferView\":1,\"componentType\":5125,\"count\":{icount},\"type\":\"SCALAR\"}}",
            "],",
            "\"bufferViews\":[",
            "{{\"buffer\":0,\"byteOffset\":0,\"byteLength\":{pos_bytes},\"target\":34962}},",
            "{{\"buffer\":0,\"byteOffset\":{pos_bytes},\"byteLength\":{idx_bytes},\"target\":34963}}",
            "],",
            "\"buffers\":[{{\"byteLength\":{bin_len}}}]}}"
        ),
        name = name,
        vcount = m.vertices.len(),
        icount = m.triangles.len() * 3,
        min0 = min[0],
        min1 = min[1],
        min2 = min[2],
        max0 = max[0],
        max1 = max[1],
        max2 = max[2],
        pos_bytes = pos_bytes,
        idx_bytes = idx_bytes,
        bin_len = bin.len(),
    );
    let mut json_bytes = json.into_bytes();
    while json_bytes.len() % 4 != 0 {
        json_bytes.push(b' ');
    }
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let json_len = u32::try_from(json_bytes.len())
        .map_err(|_| FormatError::Limit("glb json chunk exceeds 4 GiB".into()))?;
    let bin_len = u32::try_from(bin.len())
        .map_err(|_| FormatError::Limit("glb bin chunk exceeds 4 GiB".into()))?;
    let total = 12u32
        .checked_add(8)
        .and_then(|n| n.checked_add(json_len))
        .and_then(|n| n.checked_add(8))
        .and_then(|n| n.checked_add(bin_len))
        .ok_or_else(|| FormatError::Limit("glb length overflow".into()))?;
    let mut out = Vec::with_capacity(total as usize);
    out.extend_from_slice(&0x4654_6C67u32.to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&total.to_le_bytes());
    out.extend_from_slice(&json_len.to_le_bytes());
    out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
    out.extend_from_slice(&json_bytes);
    out.extend_from_slice(&bin_len.to_le_bytes());
    out.extend_from_slice(&0x004E_4942u32.to_le_bytes());
    out.extend_from_slice(&bin);
    Ok(out)
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320u32 & mask);
        }
    }
    !crc
}

/// Minimal uncompressed (STORE) ZIP archive writer for 3MF packages.
fn write_zip_store(entries: &[(&str, &[u8])]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for &(name, data) in entries {
        let name_bytes = name.as_bytes();
        let offset = u32::try_from(out.len())
            .map_err(|_| FormatError::Limit("3mf zip exceeds 4 GiB".into()))?;
        let size = u32::try_from(data.len())
            .map_err(|_| FormatError::Limit("3mf entry exceeds 4 GiB".into()))?;
        let name_len = u16::try_from(name_bytes.len())
            .map_err(|_| FormatError::Invalid("3mf entry name too long".into()))?;
        let crc = crc32(data);

        // Local file header
        out.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // method: STORE
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        // Central directory header
        central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&0u16.to_le_bytes()); // method: STORE
        central.extend_from_slice(&0u16.to_le_bytes()); // mod time
        central.extend_from_slice(&0u16.to_le_bytes()); // mod date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&name_len.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra len
        central.extend_from_slice(&0u16.to_le_bytes()); // comment len
        central.extend_from_slice(&0u16.to_le_bytes()); // disk start
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }

    let cd_offset =
        u32::try_from(out.len()).map_err(|_| FormatError::Limit("3mf zip exceeds 4 GiB".into()))?;
    let cd_size = u32::try_from(central.len())
        .map_err(|_| FormatError::Limit("3mf central directory exceeds 4 GiB".into()))?;
    let count = u16::try_from(entries.len())
        .map_err(|_| FormatError::Limit("too many 3mf entries".into()))?;
    out.extend_from_slice(&central);

    // End of central directory record
    out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // disk
    out.extend_from_slice(&0u16.to_le_bytes()); // cd disk
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment len
    Ok(out)
}

/// Write a [`TriMesh`] as a 3D Manufacturing Format (`.3mf`) package in millimetres.
pub fn write_3mf(m: &TriMesh) -> Result<Vec<u8>> {
    if m.vertices.is_empty() || m.triangles.is_empty() {
        return Err(FormatError::Invalid("cannot write an empty mesh".into()));
    }
    const CONTENT_TYPES: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
</Types>
"#;
    const RELS: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>
"#;
    let mut model = String::with_capacity(512 + m.vertices.len() * 48 + m.triangles.len() * 40);
    model.push_str(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n\
           <metadata name=\"Application\">GaussianCraft</metadata>\n\
           <resources>\n\
             <object id=\"1\" type=\"model\">\n\
               <mesh>\n\
                 <vertices>\n",
    );
    for v in &m.vertices {
        model.push_str(&format!(
            "          <vertex x=\"{:.6}\" y=\"{:.6}\" z=\"{:.6}\"/>\n",
            v[0], v[1], v[2]
        ));
    }
    model.push_str("        </vertices>\n        <triangles>\n");
    for &[a, b, c] in &m.triangles {
        model.push_str(&format!(
            "          <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>\n"
        ));
    }
    model.push_str(
        "        </triangles>\n\
               </mesh>\n\
             </object>\n\
           </resources>\n\
           <build>\n\
             <item objectid=\"1\"/>\n\
           </build>\n\
         </model>\n",
    );
    write_zip_store(&[
        ("[Content_Types].xml", CONTENT_TYPES),
        ("_rels/.rels", RELS),
        ("3D/3dmodel.model", model.as_bytes()),
    ])
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use splat_formats::synth::synthetic;

    #[test]
    fn box_mesh_is_watertight_with_exact_volume() {
        let b = BoxBounds {
            min: [0.0, 0.0, 0.0],
            max: [2.0, 3.0, 4.0],
            finite: 8,
        };
        let m = box_mesh(&b);
        let check = check_watertight(&m);
        assert!(check.watertight);
        assert_eq!(check.boundary_edges, 0);
        assert_eq!(check.non_manifold_edges, 0);
        assert!((check.signed_volume - 24.0).abs() < 1e-4);

        let stl = write_stl_binary(&m, "box").unwrap();
        assert_eq!(stl.len(), 84 + 12 * 50);
        assert!(!stl.starts_with(b"solid"));
        assert_eq!(u32::from_le_bytes(stl[80..84].try_into().unwrap()), 12);
    }

    #[test]
    fn open_mesh_fails_watertight_check() {
        let m = TriMesh {
            vertices: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            triangles: vec![[0, 1, 2]],
        };
        let check = check_watertight(&m);
        assert!(!check.watertight);
        assert_eq!(check.boundary_edges, 3);
    }

    #[test]
    fn surface_of_a_loose_cloud_is_watertight() {
        let mut s = synthetic(3000, 0, 9);
        s.opacities.fill(4.0);
        for resolution in [8, 32, 64] {
            let check = check_watertight(&voxel_surface(&s, resolution, 0.5, 1.0).unwrap());
            assert!(check.watertight, "{resolution}: {check:?}");
        }
    }

    #[test]
    fn voxel_surface_of_solid_cube_is_watertight_and_encodes_stl_and_glb() {
        let mut s = synthetic(27, 0, 1);
        s.opacities.fill(4.0);
        let mut k = 0;
        for x in 0..3 {
            for y in 0..3 {
                for z in 0..3 {
                    s.positions[k] = [x as f32 * 0.1, y as f32 * 0.1, z as f32 * 0.1];
                    k += 1;
                }
            }
        }
        let m = voxel_surface(&s, 16, 0.5, 10.0).unwrap();
        assert!(!m.triangles.is_empty());
        let check = check_watertight(&m);
        assert!(check.watertight, "{check:?}");
        assert!(check.signed_volume > 0.0);

        let stl = write_stl_binary(&m, "surface").unwrap();
        assert_eq!(stl.len(), 84 + m.triangles.len() * 50);

        let glb = write_glb_mesh(&m, "surface").unwrap();
        assert_eq!(&glb[0..4], b"glTF");

        let mf = write_3mf(&m).unwrap();
        assert_eq!(&mf[0..4], b"PK\x03\x04");
        let text = String::from_utf8_lossy(&mf);
        assert!(text.contains("3D/3dmodel.model"));
        assert!(text.contains("unit=\"millimeter\""));
        assert!(text.contains("<triangle v1="));
    }

    #[test]
    fn keep_largest_drops_detached_islands() {
        let mut s = synthetic(28, 0, 2);
        s.opacities.fill(4.0);
        let mut k = 0;
        for x in 0..3 {
            for y in 0..3 {
                for z in 0..3 {
                    s.positions[k] = [x as f32 * 0.05, y as f32 * 0.05, z as f32 * 0.05];
                    k += 1;
                }
            }
        }
        // One detached floating splat far from the 3x3x3 cluster.
        s.positions[27] = [1.0, 0.0, 0.0];
        let all = voxel_surface_filtered(&s, 16, 0.5, 1.0, false).unwrap();
        let single = voxel_surface_filtered(&s, 16, 0.5, 1.0, true).unwrap();
        assert!(single.triangles.len() < all.triangles.len());
        assert!(check_watertight(&single).watertight);

        let mut smoothed = single.clone();
        taubin_smooth(&mut smoothed, 4).unwrap();
        assert_eq!(smoothed.triangles.len(), single.triangles.len());
        assert!(check_watertight(&smoothed).watertight);
        assert!(smoothed.vertices != single.vertices);
        assert!(taubin_smooth(&mut smoothed, 99).is_err());
    }
}
