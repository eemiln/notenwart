// SPDX-License-Identifier: AGPL-3.0-or-later
//! The instruments of an organisation, in families.

use notenwart_core::instruments::Family;
use sqlx::{PgConnection, PgExecutor, Result};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Instrument {
    pub id: Uuid,
    pub name: String,
    pub family: Uuid,
    pub family_name: String,
    pub transposition: Option<String>,
    pub aliases: Vec<String>,
    /// Its place within the family.
    pub sort: i32,
    /// The parts, recordings and members' assignments that name it.
    pub uses: i64,
}

/// What of an instrument can be written.
#[derive(Debug, Clone)]
pub struct Written {
    pub name: String,
    pub family: Uuid,
    pub transposition: Option<String>,
    pub aliases: Vec<String>,
    /// None: as it is, or last for a new one.
    pub sort: Option<i32>,
}

#[derive(Debug, Clone)]
pub struct InstrumentFamily {
    pub id: Uuid,
    pub name: String,
    pub sort: i32,
    pub instruments: i64,
}

/// In the organisation's order: by family, then within it.
pub async fn list(db: impl PgExecutor<'_>, organisation: Uuid) -> Result<Vec<Instrument>> {
    sqlx::query_as!(
        Instrument,
        r#"SELECT i.id, i.name, i.family, f.name AS family_name, i.transposition, i.aliases, i.sort,
                  (SELECT count(*) FROM notenwart.parts p WHERE p.instrument = i.id)
                  + (SELECT count(*) FROM notenwart.recordings r WHERE r.instrument = i.id)
                  + (SELECT count(*) FROM notenwart.ensemble_member_plays m WHERE m.instrument = i.id) AS "uses!"
           FROM notenwart.instruments i JOIN notenwart.instrument_families f ON f.id = i.family
           WHERE i.organisation = $1 ORDER BY f.sort, lower(f.name), i.sort, lower(i.name)"#,
        organisation
    )
    .fetch_all(db)
    .await
}

/// How many of the instruments are the organisation's.
pub async fn count_of(db: impl PgExecutor<'_>, organisation: Uuid, ids: &[Uuid]) -> Result<i64> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM notenwart.instruments WHERE organisation = $1 AND id = ANY ($2)"#,
        organisation,
        ids
    )
    .fetch_one(db)
    .await
}

pub async fn insert_one(db: impl PgExecutor<'_>, organisation: Uuid, new: &Written) -> Result<Uuid> {
    sqlx::query_scalar!(
        "INSERT INTO notenwart.instruments (organisation, family, name, transposition, aliases, sort)
         VALUES ($1, $2, $3, $4, $5, coalesce($6, (SELECT coalesce(max(sort), 0) + 10 FROM notenwart.instruments
                                                   WHERE family = $2)))
         RETURNING id",
        organisation,
        new.family,
        new.name,
        new.transposition,
        &new.aliases,
        new.sort
    )
    .fetch_one(db)
    .await
}

/// Whether there is such an instrument.
pub async fn update(db: impl PgExecutor<'_>, organisation: Uuid, id: Uuid, new: &Written) -> Result<bool> {
    let updated = sqlx::query!(
        "UPDATE notenwart.instruments i SET family = $3, name = $4, transposition = $5, aliases = $6,
                sort = coalesce($7, CASE WHEN i.family = $3 THEN i.sort ELSE
                    (SELECT coalesce(max(o.sort), 0) + 10 FROM notenwart.instruments o WHERE o.family = $3) END)
         WHERE i.organisation = $1 AND i.id = $2",
        organisation,
        id,
        new.family,
        new.name,
        new.transposition,
        &new.aliases,
        new.sort
    )
    .execute(db)
    .await?;
    Ok(updated.rows_affected() > 0)
}

/// Removes an instrument nothing names any more. Whether it did.
pub async fn remove_unused(db: impl PgExecutor<'_>, organisation: Uuid, id: Uuid) -> Result<bool> {
    let removed = sqlx::query!(
        "DELETE FROM notenwart.instruments i WHERE i.organisation = $1 AND i.id = $2
           AND NOT EXISTS (SELECT 1 FROM notenwart.parts p WHERE p.instrument = i.id)
           AND NOT EXISTS (SELECT 1 FROM notenwart.recordings r WHERE r.instrument = i.id)
           AND NOT EXISTS (SELECT 1 FROM notenwart.ensemble_member_plays m WHERE m.instrument = i.id)",
        organisation,
        id
    )
    .execute(db)
    .await?;
    Ok(removed.rows_affected() > 0)
}

