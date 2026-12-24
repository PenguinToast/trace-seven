//! Read back only authenticated Rust recordings, one bounded game at a time.
use super::{LIMIT, Metadata, Recording, invalid};
use crate::native::{install_key, signing_key};
use std::{env, io};
use tokio_postgres::types::Json;

pub(crate) async fn archive_cli(public: bool) -> io::Result<bool> {
    let mut args = env::args().skip(1);
    let Some(flag) = args.next() else {
        return Ok(false);
    };
    if flag != "--check-archives"
        || args.next().is_some()
        || !public
        || env::var("GAME_MULTI_ACTIVE").as_deref() != Ok("1")
    {
        return Err(crate::diagnostic::configuration(
            "Expected --check-archives on a managed database.",
        ));
    }
    let mut db = trace7_database::native::initialize()
        .await
        .map_err(crate::diagnostic::database_setup)?;
    install_key(&db).await?;
    let tx = db
        .build_transaction()
        .read_only(true)
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .start()
        .await
        .map_err(|_| invalid())?;
    for kind in ["match", "room"] {
        let mut after: Option<String> = None;
        let mut count = 0usize;
        loop {
            let ids = tx
                .query(
                    "SELECT id FROM native_archives WHERE kind=$1
                 AND ($2::text IS NULL OR id>$2) ORDER BY id LIMIT 64",
                    &[&kind, &after],
                )
                .await
                .map_err(|_| invalid())?;
            if ids.is_empty() {
                break;
            }
            for row in ids {
                let id: String = row.get(0);
                let row = tx
                    .query_one(
                        "SELECT metadata,payload,retained,reported FROM native_archives
                     WHERE kind=$1 AND id=$2
                        AND octet_length(payload)<=$3 AND octet_length(metadata::text)<=$3",
                        &[&kind, &id, &(LIMIT as i32)],
                    )
                    .await
                    .map_err(|_| invalid())?;
                let Json(meta): Json<Metadata> = row.try_get(0).map_err(|_| invalid())?;
                let tape = Recording::open(signing_key(), kind, &id, &meta, row.get(1))?;
                let retained: Vec<i32> = row.get(2);
                let reported: Vec<i32> = row.get(3);
                if !tape
                    .frames
                    .iter()
                    .filter(|f| !f.2.is_empty())
                    .map(|f| f.0)
                    .eq(retained)
                    || !tape
                        .frames
                        .iter()
                        .zip(tape.steps)
                        .filter(|(_, s)| s.reported == Some(true))
                        .map(|(f, _)| f.0)
                        .eq(reported)
                {
                    return Err(invalid());
                }
                trace7_archive::verify_forest(&tape.frames).map_err(|_| invalid())?;
                after = Some(id);
                count += 1;
            }
        }
        println!("Verified {count} {kind} archives.");
    }
    tx.commit().await.map_err(|_| invalid())?;
    Ok(true)
}
