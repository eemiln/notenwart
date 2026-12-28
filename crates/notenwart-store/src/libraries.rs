// SPDX-License-Identifier: AGPL-3.0-or-later
//! Which space of an organisation is its library.

use sqlx::{PgConnection, PgExecutor, Result};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Library {
    pub space: String,
    /// The group of the space with everyone who looks after the library.
    pub staff: String,
    pub language: String,
}

pub async fn find(db: impl PgExecutor<'_>, organisation: Uuid) -> Result<Option<Library>> {
    sqlx::query_as!(
        Library,
        "SELECT space, staff, language FROM notenwart.libraries WHERE organisation = $1",
        organisation
    )
    .fetch_optional(db)
    .await
}

/// The organisations with a library.
pub async fn organisations(db: impl PgExecutor<'_>) -> Result<Vec<Uuid>> {
    sqlx::query_scalar!("SELECT organisation FROM notenwart.libraries ORDER BY created_at").fetch_all(db).await
}

pub async fn insert(db: &mut PgConnection, organisation: Uuid, library: &Library) -> Result<()> {
    sqlx::query!(
        "INSERT INTO notenwart.libraries (organisation, space, staff, language) VALUES ($1, $2, $3, $4)",
        organisation,
        library.space,
        library.staff,
        library.language,
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Removes the library of an organisation with everything in it.
pub async fn remove(db: impl PgExecutor<'_>, organisation: Uuid) -> Result<()> {
    sqlx::query!("DELETE FROM notenwart.libraries WHERE organisation = $1", organisation).execute(db).await?;
    Ok(())
}
