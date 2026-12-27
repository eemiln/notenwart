// SPDX-License-Identifier: AGPL-3.0-or-later
//! What notenwart does for whoever asks, with their role checked in one place: setting up an organisation's library,
//! looking after its people and importing them from a table, its works with their PDFs and parts, its instruments and
//! ensembles. Accounts are kernoid's, the space with its persons and
//! groups is aktujo's, everything else is in `notenwart-store`; `notenwart-api` turns HTTP into calls of this crate.
//!
//! What changes something consists of several steps in several stores: run it to its end, also when whoever asked has gone.

mod catalogue;
mod documents;
mod ensembles;
mod error;
mod holder;
mod import;
mod library;
mod people;
mod pictures;
mod works;

use std::sync::Arc;

use aktujo_server::{Account, Caller, Organisation};
use aktujo_service::{PersonId, SpaceId, StreamId};
use kernoid_accounts::Identity;
use notenwart_core::{Language, Role, import::name};
use notenwart_store::{PgPool, libraries};
use tokio::sync::{Mutex, Semaphore};
use uuid::Uuid;

use pictures::Pictures;

pub use documents::File;
pub use ensembles::{Candidate, EnsembleDetail, EnsembleMember, EnsembleView};
pub use error::{Error, Refusal, Result};
pub use holder::Music;
pub use import::Imported;
pub use library::{LibraryView, Status};
pub use notenwart_core as core;
pub use notenwart_store::{
    ensembles::{Ensemble, Played, Plays},
    instruments::{Instrument, InstrumentFamily, Written},
    works::{Cut, Listed, Part, Source, Work},
};
pub use people::{Added, Link, NewPerson, Person};
pub use pictures::{Picture, Size};
pub use works::{Filter, Suggestions, WorkView};

/// How many PDFs are read, cut or drawn at once: each takes a processor and memory for the whole file.
const DRAWING: usize = 2;

/// notenwart on a running server.
#[derive(Debug, Clone)]
pub struct Service {
    db: PgPool,
    identity: Identity,
    /// The page where a password is chosen is below it.
    public_url: Arc<str>,
    /// Changes to who is in a library go one after the other: they read, decide and write in several stores.
    changing: Arc<Mutex<()>>,
    /// Whoever writes which documents are used, or puts one into the bin, is alone with it: the same file for two works
    /// is one document.
    filing: Arc<Mutex<()>>,
    drawing: Arc<Semaphore>,
    pictures: Pictures,
}

/// The library of whoever asks, and who they are in it.
#[derive(Debug, Clone)]
pub(crate) struct Here {
    pub(crate) caller: Caller,
    pub(crate) id: Uuid,
    pub(crate) space: SpaceId,
    pub(crate) staff: StreamId,
    pub(crate) language: Language,
    pub(crate) role: Role,
}

impl Service {
    pub fn new(db: PgPool, identity: Identity, public_url: &str) -> Self {
        Self {
            db,
            identity,
            public_url: public_url.into(),
            changing: Arc::default(),
            filing: Arc::default(),
            drawing: Arc::new(Semaphore::new(DRAWING)),
            pictures: Pictures::default(),
        }
    }

    /// The library whoever asks is in.
    pub(crate) async fn here(&self, caller: &Caller) -> Result<Here> {
        let id = uuid(caller.organisation.name())?;
        let library = libraries::find(&self.db, id).await?.ok_or(Refusal::NotSetUp)?;
        let space: SpaceId = parsed(&library.space)?;
        let role = {
            let (space, account) = (space.clone(), caller.account.id.clone());
            blocking(caller, move |organisation, _| role_of(organisation, &space, &account)).await?
        };
        Ok(Here {
            caller: caller.clone(),
            id,
            space,
            staff: parsed(&library.staff)?,
            language: Language::of_code(&library.language).ok_or(Error::Broken)?,
            role: role.ok_or(Refusal::NotInLibrary)?,
        })
    }

    /// The same, for an admin.
    pub(crate) async fn as_admin(&self, caller: &Caller) -> Result<Here> {
        let here = self.here(caller).await?;
        if here.role == Role::Admin { Ok(here) } else { Err(Refusal::NeedsAdmin.into()) }
    }

    /// The same, for the staff.
    pub(crate) async fn as_staff(&self, caller: &Caller) -> Result<Here> {
        let here = self.here(caller).await?;
        if here.role.is_staff() { Ok(here) } else { Err(Refusal::NeedsStaff.into()) }
    }

    /// The same, for whoever may see every work.
    pub(crate) async fn as_reader(&self, caller: &Caller) -> Result<Here> {
        let here = self.here(caller).await?;
        if here.role.reads_library() { Ok(here) } else { Err(Refusal::NeedsLeader.into()) }
    }
}

pub(crate) fn valid_name(text: &str) -> Result<String> {
    name(text).ok_or(Refusal::Name.into())
}

/// The person an account is in the library, if any.
pub(crate) fn person_of(organisation: &Organisation, space: &SpaceId, account: &str) -> Result<Option<PersonId>> {
    Ok(organisation.persons(account)?.get(space).cloned())
}

/// The role of an account in the library; none if it is not in it.
pub(crate) fn role_of(organisation: &Organisation, space: &SpaceId, account: &str) -> Result<Option<Role>> {
    let Some(person) = person_of(organisation, space, account)? else { return Ok(None) };
    let person = person.to_string();
    let members = organisation.lock().members(space)?;
    Ok(members.iter().find(|member| member.person == person).map(|member| role(&member.role)))
}

/// A role of the space; one that is not notenwart's – given through aktujo – counts as the least.
pub(crate) fn role(id: &str) -> Role {
    Role::of_id(id).unwrap_or(Role::Member)
}

/// Runs what waits for the space where it may.
pub(crate) async fn blocking<T: Send + 'static>(
    caller: &Caller,
    work: impl FnOnce(&Organisation, &Account) -> Result<T> + Send + 'static,
) -> Result<T> {
    let caller = caller.clone();
    tokio::task::spawn_blocking(move || work(&caller.organisation, &caller.account)).await?
}

pub(crate) fn uuid(text: &str) -> Result<Uuid> {
    parsed(text)
}

/// An id as this server wrote it.
pub(crate) fn parsed<T: std::str::FromStr>(text: &str) -> Result<T> {
    text.parse().map_err(|_| Error::Broken)
}
