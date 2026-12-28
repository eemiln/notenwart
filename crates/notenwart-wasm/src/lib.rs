// SPDX-License-Identifier: AGPL-3.0-or-later
//! Draws the pages of one PDF in the browser, with hayro. It runs in a worker of its own (`web/src/lib/pdf-worker.ts`):
//! what a file made to break its reader can do ends with that worker, whose memory has a bound (`scripts/build-wasm.sh`)
//! and which the page ends when it takes too long.
//!
//! The browser calls by name – with `pdf_` before it, as a name alone would be the C library's elsewhere – and without
//! generated glue: numbers go in and out, bytes through memory it is told the
//! address of. One instance is for one file, for as long as it is open.

use std::cell::RefCell;

use hayro::{
    RenderCache, RenderSettings,
    hayro_interpret::InterpreterSettings,
    hayro_syntax::Pdf,
    vello_cpu::{
        Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit, color::palette::css::WHITE, kurbo::Affine,
    },
};

/// The file is no PDF that can be read, or it takes a password.
const UNREADABLE: i32 = -1;
/// There is no such page, or nothing of it to draw.
const NOTHING: i32 = -2;
/// The largest picture, in pixels: a page of A4 at 600 dots per inch.
const PIXELS: u32 = 35_000_000;

struct Open {
    pdf: &'static Pdf,
    /// Glyphs and pictures that several pages share.
    cache: RenderCache<'static>,
}

