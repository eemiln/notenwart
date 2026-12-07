// SPDX-License-Identifier: AGPL-3.0-or-later

//! Monitoring tokens (`monitoring` in api/openapi.json): a token for a monitoring tool – a status page, a dashboard
//! tile – that reads the organisation's counts (people, ensembles, works, parts, recordings, storage) and nothing
//! else. It is no sign-in: it opens no other route and sees no person's data. Admins make and revoke the tokens; the
//! server keeps only a hash, and the token is shown once.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::App;
use crate::auth::{CurrentUser, check_name, hash_token, new_token};
use crate::error::{AppError, AppResult};
use notenwart_store::monitoring as db;
use notenwart_store::system as counts;

/// What a token starts with, so a leaked one is recognised as such (by secret scanners, and by eye).
const PREFIX: &str = "nwm_";
/// At most this many tokens that work at a time per organisation.
const MAX_ACTIVE: i64 = 20;

#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MonitoringToken {
    id: Uuid,
    name: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    /// Updated at most once an hour.
    #[serde(with = "time::serde::rfc3339::option")]
    last_used_at: Option<OffsetDateTime>,
    revoked: bool,
    created_by: Option<String>,
    /// Only when just created: the token itself (the server keeps only its hash).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    token: Option<String>,
}

async fn tokens(state: &App, organization_id: Uuid) -> AppResult<Vec<MonitoringToken>> {
    Ok(db::tokens(&state.pool, organization_id)
        .await?
        .into_iter()
        .map(|r| MonitoringToken {
            id: r.id,
            name: r.name,
            created_at: r.created_at,
            last_used_at: r.last_used_at,
            revoked: r.revoked,
            created_by: r.created_by,
            token: None,
        })
        .collect())
}

pub async fn list(state: &App, user: &CurrentUser) -> AppResult<Vec<MonitoringToken>> {
    user.require(user.is_admin())?;
    tokens(state, user.organization_id).await
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MonitoringTokenInput {
    name: String,
}

pub async fn create(state: &App, user: &CurrentUser, input: MonitoringTokenInput) -> AppResult<MonitoringToken> {
    user.require(user.is_admin())?;
    let name = check_name(&input.name)?;
    if db::create_select_monitoring_tokens(&state.pool, user.organization_id).await? >= MAX_ACTIVE {
        return Err(AppError::Invalid(format!("at most {MAX_ACTIVE} tokens at a time: revoke one first")));
    }
    let (random, _) = new_token();
    let token = format!("{PREFIX}{random}");
    let id = db::create_insert_monitoring_tokens(
        &state.pool,
        user.organization_id,
        &name,
        &hash_token(&token),
        user.actor(),
    )
    .await?;
    let mut made =
        tokens(state, user.organization_id).await?.into_iter().find(|t| t.id == id).ok_or(AppError::NotFound)?;
    made.token = Some(token);
    Ok(made)
}

pub async fn revoke(state: &App, user: &CurrentUser, token_id: Uuid) -> AppResult<()> {
    user.require(user.is_admin())?;
    match db::revoke_update_monitoring_tokens(&state.pool, token_id, user.organization_id).await?.rows_affected() {
        0 => Err(AppError::NotFound),
        _ => Ok(()),
    }
}

/// What a monitoring tool reads: the server's version and the organisation's counts.
#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Monitoring {
    pub version: &'static str,
    pub people: i64,
    pub ensembles: i64,
    pub works: i64,
    pub parts: i64,
    pub recordings: i64,
    /// Uploaded sources, recordings and images; parts are cut from the sources and not counted twice.
    pub stored_bytes: i64,
}

/// The counts of the organisation a token belongs to. A token that is unknown, malformed or revoked answers
/// `Unauthorized`, always the same.
pub async fn read(state: &App, token: &str) -> AppResult<Monitoring> {
    if !token.starts_with(PREFIX) {
        return Err(AppError::Unauthorized);
    }
    let valid =
        db::valid_select_monitoring_tokens(&state.pool, &hash_token(token)).await?.ok_or(AppError::Unauthorized)?;
    if valid.stale {
        db::valid_update_monitoring_tokens(&state.pool, valid.id).await?;
    }
    let c = counts::system(&state.pool, valid.organization_id).await?;
    Ok(Monitoring {
        version: env!("CARGO_PKG_VERSION"),
        people: c.people,
        ensembles: c.ensembles,
        works: c.works,
        parts: c.parts,
        recordings: c.recordings,
        stored_bytes: c.bytes,
    })
}
