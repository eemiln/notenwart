// SPDX-License-Identifier: AGPL-3.0-or-later
//! What is accepted as the logo, symbol and colour of an ensemble or a library.

/// The largest logo, in bytes: a sharp one of 512 pixels fits.
pub const LOGO: usize = 1024 * 1024;

/// The media type of a picture by its first bytes, whatever is said about it: PNG, JPEG or WebP, which a browser shows
/// and does not run – unlike SVG.
pub fn picture(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Whether this can be a symbol: one emoji, which can be of many characters, and no word.
pub fn is_symbol(text: &str) -> bool {
    let plain = |c: char| c.is_ascii() || c.is_alphanumeric() || c.is_whitespace() || c.is_control();
    (1..=16).contains(&text.chars().count()) && !text.chars().any(plain)
}

/// Whether this is a colour as `#1d2b45`.
pub fn is_colour(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_a_browser_shows_is_a_picture() {
        assert_eq!(picture(b"\x89PNG\r\n\x1a\n"), Some("image/png"));
        assert_eq!(picture(&[0xff, 0xd8, 0xff, 0xe0]), Some("image/jpeg"));
        assert_eq!(picture(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        for no in [&b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"[..], b"GIF89a", b"RIFF", b""] {
            assert_eq!(picture(no), None);
        }
    }

    #[test]
    fn symbols_and_colours() {
        for symbol in ["🎺", "❤️", "👩🏽‍🎤", "⭐"] {
            assert!(is_symbol(symbol), "{symbol}");
        }
        for no in ["", "A", "🎺 ", "<b>", "ä"] {
            assert!(!is_symbol(no), "{no}");
        }
        assert!(is_colour("#1d2b45") && is_colour("#A0522D"));
        for no in ["1d2b45", "#1d2b4", "#1d2b4g", "#ä2b45", "red"] {
            assert!(!is_colour(no), "{no}");
        }
    }
}
