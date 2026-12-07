// SPDX-License-Identifier: AGPL-3.0-or-later
// Needs PostgreSQL: DATABASE_URL (see .env.example); every test gets its own database.

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::json;
use sqlx::PgPool;

use common::{Client, TestApp};
use notenwart_app::auth::Role;

/// `GET /api/monitoring` with the given `Authorization` header (none: without).
async fn read(client: &Client, authorization: Option<&str>) -> (StatusCode, serde_json::Value) {
    let mut request = Request::get("/api/monitoring");
    if let Some(value) = authorization {
        request = request.header("authorization", value);
    }
    let (status, body, _) = client.send(request.body(Body::empty()).unwrap()).await;
    let value = if body.is_empty() { serde_json::Value::Null } else { serde_json::from_slice(&body).unwrap() };
    (status, value)
}

/// Makes a token as the admin and returns (id, token).
async fn make(app: &TestApp, name: &str) -> (String, String) {
    let (status, made) = app.admin.json("POST", "/api/monitoring-tokens", Some(json!({ "name": name }))).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    (made["id"].as_str().unwrap().to_string(), made["token"].as_str().unwrap().to_string())
}

#[sqlx::test(migrator = "notenwart_store::MIGRATOR")]
async fn a_token_reads_the_counts_and_is_shown_once(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    app.user(Role::Member, "Mia").await;
    app.admin.json("POST", "/api/ensembles", Some(json!({ "name": "Band" }))).await;
    app.admin.json("POST", "/api/works", Some(json!({ "title": "Polka" }))).await;

    let (status, made) =
        app.admin.json("POST", "/api/monitoring-tokens", Some(json!({ "name": " Homepage tile " }))).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(made["name"], "Homepage tile");
    let token = made["token"].as_str().unwrap();
    assert!(token.starts_with("nwm_") && token.len() > 40, "{token}");

    // The token is shown this once: the list has the token's data, not the token.
    let (status, list) = app.admin.json("GET", "/api/monitoring-tokens", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert!(list[0].get("token").is_none(), "{list}");
    assert_eq!(list[0]["revoked"], false);
    assert!(list[0]["lastUsedAt"].is_null());
    // The server keeps only a hash.
    let plain: i64 = sqlx::query_scalar("SELECT count(*) FROM monitoring_tokens WHERE token_hash = $1")
        .bind(token.as_bytes())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(plain, 0);

    let (status, counts) = read(&app.anonymous(), Some(&format!("Bearer {token}"))).await;
    assert_eq!(status, StatusCode::OK, "{counts}");
    assert_eq!(counts["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(counts["people"], 2);
    assert_eq!(counts["ensembles"], 1);
    assert_eq!(counts["works"], 1);
    assert_eq!(counts["parts"], 0);
    assert_eq!(counts["recordings"], 0);
    assert_eq!(counts["storedBytes"], 0);
    // Counts and nothing else: no names, no emails.
    assert_eq!(counts.as_object().unwrap().len(), 7);
    // The scheme is case-insensitive.
    assert_eq!(read(&app.anonymous(), Some(&format!("bearer {token}"))).await.0, StatusCode::OK);

    // Use is recorded.
    let (_, list) = app.admin.json("GET", "/api/monitoring-tokens", None).await;
    assert!(list[0]["lastUsedAt"].is_string(), "{list}");
}

#[sqlx::test(migrator = "notenwart_store::MIGRATOR")]
async fn a_token_opens_nothing_else_and_wrong_ones_open_nothing(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, token) = make(&app, "Tile").await;
    let anonymous = app.anonymous();

    // Not as a sign-in: the other routes do not know it, however it is sent.
    for uri in ["/api/me", "/api/system", "/api/works", "/api/monitoring-tokens"] {
        let request = Request::get(uri).header("authorization", format!("Bearer {token}")).body(Body::empty()).unwrap();
        assert_eq!(anonymous.send(request).await.0, StatusCode::UNAUTHORIZED, "{uri}");
        let request =
            Request::get(uri).header("cookie", format!("notenwart_session={token}")).body(Body::empty()).unwrap();
        assert_eq!(anonymous.send(request).await.0, StatusCode::UNAUTHORIZED, "{uri} as a cookie");
    }
    // And a session is no monitoring token.
    let session = app.admin.cookie.clone().unwrap();
    assert_eq!(read(&anonymous, Some(&format!("Bearer {session}"))).await.0, StatusCode::UNAUTHORIZED);

    let unauthorised = StatusCode::UNAUTHORIZED;
    assert_eq!(read(&anonymous, None).await.0, unauthorised);
    assert_eq!(read(&anonymous, Some("Bearer ")).await.0, unauthorised);
    assert_eq!(read(&anonymous, Some(&token)).await.0, unauthorised, "no scheme");
    assert_eq!(read(&anonymous, Some(&format!("Basic {token}"))).await.0, unauthorised);
    assert_eq!(read(&anonymous, Some("Bearer nwm_unknown")).await.0, unauthorised);
    assert_eq!(read(&anonymous, Some(&format!("Bearer {}x", token))).await.0, unauthorised);
    assert_eq!(read(&anonymous, Some(&format!("Bearer {}", token.replacen("nwm_", "xxx_", 1)))).await.0, unauthorised);
    // Reading with a token only: no cookie needed, and the right token still works afterwards.
    assert_eq!(read(&anonymous, Some(&format!("Bearer {token}"))).await.0, StatusCode::OK);
}

#[sqlx::test(migrator = "notenwart_store::MIGRATOR")]
async fn a_revoked_token_stops_working(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (id, token) = make(&app, "Old").await;
    let (_, other) = make(&app, "Other").await;
    let bearer = format!("Bearer {token}");
    assert_eq!(read(&app.anonymous(), Some(&bearer)).await.0, StatusCode::OK);

    let uri = format!("/api/monitoring-tokens/{id}");
    assert_eq!(app.admin.json("DELETE", &uri, None).await.0, StatusCode::NO_CONTENT);
    assert_eq!(read(&app.anonymous(), Some(&bearer)).await.0, StatusCode::UNAUTHORIZED);
    // Revoking again is harmless; the other token is not affected.
    assert_eq!(app.admin.json("DELETE", &uri, None).await.0, StatusCode::NO_CONTENT);
    assert_eq!(read(&app.anonymous(), Some(&format!("Bearer {other}"))).await.0, StatusCode::OK);
    // Working tokens come first in the list; the revoked one stays, marked.
    let (_, list) = app.admin.json("GET", "/api/monitoring-tokens", None).await;
    assert_eq!(list[0]["name"], "Other");
    assert_eq!((list[1]["name"].as_str(), list[1]["revoked"].as_bool()), (Some("Old"), Some(true)));
    // An unknown one.
    let unknown = "/api/monitoring-tokens/00000000-0000-0000-0000-000000000001";
    assert_eq!(app.admin.json("DELETE", unknown, None).await.0, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "notenwart_store::MIGRATOR")]
async fn only_admins_manage_tokens(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (id, _) = make(&app, "Tile").await;
    let body = || Some(json!({ "name": "Mine" }));
    assert_eq!(app.anonymous().json("GET", "/api/monitoring-tokens", None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(app.anonymous().json("POST", "/api/monitoring-tokens", body()).await.0, StatusCode::UNAUTHORIZED);
    for (role, name) in [(Role::Librarian, "Lia"), (Role::Leader, "Lea"), (Role::Member, "Mia")] {
        let (client, _) = app.user(role, name).await;
        assert_eq!(client.json("GET", "/api/monitoring-tokens", None).await.0, StatusCode::FORBIDDEN, "{name}");
        assert_eq!(client.json("POST", "/api/monitoring-tokens", body()).await.0, StatusCode::FORBIDDEN, "{name}");
        let uri = format!("/api/monitoring-tokens/{id}");
        assert_eq!(client.json("DELETE", &uri, None).await.0, StatusCode::FORBIDDEN, "{name}");
    }
    // Nothing happened to the token.
    let (_, list) = app.admin.json("GET", "/api/monitoring-tokens", None).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["revoked"], false);
}

#[sqlx::test(migrator = "notenwart_store::MIGRATOR")]
async fn names_and_the_number_of_tokens_are_limited(pool: PgPool) {
    let app = TestApp::new(pool).await;
    for name in ["", "   ", &"x".repeat(121)] {
        let (status, _) = app.admin.json("POST", "/api/monitoring-tokens", Some(json!({ "name": name }))).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{name:?}");
    }
    // Unknown fields are refused (the answer is the extractor's own, not JSON: look at the status only).
    let request = Request::post("/api/monitoring-tokens")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "name": "x", "scope": "all" }).to_string()))
        .unwrap();
    let (status, _, _) = app.admin.send(request).await;
    assert!(status.is_client_error(), "{status}");
    let mut first = String::new();
    for i in 0..20 {
        let (id, _) = make(&app, &format!("Tile {i}")).await;
        if i == 0 {
            first = id;
        }
    }
    let (status, _) = app.admin.json("POST", "/api/monitoring-tokens", Some(json!({ "name": "One too many" }))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    // A revoked token makes room.
    app.admin.json("DELETE", &format!("/api/monitoring-tokens/{first}"), None).await;
    make(&app, "Again").await;
}
