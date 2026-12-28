// SPDX-License-Identifier: AGPL-3.0-or-later
//! The logos of libraries – where no ensemble is named – and of ensembles.

use sqlx::{PgExecutor, Result};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Logo {
    pub media_type: String,
    pub bytes: Vec<u8>,
    pub version: String,
}

pub async fn find(db: impl PgExecutor<'_>, organisation: Uuid, ensemble: Option<Uuid>) -> Result<Option<Logo>> {
    sqlx::query_as!(
        Logo,
        r#"SELECT media_type, bytes, version AS "version!" FROM notenwart.logos
           WHERE organisation = $1 AND ensemble IS NOT DISTINCT FROM $2"#,
        organisation,
        ensemble
    )
    .fetch_optional(db)
    .await
}

/// In place of the one that is there, if any.
pub async fn put(
    db: impl PgExecutor<'_>,
    organisation: Uuid,
    ensemble: Option<Uuid>,
    media_type: &str,
    bytes: &[u8],
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO notenwart.logos (organisation, ensemble, media_type, bytes) VALUES ($1, $2, $3, $4)
         ON CONFLICT (organisation, ensemble) DO UPDATE SET media_type = excluded.media_type, bytes = excluded.bytes",
        organisation,
        ensemble,
        media_type,
        bytes
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn remove(db: impl PgExecutor<'_>, organisation: Uuid, ensemble: Option<Uuid>) -> Result<()> {
    sqlx::query!(
        "DELETE FROM notenwart.logos WHERE organisation = $1 AND ensemble IS NOT DISTINCT FROM $2",
        organisation,
        ensemble
    )
    .execute(db)
    .await?;
    Ok(())
}
