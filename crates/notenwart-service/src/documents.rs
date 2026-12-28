// SPDX-License-Identifier: AGPL-3.0-or-later
//! The PDFs of works and parts as documents of aktujo, written and read as whoever asks: what aktujo does not show them,
//! they do not get here either.

use std::sync::MutexGuard;

use aktujo_server::{Account, Organisation};
use aktujo_service::{
    Acting, Adding, AppError, Change, DocumentId, NewFile, Persons, Sha256Hash, Workspace, add_document_with,
    add_version_with, fetching,
};
use notenwart_store::sharing;

use crate::{Error, Here, Result, Service, blocking, parsed, sharing::staff_only};

const PDF: &str = "application/pdf";

/// A PDF to be sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Gives the workspace as an account sees it, each time anew: nobody holds it while a file goes to where it is kept.
pub(crate) fn seen<'a>(
    organisation: &'a Organisation,
    account: &Account,
) -> Result<impl Fn() -> Acting<MutexGuard<'a, Workspace>> + use<'a>> {
    let persons: Persons = organisation.persons(&account.id)?;
    Ok(move || Acting::new(organisation.lock(), Some(persons.clone())))
}

impl Service {
    /// Adds a file, shown as the space says: to the staff. The same bytes are in a space once, so it may be a document
    /// that was there – also in the bin, from which [`Self::keep_document`] takes it.
    pub(crate) async fn add_document(&self, here: &Here, name: String, bytes: Vec<u8>) -> Result<DocumentId> {
        let space = here.space.clone();
        blocking(&here.caller, move |organisation, account| {
            let file = NewFile { name: &name, media_type: PDF, bytes: &bytes };
            let added = add_document_with(seen(organisation, account)?, &space, file, Adding::default())?;
            wake(organisation);
            Ok(added.document)
        })
        .await
    }

    /// Makes a file the newest of a document.
    pub(crate) async fn add_version(&self, here: &Here, document: &str, name: String, bytes: Vec<u8>) -> Result<()> {
        let (space, document): (_, DocumentId) = (here.space.clone(), parsed(document)?);
        blocking(&here.caller, move |organisation, account| {
            let file = NewFile { name: &name, media_type: PDF, bytes: &bytes };
            add_version_with(seen(organisation, account)?, &space, &document, file)?;
            wake(organisation);
            Ok(())
        })
        .await
    }

    /// Takes a document out of the bin if it is there. While [`Self::filing`] is held.
    pub(crate) async fn keep_document(&self, here: &Here, document: DocumentId) -> Result<()> {
        sharing::unbin(&self.db, &[document.to_string()]).await?;
        let space = here.space.clone();
        blocking(&here.caller, move |organisation, account| {
            let mut workspace = organisation.act_as(account)?;
            if workspace.document(&space, &document)?.trashed {
                workspace.restore(&space, &document)?;
                drop(workspace);
                wake(organisation);
            }
            Ok(())
        })
        .await
    }

    /// Puts documents into the bin that the tables say belong there ([`sharing::bin`]), and shows them to the staff
    /// alone. While [`Self::filing`] is held. What was asked for is done by then: if this fails, the next
    /// [`crate::Upkeep`] makes it good.
    pub(crate) async fn drop_documents(&self, here: &Here, documents: Vec<String>) {
        if !documents.is_empty()
            && let Err(error) = self.try_drop(here, &documents).await
        {
            tracing::error!(%error, ?documents, "documents nothing names any more were not put into the bin");
        }
        self.share(here).await;
    }

    async fn try_drop(&self, here: &Here, documents: &[String]) -> Result<()> {
        let mut unused: Vec<DocumentId> = documents.iter().map(|document| parsed(document)).collect::<Result<_>>()?;
        let (space, staff) = (here.space.clone(), staff_only(&here.staff));
        blocking(&here.caller, move |organisation, account| {
            let mut workspace = organisation.act_as(account)?;
            // One that was purged through aktujo is not there any more.
            unused.retain(|document| workspace.document(&space, document).is_ok());
            let gone =
                |document: DocumentId| [(document.clone(), Change::Audience(staff.clone())), (document, Change::Trash)];
            let changes: Vec<_> = unused.into_iter().flat_map(gone).collect();
            workspace.change(&space, &changes).map_err(|refused| Error::from(refused.error))?;
            drop(workspace);
            organisation.syncer().wake();
            Ok(())
        })
        .await?;
        sharing::are_binned(&self.db, documents).await?;
        Ok(())
    }

    /// The bytes of a document: the version with this hash, or the newest.
    pub(crate) async fn read_document(&self, here: &Here, document: &str, hash: Option<Sha256Hash>) -> Result<Vec<u8>> {
        let (space, document) = (here.space.clone(), parsed(document)?);
        blocking(&here.caller, move |organisation, account| read(organisation, account, &space, &document, hash)).await
    }
}

/// As [`Service::read_document`], where one may wait.
pub(crate) fn read(
    organisation: &Organisation,
    account: &Account,
    space: &aktujo_service::SpaceId,
    document: &DocumentId,
    hash: Option<Sha256Hash>,
) -> Result<Vec<u8>> {
    let bytes = fetching(seen(organisation, account)?, |workspace| {
        let known = workspace.document(space, document)?;
        let hash = match hash {
            Some(hash) if known.versions.iter().any(|version| version.original.hash == hash) => hash,
            Some(hash) => return Err(AppError::NotFound(format!("no version {hash}"))),
            None => known.current().original.hash,
        };
        workspace.original(&hash)
    })?;
    Ok(bytes)
}

fn wake(organisation: &Organisation) {
    organisation.syncer().wake();
    organisation.worker().wake();
}