/// Lets everything that names the instrument `gone` name `stays`, and removes it. Whoever played both with the same
/// number plays one.
pub async fn merge(db: &mut PgConnection, gone: Uuid, stays: Uuid, aliases: &[String]) -> Result<()> {
    sqlx::query!("UPDATE notenwart.parts SET instrument = $2 WHERE instrument = $1", gone, stays)
        .execute(&mut *db)
        .await?;
    sqlx::query!("UPDATE notenwart.recordings SET instrument = $2 WHERE instrument = $1", gone, stays)
        .execute(&mut *db)
        .await?;
    sqlx::query!(
        "INSERT INTO notenwart.ensemble_member_plays (ensemble, account, instrument, number)
         SELECT ensemble, account, $2, number FROM notenwart.ensemble_member_plays WHERE instrument = $1
         ON CONFLICT DO NOTHING",
        gone,
        stays
    )
    .execute(&mut *db)
    .await?;
    sqlx::query!("DELETE FROM notenwart.instruments WHERE id = $1", gone).execute(&mut *db).await?;
    sqlx::query!("UPDATE notenwart.instruments SET aliases = $2 WHERE id = $1", stays, aliases).execute(db).await?;
    Ok(())
}

pub async fn families(db: impl PgExecutor<'_>, organisation: Uuid) -> Result<Vec<InstrumentFamily>> {
    sqlx::query_as!(
        InstrumentFamily,
        r#"SELECT f.id, f.name, f.sort,
                  (SELECT count(*) FROM notenwart.instruments i WHERE i.family = f.id) AS "instruments!"
           FROM notenwart.instrument_families f WHERE f.organisation = $1 ORDER BY f.sort, lower(f.name)"#,
        organisation
    )
    .fetch_all(db)
    .await
}

/// Writes a new family; without a place it is the last one.
pub async fn insert_family(db: impl PgExecutor<'_>, organisation: Uuid, name: &str, sort: Option<i32>) -> Result<Uuid> {
    sqlx::query_scalar!(
        "INSERT INTO notenwart.instrument_families (organisation, name, sort)
         VALUES ($1, $2, coalesce($3, (SELECT coalesce(max(sort), 0) + 10 FROM notenwart.instrument_families
                                       WHERE organisation = $1)))
         RETURNING id",
        organisation,
        name,
        sort
    )
    .fetch_one(db)
    .await
}

/// Whether there is such a family.
pub async fn update_family(
    db: impl PgExecutor<'_>,
    organisation: Uuid,
    id: Uuid,
    name: &str,
    sort: Option<i32>,
) -> Result<bool> {
    let updated = sqlx::query!(
        "UPDATE notenwart.instrument_families SET name = $3, sort = coalesce($4, sort)
         WHERE organisation = $1 AND id = $2",
        organisation,
        id,
        name,
        sort
    )
    .execute(db)
    .await?;
    Ok(updated.rows_affected() > 0)
}

/// Whether there was such a family; one with instruments is refused by the database ([`crate::is_gone`]).
pub async fn remove_family(db: impl PgExecutor<'_>, organisation: Uuid, id: Uuid) -> Result<bool> {
    let removed =
        sqlx::query!("DELETE FROM notenwart.instrument_families WHERE organisation = $1 AND id = $2", organisation, id);
    Ok(removed.execute(db).await?.rows_affected() > 0)
}

/// Writes families with their instruments, in the order they come in.
pub async fn insert(db: &mut PgConnection, organisation: Uuid, families: &[Family]) -> Result<()> {
    let mut sort = 0;
    for family in families {
        sort += 10;
        let id = sqlx::query_scalar!(
            "INSERT INTO notenwart.instrument_families (organisation, name, sort) VALUES ($1, $2, $3) RETURNING id",
            organisation,
            family.name,
            sort,
        )
        .fetch_one(&mut *db)
        .await?;
        for instrument in &family.instruments {
            sort += 10;
            let aliases: Vec<String> = instrument.aliases.iter().map(|&alias| alias.to_owned()).collect();
            sqlx::query!(
                "INSERT INTO notenwart.instruments (organisation, family, name, transposition, aliases, sort)
                 VALUES ($1, $2, $3, $4, $5, $6)",
                organisation,
                id,
                instrument.name,
                instrument.transposition,
                &aliases,
                sort,
            )
            .execute(&mut *db)
            .await?;
        }
    }
    Ok(())
}
