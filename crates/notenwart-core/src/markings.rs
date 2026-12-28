// SPDX-License-Identifier: AGPL-3.0-or-later
//! What people write on their parts: strokes by page, in shares of the page, so that they fit every screen and print.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{looks::is_colour, pdf::Mark};

/// The most strokes on one part.
const STROKES: usize = 5000;
/// The most points of one stroke.
const POINTS: usize = 2000;
/// The widest stroke, as a share of the width of the page.
const WIDTH: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    Pen,
    Highlighter,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub tool: Tool,
    /// As `#1d2b45`.
    pub colour: String,
    /// A share of the width of the page.
    pub width: f64,
    /// Shares of the page across and down.
    pub points: Vec<[f64; 2]>,
}

/// Strokes by page, from 1.
pub type Pages = BTreeMap<u32, Vec<Stroke>>;

/// The strokes without pages that have none, if all can be drawn. Those on pages after the last of `count` go: the part
/// was longer once.
pub fn clean(mut pages: Pages, count: i32) -> Option<Pages> {
    pages.retain(|page, strokes| (1..=count.unsigned_abs()).contains(page) && !strokes.is_empty());
    let on_page = |point: &[f64; 2]| point.iter().all(|share| (0.0..=1.0).contains(share));
    let fits = |stroke: &Stroke| {
        is_colour(&stroke.colour)
            && stroke.width > 0.0
            && stroke.width <= WIDTH
            && (1..=POINTS).contains(&stroke.points.len())
            && stroke.points.iter().all(on_page)
    };
    let strokes = pages.values().map(Vec::len).sum::<usize>();
    (strokes <= STROKES && pages.values().flatten().all(fits)).then_some(pages)
}

/// Adds the strokes to what is drawn on each page.
pub fn draw(pages: &Pages, onto: &mut BTreeMap<u32, Vec<Mark>>) {
    #[allow(clippy::cast_possible_truncation, reason = "shares of a page, for which this is exact enough")]
    let single = |share: f64| share as f32;
    for (page, strokes) in pages {
        onto.entry(*page).or_default().extend(strokes.iter().map(|stroke| Mark {
            rgb: [1, 3, 5].map(|at| {
                let channel = stroke.colour.get(at..at + 2).and_then(|hex| u8::from_str_radix(hex, 16).ok());
                f32::from(channel.unwrap_or_default()) / 255.0
            }),
            width: single(stroke.width),
            highlighter: stroke.tool == Tool::Highlighter,
            points: stroke.points.iter().map(|point| point.map(single)).collect(),
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke() -> Stroke {
        Stroke { tool: Tool::Pen, colour: "#1d2b45".into(), width: 0.004, points: vec![[0.1, 0.2], [0.3, 1.0]] }
    }

    #[test]
    fn what_can_be_drawn_stays() {
        let pages = Pages::from([(1, vec![stroke()]), (2, vec![]), (3, vec![stroke()])]);
        assert_eq!(clean(pages, 2), Some(Pages::from([(1, vec![stroke()])])));
        for wrong in [
            Stroke { colour: "red".into(), ..stroke() },
            Stroke { width: 0.2, ..stroke() },
            Stroke { width: f64::NAN, ..stroke() },
            Stroke { points: vec![], ..stroke() },
            Stroke { points: vec![[0.5, 1.2]], ..stroke() },
            Stroke { points: vec![[0.5, 0.5]; 2001], ..stroke() },
        ] {
            assert_eq!(clean(Pages::from([(1, vec![wrong])]), 1), None);
        }
        assert_eq!(clean(Pages::from([(1, vec![stroke(); 5001])]), 1), None);
    }

    #[test]
    fn strokes_are_drawn_in_their_colour() {
        let mut marks = BTreeMap::new();
        let yellow = Stroke { tool: Tool::Highlighter, colour: "#ff0080".into(), ..stroke() };
        draw(&Pages::from([(2, vec![stroke()])]), &mut marks);
        draw(&Pages::from([(2, vec![yellow])]), &mut marks);
        assert_eq!((marks[&2].len(), marks[&2][1].highlighter), (2, true));
        assert_eq!(marks[&2][1].rgb[..2], [1.0, 0.0]);
    }
}
