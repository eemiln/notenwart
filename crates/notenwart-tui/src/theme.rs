// SPDX-License-Identifier: AGPL-3.0-or-later
//! The design tokens of the web app (`web/src/app.css`, dark) as styles of the terminal: truecolor where the terminal says
//! it has it (`COLORTERM`), else the nearest of the 256 xterm colours; none at all with `NO_COLOR` (no-color.org) – then
//! only bold, dim and reverse tell things apart. The terminal's own background and text colour stay.

use ratatui::style::{Color, Modifier, Style};

const ACCENT: [u8; 3] = [0xd9, 0xa4, 0x41];
const ACCENT_TEXT: [u8; 3] = [0x12, 0x1a, 0x2b];
const MUTED: [u8; 3] = [0xa9, 0xb1, 0xc2];
const DANGER: [u8; 3] = [0xff, 0x8a, 0x80];

/// How many colours the terminal shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    TrueColor,
    /// The 256 xterm colours.
    Ansi256,
    NoColor,
}

impl Theme {
    /// From the environment: `NO_COLOR` (any value but an empty one) wins, then `COLORTERM`.
    pub fn detect() -> Self {
        let value = |name| std::env::var(name).unwrap_or_default();
        Self::from_env(&value("NO_COLOR"), &value("COLORTERM"))
    }

    fn from_env(no_color: &str, colorterm: &str) -> Self {
        match colorterm.to_ascii_lowercase().as_str() {
            _ if !no_color.is_empty() => Self::NoColor,
            "truecolor" | "24bit" => Self::TrueColor,
            _ => Self::Ansi256,
        }
    }

    fn color(self, rgb: [u8; 3]) -> Option<Color> {
        match self {
            Self::TrueColor => Some(Color::Rgb(rgb[0], rgb[1], rgb[2])),
            Self::Ansi256 => Some(Color::Indexed(nearest_256(rgb))),
            Self::NoColor => None,
        }
    }

    fn text(self, rgb: [u8; 3], otherwise: Modifier) -> Style {
        self.color(rgb).map_or(Style::default().add_modifier(otherwise), |color| Style::default().fg(color))
    }

    /// Hints, frames and other secondary text.
    pub fn muted(self) -> Style {
        self.text(MUTED, Modifier::DIM)
    }

    /// Titles, and the keys at the bottom.
    pub fn title(self) -> Style {
        self.text(ACCENT, Modifier::BOLD).add_modifier(Modifier::BOLD)
    }

    /// The selected row and the open tab.
    pub fn selected(self) -> Style {
        match (self.color(ACCENT), self.color(ACCENT_TEXT)) {
            (Some(accent), Some(text)) => Style::default().bg(accent).fg(text),
            _ => Style::default().add_modifier(Modifier::REVERSED),
        }
    }

    /// Something refused, failed, or about to be removed.
    pub fn danger(self) -> Style {
        self.text(DANGER, Modifier::BOLD)
    }
}

/// The nearest of the 256 xterm colours: the 6×6×6 cube (16–231) or the grey ramp (232–255).
fn nearest_256(rgb: [u8; 3]) -> u8 {
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let level = |v: u8| (0..6_u8).min_by_key(|i| LEVELS[usize::from(*i)].abs_diff(v)).unwrap_or(0);
    let distance = |a: [u8; 3]| a.iter().zip(rgb).map(|(x, y)| u32::from(x.abs_diff(y)).pow(2)).sum::<u32>();
    let [r, g, b] = rgb.map(level);
    let cube = [r, g, b].map(|i| LEVELS[usize::from(i)]);
    let step = (0..24_u8).min_by_key(|step| distance([8 + 10 * step; 3])).unwrap_or(0);
    if distance([8 + 10 * step; 3]) < distance(cube) { 232 + step } else { 16 + 36 * r + 6 * g + b }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_follow_the_environment() {
        assert_eq!(Theme::from_env("1", "truecolor"), Theme::NoColor);
        assert_eq!(Theme::from_env("", "24bit"), Theme::TrueColor);
        assert_eq!(Theme::from_env("", ""), Theme::Ansi256);
        assert_eq!(Theme::NoColor.selected(), Style::default().add_modifier(Modifier::REVERSED));
    }

    #[test]
    fn colours_become_the_nearest_of_256() {
        for (rgb, nearest) in [([0; 3], 16), ([255; 3], 231), ([255, 0, 0], 196), ([128; 3], 244), (ACCENT, 179)] {
            assert_eq!(nearest_256(rgb), nearest, "{rgb:?}");
        }
    }

    #[test]
    fn the_colours_are_the_web_apps() {
        // Only there in the repository, not in the published crate.
        let Ok(css) = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/src/app.css")) else {
            return;
        };
        let dark = &css[css.find("[data-theme='dark']").unwrap()..];
        for (name, [r, g, b]) in
            [("accent", ACCENT), ("accent-text", ACCENT_TEXT), ("muted", MUTED), ("danger", DANGER)]
        {
            assert!(dark.contains(&format!("--{name}: #{r:02x}{g:02x}{b:02x};")), "{name}");
        }
    }
}
