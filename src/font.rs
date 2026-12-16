use ab_glyph::{Font, FontArc, FontVec, PxScale, ScaleFont};
use once_cell::sync::OnceCell;

static FONT_DB: OnceCell<fontdb::Database> = OnceCell::new();

pub struct LoadedFont {
    pub font: FontArc,
    pub family: String,
}

pub fn load_font(preferred: &str) -> Result<LoadedFont, String> {
    let db = FONT_DB.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        db
    });

    let query_families: Vec<&str> = if preferred.eq_ignore_ascii_case("auto") || preferred.is_empty()
    {
        vec![
            "Microsoft YaHei UI",
            "Microsoft YaHei",
            "微软雅黑",
            "SimHei",
            "SimSun",
            "Noto Sans CJK SC",
            "Source Han Sans SC",
            "Segoe UI",
            "Arial",
        ]
    } else {
        vec![preferred]
    };

    for family in query_families {
        let query = fontdb::Query {
            families: &[fontdb::Family::Name(family)],
            weight: fontdb::Weight::NORMAL,
            stretch: fontdb::Stretch::Normal,
            style: fontdb::Style::Normal,
        };
        if let Some(id) = db.query(&query) {
            if let Some(face) = db.face(id) {
                if let Some(bytes) = face_bytes(db, id) {
                    let font = FontVec::try_from_vec(bytes)
                        .map_err(|e| format!("解析字体失败: {e:?}"))?;
                    let font = FontArc::new(font);
                    let name = db
                        .face(id)
                        .and_then(|f| f.families.first().map(|(n, _)| n.clone()))
                        .unwrap_or_else(|| family.to_string());
                    let _ = face;
                    return Ok(LoadedFont {
                        font,
                        family: name,
                    });
                }
            }
        }
    }

    Err("未找到可用字体（请安装中文字体，如微软雅黑）".into())
}

fn face_bytes(db: &fontdb::Database, id: fontdb::ID) -> Option<Vec<u8>> {
    let mut out = None;
    db.with_face_data(id, |data, _index| {
        out = Some(data.to_vec());
    });
    out
}

pub fn measure_line(font: &FontArc, text: &str, size: f32) -> (f32, f32) {
    let scale = PxScale::from(size);
    let scaled = font.as_scaled(scale);
    let mut width = 0.0f32;
    for ch in text.chars() {
        let id = font.glyph_id(ch);
        width += scaled.h_advance(id);
    }
    let height = scaled.height();
    (width, height)
}

pub fn draw_text_rgba(
    buf: &mut [u8],
    stride: usize,
    width: u32,
    height: u32,
    font: &FontArc,
    text: &str,
    x: f32,
    y: f32,
    size: f32,
    color: (u8, u8, u8),
    opacity: f32,
) {
    let scale = PxScale::from(size);
    let scaled = font.as_scaled(scale);
    let baseline = y + scaled.ascent();
    let mut pen_x = x;
    let alpha_mul = opacity.clamp(0.0, 1.0);

    for ch in text.chars() {
        let glyph = font.glyph_id(ch).with_scale_and_position(scale, ab_glyph::point(pen_x, baseline));
        pen_x += scaled.h_advance(font.glyph_id(ch));
        if let Some(outlined) = font.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();
            outlined.draw(|gx, gy, cov| {
                let px = bounds.min.x as i32 + gx as i32;
                let py = bounds.min.y as i32 + gy as i32;
                if px < 0 || py < 0 || px as u32 >= width || py as u32 >= height {
                    return;
                }
                let a = (cov * alpha_mul * 255.0).round().clamp(0.0, 255.0) as u8;
                if a == 0 {
                    return;
                }
                let i = py as usize * stride + px as usize * 4;
                // premul BGRA for UpdateLayeredWindow
                let (r, g, b) = color;
                let pa = a as u16;
                buf[i] = ((b as u16 * pa) / 255) as u8;
                buf[i + 1] = ((g as u16 * pa) / 255) as u8;
                buf[i + 2] = ((r as u16 * pa) / 255) as u8;
                buf[i + 3] = a;
            });
        }
    }
}
