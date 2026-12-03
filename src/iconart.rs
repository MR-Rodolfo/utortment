#![allow(dead_code)]
//! Icono de la app dibujado por código (sin archivos binarios): un globo sobre fondo degradado.
//! Se usa en tiempo de ejecución (ventana) y en build.rs (icono del .exe).

/// Devuelve una imagen RGBA de `size` x `size`.
pub fn render(size: u32) -> Vec<u8> {
    const SS: u32 = 3; // supersampling para bordes suaves
    let mut out = vec![0u8; (size * size * 4) as usize];
    let n = (SS * SS) as f32;

    for py in 0..size {
        for px in 0..size {
            let (mut sr, mut sg, mut sb, mut sa) = (0f32, 0f32, 0f32, 0f32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let u = (px as f32 + (sx as f32 + 0.5) / SS as f32) / size as f32;
                    let v = (py as f32 + (sy as f32 + 0.5) / SS as f32) / size as f32;
                    if !in_round_rect(u, v) {
                        continue;
                    }
                    let (r, g, b) = if in_glyph(u, v) {
                        (255.0, 255.0, 255.0)
                    } else {
                        let t = (u + v) / 2.0;
                        (
                            124.0 + (14.0 - 124.0) * t,
                            108.0 + (165.0 - 108.0) * t,
                            255.0 + (233.0 - 255.0) * t,
                        )
                    };
                    sr += r;
                    sg += g;
                    sb += b;
                    sa += 1.0;
                }
            }
            let i = ((py * size + px) * 4) as usize;
            if sa > 0.0 {
                out[i] = (sr / sa) as u8;
                out[i + 1] = (sg / sa) as u8;
                out[i + 2] = (sb / sa) as u8;
                out[i + 3] = (255.0 * sa / n) as u8;
            }
        }
    }
    out
}

fn in_round_rect(u: f32, v: f32) -> bool {
    let r = 0.22f32;
    let half = 0.48f32;
    let dx = ((u - 0.5).abs() - (half - r)).max(0.0);
    let dy = ((v - 0.5).abs() - (half - r)).max(0.0);
    (dx * dx + dy * dy).sqrt() <= r
}

/// Globo: aro, meridiano central, ecuador y elipse.
fn in_glyph(u: f32, v: f32) -> bool {
    let dx = u - 0.5;
    let dy = v - 0.5;
    let d = (dx * dx + dy * dy).sqrt();
    let inside = d < 0.28;
    let ring = (d - 0.28).abs() < 0.03;
    let vline = inside && dx.abs() < 0.017;
    let hline = inside && dy.abs() < 0.017;
    let e = ((dx / 0.13).powi(2) + (dy / 0.28).powi(2)).sqrt();
    let ell = inside && (e - 1.0).abs() < 0.1;
    ring || vline || hline || ell
}

/// Construye un archivo .ico con varios tamaños (imágenes BMP de 32 bits).
pub fn make_ico(sizes: &[u32]) -> Vec<u8> {
    let mut images: Vec<Vec<u8>> = Vec::new();
    for &s in sizes {
        let rgba = render(s);
        let mut d: Vec<u8> = Vec::new();
        d.extend(40u32.to_le_bytes());
        d.extend((s as i32).to_le_bytes());
        d.extend(((s * 2) as i32).to_le_bytes());
        d.extend(1u16.to_le_bytes());
        d.extend(32u16.to_le_bytes());
        d.extend(0u32.to_le_bytes()); // BI_RGB
        d.extend(0u32.to_le_bytes()); // tamaño de imagen
        d.extend(0u32.to_le_bytes());
        d.extend(0u32.to_le_bytes());
        d.extend(0u32.to_le_bytes());
        d.extend(0u32.to_le_bytes());
        for y in (0..s).rev() {
            for x in 0..s {
                let i = ((y * s + x) * 4) as usize;
                d.extend([rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
            }
        }
        let mask_row = (s + 31) / 32 * 4;
        d.extend(std::iter::repeat(0u8).take((mask_row * s) as usize));
        images.push(d);
    }

    let mut ico: Vec<u8> = Vec::new();
    ico.extend(0u16.to_le_bytes());
    ico.extend(1u16.to_le_bytes());
    ico.extend((sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (i, &s) in sizes.iter().enumerate() {
        ico.push(if s >= 256 { 0 } else { s as u8 });
        ico.push(if s >= 256 { 0 } else { s as u8 });
        ico.push(0);
        ico.push(0);
        ico.extend(1u16.to_le_bytes());
        ico.extend(32u16.to_le_bytes());
        ico.extend((images[i].len() as u32).to_le_bytes());
        ico.extend(offset.to_le_bytes());
        offset += images[i].len() as u32;
    }
    for img in images {
        ico.extend(img);
    }
    ico
}
