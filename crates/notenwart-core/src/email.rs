// SPDX-License-Identifier: AGPL-3.0-or-later

//! The emails notenwart sends: their subjects and texts. The code holds the English texts, written as `texts.tr("…")`;
//! the translations are in the web app's language files (`web/src/lib/i18n/de.ts`, `pl.ts`), which the build also
//! writes as `locales/*.json` for the server (see `notenwart_app::mail::texts`). Sending the emails is the app's part.

use std::collections::HashMap;

/// Language of the emails the server sends (the web app picks its own per user).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    En,
    De,
    Pl,
}

#[derive(Debug)]
pub struct Email {
    pub subject: String,
    pub body: String,
}

/// The texts of one language: the translations of the English texts the code asks for, by those English texts.
#[derive(Clone, Debug)]
pub struct Texts {
    language: Language,
    translations: HashMap<String, String>,
}

impl Texts {
    pub fn new(language: Language, translations: HashMap<String, String>) -> Self {
        Texts { language, translations }
    }

    /// English: every text is its own translation.
    pub fn english() -> Self {
        Texts::new(Language::En, HashMap::new())
    }

    /// Whether `text` has a translation (English always answers no: it needs none).
    pub fn knows(&self, text: &str) -> bool {
        self.translations.contains_key(text)
    }

    /// `text` in this language with its `{name}` placeholders filled in from `values`; a text without translation
    /// stays English. A `{…}` that is no placeholder of `values` is kept as it is.
    pub fn tr(&self, text: &str, values: &[(&str, &str)]) -> String {
        fill(self.translation(text), values)
    }

    /// `one` for exactly 1, `other` for the rest (both may use `{n}`). Polish has a third form for 2–4, 22–24 … : its
    /// translation is under the key `other` followed by `|few`; without it `other` is used.
    pub fn plural(&self, n: usize, one: &str, other: &str, values: &[(&str, &str)]) -> String {
        let few = (self.language == Language::Pl && polish_few(n)).then(|| format!("{other}|few"));
        let template = if n == 1 {
            self.translation(one)
        } else {
            few.as_deref().and_then(|key| self.translations.get(key)).map_or_else(|| self.translation(other), |t| t)
        };
        let count = n.to_string();
        let mut all = values.to_vec();
        all.push(("n", &count));
        fill(template, &all)
    }

    fn translation<'a>(&'a self, text: &'a str) -> &'a str {
        self.translations.get(text).map_or(text, String::as_str)
    }
}

/// 2–4, 22–24 … but not 12–14: the form of "powiadomienia" (as opposed to "powiadomień").
fn polish_few(n: usize) -> bool {
    (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100))
}

