// SPDX-License-Identifier: AGPL-3.0-or-later
//! Printed parts lent: who sees and keeps them, and who is told to bring them back.

mod common;

use axum::http::StatusCode;
use common::{band::Band, refused, until};
use kernoid_platform::jobs::kernoid_jobs::NewJob;
use serde_json::{Value, json};

/// The titles of someone's notices from notenwart, the newest first.
async fn told(band: &Band, name: &str) -> Vec<String> {
    let path = "/v1/account/notifications";
    let (status, inbox) = band.running.send("GET", path, &band.tokens[name], Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{inbox}");
    let notices = inbox["notices"].as_array().unwrap_or_else(|| panic!("{inbox}")).iter();
    notices.filter(|notice| notice["program"] == "notenwart").map(|notice| notice["title"].to_string()).collect()
}

/// Lets the reminders go now rather than within the hour, and waits until they have.
async fn remind(band: &mut Band) {
    let queue = band.running.server.kernoid().unwrap().queue().clone();
    queue.add_now(NewJob::new("notenwart.remind", Value::Null)).await.unwrap();
    until("the reminders went out", async || {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM notenwart.loans WHERE returned_on IS NULL AND borrower IS NOT NULL
             AND (reminded_at IS NULL AND due_on <= current_date + 1
                  OR overdue_reminded_at IS NULL AND due_on < current_date)",
        )
        .fetch_one(&mut band.db)
        .await
        .unwrap();
        waiting == 0
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_staff_lends_and_whoever_borrowed_is_reminded() {
    let Some(mut band) = Band::new().await else { return };
    let day = async |band: &mut Band, days: i32| -> String {
        let day = sqlx::query_scalar("SELECT to_char(current_date + $1, 'YYYY-MM-DD')").bind(days);
        day.fetch_one(&mut band.db).await.unwrap()
    };
    let (yesterday, tomorrow, later) = (day(&mut band, -1).await, day(&mut band, 1).await, day(&mut band, 9).await);
    let to = format!("/works/{}/loans", band.work);
    let tokens = band.tokens.clone();
    let token = |name: &str| tokens[name].clone();

    // Only the staff.
    let loan = |to: &str, due: &str| json!({"item": "Horn 1", "borrower": to, "due_on": due});
    let hana = band.ids["hana"].clone();
    for name in ["lea", "otto", "hana", "nora"] {
        let new = loan(&hana, &later);
        refused(&band.running.api("POST", &to, &token(name), new).await, StatusCode::FORBIDDEN, "needs_staff");
        for path in ["/loans", &to] {
            let answer = band.running.api("GET", path, &token(name), Value::Null).await;
            refused(&answer, StatusCode::FORBIDDEN, "needs_staff");
        }
    }
    let (status, lent) = band.running.api("POST", &to, &token("lib"), loan(&hana, &later)).await;
    assert_eq!((status, &lent["quantity"]), (StatusCode::CREATED, &json!(1)), "{lent}");
    assert_eq!((&lent["borrower_name"], &lent["title"]), (&json!("hana@one.example"), &json!("March")));
    let someone = json!({"item": "Complete set", "borrower_name": "Karl from the choir", "due_on": yesterday});
    band.running.add(&to, &token("lib"), someone).await;
    for (wrong, code) in [
        (json!({"item": "", "borrower": hana}), "loan"),
        (json!({"item": "Horn"}), "borrower"),
        (json!({"item": "Horn", "borrower": uuid::Uuid::new_v4()}), "borrower"),
        (json!({"item": "Horn", "borrower": hana, "due_on": "2027-13-01"}), "date"),
    ] {
        let answer = band.running.api("POST", &to, &token("lib"), wrong).await;
        refused(&answer, StatusCode::UNPROCESSABLE_ENTITY, code);
    }

    // Everyone sees what they have, and nothing of the others.
    let mine = async |band: &Band, name: &str| {
        let (status, mine) = band.running.api("GET", "/music/loans", &band.tokens[name], Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{mine}");
        mine.as_array().unwrap().len()
    };
    assert_eq!((mine(&band, "hana").await, mine(&band, "hugo").await, mine(&band, "lib").await), (1, 0, 0));
    let work = format!("/works/{}", band.work);
    let answer = band.running.api("DELETE", &work, &token("lib"), Value::Null).await;
    refused(&answer, StatusCode::CONFLICT, "lent");

    // Not yet; the day before; once more when it is late; and never twice.
    remind(&mut band).await;
    assert!(told(&band, "hana").await.is_empty());
    let path = format!("/loans/{}", lent["id"].as_str().unwrap());
    let due = async |band: &Band, due: &str| {
        let (status, changed) = band.running.api("PUT", &path, &band.tokens["lib"], loan(&band.ids["hana"], due)).await;
        assert_eq!((status, &changed["due_on"]), (StatusCode::OK, &json!(due)), "{changed}");
    };
    due(&band, &tomorrow).await;
    remind(&mut band).await;
    assert_eq!(told(&band, "hana").await.len(), 1);
    remind(&mut band).await;
    let first = told(&band, "hana").await;
    assert!(first.len() == 1 && first[0].contains("March"), "{first:?}");
    // She chose no language: the library's, which set the organisation's.
    assert!(first[0].contains("zurück"), "{first:?}");
    due(&band, &yesterday).await;
    remind(&mut band).await;
    let second = told(&band, "hana").await;
    assert!(second.iter().any(|title| !first.contains(title)), "{second:?}");
    for name in ["hugo", "lib", "ada"] {
        assert!(told(&band, name).await.is_empty(), "{name}");
    }

    // Given back, it is off the list, and the work may go.
    let back = json!({"item": "Horn 1", "borrower": hana, "due_on": yesterday, "returned_on": yesterday});
    refused(&band.running.api("PUT", &path, &token("hana"), back.clone()).await, StatusCode::FORBIDDEN, "needs_staff");
    assert_eq!(band.running.api("PUT", &path, &token("lib"), back).await.0, StatusCode::OK);
    assert_eq!(mine(&band, "hana").await, 0);
    let listed = async |band: &Band, path: &str| {
        let (_, listed) = band.running.api("GET", path, &band.tokens["lib"], Value::Null).await;
        listed.as_array().unwrap().len()
    };
    assert_eq!((listed(&band, "/loans").await, listed(&band, "/loans?returned=true").await), (1, 2));
    assert_eq!(listed(&band, &to).await, 2);
    let (_, open) = band.running.api("GET", "/loans", &token("lib"), Value::Null).await;
    let open = format!("/loans/{}", open[0]["id"].as_str().unwrap());
    refused(&band.running.api("DELETE", &open, &token("lea"), Value::Null).await, StatusCode::FORBIDDEN, "needs_staff");
    assert_eq!(band.running.api("DELETE", &open, &token("lib"), Value::Null).await.0, StatusCode::NO_CONTENT);
    let answer = band.running.api("DELETE", &open, &token("lib"), Value::Null).await;
    refused(&answer, StatusCode::NOT_FOUND, "unknown_loan");
    assert_eq!(band.running.api("DELETE", &work, &token("lib"), Value::Null).await.0, StatusCode::NO_CONTENT);
    band.end().await;
}
