// SPDX-License-Identifier: AGPL-3.0-or-later
//! Links for people without an account: who makes them, what they show, and when they show nothing any more.

mod common;

use std::net::SocketAddr;

use axum::{
    body::{Body, to_bytes},
    extract::ConnectInfo,
    http::{Method, Request, StatusCode, header},
};
use common::{HOST, band::Band, page_widths, refused, until};
use kernoid_platform::jobs::kernoid_jobs::NewJob;
use serde_json::{Value, json};
use tower::ServiceExt;

/// Asks as somebody nobody knows, from an address, with what is behind the `#` of a link.
async fn asked(band: &Band, path: &str, secret: &str, address: [u8; 4]) -> (StatusCode, Vec<u8>) {
    let mut request = Request::builder().uri(format!("/notenwart/api/v1{path}")).header(header::HOST, HOST);
    request = request.header("notenwart-guest-link", secret);
    let mut request = request.body(Body::empty()).unwrap();
    request.extensions_mut().insert(ConnectInfo(SocketAddr::from((address, 4000))));
    let answer = band.running.app.clone().oneshot(request).await.unwrap();
    let status = answer.status();
    if status.is_success() {
        assert_eq!(answer.headers()[header::CACHE_CONTROL], "no-store");
    }
    (status, to_bytes(answer.into_body(), usize::MAX).await.unwrap().into())
}

const HOME: [u8; 4] = [203, 0, 113, 7];

/// The labels a link shows; none if it does not work.
async fn shown(band: &Band, secret: &str) -> Option<Vec<String>> {
    let (status, body) = asked(band, "/guest", secret, HOME).await;
    let answer: Value = serde_json::from_slice(&body).unwrap();
    if status == StatusCode::OK {
        let parts = answer["parts"].as_array().unwrap().iter();
        return Some(parts.map(|part| part["label"].as_str().unwrap().to_owned()).collect());
    }
    refused(&(status, answer), StatusCode::NOT_FOUND, "no_such_link");
    None
}

async fn day(band: &mut Band, days: i32) -> String {
    let day = sqlx::query_scalar("SELECT to_char(current_date + $1, 'YYYY-MM-DD')").bind(days);
    day.fetch_one(&mut band.db).await.unwrap()
}