/// Fills `{name}` in `template` from `values` in one pass, so a value that looks like a placeholder stays as it is.
fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let found = after
            .find('}')
            .and_then(|end| values.iter().find(|(name, _)| *name == &after[..end]).map(|(_, value)| (end, *value)));
        match found {
            Some((end, value)) => {
                out.push_str(value);
                rest = &after[end + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// What happened since the last email: one line per notification, each with its link.
pub fn digest(texts: &Texts, name: &str, lines: &[String], public_url: &str) -> Email {
    let list = lines.iter().map(|l| format!("- {l}")).collect::<Vec<_>>().join("\n");
    Email {
        subject: texts.plural(lines.len(), "notenwart: 1 new notification", "notenwart: {n} new notifications", &[]),
        body: texts.tr(
            "Hello {name},\n\n{list}\n\nWhich notifications come by email: {public_url}/account\n",
            &[("name", name), ("list", &list), ("public_url", public_url)],
        ),
    }
}

/// The one-time sign-in link someone asked for.
pub fn sign_in_link(texts: &Texts, name: &str, url: &str, minutes: i64) -> Email {
    Email {
        subject: texts.tr("Your notenwart sign-in link", &[]),
        body: texts.tr(
            "Hello {name},\n\nopen this link to sign in to notenwart:\n\n{url}\n\nThe link works once and expires \
             in {minutes} minutes. If you did not ask for it, ignore this email.\n",
            &[("name", name), ("url", url), ("minutes", &minutes.to_string())],
        ),
    }
}

/// An invitation from an admin: sign in once with the link, then choose a password.
pub fn invitation(texts: &Texts, name: &str, url: &str, days: i64) -> Email {
    Email {
        subject: texts.tr("Your invitation to notenwart", &[]),
        body: texts.tr(
            "Hello {name},\n\nyou have been invited to notenwart. Open this link to sign in and choose a \
             password:\n\n{url}\n\nThe link works once and expires in {days} days.\n",
            &[("name", name), ("url", url), ("days", &days.to_string())],
        ),
    }
}

/// The test email an admin sends to see that the server's mail arrives.
pub fn test_mail(texts: &Texts, name: &str, url: &str) -> Email {
    Email {
        subject: texts.tr("notenwart: test email", &[]),
        body: texts.tr("Hello {name},\n\nemail from notenwart works.\n\n{url}\n", &[("name", name), ("url", url)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny Polish dictionary: the real ones are the web app's language files (checked by its tests and the app's).
    fn polish() -> Texts {
        let t = |a: &str, b: &str| (a.to_string(), b.to_string());
        Texts::new(
            Language::Pl,
            HashMap::from([
                t("1 file", "1 plik"),
                t("{n} files", "{n} plików"),
                t("{n} files|few", "{n} pliki"),
                t("Hello {name}", "Witaj {name}"),
            ]),
        )
    }

    #[test]
    fn english_texts_are_their_own_translation() {
        let english = Texts::english();
        assert_eq!(english.tr("Hello {name}", &[("name", "Anna")]), "Hello Anna");
        let mail = sign_in_link(&english, "Anna", "https://x.test/auth?token=t", 20);
        assert_eq!(mail.subject, "Your notenwart sign-in link");
        assert!(mail.body.starts_with("Hello Anna,\n\nopen this link"));
        assert!(mail.body.contains("https://x.test/auth?token=t") && mail.body.contains("expires in 20 minutes"));
        let mail = invitation(&english, "Ben", "u", 7);
        assert!(mail.body.contains("choose a password:") && mail.body.contains("expires in 7 days."));
    }

    #[test]
    fn a_translation_is_used_and_the_rest_stays_english() {
        let polish = polish();
        assert_eq!(polish.tr("Hello {name}", &[("name", "Anna")]), "Witaj Anna");
        assert_eq!(polish.tr("Not translated {name}", &[("name", "Anna")]), "Not translated Anna");
        assert!(polish.knows("Hello {name}") && !polish.knows("Not translated {name}"));
    }

    #[test]
    fn values_are_filled_in_once_and_unknown_braces_stay() {
        let english = Texts::english();
        // A value that looks like a placeholder is not filled in again.
        assert_eq!(english.tr("{a} and {b}", &[("a", "{b}"), ("b", "x")]), "{b} and x");
        assert_eq!(english.tr("{unknown} {a} {", &[("a", "1")]), "{unknown} 1 {");
        assert_eq!(english.tr("{}", &[("a", "1")]), "{}");
    }

    #[test]
    fn polish_plurals_have_three_forms() {
        let polish = polish();
        let files = |n| polish.plural(n, "1 file", "{n} files", &[]);
        assert_eq!(files(1), "1 plik");
        for (n, expected) in [(2, "2 pliki"), (4, "4 pliki"), (5, "5 plików"), (12, "12 plików"), (14, "14 plików")]
        {
            assert_eq!(files(n), expected);
        }
        for (n, expected) in
            [(22, "22 pliki"), (24, "24 pliki"), (21, "21 plików"), (112, "112 plików"), (100, "100 plików")]
        {
            assert_eq!(files(n), expected);
        }
        // English and German have one and other only.
        let english = Texts::english();
        assert_eq!(english.plural(2, "1 file", "{n} files", &[]), "2 files");
        assert_eq!(english.plural(1, "1 file", "{n} files", &[]), "1 file");
    }

    #[test]
    fn the_digest_lists_the_lines_and_counts_them() {
        let english = Texts::english();
        let lines = vec!["New part: Horn".to_string(), "Overdue".to_string()];
        let mail = digest(&english, "Anna", &lines, "https://x.test");
        assert_eq!(mail.subject, "notenwart: 2 new notifications");
        assert!(mail.body.contains("- New part: Horn\n- Overdue") && mail.body.contains("https://x.test/account"));
        assert_eq!(digest(&english, "Anna", &lines[..1], "https://x.test").subject, "notenwart: 1 new notification");
    }
}
