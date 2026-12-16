use std::fs;
use std::path::{Path, PathBuf};

use ini::Ini;

#[derive(Debug, Clone)]
pub struct Config {
    pub enabled: bool,
    pub order: Vec<FieldKind>,
    pub monitors: String,
    pub hotkey: String,
    pub render_mode: String,
    pub tick_seconds: TickSeconds,
    pub layout: Layout,
    pub font: FontCfg,
    pub time: TimeField,
    pub mac: MacField,
    pub text: TextField,
    pub path: PathBuf,
    pub profile_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Time,
    Text,
    Mac,
}

#[derive(Debug, Clone)]
pub enum TickSeconds {
    Auto,
    Sec(u64),
}

#[derive(Debug, Clone)]
pub struct Layout {
    pub angle: f32,
    pub opacity: f32,
    pub field_gap: f32,
    pub col_gap: f32,
    pub row_gap: f32,
    pub stagger: f32,
    pub shape_threshold: f32,
}

#[derive(Debug, Clone)]
pub struct FontCfg {
    pub default: String,
    pub size: f32,
    pub color: (u8, u8, u8),
    pub bold: bool,
}

#[derive(Debug, Clone)]
pub struct TimeField {
    pub enabled: bool,
    pub format: String,
    pub size: Option<f32>,
    pub color: Option<(u8, u8, u8)>,
}

#[derive(Debug, Clone)]
pub struct MacField {
    pub enabled: bool,
    pub interface: String,
    pub mac_style: String,
    pub mac_uppercase: bool,
    pub show_interface: bool,
    pub size: Option<f32>,
    pub color: Option<(u8, u8, u8)>,
}

#[derive(Debug, Clone)]
pub struct TextField {
    pub enabled: bool,
    pub text: String,
    pub size: Option<f32>,
    pub color: Option<(u8, u8, u8)>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            order: vec![FieldKind::Time, FieldKind::Text, FieldKind::Mac],
            monitors: "all".into(),
            hotkey: "ctrl+alt+w".into(),
            render_mode: "auto".into(),
            tick_seconds: TickSeconds::Auto,
            layout: Layout {
                angle: 45.0,
                opacity: 0.20,
                field_gap: 50.0,
                col_gap: 48.0,
                row_gap: 90.0,
                stagger: 0.55,
                shape_threshold: 0.30,
            },
            font: FontCfg {
                default: "auto".into(),
                size: 65.0,
                color: (0xC9, 0x4B, 0x4B),
                bold: false,
            },
            time: TimeField {
                enabled: true,
                format: "%Y-%m-%d %H:%M".into(),
                size: Some(65.0),
                color: Some((0xC9, 0x4B, 0x4B)),
            },
            mac: MacField {
                enabled: true,
                interface: "auto".into(),
                mac_style: "dash".into(),
                mac_uppercase: true,
                show_interface: false,
                size: Some(65.0),
                color: Some((0xC9, 0x4B, 0x4B)),
            },
            text: TextField {
                enabled: true,
                text: "内部资料".into(),
                size: Some(65.0),
                color: Some((0xC9, 0x4B, 0x4B)),
            },
            path: PathBuf::new(),
            profile_name: "默认方案".into(),
        }
    }
}

pub fn config_root() -> PathBuf {
    if let Ok(p) = std::env::var("WATERMARK_CONFIG_DIR") {
        return PathBuf::from(p);
    }
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("fullscreen-watermark")
}

pub fn profiles_dir() -> PathBuf {
    config_root().join("profiles")
}

pub fn active_path() -> PathBuf {
    config_root().join("active")
}

pub fn active_profile_name() -> String {
    fs::read_to_string(active_path())
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "默认方案".into())
}

pub fn profile_path(name: &str) -> PathBuf {
    profiles_dir().join(format!("{name}.ini"))
}

