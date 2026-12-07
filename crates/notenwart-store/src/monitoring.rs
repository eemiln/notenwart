// SPDX-License-Identifier: AGPL-3.0-or-later

//! The data of `notenwart_app::monitoring`: its queries, one function each, checked at compile time against
//! `.sqlx/`.

use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug)]
pub struct TokensRow {
    pub id: Uuid,
    pub name: String,
    pub created_at: OffsetDateTime,
    pub last_used_at: Option<OffsetDateTime>,
    pub revoked: bool,
    pub created_by: Option<String>,
}

#[derive(Debug)]
pub struct ValidRow {
    pub id: Uuid,
    pub organization_id: Uuid,
    /// Not written to for an hour: time to record that it is in use.
    pub stale: bool,
}

pub async fn tokens(db: impl sqlx::PgExecutor<'_>, organization_id: Uuid) -> sqlx::Result<Vec<TokensRow>> {
    sqlx::query_as!(
        TokensRow,
        r#"SELECT t.id, t.name, t.created_at, t.last_used_at, t.revoked_at IS NOT NULL AS "revoked!",
                  u.display_name AS "created_by?"
           FROM monitoring_tokens t LEFT JOIN users u ON u.id = t.created_by
           WHERE t.organization_id = $1 ORDER BY t.revoked_at IS NOT NULL, t.created_at DESC"#,
        organization_id
    )
    .fetch_all(db)
    .await
}

pub async fn create_select_monitoring_tokens(
    db: impl sqlx::PgExecutor<'_>,
    organization_id: Uuid,
) -> sqlx::Result<i64> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM monitoring_tokens WHERE organization_id = $1 AND revoked_at IS NULL"#,
        organization_id
    )
    .fetch_one(db)
    .await
}

pub async fn create_insert_monitoring_tokens(
    db: impl sqlx::PgExecutor<'_>,
    organization_id: Uuid,
    name: &str,
    hash: &[u8],
    actor: Option<Uuid>,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar!(
        "INSERT INTO monitoring_tokens (organization_id, name, token_hash, created_by)
         VALUES ($1, $2, $3, $4) RETURNING id",
        organization_id,
        name,
        hash,
        actor
    )
    .fetch_one(db)
    .await
}

pub async fn revoke_update_monitoring_tokens(
    db: impl sqlx::PgExecutor<'_>,
    id: Uuid,
    organization_id: Uuid,
) -> sqlx::Result<sqlx::postgres::PgQueryResult> {
    sqlx::query!(
        "UPDATE monitoring_tokens SET revoked_at = coalesce(revoked_at, now())
         WHERE id = $1 AND organization_id = $2",
        id,
        organization_id
    )
    .execute(db)
    .await
}

pub async fn valid_select_monitoring_tokens(
    db: impl sqlx::PgExecutor<'_>,
    hash: &[u8],
) -> sqlx::Result<Option<ValidRow>> {
    sqlx::query_as!(
        ValidRow,
        r#"SELECT id, organization_id,
                  (last_used_at IS NULL OR last_used_at < now() - interval '1 hour') AS "stale!"
           FROM monitoring_tokens WHERE token_hash = $1 AND revoked_at IS NULL"#,
        hash
    )
    .fetch_optional(db)
    .await
}

pub async fn valid_update_monitoring_tokens(
    db: impl sqlx::PgExecutor<'_>,
    id: Uuid,
) -> sqlx::Result<sqlx::postgres::PgQueryResult> {
    sqlx::query!("UPDATE monitoring_tokens SET last_used_at = now() WHERE id = $1", id).execute(db).await
}
