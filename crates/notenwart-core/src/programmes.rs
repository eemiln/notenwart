// SPDX-License-Identifier: AGPL-3.0-or-later
//! What is written about a concert and its order, and what of it is accepted.

use std::collections::HashSet;

use uuid::Uuid;

use crate::{
    NAME,
    works::{label, text},
};

/// The most works and breaks in one programme.
pub const ITEMS: usize = 200;
/// The longest venue, in characters.
const VENUE: usize = 200;
/// The longest note at a work or break, in characters.
const NOTE: usize = 300;
/// The longest break, in seconds: a day.
const BREAK: i32 = 86_400;

/// A concert. Whoever changes one sends all of it: what is missing is cleared.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Details {
    pub name: String,
    /// As `2027-04-25`.
    pub date: Option<String>,
    /// As `19:30`.
    pub start_time: Option<String>,
    pub venue: Option<String>,
    pub notes: Option<String>,
}

/// One entry in the order of a concert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Work {
        work: Uuid,
        note: Option<String>,
    },
    /// An interval or a speech.
    Break {
        label: String,
        duration_seconds: Option<i32>,
        note: Option<String>,
    },
}

/// What is wrong with what was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrong {
    Name,
    Date,
    Time,
    Venue,
    Items,
}

impl Details {
    pub fn clean(self) -> Result<Self, Wrong> {
        let name = self.name.trim().to_owned();
        if !(1..=NAME).contains(&name.chars().count()) {
            return Err(Wrong::Name);
        }
        let (date, start_time) = (text(self.date), text(self.start_time));
        if !date.as_deref().is_none_or(is_date) {
            return Err(Wrong::Date);
        }
        if !start_time.as_deref().is_none_or(is_time) {
            return Err(Wrong::Time);
        }
        let venue = short(self.venue, VENUE).ok_or(Wrong::Venue)?;
        Ok(Self { name, date, start_time, venue, notes: text(self.notes) })
    }
}

/// The order of a concert, tidied: no work twice, every break with a label.
pub fn order(entries: Vec<Entry>) -> Result<Vec<Entry>, Wrong> {
    if entries.len() > ITEMS {
        return Err(Wrong::Items);
    }
    let mut works = HashSet::new();
    let tidy = |entry| match entry {
        Entry::Work { work, note } if works.insert(work) => Some(Entry::Work { work, note: short(note, NOTE)? }),
        Entry::Work { .. } => None,
        Entry::Break { label: written, duration_seconds, note } => {
            let fits = duration_seconds.is_none_or(|seconds| (0..=BREAK).contains(&seconds));
            let label = label(&written).ok().filter(|_| fits)?;
            Some(Entry::Break { label, duration_seconds, note: short(note, NOTE)? })
        }
    };
    entries.into_iter().map(tidy).collect::<Option<_>>().ok_or(Wrong::Items)
}

/// Trimmed; none if it is too long.
fn short(written: Option<String>, longest: usize) -> Option<Option<String>> {
    let text = text(written);
    text.as_ref().is_none_or(|text| text.chars().count() <= longest).then_some(text)
}

/// Whether this is a day of the calendar as `2027-04-25`.
pub fn is_date(written: &str) -> bool {
    let Some([year, month, day]) = numbers(written, '-', [4, 2, 2]) else { return false };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return false,
    };
    year > 0 && (1..=days).contains(&day)
}

/// Whether this is a time of day as `19:30`.
fn is_time(written: &str) -> bool {
    numbers(written, ':', [2, 2]).is_some_and(|[hour, minute]| hour < 24 && minute < 60)
}

/// Numbers with this many digits each and one sign between them.
fn numbers<const N: usize>(written: &str, between: char, digits: [usize; N]) -> Option<[u32; N]> {
    let parts: Vec<&str> = written.split(between).collect();
    let mut found = [0; N];
    if parts.len() != N {
        return None;
    }
    for ((part, digits), number) in parts.into_iter().zip(digits).zip(&mut found) {
        if part.len() != digits || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        *number = part.parse().ok()?;
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_times_are_those_of_the_calendar() {
        for day in ["2027-04-25", "2028-02-29", "2000-02-29", "2027-12-31"] {
            assert!(is_date(day), "{day}");
        }
        for no in [
            "2027-02-29",
            "1900-02-29",
            "2027-04-31",
            "2027-13-01",
            "2027-00-10",
            "2027-1-1",
            "0000-01-01",
            "25.4.2027",
            "+027-01-01",
        ] {
            assert!(!is_date(no), "{no}");
        }
        assert!(is_time("00:00") && is_time("23:59"));
        for no in ["24:00", "19:60", "7:30", "19:30:00", ""] {
            assert!(!is_time(no), "{no}");
        }
    }

    #[test]
    fn a_concert_is_tidied() {
        let concert = |name: &str| Details { name: name.into(), ..Details::default() };
        let clean =
            Details { venue: Some(" Town hall ".into()), date: Some(" ".into()), ..concert(" Spring ") }.clean();
        assert_eq!(clean, Ok(Details { venue: Some("Town hall".into()), ..concert("Spring") }));
        assert_eq!(concert(" ").clean(), Err(Wrong::Name));
        assert_eq!(Details { date: Some("2027-02-30".into()), ..concert("A") }.clean(), Err(Wrong::Date));
        assert_eq!(Details { start_time: Some("25:00".into()), ..concert("A") }.clean(), Err(Wrong::Time));
        assert_eq!(Details { venue: Some("a".repeat(201)), ..concert("A") }.clean(), Err(Wrong::Venue));
    }

    #[test]
    fn an_order_has_no_work_twice() {
        let work = |id| Entry::Work { work: Uuid::from_u128(id), note: None };
        let pause = |label: &str, duration_seconds| Entry::Break { label: label.into(), duration_seconds, note: None };
        assert_eq!(
            order(vec![work(1), pause(" Interval ", Some(900)), work(2)]).unwrap()[1],
            pause("Interval", Some(900))
        );
        for wrong in
            [vec![work(1), work(1)], vec![pause(" ", None)], vec![pause("A", Some(-1))], vec![pause("A", None); 201]]
        {
            assert_eq!(order(wrong), Err(Wrong::Items));
        }
    }
}
