// SPDX-License-Identifier: AGPL-3.0-or-later
//! Setting up a library, its people and their roles.

mod common;

use axum::http::{StatusCode, header};
use common::{Place, Running, refused};
use serde_json::{Value, json};

/// The persons in the group of the staff, as the server sees it.
async fn staff(running: &Running, tenant: &str) -> usize {
    let organisation = running.server.organisations().get(tenant).await.unwrap();
    let count = tokio::task::spawn_blocking(move || {
        let workspace = organisation.lock();
        let space = workspace.spaces().unwrap()[0].id.clone();
        let server = workspace.members(&space).unwrap().into_iter().find(|member| member.you).unwrap().person;
        let groups = workspace.groups(&space).unwrap();
        assert_eq!(groups.len(), 1);
        groups[0].persons.iter().filter(|person| person.to_string() != server).count()
    });
    count.await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_administrator_sets_the_library_up_once() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    assert_eq!(running.api("GET", "/status", "", Value::Null).await.0, StatusCode::UNAUTHORIZED);

    let ada = running.sign_in("ada@one.example").await;
    let (_, status) = running.api("GET", "/status", &ada, Value::Null).await;
    assert_eq!(
        (&status["set_up"], &status["may_set_up"], &status["library"]),
        (&json!(false), &json!(true), &Value::Null)
    );
    refused(&running.api("GET", "/people", &ada, Value::Null).await, StatusCode::CONFLICT, "not_set_up");
    let nameless = json!({"name": " ", "language": "de"});
    refused(&running.api("POST", "/library", &ada, nameless).await, StatusCode::UNPROCESSABLE_ENTITY, "name");

    let library = json!({"name": "Notes", "language": "de"});
    assert_eq!(running.api("POST", "/library", &ada, library.clone()).await.0, StatusCode::NO_CONTENT);
    refused(&running.api("POST", "/library", &ada, library).await, StatusCode::CONFLICT, "set_up_already");
    let (_, status) = running.api("GET", "/status", &ada, Value::Null).await;
    assert_eq!(status["library"], json!({"name": "Notes", "language": "de", "role": "admin"}));
    assert_eq!(status["may_set_up"], json!(false));

    let (_, instruments) = running.api("GET", "/instruments", &ada, Value::Null).await;
    let instruments = instruments.as_array().unwrap();
    assert_eq!(instruments.len(), 39);
    let clarinet = instruments.iter().find(|i| i["name"] == "Klarinette").unwrap();
    assert_eq!((&clarinet["family"], &clarinet["transposition"]), (&json!("Holzbläser"), &json!("B")));

    // It is all there after a restart.
    running.server.stop().await.unwrap();
    let running = place.start().await;
    let ada = running.sign_in("ada@one.example").await;
    let (_, status) = running.api("GET", "/status", &ada, Value::Null).await;
    assert_eq!(status["library"]["role"], json!("admin"));
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organisations_do_not_see_each_other() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    running.organisation("Two", "two.example", "eve@two.example").await;
    let eve = running.sign_in("eve@two.example").await;
    let (_, status) = running.api("GET", "/status", &eve, Value::Null).await;
    // Not even that One has a library; and an account without rights sets none up.
    assert_eq!((&status["set_up"], &status["may_set_up"]), (&json!(false), &json!(false)));
    let library = json!({"name": "Notes", "language": "en"});
    refused(&running.api("POST", "/library", &eve, library).await, StatusCode::FORBIDDEN, "needs_administrator");

    let new = json!({"name": "Eve", "address": "eve@two.example", "role": "member"});
    refused(&running.api("POST", "/people", &ada, new).await, StatusCode::CONFLICT, "address_in_use");
    let eve = running.account("eve@two.example").await;
    let link = running.api("POST", &format!("/people/{eve}/link"), &ada, Value::Null).await;
    refused(&link, StatusCode::NOT_FOUND, "unknown_person");
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn people_come_change_and_go() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let tenant = running.identity().account(running.account("ada@one.example").await).await.unwrap().tenant.to_string();
    assert_eq!(staff(&running, &tenant).await, 1);

    // One of the organisation's domain, one from elsewhere: both sign in with their address.
    let bob = running.person(&ada, "bob@one.example", "library").await;
    let cem = running.person(&ada, "cem@mail.example", "member").await;
    assert_eq!(staff(&running, &tenant).await, 2);
    let twice = json!({"name": "Bob", "address": "Bob@one.example", "role": "member"});
    refused(&running.api("POST", "/people", &ada, twice).await, StatusCode::CONFLICT, "already_there");

    let (_, people) = running.api("GET", "/people", &bob, Value::Null).await;
    let people = people.as_array().unwrap();
    let roles: Vec<_> = people.iter().map(|p| (p["address"].as_str().unwrap(), p["role"].as_str().unwrap())).collect();
    assert_eq!(roles, [("ada@one.example", "admin"), ("bob@one.example", "library"), ("cem@mail.example", "member")]);

    // Members see nobody, and only admins change anything.
    refused(&running.api("GET", "/people", &cem, Value::Null).await, StatusCode::FORBIDDEN, "needs_staff");
    let new = json!({"name": "Dan", "address": "dan@one.example", "role": "admin"});
    refused(&running.api("POST", "/people", &bob, new).await, StatusCode::FORBIDDEN, "needs_admin");
    let ada_id = running.account("ada@one.example").await;
    let bob_id = running.account("bob@one.example").await;
    let cem_id = running.account("cem@mail.example").await;
    let admin = json!({"role": "admin"});
    let myself = running.api("PATCH", &format!("/people/{cem_id}"), &cem, admin.clone()).await;
    refused(&myself, StatusCode::FORBIDDEN, "needs_admin");

    // The last admin stays one.
    let demoted = running.api("PATCH", &format!("/people/{ada_id}"), &ada, json!({"role": "member"})).await;
    refused(&demoted, StatusCode::CONFLICT, "last_admin");
    refused(
        &running.api("DELETE", &format!("/people/{ada_id}"), &ada, Value::Null).await,
        StatusCode::CONFLICT,
        "oneself",
    );

    // An admin of the library makes accounts, and links to them until somebody uses them – but is no administrator of
    // the accounts.
    assert_eq!(running.api("PATCH", &format!("/people/{bob_id}"), &ada, admin).await.0, StatusCode::NO_CONTENT);
    let new = json!({"name": "Dan", "address": "dan@one.example", "role": "member"});
    let (status, dan) = running.api("POST", "/people", &bob, new).await;
    assert_eq!(status, StatusCode::CREATED, "{dan}");
    assert!(dan["link"]["url"].as_str().unwrap().contains("/login/password#"), "{dan}");
    let link_to_dan = format!("/people/{}/link", running.account("dan@one.example").await);
    assert_eq!(running.api("POST", &link_to_dan, &bob, Value::Null).await.0, StatusCode::OK);
    running.password("dan@one.example").await;
    let link = running.api("POST", &link_to_dan, &bob, Value::Null).await;
    refused(&link, StatusCode::FORBIDDEN, "needs_accounts");
    let link = running.api("POST", &format!("/people/{ada_id}/link"), &bob, Value::Null).await;
    refused(&link, StatusCode::FORBIDDEN, "needs_accounts");
    let (status, link) = running.api("POST", &format!("/people/{cem_id}/link"), &ada, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{link}");
    assert!(link["url"].as_str().unwrap().starts_with("https://music.example.org/login/password#"));

    // A role less, and the group of the staff follows.
    let member = json!({"role": "leader"});
    assert_eq!(running.api("PATCH", &format!("/people/{bob_id}"), &ada, member).await.0, StatusCode::NO_CONTENT);
    assert_eq!(staff(&running, &tenant).await, 1);

    // Whoever is taken out sees nothing any more, but keeps the account – and can come back.
    let gone = format!("/people/{cem_id}");
    assert_eq!(running.api("DELETE", &gone, &ada, Value::Null).await.0, StatusCode::NO_CONTENT);
    refused(&running.api("DELETE", &gone, &ada, Value::Null).await, StatusCode::NOT_FOUND, "unknown_person");
    refused(&running.api("GET", "/instruments", &cem, Value::Null).await, StatusCode::FORBIDDEN, "not_in_library");
    let back = json!({"name": "Cem", "address": "cem@mail.example", "role": "leader"});
    let (status, added) = running.api("POST", "/people", &ada, back).await;
    assert_eq!((status, &added["link"]), (StatusCode::CREATED, &Value::Null));
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn new_documents_are_shown_to_the_staff_alone() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let bob = running.person(&ada, "bob@one.example", "library").await;
    let cem = running.person(&ada, "cem@one.example", "member").await;
    let (_, spaces) = running.send("GET", "/aktujo/api/v1/spaces", &ada, Value::Null).await;
    let space = spaces[0]["id"].as_str().unwrap().to_owned();
    let settings = format!("/aktujo/api/v1/spaces/{space}/settings");
    let (status, settings) = running.send("GET", &settings, &ada, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{settings}");
    assert_eq!(settings["audience"]["grants"].as_array().unwrap().len(), 1, "{settings}");
    assert_eq!(settings["audience"]["grants"][0]["to"], json!("group"), "{settings}");
    // There is the library, and nobody but an administrator founds a space beside it.
    for token in [&bob, &cem] {
        let another = running.send("POST", "/aktujo/api/v1/spaces", token, json!({"name": "Mine"})).await;
        assert_eq!(another.0, StatusCode::FORBIDDEN, "{}", another.1);
    }
    // aktujo's own interface holds the same border: a member is in the space, and adds nothing to it.
    let members = format!("/aktujo/api/v1/spaces/{space}/accounts");
    let new = json!({"address": "cem@one.example", "role": "admin"});
    for token in [&bob, &cem] {
        assert_eq!(running.send("POST", &members, token, new.clone()).await.0, StatusCode::FORBIDDEN);
    }
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_web_app_is_where_people_come_to() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let root = running.answer("GET", "/", "", Value::Null).await;
    assert_eq!(root.headers()[header::LOCATION], "/notenwart/");
    assert_eq!(running.answer("GET", "/notenwart/people", "", Value::Null).await.status(), StatusCode::OK);
    // One signs in to notenwart, not to kernoid.
    let page = running.answer("GET", "/login", "", Value::Null).await;
    let page = axum::body::to_bytes(page.into_body(), usize::MAX).await.unwrap();
    let page = String::from_utf8(page.to_vec()).unwrap();
    assert!(page.contains(r#"name="kernoid-brand" content="notenwart""#), "{page}");
    assert_eq!(running.answer("GET", "/login/brand/icon", "", Value::Null).await.status(), StatusCode::OK);
    let (_, description) = running.api("GET", "/openapi.json", "", Value::Null).await;
    assert_eq!(description["info"]["license"]["identifier"], json!("MIT"));
    running.server.stop().await.unwrap();
    place.remove().await;
}
