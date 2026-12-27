// SPDX-License-Identifier: AGPL-3.0-or-later
//! Importing people from a table.

mod common;

use axum::http::StatusCode;
use common::Place;
use serde_json::{Value, json};

fn outcomes(answer: &Value) -> Vec<&str> {
    answer["rows"].as_array().unwrap().iter().map(|row| row["outcome"].as_str().unwrap()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_table_becomes_people_in_ensembles() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let mut rows = vec![
        json!({"name": "Ada", "address": "ada@one.example", "ensemble": "Orchester", "instrument": "Flute", "number": 1}),
        json!({"name": "Bob", "address": "bob@one.example", "role": "Leitung", "ensemble": "orchester"}),
        json!({"name": "Cem", "address": "cem@mail.example", "ensemble": "Chor", "instrument": "Tenor"}),
        json!({"name": "Cem", "address": "Cem@mail.example", "ensemble": "Orchester", "instrument": "Pauken"}),
    ];

    // With a mistake in one row nothing happens, and the row says which.
    rows.push(json!({"name": "Dan", "address": "dan@one.example", "ensemble": "Chor", "instrument": "Kazoo"}));
    let (status, answer) = running.api("POST", "/people/import", &ada, json!({ "rows": rows })).await;
    assert_eq!((status, &answer["done"]), (StatusCode::OK, &json!(false)), "{answer}");
    assert_eq!(outcomes(&answer), ["existing", "new", "new", "existing", "problem"]);
    assert_eq!(answer["rows"][4]["problem"], json!("unknown_instrument"));
    rows.pop();

    let (_, answer) = running.api("POST", "/people/import", &ada, json!({"rows": rows, "trial": true})).await;
    assert_eq!((&answer["done"], &answer["new_ensembles"]), (&json!(false), &json!(2)));
    assert_eq!(running.api("GET", "/people", &ada, Value::Null).await.1.as_array().unwrap().len(), 1);

    let (_, answer) = running.api("POST", "/people/import", &ada, json!({ "rows": rows })).await;
    assert_eq!(answer["done"], json!(true), "{answer}");
    let links: Vec<bool> = answer["rows"].as_array().unwrap().iter().map(|row| !row["link"].is_null()).collect();
    assert_eq!(links, [false, true, true, false]);
    let (_, people) = running.api("GET", "/people", &ada, Value::Null).await;
    let seen: Vec<_> = people.as_array().unwrap().iter().map(|p| (&p["name"], &p["role"], &p["ensembles"])).collect();
    assert_eq!(
        seen,
        [
            (&json!("Ada"), &json!("admin"), &json!(["Orchester"])),
            (&json!("Bob"), &json!("leader"), &json!(["Orchester"])),
            (&json!("Cem"), &json!("member"), &json!(["Chor", "Orchester"])),
        ]
    );

    // Again, everything is there already.
    let (_, answer) = running.api("POST", "/people/import", &ada, json!({ "rows": rows })).await;
    assert_eq!((outcomes(&answer), &answer["new_ensembles"]), (vec!["existing"; 4], &json!(0)));
    let (_, ensembles) = running.api("GET", "/ensembles", &ada, Value::Null).await;
    let sizes: Vec<_> = ensembles.as_array().unwrap().iter().map(|e| (&e["name"], &e["members"])).collect();
    assert_eq!(sizes, [(&json!("Chor"), &json!(1)), (&json!("Orchester"), &json!(3))]);

    // A member sees the ensembles they are in, and imports nothing.
    running.password("cem@mail.example").await;
    running.person(&ada, "dan@one.example", "member").await;
    let cem = running.sign_in("cem@mail.example").await;
    let dan = running.sign_in("dan@one.example").await;
    assert_eq!(running.api("GET", "/ensembles", &cem, Value::Null).await.1.as_array().unwrap().len(), 2);
    assert_eq!(running.api("GET", "/ensembles", &dan, Value::Null).await.1, json!([]));
    let refused = running.api("POST", "/people/import", &cem, json!({ "rows": rows })).await;
    assert_eq!((refused.0, &refused.1["code"]), (StatusCode::FORBIDDEN, &json!("needs_admin")));
    let none = running.api("POST", "/people/import", &ada, json!({ "rows": [] })).await;
    assert_eq!((none.0, &none.1["code"]), (StatusCode::UNPROCESSABLE_ENTITY, &json!("rows")));
    running.server.stop().await.unwrap();
    place.remove().await;
}

/// How long a large organisation takes, and how that grows. Only optimised it says something:
/// `cargo test --release -p notenwart --test import -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement"]
async fn many_people_at_once() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let mut there = 0;
    for more in [50, 50, 100, 100] {
        let rows: Vec<Value> = (there..there + more)
            .map(|n| json!({"name": format!("P {n}"), "address": format!("p{n}@one.example"), "ensemble": "Chor"}))
            .collect();
        let begun = std::time::Instant::now();
        let (_, answer) = running.api("POST", "/people/import", &ada, json!({ "rows": rows })).await;
        assert_eq!(answer["done"], json!(true));
        there += more;
        eprintln!("{more} more people, {there} in all: {:?}", begun.elapsed());
    }
    let begun = std::time::Instant::now();
    running.api("GET", "/people", &ada, Value::Null).await;
    eprintln!("listing them: {:?}", begun.elapsed());
    running.server.stop().await.unwrap();
    place.remove().await;
}
