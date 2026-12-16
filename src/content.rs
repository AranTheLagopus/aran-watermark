use chrono::Local;

use crate::config::{Config, FieldKind};
use crate::mac;

#[derive(Debug, Clone)]
pub struct FieldPiece {
    pub text: String,
    pub size: f32,
    pub color: (u8, u8, u8),
}

pub fn build_pieces(cfg: &Config) -> Vec<FieldPiece> {
    let mut pieces = Vec::new();
    for kind in &cfg.order {
        match kind {
            FieldKind::Time if cfg.time.enabled => {
                let now = Local::now();
                let text = now.format(&cfg.time.format).to_string();
                pieces.push(FieldPiece {
                    text,
                    size: cfg.time.size.unwrap_or(cfg.font.size),
                    color: cfg.time.color.unwrap_or(cfg.font.color),
                });
            }
            FieldKind::Text if cfg.text.enabled && !cfg.text.text.is_empty() => {
                pieces.push(FieldPiece {
                    text: cfg.text.text.clone(),
                    size: cfg.text.size.unwrap_or(cfg.font.size),
                    color: cfg.text.color.unwrap_or(cfg.font.color),
                });
            }
            FieldKind::Mac if cfg.mac.enabled => {
                if let Some(text) = mac::format_mac(&cfg.mac) {
                    pieces.push(FieldPiece {
                        text,
                        size: cfg.mac.size.unwrap_or(cfg.font.size),
                        color: cfg.mac.color.unwrap_or(cfg.font.color),
                    });
                }
            }
            _ => {}
        }
    }
    pieces
}

pub fn join_preview(pieces: &[FieldPiece], field_gap: f32) -> String {
    let _ = field_gap;
    pieces
        .iter()
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>()
        .join("  ")
}
