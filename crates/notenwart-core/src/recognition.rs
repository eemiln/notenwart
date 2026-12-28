// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a PDF of sheet music says about itself: title, composer, arranger, lyricist, publisher and the part ("Trompete 2 in
//! B") on its first page, and the parts in a PDF that has all of them, from the top of every page. The lines with their
//! places come from whoever read the file; this makes fields of them. All of it is a suggestion for a person to check,
//! never written on its own.

use uuid::Uuid;

/// A line of text on a page; its box is in fractions of the page (0–1, y from the top).
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Line {
    fn height(&self) -> f32 {
        self.y1 - self.y0
    }
}

/// An instrument of the library, to recognise the part by.
#[derive(Debug, Clone)]
pub struct Known {
    pub id: Uuid,
    pub name: String,
    pub aliases: Vec<String>,
}

/// What a first page says.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Fields {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub composer: Option<String>,
    pub arranger: Option<String>,
    pub lyricist: Option<String>,
    pub publisher: Option<String>,
    /// The part as printed, e.g. "2. Trompete in B".
    pub part: Option<String>,
    pub instrument: Option<Uuid>,
    pub number: Option<i16>,
    /// The first staff, which only an AI that looks at the page reads.
    pub clef: Option<String>,
    pub key: Option<String>,
    pub time_signature: Option<String>,
}

/// A run of pages that belong to one part, read from the page headers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    /// The header as printed on its first page ("2. Trompete in B"); none for pages before the first header.
    pub printed: Option<String>,
    pub instrument: Option<Uuid>,
    pub number: Option<i16>,
    /// A score or similar ("Partitur", "Direktion") rather than one instrument.
    pub score: bool,
    /// 1-based.
    pub pages: Vec<u32>,
}

/// The top of a page that names its part.
const HEADER: f32 = 0.2;
/// What the header of one page says: an instrument (with number), a score, or nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum Header {
    Part { printed: String, instrument: Uuid, number: Option<i16> },
    Score { printed: String },
    None,
}

/// Reads the header region of one page.
pub fn header(lines: &[Line], instruments: &[Known]) -> Header {
    let mut candidates: Vec<&Line> = lines
        .iter()
        .filter(|l| l.y0 < HEADER && l.text.split_whitespace().count() <= 6 && !labelled(&l.text))
        .collect();
    candidates.sort_by(|a, b| (a.x0 + a.y0).total_cmp(&(b.x0 + b.y0)));
    for line in &candidates {
        if let Some((id, number)) = find_part(&line.text, instruments) {
            let number = number.or_else(|| {
                line.text.split_whitespace().find_map(|w| w.ends_with('.').then(|| part_number(w)).flatten())
            });
            return Header::Part { printed: line.text.trim().to_string(), instrument: id, number };
        }
    }
    candidates
        .iter()
        .find(|l| {
            let lower = l.text.to_lowercase();
            ["partitur", "score", "direktion", "dirigent", "conductor"]
                .iter()
                .any(|w| lower.split(|c: char| !c.is_alphanumeric()).any(|x| x == *w))
        })
        .map_or(Header::None, |l| Header::Score { printed: l.text.trim().to_string() })
}

/// Groups pages by their headers: a page with a header starts a part unless it repeats the one before (headers on
/// continuation pages); pages without one continue the current part. Pages before the first header form a group
/// of their own (cover, notes).
pub fn group(headers: &[Header]) -> Vec<Proposal> {
    let mut groups: Vec<Proposal> = vec![];
    for (index, header) in headers.iter().enumerate() {
        let page = index as u32 + 1;
        let (printed, instrument, number, score) = match header {
            Header::Part { printed, instrument, number } => (Some(printed.clone()), Some(*instrument), *number, false),
            Header::Score { printed } => (Some(printed.clone()), None, None, true),
            Header::None => {
                match groups.last_mut() {
                    Some(last) => last.pages.push(page),
                    None => groups.push(Proposal {
                        printed: None,
                        instrument: None,
                        number: None,
                        score: false,
                        pages: vec![page],
                    }),
                }
                continue;
            }
        };
        if let Some(last) = groups.last_mut()
            && last.printed.is_some()
            && last.instrument == instrument
            && last.score == score
            && (last.number == number || number.is_none())
        {
            last.pages.push(page);
            continue;
        }
        groups.push(Proposal { printed, instrument, number, score, pages: vec![page] });
    }
    groups
}

