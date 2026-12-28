// SPDX-License-Identifier: AGPL-3.0-or-later
//! What people are told without asking. kernoid keeps the notices, and each person chooses there how they come: in the
//! app, as push, by mail.

use std::sync::{Arc, OnceLock};

use kernoid_platform::{
    jobs::worker::JobContext,
    notify::{Cadence, Channel, KindSpec, NewContent, NewNotice, Notify, NotifyError, Texts, Urgency},
};
use notenwart_core::{Language, guests::ending, loans::reminder};
use notenwart_store::{PgConnection, PgPool, begin_with, guests, loans};
use uuid::Uuid;

use crate::{Error, Result};

/// The program the notices are from.
const PROGRAM: &str = "notenwart";
const LOAN_DUE: &str = "loan.due";
const LINK_ENDING: &str = "guest_link.ending";

/// The way to people. Jobs have it before the server runs, and wait for [`Notices::begin`].
#[derive(Debug, Clone, Default)]
pub struct Notices(Arc<OnceLock<Way>>);

#[derive(Debug)]
struct Way {
    notify: Notify,
    /// The schema of its tables.
    schema: String,
    /// The page of the web app.
    home: String,
}

impl Notices {
    /// Says what kinds there are, and lets notices go from now on.
    pub async fn begin(&self, notify: Notify, schema: String, home: String) -> Result<()> {
        notify.declare(PROGRAM, PROGRAM, &kinds(), false).await?;
        let _ = self.0.set(Way { notify, schema, home });
        Ok(())
    }

    /// Tells everyone whose loan is due or whose guest link ends.
    pub(crate) async fn remind(&self, db: &PgPool, job: &JobContext) -> Result<()> {
        let way = self.0.get().ok_or(Error::NotYet)?;
        while !job.is_cancelled() {
            let mut tx = begin_with(db, &way.schema).await?;
            let Some(due) = loans::next_due(&mut tx).await? else { break };
            let texts = |language| {
                let (title, text) = reminder(language, &due.title, &due.item, &due.due_on, due.overdue);
                Texts { title: shortened(title), text, actions: vec![] }
            };
            way.tell(&mut tx, due.borrower, LOAN_DUE, format!("loan:{}", due.id), "", texts).await?;
            tx.commit().await?;
        }
        while !job.is_cancelled() {
            let mut tx = begin_with(db, &way.schema).await?;
            let Some(link) = guests::next_ending(&mut tx).await? else { break };
            let texts = |language| {
                let (title, text) = ending(language, &link.name, &link.expires_on);
                Texts { title: shortened(title), text, actions: vec![] }
            };
            let page = format!("ensembles/{}", link.ensemble);
            way.tell(&mut tx, link.by, LINK_ENDING, format!("guest-link:{}", link.id), &page, texts).await?;
            tx.commit().await?;
        }
        Ok(())
    }
}

impl Way {
    /// Tells someone in the transaction of what they are told about. Whoever cannot be told – their account is gone, or
    /// they got too many today – is left out.
    async fn tell(
        &self,
        tx: &mut PgConnection,
        account: Uuid,
        kind: &str,
        subject: String,
        page: &str,
        texts: impl Fn(Language) -> Texts,
    ) -> Result<()> {
        let texts = Language::ALL.map(|language| (language.code().to_owned(), texts(language))).into();
        let notice = NewNotice {
            recipient: account.to_string(),
            program: PROGRAM.into(),
            kind: kind.into(),
            subject,
            urgency: None,
            content: NewContent::Texts { texts, link: Some(format!("{}{page}", self.home)) },
            expires: None,
        };
        match self.notify.send(tx, notice).await {
            Ok(_) => Ok(()),
            Err(error @ (NotifyError::UnknownRecipient | NotifyError::TooMany)) => {
                tracing::warn!(kind, %error, "somebody was not told");
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }
}

fn kinds() -> [KindSpec; 2] {
    let both = |en: &str, de: &str| [("en".to_owned(), en.to_owned()), ("de".to_owned(), de.to_owned())].into();
    let kind = |name: &str, title, group| KindSpec {
        name: name.into(),
        title,
        channels: [Channel::Push, Channel::Mail].into(),
        delivery: Cadence::Now,
        urgency: Urgency::Normal,
        may_be_mandatory: false,
        security: false,
        group,
    };
    [
        kind(
            LOAN_DUE,
            both("Printed parts to give back", "Geliehene Noten, die zurückgehen"),
            both("{n} reminders of borrowed parts", "{n} Erinnerungen an geliehene Noten"),
        ),
        kind(
            LINK_ENDING,
            both("Guest links of yours that end", "Eigene Gastlinks, die enden"),
            both("{n} guest links that end", "{n} Gastlinks, die enden"),
        ),
    ]
}

/// As long as a title may be: kernoid counts bytes.
fn shortened(title: String) -> String {
    if title.len() <= kernoid_platform::notify::MAX_TITLE {
        return title;
    }
    let end = title.floor_char_boundary(kernoid_platform::notify::MAX_TITLE - '…'.len_utf8());
    format!("{}…", &title[..end])
}
