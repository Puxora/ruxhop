//! Filenames are single leaf names, never paths. Keep a legacy alias in the
//! offer for peers that only accept visible names up to 190 UTF-8 bytes.
use crate::{FileInfo, Request};

const MAX_BYTES: usize = 240; // leave room for " (999)" when publishing
const LEGACY_BYTES: usize = 190;

fn invalid(c: char) -> bool {
    c.is_control()
        || r#"\/:*?"<>|"#.contains(c)
        || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{061c}' | '\u{200e}' | '\u{200f}')
}

fn reserved(name: &str) -> bool {
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    matches!(
        base.as_str(),
        "NUL" | "AUX" | "PRN" | "CON" | "CONIN$" | "CONOUT$"
    ) || (base.chars().count() == 4
        && (base.starts_with("COM") || base.starts_with("LPT"))
        && base.ends_with(|c: char| c.is_ascii_digit() || "¹²³".contains(c)))
}

fn shorten(name: &str, max: usize) -> String {
    if name.len() <= max {
        return name.to_owned();
    }
    let extension = name
        .rfind('.')
        .filter(|i| *i > 0 && name.len() - *i <= max - 8)
        .map(|i| &name[i..])
        .unwrap_or_default();
    let end = name.floor_char_boundary(max - extension.len() - 3);
    format!("{}…{}", name[..end].trim_end_matches(['.', ' ']), extension)
}

pub fn portable_name(input: &str) -> String {
    let mut name: String = input
        .trim()
        .chars()
        .map(|c| if invalid(c) { '_' } else { c })
        .collect();
    name.truncate(name.trim_end_matches(['.', ' ']).len());
    if name.is_empty()
        || input
            .chars()
            .all(|c| invalid(c) || c.is_whitespace() || c == '.')
    {
        return "file".to_owned();
    }
    // Keep ordinary dotfiles such as .env. Protect internal partial files.
    if name.starts_with("..")
        || name.to_ascii_lowercase().starts_with(".ruxhop-")
        || reserved(&name)
    {
        name.insert(0, '_');
    }
    shorten(&name, MAX_BYTES)
}

fn legacy_name(name: &str) -> String {
    if name.starts_with('.') {
        shorten(&format!("_{name}"), LEGACY_BYTES)
    } else {
        shorten(name, LEGACY_BYTES)
    }
}

impl FileInfo {
    pub fn into_offer(self) -> Request {
        self.offer_with_listing(false)
    }

    pub fn offer_with_listing(mut self, listing: bool) -> Request {
        let alias = legacy_name(&self.name);
        let preferred_name = (alias != self.name).then(|| std::mem::replace(&mut self.name, alias));
        Request::Offer {
            file: self,
            progress: true,
            listing,
            preferred_name,
            direct_offer: None,
        }
    }

    pub fn incoming(mut self, preferred: Option<String>) -> Self {
        // An extension can only restore the exact name behind its legacy alias.
        self.name = preferred
            .map(|n| portable_name(&n))
            .filter(|n| legacy_name(n) == self.name)
            .unwrap_or_else(|| portable_name(&self.name));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_leaf_names_and_preserve_suffixes() {
        for (original, expected) in [
            ("2026-12-15 19:30:00.png", "2026-12-15 19_30_00.png"),
            ("测试报告?.pdf", "测试报告_.pdf"),
            ("CON.txt", "_CON.txt"),
            ("com¹.log", "_com¹.log"),
            (".env", ".env"),
            ("..", "file"),
            ("", "file"),
            ("A\u{202e}exe.jpg", "A_exe.jpg"),
            ("a   . ", "a"),
            ("../image.jpg", "_.._image.jpg"),
            ("C:\\tmp\\image.jpg", "C__tmp_image.jpg"),
            (".ruxhop-f.part", "_.ruxhop-f.part"),
        ] {
            assert_eq!(portable_name(original), expected);
            assert_eq!(portable_name(expected), expected);
        }
        for original in [
            format!("{}.mp4", "照片🥝".repeat(110)),
            format!("{}.png", "a".repeat(500)),
        ] {
            let name = portable_name(&original);
            assert!(name.len() <= MAX_BYTES && name.ends_with(&original[original.len() - 4..]));
            assert_eq!(portable_name(&name), name);
        }
    }

    #[test]
    fn compatible_offers_and_untrusted_metadata() {
        for name in [".env".to_string(), format!("{}.jpg", "图".repeat(77))] {
            let info = FileInfo {
                name: name.clone(),
                size: 1,
                hash: "a".repeat(64),
                batch: None,
            };
            let wire = serde_json::to_string(&info.into_offer()).unwrap();
            let Request::Offer {
                file,
                preferred_name,
                ..
            } = serde_json::from_str(&wire).unwrap()
            else {
                panic!()
            };
            assert!(file.name.len() <= LEGACY_BYTES && !file.name.starts_with('.'));
            assert_eq!(file.clone().incoming(preferred_name).name, name);
            let sanitized = file.incoming(Some("../escape".into()));
            assert!(!sanitized.name.contains('/'));
            sanitized.check().unwrap();
        }
    }
}