const TOP: f32 = 0.33;
const BOTTOM: f32 = 0.85;

/// Labels before a name, lower case, longest first where one starts another.
const COMPOSER: &[&str] = &[
    "musik und text:",
    "music and lyrics:",
    "komposition:",
    "komponist:",
    "composer:",
    "music by",
    "melodie:",
    "musik:",
    "music:",
    "comp.:",
    "comp.",
    "komp.:",
    "komp.",
    "weise:",
];
const ARRANGER: &[&str] = &[
    "arrangement:",
    "arranged by",
    "arrangiert von",
    "arrangiert:",
    "bearbeitung:",
    "bearbeitet von",
    "instrumentation:",
    "orchestration:",
    "satz:",
    "arr.:",
    "arr.",
    "arr:",
    "bearb.:",
    "bearb.",
];
const LYRICIST: &[&str] = &["words and music:", "lyrics:", "words:", "worte:", "text:", "dichtung:"];

/// The text in lower case with every letter where it was: one that takes more or fewer bytes in lower case stays as it is.
fn small(text: &str) -> String {
    let one = |c: char| c.to_lowercase().next().filter(|small| small.len_utf8() == c.len_utf8()).unwrap_or(c);
    text.chars().map(one).collect()
}

fn after_label(text: &str, labels: &[&str]) -> Option<String> {
    let lower = small(text);
    for label in labels {
        if let Some(i) = lower.find(label) {
            // Labels start a line or follow a separator ("Musik: X / Arr.: Y").
            let before = lower[..i].trim_end();
            if !(before.is_empty() || before.ends_with(['/', '|', ',', ';', '–', '-'])) {
                continue;
            }
            let rest = &text[i + label.len()..];
            let rest = cut_at_other_label(rest);
            let name = clean_name(rest);
            if !name.is_empty() {
                return Some(name);
            }
        }
    }
    None
}

/// "Ernst Mosch / Arr.: Kurt Gäble" → "Ernst Mosch ".
fn cut_at_other_label(text: &str) -> &str {
    let lower = small(text);
    let mut end = text.len();
    for label in COMPOSER.iter().chain(ARRANGER).chain(LYRICIST) {
        if let Some(i) = lower.find(label)
            && i > 0
        {
            end = end.min(i);
        }
    }
    let cut = &text[..end];
    cut.trim_end_matches(|c: char| c.is_whitespace() || "/|,;–-".contains(c))
}

/// Trims separators, life dates "(1770–1827)" and stray punctuation.
fn clean_name(text: &str) -> String {
    let mut name = text.trim().trim_start_matches([':', '-', '–']).trim().to_string();
    if let Some(open) = name.find('(')
        && name[open..].chars().filter(char::is_ascii_digit).count() >= 4
    {
        name.truncate(open);
    }
    name.trim_matches(|c: char| c.is_whitespace() || ",;/|".contains(c)).to_string()
}

fn publisher(text: &str) -> Option<String> {
    let lower = small(text);
    let marked = text.contains('©')
        || lower.starts_with("(c)")
        || lower.contains("copyright")
        || ["verlag", "edition", "editions", "publishing", "musikverlag", "music publisher", "verlags"]
            .iter()
            .any(|w| lower.split(|c: char| !c.is_alphanumeric()).any(|x| x == *w || x.ends_with("verlag")));
    if !marked {
        return None;
    }
    let mut name = text.replace('©', " ");
    for prefix in ["copyright by", "copyright", "(c)", "by"] {
        if small(name.trim_start()).starts_with(prefix) {
            name = name.trim_start()[prefix.len()..].to_string();
        }
    }
    // A leading year "2019 by" or "© 1998".
    let name = name.trim().trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ' || c == '-' || c == '–').trim();
    let name = name.strip_prefix("by ").unwrap_or(name);
    // "All rights reserved" and the like.
    let name = name.split(['.', '·']).next().unwrap_or(name);
    let name = clean_name(name);
    (name.chars().filter(|c| c.is_alphabetic()).count() >= 3).then_some(name)
}

fn normalize(text: &str) -> String {
    let words: Vec<String> = text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    format!(" {} ", words.join(" "))
}

fn roman(word: &str) -> Option<i16> {
    match word {
        "i" => Some(1),
        "ii" => Some(2),
        "iii" => Some(3),
        "iv" => Some(4),
        "v" => Some(5),
        "vi" => Some(6),
        _ => None,
    }
}

