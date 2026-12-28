// SPDX-License-Identifier: AGPL-3.0-or-later
//! What PDFs say about themselves: their first page, the parts in one with all of them, and an AI beside the rules.

mod common;

use std::sync::{Arc, Mutex};

use axum::{Json, Router, body::Body, extract::State, http::HeaderMap, http::Request, http::StatusCode, routing::post};
use common::{API, HOST, Place, Running, pages_with_text, refused, sample_pdf, until};
use kernoid_accounts::role::{Principal, Role};
use serde_json::{Value, json};
use tower::ServiceExt;

async fn recognise(running: &Running, token: &str, pdf: Vec<u8>) -> (StatusCode, Value) {
    let request = Request::builder().method("POST").uri(format!("{API}/recognition")).header("host", HOST);
    let request = request.header("content-type", "application/pdf").header("authorization", format!("Bearer {token}"));
    let answer = running.app.clone().oneshot(request.body(Body::from(pdf)).unwrap()).await.unwrap();
    let status = answer.status();
    let bytes = axum::body::to_bytes(answer.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

fn first_page() -> Vec<u8> {
    pages_with_text(&[&[
        (50.0, 50.0, 11.0, "2. Trompete in B"),
        (150.0, 100.0, 28.0, "Abend am Teich"),
        (260.0, 125.0, 13.0, "Polka"),
        (400.0, 150.0, 10.0, "Musik: Änne Muster"),
        (400.0, 163.0, 10.0, "Arr.: Jo Beispiel"),
        (120.0, 815.0, 8.0, "© 1998 by Musikverlag Muster. All rights reserved."),
    ]])
}

/// The id of an instrument by its name.
async fn instrument(running: &Running, token: &str, name: &str) -> Value {
    let (_, all) = running.api("GET", "/instruments", token, Value::Null).await;
    all.as_array().unwrap().iter().find(|one| one["name"] == name).unwrap()["id"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn first_pages_are_read_for_the_staff() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let lea = running.person(&ada, "lea@one.example", "leader").await;
    let lib = running.person(&ada, "lib@one.example", "library").await;

    refused(&recognise(&running, &lea, first_page()).await, StatusCode::FORBIDDEN, "needs_staff");
    refused(&recognise(&running, &ada, b"no pdf".to_vec()).await, StatusCode::UNPROCESSABLE_ENTITY, "not_pdf");
    let (status, read) = recognise(&running, &lib, first_page()).await;
    assert_eq!(status, StatusCode::OK, "{read}");
    let trumpet = instrument(&running, &ada, "Trompete").await;
    for (field, value) in [
        ("method", json!("text_layer")),
        ("ai", json!(false)),
        ("title", json!("Abend am Teich")),
        ("subtitle", json!("Polka")),
        ("composer", json!("Änne Muster")),
        ("arranger", json!("Jo Beispiel")),
        ("publisher", json!("Musikverlag Muster")),
        ("part", json!("2. Trompete in B")),
        ("instrument", trumpet),
        ("number", json!(2)),
    ] {
        assert_eq!(read[field], value, "{field}: {read}");
    }
    // A page without text says nothing, and that is no error.
    let (status, read) = recognise(&running, &ada, sample_pdf(1)).await;
    assert_eq!((status, &read["method"], &read["title"]), (StatusCode::OK, &json!("none"), &Value::Null));

    // Nothing of it was kept.
    let (_, works) = running.api("GET", "/works", &ada, Value::Null).await;
    assert_eq!(works, json!([]));
    // The same for a file of a work.
    let work = running.add("/works", &ada, json!({"title": "?"})).await;
    let (_, source) = running.upload(&ada, &work, "scan.pdf", first_page()).await;
    let path = format!("/sources/{}/recognition", source["id"].as_str().unwrap());
    refused(&running.api("GET", &path, &lea, Value::Null).await, StatusCode::FORBIDDEN, "needs_staff");
    let (status, read) = running.api("GET", &path, &lib, Value::Null).await;
    assert_eq!((status, &read["title"]), (StatusCode::OK, &json!("Abend am Teich")));
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_parts_in_a_file_are_proposed() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let lea = running.person(&ada, "lea@one.example", "leader").await;
    let music = (50.0, 400.0, 10.0, "Allegro moderato");
    let pdf = pages_with_text(&[
        &[(200.0, 100.0, 24.0, "Abend am Teich"), (60.0, 40.0, 11.0, "Partitur"), music],
        &[(60.0, 40.0, 11.0, "1. Trompete in B"), music],
        &[music],
        &[(60.0, 40.0, 11.0, "2. Trompete in B"), music],
        &[(60.0, 40.0, 11.0, "Posaune"), music],
    ]);
    let work = running.add("/works", &ada, json!({"title": "Abend am Teich"})).await;
    let (_, source) = running.upload(&ada, &work, "Alle.pdf", pdf).await;
    let path = format!("/sources/{}/proposals", source["id"].as_str().unwrap());
    refused(&running.api("GET", &path, &lea, Value::Null).await, StatusCode::FORBIDDEN, "needs_staff");
    let mut found = Value::Null;
    until("reading the file", async || {
        let answer = running.api("GET", &path, &ada, Value::Null).await;
        if answer.0 == StatusCode::OK {
            found = answer.1;
            return true;
        }
        refused(&answer, StatusCode::CONFLICT, "not_read");
        false
    })
    .await;
    let trumpet = instrument(&running, &ada, "Trompete").await;
    let trombone = instrument(&running, &ada, "Posaune").await;
    let proposal = |printed: &str, instrument: &Value, number: Option<i16>, score: bool, pages: &[u32]| json!({"printed": printed, "instrument": instrument, "number": number, "score": score, "pages": pages});
    let expected = json!([
        proposal("Partitur", &Value::Null, None, true, &[1]),
        proposal("1. Trompete in B", &trumpet, Some(1), false, &[2, 3]),
        proposal("2. Trompete in B", &trumpet, Some(2), false, &[4]),
        proposal("Posaune", &trombone, None, false, &[5]),
    ]);
    assert_eq!(found, expected);

    // Someone in another organisation has no such file.
    let tenant = running.organisation("Two", "two.example", "eve@two.example").await;
    let principal = Principal::Account(running.account("eve@two.example").await);
    running.identity().grant_role(tenant, principal, &Role::tenant_admin(), "test").await.unwrap();
    let eve = running.sign_in("eve@two.example").await;
    let (status, body) = running.api("POST", "/library", &eve, json!({"name": "Theirs", "language": "en"})).await;
    assert!(status.is_success(), "{body}");
    for what in ["proposals", "recognition"] {
        let path = format!("/sources/{}/{what}", source["id"].as_str().unwrap());
        refused(&running.api("GET", &path, &eve, Value::Null).await, StatusCode::NOT_FOUND, "unknown_source");
    }
    running.server.stop().await.unwrap();
    place.remove().await;
}

/// A part is cut from a file that was read, so nobody reads it again. It is found all the same: the file by its text, the
/// part by its work and its label. And if somebody uploads the part as a file of its own, it is read after all.
#[tokio::test(flavor = "multi_thread")]
async fn parts_are_not_read_and_are_found() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let work = running.add("/works", &ada, json!({"title": "Abend am Teich"})).await;
    let pdf = pages_with_text(&[
        &[(60.0, 40.0, 11.0, "1. Trompete in B"), (50.0, 400.0, 10.0, "Andante")],
        &[(60.0, 40.0, 11.0, "Posaune"), (50.0, 400.0, 10.0, "Allegro")],
    ]);
    let (_, source) = running.upload(&ada, &work, "Alle.pdf", pdf).await;
    let cut = json!({"source": source["id"], "label": "Zugposaune", "pages": [2]});
    let part = running.add(&format!("/works/{work}/parts"), &ada, cut).await;

    // The titles and states of what is found in the space.
    let search = async |words: &str| -> Vec<(String, String)> {
        let asked = json!({ "words": words });
        let (status, found) = running.send("POST", "/aktujo/api/v1/search", &ada, asked).await;
        assert_eq!(status, StatusCode::OK, "{found}");
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        found.as_array().unwrap().iter().map(|one| (text(&one["title"]), text(&one["reading"]))).collect()
    };
    let one = |title: &str, reading: &str| vec![(title.to_owned(), reading.to_owned())];
    let (whole, cut) = (one("Alle", "done"), one("Abend am Teich – Zugposaune", "skipped"));
    until("reading the file", async || search("allegro").await == whole).await;
    assert_eq!(search("zugposaune").await, cut);
    assert_eq!(search("teich").await, cut);

    let (_, _, bytes) = running.file(&format!("/parts/{part}/file"), &ada).await;
    let other = running.add("/works", &ada, json!({"title": "Nur Posaune"})).await;
    let (status, again) = running.upload(&ada, &other, "Posaune.pdf", bytes).await;
    assert_eq!(status, StatusCode::CREATED, "{again}");
    let path = format!("/sources/{}/proposals", again["id"].as_str().unwrap());
    let mut asked = 0;
    until("reading the part", async || {
        let answer = running.api("GET", &path, &ada, Value::Null).await;
        asked += 1;
        if answer.0 == StatusCode::OK {
            assert_eq!(answer.1[0]["printed"], json!("Posaune"));
            return true;
        }
        refused(&answer, StatusCode::CONFLICT, "not_read");
        false
    })
    .await;
    assert!(asked > 1, "nobody had read it before");
    running.server.stop().await.unwrap();
    place.remove().await;
}

/// What an AI was asked, and what it answers next.
#[derive(Default)]
struct Asked {
    requests: Vec<(HeaderMap, Value)>,
    next: Value,
}

async fn answer(State(asked): State<Arc<Mutex<Asked>>>, headers: HeaderMap, Json(body): Json<Value>) -> Json<Value> {
    let mut asked = asked.lock().unwrap();
    asked.requests.push((headers, body));
    Json(asked.next.clone())
}

#[tokio::test(flavor = "multi_thread")]
async fn an_ai_looks_at_first_pages_only_if_the_settings_name_one() {
    let Some(place) = Place::new().await else { return };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let asked = Arc::new(Mutex::new(Asked::default()));
    let app = Router::new().route("/v1/messages", post(answer)).with_state(asked.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let running = place.server().await;
    let ada = running.with_library().await;
    assert_eq!(running.api("GET", "/status", &ada, Value::Null).await.1["ai"], json!(false));
    running.server.stop().await.unwrap();

    let own = format!("[notenwart.ai]\nprovider = 'anthropic'\nkey = 'a-key'\nurl = 'http://{address}'");
    let running = place.start_with(place.settings_with(&own)).await;
    let ada = running.sign_in("ada@one.example").await;
    assert_eq!(running.api("GET", "/status", &ada, Value::Null).await.1["ai"], json!(true));

    let fields = json!({"title": "Der Teich", "instrument": "Posaune", "number": "", "key": "B♭ major"}).to_string();
    let content = json!([{"type": "thinking", "thinking": ""}, {"type": "text", "text": fields}]);
    asked.lock().unwrap().next = json!({"stop_reason": "end_turn", "content": content});
    let (_, read) = recognise(&running, &ada, first_page()).await;
    let trombone = instrument(&running, &ada, "Posaune").await;
    assert_eq!((&read["ai"], &read["title"], &read["key"]), (&json!(true), &json!("Der Teich"), &json!("B♭ major")));
    assert_eq!((&read["instrument"], &read["composer"]), (&trombone, &json!("Änne Muster")));
    {
        let asked = asked.lock().unwrap();
        let (headers, body) = &asked.requests[0];
        assert_eq!(headers["x-api-key"], "a-key");
        let content = &body["messages"][0]["content"];
        assert_eq!(content[0]["source"]["media_type"], "image/png");
        assert!(content[1]["text"].as_str().unwrap().contains("Abend am Teich"));
    }
    // What it declines, the rules have read.
    asked.lock().unwrap().next = json!({"stop_reason": "refusal", "content": []});
    let (status, read) = recognise(&running, &ada, first_page()).await;
    assert_eq!((status, &read["ai"], &read["title"]), (StatusCode::OK, &json!(false), &json!("Abend am Teich")));
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_largest_upload_is_a_setting() {
    let Some(place) = Place::new().await else { return };
    place.server().await.server.stop().await.unwrap();
    let running = place.start_with(place.settings_with("[notenwart]\nlargest_upload = 1")).await;
    let ada = running.with_library().await;
    assert_eq!(running.api("GET", "/status", &ada, Value::Null).await.1["largest_upload"], json!(1024 * 1024));
    let work = running.add("/works", &ada, json!({"title": "Long"})).await;
    let large = vec![b' '; 1024 * 1024 + 1];
    refused(&running.upload(&ada, &work, "a.pdf", large.clone()).await, StatusCode::PAYLOAD_TOO_LARGE, "too_large");
    refused(&recognise(&running, &ada, large).await, StatusCode::PAYLOAD_TOO_LARGE, "too_large");
    assert_eq!(running.upload(&ada, &work, "a.pdf", sample_pdf(1)).await.0, StatusCode::CREATED);
    running.server.stop().await.unwrap();
    place.remove().await;
}
