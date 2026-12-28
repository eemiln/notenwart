// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the tables hold about people is found, exported and erased.

mod common;

use axum::http::StatusCode;
use common::{Place, until};
use serde_json::{Value, json};
use uuid::Uuid;

/// Columns of ids that are neither an account nor a key of or to a table here.
const NO_ACCOUNT: [&str; 3] = ["ensemble_groups.ensemble", "ensemble_groups.instrument", "libraries.organisation"];

#[tokio::test(flavor = "multi_thread")]
async fn every_column_with_an_account_is_known() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let mut db = place.database().await;
    // A new column with an id is a key, or it belongs into one of the two lists.
    let mut found: Vec<String> = sqlx::query_scalar(
        "SELECT c.table_name || '.' || c.column_name FROM information_schema.columns c
              JOIN information_schema.tables t USING (table_schema, table_name)
         WHERE c.table_schema = 'notenwart' AND t.table_type = 'BASE TABLE' AND c.data_type = 'uuid' AND c.column_name <> 'id' AND NOT EXISTS (
             SELECT FROM pg_constraint f JOIN pg_attribute a ON a.attrelid = f.conrelid AND a.attnum = ANY (f.conkey)
             WHERE f.contype = 'f' AND f.conrelid = format('notenwart.%I', c.table_name)::regclass
               AND a.attname = c.column_name AND c.column_name <> 'account')",
    )
    .fetch_all(&mut db)
    .await
    .unwrap();
    found.retain(|column| !NO_ACCOUNT.contains(&column.as_str()));
    found.sort();
    assert_eq!(found, notenwart_store::privacy::ACCOUNTS);
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_account_goes_with_what_is_its_own() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let rows = json!([
        {"name": "Bob", "address": "bob@one.example", "ensemble": "Chor", "instrument": "Tenor", "number": 2},
    ]);
    let (_, answer) = running.api("POST", "/people/import", &ada, json!({ "rows": rows })).await;
    assert_eq!(answer["done"], json!(true), "{answer}");
    let bob = running.account("bob@one.example").await;

    // Everywhere an account can be named, before the features are there that write it.
    let mut db = place.database().await;
    let everywhere = format!(
        "DO $$ DECLARE org uuid; w uuid; s uuid; p uuid; e uuid; bob uuid := '{bob}'; BEGIN
            SELECT organisation, id INTO org, e FROM notenwart.ensembles;
            INSERT INTO notenwart.works (organisation, title) VALUES (org, 'Song') RETURNING id INTO w;
            INSERT INTO notenwart.sources (work, document, file_name, sha256, pages)
                VALUES (w, 'd1', 'a.pdf', decode(repeat('00', 32), 'hex'), 1) RETURNING id INTO s;
            INSERT INTO notenwart.parts (work, source, document, label, pages)
                VALUES (w, s, 'd2', 'Tenor 2', '{{1}}') RETURNING id INTO p;
            INSERT INTO notenwart.part_grants (ensemble, account, part, granted_by) VALUES (e, bob, p, bob);
            INSERT INTO notenwart.annotations (account, part) VALUES (bob, p);
            INSERT INTO notenwart.shared_annotations (ensemble, part, updated_by) VALUES (e, p, bob);
            INSERT INTO notenwart.recordings (work, document, title, kind, origin, media_type, sha256, created_by)
                VALUES (w, 'd3', 'Take', 'full', 'recorded', 'audio/mpeg', decode(repeat('00', 32), 'hex'), bob);
            INSERT INTO notenwart.guest_links (ensemble, name, token_hash, expires_on, created_by)
                VALUES (e, 'Guest', 'x', current_date, bob);
            INSERT INTO notenwart.news (kind, ensemble, part, by_whom, recipient) VALUES ('parts', e, p, bob, bob);
            INSERT INTO notenwart.loans (organisation, work, item, borrower, borrower_name, note)
                VALUES (org, w, 'Tenor 2', bob, 'Bob', 'his own copy');
        END $$"
    );
    sqlx::raw_sql(sqlx::AssertSqlSafe(everywhere)).execute(&mut db).await.unwrap();

    let export = notenwart_store::privacy::export(&mut db, bob).await.unwrap();
    let kinds = export.as_object().unwrap();
    assert!(kinds.len() == 9 && kinds.values().all(|kind| kind.as_array().unwrap().len() == 1), "{export}");
    assert_eq!(export["ensembles"][0]["plays"][0], json!({"instrument": "Tenor", "number": 2}));

    // A request to erase the account is refused while something is lent to it, and while it is the library's only admin.
    let request = async || {
        let erase = json!({"account": bob.to_string(), "kind": "erase"});
        let (status, answer) = running.send("POST", "/v1/privacy/requests", &ada, erase).await;
        assert!(status.is_client_error(), "{status} {answer}");
        answer.to_string()
    };
    let answer = request().await;
    assert!(answer.contains("lent"), "{answer}");
    sqlx::query("UPDATE notenwart.loans SET returned_on = current_date").execute(&mut db).await.unwrap();
    let role = async |account: Uuid, role: &str, by: &str| {
        let (status, answer) = running.api("PATCH", &format!("/people/{account}"), by, json!({ "role": role })).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    };
    let ada_id = running.account("ada@one.example").await;
    role(bob, "admin", &ada).await;
    role(ada_id, "member", &ada).await;
    let answer = request().await;
    assert!(answer.contains("only admin"), "{answer}");
    running.password("bob@one.example").await;
    let bob_in = running.sign_in("bob@one.example").await;
    role(ada_id, "admin", &bob_in).await;

    // His own archive has it, with what kernoid and aktujo have; nobody else gets it.
    let export = json!({"kind": "export"});
    let (status, asked) = running.send("POST", "/v1/account/privacy/requests", &bob_in, export).await;
    assert_eq!(status, StatusCode::CREATED, "{asked}");
    let archive = format!("/v1/account/privacy/requests/{}/export", asked["id"].as_str().unwrap());
    let fetch = async |token: &str| running.answer("GET", &archive, token, Value::Null).await;
    until("the archive", async || fetch(&bob_in).await.status() == StatusCode::OK).await;
    let bytes = axum::body::to_bytes(fetch(&bob_in).await.into_body(), usize::MAX).await.unwrap();
    let named = |name: &str| bytes.windows(name.len()).any(|part| part == name.as_bytes());
    assert!(bytes.starts_with(b"PK") && named("notenwart/music.json") && named("identity/account.json"));
    assert_eq!(fetch(&ada).await.status(), StatusCode::NOT_FOUND);

    // An administrator who deletes a deactivated account is not stopped by kernoid (K4 in docs/rfc/0001).
    let path = format!("/v1/accounts/{bob}");
    let (status, answer) = running.send("PATCH", &path, &ada, json!({"active": false})).await;
    assert!(status.is_success(), "{status} {answer}");
    let (status, answer) = running.send("DELETE", &path, &ada, Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");

    until("the erasure", async || {
        let mut left = 0;
        for column in notenwart_store::privacy::ACCOUNTS {
            let (table, column) = column.split_once('.').unwrap();
            let count = format!("SELECT count(*) FROM notenwart.{table} WHERE {column} = $1");
            let mut db = place.database().await;
            let count: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(count)).bind(bob).fetch_one(&mut db).await.unwrap();
            left += count;
        }
        left == 0
    })
    .await;
    let (name, note): (String, Option<String>) =
        sqlx::query_as("SELECT borrower_name, note FROM notenwart.loans").fetch_one(&mut db).await.unwrap();
    assert_eq!((name.as_str(), note), ("–", None));
    let (_, people) = running.api("GET", "/people", &ada, Value::Null).await;
    assert_eq!(people.as_array().unwrap().len(), 1);
    running.server.stop().await.unwrap();
    place.remove().await;
}
