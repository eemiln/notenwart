// SPDX-License-Identifier: AGPL-3.0-or-later
//! What is written about recordings, which files are taken for one, and which bytes of one are asked for.

use std::ops::Range;

use uuid::Uuid;

use crate::works::label;

/// The whole work, or something to practise with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Full,
    Practice,
}

/// Whether people played it, or a machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Recorded,
    Generated,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Practice => "practice",
        }
    }

    pub fn of_id(id: &str) -> Option<Self> {
        [Self::Full, Self::Practice].into_iter().find(|kind| kind.id() == id)
    }
}

impl Origin {
    pub fn id(self) -> &'static str {
        match self {
            Self::Recorded => "recorded",
            Self::Generated => "generated",
        }
    }

    pub fn of_id(id: &str) -> Option<Self> {
        [Self::Recorded, Self::Generated].into_iter().find(|origin| origin.id() == id)
    }
}

/// What is known about a recording.
#[derive(Debug, Clone, PartialEq)]
pub struct Details {
    pub title: String,
    pub kind: Kind,
    pub origin: Origin,
    /// What it is to practise: a part …
    pub part: Option<Uuid>,
    /// … or an instrument or voice, and which of them.
    pub instrument: Option<Uuid>,
    pub number: Option<i16>,
    pub duration_seconds: Option<f32>,
}

impl Details {
    /// Tidied; none without a title of 1 to 120 characters. Only something to practise is of one part or voice.
    pub fn clean(self) -> Option<Self> {
        let title = label(&self.title).ok()?;
        let practice = self.kind == Kind::Practice;
        let part = self.part.filter(|_| practice);
        let instrument = self.instrument.filter(|_| practice && part.is_none());
        let number = self.number.filter(|number| instrument.is_some() && *number >= 1);
        let duration_seconds = self.duration_seconds.filter(|seconds| seconds.is_finite() && *seconds >= 0.0);
        Some(Self { title, part, instrument, number, duration_seconds, ..self })
    }
}

/// What kind of audio a file is and how such a file's name ends, by its first bytes – and by its name where video looks
/// the same. None for everything else.
pub fn audio(bytes: &[u8], name: &str) -> Option<(&'static str, &'static str)> {
    let name = name.to_lowercase();
    let ends = |endings: &[&str]| endings.iter().any(|ending| name.ends_with(ending));
    let at = |start: usize, magic: &[u8]| bytes.get(start..start + magic.len()) == Some(magic);
    let sync = |mask: u8, is: u8| bytes.first() == Some(&0xff) && bytes.get(1).is_some_and(|byte| byte & mask == is);
    Some(match () {
        () if at(0, b"RIFF") && at(8, b"WAVE") => ("audio/wav", "wav"),
        () if at(0, b"fLaC") => ("audio/flac", "flac"),
        () if at(0, b"OggS") => ("audio/ogg", if ends(&[".opus"]) { "opus" } else { "ogg" }),
        () if at(0, b"FORM") && (at(8, b"AIFF") || at(8, b"AIFC")) => ("audio/aiff", "aiff"),
        // AAC has the two bits after the first twelve at zero, where MPEG audio has none like that.
        () if sync(0xf6, 0xf0) => ("audio/aac", "aac"),
        () if at(0, b"ID3") || sync(0xe0, 0xe0) => ("audio/mpeg", "mp3"),
        () if at(4, b"ftyp") && ends(&[".m4a", ".m4b", ".aac"]) => ("audio/mp4", "m4a"),
        () if at(0, &[0x1a, 0x45, 0xdf, 0xa3]) && ends(&[".weba", ".webm"]) => ("audio/webm", "weba"),
        () => return None,
    })
}

/// Which bytes of a file are asked for: a player jumps in it without fetching all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// From the first to the last one, or to the end.
    From(u64, Option<u64>),
    /// So many at the end.
    Last(u64),
}

