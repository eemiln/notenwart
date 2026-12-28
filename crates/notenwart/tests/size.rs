// SPDX-License-Identifier: AGPL-3.0-or-later
//! How a large library behaves. Measurements, not tests: `cargo test --release -p notenwart --test size -- --ignored
//! --nocapture`.

mod common;

use std::time::{Duration, Instant};

use axum::http::StatusCode;
use common::{API, Place, sample_pdf};
use serde_json::{Value, json};

fn number(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|text| text.parse().ok()).unwrap_or(default)
}

/// 2000 works with 20 parts each, written into the tables alone: what lists and the search take.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement"]
async fn finding_works_in_a_large_library() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let mut db = place.database().await;
    for statement in [
        "INSERT INTO notenwart.works (organisation, title, composer, arranger, publisher, instrumentation, duration_seconds, tags)
         SELECT organisation, 'Werk ' || md5(n::text), 'Komponist ' || n % 300, 'Arrangeur ' || n % 80, 'Verlag ' || n % 25,
                'Blasorchester', n % 600, ARRAY['Tag ' || n % 40, 'Tag ' || n % 7 + 40]
         FROM notenwart.libraries, generate_series(1, 2000) n",
        "INSERT INTO notenwart.sources (work, document, file_name, sha256, pages)
         SELECT id, id::text, 'alles.pdf', sha256(id::text::bytea), 40 FROM notenwart.works",
        "INSERT INTO notenwart.parts (work, source, document, label, number, pages)
         SELECT work, id, gen_random_uuid()::text, 'Stimme ' || n, n, ARRAY[2 * n - 1, 2 * n]
         FROM notenwart.sources, generate_series(1, 20) n",
        "ANALYZE",
    ] {
        sqlx::query(statement).execute(&mut db).await.unwrap();
    }
    let (_, first) = running.api("GET", "/works?limit=1", &ada, Value::Null).await;
    let first = format!("/works/{}", first[0]["id"].as_str().unwrap());
    let paths = ["/works", "/works?q=komponist%2017", "/works?q=nothing", "/works?tag=Tag%203", "/works/suggestions"];
    for path in paths.into_iter().chain([first.as_str()]) {
        let mut times = Vec::new();
        let mut size = 0;
        for _ in 0..10 {
            let start = Instant::now();
            let answer = running.answer("GET", &format!("{API}{path}"), &ada, Value::Null).await;
            assert_eq!(answer.status(), StatusCode::OK);
            size = axum::body::to_bytes(answer.into_body(), usize::MAX).await.unwrap().len();
            times.push(start.elapsed());
        }
        times.sort();
        println!("{path}: {:?} (median of 10), at most {:?}, {} KB", times[5], times[9], size / 1024);
    }
    drop(db);
    running.server.stop().await.unwrap();
    place.remove().await;
}

/// Works uploaded, cut into 20 parts one after the other and given to an ensemble of 20: how long each step takes as the
/// library grows, and until what is shown in the space has followed.
/// `NOTENWART_WORKS` says how many; it stops after `NOTENWART_SECONDS`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement"]
async fn filling_a_large_library() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let until = Instant::now() + Duration::from_secs(number("NOTENWART_SECONDS", 600) as u64);
    let step = number("NOTENWART_STEP", 5);
    let (_, instruments) = running.api("GET", "/instruments", &ada, Value::Null).await;
    let instruments: Vec<Value> = instruments.as_array().unwrap()[..20].iter().map(|one| one["id"].clone()).collect();
    let band = running.add("/ensembles", &ada, json!({"name": "Band"})).await;
    let rows: Vec<Value> = (0..20).map(|n| json!({"name": "P", "address": format!("p{n}@one.example")})).collect();
    assert_eq!(running.api("POST", "/people/import", &ada, json!({ "rows": rows })).await.1["done"], json!(true));
    for (n, instrument) in instruments.iter().enumerate() {
        let account = running.account(&format!("p{n}@one.example")).await;
        let plays = json!({"plays": [{ "instrument": instrument }]});
        let path = format!("/ensembles/{band}/members/{account}");
        assert_eq!(running.api("PUT", &path, &ada, plays).await.0, StatusCode::OK);
    }
    running.password("p0@one.example").await;
    let first = running.sign_in("p0@one.example").await;
    let first_path = format!("/ensembles/{band}/members/{}", running.account("p0@one.example").await);
    // How long until the first member gets a file; they are allowed it at once.
    let followed = async |part: &str| {
        let start = Instant::now();
        while running.file(&format!("/parts/{part}/file"), &first).await.0 != StatusCode::OK {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        start.elapsed()
    };
    for round in 0..number("NOTENWART_WORKS", 2000) / step {
        let (mut uploads, mut cuts, mut works, mut parts) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for n in 0..step {
            let work = running.add("/works", &ada, json!({"title": format!("Werk {round}-{n}")})).await;
            // As many pages as a real one has; no other work has the same.
            let mut pdf = lopdf::Document::load_mem(&sample_pdf(40)).unwrap();
            pdf.trailer.set("Work", lopdf::Object::string_literal(work.clone()));
            let mut bytes = Vec::new();
            pdf.save_to(&mut bytes).unwrap();
            let start = Instant::now();
            let (status, source) = running.upload(&ada, &work, "alles.pdf", bytes).await;
            uploads.push(start.elapsed());
            assert_eq!(status, StatusCode::CREATED, "{source}");
            for part in 1..=20 {
                let cut = json!({"source": source["id"], "label": format!("Stimme {part}"),
                    "instrument": instruments[part - 1], "pages": [2 * part - 1, 2 * part]});
                let start = Instant::now();
                parts.push(running.add(&format!("/works/{work}/parts"), &ada, cut).await);
                cuts.push(start.elapsed());
            }
            works.push(work);
        }
        cuts.sort();
        uploads.sort();
        assert_eq!(
            running.api("POST", &format!("/ensembles/{band}/works"), &ada, json!({ "works": works })).await.0,
            StatusCode::NO_CONTENT
        );
        let given = followed(&parts[0]).await;
        // Another instrument, and back.
        let mut moved = Vec::new();
        for (instrument, part) in [(&instruments[1], &parts[1]), (&instruments[0], &parts[0])] {
            let plays = json!({"plays": [{ "instrument": instrument }]});
            assert_eq!(running.api("PUT", &first_path, &ada, plays).await.0, StatusCode::OK);
            moved.push(followed(part).await);
        }
        let works = (round + 1) * step;
        println!(
            "{works} works, {} documents: an upload {:?}, a part {:?} (medians), at most {:?}; \
             given after {given:?}, another instrument after {moved:?}",
            works * 21,
            uploads[uploads.len() / 2],
            cuts[cuts.len() / 2],
            cuts[cuts.len() - 1]
        );
        if Instant::now() > until {
            break;
        }
    }
    running.server.stop().await.unwrap();
    place.remove().await;
}
