//! Keeps `tokens.rs` in sync with the design export (`tokens.json`).
//! Fails when the export changes: rerun `python3 scripts/gen-kit-tokens.py`.

use iced::Color;
use serde_json::Value;

use super::tokens::{CAL_TOKENS, CALENDAR_PALETTE, DARK, LIGHT, fields};

fn parse(hex: &str) -> Color {
    let h = hex.trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).expect("hex color");
    match h.len() {
        6 => Color::from_rgb8((v >> 16) as u8, (v >> 8) as u8, v as u8),
        8 => Color::from_rgba8(
            (v >> 24) as u8,
            (v >> 16) as u8,
            (v >> 8) as u8,
            (v & 0xff) as f32 / 255.0,
        ),
        n => panic!("unexpected color length {n}: {hex}"),
    }
}

fn export() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/design/v1/ds/primer/tokens.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("tokens.json")).expect("valid json")
}

fn lookup<'a>(doc: &'a Value, name: &str) -> &'a Value {
    doc["color"]["tokens"]
        .as_array()
        .expect("tokens array")
        .iter()
        .find(|t| t["name"] == name)
        .unwrap_or_else(|| panic!("token {name} missing from export"))
}

fn same(a: Color, b: Color) -> bool {
    (a.r - b.r).abs() < 1e-3
        && (a.g - b.g).abs() < 1e-3
        && (a.b - b.b).abs() < 1e-3
        && (a.a - b.a).abs() < 1e-3
}

#[test]
fn matches_export() {
    let doc = export();
    for (theme, tokens) in [("light", &LIGHT), ("dark", &DARK)] {
        for (name, color) in fields(tokens) {
            let want = parse(lookup(&doc, name)["value"][theme].as_str().expect("string"));
            assert!(same(color, want), "{name} ({theme}): {color:?} != {want:?}");
        }
    }
}

#[test]
fn calendar_palette_matches_export_light_values() {
    let doc = export();
    for (name, color) in CAL_TOKENS.iter().zip(CALENDAR_PALETTE) {
        let want = parse(
            lookup(&doc, name)["value"]["light"]
                .as_str()
                .expect("string"),
        );
        assert!(same(color, want), "{name}");
    }
}

#[test]
fn overlay_and_shadow_follow_dayflow_css() {
    assert!(same(LIGHT.overlay, LIGHT.bg_default));
    assert!(same(DARK.overlay, DARK.bg_muted));
    // Largest layer of shadow-floating-small.
    assert!(same(LIGHT.shadow, parse("#25292e1f")));
    assert!(same(DARK.shadow, parse("#01040966")));
}
