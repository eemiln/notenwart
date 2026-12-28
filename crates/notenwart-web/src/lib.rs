// SPDX-License-Identifier: AGPL-3.0-or-later
//! The web app of notenwart, built in: its page, scripts and styles, served from the binary with a
//! Content-Security-Policy that allows nothing from elsewhere. It talks to notenwart through the API only.

use axum::{
    Router,
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::get,
};
use kernoid_embed::{Folder, Web};

/// Where the web app is.
pub const PATH: &str = "/notenwart/";

/// Built by `pnpm build` in `web/` of the repository into this crate; a build without it says so.
static WEB_APP: Folder = kernoid_embed::folder!("web");

/// `wasm-unsafe-eval` lets WebAssembly run, which draws the PDFs, and no JavaScript made from text;
/// `blob:` lets the browser say how long a recording is before it is uploaded.
const POLICY: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data:; \
media-src 'self' blob:; font-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

const NO_WEB_APP: &str = "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>notenwart</title>\
<h1>notenwart</h1><p>The API is at <code>/notenwart/api/v1</code>. This build has no web app – run \
<code>pnpm build</code> in <code>web/</code> and build again.</p>";

/// What a browser that used 0.1.0 at this address asks for: its web app was at `/`, with a service worker that goes on
/// showing it from its cache. This one takes its place, removes what it kept – sheet music too – and then itself.
const LAST_WORKER: &str = include_str!("last-worker.js");

/// The licences of what others made and is in the web app; nothing in a build without it.
pub fn licenses() -> Option<&'static str> {
    WEB_APP.get("licenses.txt").and_then(|file| std::str::from_utf8(file.data()).ok())
}

/// Everything below [`PATH`] that no other route has: a file of the app, or the app itself, which routes by the address.
pub fn routes() -> Router {
    let last_worker = [(header::CONTENT_TYPE, "text/javascript; charset=utf-8"), (header::CACHE_CONTROL, "no-cache")];
    Router::new()
        .route(PATH, get(answer))
        .route(&format!("{PATH}{{*path}}"), get(answer))
        .route("/service-worker.js", get(async move || (last_worker, LAST_WORKER)))
}

async fn answer(uri: Uri, headers: HeaderMap) -> Response {
    let path = uri.path().strip_prefix(PATH).unwrap_or_default();
    if path.starts_with("api/") {
        // What the API does not have is not a page.
        return StatusCode::NOT_FOUND.into_response();
    }
    Web::new(&WEB_APP, POLICY).not_built(NO_WEB_APP).answer(path, &headers)
}

#[cfg(test)]
mod tests {
    use axum::{body::Body, http::Request};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    use super::*;

    async fn page(path: &str) -> Response {
        routes().oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap()
    }

    #[tokio::test]
    async fn every_page_is_the_app() {
        for path in ["/notenwart/", "/notenwart/people"] {
            let page = page(path).await;
            assert_eq!(page.status(), StatusCode::OK);
            assert!(page.headers()[header::CONTENT_TYPE].to_str().unwrap().starts_with("text/html"));
            if WEB_APP.get("index.html").is_some() {
                assert_eq!(page.headers()[header::CONTENT_SECURITY_POLICY], POLICY);
                let html = page.into_body().collect().await.unwrap().to_bytes();
                assert!(String::from_utf8_lossy(&html).contains("src=\"/notenwart/assets/"));
            }
        }
    }

    #[tokio::test]
    async fn a_browser_of_the_first_version_is_let_go() {
        let page = page("/service-worker.js").await;
        assert!(page.headers()[header::CONTENT_TYPE].to_str().unwrap().starts_with("text/javascript"));
        let script = page.into_body().collect().await.unwrap().to_bytes();
        assert!(String::from_utf8_lossy(&script).contains("registration.unregister()"));
    }

    #[tokio::test]
    async fn the_app_starts_without_a_network() {
        let Some(worker) = WEB_APP.get("service-worker.js") else { return };
        // The list is JSON in a string of JavaScript.
        let worker = String::from_utf8_lossy(worker.data()).replace('\\', "");
        // Every file by its name, but the page, the worker itself and what nobody needs to play.
        for path in WEB_APP.iter().map(|file| file.path()) {
            let apart = path.ends_with(".map") || ["index.html", "service-worker.js", "licenses.txt"].contains(&path);
            assert!(worker.contains(&format!("\"{path}\"")) != apart, "{path}");
        }
    }

    #[tokio::test]
    async fn what_is_not_there_is_not_the_app() {
        for path in ["/notenwart/api/v1/nothing", "/notenwart/assets/old.js"] {
            assert_eq!(page(path).await.status(), StatusCode::NOT_FOUND, "{path}");
        }
    }
}
