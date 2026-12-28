// SPDX-License-Identifier: AGPL-3.0-or-later
//! What people are told about their ensembles: who, once it is quiet, and by what they may see then.

mod common;

use axum::http::StatusCode;
use common::{band::Band, until};
use kernoid_platform::jobs::kernoid_jobs::NewJob;
use serde_json::{Value, json};

/// Lets some minutes pass for what is not told yet, and waits until it is.
async fn later(band: &mut Band, minutes: i32) {
    sqlx::query(
        "UPDATE notenwart.news SET first = first - make_interval(mins => $1), last = last - make_interval(mins => $1)",
    )
    .bind(minutes)
    .execute(&mut band.db)
    .await
    .unwrap();
    let queue = band.running.server.kernoid().unwrap().queue().clone();
    queue.add_now(NewJob::new("notenwart.news", Value::Null)).await.unwrap();
}

async fn waiting(band: &mut Band) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM notenwart.news").fetch_one(&mut band.db).await.unwrap()
}

async fn told_all(band: &mut Band) {
    later(band, 6).await;
    until("everything was told", async || waiting(band).await == 0).await;
}

/// Has somebody do something.
async fn does(band: &Band, name: &str, method: &str, path: &str, body: Value) -> Value {
    let (status, answer) = band.running.api(method, path, &band.tokens[name], body).await;
    assert!(status.is_success(), "{method} {path}: {status} {answer}");
    answer
}

