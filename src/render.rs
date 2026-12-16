use ab_glyph::FontArc;

use crate::config::Config;
use crate::content::{self, FieldPiece};
use crate::font::{self, LoadedFont};

pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    /// Premultiplied BGRA
    pub pixels: Vec<u8>,
}

pub fn render_screen(cfg: &Config, font: &LoadedFont, width: u32, height: u32) -> RgbaImage {
    let pieces = content::build_pieces(cfg);
    let mut img = RgbaImage {
        width,
        height,
        pixels: vec![0u8; (width as usize) * (height as usize) * 4],
    };
    if pieces.is_empty() || !cfg.enabled {
        return img;
    }
    paint_tiled(&mut img, cfg, &font.font, &pieces);
    img
}

pub fn render_preview(cfg: &Config, font: &LoadedFont, width: u32, height: u32) -> RgbaImage {
    let mut cfg = cfg.clone();
    cfg.enabled = true;
    render_screen(&cfg, font, width, height)
}

fn paint_tiled(img: &mut RgbaImage, cfg: &Config, font: &FontArc, pieces: &[FieldPiece]) {
    let opacity = cfg.layout.opacity.clamp(0.0, 1.0);
    let angle_rad = cfg.layout.angle.to_radians();
    let stamp = build_stamp(font, pieces, cfg.layout.field_gap, opacity);
    let (line_w, line_h) = (stamp.width as f32, stamp.height as f32);

    let step_x = (line_w + cfg.layout.col_gap).max(8.0);
    let step_y = (line_h + cfg.layout.row_gap).max(8.0);

    let diag = ((img.width as f32).hypot(img.height as f32) * 1.2).ceil() as i32;
    let cols = ((diag as f32 / step_x).ceil() as i32) + 2;
    let rows = ((diag as f32 / step_y).ceil() as i32) + 2;

    let cx = img.width as f32 * 0.5;
    let cy = img.height as f32 * 0.5;
    let cos_a = angle_rad.cos();
    let sin_a = angle_rad.sin();

    for row in -rows / 2..rows / 2 {
        let stagger = if row.rem_euclid(2) == 1 {
            cfg.layout.stagger * step_x
        } else {
            0.0
        };
        for col in -cols / 2..cols / 2 {
            let lx = col as f32 * step_x + stagger;
            let ly = row as f32 * step_y;
            let rx = lx * cos_a - ly * sin_a + cx - line_w * 0.5;
            let ry = lx * sin_a + ly * cos_a + cy - line_h * 0.5;
            blit_rotated(img, &stamp, rx, ry, angle_rad);
        }
    }
}

fn build_stamp(
    font: &FontArc,
    pieces: &[FieldPiece],
    field_gap: f32,
    opacity: f32,
) -> RgbaImage {
    let (gw, gh) = measure_group(font, pieces, field_gap);
    let pad = 4.0;
    let tw = (gw + pad * 2.0).ceil().max(1.0) as u32;
    let th = (gh + pad * 2.0).ceil().max(1.0) as u32;
    let mut pixels = vec![0u8; (tw as usize) * (th as usize) * 4];
    let mut pen = pad;
    for (i, p) in pieces.iter().enumerate() {
        if i > 0 {
            pen += field_gap;
        }
        font::draw_text_rgba(
            &mut pixels,
            tw as usize * 4,
            tw,
            th,
            font,
            &p.text,
            pen,
            pad,
            p.size,
            p.color,
            opacity,
        );
        let (pw, _) = font::measure_line(font, &p.text, p.size);
        pen += pw;
    }
    RgbaImage {
        width: tw,
        height: th,
        pixels,
    }
}

fn blit_rotated(img: &mut RgbaImage, stamp: &RgbaImage, x: f32, y: f32, angle: f32) {
    let cos_a = angle.cos();
    let sin_a = angle.sin();
    let cx = stamp.width as f32 * 0.5;
    let cy = stamp.height as f32 * 0.5;
    for ty in 0..stamp.height {
        for tx in 0..stamp.width {
            let i = (ty as usize * stamp.width as usize + tx as usize) * 4;
            if stamp.pixels[i + 3] == 0 {
                continue;
            }
            let lx = tx as f32 - cx;
            let ly = ty as f32 - cy;
            let dx = lx * cos_a - ly * sin_a + x + cx;
            let dy = lx * sin_a + ly * cos_a + y + cy;
            put_premul(img, dx.round() as i32, dy.round() as i32, &stamp.pixels[i..i + 4]);
        }
    }
}

fn measure_group(font: &FontArc, pieces: &[FieldPiece], field_gap: f32) -> (f32, f32) {
    let mut w = 0.0f32;
    let mut h = 0.0f32;
    for (i, p) in pieces.iter().enumerate() {
        let (pw, ph) = font::measure_line(font, &p.text, p.size);
        if i > 0 {
            w += field_gap;
        }
        w += pw;
        h = h.max(ph);
    }
    (w, h)
}

fn put_premul(img: &mut RgbaImage, x: i32, y: i32, src: &[u8]) {
    if x < 0 || y < 0 || x as u32 >= img.width || y as u32 >= img.height {
        return;
    }
    let i = (y as usize * img.width as usize + x as usize) * 4;
    // src-over with premultiplied
    let sa = src[3] as u16;
    if sa == 255 {
        img.pixels[i..i + 4].copy_from_slice(src);
        return;
    }
    if sa == 0 {
        return;
    }
    let inv = 255 - sa;
    for c in 0..4 {
        let d = img.pixels[i + c] as u16;
        let s = src[c] as u16;
        img.pixels[i + c] = ((s + (d * inv) / 255) as u8).min(255);
    }
}

pub fn to_png_rgba(img: &RgbaImage) -> Result<Vec<u8>, String> {
    // Convert premul BGRA -> straight RGBA for PNG
    let mut rgba = vec![0u8; img.pixels.len()];
    for i in 0..img.pixels.len() / 4 {
        let b = img.pixels[i * 4];
        let g = img.pixels[i * 4 + 1];
        let r = img.pixels[i * 4 + 2];
        let a = img.pixels[i * 4 + 3];
        if a == 0 {
            continue;
        }
        rgba[i * 4] = ((r as u16 * 255) / a as u16) as u8;
        rgba[i * 4 + 1] = ((g as u16 * 255) / a as u16) as u8;
        rgba[i * 4 + 2] = ((b as u16 * 255) / a as u16) as u8;
        rgba[i * 4 + 3] = a;
    }
    let mut out = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut out);
    use image::ImageEncoder;
    encoder
        .write_image(
            &rgba,
            img.width,
            img.height,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
    Ok(out)
}
