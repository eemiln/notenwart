// SPDX-License-Identifier: AGPL-3.0-or-later
//! The catalogue of instruments, and ensembles with their members and works.

mod common;

use axum::http::StatusCode;
use common::{Place, refused};
use serde_json::{Value, json};

#[tokio::test(flavor = "multi_thread")]
async fn the_staff_edits_the_instruments() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let bob = running.person(&ada, "bob@one.example", "leader").await;
    let bob_id = running.account("bob@one.example").await;

    let (status, family) = running.api("POST", "/instrument-families", &ada, json!({"name": " Zupfer "})).await;
    assert_eq!((status, &family["name"]), (StatusCode::CREATED, &json!("Zupfer")), "{family}");
    let family_id = family["id"].as_str().unwrap().to_owned();
    let (_, families) = running.api("GET", "/instrument-families", &bob, Value::Null).await;
    assert_eq!(families.as_array().unwrap().last().unwrap()["id"], json!(family_id));
    let twice = running.api("POST", "/instrument-families", &ada, json!({"name": "zupfer"})).await;
    refused(&twice, StatusCode::CONFLICT, "name_taken");

    let new = json!({"name": "Zither", "family_id": family_id, "transposition": " ", "aliases": ["Cither", " cither", "ZITHER"]});
    let (status, zither) = running.api("POST", "/instruments", &ada, new.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{zither}");
    assert_eq!((&zither["aliases"], &zither["transposition"]), (&json!(["Cither"]), &Value::Null));
    refused(&running.api("POST", "/instruments", &ada, new).await, StatusCode::CONFLICT, "name_taken");
    let many: Vec<String> = (0..31).map(|n| format!("alias {n}")).collect();
    for (wrong, code) in [
        (json!({"name": "", "family_id": family_id}), "name"),
        (json!({"name": "A", "family_id": bob_id}), "no_such_family"),
        (json!({"name": "A", "family_id": family_id, "transposition": "far too long"}), "key"),
        (json!({"name": "A", "family_id": family_id, "aliases": many}), "aliases"),
    ] {
        refused(&running.api("POST", "/instruments", &ada, wrong).await, StatusCode::UNPROCESSABLE_ENTITY, code);
    }
    let in_use = running.api("DELETE", &format!("/instrument-families/{family_id}"), &ada, Value::Null).await;
    refused(&in_use, StatusCode::CONFLICT, "in_use");

    // Folded into another: whoever played either plays the one that stays, once.
    let harp = running.add("/instruments", &ada, json!({"name": "Harfe 2", "family_id": family_id})).await;
    let zither = zither["id"].as_str().unwrap().to_owned();
    let ensemble = running.add("/ensembles", &ada, json!({"name": "Stubenmusik"})).await;
    let plays = json!({"plays": [
        {"instrument": zither, "number": 1}, {"instrument": harp, "number": 1}, {"instrument": harp, "number": 2},
    ]});
    let member = format!("/ensembles/{ensemble}/members/{bob_id}");
    assert_eq!(running.api("PUT", &member, &ada, plays).await.0, StatusCode::OK);
    let used = running.api("DELETE", &format!("/instruments/{harp}"), &ada, Value::Null).await;
    refused(&used, StatusCode::CONFLICT, "in_use");
    let merge = format!("/instruments/{harp}/merge");
    let itself = running.api("POST", &merge, &ada, json!({"into": harp})).await;
    refused(&itself, StatusCode::UNPROCESSABLE_ENTITY, "into_itself");
    let (status, stays) = running.api("POST", &merge, &ada, json!({"into": zither})).await;
    assert_eq!(status, StatusCode::OK, "{stays}");
    assert_eq!((&stays["aliases"], &stays["uses"]), (&json!(["Cither", "Harfe 2"]), &json!(2)));
    let (_, detail) = running.api("GET", &format!("/ensembles/{ensemble}"), &ada, Value::Null).await;
    let plays = json!([{"instrument": zither, "number": 1}, {"instrument": zither, "number": 2}]);
    assert_eq!(detail["members"][0]["plays"], plays);

    // Renamed it stays where it is; moved it comes last.
    let (_, families) = running.api("GET", "/instrument-families", &ada, Value::Null).await;
    let first = families[0]["id"].clone();
    let renamed = json!({"name": "Konzertzither", "family_id": family_id});
    let (_, answer) = running.api("PUT", &format!("/instruments/{zither}"), &ada, renamed).await;
    assert_eq!((&answer["name"], &answer["sort"]), (&json!("Konzertzither"), &stays["sort"]));
    let moved = json!({"name": "Konzertzither", "family_id": first});
    assert_eq!(running.api("PUT", &format!("/instruments/{zither}"), &ada, moved).await.0, StatusCode::OK);
    let (_, all) = running.api("GET", "/instruments", &ada, Value::Null).await;
    let of_first: Vec<_> = all.as_array().unwrap().iter().filter(|i| i["family_id"] == first).collect();
    assert_eq!(of_first.last().unwrap()["id"], json!(zither));
    let empty = running.api("DELETE", &format!("/instrument-families/{family_id}"), &ada, Value::Null).await;
    assert_eq!(empty.0, StatusCode::NO_CONTENT);

    for (method, path, body) in [
        ("POST", "/instrument-families".to_owned(), json!({"name": "X"})),
        ("PUT", format!("/instrument-families/{}", first.as_str().unwrap()), json!({"name": "X"})),
        ("DELETE", format!("/instrument-families/{}", first.as_str().unwrap()), Value::Null),
        ("POST", "/instruments".into(), json!({"name": "X", "family_id": first})),
        ("PUT", format!("/instruments/{zither}"), json!({"name": "X", "family_id": first})),
        ("POST", format!("/instruments/{zither}/merge"), json!({"into": zither})),
        ("DELETE", format!("/instruments/{zither}"), Value::Null),
    ] {
        refused(&running.api(method, &path, &bob, body).await, StatusCode::FORBIDDEN, "needs_staff");
    }
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_leads_an_ensemble_looks_after_it() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let lea = running.person(&ada, "lea@one.example", "leader").await;
    let mia = running.person(&ada, "mia@one.example", "member").await;
    let noa = running.person(&ada, "noa@one.example", "member").await;
    let (lea_id, mia_id) = (running.account("lea@one.example").await, running.account("mia@one.example").await);
    let noa_id = running.account("noa@one.example").await;

    let band = running.add("/ensembles", &ada, json!({"name": " Band ", "description": " "})).await;
    let choir = running.add("/ensembles", &ada, json!({"name": "Choir"})).await;
    let twice = running.api("POST", "/ensembles", &ada, json!({"name": "band"})).await;
    refused(&twice, StatusCode::CONFLICT, "name_taken");
    refused(
        &running.api("POST", "/ensembles", &lea, json!({"name": "Mine"})).await,
        StatusCode::FORBIDDEN,
        "needs_staff",
    );
    let at = format!("/ensembles/{band}");
    let member = |id| format!("{at}/members/{id}");

    // Whoever is not in it does not know of it, a leader of others neither.
    refused(&running.api("GET", &at, &lea, Value::Null).await, StatusCode::NOT_FOUND, "unknown_ensemble");
    assert_eq!(running.api("GET", "/ensembles", &lea, Value::Null).await.1, json!([]));
    let leading = json!({"leads": true});
    refused(
        &running.api("PUT", &member(mia_id), &ada, leading.clone()).await,
        StatusCode::UNPROCESSABLE_ENTITY,
        "members_do_not_lead",
    );
    assert_eq!(running.api("PUT", &member(lea_id), &ada, leading.clone()).await.0, StatusCode::OK);

    // They change it, its members and works, but not who leads.
    let (_, seen) = running.api("GET", "/ensembles", &lea, Value::Null).await;
    assert_eq!(
        (&seen[0]["name"], &seen[0]["manages"], &seen[0]["leads"]),
        (&json!("Band"), &json!(true), &json!(true))
    );
    let changed = json!({"name": "Big Band", "description": "Thursdays"});
    assert_eq!(running.api("PUT", &at, &lea, changed).await.1["description"], json!("Thursdays"));
    refused(&running.api("DELETE", &at, &lea, Value::Null).await, StatusCode::FORBIDDEN, "needs_staff");
    let (_, candidates) = running.api("GET", &format!("{at}/candidates"), &lea, Value::Null).await;
    let names: Vec<_> = candidates.as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Ada", "mia@one.example", "noa@one.example"]);
    let (_, instruments) = running.api("GET", "/instruments", &lea, Value::Null).await;
    let horn = instruments[0]["id"].clone();
    let plays = json!({"plays": [{"instrument": horn, "number": 2}]});
    assert_eq!(running.api("PUT", &member(mia_id), &lea, plays.clone()).await.0, StatusCode::OK);
    assert_eq!(running.api("PUT", &member(noa_id), &lea, json!({})).await.0, StatusCode::OK);
    for (wrong, code) in [
        (json!({"plays": [{"instrument": horn, "number": 0}]}), "number"),
        (json!({"plays": [{"instrument": lea_id, "number": 1}]}), "no_such_instrument"),
        (json!({"plays": [{"instrument": horn}, {"instrument": horn}]}), "plays_twice"),
    ] {
        refused(&running.api("PUT", &member(mia_id), &lea, wrong).await, StatusCode::UNPROCESSABLE_ENTITY, code);
    }
    refused(
        &running.api("PUT", &member(uuid::Uuid::new_v4()), &lea, json!({})).await,
        StatusCode::NOT_FOUND,
        "unknown_person",
    );
    refused(&running.api("PUT", &member(mia_id), &lea, leading).await, StatusCode::FORBIDDEN, "needs_staff");
    refused(&running.api("PUT", &member(lea_id), &lea, json!({})).await, StatusCode::FORBIDDEN, "needs_staff");
    refused(&running.api("DELETE", &member(lea_id), &lea, Value::Null).await, StatusCode::FORBIDDEN, "needs_staff");

    // Works by title, all or none.
    let (march, polka) = (
        running.add("/works", &ada, json!({"title": "March", "composer": "Sousa"})).await,
        running.add("/works", &ada, json!({"title": "a polka"})).await,
    );
    let works = format!("{at}/works");
    let wrong = json!({"works": [march, choir]});
    refused(&running.api("POST", &works, &lea, wrong).await, StatusCode::NOT_FOUND, "unknown_work");
    // A leader gives what they see: not before it is played by an ensemble they lead.
    let both = json!({"works": [march, polka]});
    refused(&running.api("POST", &works, &lea, both.clone()).await, StatusCode::NOT_FOUND, "unknown_work");
    for given in [json!({"works": [march]}), both.clone()] {
        assert_eq!(running.api("POST", &works, &ada, given).await.0, StatusCode::NO_CONTENT);
    }
    assert_eq!(running.api("POST", &works, &lea, both).await.0, StatusCode::NO_CONTENT);

    // Whoever leads sees everyone, a member themselves alone.
    let (_, detail) = running.api("GET", &at, &lea, Value::Null).await;
    let names: Vec<_> = detail["members"].as_array().unwrap().iter().map(|m| m["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["lea@one.example", "mia@one.example", "noa@one.example"]);
    let titles: Vec<_> = detail["works"].as_array().unwrap().iter().map(|w| w["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["a polka", "March"]);
    let (_, detail) = running.api("GET", &at, &mia, Value::Null).await;
    assert_eq!(detail["members"].as_array().unwrap().len(), 1);
    assert_eq!((&detail["members"][0]["account"], &detail["members"][0]["plays"]), (&json!(mia_id), &plays["plays"]));
    assert_eq!((&detail["ensemble"]["manages"], &detail["works"][1]["composer"]), (&json!(false), &json!("Sousa")));
    refused(
        &running.api("GET", &format!("/ensembles/{choir}"), &mia, Value::Null).await,
        StatusCode::NOT_FOUND,
        "unknown_ensemble",
    );
    for (method, path, body) in [
        ("PUT", at.clone(), json!({"name": "Mine"})),
        ("GET", format!("{at}/candidates"), Value::Null),
        ("PUT", member(noa_id), json!({})),
        ("DELETE", member(noa_id), Value::Null),
        ("POST", works.clone(), json!({"works": []})),
        ("DELETE", format!("{works}/{march}"), Value::Null),
    ] {
        refused(&running.api(method, &path, &mia, body).await, StatusCode::FORBIDDEN, "needs_leading");
    }

    // Whoever goes sees it no more; a work taken away stays in the library.
    assert_eq!(running.api("DELETE", &member(noa_id), &lea, Value::Null).await.0, StatusCode::NO_CONTENT);
    refused(&running.api("GET", &at, &noa, Value::Null).await, StatusCode::NOT_FOUND, "unknown_ensemble");
    let taken = format!("{works}/{march}");
    assert_eq!(running.api("DELETE", &taken, &lea, Value::Null).await.0, StatusCode::NO_CONTENT);
    refused(&running.api("DELETE", &taken, &lea, Value::Null).await, StatusCode::NOT_FOUND, "unknown_work");
    assert_eq!(running.api("GET", &format!("/works/{march}"), &ada, Value::Null).await.0, StatusCode::OK);

    // A leader who becomes a member leads nothing any more, also when they become a leader again.
    for role in ["member", "leader"] {
        let answer = running.api("PATCH", &format!("/people/{lea_id}"), &ada, json!({"role": role})).await;
        assert_eq!(answer.0, StatusCode::NO_CONTENT);
        let renamed = running.api("PUT", &at, &lea, json!({"name": "Mine"})).await;
        refused(&renamed, StatusCode::FORBIDDEN, "needs_leading");
    }
    assert_eq!(running.api("DELETE", &at, &ada, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(running.api("GET", "/ensembles", &mia, Value::Null).await.1, json!([]));
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn programmes_keep_their_order_and_bring_their_works() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let lea = running.person(&ada, "lea@one.example", "leader").await;
    let mia = running.person(&ada, "mia@one.example", "member").await;
    let noa = running.person(&ada, "noa@one.example", "member").await;
    running.organisation("Two", "two.example", "eve@two.example").await;
    let eve = running.sign_in("eve@two.example").await;
    let titled =
        async |title: &str| running.add("/works", &ada, json!({"title": title, "duration_seconds": 240})).await;
    let (march, waltz, secret) = (titled("March").await, titled("Waltz").await, titled("Secret").await);
    let band = running.add("/ensembles", &ada, json!({"name": "Band"})).await;
    let choir = running.add("/ensembles", &ada, json!({"name": "Choir"})).await;
    for (ensemble, address, leads) in [
        (&band, "lea@one.example", true),
        (&choir, "lea@one.example", true),
        (&band, "mia@one.example", false),
        (&choir, "noa@one.example", false),
    ] {
        let path = format!("/ensembles/{ensemble}/members/{}", running.account(address).await);
        assert_eq!(running.api("PUT", &path, &ada, json!({"leads": leads})).await.0, StatusCode::OK);
    }
    for (ensemble, work) in [(&band, &march), (&choir, &waltz)] {
        let given = running.api("POST", &format!("/ensembles/{ensemble}/works"), &ada, json!({"works": [work]})).await;
        assert_eq!(given.0, StatusCode::NO_CONTENT);
    }

    let new = format!("/ensembles/{band}/programmes");
    let spring = json!({"name": "Spring", "date": "2027-04-25", "start_time": "19:30", "venue": " Town hall "});
    let (status, programme) = running.api("POST", &new, &lea, spring.clone()).await;
    assert_eq!((status, &programme["venue"]), (StatusCode::CREATED, &json!("Town hall")), "{programme}");
    for (wrong, code) in [
        (json!({"name": " "}), "name"),
        (json!({"name": "A", "date": "2027-02-30"}), "date"),
        (json!({"name": "A", "start_time": "25:00"}), "time"),
        (json!({"name": "A", "venue": "a".repeat(201)}), "venue"),
    ] {
        refused(&running.api("POST", &new, &lea, wrong).await, StatusCode::UNPROCESSABLE_ENTITY, code);
    }
    let at = format!("/programmes/{}", programme["id"].as_str().unwrap());
    let items = format!("{at}/items");

    // A work of another ensemble they lead comes along; one they do not know does not, and then nothing changes.
    let work = |id: &str| json!({"kind": "work", "work": id});
    let pause = json!({"kind": "break", "label": "Interval", "duration_seconds": 900, "note": " Bar "});
    let order = json!({"items": [work(&waltz), pause, work(&march)]});
    let (status, ordered) = running.api("PUT", &items, &lea, order).await;
    assert_eq!(status, StatusCode::OK, "{ordered}");
    assert_eq!(
        (&ordered["items"][0]["work"]["title"], &ordered["items"][0]["duration_seconds"]),
        (&json!("Waltz"), &json!(240))
    );
    assert_eq!(ordered["items"][1], json!({"work": null, "label": "Interval", "duration_seconds": 900, "note": "Bar"}));
    let unknown = json!({"items": [work(&secret)]});
    refused(&running.api("PUT", &items, &lea, unknown).await, StatusCode::NOT_FOUND, "unknown_work");
    for wrong in [json!([work(&march), work(&march)]), json!([{"kind": "break", "label": ""}])] {
        let answer = running.api("PUT", &items, &lea, json!({"items": wrong})).await;
        refused(&answer, StatusCode::UNPROCESSABLE_ENTITY, "items");
    }
    assert_eq!(running.api("GET", &at, &lea, Value::Null).await.1, ordered);

    // Who is in the ensemble reads it, nobody else knows of it.
    assert_eq!(running.api("GET", &at, &mia, Value::Null).await.1, ordered);
    let (_, music) = running.api("GET", "/music", &mia, Value::Null).await;
    assert_eq!(music[0]["programmes"][0], ordered);
    assert_eq!(running.api("GET", &format!("/ensembles/{band}"), &mia, Value::Null).await.1["programmes"][0], ordered);
    assert_eq!(running.api("GET", "/music", &noa, Value::Null).await.1[0]["programmes"], json!([]));
    for (method, path, body) in [
        ("GET", &at, Value::Null),
        ("PUT", &at, spring.clone()),
        ("PUT", &items, json!({"items": []})),
        ("DELETE", &at, Value::Null),
    ] {
        refused(&running.api(method, path, &noa, body.clone()).await, StatusCode::NOT_FOUND, "unknown_programme");
        assert_eq!(running.api(method, path, &eve, body.clone()).await.0, StatusCode::CONFLICT);
        if method != "GET" {
            refused(&running.api(method, path, &mia, body).await, StatusCode::FORBIDDEN, "needs_leading");
        }
    }
    refused(&running.api("POST", &new, &mia, spring).await, StatusCode::FORBIDDEN, "needs_leading");

    // A work the ensemble does not play any more leaves its programmes; whoever leaves reads none.
    let taken = format!("/ensembles/{band}/works/{waltz}");
    assert_eq!(running.api("DELETE", &taken, &lea, Value::Null).await.0, StatusCode::NO_CONTENT);
    let (_, left) = running.api("GET", &at, &lea, Value::Null).await;
    assert_eq!(left["items"].as_array().unwrap().len(), 2, "{left}");
    let gone = format!("/ensembles/{band}/members/{}", running.account("mia@one.example").await);
    assert_eq!(running.api("DELETE", &gone, &lea, Value::Null).await.0, StatusCode::NO_CONTENT);
    refused(&running.api("GET", &at, &mia, Value::Null).await, StatusCode::NOT_FOUND, "unknown_programme");
    let (_, renamed) = running.api("PUT", &at, &lea, json!({"name": "Summer"})).await;
    assert_eq!((&renamed["date"], renamed["items"].as_array().unwrap().len()), (&Value::Null, 2));
    assert_eq!(running.api("DELETE", &at, &lea, Value::Null).await.0, StatusCode::NO_CONTENT);
    refused(&running.api("GET", &at, &lea, Value::Null).await, StatusCode::NOT_FOUND, "unknown_programme");
    running.server.stop().await.unwrap();
    place.remove().await;
}
