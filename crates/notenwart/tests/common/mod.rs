// SPDX-License-Identifier: AGPL-3.0-or-later
//! A server on a database of its own, for one test. `NOTENWART_TEST_POSTGRES` is the URL of a PostgreSQL in which
//! databases and roles may be made; without it these tests do nothing.
#![allow(dead_code, reason = "each test program uses its part")]

use std::{path::PathBuf, time::Duration};

use aktujo_server::{First, Server, Settings};
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
    response::Response,
};
use kernoid_accounts::{Address, Identity};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, Connection, PgConnection};
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;
use uuid::Uuid;

pub const HOST: &str = "music.example.org";
pub const PASSWORD: &str = "correct horse battery staple";
pub const API: &str = "/notenwart/api/v1";

/// Where a server of a test keeps everything.
pub struct Place {
    postgres: String,
    database: String,
    folder: PathBuf,
}

impl Place {
    /// A new, empty place; `None` without a PostgreSQL.
    pub async fn new() -> Option<Place> {
        let Ok(postgres) = std::env::var("NOTENWART_TEST_POSTGRES") else {
            eprintln!("NOTENWART_TEST_POSTGRES is not set: not tested");
            return None;
        };
        let id = Uuid::new_v4().simple().to_string();
        let place = Place {
            database: format!("notenwart_{id}"),
            folder: std::env::temp_dir().join(format!("notenwart-{id}")),
            postgres,
        };
        std::fs::create_dir_all(&place.folder).unwrap();
        place.admin(&format!("CREATE DATABASE {}", place.database)).await;
        // The role the server works as owns nothing, as in earnest.
        place.admin(&format!("CREATE ROLE {} LOGIN PASSWORD 'test'", place.database)).await;
        Some(place)
    }

    async fn admin(&self, statement: &str) {
        let mut admin = PgConnection::connect(&self.postgres).await.unwrap();
        sqlx::query(AssertSqlSafe(statement.to_owned())).execute(&mut admin).await.unwrap();
        admin.close().await.unwrap();
    }

    /// The database, as its owner.
    pub async fn database(&self) -> PgConnection {
        let (server, _) = self.postgres.rsplit_once('/').unwrap();
        PgConnection::connect(&format!("{server}/{}", self.database)).await.unwrap()
    }

    pub fn settings(&self) -> Settings {
        let (server, _) = self.postgres.rsplit_once('/').unwrap();
        let host = server.rsplit(['@', '/']).next().unwrap();
        let toml = format!(
            r#"
            public_url = "https://{HOST}"
            key_file = '{folder}/key'
            [kernoid.http]
            listen = "127.0.0.1:0"
            [kernoid.database]
            url = "postgres://{database}:test@{host}/{database}"
            migrate_url = "{server}/{database}"
            max_connections = 5
            [kernoid.blob]
            kind = "folder"
            path = '{folder}/originals'
            [kernoid.encryption]
            main_key = "{main}"
            "#,
            folder = self.folder.display(),
            database = self.database,
            main = "11".repeat(32),
        );
        notenwart::ready(Settings::read(&toml, vec![]).unwrap()).unwrap()
    }

    /// A server with its first organisation, whose administrator is `ada@one.example`, without a library.
    pub async fn server(&self) -> Running {
        let first =
            First { organisation: "One".into(), administrator: "ada@one.example".into(), name: Some("Ada".into()) };
        let made = notenwart::set_up(&self.settings(), first).await.unwrap();
        assert!(made.created && made.link.is_some());
        let running = self.start().await;
        running.password("ada@one.example").await;
        running
    }

    pub async fn start(&self) -> Running {
        let (server, app) = notenwart::start(self.settings(), CancellationToken::new()).await.unwrap();
        Running { server, app }
    }

    /// Removes the database and the folder.
    pub async fn remove(self) {
        self.admin(&format!("DROP DATABASE {} WITH (FORCE)", self.database)).await;
        self.admin(&format!("DROP ROLE {}", self.database)).await;
        std::fs::remove_dir_all(&self.folder).unwrap();
    }
}

pub struct Running {
    pub server: Server,
    pub app: Router,
}

impl Running {
    pub fn identity(&self) -> &Identity {
        &self.server.kernoid().unwrap().state().identity
    }

    /// The id of the account of an address, contact addresses too.
    pub async fn account(&self, address: &str) -> Uuid {
        let instance = self.identity().instance_by_host(HOST).await.unwrap().unwrap().id;
        self.identity().contact_holder(instance, address).await.unwrap().unwrap()
    }

    /// Gives an account [`PASSWORD`].
    pub async fn password(&self, address: &str) {
        self.identity().set_password(self.account(address).await, PASSWORD, "test").await.unwrap();
    }

    /// Another organisation with an account in it.
    pub async fn organisation(&self, name: &str, domain: &str, address: &str) -> Uuid {
        let identity = self.identity();
        let instance = identity.instance_by_host(HOST).await.unwrap().unwrap().id;
        let tenant = identity.add_tenant(instance, name, "test").await.unwrap();
        let domain = kernoid_accounts::DomainName::parse(domain).unwrap();
        identity.add_tenant_domain(instance, tenant, &domain, "test").await.unwrap();
        identity.trust_tenant_domain(instance, tenant, &domain, "test").await.unwrap();
        identity.add_account(tenant, &Address::parse(address).unwrap(), "Eve", "test").await.unwrap();
        self.password(address).await;
        tenant
    }

    /// Signs in with [`PASSWORD`]; the token.
    pub async fn sign_in(&self, address: &str) -> String {
        let body = json!({ "address": address, "password": PASSWORD });
        let (status, answer) = self.send("POST", "/v1/sessions", "", body).await;
        assert_eq!(status, StatusCode::CREATED, "{answer}");
        answer["token"].as_str().unwrap().to_owned()
    }

    /// The administrator's token, with a library set up.
    pub async fn with_library(&self) -> String {
        let ada = self.sign_in("ada@one.example").await;
        let (status, answer) = self.api("POST", "/library", &ada, json!({"name": "Notes", "language": "de"})).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
        ada
    }

    /// Adds someone to the library and signs them in.
    pub async fn person(&self, admin: &str, address: &str, role: &str) -> String {
        let new = json!({"name": address, "address": address, "role": role});
        let (status, answer) = self.api("POST", "/people", admin, new).await;
        assert_eq!(status, StatusCode::CREATED, "{answer}");
        self.password(address).await;
        self.sign_in(address).await
    }

    /// Asks notenwart's API.
    pub async fn api(&self, method: &str, path: &str, token: &str, body: Value) -> (StatusCode, Value) {
        self.send(method, &format!("{API}{path}"), token, body).await
    }

    /// Sends JSON – none for `null` – with a token, or without for `""`.
    pub async fn send(&self, method: &str, path: &str, token: &str, body: Value) -> (StatusCode, Value) {
        let answer = self.answer(method, path, token, body).await;
        let status = answer.status();
        let bytes = axum::body::to_bytes(answer.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    pub async fn answer(&self, method: &str, path: &str, token: &str, body: Value) -> Response {
        let mut request = Request::builder().method(method).uri(path).header("host", HOST);
        request = request.header("content-type", "application/json");
        if !token.is_empty() {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let body = if body.is_null() { Vec::new() } else { serde_json::to_vec(&body).unwrap() };
        self.app.clone().oneshot(request.body(Body::from(body)).unwrap()).await.unwrap()
    }
}

pub async fn until(what: &str, mut done: impl AsyncFnMut() -> bool) {
    for _ in 0..300 {
        if done().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("{what} did not happen in time");
}
