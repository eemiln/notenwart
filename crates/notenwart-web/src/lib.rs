// SPDX-License-Identifier: AGPL-3.0-or-later
//! The web app of notenwart, built in: its page, scripts and styles, served from the binary with a
//! Content-Security-Policy that allows nothing from elsewhere. It talks to notenwart through the API only.

use axum::{
    Router,
    http::{StatusCode, Uri, header},
    response::{Html, IntoResponse, Response},
    routing::get,
};

/// Where the web app is.
pub const PATH: &str = "/notenwart/";

/// Built by `pnpm build` in `web/` of the repository into this crate; a build without it says so.
#[derive(rust_embed::Embed)]
#[folder = "web"]
#[allow_missing = true]
struct WebApp;

const POLICY: &str = "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; \
font-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

const NO_WEB_APP: &str = "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>notenwart</title>\
<h1>notenwart</h1><p>The API is at <code>/notenwart/api/v1</code>. This build has no web app – run \
<code>pnpm build</code> in <code>web/</code> and build again.</p>";

/// Everything below [`PATH`] that no other route has: a file of the app, or the app itself, which routes by the address.
pub fn routes() -> Router {
    Router::new().route(PATH, get(answer)).route(&format!("{PATH}{{*path}}"), get(answer))
}

async fn answer(uri: Uri) -> Response {
    let path = uri.path().strip_prefix(PATH).unwrap_or_default();
    // A path the API does not have is not a page, nor is a file of an earlier version.
    let is_page = !path.starts_with("api/") && !path.starts_with("assets/");
    let (file, path) = match WebApp::get(path) {
        Some(file) if !path.is_empty() => (file, path),
        _ if !is_page => return StatusCode::NOT_FOUND.into_response(),
        _ => match WebApp::get("index.html") {
            Some(file) => (file, "index.html"),
            None => return Html(NO_WEB_APP).into_response(),
        },
    };
    // Built files carry their hash in their name and never change; the page itself is asked for every time.
    let cache = if path.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
    let headers = [
        (header::CONTENT_TYPE, file.metadata.mimetype().to_owned()),
        (header::CACHE_CONTROL, cache.to_owned()),
        (header::CONTENT_SECURITY_POLICY, POLICY.to_owned()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
        (header::REFERRER_POLICY, "no-referrer".to_owned()),
    ];
    (headers, file.data).into_response()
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
            if WebApp::get("index.html").is_some() {
                assert_eq!(page.headers()[header::CONTENT_SECURITY_POLICY], POLICY);
                let html = page.into_body().collect().await.unwrap().to_bytes();
                assert!(String::from_utf8_lossy(&html).contains("src=\"/notenwart/assets/"));
            }
        }
    }

    #[tokio::test]
    async fn what_is_not_there_is_not_the_app() {
        for path in ["/notenwart/api/v1/nothing", "/notenwart/assets/old.js"] {
            assert_eq!(page(path).await.status(), StatusCode::NOT_FOUND, "{path}");
        }
    }
}
