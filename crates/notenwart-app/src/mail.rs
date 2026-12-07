// SPDX-License-Identifier: AGPL-3.0-or-later

//! Outgoing email (sign-in links, invitations) over SMTP. Without SMTP the links are written to the log.

use anyhow::Context;
use lettre::message::Mailbox;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use std::collections::HashMap;
use std::sync::OnceLock;

use notenwart_core::email;
pub use notenwart_core::email::{Email, Language, Texts};

use crate::App;

/// The translations of the emails: the web app's language files, written by its build as `locales/de.json` and
/// `locales/pl.json` (`web/locales.plugin.ts`). The English texts are in the code.
#[derive(rust_embed::RustEmbed)]
#[folder = "../../web/dist/locales"]
struct Locales;

/// The texts of the server's language, read once.
pub fn texts(language: Language) -> &'static Texts {
    static ENGLISH: OnceLock<Texts> = OnceLock::new();
    static GERMAN: OnceLock<Texts> = OnceLock::new();
    static POLISH: OnceLock<Texts> = OnceLock::new();
    match language {
        Language::En => ENGLISH.get_or_init(Texts::english),
        Language::De => GERMAN.get_or_init(|| load(Language::De, "de.json")),
        Language::Pl => POLISH.get_or_init(|| load(Language::Pl, "pl.json")),
    }
}

fn load(language: Language, file: &str) -> Texts {
    let translations = Locales::get(file)
        .ok_or_else(|| anyhow::anyhow!("missing in the build"))
        .and_then(|file| Ok(serde_json::from_slice::<HashMap<String, String>>(&file.data)?));
    match translations {
        Ok(translations) => Texts::new(language, translations),
        Err(error) => {
            tracing::warn!("cannot read the translations {file}, emails stay English: {error:#}");
            Texts::new(language, HashMap::new())
        }
    }
}

/// The one-time sign-in link someone asked for, in the server's language.
pub fn sign_in_link(language: Language, name: &str, url: &str, minutes: i64) -> Email {
    email::sign_in_link(texts(language), name, url, minutes)
}

/// An invitation from an admin.
pub fn invitation(language: Language, name: &str, url: &str, days: i64) -> Email {
    email::invitation(texts(language), name, url, days)
}

/// What happened since the last email.
pub fn digest(language: Language, name: &str, lines: &[String], public_url: &str) -> Email {
    email::digest(texts(language), name, lines, public_url)
}

/// The test email of an admin.
pub fn test_mail(language: Language, name: &str, url: &str) -> Email {
    email::test_mail(texts(language), name, url)
}

#[derive(Debug)]
pub struct Mailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl Mailer {
    /// `url` as lettre understands it, e.g. `smtps://user:password@mail.example.org` or
    /// `smtp://mail.example.org:587?tls=required`.
    pub fn new(url: &str, from: &str) -> anyhow::Result<Self> {
        let transport = AsyncSmtpTransport::<Tokio1Executor>::from_url(url).context("SMTP_URL is not valid")?.build();
        let from = from.parse().context("MAIL_FROM is not a valid address")?;
        Ok(Mailer { transport, from })
    }

    /// The sender address.
    pub fn from(&self) -> String {
        self.from.to_string()
    }

    pub async fn send(&self, to: &str, subject: &str, body: &str) -> anyhow::Result<()> {
        let message = Message::builder()
            .from(self.from.clone())
            .to(to.parse().context("invalid recipient")?)
            .subject(subject)
            .body(body.to_string())?;
        self.transport.send(message).await?;
        Ok(())
    }
}

/// Sends the mail; returns false and logs the text when mail is not configured or sending fails, so an admin can
/// still hand the link over.
pub async fn send_or_log(state: &App, to: &str, subject: &str, body: &str) -> bool {
    match &state.mailer {
        Some(mailer) => match mailer.send(to, subject, body).await {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!("cannot send mail to {to}: {error:#}");
                false
            }
        },
        None => {
            tracing::info!("mail is not configured; would send to {to}: {subject}\n{body}");
            false
        }
    }
}