pub fn load_active() -> Result<Config, String> {
    if let Ok(p) = std::env::var("WATERMARK_CONFIG") {
        return load_file(Path::new(&p), "(env)");
    }
    let name = active_profile_name();
    let path = profile_path(&name);
    if !path.exists() {
        return Err(format!(
            "方案不存在: {}（请先执行 watermark init，或把默认配置拷到 {:?}）",
            name,
            config_root()
        ));
    }
    load_file(&path, &name)
}

pub fn load_file(path: &Path, profile_name: &str) -> Result<Config, String> {
    let ini = Ini::load_from_file(path).map_err(|e| format!("读配置失败 {}: {e}", path.display()))?;
    let mut cfg = Config::default();
    cfg.path = path.to_path_buf();
    cfg.profile_name = profile_name.to_string();

    if let Some(sec) = ini.section(Some("general")) {
        if let Some(v) = sec.get("enabled") {
            cfg.enabled = parse_bool(v);
        }
        if let Some(v) = sec.get("order") {
            cfg.order = parse_order(v);
        }
        if let Some(v) = sec.get("monitors") {
            cfg.monitors = v.to_string();
        }
        if let Some(v) = sec.get("hotkey") {
            cfg.hotkey = v.to_string();
        }
        if let Some(v) = sec.get("render_mode") {
            cfg.render_mode = v.to_string();
        }
        if let Some(v) = sec.get("tick_seconds") {
            cfg.tick_seconds = if v.eq_ignore_ascii_case("auto") {
                TickSeconds::Auto
            } else {
                TickSeconds::Sec(v.parse().unwrap_or(60))
            };
        }
    }

    if let Some(sec) = ini.section(Some("layout")) {
        if let Some(v) = sec.get("angle") {
            cfg.layout.angle = v.parse().unwrap_or(cfg.layout.angle);
        }
        if let Some(v) = sec.get("opacity") {
            cfg.layout.opacity = v.parse().unwrap_or(cfg.layout.opacity);
        }
        if let Some(v) = sec.get("field_gap") {
            cfg.layout.field_gap = v.parse().unwrap_or(cfg.layout.field_gap);
        }
        if let Some(v) = sec.get("col_gap") {
            cfg.layout.col_gap = v.parse().unwrap_or(cfg.layout.col_gap);
        }
        if let Some(v) = sec.get("row_gap") {
            cfg.layout.row_gap = v.parse().unwrap_or(cfg.layout.row_gap);
        }
        if let Some(v) = sec.get("stagger") {
            cfg.layout.stagger = v.parse().unwrap_or(cfg.layout.stagger);
        }
        if let Some(v) = sec.get("shape_threshold") {
            cfg.layout.shape_threshold = v.parse().unwrap_or(cfg.layout.shape_threshold);
        }
    }

    if let Some(sec) = ini.section(Some("font")) {
        if let Some(v) = sec.get("default") {
            cfg.font.default = v.to_string();
        }
        if let Some(v) = sec.get("size") {
            cfg.font.size = v.parse().unwrap_or(cfg.font.size);
        }
        if let Some(v) = sec.get("color") {
            cfg.font.color = parse_color(v).unwrap_or(cfg.font.color);
        }
        if let Some(v) = sec.get("bold") {
            cfg.font.bold = parse_bool(v);
        }
    }

    if let Some(sec) = ini.section(Some("field.time")) {
        if let Some(v) = sec.get("enabled") {
            cfg.time.enabled = parse_bool(v);
        }
        if let Some(v) = sec.get("format") {
            cfg.time.format = strip_quotes(v);
        }
        if let Some(v) = sec.get("size") {
            cfg.time.size = v.parse().ok();
        }
        if let Some(v) = sec.get("color") {
            cfg.time.color = parse_color(v);
        }
    }

    if let Some(sec) = ini.section(Some("field.mac")) {
        if let Some(v) = sec.get("enabled") {
            cfg.mac.enabled = parse_bool(v);
        }
        if let Some(v) = sec.get("interface") {
            cfg.mac.interface = v.to_string();
        }
        if let Some(v) = sec.get("mac_style") {
            cfg.mac.mac_style = v.to_string();
        }
        if let Some(v) = sec.get("mac_uppercase") {
            cfg.mac.mac_uppercase = parse_bool(v);
        }
        if let Some(v) = sec.get("show_interface") {
            cfg.mac.show_interface = parse_bool(v);
        }
        if let Some(v) = sec.get("size") {
            cfg.mac.size = v.parse().ok();
        }
        if let Some(v) = sec.get("color") {
            cfg.mac.color = parse_color(v);
        }
    }

    if let Some(sec) = ini.section(Some("field.text")) {
        if let Some(v) = sec.get("enabled") {
            cfg.text.enabled = parse_bool(v);
        }
        if let Some(v) = sec.get("text") {
            cfg.text.text = strip_quotes(v);
        }
        if let Some(v) = sec.get("size") {
            cfg.text.size = v.parse().ok();
        }
        if let Some(v) = sec.get("color") {
            cfg.text.color = parse_color(v);
        }
    }

    Ok(cfg)
}