#[derive(Default)]
struct State {
    file: Vec<u8>,
    open: Option<Open>,
    picture: Vec<u8>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn state<T>(with: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(with)
}

/// Makes room for a file of so many bytes; the address to write them to.
#[allow(unsafe_code, reason = "exported by name")]
#[unsafe(no_mangle)]
pub extern "C" fn pdf_room(bytes: usize) -> *mut u8 {
    state(|state| {
        state.file = vec![0; bytes];
        state.file.as_mut_ptr()
    })
}

/// Opens what was written: the number of its pages, or what is wrong.
#[allow(unsafe_code, reason = "exported by name")]
#[unsafe(no_mangle)]
pub extern "C" fn pdf_open() -> i32 {
    state(|state| {
        let Ok(pdf) = Pdf::new(std::mem::take(&mut state.file)) else { return UNREADABLE };
        let pages = i32::try_from(pdf.pages().len()).unwrap_or(UNREADABLE);
        if pages < 1 {
            return UNREADABLE;
        }
        // It stays as long as the instance does, and there is only this one.
        state.open = Some(Open { pdf: Box::leak(Box::new(pdf)), cache: RenderCache::new() });
        pages
    })
}

fn size(page: usize) -> Option<(f32, f32)> {
    state(|state| Some(state.open.as_ref()?.pdf.pages().get(page)?.render_dimensions()))
}

/// How wide a page (from 0) is in points; 0 if there is none.
#[allow(unsafe_code, reason = "exported by name")]
#[unsafe(no_mangle)]
pub extern "C" fn pdf_page_width(page: usize) -> f32 {
    size(page).map_or(0.0, |(width, _)| width)
}

/// How high a page (from 0) is in points; 0 if there is none.
#[allow(unsafe_code, reason = "exported by name")]
#[unsafe(no_mangle)]
pub extern "C" fn pdf_page_height(page: usize) -> f32 {
    size(page).map_or(0.0, |(_, height)| height)
}

/// Draws a part of a page (from 0) on white: at `scale` pixels for a point, `width` by `height` pixels from (`x`, `y`)
/// on. 0, or what is wrong; the picture is at [`pdf_picture`], four bytes a pixel.
#[allow(unsafe_code, reason = "exported by name")]
#[unsafe(no_mangle)]
pub extern "C" fn pdf_draw(page: usize, scale: f32, x: f32, y: f32, width: u32, height: u32) -> i32 {
    state(|state| {
        let Some(Open { pdf, cache }) = &state.open else { return NOTHING };
        let Some(page) = pdf.pages().get(page) else { return NOTHING };
        let (Ok(across), Ok(down)) = (u16::try_from(width), u16::try_from(height)) else { return NOTHING };
        if !(scale.is_finite() && scale > 0.0) || width.saturating_mul(height) > PIXELS || across.min(down) == 0 {
            return NOTHING;
        }
        let mut drawing = RenderContext::new(across, down);
        let place = Affine::translate((-f64::from(x), -f64::from(y)))
            * Affine::scale(f64::from(scale))
            * Affine::new(page.initial_transform(true).as_coeffs());
        let (interpreting, rendering) = (InterpreterSettings::default(), RenderSettings::default());
        hayro::render_into(page, cache, &interpreting, &rendering, &mut drawing, place);
        drawing.flush();
        let mut picture = Pixmap::new(across, down);
        let settings = RasterizerSettings { target_init: TargetInit::Clear(WHITE), ..RasterizerSettings::default() };
        drawing.render_with(&mut picture, &mut Resources::default(), settings);
        state.picture = picture.data_as_u8_slice().to_vec();
        0
    })
}

/// Where the last picture is.
#[allow(unsafe_code, reason = "exported by name")]
#[unsafe(no_mangle)]
pub extern "C" fn pdf_picture() -> *const u8 {
    state(|state| state.picture.as_ptr())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two pages, 200 by 100 points; on the first the left half is black.
    fn file() -> Vec<u8> {
        let objects = [
            "<</Type/Catalog/Pages 2 0 R>>",
            "<</Type/Pages/Kids[3 0 R 5 0 R]/Count 2/MediaBox[0 0 200 100]>>",
            "<</Type/Page/Parent 2 0 R/Contents 4 0 R>>",
            "<</Length 16>>stream\n0 0 100 100 re f\nendstream",
            "<</Type/Page/Parent 2 0 R>>",
        ];
        let (mut pdf, mut places) = (String::from("%PDF-1.7\n"), Vec::new());
        for (at, object) in objects.iter().enumerate() {
            places.push(pdf.len());
            pdf += &format!("{} 0 obj\n{object}\nendobj\n", at + 1);
        }
        let table = pdf.len();
        pdf += "xref\n0 6\n0000000000 65535 f \n";
        places.iter().for_each(|place| pdf += &format!("{place:010} 00000 n \n"));
        pdf += &format!("trailer<</Size 6/Root 1 0 R>>\nstartxref\n{table}\n%%EOF");
        pdf.into_bytes()
    }

    fn open_file(bytes: Vec<u8>) -> i32 {
        pdf_room(bytes.len());
        state(|state| state.file = bytes);
        pdf_open()
    }

    fn pixels() -> Vec<[u8; 4]> {
        state(|state| state.picture.as_chunks::<4>().0.to_vec())
    }

    const BLACK: [u8; 4] = [0, 0, 0, 255];
    const WHITE: [u8; 4] = [255; 4];

    #[test]
    fn a_page_is_drawn_whole_or_in_part() {
        assert_eq!(open_file(file()), 2);
        assert_eq!((pdf_page_width(0), pdf_page_height(0)), (200.0, 100.0));
        assert_eq!(pdf_draw(0, 0.1, 0.0, 0.0, 20, 10), 0);
        let whole = pixels();
        assert_eq!((whole.len(), whole[2], whole[17]), (200, BLACK, WHITE));
        // Four pixels around the edge, twice as large.
        assert_eq!(pdf_draw(0, 2.0, 198.0, 50.0, 4, 1), 0);
        assert_eq!(pixels(), [BLACK, BLACK, WHITE, WHITE]);
        assert_eq!(pdf_draw(1, 0.1, 0.0, 0.0, 20, 10), 0);
        assert!(pixels().iter().all(|pixel| *pixel == WHITE), "an empty page is white paper");
    }

    #[test]
    fn what_cannot_be_drawn_is_said() {
        assert_eq!(pdf_draw(0, 1.0, 0.0, 0.0, 10, 10), NOTHING);
        assert_eq!(open_file(b"no PDF".to_vec()), UNREADABLE);
        assert_eq!(open_file(file()), 2);
        assert_eq!(pdf_page_width(2), 0.0);
        for (page, scale, width, height) in [
            (2, 1.0, 10, 10),
            (0, 0.0, 10, 10),
            (0, f32::NAN, 10, 10),
            (0, 1.0, 0, 10),
            (0, 1.0, 70_000, 1),
            (0, 1.0, 60_000, 60_000),
        ] {
            assert_eq!(pdf_draw(page, scale, 0.0, 0.0, width, height), NOTHING);
        }
    }
}
