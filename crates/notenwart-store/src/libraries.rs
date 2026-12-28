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
    /// Whether pictures of people are shown.
    pub pictures: bool,
    /// The version of its logo.
    pub logo: Option<String>,
}

pub async fn find(db: impl PgExecutor<'_>, organisation: Uuid) -> Result<Option<Library>> {
    sqlx::query_as!(
        Library,
        r#"SELECT space, staff, language, pictures, g.version AS "logo?"
           FROM notenwart.libraries l LEFT JOIN notenwart.logos g ON g.organisation = l.organisation AND g.ensemble IS NULL
           WHERE l.organisation = $1"#,
        organisation
    )
    .fetch_optional(db)
    .await
}

/// The organisations with a library.
pub async fn organisations(db: impl PgExecutor<'_>) -> Result<Vec<Uuid>> {
    sqlx::query_scalar!("SELECT organisation FROM notenwart.libraries ORDER BY created_at").fetch_all(db).await
}

pub async fn insert(db: &mut PgConnection, organisation: Uuid, space: &str, staff: &str, language: &str) -> Result<()> {
    sqlx::query!(
        "INSERT INTO notenwart.libraries (organisation, space, staff, language) VALUES ($1, $2, $3, $4)",
        organisation,
        space,
        staff,
        language
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn show_pictures(db: impl PgExecutor<'_>, organisation: Uuid, pictures: bool) -> Result<()> {
    sqlx::query!("UPDATE notenwart.libraries SET pictures = $2 WHERE organisation = $1", organisation, pictures)
        .execute(db)
        .await?;
    Ok(())
}

/// Removes the library of an organisation with everything in it.
pub async fn remove(db: impl PgExecutor<'_>, organisation: Uuid) -> Result<()> {
    sqlx::query!("DELETE FROM notenwart.libraries WHERE organisation = $1", organisation).execute(db).await?;
    Ok(())
}

/// How much a library holds, and which steps of setting it up its admins ticked.
#[derive(Debug, Clone)]
pub struct Holds {
    pub ensembles: i64,
    pub works: i64,
    pub parts: i64,
    pub recordings: i64,
    pub steps_done: Vec<String>,
}

pub async fn holds(db: impl PgExecutor<'_>, organisation: Uuid) -> Result<Holds> {
    sqlx::query_as!(
        Holds,
        r#"SELECT (SELECT count(*) FROM notenwart.ensembles WHERE organisation = $1) AS "ensembles!",
                  (SELECT count(*) FROM notenwart.works WHERE organisation = $1) AS "works!",
                  (SELECT count(*) FROM notenwart.parts p JOIN notenwart.works w ON w.id = p.work
                   WHERE w.organisation = $1) AS "parts!",
                  (SELECT count(*) FROM notenwart.recordings r JOIN notenwart.works w ON w.id = r.work
                   WHERE w.organisation = $1) AS "recordings!",
                  steps_done
           FROM notenwart.libraries WHERE organisation = $1"#,
        organisation
    )
    .fetch_one(db)
    .await
}

pub async fn tick(db: impl PgExecutor<'_>, organisation: Uuid, step: &str, done: bool) -> Result<()> {
    sqlx::query!(
        "UPDATE notenwart.libraries
         SET steps_done = array_remove(steps_done, $2) || CASE WHEN $3 THEN ARRAY[$2] ELSE '{}' END
         WHERE organisation = $1",
        organisation,
        step,
        done
    )
    .execute(db)
    .await?;
    Ok(())
}