pub fn save_file(cfg: &Config, path: &Path) -> Result<(), String> {
    let mut ini = Ini::new();
    {
        let mut sec = ini.with_section(Some("general"));
        sec.set("enabled", if cfg.enabled { "true" } else { "false" })
            .set(
                "order",
                cfg.order
                    .iter()
                    .map(|k| match k {
                        FieldKind::Time => "time",
                        FieldKind::Text => "text",
                        FieldKind::Mac => "mac",
                    })
                    .collect::<Vec<_>>()
                    .join(", "),
            )
            .set("monitors", &cfg.monitors)
            .set("hotkey", &cfg.hotkey)
            .set("render_mode", &cfg.render_mode)
            .set(
                "tick_seconds",
                match cfg.tick_seconds {
                    TickSeconds::Auto => "auto".into(),
                    TickSeconds::Sec(n) => n.to_string(),
                },
            );
    }
    {
        let mut sec = ini.with_section(Some("layout"));
        sec.set("angle", cfg.layout.angle.to_string())
            .set("opacity", format!("{:.2}", cfg.layout.opacity))
            .set("field_gap", cfg.layout.field_gap.to_string())
            .set("col_gap", cfg.layout.col_gap.to_string())
            .set("row_gap", cfg.layout.row_gap.to_string())
            .set("stagger", format!("{:.2}", cfg.layout.stagger))
            .set(
                "shape_threshold",
                format!("{:.2}", cfg.layout.shape_threshold),
            );
    }
    {
        let mut sec = ini.with_section(Some("font"));
        sec.set("default", &cfg.font.default)
            .set("size", cfg.font.size.to_string())
            .set("color", format_color(cfg.font.color))
            .set("bold", if cfg.font.bold { "true" } else { "false" });
    }
    {
        let mut sec = ini.with_section(Some("field.time"));
        sec.set("enabled", bool_str(cfg.time.enabled))
            .set("format", format!("\"{}\"", cfg.time.format))
            .set(
                "size",
                cfg.time.size.unwrap_or(cfg.font.size).to_string(),
            )
            .set(
                "color",
                format_color(cfg.time.color.unwrap_or(cfg.font.color)),
            );
    }
    {
        let mut sec = ini.with_section(Some("field.mac"));
        sec.set("enabled", bool_str(cfg.mac.enabled))
            .set("interface", &cfg.mac.interface)
            .set("mac_style", &cfg.mac.mac_style)
            .set("mac_uppercase", bool_str(cfg.mac.mac_uppercase))
            .set("show_interface", bool_str(cfg.mac.show_interface))
            .set("size", cfg.mac.size.unwrap_or(cfg.font.size).to_string())
            .set(
                "color",
                format_color(cfg.mac.color.unwrap_or(cfg.font.color)),
            );
    }
    {
        let mut sec = ini.with_section(Some("field.text"));
        sec.set("enabled", bool_str(cfg.text.enabled))
            .set("text", format!("\"{}\"", cfg.text.text))
            .set(
                "size",
                cfg.text.size.unwrap_or(cfg.font.size).to_string(),
            )
            .set(
                "color",
                format_color(cfg.text.color.unwrap_or(cfg.font.color)),
            );
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    ini.write_to_file(path).map_err(|e| e.to_string())
}

pub fn init_config(force: bool, dry_run: bool) -> Result<(), String> {
    let root = config_root();
    let profiles = profiles_dir();
    let active = active_path();
    let def = profile_path("默认方案");

    if dry_run {
        println!("[dry-run] mkdir {}", root.display());
        println!("[dry-run] mkdir {}", profiles.display());
        println!("[dry-run] write {}", active.display());
        println!("[dry-run] write {}", def.display());
        return Ok(());
    }

    fs::create_dir_all(&profiles).map_err(|e| e.to_string())?;
    if def.exists() && !force {
        return Err("默认方案已存在，加 --force 才会覆盖".into());
    }
    let cfg = Config::default();
    save_file(&cfg, &def)?;
    fs::write(&active, "默认方案\n").map_err(|e| e.to_string())?;
    println!("[watermark] 已初始化 {}", root.display());
    Ok(())
}

pub fn list_profiles() -> Result<Vec<String>, String> {
    let dir = profiles_dir();
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut names = Vec::new();
    for ent in fs::read_dir(&dir).map_err(|e| e.to_string())? {
        let ent = ent.map_err(|e| e.to_string())?;
        let p = ent.path();
        if p.extension().and_then(|e| e.to_str()) == Some("ini") {
            if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                names.push(stem.to_string());
            }
        }
    }
    names.sort();
    Ok(names)
}

