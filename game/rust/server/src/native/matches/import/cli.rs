//! The inventory only reads legacy data. Managed backfills share the native
//! writer lease. The offline commands still require exclusive ownership.
use super::{COPIED, LIVE, blocked_reason, transfer, validate};
use crate::native::{install_key, now};
use std::{collections::BTreeMap, env, io};
use tokio_postgres::{GenericClient, IsolationLevel};

mod backfill;

/// PUBLIC_ORIGIN selects the managed-only path of initialize(). The local
/// replica path can install or upgrade a standalone schema and must never
/// run as a side effect of an operator's backfill command.
pub(in crate::native) async fn backfill_session(
    public: bool,
) -> io::Result<tokio_postgres::Client> {
    if !public
        || !env::var("PUBLIC_ORIGIN").is_ok_and(|s| !s.is_empty())
        || env::var("GAME_MULTI_ACTIVE").as_deref() != Ok("1")
    {
        return Err(crate::diagnostic::configuration(
            "Online backfill requires PUBLIC_ORIGIN and GAME_MULTI_ACTIVE=1",
        ));
    }
    let db = trace7_database::native::initialize()
        .await
        .map_err(crate::diagnostic::database_setup)?;
    db.batch_execute(
        "SET lock_timeout='250ms'; SET statement_timeout='15s';
         SET idle_in_transaction_session_timeout='30s'",
    )
    .await
    .map_err(database)?;
    if db
        .query_opt("SELECT FROM native_bootstrap WHERE task='rooms'", &[])
        .await
        .map_err(database)?
        .is_none()
    {
        return Err(crate::diagnostic::configuration(
            "Wait for the first native room import to commit before backfilling.",
        ));
    }
    install_key(&db).await?;
    Ok(db)
}

fn database(_: tokio_postgres::Error) -> io::Error {
    crate::diagnostic::configuration(
        "Could not check legacy games. Verify the database, schema and grants.",
    )
}

fn commit_error(_: tokio_postgres::Error) -> io::Error {
    crate::diagnostic::configuration(
        "Last commit status unknown. Only confirmed copies are counted. Run --check-active before retrying.",
    )
}

#[derive(PartialEq)]
enum Offline {
    Preview,
    Atomic,
    Verified,
}

#[derive(Default)]
struct Report {
    passed: u64,
    blocked: BTreeMap<String, u64>,
}

impl Report {
    fn record(&mut self, result: Result<(), String>) -> io::Result<()> {
        let Err(error) = result else {
            self.passed += 1;
            return Ok(());
        };
        let code = blocked_reason(&error).ok_or_else(|| {
            crate::diagnostic::configuration(
                "Cannot verify migration. Check database access and schema.",
            )
        })?;
        *self.blocked.entry(code.into()).or_default() += 1;
        Ok(())
    }

    fn incomplete(self, result: io::Result<()>) -> io::Result<bool> {
        for (code, count) in self.blocked {
            eprintln!("{code} {count}");
        }
        result?;
        Err(crate::diagnostic::configuration(
            "Retry busy games and resolve blocked recordings before completing migration.",
        ))
    }

    fn finish(self, verb: &str) -> io::Result<bool> {
        if self.blocked.is_empty() {
            println!("{verb} {} active games, blocked 0.", self.passed);
            return Ok(true);
        }
        let blocked = self.blocked.values().sum::<u64>();
        eprintln!(
            "Verified {} active games, blocked {blocked}. No games copied.",
            self.passed
        );
        self.incomplete(Ok(()))
    }

    fn verified(self, result: io::Result<()>) -> io::Result<bool> {
        if result.is_ok() && self.blocked.is_empty() {
            return self.finish("Copied");
        }
        let blocked = self.blocked.values().sum::<u64>();
        eprintln!(
            "Incomplete import. Committed {} active games, blocked {blocked}.",
            self.passed
        );
        self.incomplete(result)
    }
}

pub(super) async fn page(
    db: &impl GenericClient,
    eligible: &str,
    at: i64,
    after: &Option<String>,
) -> io::Result<Vec<String>> {
    // Missing summary fields make eligibility UNKNOWN. Never mistake an
    // incomplete backfill for an empty set of games awaiting conversion.
    if after.is_none()
        && db
            .query_opt(
                "SELECT FROM matches m WHERE (m.summary).finished IS NULL
             OR (m.summary).pruned IS NULL LIMIT 1",
                &[],
            )
            .await
            .map_err(database)?
            .is_some()
    {
        return Err(crate::diagnostic::configuration(
            "Backfill match summaries before checking active games.",
        ));
    }
    let query = format!(
        "SELECT m.id FROM matches m WHERE {eligible}
             AND ($2::text IS NULL OR m.id > $2) ORDER BY m.id LIMIT 64"
    );
    db.query(&query, &[&at, after])
        .await
        .map_err(database)?
        .iter()
        .map(|r| r.try_get(0).map_err(database))
        .collect()
}

