// SPDX-License-Identifier: AGPL-3.0-or-later
//! Who plays from which part. The same rule is in SQL, as the view `visible_parts` in `notenwart-store`: that one answers
//! for a person, this one says to which groups of the space a part is shown.

/// Whether whoever plays `played` – an instrument, with a number or all of them – gets the part `part`: the same
/// instrument, and the same number unless either has none.
pub fn gets<I: PartialEq>(played: (I, Option<i16>), part: (Option<I>, Option<i16>)) -> bool {
    let numbers = played.1.zip(part.1);
    part.0 == Some(played.0) && numbers.is_none_or(|(plays, of)| plays == of)
}

#[cfg(test)]
mod tests {
    use super::gets;

    #[test]
    fn instruments_and_numbers() {
        assert!(gets(("horn", Some(2)), (Some("horn"), Some(2))));
        assert!(!gets(("horn", Some(2)), (Some("horn"), Some(1))));
        assert!(!gets(("horn", Some(2)), (Some("tuba"), Some(2))));
        // Whoever plays every number gets each, and a part for all goes to everyone.
        assert!(gets(("horn", None), (Some("horn"), Some(1))));
        assert!(gets(("horn", Some(2)), (Some("horn"), None)));
        // A part of no instrument – the full score – is nobody's to play from.
        assert!(!gets(("horn", None), (None, None)));
        assert!(!gets(("horn", Some(1)), (None, Some(1))));
    }
}
