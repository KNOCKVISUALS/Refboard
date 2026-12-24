//! The parts of DESIGN.md that a program can check.

use crate::theme::THEMES;
use std::path::Path;

/// Words and marks that never belong in interface text.
const BANNED: &[&str] = &[
    "elevate", "supercharge", "unleash", "unlock your", "empower", "seamless", "effortless", "streamline", "not just",
    "oops", "magic", "\u{2014}", "\u{00B7}", "\u{2728}",
];

/// String literals of a source file, up to its tests, without the comments.
fn literals(src: &str) -> Vec<String> {
    let src = src.split("#[cfg(test)]").next().unwrap_or("");
    let mut out = Vec::new();
    for line in src.lines().filter(|l| !l.trim_start().starts_with("//")) {
        let mut rest = line;
        while let Some(a) = rest.find('"') {
            let body = &rest[a + 1..];
            let mut end = None;
            let mut esc = false;
            for (i, c) in body.char_indices() {
                match c {
                    _ if esc => esc = false,
                    '\\' => esc = true,
                    '"' => {
                        end = Some(i);
                        break;
                    }
                    _ => {}
                }
            }
            let Some(e) = end else { break };
            out.push(body[..e].to_string());
            rest = &body[e + 1..];
        }
    }
    out
}

fn is_emoji(c: char) -> bool {
    matches!(c as u32, 0x1F300..=0x1FAFF | 0x2600..=0x27BF)
}

#[test]
fn design_rules_interface_text() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut bad = Vec::new();
    let mut seen = 0;
    for dir in [root.clone(), root.join("app")] {
        for f in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
            let name = f.file_name().unwrap().to_string_lossy().into_owned();
            if !name.ends_with(".rs") || name == "tests.rs" || name == "design_rules.rs" {
                continue;
            }
            for s in literals(&std::fs::read_to_string(&f).unwrap()) {
                seen += 1;
                let low = s.to_lowercase();
                if BANNED.iter().any(|b| low.contains(b)) || s.chars().any(is_emoji) {
                    bad.push(format!("{name}: {s:?}"));
                }
            }
        }
    }
    assert!(seen > 500, "the scan found only {seen} strings");
    assert!(bad.is_empty(), "banned by DESIGN.md:\n{}", bad.join("\n"));
}

#[test]
fn design_rules_house_theme() {
    let t = &THEMES[0];
    for (name, c) in [("chrome", t.chrome), ("elevated", t.elevated), ("well", t.well), ("button", t.button)] {
        assert!(c.r() == c.g() && c.g() == c.b(), "{name} is tinted: {c:?}");
        assert!(c.r() >= 0x20, "{name} is near black");
    }
    assert!(t.accent.g() > t.accent.b(), "the accent is purple or blue");
}