fn part_number(word: &str) -> Option<i16> {
    let digits = word.trim_end_matches(['.', ')']);
    let digits = digits
        .strip_suffix("st")
        .or_else(|| digits.strip_suffix("nd"))
        .or_else(|| digits.strip_suffix("rd"))
        .or_else(|| digits.strip_suffix("th"))
        .unwrap_or(digits);
    match digits.parse::<i16>() {
        Ok(n) if (1..=12).contains(&n) => Some(n),
        _ => roman(digits),
    }
}

/// The instrument a line names as a whole word, with the part number before or after it ("2. Trompete",
/// "Trompete 2", "Clarinet II"). The longest name wins.
pub fn find_part(text: &str, instruments: &[Known]) -> Option<(Uuid, Option<i16>)> {
    let haystack = normalize(text);
    let mut best: Option<(usize, usize, &Known)> = None;
    for instrument in instruments {
        for name in std::iter::once(&instrument.name).chain(&instrument.aliases) {
            let needle = normalize(name);
            if needle.trim().len() < 2 {
                continue;
            }
            if let Some(at) = haystack.find(&needle)
                && best.is_none_or(|(len, _, _)| needle.len() > len)
            {
                best = Some((needle.len(), at, instrument));
            }
        }
    }
    let (len, at, instrument) = best?;
    let after = haystack[at + len..].split_whitespace().next();
    let before = haystack[..at].split_whitespace().last();
    // The original text keeps "2." which normalize drops, so look for numbers there too.
    let number = after.and_then(part_number).or_else(|| before.and_then(part_number));
    Some((instrument.id, number))
}

fn labelled(text: &str) -> bool {
    after_label(text, COMPOSER).is_some()
        || after_label(text, ARRANGER).is_some()
        || after_label(text, LYRICIST).is_some()
}

/// Turns the lines of a first page into fields.
pub fn interpret(lines: &[Line], instruments: &[Known]) -> Fields {
    let mut fields = Fields::default();
    let lines: Vec<&Line> = lines
        .iter()
        .filter(|l| {
            let letters = l.text.chars().filter(|c| c.is_alphabetic()).count();
            letters >= 2 && l.height() > 0.0
        })
        .collect();

    for line in &lines {
        let text = line.text.trim();
        if fields.composer.is_none() {
            fields.composer = after_label(text, COMPOSER);
        }
        if fields.arranger.is_none() {
            fields.arranger = after_label(text, ARRANGER);
        }
        if fields.lyricist.is_none() {
            fields.lyricist = after_label(text, LYRICIST);
        }
        if fields.publisher.is_none() && (line.y0 > BOTTOM || line.y1 < 0.12) {
            fields.publisher = publisher(text);
        }
    }

    let top: Vec<&Line> = lines.iter().copied().filter(|l| l.y0 < TOP).collect();

    // The part: a short line near the top that names an instrument; top left first.
    let mut parts: Vec<(&Line, (Uuid, Option<i16>))> = top
        .iter()
        .filter(|l| l.text.split_whitespace().count() <= 6 && !labelled(&l.text))
        .filter_map(|l| find_part(&l.text, instruments).map(|p| (*l, p)))
        .collect();
    parts.sort_by(|a, b| (a.0.x0 + a.0.y0).total_cmp(&(b.0.x0 + b.0.y0)));
    if let Some((line, (id, number))) = parts.first() {
        fields.part = Some(line.text.trim().to_string());
        fields.instrument = Some(*id);
        fields.number = number.or_else(|| {
            // "2. Trompete" – the number with its dot.
            line.text.split_whitespace().find_map(|w| w.ends_with('.').then(|| part_number(w)).flatten())
        });
    }
    let part_line = parts.first().map(|(l, _)| *l);

    // The title: the largest text near the top that is neither a label nor the part.
    let candidates: Vec<&Line> = top
        .iter()
        .copied()
        .filter(|l| Some(*l) != part_line && !labelled(&l.text) && publisher(&l.text).is_none())
        .collect();
    if let Some(title) = candidates.iter().max_by(|a, b| a.height().total_cmp(&b.height()).then(b.y0.total_cmp(&a.y0)))
    {
        let heights: Vec<f32> = lines.iter().map(|l| l.height()).collect();
        let median = median(&heights);
        if title.height() >= median * 1.15 || lines.len() <= 3 {
            fields.title = Some(clean_name(&title.text));
            // A subtitle right below, smaller but not tiny, roughly centred under it.
            fields.subtitle = candidates
                .iter()
                .filter(|l| l.y0 > title.y0 && l.y0 - title.y1 < title.height() * 1.5)
                .filter(|l| l.height() < title.height() * 0.95 && l.height() > title.height() * 0.35)
                .filter(|l| ((l.x0 + l.x1) / 2.0 - (title.x0 + title.x1) / 2.0).abs() < 0.15)
                .min_by(|a, b| a.y0.total_cmp(&b.y0))
                .map(|l| clean_name(&l.text));
        }
    }

    // An unlabelled composer: a name set flush right near the top.
    if fields.composer.is_none() {
        fields.composer = candidates
            .iter()
            .filter(|l| l.x1 > 0.75 && l.x0 > 0.5)
            .filter(|l| Some(clean_name(&l.text)) != fields.title)
            .filter(|l| {
                let words = l.text.split_whitespace().count();
                (1..=5).contains(&words) && l.text.chars().filter(|c| c.is_ascii_digit()).count() <= 9
            })
            .min_by(|a, b| a.y0.total_cmp(&b.y0))
            .map(|l| clean_name(&l.text))
            .filter(|n| n.chars().any(char::is_alphabetic));
    }
    fields
}

