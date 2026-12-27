// SPDX-License-Identifier: AGPL-3.0-or-later
//! Ensembles, who is in them and what they play there.

use sqlx::{PgConnection, PgExecutor, Result};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Ensemble {
    pub id: Uuid,
    pub name: String,
    pub members: i64,
}

#[derive(Debug, Clone)]
pub struct Membership {
    pub account: Uuid,
    pub ensemble: Uuid,
    pub name: String,
}

/// By name, with how many are in each.
pub async fn list(db: impl PgExecutor<'_>, organisation: Uuid) -> Result<Vec<Ensemble>> {
    sqlx::query_as!(
        Ensemble,
        r#"SELECT e.id, e.name,
                  (SELECT count(*) FROM notenwart.ensemble_members m WHERE m.ensemble = e.id) AS "members!"
           FROM notenwart.ensembles e WHERE e.organisation = $1 ORDER BY lower(e.name)"#,
        organisation
    )
    .fetch_all(db)
    .await
}

/// The ensembles an account is in, by name.
pub async fn of_account(db: impl PgExecutor<'_>, organisation: Uuid, account: Uuid) -> Result<Vec<Ensemble>> {
    sqlx::query_as!(
        Ensemble,
        r#"SELECT e.id, e.name,
                  (SELECT count(*) FROM notenwart.ensemble_members o WHERE o.ensemble = e.id) AS "members!"
           FROM notenwart.ensembles e JOIN notenwart.ensemble_members m ON m.ensemble = e.id
           WHERE e.organisation = $1 AND m.account = $2 ORDER BY lower(e.name)"#,
        organisation,
        account
    )
    .fetch_all(db)
    .await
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

pub async fn insert(db: &mut PgConnection, organisation: Uuid, name: &str) -> Result<Uuid> {
    sqlx::query_scalar!(
        "INSERT INTO notenwart.ensembles (organisation, name) VALUES ($1, $2) RETURNING id",
        organisation,
        name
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
