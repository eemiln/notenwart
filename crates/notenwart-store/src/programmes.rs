// SPDX-License-Identifier: AGPL-3.0-or-later
//! Concerts of ensembles: works and breaks in one order.

use notenwart_core::programmes::{Details, Entry};
use sqlx::{PgConnection, PgExecutor, Result};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Programme {
    pub id: Uuid,
    pub ensemble: Uuid,
    pub details: Details,
}

/// A work or a break of a programme: either `work` and `title` or `label` is there.
#[derive(Debug, Clone)]
pub struct Item {
    pub programme: Uuid,
    pub work: Option<Uuid>,
    pub title: Option<String>,
    pub composer: Option<String>,
    pub arranger: Option<String>,
    pub lyricist: Option<String>,
    pub publisher: Option<String>,
    pub society_number: Option<String>,
    pub label: Option<String>,
    /// Of the work or the break.
    pub duration_seconds: Option<i32>,
    pub note: Option<String>,
}

/// The programmes of these ensembles, by date; those without one last.
pub async fn list(db: impl PgExecutor<'_>, ensembles: &[Uuid]) -> Result<Vec<Programme>> {
    let rows = sqlx::query!(
        "SELECT id, ensemble, name, to_char(date, 'YYYY-MM-DD') AS date, to_char(start_time, 'HH24:MI') AS start_time,
                venue, notes
         FROM notenwart.programmes WHERE ensemble = ANY ($1) ORDER BY date NULLS LAST, start_time, lower(name), id",
        ensembles
    )
    .fetch_all(db)
    .await?;
    let programmes = rows.into_iter().map(|row| Programme {
        id: row.id,
        ensemble: row.ensemble,
        details: Details {
            name: row.name,
            date: row.date,
            start_time: row.start_time,
            venue: row.venue,
            notes: row.notes,
        },
    });
    Ok(programmes.collect())
}

/// What is played at these programmes, each in its order.
pub async fn items(db: impl PgExecutor<'_>, programmes: &[Uuid]) -> Result<Vec<Item>> {
    sqlx::query_as!(
        Item,
        r#"SELECT i.programme, i.work, w.title AS "title?", w.composer, w.arranger, w.lyricist, w.publisher, w.society_number,
                  i.label, coalesce(w.duration_seconds, i.duration_seconds) AS duration_seconds, i.note
           FROM notenwart.programme_items i LEFT JOIN notenwart.works w ON w.id = i.work
           WHERE i.programme = ANY ($1) ORDER BY i.programme, i.position"#,
        programmes
    )
    .fetch_all(db)
    .await
}

/// The ensemble whose programme it is.
pub async fn ensemble(db: impl PgExecutor<'_>, organisation: Uuid, programme: Uuid) -> Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "SELECT p.ensemble FROM notenwart.programmes p JOIN notenwart.ensembles e ON e.id = p.ensemble
         WHERE e.organisation = $1 AND p.id = $2",
        organisation,
        programme
    )
    .fetch_optional(db)
    .await
}

pub async fn insert(db: impl PgExecutor<'_>, ensemble: Uuid, details: &Details) -> Result<Uuid> {
    sqlx::query_scalar!(
        "INSERT INTO notenwart.programmes (ensemble, name, date, start_time, venue, notes)
         VALUES ($1, $2, $3::text::date, $4::text::time, $5, $6) RETURNING id",
        ensemble,
        details.name,
        details.date,
        details.start_time,
        details.venue,
        details.notes
    )
    .fetch_one(db)
    .await
}

pub async fn update(db: impl PgExecutor<'_>, programme: Uuid, details: &Details) -> Result<()> {
    sqlx::query!(
        "UPDATE notenwart.programmes
         SET name = $2, date = $3::text::date, start_time = $4::text::time, venue = $5, notes = $6 WHERE id = $1",
        programme,
        details.name,
        details.date,
        details.start_time,
        details.venue,
        details.notes
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn remove(db: impl PgExecutor<'_>, programme: Uuid) -> Result<()> {
    sqlx::query!("DELETE FROM notenwart.programmes WHERE id = $1", programme).execute(db).await?;
    Ok(())
}

/// Puts these in place of what is played there; the works are the ensemble's already. One change after the other.
/// Whether the programme is still there.
pub async fn set_items(db: &mut PgConnection, programme: Uuid, entries: &[Entry]) -> Result<bool> {
    let there = sqlx::query_scalar!("SELECT ensemble FROM notenwart.programmes WHERE id = $1 FOR UPDATE", programme);
    let Some(ensemble) = there.fetch_optional(&mut *db).await? else { return Ok(false) };
    sqlx::query!("DELETE FROM notenwart.programme_items WHERE programme = $1", programme).execute(&mut *db).await?;
    for (position, entry) in (0..).zip(entries) {
        let (work, label, duration, note) = match entry {
            Entry::Work { work, note } => (Some(*work), None, None, note),
            Entry::Break { label, duration_seconds, note } => (None, Some(label), *duration_seconds, note),
        };
        sqlx::query!(
            "INSERT INTO notenwart.programme_items (programme, ensemble, position, work, label, duration_seconds, note)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            programme,
            ensemble,
            position,
            work,
            label,
            duration,
            note.as_deref()
        )
        .execute(&mut *db)
        .await?;
    }
    Ok(true)
}
