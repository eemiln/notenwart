// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the tables hold about an account: everything for its export, and its erasure.

use serde_json::Value;
use sqlx::{PgExecutor, PgPool, Result};
use uuid::Uuid;

/// Every column that names an account, `<table>.<column>`. [`export`] and [`erase`] go through all of them.
pub const ACCOUNTS: [&str; 11] = [
    "annotations.account",
    "ensemble_member_plays.account",
    "ensemble_members.account",
    "guest_links.created_by",
    "loans.borrower",
    "news.by_whom",
    "news.recipient",
    "part_grants.account",
    "part_grants.granted_by",
    "recordings.created_by",
    "shared_annotations.updated_by",
];

/// Everything about an account, as one JSON object with a list for each kind.
pub async fn export(db: impl PgExecutor<'_>, account: Uuid) -> Result<Value> {
    sqlx::query_scalar!(
        r#"SELECT jsonb_build_object(
            'ensembles', (SELECT coalesce(jsonb_agg(jsonb_build_object('ensemble', e.name, 'leads', m.leads,
                    'since', m.created_at, 'plays', (
                        SELECT coalesce(jsonb_agg(jsonb_build_object('instrument', i.name, 'number', p.number)), '[]')
                        FROM notenwart.ensemble_member_plays p JOIN notenwart.instruments i ON i.id = p.instrument
                        WHERE p.ensemble = m.ensemble AND p.account = m.account))), '[]')
                FROM notenwart.ensemble_members m JOIN notenwart.ensembles e ON e.id = m.ensemble
                WHERE m.account = $1),
            'single_parts', (SELECT coalesce(jsonb_agg(jsonb_build_object('work', w.title, 'part', p.label,
                    'ensemble', e.name, 'since', g.created_at)), '[]')
                FROM notenwart.part_grants g JOIN notenwart.parts p ON p.id = g.part
                JOIN notenwart.works w ON w.id = p.work JOIN notenwart.ensembles e ON e.id = g.ensemble
                WHERE g.account = $1),
            'markings', (SELECT coalesce(jsonb_agg(jsonb_build_object('work', w.title, 'part', p.label,
                    'pages', a.pages, 'updated_at', a.updated_at)), '[]')
                FROM notenwart.annotations a JOIN notenwart.parts p ON p.id = a.part
                JOIN notenwart.works w ON w.id = p.work WHERE a.account = $1),
            'loans', (SELECT coalesce(jsonb_agg(jsonb_build_object('work', w.title, 'item', l.item,
                    'quantity', l.quantity, 'name', l.borrower_name, 'lent_on', l.lent_on, 'due_on', l.due_on,
                    'returned_on', l.returned_on, 'note', l.note)), '[]')
                FROM notenwart.loans l JOIN notenwart.works w ON w.id = l.work WHERE l.borrower = $1),
            'granted', (SELECT coalesce(jsonb_agg(jsonb_build_object('work', w.title, 'part', p.label,
                    'ensemble', e.name, 'at', g.created_at)), '[]')
                FROM notenwart.part_grants g JOIN notenwart.parts p ON p.id = g.part
                JOIN notenwart.works w ON w.id = p.work JOIN notenwart.ensembles e ON e.id = g.ensemble
                WHERE g.granted_by = $1),
            'shared_markings', (SELECT coalesce(jsonb_agg(jsonb_build_object('work', w.title, 'part', p.label,
                    'ensemble', e.name, 'pages', s.pages, 'updated_at', s.updated_at)), '[]')
                FROM notenwart.shared_annotations s JOIN notenwart.parts p ON p.id = s.part
                JOIN notenwart.works w ON w.id = p.work JOIN notenwart.ensembles e ON e.id = s.ensemble
                WHERE s.updated_by = $1),
            'recordings', (SELECT coalesce(jsonb_agg(jsonb_build_object('work', w.title, 'title', r.title,
                    'added_at', r.created_at)), '[]')
                FROM notenwart.recordings r JOIN notenwart.works w ON w.id = r.work WHERE r.created_by = $1),
            'guest_links', (SELECT coalesce(jsonb_agg(jsonb_build_object('ensemble', e.name, 'for', g.name,
                    'expires_on', g.expires_on, 'created_at', g.created_at)), '[]')
                FROM notenwart.guest_links g JOIN notenwart.ensembles e ON e.id = g.ensemble
                WHERE g.created_by = $1),
            'not_told_yet', (SELECT coalesce(jsonb_agg(jsonb_build_object('ensemble', e.name, 'kind', n.kind,
                    'done_by_them', n.by_whom IS NOT DISTINCT FROM $1, 'at', n.last)), '[]')
                FROM notenwart.news n JOIN notenwart.ensembles e ON e.id = n.ensemble
                WHERE n.by_whom = $1 OR n.recipient = $1)
        ) AS "export!""#,
        account
    )
    .fetch_one(db)
    .await
}

/// Removes what is the account's own and its name everywhere else. Again, it finds nothing and does nothing.
pub async fn erase(db: &PgPool, account: Uuid) -> Result<()> {
    let mut tx = db.begin().await?;
    // With it goes what they play and what they were granted.
    sqlx::query!("DELETE FROM notenwart.ensemble_members WHERE account = $1", account).execute(&mut *tx).await?;
    sqlx::query!("DELETE FROM notenwart.annotations WHERE account = $1", account).execute(&mut *tx).await?;
    sqlx::query!("DELETE FROM notenwart.news WHERE recipient = $1", account).execute(&mut *tx).await?;
    sqlx::query!("UPDATE notenwart.news SET by_whom = NULL WHERE by_whom = $1", account).execute(&mut *tx).await?;
    // That something was lent stays, to whom does not.
    sqlx::query!(
        "UPDATE notenwart.loans SET borrower = NULL, borrower_name = '–', note = NULL WHERE borrower = $1",
        account
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!("UPDATE notenwart.part_grants SET granted_by = NULL WHERE granted_by = $1", account)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("UPDATE notenwart.shared_annotations SET updated_by = NULL WHERE updated_by = $1", account)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("UPDATE notenwart.recordings SET created_by = NULL WHERE created_by = $1", account)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("UPDATE notenwart.guest_links SET created_by = NULL WHERE created_by = $1", account)
        .execute(&mut *tx)
        .await?;
    tx.commit().await
}

/// How many open loans an account has.
pub async fn open_loans(db: impl PgExecutor<'_>, account: Uuid) -> Result<i64> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM notenwart.loans WHERE borrower = $1 AND returned_on IS NULL"#,
        account
    )
    .fetch_one(db)
    .await
}
