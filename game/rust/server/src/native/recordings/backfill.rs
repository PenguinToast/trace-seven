//! One repeatable-read snapshot per original. Readers stay on their
//! current source throughout this online preparation step.
use super::{Decision, LIMIT, Metadata, Puzzle, Recording, Step, invalid};
use crate::{
    diagnostic::configuration,
    native::{matches::import::backfill_session, signing_key},
};
use std::{env, io};
use tokio_postgres::{Client, IsolationLevel, Transaction, types::Json};

fn database(_: tokio_postgres::Error) -> io::Error {
    configuration(
        "Archive database check failed. Verify the schema, grants and source consistency before retrying.",
    )
}

async fn match_source(tx: &Transaction<'_>, id: &str) -> io::Result<(Metadata, Recording)> {
    // Bound the materialized result before fetching TOAST values. The same
    // snapshot supplies sizes, headers and bodies, including abandoned forks.
    let row = tx
        .query_one(
            "SELECT c,r,data,p.author,p.definition::text,(m.summary).pruned,
           (SELECT coalesce(sum(128::bigint + octet_length(frame)
               + coalesce(octet_length(side),0) + coalesce(octet_length(key),0)),0)
               FROM steps s WHERE s.id=m.id)
           + (SELECT coalesce(sum(128::bigint + coalesce(octet_length(memory),0)
               + coalesce(octet_length(phase),0) + coalesce(octet_length(label),0)),0)
               FROM decisions d WHERE d.id=m.id)
           + octet_length(m.data) + octet_length(c) + octet_length(r)
           + coalesce(octet_length(p.definition::text),0) + coalesce(octet_length(p.author),0) <= $2::bigint
         FROM matches m LEFT JOIN puzzle_snapshots p ON p.match_id=m.id WHERE m.id=$1",
            &[&id, &(LIMIT as i64)],
        )
        .await
        .map_err(database)?;
    if !row.get::<_, bool>(6) {
        return Err(invalid());
    }
    let meta = Metadata {
        c: Some(row.get(0)),
        r: Some(row.get(1)),
        data: row.get(2),
        puzzle: row.get::<_, Option<String>>(3).map(|author| Puzzle {
            author,
            definition: row.get(4),
        }),
    };
    let doc: serde_json::Value = serde_json::from_str(&meta.data).map_err(|_| invalid())?;
    if doc["id"] != id
        || doc["seats"]["corp"]["owner"].as_str() != meta.c.as_deref()
        || doc["seats"]["runner"]["owner"].as_str() != meta.r.as_deref()
    {
        return Err(configuration("Historical seat identity mismatch."));
    }
    let mut recording = Recording::default();
    for s in tx
        .query(
            "SELECT rev,parent,side,key,reported,frame FROM steps WHERE id=$1 ORDER BY rev",
            &[&id],
        )
        .await
        .map_err(database)?
    {
        recording.frames.push((s.get(0), s.get(1), s.get(5)));
        recording.steps.push(Step {
            side: s.get(2),
            key: s.get(3),
            reported: s.get(4),
        });
    }
    if !row.get::<_, bool>(5)
        && !recording
            .frames
            .iter()
            .any(|(rev, _, frame)| doc["head"] == *rev && !frame.is_empty())
    {
        return Err(configuration("Missing retained historical head."));
    }
    for d in tx
        .query(
            "SELECT rev,turn,phase,label,memory,memory_rev FROM decisions WHERE id=$1 ORDER BY rev",
            &[&id],
        )
        .await
        .map_err(database)?
    {
        recording.decisions.push(Decision {
            rev: d.get(0),
            turn: d.get(1),
            phase: d.get(2),
            label: d.get(3),
            memory: d.get(4),
            memory_rev: d.get(5),
        });
    }
    Ok((meta, recording))
}

#[derive(Default)]
struct Counts {
    verified: usize,
    inserted: usize,
    frames: usize,
    empty: usize,
    decisions: usize,
    snapshots: usize,
}

#[cfg(test)]
pub(in crate::native) async fn copy_test_match(db: &mut Client, id: &str) -> io::Result<()> {
    one(db, "match", id, true, &mut Counts::default()).await
}

