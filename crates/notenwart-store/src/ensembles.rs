// SPDX-License-Identifier: AGPL-3.0-or-later
//! Ensembles, who is in them and what they play there.

use std::collections::HashMap;

use sqlx::{PgConnection, PgExecutor, Result};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Ensemble {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    /// An emoji.
    pub symbol: Option<String>,
    /// As in CSS, `#rrggbb`.
    pub colour: Option<String>,
    /// The version of its logo.
    pub logo: Option<String>,
    pub members: i64,
    pub works: i64,
    /// Whether whoever asks is in it, and leads it.
    pub is_in: bool,
    pub leads: bool,
}

/// Someone in an ensemble.
#[derive(Debug, Clone)]
pub struct Member {
    pub account: Uuid,
    pub leads: bool,
}

/// An instrument someone plays in an ensemble, with a number or all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Plays {
    pub instrument: Uuid,
    pub number: Option<i16>,
}

/// A work an ensemble plays.
#[derive(Debug, Clone)]
pub struct Played {
    pub id: Uuid,
    pub title: String,
    pub composer: Option<String>,
    pub arranger: Option<String>,
    pub duration_seconds: Option<i32>,
}

#[derive(Debug, Clone)]
pub struct Membership {
    pub account: Uuid,
    pub ensemble: Uuid,
    pub name: String,
}

/// By name – all of an organisation, or one –, as the account `asker` stands to them.
pub async fn list(
    db: impl PgExecutor<'_>,
    organisation: Uuid,
    asker: Uuid,
    only: Option<Uuid>,
) -> Result<Vec<Ensemble>> {
    sqlx::query_as!(
        Ensemble,
        r#"SELECT e.id, e.name, e.description, e.symbol, e.colour, g.version AS "logo?",
                  (SELECT count(*) FROM notenwart.ensemble_members o WHERE o.ensemble = e.id) AS "members!",
                  (SELECT count(*) FROM notenwart.ensemble_works w WHERE w.ensemble = e.id) AS "works!",
                  m.account IS NOT NULL AS "is_in!", coalesce(m.leads, false) AS "leads!"
           FROM notenwart.ensembles e LEFT JOIN notenwart.logos g ON g.ensemble = e.id
                LEFT JOIN notenwart.ensemble_members m ON m.ensemble = e.id AND m.account = $2
           WHERE e.organisation = $1 AND ($3::uuid IS NULL OR e.id = $3) ORDER BY lower(e.name)"#,
        organisation,
        asker,
        only
    )
    .fetch_all(db)
    .await
}

/// Those in an ensemble with what they play.
pub async fn members(db: &mut PgConnection, ensemble: Uuid) -> Result<Vec<(Member, Vec<Plays>)>> {
    let members =
        sqlx::query_as!(Member, "SELECT account, leads FROM notenwart.ensemble_members WHERE ensemble = $1", ensemble)
            .fetch_all(&mut *db)
            .await?;
    let plays = sqlx::query!(
        "SELECT p.account, p.instrument, p.number
         FROM notenwart.ensemble_member_plays p JOIN notenwart.instruments i ON i.id = p.instrument
              JOIN notenwart.instrument_families f ON f.id = i.family
         WHERE p.ensemble = $1 ORDER BY f.sort, i.sort, lower(i.name), p.number NULLS FIRST",
        ensemble
    )
    .fetch_all(db)
    .await?;
    let mut of: HashMap<Uuid, Vec<Plays>> = HashMap::new();
    for row in plays {
        of.entry(row.account).or_default().push(Plays { instrument: row.instrument, number: row.number });
    }
    let with_plays = |member: Member| {
        let plays = of.remove(&member.account).unwrap_or_default();
        (member, plays)
    };
    Ok(members.into_iter().map(with_plays).collect())
}

/// Whether an account leads an ensemble; none if it is not in it.
pub async fn leads(db: impl PgExecutor<'_>, ensemble: Uuid, account: Uuid) -> Result<Option<bool>> {
    sqlx::query_scalar!(
        "SELECT leads FROM notenwart.ensemble_members WHERE ensemble = $1 AND account = $2",
        ensemble,
        account
    )
    .fetch_optional(db)
    .await
}

/// Puts an account into an ensemble, or changes how it is in it.
pub async fn put_member(db: &mut PgConnection, ensemble: Uuid, account: Uuid, leads: bool) -> Result<()> {
    sqlx::query!(
        "INSERT INTO notenwart.ensemble_members (ensemble, account, leads) VALUES ($1, $2, $3)
         ON CONFLICT (ensemble, account) DO UPDATE SET leads = excluded.leads",
        ensemble,
        account,
        leads
    )
    .execute(&mut *db)
    .await?;
    sqlx::query!("DELETE FROM notenwart.ensemble_member_plays WHERE ensemble = $1 AND account = $2", ensemble, account)
        .execute(db)
        .await?;
    Ok(())
}

/// Takes an account out of an ensemble; what it played and was granted there goes with it.
pub async fn remove_member(db: impl PgExecutor<'_>, ensemble: Uuid, account: Uuid) -> Result<()> {
    sqlx::query!("DELETE FROM notenwart.ensemble_members WHERE ensemble = $1 AND account = $2", ensemble, account)
        .execute(db)
        .await?;
    Ok(())
}