/// Makes a link to parts, and gives its secret.
async fn link(band: &Band, by: &str, name: &str, labels: &[&str], until: &str) -> String {
    let parts: Vec<_> = labels.iter().map(|label| &band.parts[*label]).collect();
    let new = json!({"name": name, "parts": parts, "expires_on": until});
    let path = format!("/ensembles/{}/guest-links", band.ensemble);
    let (status, made) = band.running.api("POST", &path, &band.tokens[by], new).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let (page, secret) = made["url"].as_str().unwrap().split_once('#').unwrap();
    assert!(page.ends_with("/notenwart/guest"), "{page}");
    secret.to_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guest_sees_what_the_link_names_and_nothing_else() {
    let Some(mut band) = Band::new().await else { return };
    let (yesterday, tomorrow, far) = (day(&mut band, -1).await, day(&mut band, 1).await, day(&mut band, 367).await);
    let path = format!("/ensembles/{}/guest-links", band.ensemble);

    // Whoever looks after the ensemble makes them, and nobody else.
    let new = |parts: Value, until: &str| json!({"name": "Max", "parts": parts, "expires_on": until});
    let horn = json!([band.parts["Horn 1"]]);
    for (name, status, code) in [
        ("hana", StatusCode::FORBIDDEN, "needs_leading"),
        ("otto", StatusCode::NOT_FOUND, "unknown_ensemble"),
        ("nora", StatusCode::NOT_FOUND, "unknown_ensemble"),
    ] {
        let token = &band.tokens[name];
        refused(&band.running.api("POST", &path, token, new(horn.clone(), &tomorrow)).await, status, code);
        refused(&band.running.api("GET", &path, token, Value::Null).await, status, code);
    }
    for (wrong, code) in [
        (new(json!([]), &tomorrow), "guest_parts"),
        (new(json!([uuid::Uuid::new_v4()]), &tomorrow), "guest_parts"),
        (new(json!([band.parts["Horn 1"], uuid::Uuid::new_v4()]), &tomorrow), "guest_parts"),
        (new(horn.clone(), &yesterday), "guest_parts"),
        (new(horn.clone(), &far), "guest_parts"),
        (new(horn.clone(), "2027-02-30"), "date"),
        (json!({"name": " ", "parts": horn, "expires_on": tomorrow}), "name"),
    ] {
        let answer = band.running.api("POST", &path, &band.tokens["lea"], wrong).await;
        refused(&answer, StatusCode::UNPROCESSABLE_ENTITY, code);
    }
    // What the ensemble does not play, its leader gives nobody.
    let other = band.running.add("/works", &band.tokens["ada"], json!({"title": "Other"})).await;
    let (_, source) = band.running.upload(&band.tokens["ada"], &other, "o.pdf", common::sample_pdf(1)).await;
    let cut = json!({"source": source["id"], "label": "Flute", "instrument": null, "number": null, "pages": [1]});
    let foreign = band.running.add(&format!("/works/{other}/parts"), &band.tokens["ada"], cut).await;
    let answer = band.running.api("POST", &path, &band.tokens["lea"], new(json!([foreign]), &tomorrow)).await;
    refused(&answer, StatusCode::UNPROCESSABLE_ENTITY, "guest_parts");

    // Two parts, and their files.
    let secret = link(&band, "lea", "Max", &["Horn 2", "Tuba"], &tomorrow).await;
    assert_eq!(shown(&band, &secret).await.unwrap(), ["Horn 2", "Tuba"]);
    let (_, about) = asked(&band, "/guest", &secret, HOME).await;
    let about: Value = serde_json::from_slice(&about).unwrap();
    assert_eq!((&about["name"], &about["ensemble"]), (&json!("Max"), &json!("Band")));
    assert!(!about.to_string().contains("one.example"), "{about}");
    let parts = band.parts.clone();
    let file = |label: &str| format!("/guest/parts/{}/file", parts[label]);
    let (status, pdf) = asked(&band, &file("Horn 2"), &secret, HOME).await;
    assert_eq!((status, page_widths(&pdf)), (StatusCode::OK, vec![200]));
    for label in ["Horn 1", "Score"] {
        assert_eq!(asked(&band, &file(label), &secret, HOME).await.0, StatusCode::NOT_FOUND, "{label}");
    }
    assert_eq!(asked(&band, &format!("/guest/parts/{foreign}/file"), &secret, HOME).await.0, StatusCode::NOT_FOUND);

    // The secret opens nothing but that: neither notenwart's API nor aktujo's nor kernoid's.
    let document: String = sqlx::query_scalar("SELECT document FROM notenwart.parts WHERE id = $1::uuid")
        .bind(&band.parts["Horn 2"])
        .fetch_one(&mut band.db)
        .await
        .unwrap();
    for path in [
        format!("/notenwart/api/v1/parts/{}/file", band.parts["Horn 2"]),
        "/notenwart/api/v1/status".to_owned(),
        "/notenwart/api/v1/music".to_owned(),
        "/aktujo/api/v1/spaces".to_owned(),
        format!("/aktujo/api/v1/spaces/{}/documents/{document}", band.space),
        format!("/aktujo/api/v1/spaces/{}/documents/{document}/original", band.space),
        "/v1/account/notifications".to_owned(),
    ] {
        let mut request = Request::builder().method(Method::GET).uri(&path).header(header::HOST, HOST);
        request = request.header("notenwart-guest-link", &secret).header("authorization", format!("Bearer {secret}"));
        let answer = band.running.app.clone().oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(answer.status(), StatusCode::UNAUTHORIZED, "{path}");
    }

    // The list has everything but the link; only a hash is kept.
    let (_, links) = band.running.api("GET", &path, &band.tokens["lib"], Value::Null).await;
    assert_eq!((&links[0]["parts"], &links[0]["expired"]), (&json!(2), &json!(false)), "{links}");
    assert!(links[0]["last_used_on"].is_string() && !links.to_string().contains(&secret));
    let kept: String = sqlx::query_scalar("SELECT coalesce(string_agg(g::text, ' '), '') FROM notenwart.guest_links g")
        .fetch_one(&mut band.db)
        .await
        .unwrap();
    assert!(kept.contains("Max") && !kept.contains(&secret));

    // A part that is deleted goes, and a work that leaves the repertoire.
    band.done("DELETE", &format!("/parts/{}", band.parts["Tuba"]), Value::Null).await;
    assert_eq!(shown(&band, &secret).await.unwrap(), ["Horn 2"]);
    let given = format!("/ensembles/{}/works/{}", band.ensemble, band.work);
    band.done("DELETE", &given, Value::Null).await;
    assert!(shown(&band, &secret).await.unwrap().is_empty());
    assert_eq!(asked(&band, &file("Horn 2"), &secret, HOME).await.0, StatusCode::NOT_FOUND);
    band.done("POST", &format!("/ensembles/{}/works", band.ensemble), json!({"works": [band.work]})).await;
    assert_eq!(shown(&band, &secret).await.unwrap(), ["Horn 2"]);

    // Stopped by whoever may: at once, for good.
    let stop = format!("/guest-links/{}", links[0]["id"].as_str().unwrap());
    for (name, status, code) in
        [("hana", StatusCode::FORBIDDEN, "needs_leading"), ("otto", StatusCode::NOT_FOUND, "unknown_guest_link")]
    {
        refused(&band.running.api("DELETE", &stop, &band.tokens[name], Value::Null).await, status, code);
    }
    assert!(shown(&band, &secret).await.is_some());
    let stopped = band.running.api("DELETE", &stop, &band.tokens["lea"], Value::Null).await;
    assert_eq!(stopped.0, StatusCode::NO_CONTENT);
    assert!(shown(&band, &secret).await.is_none());
    assert_eq!(asked(&band, &file("Horn 2"), &secret, HOME).await.0, StatusCode::NOT_FOUND);

    // Its last day counts, the one after does not.
    let secret = link(&band, "lib", "Eva", &["Horn"], &tomorrow).await;
    let ends = async |band: &mut Band, days: i32| {
        let ends = sqlx::query("UPDATE notenwart.guest_links SET expires_on = current_date + $1 WHERE name = 'Eva'");
        ends.bind(days).execute(&mut band.db).await.unwrap();
    };
    ends(&mut band, 0).await;
    assert!(shown(&band, &secret).await.is_some());
    ends(&mut band, -1).await;
    assert!(shown(&band, &secret).await.is_none());
    assert_eq!(asked(&band, &file("Horn"), &secret, HOME).await.0, StatusCode::NOT_FOUND);

    // The ensemble goes, and its links with it.
    let secret = link(&band, "lib", "Ida", &["Horn"], &tomorrow).await;
    band.done("DELETE", &format!("/ensembles/{}", band.ensemble), Value::Null).await;
    assert!(shown(&band, &secret).await.is_none());
    band.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_tries_links_is_stopped_and_whoever_made_one_is_told_that_it_ends() {
    let Some(mut band) = Band::new().await else { return };
    let (tomorrow, later) = (day(&mut band, 1).await, day(&mut band, 9).await);
    let secret = link(&band, "lea", "Max", &["Horn 2"], &tomorrow).await;
    let _ = link(&band, "lea", "Eva", &["Horn 2"], &later).await;

    // Twenty that are none, then not even the right one; from elsewhere it still works.
    let stranger = [198, 51, 100, 9];
    for n in 0..20 {
        assert_eq!(asked(&band, "/guest", &format!("{n}"), stranger).await.0, StatusCode::NOT_FOUND, "{n}");
    }
    let (status, answer) = asked(&band, "/guest", &secret, stranger).await;
    refused(&(status, serde_json::from_slice(&answer).unwrap()), StatusCode::TOO_MANY_REQUESTS, "wait");
    let file = format!("/guest/parts/{}/file", band.parts["Horn 2"]);
    assert_eq!(asked(&band, &file, &secret, stranger).await.0, StatusCode::TOO_MANY_REQUESTS);
    assert!(shown(&band, &secret).await.is_some());

    // The one that ends tomorrow, once; one made today for tomorrow would be no news.
    let notices = async |band: &Band, name: &str| -> Vec<String> {
        let path = "/v1/account/notifications";
        let (_, inbox) = band.running.send("GET", path, &band.tokens[name], Value::Null).await;
        let notices = inbox["notices"].as_array().unwrap().iter().filter(|notice| notice["program"] == "notenwart");
        notices.map(|notice| notice["title"].as_str().unwrap().to_owned()).collect()
    };
    sqlx::query("UPDATE notenwart.guest_links SET created_at = now() - interval '3 days'")
        .execute(&mut band.db)
        .await
        .unwrap();
    let queue = band.running.server.kernoid().unwrap().queue().clone();
    for _ in 0..2 {
        queue.add_now(NewJob::new("notenwart.remind", Value::Null)).await.unwrap();
        until("they were told", async || notices(&band, "lea").await.len() == 1).await;
    }
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    let told = notices(&band, "lea").await;
    assert!(told.len() == 1 && told[0].contains("Max"), "{told:?}");
    assert!(notices(&band, "lib").await.is_empty());
    band.end().await;
}
