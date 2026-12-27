// SPDX-License-Identifier: AGPL-3.0-or-later
//! The instruments a new library starts with, in its language. From then on the catalogue is the library's own.

/// The language of a library: of what notenwart itself writes into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    German,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::English, Self::German];

    /// As in settings and tables: `en`, `de`.
    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::German => "de",
        }
    }

    pub fn of_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|language| language.code() == code)
    }
}

/// A family with its instruments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Family {
    pub name: &'static str,
    pub instruments: Vec<Instrument>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instrument {
    pub name: &'static str,
    /// The key it sounds in, if not C, as the language writes it.
    pub transposition: Option<&'static str>,
    /// Other names, by which it is found in file names and tables.
    pub aliases: Vec<&'static str>,
}

struct BuiltIn {
    family: &'static str,
    english: &'static str,
    german: &'static str,
    transposition: Option<&'static str>,
    aliases: &'static [&'static str],
}

/// Key, English and German name.
const FAMILIES: [(&str, &str, &str); 8] = [
    ("woodwind", "Woodwinds", "Holzbläser"),
    ("brass", "Brass", "Blechbläser"),
    ("percussion", "Percussion", "Schlagwerk"),
    ("keyboard", "Keyboards", "Tasteninstrumente"),
    ("strings", "Strings", "Streicher"),
    ("plucked", "Plucked strings", "Zupfinstrumente"),
    ("voice", "Voices", "Gesang"),
    ("other", "Other", "Sonstige"),
];

#[rustfmt::skip]
const INSTRUMENTS: [BuiltIn; 39] = [
    BuiltIn { family: "woodwind", english: "Piccolo", german: "Piccoloflöte", transposition: None, aliases: &["Pikkolo", "Piccoloflöte", "Picc"] },
    BuiltIn { family: "woodwind", english: "Flute", german: "Flöte", transposition: None, aliases: &["Flöte", "Querflöte", "Fl"] },
    BuiltIn { family: "woodwind", english: "Recorder", german: "Blockflöte", transposition: None, aliases: &["Blockflöte"] },
    BuiltIn { family: "woodwind", english: "Oboe", german: "Oboe", transposition: None, aliases: &["Ob"] },
    BuiltIn { family: "woodwind", english: "English horn", german: "Englischhorn", transposition: Some("F"), aliases: &["Englischhorn", "Cor anglais"] },
    BuiltIn { family: "woodwind", english: "Clarinet", german: "Klarinette", transposition: Some("Bb"), aliases: &["Klarinette", "Clar", "Cl", "Klar"] },
    BuiltIn { family: "woodwind", english: "Eb clarinet", german: "Es-Klarinette", transposition: Some("Eb"), aliases: &["Es-Klarinette"] },
    BuiltIn { family: "woodwind", english: "Bass clarinet", german: "Bassklarinette", transposition: Some("Bb"), aliases: &["Bassklarinette", "Bass Clar"] },
    BuiltIn { family: "woodwind", english: "Bassoon", german: "Fagott", transposition: None, aliases: &["Fagott", "Bsn", "Fg"] },
    BuiltIn { family: "woodwind", english: "Soprano saxophone", german: "Sopransaxophon", transposition: Some("Bb"), aliases: &["Sopransaxophon", "Sopransax", "Sop Sax"] },
    BuiltIn { family: "woodwind", english: "Alto saxophone", german: "Altsaxophon", transposition: Some("Eb"), aliases: &["Altsaxophon", "Altsax", "Alto Sax", "A Sax"] },
    BuiltIn { family: "woodwind", english: "Tenor saxophone", german: "Tenorsaxophon", transposition: Some("Bb"), aliases: &["Tenorsaxophon", "Tenorsax", "Tenor Sax", "T Sax"] },
    BuiltIn { family: "woodwind", english: "Baritone saxophone", german: "Baritonsaxophon", transposition: Some("Eb"), aliases: &["Baritonsaxophon", "Baritonsax", "Bari Sax"] },
    BuiltIn { family: "brass", english: "Horn", german: "Horn", transposition: Some("F"), aliases: &["Waldhorn", "French horn", "Hn", "Hr"] },
    BuiltIn { family: "brass", english: "Trumpet", german: "Trompete", transposition: Some("Bb"), aliases: &["Trompete", "Tpt", "Trp"] },
    BuiltIn { family: "brass", english: "Flugelhorn", german: "Flügelhorn", transposition: Some("Bb"), aliases: &["Flügelhorn", "Flgh"] },
    BuiltIn { family: "brass", english: "Cornet", german: "Kornett", transposition: Some("Bb"), aliases: &["Kornett"] },
    BuiltIn { family: "brass", english: "Trombone", german: "Posaune", transposition: None, aliases: &["Posaune", "Pos", "Tbn"] },
    BuiltIn { family: "brass", english: "Bass trombone", german: "Bassposaune", transposition: None, aliases: &["Bassposaune"] },
    BuiltIn { family: "brass", english: "Euphonium", german: "Euphonium", transposition: None, aliases: &["Bariton", "Baritone", "Tenorhorn", "Euph"] },
    BuiltIn { family: "brass", english: "Tuba", german: "Tuba", transposition: None, aliases: &["Tb"] },
    BuiltIn { family: "percussion", english: "Timpani", german: "Pauken", transposition: None, aliases: &["Pauken", "Pauke", "Timp"] },
    BuiltIn { family: "percussion", english: "Percussion", german: "Schlagwerk", transposition: None, aliases: &["Schlagwerk", "Schlagzeug", "Perc", "Drums", "Drum set"] },
    BuiltIn { family: "percussion", english: "Mallets", german: "Stabspiele", transposition: None, aliases: &["Stabspiele", "Glockenspiel", "Xylophon", "Xylophone", "Vibraphon", "Marimba"] },
    BuiltIn { family: "keyboard", english: "Piano", german: "Klavier", transposition: None, aliases: &["Klavier", "Pno", "Pf"] },
    BuiltIn { family: "keyboard", english: "Organ", german: "Orgel", transposition: None, aliases: &["Orgel"] },
    BuiltIn { family: "keyboard", english: "Keyboard", german: "Keyboard", transposition: None, aliases: &["Keys", "Synthesizer"] },
    BuiltIn { family: "strings", english: "Violin", german: "Violine", transposition: None, aliases: &["Violine", "Geige", "Vl", "Vn"] },
    BuiltIn { family: "strings", english: "Viola", german: "Bratsche", transposition: None, aliases: &["Bratsche", "Va"] },
    BuiltIn { family: "strings", english: "Cello", german: "Violoncello", transposition: None, aliases: &["Violoncello", "Vc"] },
    BuiltIn { family: "strings", english: "Double bass", german: "Kontrabass", transposition: None, aliases: &["Kontrabass", "Bass", "Kb", "Cb"] },
    BuiltIn { family: "plucked", english: "Guitar", german: "Gitarre", transposition: None, aliases: &["Gitarre", "Git", "Gtr"] },
    BuiltIn { family: "plucked", english: "Electric bass", german: "E-Bass", transposition: None, aliases: &["E-Bass", "Bass guitar", "Bassgitarre"] },
    BuiltIn { family: "plucked", english: "Harp", german: "Harfe", transposition: None, aliases: &["Harfe"] },
    BuiltIn { family: "plucked", english: "Ukulele", german: "Ukulele", transposition: None, aliases: &["Uke"] },
    BuiltIn { family: "voice", english: "Soprano", german: "Sopran", transposition: None, aliases: &["Sopran"] },
    BuiltIn { family: "voice", english: "Alto", german: "Alt", transposition: None, aliases: &["Alt"] },
    BuiltIn { family: "voice", english: "Tenor", german: "Tenor", transposition: None, aliases: &[] },
    BuiltIn { family: "voice", english: "Bass voice", german: "Bass (Gesang)", transposition: None, aliases: &["Bass (Chor)", "Bariton (Chor)"] },
];