/// Ends that an account leads anything in an organisation.
pub async fn stop_leading(db: impl PgExecutor<'_>, organisation: Uuid, account: Uuid) -> Result<()> {
    sqlx::query!(
        "UPDATE notenwart.ensemble_members m SET leads = false FROM notenwart.ensembles e
         WHERE e.id = m.ensemble AND e.organisation = $1 AND m.account = $2 AND m.leads",
        organisation,
        account
    )
    .execute(db)
    .await?;
    Ok(())
}

/// What an ensemble plays, by title.
pub async fn works(db: impl PgExecutor<'_>, ensemble: Uuid) -> Result<Vec<Played>> {
    sqlx::query_as!(
        Played,
        "SELECT w.id, w.title, w.composer, w.arranger, w.duration_seconds
         FROM notenwart.ensemble_works e JOIN notenwart.works w ON w.id = e.work
         WHERE e.ensemble = $1 ORDER BY lower(w.title), w.created_at",
        ensemble
    )
    .fetch_all(db)
    .await
}

/// Gives works to an ensemble; those it has stay. Works that are not the organisation's are left out: returns how many
/// of them are.
/// Gives works to an ensemble, those it has stay. How many of them there are, and which it did not have.
pub async fn add_works(
    db: &mut PgConnection,
    organisation: Uuid,
    ensemble: Uuid,
    works: &[Uuid],
) -> Result<(i64, Vec<Uuid>)> {
    let new = sqlx::query_scalar!(
        "INSERT INTO notenwart.ensemble_works (ensemble, work)
         SELECT $2, id FROM notenwart.works WHERE organisation = $1 AND id = ANY ($3) ON CONFLICT DO NOTHING RETURNING work",
        organisation,
        ensemble,
        works
    )
    .fetch_all(&mut *db)
    .await?;
    let there = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM notenwart.works WHERE organisation = $1 AND id = ANY ($2)"#,
        organisation,
        works
    )
    .fetch_one(db)
    .await?;
    Ok((there, new))
}

/// Takes a work from an ensemble: it leaves its programmes too, and single parts of it granted there are no longer.
/// Whether it had it.
pub async fn remove_work(db: &mut PgConnection, ensemble: Uuid, work: Uuid) -> Result<bool> {
    sqlx::query!(
        "DELETE FROM notenwart.part_grants g USING notenwart.parts p
         WHERE p.id = g.part AND g.ensemble = $1 AND p.work = $2",
        ensemble,
        work
    )
    .execute(&mut *db)
    .await?;
    let removed =
        sqlx::query!("DELETE FROM notenwart.ensemble_works WHERE ensemble = $1 AND work = $2", ensemble, work);
    Ok(removed.execute(db).await?.rows_affected() > 0)
}

pub async fn update(db: impl PgExecutor<'_>, id: Uuid, name: &str, description: Option<&str>) -> Result<()> {
    sqlx::query!("UPDATE notenwart.ensembles SET name = $2, description = $3 WHERE id = $1", id, name, description)
        .execute(db)
        .await?;
    Ok(())
}

/// Gives it a symbol and a colour, or takes them away.
pub async fn set_look(db: impl PgExecutor<'_>, id: Uuid, symbol: Option<&str>, colour: Option<&str>) -> Result<()> {
    sqlx::query!("UPDATE notenwart.ensembles SET symbol = $2, colour = $3 WHERE id = $1", id, symbol, colour)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn remove(db: impl PgExecutor<'_>, id: Uuid) -> Result<()> {
    sqlx::query!("DELETE FROM notenwart.ensembles WHERE id = $1", id).execute(db).await?;
    Ok(())
}

/// Everyone in every ensemble of an organisation, by the ensemble's name.
pub async fn memberships(db: impl PgExecutor<'_>, organisation: Uuid) -> Result<Vec<Membership>> {
    sqlx::query_as!(
        Membership,
        "SELECT m.account, m.ensemble, e.name
         FROM notenwart.ensemble_members m JOIN notenwart.ensembles e ON e.id = m.ensemble
         WHERE e.organisation = $1 ORDER BY lower(e.name)",
        organisation
    )
    .fetch_all(db)
    .await
}

pub async fn insert(db: &mut PgConnection, organisation: Uuid, name: &str, description: Option<&str>) -> Result<Uuid> {
    sqlx::query_scalar!(
        "INSERT INTO notenwart.ensembles (organisation, name, description) VALUES ($1, $2, $3) RETURNING id",
        organisation,
        name,
        description
    )
    .fetch_one(db)
    .await
}

/// Puts an account into an ensemble, if it is not in it.
pub async fn add_member(db: &mut PgConnection, ensemble: Uuid, account: Uuid) -> Result<()> {
    sqlx::query!(
        "INSERT INTO notenwart.ensemble_members (ensemble, account) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        ensemble,
        account
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Lets a member play an instrument, with a number or all of them.
pub async fn add_plays(
    db: &mut PgConnection,
    ensemble: Uuid,
    account: Uuid,
    instrument: Uuid,
    number: Option<i16>,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO notenwart.ensemble_member_plays (ensemble, account, instrument, number)
         VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
        ensemble,
        account,
        instrument,
        number
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Takes an account out of every ensemble of an organisation; what they played and were granted there goes with it.
/// Returns how many it was in.
pub async fn leave_all(db: impl PgExecutor<'_>, organisation: Uuid, account: Uuid) -> Result<u64> {
    let left = sqlx::query!(
        "DELETE FROM notenwart.ensemble_members m USING notenwart.ensembles e
         WHERE e.id = m.ensemble AND e.organisation = $1 AND m.account = $2",
        organisation,
        account
    )
    .execute(db)
    .await?;
    Ok(left.rows_affected())
}
