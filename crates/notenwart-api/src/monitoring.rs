// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::routing::{delete, get};
use axum::{Json, Router};

use notenwart_app::App;
use notenwart_app::error::AppError;
use notenwart_app::monitoring as app;
use notenwart_app::monitoring::*;
use uuid::Uuid;

use crate::auth::SignedIn;
use crate::error::ApiResult;

pub fn router() -> Router<App> {
    Router::new()
        .route("/monitoring", get(read))
        .route("/monitoring-tokens", get(list).post(create))
        .route("/monitoring-tokens/{token_id}", delete(revoke))
}

/// The token of an `Authorization: Bearer …` header.
fn bearer(headers: &HeaderMap) -> Result<&str, AppError> {
    let value = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).ok_or(AppError::Unauthorized)?;
    match value.split_once(' ') {
        Some((scheme, token)) if scheme.eq_ignore_ascii_case("bearer") => Ok(token.trim()),
        _ => Err(AppError::Unauthorized),
    }
}

#[utoipa::path(
    get,
    path = "/monitoring",
    tag = "monitoring",
    operation_id = "getMonitoring",
    summary = "The counts of the organisation a monitoring token belongs to (monitoring token)",
    responses(
        (status = 200, description = "Version and counts.", body = Monitoring),
        (status = 401, response = crate::openapi::Unauthorized),
    ),
    security(("monitoringToken" = [])),
)]
async fn read(State(state): State<App>, headers: HeaderMap) -> ApiResult<Json<Monitoring>> {
    Ok(Json(app::read(&state, bearer(&headers)?).await?))
}

#[utoipa::path(
    get,
    path = "/monitoring-tokens",
    tag = "monitoring",
    operation_id = "listMonitoringTokens",
    summary = "The monitoring tokens (admin)",
    responses(
        (status = 200, description = "Working tokens first, newest first; never the tokens themselves.", body = Vec<MonitoringToken>),
        (status = 403, response = crate::openapi::Forbidden),
    ),
)]
async fn list(State(state): State<App>, user: SignedIn) -> ApiResult<Json<Vec<MonitoringToken>>> {
    Ok(Json(app::list(&state, &user).await?))
}

#[utoipa::path(
    post,
    path = "/monitoring-tokens",
    tag = "monitoring",
    operation_id = "createMonitoringToken",
    summary = "Make a monitoring token (admin)",
    request_body = inline(MonitoringTokenInput),
    responses(
        (status = 201, description = "Created; `token` is shown this once (only its hash is stored).", body = MonitoringToken),
        (status = 403, response = crate::openapi::Forbidden),
        (status = 422, response = crate::openapi::Invalid),
    ),
)]
async fn create(
    State(state): State<App>,
    user: SignedIn,
    Json(input): Json<MonitoringTokenInput>,
) -> ApiResult<(StatusCode, Json<MonitoringToken>)> {
    Ok((StatusCode::CREATED, Json(app::create(&state, &user, input).await?)))
}

#[utoipa::path(
    delete,
    path = "/monitoring-tokens/{tokenId}",
    tag = "monitoring",
    operation_id = "revokeMonitoringToken",
    summary = "Revoke a monitoring token (admin)",
    params(
        ("tokenId" = uuid::Uuid, Path),
    ),
    responses(
        (status = 204, description = "It no longer works."),
        (status = 403, response = crate::openapi::Forbidden),
        (status = 404, response = crate::openapi::NotFound),
    ),
)]
async fn revoke(State(state): State<App>, user: SignedIn, Path(token_id): Path<Uuid>) -> ApiResult<StatusCode> {
    app::revoke(&state, &user, token_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