fn median(values: &[f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    sorted[sorted.len() / 2]
}

/// What the rules and an AI read, as one: the AI's reading wins where it found something; the instrument is mapped to the catalogue.
pub fn merge(rules: Fields, ai: Fields, instruments: &[Known]) -> Fields {
    let pick = |a: Option<String>, b: Option<String>| a.filter(|s| !s.trim().is_empty()).or(b);
    let from_ai_part = ai.part.as_deref().and_then(|p| find_part(p, instruments));
    Fields {
        title: pick(ai.title, rules.title),
        subtitle: pick(ai.subtitle, rules.subtitle),
        composer: pick(ai.composer, rules.composer),
        arranger: pick(ai.arranger, rules.arranger),
        lyricist: pick(ai.lyricist, rules.lyricist),
        publisher: pick(ai.publisher, rules.publisher),
        instrument: ai.instrument.or(from_ai_part.map(|p| p.0)).or(rules.instrument),
        number: ai.number.or(from_ai_part.and_then(|p| p.1)).or(rules.number),
        part: pick(ai.part, rules.part),
        clef: pick(ai.clef, rules.clef),
        key: pick(ai.key, rules.key),
        time_signature: pick(ai.time_signature, rules.time_signature),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, x0: f32, y0: f32, x1: f32, y1: f32) -> Line {
        Line { text: text.into(), x0, y0, x1, y1 }
    }

    fn catalogue() -> Vec<Known> {
        let known = |name: &str, aliases: &[&str]| Known {
            id: Uuid::new_v4(),
            name: name.into(),
            aliases: aliases.iter().map(|a| a.to_string()).collect(),
        };
        vec![
            known("Trompete", &["Trumpet", "Trp"]),
            known("Klarinette", &["Clarinet", "Klar"]),
            known("Bassklarinette", &["Bass clarinet"]),
            known("Posaune", &["Trombone"]),
        ]
    }

    #[test]
    fn reads_a_typical_first_page() {
        let instruments = catalogue();
        let lines = vec![
            line("2. Trompete in B", 0.08, 0.05, 0.3, 0.07),
            line("Böhmischer Traum", 0.3, 0.08, 0.7, 0.13),
            line("Polka", 0.45, 0.14, 0.55, 0.16),
            line("Musik: Norbert Gälle", 0.65, 0.17, 0.92, 0.19),
            line("Arr.: Kurt Gäble", 0.7, 0.19, 0.92, 0.21),
            line("12", 0.1, 0.4, 0.12, 0.41),
            line("© 1998 by Musikverlag Rundel GmbH. All rights reserved.", 0.2, 0.95, 0.8, 0.965),
        ];
        let fields = interpret(&lines, &instruments);
        assert_eq!(fields.title.as_deref(), Some("Böhmischer Traum"));
        assert_eq!(fields.subtitle.as_deref(), Some("Polka"));
        assert_eq!(fields.composer.as_deref(), Some("Norbert Gälle"));
        assert_eq!(fields.arranger.as_deref(), Some("Kurt Gäble"));
        assert_eq!(fields.publisher.as_deref(), Some("Musikverlag Rundel GmbH"));
        assert_eq!(fields.instrument, Some(instruments[0].id));
        assert_eq!(fields.number, Some(2));
        assert_eq!(fields.part.as_deref(), Some("2. Trompete in B"));
    }

    #[test]
    fn finds_unlabelled_composers_and_combined_labels() {
        let instruments = catalogue();
        let lines = vec![
            line("Clarinet II", 0.05, 0.04, 0.2, 0.06),
            line("Ode an die Freude", 0.25, 0.08, 0.75, 0.12),
            line("Ludwig van Beethoven (1770–1827)", 0.6, 0.14, 0.95, 0.16),
        ];
        let fields = interpret(&lines, &instruments);
        assert_eq!(fields.composer.as_deref(), Some("Ludwig van Beethoven"));
        assert_eq!(fields.instrument, Some(instruments[1].id));
        assert_eq!(fields.number, Some(2));

        assert_eq!(after_label("Musik: Ernst Mosch / Arr.: Kurt Gäble", COMPOSER).as_deref(), Some("Ernst Mosch"));
        assert_eq!(after_label("Musik: Ernst Mosch / Arr.: Kurt Gäble", ARRANGER).as_deref(), Some("Kurt Gäble"));
        assert_eq!(after_label("Text: Joseph Mohr", LYRICIST).as_deref(), Some("Joseph Mohr"));
        // Words that merely contain a label are no labels.
        assert_eq!(after_label("Kontext: nichts", LYRICIST), None);
    }

    #[test]
    fn the_longest_instrument_name_wins() {
        let instruments = catalogue();
        assert_eq!(find_part("Bass Clarinet 1", &instruments), Some((instruments[2].id, Some(1))));
        assert_eq!(find_part("1st Trumpet", &instruments), Some((instruments[0].id, Some(1))));
        assert_eq!(find_part("Partitur", &instruments), None);
    }

    #[test]
    fn pages_are_grouped_by_their_headers() {
        let instruments = catalogue();
        let page = |text: &str| vec![line(text, 0.05, 0.03, 0.3, 0.05), line("Allegro", 0.4, 0.3, 0.5, 0.32)];
        let headers: Vec<Header> = [
            page("Ohne Kopf"),
            page("Partitur"),
            page("Partitur"),
            page("1. Trompete in B"),
            page("Ohne Kopf"),
            page("2. Trompete in B"),
            page("Trompete 2"),
            page("Klarinette"),
        ]
        .iter()
        .map(|lines| header(lines, &instruments))
        .collect();
        let groups = group(&headers);
        type Summary = (Option<Uuid>, Option<i16>, bool, Vec<u32>);
        let summary: Vec<Summary> = groups.iter().map(|g| (g.instrument, g.number, g.score, g.pages.clone())).collect();
        let (trumpet, clarinet) = (instruments[0].id, instruments[1].id);
        assert_eq!(
            summary,
            vec![
                (None, None, false, vec![1]),
                (None, None, true, vec![2, 3]),
                (Some(trumpet), Some(1), false, vec![4, 5]),
                (Some(trumpet), Some(2), false, vec![6, 7]),
                (Some(clarinet), None, false, vec![8]),
            ]
        );
        assert_eq!(groups[3].printed.as_deref(), Some("2. Trompete in B"));
    }

    #[test]
    fn letters_that_grow_in_lower_case_break_nothing() {
        assert_eq!(after_label("İİİ / Musik: É. Satie", COMPOSER).as_deref(), Some("É. Satie"));
        assert_eq!(publisher("Copyright İ Verlag").as_deref(), Some("İ Verlag"));
        assert_eq!(header(&[], &[]), Header::None);
        assert_eq!(interpret(&[], &[]), Fields::default());
    }

    #[test]
    fn what_an_ai_found_wins_and_the_rest_stays() {
        let instruments = catalogue();
        let rules = Fields { title: Some("Polka".into()), composer: Some("Mosch".into()), ..Fields::default() };
        let ai = Fields { title: Some("Fuchsgraben".into()), part: Some("Klarinette 2".into()), ..Fields::default() };
        let both = merge(rules, ai, &instruments);
        assert_eq!((both.title.as_deref(), both.composer.as_deref()), (Some("Fuchsgraben"), Some("Mosch")));
        assert_eq!((both.instrument, both.number), (Some(instruments[1].id), Some(2)));
    }

    #[test]
    fn publishers_are_found_in_footers() {
        assert_eq!(publisher("© Copyright 2005 by Edition Helbling").as_deref(), Some("Edition Helbling"));
        assert_eq!(publisher("Seite 3"), None);
    }
}
