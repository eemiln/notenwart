// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a server says is not to steer the terminal: names and titles come from people. Everything read from an answer goes
//! through [`clean`] before anything else sees it.

use serde_json::Value;

/// `value` with every text in it safe to show.
pub(crate) fn clean(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(safe(&text)),
        Value::Array(all) => all.into_iter().map(clean).collect(),
        Value::Object(all) => Value::Object(all.into_iter().map(|(key, value)| (key, clean(value))).collect()),
        other => other,
    }
}

/// `text` as one line without anything a terminal acts on: line ends and tabs become spaces, other control characters
/// (escape among them) and those that turn the direction of writing around, with which a name could look like another,
/// become `�`.
pub(crate) fn safe(text: &str) -> String {
    let safe = |c: char| match c {
        '\n' | '\r' | '\t' | '\u{85}' | '\u{2028}' | '\u{2029}' => ' ',
        '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' => '�',
        '\u{feff}' | '\u{e0000}'..='\u{e007f}' => '�',
        c if c.is_control() => '�',
        c => c,
    };
    text.chars().map(safe).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn nothing_steers_the_terminal() {
        assert_eq!(safe("a\x1b[2Jb\x07\u{9b}31mc\x7f"), "a�[2Jb��31mc�");
        assert_eq!(safe("two\r\nlines\tand\u{2028}more"), "two  lines and more");
        assert_eq!(safe("ada\u{202e}gro.elpmaxe\u{2066}"), "ada�gro.elpmaxe�");
        // What people do write stays.
        assert_eq!(safe("Dvořák – Größe, 花, 👩‍🎤"), "Dvořák – Größe, 花, 👩‍🎤");
    }

    #[test]
    fn it_reaches_everything_in_an_answer() {
        let answer = json!({"a": ["\x1b]0;x\x07", {"b": "\x1b"}], "n": 1, "none": null});
        assert_eq!(clean(answer), json!({"a": ["�]0;x�", {"b": "�"}], "n": 1, "none": null}));
    }
}