async fn one(
    db: &mut Client,
    kind: &'static str,
    id: &str,
    write: bool,
    counts: &mut Counts,
) -> io::Result<()> {
    let tx = db
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(!write)
        .start()
        .await
        .map_err(database)?;
    let (meta, mut source) = if kind == "room" {
        let data = tx
            .query_one(
                "SELECT data FROM rooms WHERE id=$1 AND octet_length(data)<=$2",
                &[&id, &(LIMIT as i32)],
            )
            .await
            .map_err(database)?
            .get(0);
        (
            Metadata {
                data,
                c: None,
                r: None,
                puzzle: None,
            },
            Recording::default(),
        )
    } else {
        match_source(&tx, id).await?
    };
    let owner = id.to_owned();
    let (source, meta, bytes) = tokio::task::spawn_blocking(move || {
        source.convert()?;
        let bytes = source.seal(signing_key(), kind, &owner, &meta)?;
        Ok::<_, io::Error>((source, meta, bytes))
    })
    .await
    .map_err(|_| invalid())??;
    let inserted = if write {
        tx.execute("INSERT INTO native_archives(kind,id,metadata,payload) VALUES($1,$2,$3,$4) ON CONFLICT (kind,id) DO NOTHING",
            &[&kind,&id,&Json(&meta),&bytes]).await.map_err(database)?
    } else {
        0
    };
    // Authenticate and decode a database readback even for duplicate IDs.
    // No archive is ever repaired in place on conflict.
    let row = tx
        .query_one(
            "SELECT metadata,payload FROM native_archives WHERE kind=$1 AND id=$2
        AND octet_length(payload)<=$3 AND octet_length(metadata::text)<=$3",
            &[&kind, &id, &(LIMIT as i32)],
        )
        .await
        .map_err(database)?;
    let stored: Json<Metadata> = row.try_get(0).map_err(database)?;
    if stored.0 != meta
        || Recording::open(signing_key(), kind, id, &stored.0, row.get(1))? != source
    {
        return Err(configuration(
            "Archive and original disagree. Resolve the source change before continuing.",
        ));
    }
    tx.commit().await.map_err(database)?;
    counts.verified += 1;
    counts.inserted += inserted as usize;
    counts.frames += source.frames.len();
    counts.empty += source
        .frames
        .iter()
        .filter(|(_, _, f)| f.is_empty())
        .count();
    counts.decisions += source.decisions.len();
    counts.snapshots += usize::from(meta.puzzle.is_some());
    Ok(())
}

async fn verify_inventory(db: &Client, complete: bool) -> io::Result<()> {
    let valid:bool=db.query_one(
        "WITH originals(kind,id) AS (SELECT 'match',id FROM matches UNION ALL SELECT 'room',id FROM rooms)
         SELECT NOT EXISTS (SELECT FROM steps s WHERE NOT EXISTS (SELECT FROM matches m WHERE m.id=s.id))
         AND NOT EXISTS (SELECT FROM decisions d WHERE NOT EXISTS (SELECT FROM matches m WHERE m.id=d.id))
         AND NOT EXISTS (SELECT FROM puzzle_snapshots p WHERE NOT EXISTS (SELECT FROM matches m WHERE m.id=p.match_id))
         AND NOT EXISTS (SELECT FROM originals o FULL JOIN native_archives a USING(kind,id)
             WHERE o.id IS NULL OR ($1 AND a.id IS NULL))",&[&complete]).await.map_err(database)?.get(0);
    if !valid {
        return Err(configuration(
            "Orphaned or missing archive records. Source storage must be retained.",
        ));
    }
    Ok(())
}

pub(crate) async fn archive_cli(public: bool) -> io::Result<bool> {
    let write = match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [flag] if flag == "--backfill-archives" => true,
        [flag] if flag == "--check-archives" => false,
        _ => return Ok(false),
    };
    let mut db = backfill_session(public).await?;
    verify_inventory(&db, !write).await?;
    for (kind, table) in [("room", "rooms"), ("match", "matches")] {
        let mut counts = Counts::default();
        let mut after = None;
        loop {
            let ids=db.query(&format!("SELECT id FROM {table} WHERE $1::text IS NULL OR id>$1 ORDER BY id LIMIT 64"),&[&after]).await.map_err(database)?;
            if ids.is_empty() {
                break;
            }
            for row in ids {
                let id: String = row.get(0);
                one(&mut db, kind, &id, write, &mut counts).await?;
                after = Some(id);
                if counts.verified.is_multiple_of(500) {
                    println!("{kind} verified {}.", counts.verified);
                }
            }
        }
        println!(
            "{kind} verified {}, inserted {}, steps {} (empty {}), decisions {}, puzzle snapshots {}.",
            counts.verified,
            counts.inserted,
            counts.frames,
            counts.empty,
            counts.decisions,
            counts.snapshots
        );
    }
    verify_inventory(&db, true).await?;
    Ok(true)
}
