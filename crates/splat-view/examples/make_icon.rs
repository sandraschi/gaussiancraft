//! Draws the GaussianCraft icon: six soft coloured splats around a bright one.
//!
//! `cargo run -p splat-view --example make_icon -- assets` writes `icon.png`
//! (256 px) and `icon.ico` (16 to 256 px). Our own drawing, made only here.

use splat_view::Image;

type Rgb = [f32; 3];

const PETALS: [Rgb; 6] = [
    [0.96, 0.33, 0.30],
    [0.98, 0.66, 0.20],
    [0.45, 0.80, 0.36],
    [0.16, 0.74, 0.77],
    [0.30, 0.47, 0.95],
    [0.76, 0.38, 0.90],
];

/// Colour of one point; `x` and `y` run from -1 to 1.
fn sample(x: f32, y: f32) -> [f32; 4] {
    // A rounded square.
    let (qx, qy) = ((x.abs() - 0.70).max(0.0), (y.abs() - 0.70).max(0.0));
    if qx.hypot(qy) > 0.28 {
        return [0.0; 4];
    }
    let mut c = [0.055, 0.075, 0.13].map(|v: f32| v * (1.25 - 0.35 * y));
    for (i, petal) in PETALS.iter().enumerate() {
        let a = (i as f32 + 0.25) / 6.0 * std::f32::consts::TAU;
        let along = x * a.cos() + y * a.sin() - 0.44;
        let across = -x * a.sin() + y * a.cos();
        let d = (along / 0.23).powi(2) + (across / 0.145).powi(2);
        let cover = (1.35 * (-0.5 * d).exp()).min(0.96);
        for k in 0..3 {
            c[k] += (petal[k] - c[k]) * cover;
        }
    }
    let cover = (1.4 * (-(x * x + y * y) / (2.0 * 0.13 * 0.13)).exp()).min(1.0);
    for (v, w) in c.iter_mut().zip([1.0, 0.97, 0.88]) {
        *v += (w - *v) * cover;
    }
    [c[0], c[1], c[2], 1.0]
}

fn icon(size: u32) -> Image {
    const SUB: u32 = 6;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    let at = |p: u32, s: u32| ((p * SUB + s) as f32 + 0.5) / (size * SUB) as f32 * 2.0 - 1.0;
    for py in 0..size {
        for px in 0..size {
            let mut sum = [0.0f32; 4];
            for s in 0..SUB * SUB {
                let v = sample(at(px, s % SUB), at(py, s / SUB));
                for (a, b) in sum.iter_mut().zip(v) {
                    *a += b;
                }
            }
            let cover = sum[3].max(1.0);
            for v in &sum[..3] {
                rgba.push((v / cover * 255.0).round().clamp(0.0, 255.0) as u8);
            }
            rgba.push((sum[3] / (SUB * SUB) as f32 * 255.0).round() as u8);
        }
    }
    Image {
        width: size,
        height: size,
        rgba,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).ok_or("give the assets folder")?);
    std::fs::create_dir_all(&dir)?;
    let mut entries = Vec::new();
    let mut images = Vec::new();
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    for size in sizes {
        let png = icon(size).to_png()?;
        if size == 256 {
            std::fs::write(dir.join("icon.png"), &png)?;
        }
        // 0 stands for 256 in an icon file.
        let side = u8::try_from(size).unwrap_or(0);
        let offset = 6 + 16 * sizes.len() + images.len();
        entries.extend_from_slice(&[side, side, 0, 0, 1, 0, 32, 0]);
        entries.extend_from_slice(&u32::try_from(png.len())?.to_le_bytes());
        entries.extend_from_slice(&u32::try_from(offset)?.to_le_bytes());
        images.extend_from_slice(&png);
    }
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    ico.extend(entries);
    ico.extend(images);
    std::fs::write(dir.join("icon.ico"), ico)?;
    Ok(())
}
