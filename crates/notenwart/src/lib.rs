// SPDX-License-Identifier: AGPL-3.0-or-later
//! notenwart put together: aktujo's server with kernoid built in, notenwart's tables, API and web app on it.

use std::{path::Path, sync::Arc};

use aktujo_server::{Accounts, Brand, First, Made, Program, Server, Settings};
use axum::Router;
use kernoid_accounts::Identity;
use kernoid_runtime::{
    bail, ensure,
    error::{Context, Result},
};
use kernoid_store::events::EventStore;
use notenwart_service::{Filing, Music, Service, Upkeep};
use tokio_util::sync::CancellationToken;

/// The schema aktujo has its tables and kernoid's in unless the settings say otherwise, and the one they are in here.
const SCHEMAS: (&str, &str) = ("aktujo", "kernoid");

/// Reads the settings: aktujo's, whose accounts are the server's own.
pub fn settings(path: &Path) -> Result<Settings> {
    ready(Settings::load(path).with_context(|| format!("the settings in {}", path.display()))?)
}

/// Settings as notenwart runs with them.
pub fn ready(mut settings: Settings) -> Result<Settings> {
    let Accounts::Kernoid(config) = &mut settings.accounts else {
        bail!("notenwart keeps its accounts itself: [kernoid], not [provider]");
    };
    let schema = &mut config.database.schema;
    if schema.as_deref() == Some(SCHEMAS.0) {
        *schema = Some(SCHEMAS.1.into());
    }
    ensure!(schema.as_deref() != Some("notenwart"), "kernoid.database.schema: notenwart's own tables are in notenwart");
    Ok(settings)
}

/// Sets up an empty server: its first organisation and the administrator.
pub async fn set_up(settings: &Settings, first: First) -> Result<Made> {
    Ok(aktujo_server::set_up(settings, first).await?)
}

/// How notenwart looks where people sign in and in the mail they get, in place of kernoid: copies from notenwart/brand.
/// The logos are PNG, as mail shows no SVG.
fn brand() -> Result<Brand> {
    let on_light = include_bytes!("../brand/notenwart-lockup-on-light-1200.png").as_slice();
    let on_dark = include_bytes!("../brand/notenwart-lockup-on-dark-1200.png").as_slice();
    let icon = include_bytes!("../brand/notenwart-icon-512.png").as_slice();
    let brand = Brand::new("notenwart").and_then(|brand| brand.logo(on_light, on_dark)?.icon(icon));
    brand.and_then(|brand| brand.accent("#1d2b45", "#d9a441")).context("the brand")
}

/// Starts the server until `shutdown`, with everything it answers. The program called `aktujo_service::work_apart` first
/// in its `main`.
pub async fn start(settings: Settings, shutdown: CancellationToken) -> Result<(Server, Router)> {
    start_with(settings, Program::new(), shutdown).await
}

/// As [`start`], on a program that says something already: a test that it does without processes of their own for PDFs.
pub async fn start_with(settings: Settings, program: Program, shutdown: CancellationToken) -> Result<(Server, Router)> {
    let Accounts::Kernoid(config) = &settings.accounts else { bail!("the accounts are not the server's own") };
    let public_url = settings.public_url.clone();
    let db = notenwart_store::open(&config.database).await.context("notenwart's tables")?;
    // The holder is asked while the server starts already – after a backup was restored –, before its identity is there.
    let mut few = config.database.clone();
    few.max_connections = 2;
    let reading = Identity::new(EventStore::new(kernoid_store::connect(&few).await.context("the accounts")?));
    let (tables, kept, filing) = (db.clone(), db.clone(), Filing::default());
    let held = filing.clone();
    let program = program
        .brand(brand()?)
        // The library is the one space there is; an administrator sets it up.
        .without_own_spaces()
        .holder(move |organisations| Arc::new(Music::new(tables, reading, organisations.clone())))
        .jobs(move |organisations| Upkeep::new(kept, organisations.clone(), held).handlers())
        .web_app(notenwart_web::PATH);
    let server = Server::start_with(settings, program, shutdown).await?;
    let kernoid = server.kernoid().context("the server has no accounts of its own")?;
    let queue = kernoid.queue().clone();
    Upkeep::schedule(&queue).await.context("the jobs")?;
    let service = Service::new(db, kernoid.state().identity.clone(), queue, filing, &public_url);
    let (quick, transfers) = notenwart_api::routes(service);
    let app = server.router_with(quick.merge(notenwart_web::routes()), transfers);
    Ok((server, app))
}

/// Runs the server until the process is told to stop.
pub async fn run(settings: Settings) -> Result<()> {
    if let Accounts::Kernoid(config) = &settings.accounts {
        let filter = kernoid_runtime::logging::Filter::from_setting_or_env(config.log.filter.as_deref())?;
        kernoid_runtime::logging::init(filter, config.log.format, None::<()>)?;
    }
    let shutdown = CancellationToken::new();
    let told = shutdown.clone();
    tokio::spawn(async move {
        kernoid_runtime::serve::shutdown_signal().await;
        told.cancel();
    });
    let url = format!("{}{}", settings.public_url, notenwart_web::PATH);
    let (server, app) = start(settings, shutdown).await?;
    tracing::info!(url, "notenwart is ready");
    Ok(server.serve_app(app).await?)
}