pub fn use_profile(name: &str) -> Result<(), String> {
    let path = profile_path(name);
    if !path.exists() {
        return Err(format!("方案不存在: {name}"));
    }
    fs::create_dir_all(config_root()).map_err(|e| e.to_string())?;
    fs::write(active_path(), format!("{name}\n")).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn seed_from_bundle(bundle_dir: &Path) -> Result<(), String> {
    let src = bundle_dir.join("默认配置");
    if !src.exists() {
        return Err("包内没有 默认配置/".into());
    }
    let dst = config_root();
    copy_dir(&src, &dst)?;
    println!("[watermark] 已写入配置到 {}", dst.display());
    Ok(())
}

fn copy_dir(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for ent in fs::read_dir(src).map_err(|e| e.to_string())? {
        let ent = ent.map_err(|e| e.to_string())?;
        let from = ent.path();
        let to = dst.join(ent.file_name());
        if from.is_dir() {
            copy_dir(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn parse_bool(s: &str) -> bool {
    matches!(
        s.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn bool_str(v: bool) -> &'static str {
    if v { "true" } else { "false" }
}

fn strip_quotes(s: &str) -> String {
    let t = s.trim();
    if (t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')) {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

fn parse_order(s: &str) -> Vec<FieldKind> {
    let mut out = Vec::new();
    for part in s.split(',') {
        match part.trim().to_ascii_lowercase().as_str() {
            "time" => out.push(FieldKind::Time),
            "text" => out.push(FieldKind::Text),
            "mac" => out.push(FieldKind::Mac),
            _ => {}
        }
    }
    if out.is_empty() {
        vec![FieldKind::Time, FieldKind::Text, FieldKind::Mac]
    } else {
        out
    }
}

fn parse_color(s: &str) -> Option<(u8, u8, u8)> {
    let t = s.trim().trim_start_matches('#');
    if t.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&t[0..2], 16).ok()?;
    let g = u8::from_str_radix(&t[2..4], 16).ok()?;
    let b = u8::from_str_radix(&t[4..6], 16).ok()?;
    Some((r, g, b))
}

fn format_color((r, g, b): (u8, u8, u8)) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

pub fn tick_interval_secs(cfg: &Config) -> u64 {
    match cfg.tick_seconds {
        TickSeconds::Sec(n) => n.max(1),
        TickSeconds::Auto => {
            // 含时间字段时按分钟刷新
            if cfg.time.enabled && cfg.order.contains(&FieldKind::Time) {
                30
            } else {
                300
            }
        }
    }
}