async fn inventory() -> io::Result<bool> {
    let mut db = trace7_database::native::connect_read_only()
        .await
        .map_err(crate::diagnostic::database_setup)?;
    let native: bool = db
        .query_one("SELECT to_regclass('native_matches') IS NOT NULL", &[])
        .await
        .map_err(database)?
        .try_get(0)
        .map_err(database)?;
    let copied = if native { COPIED } else { "false" };
    let eligible = format!("{LIVE} AND NOT {copied}");
    let summary = format!(
        "SELECT
        count(*) FILTER (WHERE (m.summary).finished),
        count(*) FILTER (WHERE NOT (m.summary).finished AND NOT ({LIVE})),
        count(*) FILTER (WHERE {LIVE} AND {copied}),
        count(*) FILTER (WHERE {eligible}) FROM matches m"
    );
    let row = db
        .query_one(&summary, &[&(now() as i64)])
        .await
        .map_err(database)?;
    let count = |i: usize| row.try_get::<_, i64>(i).map_err(database);
    println!(
        "Finished {}. Expired or pruned {}. Already copied {}. Eligible {}.",
        count(0)?,
        count(1)?,
        count(2)?,
        count(3)?
    );
    // The live inventory can change while we scan. Recheck eligibility in
    // the same short snapshot as the head and all of its actual parents.
    let still_active = format!("SELECT FROM matches m WHERE {eligible} AND m.id=$2");
    let mut report = Report::default();
    let mut after = None;
    loop {
        let ids = page(&db, &eligible, now() as i64, &after).await?;
        if ids.is_empty() {
            return report.finish("Checked");
        }
        for id in ids {
            let tx = db
                .build_transaction()
                .read_only(true)
                .isolation_level(IsolationLevel::RepeatableRead)
                .start()
                .await
                .map_err(database)?;
            if tx
                .query_opt(&still_active, &[&(now() as i64), &id])
                .await
                .map_err(database)?
                .is_some()
            {
                report.record(validate(&tx, &id).await)?;
            }
            tx.rollback().await.map_err(database)?;
            after = Some(id);
        }
    }
}

// A client creates a transaction per game. With a transaction as the caller,
// these become savepoints under the single preview or atomic import.
async fn copy_games(db: &mut impl GenericClient, report: &mut Report) -> io::Result<()> {
    let eligible = format!("{LIVE} AND NOT {COPIED}");
    let at = now() as i64;
    let mut after = None;
    loop {
        let ids = page(db, &eligible, at, &after).await?;
        if ids.is_empty() {
            return Ok(());
        }
        for id in ids {
            let game = db.transaction().await.map_err(database)?;
            let outcome = transfer(&game, &id).await;
            if outcome.is_ok() {
                // Exercise deferred checks on the preview path too.
                game.batch_execute("SET CONSTRAINTS ALL IMMEDIATE")
                    .await
                    .map_err(database)?;
                game.commit().await.map_err(commit_error)?;
            } else {
                // A reader may have mapped an SQL error to a rejected save.
                // Never continue copying if PostgreSQL aborted the transaction.
                let status = game.batch_execute("SELECT 1").await;
                game.rollback().await.map_err(database)?;
                status.map_err(database)?;
            }
            report.record(outcome)?;
            after = Some(id);
        }
    }
}

pub(crate) async fn import_cli(public: bool) -> io::Result<bool> {
    let args: Vec<_> = env::args().skip(1).collect();
    let mode = match args.as_slice() {
        [] => return Ok(false),
        [flag] if flag == "--check-legacy" => return inventory().await,
        [flag] if flag == "--backfill-active" => return backfill::run(public).await,
        [flag] if flag == "--check-active" => Offline::Preview,
        [flag] if flag == "--import-active" => Offline::Atomic,
        [flag] if flag == "--import-verified" => Offline::Verified,
        _ => {
            return Err(crate::diagnostic::configuration(
                "Expected --check-legacy, --backfill-active, --check-active, --import-active or --import-verified",
            ));
        }
    };
    if public || env::var("GAME_MULTI_ACTIVE").as_deref() == Ok("1") {
        return Err(crate::diagnostic::configuration(
            "Active import requires an offline local database",
        ));
    }
    let mut db = trace7_database::native::offline()
        .await
        .map_err(crate::diagnostic::database_setup)?;
    install_key(&db).await?;
    db.batch_execute("SET default_transaction_isolation = 'repeatable read'")
        .await
        .map_err(database)?;
    let mut report = Report::default();
    if mode == Offline::Verified {
        let result = copy_games(&mut db, &mut report).await;
        return report.verified(result);
    }
    let mut tx = db.transaction().await.map_err(database)?;
    copy_games(&mut tx, &mut report).await?;
    if mode == Offline::Atomic && report.blocked.is_empty() {
        tx.commit().await.map_err(commit_error)?;
        report.finish("Copied")
    } else {
        tx.rollback().await.map_err(database)?;
        report.finish("Verified")
    }
}