impl Wanted {
    /// A `Range` as HTTP has it (RFC 9110, section 14). What is none – several at once, another unit, nonsense – counts
    /// for nothing, and the answer is the whole file.
    pub fn read(text: &str) -> Option<Self> {
        let (first, last) = text.trim().strip_prefix("bytes=")?.trim().split_once('-')?;
        let number = |text: &str| -> Option<u64> {
            let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
            digits.then(|| text.parse().unwrap_or(u64::MAX))
        };
        match (first, last) {
            ("", last) => number(last).map(Self::Last),
            (first, "") => Some(Self::From(number(first)?, None)),
            (first, last) => {
                let (first, last) = (number(first)?, number(last)?);
                (first <= last).then_some(Self::From(first, Some(last)))
            }
        }
    }

    /// The bytes meant in a file of this size, if it has any of them.
    pub fn within(self, size: u64) -> Option<Range<u64>> {
        let range = match self {
            Self::From(first, last) => first..last.map_or(size, |last| last.saturating_add(1).min(size)),
            Self::Last(count) => size.saturating_sub(count)..size,
        };
        (range.start < range.end).then_some(range)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_is_known_by_its_first_bytes() {
        let kind = |bytes: &[u8], name: &str| audio(bytes, name).map(|(kind, _)| kind);
        assert_eq!(kind(b"ID3\x04", "a.mp3"), Some("audio/mpeg"));
        assert_eq!(kind(&[0xff, 0xfb, 0x90], "a"), Some("audio/mpeg"));
        assert_eq!(kind(&[0xff, 0xf1, 0x50], "a.aac"), Some("audio/aac"));
        assert_eq!(kind(b"RIFF\0\0\0\0WAVEfmt ", "a.wav"), Some("audio/wav"));
        assert_eq!(audio(b"OggS\0", "a.OPUS"), Some(("audio/ogg", "opus")));
        assert_eq!(kind(b"\0\0\0\x20ftypM4A ", "Memo.m4a"), Some("audio/mp4"));
        for (bytes, name) in [
            (&b"\0\0\0\x20ftypisom"[..], "video.mp4"),
            (b"%PDF-1.7", "a.mp3"),
            (b"<html>", "a.mp3"),
            (b"", "a.mp3"),
            (&[0x1a, 0x45, 0xdf, 0xa3], "video.mkv"),
        ] {
            assert_eq!(kind(bytes, name), None, "{name}");
        }
    }

    #[test]
    fn one_range_is_read() {
        for (text, meant) in [
            ("bytes=0-99", Some(0..100)),
            ("bytes=900-", Some(900..1000)),
            ("bytes=-100", Some(900..1000)),
            ("bytes=-2000", Some(0..1000)),
            ("bytes=990-99999999999999999999999", Some(990..1000)),
            ("bytes=1000-", None),
            ("bytes=-0", None),
        ] {
            assert_eq!(Wanted::read(text).unwrap().within(1000), meant, "{text}");
        }
        for text in ["bytes=0-1,5-6", "bytes=5-1", "bytes=+1-", "lines=1-2", "bytes=-"] {
            assert_eq!(Wanted::read(text), None, "{text}");
        }
    }

    #[test]
    fn only_something_to_practise_is_of_a_part() {
        let of = |kind, part| Details {
            title: " Slow ".into(),
            kind,
            origin: Origin::Recorded,
            part,
            instrument: Some(Uuid::nil()),
            number: Some(0),
            duration_seconds: Some(f32::NAN),
        };
        let clean = of(Kind::Full, Some(Uuid::nil())).clean().unwrap();
        assert_eq!((clean.title.as_str(), clean.part, clean.instrument), ("Slow", None, None));
        assert_eq!(clean.duration_seconds, None);
        let clean = of(Kind::Practice, None).clean().unwrap();
        assert_eq!((clean.instrument, clean.number), (Some(Uuid::nil()), None));
        assert_eq!(Details { title: " ".into(), ..of(Kind::Full, None) }.clean(), None);
    }
}