/// The built-in catalogue. The name in the other language stays an alias, so that files and tables in it are understood.
pub fn built_in(language: Language) -> Vec<Family> {
    let family = |(key, english, german): (&'static str, &'static str, &'static str)| {
        let of = INSTRUMENTS.iter().filter(|instrument| instrument.family == key);
        let name = if language == Language::German { german } else { english };
        Family { name, instruments: of.map(|instrument| instrument.named(language)).collect() }
    };
    FAMILIES.into_iter().map(family).collect()
}

impl BuiltIn {
    fn named(&self, language: Language) -> Instrument {
        let (name, other) = match language {
            Language::English => (self.english, self.german),
            Language::German => (self.german, self.english),
        };
        let mut aliases: Vec<&str> = Vec::new();
        for alias in [other].into_iter().chain(self.aliases.iter().copied()) {
            let known = |known: &str| known.to_lowercase() == alias.to_lowercase();
            if !known(name) && !aliases.iter().any(|alias| known(alias)) {
                aliases.push(alias);
            }
        }
        // German writes B and Es for B flat and E flat.
        let transposition = match (language, self.transposition) {
            (Language::German, Some("Bb")) => Some("B"),
            (Language::German, Some("Eb")) => Some("Es"),
            (_, key) => key,
        };
        Instrument { name, transposition, aliases }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn find(language: Language, name: &str) -> Instrument {
        let mut all = built_in(language).into_iter().flat_map(|family| family.instruments);
        all.find(|instrument| instrument.name == name).unwrap()
    }

    #[test]
    fn named_in_the_language_and_found_in_the_other() {
        let clarinet = find(Language::German, "Klarinette");
        assert_eq!(clarinet.transposition, Some("B"));
        assert!(clarinet.aliases.contains(&"Clarinet") && !clarinet.aliases.contains(&"Klarinette"));
        let trumpet = find(Language::English, "Trumpet");
        assert_eq!((trumpet.transposition, trumpet.aliases[0]), (Some("Bb"), "Trompete"));
    }

    #[test]
    fn complete_and_without_duplicates() {
        for language in Language::ALL {
            let families = built_in(language);
            assert_eq!(families.iter().map(|family| family.instruments.len()).sum::<usize>(), INSTRUMENTS.len());
            let names: BTreeSet<_> =
                families.iter().flat_map(|f| &f.instruments).map(|i| i.name.to_lowercase()).collect();
            assert_eq!(names.len(), INSTRUMENTS.len());
            assert_eq!(Language::of_code(language.code()), Some(language));
        }
    }
}