#[tokio::test(flavor = "multi_thread")]
async fn who_plays_is_told_of_new_music_and_programmes() {
    let Some(mut band) = Band::new().await else { return };
    // The band has its March: one notice with all of one's parts, for those who play something.
    assert!(waiting(&mut band).await > 0);
    for name in ["hana", "hugo"] {
        assert!(band.told(name).await.is_empty(), "{name} too early");
    }
    told_all(&mut band).await;
    assert_eq!(band.told("hana").await, ["Neue Noten in Band: March"]);
    let hugo = band.notices("hugo").await;
    assert_eq!(hugo.len(), 1);
    assert_eq!(hugo[0]["text"], "March: Horn 1, Horn 2, Horn", "{}", hugo[0]);
    for name in ["lib", "ada", "lea", "otto", "sam", "nora"] {
        assert!(band.told(name).await.is_empty(), "{name} plays nothing");
    }

    // Who does not play any more when it is told hears nothing; a part that is gone nobody does.
    let ada = band.tokens["ada"].clone();
    let other = band.running.add("/works", &ada, json!({"title": "Secret waltz"})).await;
    let (_, source) = band.running.upload(&ada, &other, "w.pdf", common::sample_pdf(2)).await;
    let cut = |label: &str, instrument: &str, page: i32| {
        json!({"source": source["id"], "label": label, "instrument": band.instruments[instrument], "number": null,
            "pages": [page]})
    };
    let (horn, tuba) = (cut("Horn", "Test horn", 1), cut("Tuba", "Test tuba", 2));
    band.done("POST", &format!("/ensembles/{}/works", band.ensemble), json!({"works": [other]})).await;
    let parts = format!("/works/{other}/parts");
    band.running.add(&parts, &ada, horn).await;
    let tuba = band.running.add(&parts, &ada, tuba).await;
    band.done("DELETE", &format!("/ensembles/{}/members/{}", band.ensemble, band.ids["hana"]), Value::Null).await;
    band.done("DELETE", &format!("/parts/{tuba}"), Value::Null).await;
    told_all(&mut band).await;
    assert!(!band.told("hana").await.iter().any(|title| title.contains("waltz")));
    assert!(band.told("hugo").await.iter().any(|title| title.contains("waltz")));
    assert_eq!(band.told("tina").await.len(), 1);

    // A single part: who gets it, and nobody else.
    let grant = format!("/ensembles/{}/grants/{}/{}", band.ensemble, band.ids["sam"], band.parts["Score"]);
    does(&band, "lea", "PUT", &grant, Value::Null).await;
    let before = band.told("hugo").await.len();
    told_all(&mut band).await;
    let sam = band.notices("sam").await;
    assert!(sam.len() == 1 && sam[0]["text"] == "March: Score", "{sam:?}");
    assert_eq!(band.told("hugo").await.len(), before);
    // Taken back before it is told, it is not.
    let grant = format!("/ensembles/{}/grants/{}/{}", band.ensemble, band.ids["tina"], band.parts["Score"]);
    does(&band, "lea", "PUT", &grant, Value::Null).await;
    does(&band, "lea", "DELETE", &grant, Value::Null).await;
    told_all(&mut band).await;
    assert_eq!(band.told("tina").await.len(), 1);

    // A programme: everyone in the ensemble but who made it, once for all changes; one that is over nobody.
    let path = format!("/ensembles/{}/programmes", band.ensemble);
    let made =
        does(&band, "lea", "POST", &path, json!({"name": "Fest", "date": "2099-04-25", "start_time": "19:30"})).await;
    let items = format!("/programmes/{}/items", made["id"].as_str().unwrap());
    does(&band, "lea", "PUT", &items, json!({"items": [{"kind": "work", "work": band.work}]})).await;
    does(&band, "lea", "POST", &path, json!({"name": "Gone", "date": "2001-04-25"})).await;
    told_all(&mut band).await;
    let fest = async |band: &Band, name: &str| {
        let told = band.told(name).await;
        assert!(!told.iter().any(|title| title.contains("Gone")), "{told:?}");
        told.iter().filter(|title| *title == "Band: Fest").count()
    };
    for (name, times) in [("hugo", 1), ("sam", 1), ("tina", 1), ("lea", 0), ("hana", 0), ("nora", 0), ("lib", 0)] {
        assert_eq!(fest(&band, name).await, times, "{name}");
    }
    band.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn who_plays_is_told_of_markings_now_and_then() {
    let Some(mut band) = Band::new().await else { return };
    told_all(&mut band).await;
    let path = format!("/parts/{}/markings/{}", band.parts["Horn 1"], band.ensemble);
    let mut since = Value::Null;
    let mut write = async |band: &Band, x: f64| {
        let stroke = json!({"tool": "pen", "colour": "#c01c28", "width": 0.003, "points": [[x, 0.1], [0.5, 0.5]]});
        let body = json!({"pages": {"1": [stroke]}, "since": since});
        since = does(band, "lea", "PUT", &path, body).await["updated_at"].clone();
    };
    let marked = async |band: &Band, name: &str| {
        band.told(name).await.iter().filter(|title| *title == "Neue Eintragungen: March").count()
    };
    write(&band, 0.1).await;
    write(&band, 0.2).await;
    told_all(&mut band).await;
    for (name, times) in [("hana", 1), ("hugo", 1), ("tina", 0), ("sam", 0), ("lea", 0), ("lib", 0)] {
        assert_eq!(marked(&band, name).await, times, "{name}");
    }
    // Again within half an hour: it waits.
    write(&band, 0.3).await;
    later(&mut band, 6).await;
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    assert_eq!((waiting(&mut band).await, marked(&band, "hana").await), (1, 1));
    sqlx::query("UPDATE notenwart.shared_annotations SET notified_at = now() - interval '31 minutes'")
        .execute(&mut band.db)
        .await
        .unwrap();
    told_all(&mut band).await;
    // One that was not sent yet is replaced by the newer.
    assert!(marked(&band, "hana").await >= 1);
    // What one writes for oneself is nobody's news.
    let own = format!("/parts/{}/markings", band.parts["Horn 1"]);
    let (status, _) = band.running.api("PUT", &own, &band.tokens["hana"], json!({"pages": {}, "since": null})).await;
    assert_eq!((status, waiting(&mut band).await), (StatusCode::OK, 0));
    band.end().await;
}
