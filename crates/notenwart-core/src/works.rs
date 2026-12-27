// SPDX-License-Identifier: AGPL-3.0-or-later
//! What is written about a work and its parts, and what of it is accepted.

use std::collections::HashSet;

use crate::NAME;

/// The longest title of a work, in characters.
pub const TITLE: usize = 300;

/// What is known about a work. Whoever changes one sends all of it: what is missing is cleared.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Details {
    pub title: String,
    pub composer: Option<String>,
    pub arranger: Option<String>,
    pub lyricist: Option<String>,
    pub publisher: Option<String>,
    /// For whom it is, e.g. "Symphonic band" or "SATB".
    pub instrumentation: Option<String>,
    /// 1 to 6.
    pub difficulty: Option<i16>,
    pub duration_seconds: Option<i32>,
    /// Where it was bought, under which licence.
    pub source: Option<String>,
    pub notes: Option<String>,
    pub tags: Vec<String>,
    /// Its number at the performing rights society.
    pub society_number: Option<String>,
    /// Where its paper is.
    pub archive_location: Option<String>,
}

/// What is wrong with what was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrong {
    Title,
    Difficulty,
    Duration,
    Label,
    Number,
    Pages,
}

impl Details {
    /// Trimmed, without what is empty, each tag once – as it was written first, whatever its case.
    pub fn clean(self) -> Result<Self, Wrong> {
        let title = self.title.trim().to_owned();
        if !(1..=TITLE).contains(&title.chars().count()) {
            return Err(Wrong::Title);
        }
        if self.difficulty.is_some_and(|difficulty| !(1..=6).contains(&difficulty)) {
            return Err(Wrong::Difficulty);
        }
        if self.duration_seconds.is_some_and(|seconds| seconds < 0) {
            return Err(Wrong::Duration);
        }
        Ok(Self {
            title,
            composer: text(self.composer),
            arranger: text(self.arranger),
            lyricist: text(self.lyricist),
            publisher: text(self.publisher),
            instrumentation: text(self.instrumentation),
            difficulty: self.difficulty,
            duration_seconds: self.duration_seconds,
            source: text(self.source),
            notes: text(self.notes),
            tags: once_each(self.tags),
            society_number: text(self.society_number),
            archive_location: text(self.archive_location),
        })
    }
}

/// Trimmed; none if nothing is left.
pub fn text(written: Option<String>) -> Option<String> {
    written.map(|text| text.trim().to_owned()).filter(|text| !text.is_empty())
}

/// Trimmed, without what is empty and what was there before in another case.
pub fn once_each(written: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let trimmed = written.into_iter().map(|text| text.trim().to_owned());
    trimmed.filter(|text| !text.is_empty() && seen.insert(text.to_lowercase())).collect()
}

/// The label of a part, trimmed.
pub fn label(written: &str) -> Result<String, Wrong> {
    let label = written.trim();
    if (1..=NAME).contains(&label.chars().count()) { Ok(label.to_owned()) } else { Err(Wrong::Label) }
}

/// Numbers of parts start at 1.
pub fn check_number(number: Option<i16>) -> Result<(), Wrong> {
    if number.is_some_and(|number| number < 1) { Err(Wrong::Number) } else { Ok(()) }
}

/// Whether these can be the pages of a part from a file with `count` pages: some, each there and none twice.
pub fn check_pages(pages: &[i32], count: i32) -> Result<(), Wrong> {
    let mut seen = HashSet::new();
    let fits = !pages.is_empty() && pages.iter().all(|page| (1..=count).contains(page) && seen.insert(page));
    if fits { Ok(()) } else { Err(Wrong::Pages) }
}

/// The name of a file without folders and control characters, not too long.
pub fn file_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = last.chars().filter(|c| !c.is_control()).take(255).collect();
    let clean = clean.trim();
    if clean.is_empty() { "upload.pdf".into() } else { clean.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_about_a_work_is_tidied() {
        let details = Details {
            title: "  Böhmischer Traum ".into(),
            composer: Some(" ".into()),
            tags: ["Polka", "polka", " Blasmusik ", ""].map(String::from).into(),
            ..Details::default()
        };
        let clean = details.clean().unwrap();
        assert_eq!((clean.title.as_str(), clean.composer), ("Böhmischer Traum", None));
        assert_eq!(clean.tags, ["Polka", "Blasmusik"]);
        assert_eq!(Details::default().clean(), Err(Wrong::Title));
        let titled = |title: String| Details { title, ..Details::default() };
        assert_eq!(titled("ä".repeat(301)).clean(), Err(Wrong::Title));
        assert!(titled("ä".repeat(300)).clean().is_ok());
        assert_eq!(Details { difficulty: Some(7), ..titled("A".into()) }.clean(), Err(Wrong::Difficulty));
        assert_eq!(Details { duration_seconds: Some(-1), ..titled("A".into()) }.clean(), Err(Wrong::Duration));
    }

    #[test]
    fn pages_are_there_and_none_twice() {
        assert_eq!(check_pages(&[4, 2], 4), Ok(()));
        for wrong in [&[][..], &[5], &[0], &[1, 1]] {
            assert_eq!(check_pages(wrong, 4), Err(Wrong::Pages));
        }
    }

    #[test]
    fn file_names_have_no_folders() {
        assert_eq!(file_name("C:\\Noten\\Trompete 1+2.pdf"), "Trompete 1+2.pdf");
        assert_eq!(file_name("../a\nb.pdf "), "ab.pdf");
        assert_eq!(file_name("noten/"), "upload.pdf");
    }
}
