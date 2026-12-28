// SPDX-License-Identifier: AGPL-3.0-or-later
//! Links for people without an account.

use notenwart_core::guests::{DAYS, Details};
use sqlx::{PgConnection, PgExecutor, PgPool, Result};
use uuid::Uuid;

/// A link as those who look after the ensemble see it. The link itself nobody sees again.
#[derive(Debug, Clone)]
pub struct Link {
    pub id: Uuid,
    pub name: String,
    /// How many of its parts it still shows.
    pub parts: i64,
    pub expires_on: String,
    pub expired: bool,
    pub revoked: bool,
    /// The day it was last opened.
    pub last_used_on: Option<String>,
    pub created_by: Option<Uuid>,
}

/// Those that work first, the one that ends last on top.
pub async fn list(db: impl PgExecutor<'_>, ensemble: Uuid) -> Result<Vec<Link>> {
    sqlx::query_as!(
        Link,
        r#"SELECT g.id, g.name, to_char(g.expires_on, 'YYYY-MM-DD') AS "expires_on!",
                  g.expires_on < current_date AS "expired!", g.revoked_at IS NOT NULL AS "revoked!",
                  to_char(g.last_used_at, 'YYYY-MM-DD') AS last_used_on, g.created_by,
                  (SELECT count(*) FROM notenwart.guest_link_parts l JOIN notenwart.parts p ON p.id = l.part
                   JOIN notenwart.ensemble_works e ON e.work = p.work AND e.ensemble = g.ensemble
                   WHERE l.link = g.id) AS "parts!"
           FROM notenwart.guest_links g WHERE g.ensemble = $1
           ORDER BY g.revoked_at IS NOT NULL OR g.expires_on < current_date, g.expires_on DESC, g.created_at"#,
        ensemble
    )
    .fetch_all(db)
    .await
}

/// Makes a link that is opened with what has this hash. None if a part is of no work of the ensemble, or the day is not
/// among the next ones.
pub async fn insert(db: &PgPool, ensemble: Uuid, hash: &[u8], details: &Details, by: Uuid) -> Result<Option<Uuid>> {
    let mut tx = db.begin().await?;
    let id = sqlx::query_scalar!(
        "INSERT INTO notenwart.guest_links (ensemble, name, token_hash, expires_on, created_by)
         SELECT $1, $2, $3, $4::text::date, $5
         WHERE $4::text::date BETWEEN current_date AND current_date + $6::integer RETURNING id",
        ensemble,
        details.name,
        hash,
        details.expires_on,
        by,
        DAYS
    );
    let Some(id) = id.fetch_optional(&mut *tx).await? else { return Ok(None) };
    let added = sqlx::query!(
        "INSERT INTO notenwart.guest_link_parts (link, part)
         SELECT $1, p.id FROM notenwart.parts p JOIN notenwart.ensemble_works e ON e.work = p.work
         WHERE e.ensemble = $2 AND p.id = ANY ($3)",
        id,
        ensemble,
        &details.parts
    );
    if added.execute(&mut *tx).await?.rows_affected() != details.parts.len() as u64 {
        return Ok(None);
    }
    tx.commit().await?;
    Ok(Some(id))
}

/// The ensemble a link is of.
pub async fn ensemble(db: impl PgExecutor<'_>, organisation: Uuid, link: Uuid) -> Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "SELECT g.ensemble FROM notenwart.guest_links g JOIN notenwart.ensembles e ON e.id = g.ensemble
         WHERE e.organisation = $1 AND g.id = $2",
        organisation,
        link
    )
    .fetch_optional(db)
    .await
}

pub async fn revoke(db: impl PgExecutor<'_>, link: Uuid) -> Result<()> {
    sqlx::query!("UPDATE notenwart.guest_links SET revoked_at = coalesce(revoked_at, now()) WHERE id = $1", link)
        .execute(db)
        .await?;
    Ok(())
}

/// Forgets links that ended so many days ago, and with them whom they were for.
pub async fn forget(db: impl PgExecutor<'_>, days: i32) -> Result<()> {
    sqlx::query!(
        "DELETE FROM notenwart.guest_links
         WHERE expires_on < current_date - $1::integer OR revoked_at < now() - make_interval(days => $1::integer)",
        days
    )
    .execute(db)
    .await?;
    Ok(())
}

/// A link that works.
#[derive(Debug, Clone)]
pub struct Open {
    pub id: Uuid,
    pub organisation: Uuid,
    pub space: String,
    pub name: String,
    pub ensemble: String,
    pub expires_on: String,
}

/// The link that is opened with what has this hash, if it works today; that it was opened is written down.
pub async fn open(db: impl PgExecutor<'_>, hash: &[u8]) -> Result<Option<Open>> {
    sqlx::query_as!(
        Open,
        r#"UPDATE notenwart.guest_links g SET last_used_at = now()
           FROM notenwart.ensembles e JOIN notenwart.libraries l ON l.organisation = e.organisation
           WHERE e.id = g.ensemble AND g.token_hash = $1 AND g.revoked_at IS NULL AND g.expires_on >= current_date
           RETURNING g.id, e.organisation, l.space, g.name, e.name AS ensemble,
                     to_char(g.expires_on, 'YYYY-MM-DD') AS "expires_on!""#,
        hash
    )
    .fetch_optional(db)
    .await
}

/// A part a guest sees.
#[derive(Debug, Clone)]
pub struct Shown {
    pub id: Uuid,
    pub document: String,
    pub label: String,
    pub title: String,
    pub composer: Option<String>,
    pub arranger: Option<String>,
    pub pages: i32,
}

/// What a link shows: the parts it names, as long as the ensemble plays their works.
pub async fn shown(db: impl PgExecutor<'_>, link: Uuid) -> Result<Vec<Shown>> {
    sqlx::query_as!(
        Shown,
        r#"SELECT p.id, p.document, p.label, w.title, w.composer, w.arranger, cardinality(p.pages) AS "pages!"
           FROM notenwart.guest_links g JOIN notenwart.guest_link_parts l ON l.link = g.id
           JOIN notenwart.parts p ON p.id = l.part JOIN notenwart.works w ON w.id = p.work
           JOIN notenwart.ensemble_works e ON e.ensemble = g.ensemble AND e.work = p.work
           WHERE g.id = $1 ORDER BY lower(w.title), w.id, p.number NULLS LAST, lower(p.label)"#,
        link
    )
    .fetch_all(db)
    .await
}

/// A link whose maker is to be told that it ends.
#[derive(Debug, Clone)]
pub struct Ending {
    pub id: Uuid,
    pub by: Uuid,
    pub ensemble: Uuid,
    pub name: String,
    pub expires_on: String,
}

/// Takes the next link that ends tomorrow or today, for good once the transaction is.
pub async fn next_ending(db: &mut PgConnection) -> Result<Option<Ending>> {
    sqlx::query_as!(
        Ending,
        r#"UPDATE notenwart.guest_links SET expiring_notified_at = now() WHERE id = (
               SELECT id FROM notenwart.guest_links
               WHERE revoked_at IS NULL AND expiring_notified_at IS NULL AND created_by IS NOT NULL
                 AND expires_on BETWEEN current_date AND current_date + 1
                 -- One made for a day or two is not news.
                 AND created_at < current_date
               ORDER BY expires_on, id LIMIT 1 FOR UPDATE SKIP LOCKED)
           RETURNING id, created_by AS "by!", ensemble, name, to_char(expires_on, 'YYYY-MM-DD') AS "expires_on!""#
    )
    .fetch_optional(db)
    .await
}
