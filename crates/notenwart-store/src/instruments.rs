// SPDX-License-Identifier: AGPL-3.0-or-later
//! The instruments of an organisation, in families.

use notenwart_core::instruments::Family;
use sqlx::{PgConnection, PgExecutor, Result};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Instrument {
    pub id: Uuid,
    pub name: String,
    pub family: String,
    pub transposition: Option<String>,
    pub aliases: Vec<String>,
}

/// In the organisation's order: by family, then within it.
pub async fn list(db: impl PgExecutor<'_>, organisation: Uuid) -> Result<Vec<Instrument>> {
    sqlx::query_as!(
        Instrument,
        "SELECT i.id, i.name, f.name AS family, i.transposition, i.aliases
         FROM notenwart.instruments i JOIN notenwart.instrument_families f ON f.id = i.family
         WHERE i.organisation = $1 ORDER BY f.sort, lower(f.name), i.sort, lower(i.name)",
        organisation
    )
    .fetch_all(db)
    .await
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
