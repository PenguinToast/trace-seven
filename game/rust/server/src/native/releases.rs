//! Multi-active releases claim each catalog entry once, after binding and
//! before readiness. Local sessions preview the newest entry without a write.
use super::now;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashSet, env, fs, io};
use tokio_postgres::{Client, Row};

#[derive(Deserialize)]
struct Change {
    id: String,
    title: String,
    changes: Vec<String>,
    #[serde(default)]
    supersedes: Option<Replacements>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Replacements {
    One(String),
    Many(Vec<String>),
}

impl Change {
    fn replaced(&self) -> &[String] {
        match &self.supersedes {
            Some(Replacements::One(id)) => std::slice::from_ref(id),
            Some(Replacements::Many(ids)) => ids,
            None => &[],
        }
    }
}

// Only the first ID could have shipped before the namespaced ledger.
// Resolve references and entries by ID, so repeated IDs still conflict.
fn ledger_catalog(mut catalog: Vec<Change>) -> Vec<Change> {
    let Some(first) = catalog.first().map(|entry| entry.id.clone()) else {
        return catalog;
    };
    let qualify = |id: &mut String| {
        if *id != first {
            id.insert_str(0, "change:");
        }
    };
    for entry in &mut catalog {
        qualify(&mut entry.id);
        match &mut entry.supersedes {
            Some(Replacements::One(id)) => qualify(id),
            Some(Replacements::Many(ids)) => ids.iter_mut().for_each(qualify),
            None => {}
        }
    }
    catalog
}

fn highlights(entries: &[&Change]) -> Value {
    let hidden: HashSet<_> = entries.iter().flat_map(|entry| entry.replaced()).collect();
    let visible: Vec<_> = entries.iter().filter(|e| !hidden.contains(&e.id)).collect();
    let title = match visible.as_slice() {
        [] => "",
        [one] => &one.title,
        _ => "Highlights",
    };
    let changes: Vec<_> = visible.iter().flat_map(|entry| &entry.changes).collect();
    json!({"title":title,"changes":changes})
}

fn published(row: &Row) -> Value {
    json!({"number":row.get::<_,i64>(0), "commit":row.get::<_,&str>(1),
        "notes":row.get::<_,Value>(2), "firstLive":row.get::<_,i64>(3)})
}

async fn publish(
    db: &mut Client,
    number: i64,
    commit: &str,
    catalog: &[Change],
) -> io::Result<(Value, Vec<Value>)> {
    let tx = db.transaction().await.map_err(io::Error::other)?;
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtext('netrunner-releases'), hashtext(current_schema()))",
        &[],
    )
    .await
    .map_err(io::Error::other)?;
    let prior = tx
        .query(
            "SELECT change_id FROM game_release_changes
        UNION SELECT notes_id FROM game_releases WHERE notes_id IS NOT NULL",
            &[],
        )
        .await
        .map_err(io::Error::other)?;
    let seen: HashSet<&str> = prior.iter().map(|r| r.get(0)).collect();
    let (pending, entries): (Vec<_>, Vec<_>) = catalog
        .iter()
        .filter(|entry| !seen.contains(entry.id.as_str()))
        .map(|entry| (entry.id.as_str(), entry))
        .unzip();
    let notes = highlights(&entries);
    let inserted = tx
        .execute(
            "INSERT INTO game_releases(number,commit_sha,notes,notes_id)
        VALUES ($1,$2,$3,$4) ON CONFLICT (number) DO NOTHING",
            &[&number, &commit, &notes, &pending.first().copied()],
        )
        .await
        .map_err(io::Error::other)?;
    if inserted == 1 && !pending.is_empty() {
        tx.execute(
            "INSERT INTO game_release_changes(change_id,number) SELECT unnest($1::text[]),$2",
            &[&pending, &number],
        )
        .await
        .map_err(io::Error::other)?;
    }
    // If eight consecutive releases were maintenance only, include the
    // most recent older highlights in the last history slot.
    let rows = tx
        .query(
            "WITH recent AS (
        SELECT number,commit_sha,notes,first_live FROM game_releases
        WHERE number<=$1 ORDER BY number DESC LIMIT 8
    ), previous AS (
        SELECT number,commit_sha,notes,first_live FROM game_releases
        WHERE number<(SELECT min(number) FROM recent) AND jsonb_array_length(notes->'changes')>0
        AND NOT EXISTS (SELECT FROM recent WHERE jsonb_array_length(notes->'changes')>0)
        ORDER BY number DESC LIMIT 1
    )
    SELECT number,commit_sha,notes,floor(extract(epoch FROM first_live)*1000)::bigint
    FROM (SELECT * FROM recent WHERE number>(SELECT min(number) FROM recent)
                OR NOT EXISTS (SELECT FROM previous)
          UNION ALL SELECT * FROM previous) AS history ORDER BY number DESC",
            &[&number],
        )
        .await
        .map_err(io::Error::other)?;
    let (current, earlier) = rows
        .split_first()
        .ok_or_else(|| crate::diagnostic::configuration("Missing release"))?;
    if current.get::<_, &str>(1) != commit {
        return Err(crate::diagnostic::configuration(
            "Build number reused for a different commit",
        ));
    }
    tx.commit().await.map_err(io::Error::other)?;
    Ok((published(current), earlier.iter().map(published).collect()))
}

pub(super) fn number() -> io::Result<u64> {
    static NUMBER: std::sync::LazyLock<Option<u64>> = std::sync::LazyLock::new(|| {
        let release = env::var("GAME_RELEASE_NUMBER").unwrap_or_default();
        if release.trim().is_empty() {
            Some(0)
        } else {
            release
                .trim()
                .parse::<u64>()
                .ok()
                .filter(|n| *n <= 9_007_199_254_740_991)
        }
    });
    NUMBER.ok_or_else(|| crate::diagnostic::configuration("Invalid GAME_RELEASE_NUMBER"))
}

pub(super) async fn greeting(db: Option<&mut Client>) -> io::Result<Value> {
    let manifest: Value = serde_json::from_slice(&fs::read("public/manifest.json")?)?;
    let version = manifest["version"]
        .as_str()
        .ok_or_else(|| crate::diagnostic::configuration("Missing browser version"))?;
    let release = number()?;
    let commit = env::var("GAME_COMMIT_SHA").unwrap_or_default();
    if !commit.is_empty()
        && (commit.len() != 40
            || !commit
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
    {
        return Err(crate::diagnostic::configuration("Invalid GAME_COMMIT_SHA"));
    }
    let version = if commit.is_empty() {
        version.to_owned()
    } else {
        let schema = manifest["replaySchema"]
            .as_u64()
            .ok_or_else(|| crate::diagnostic::configuration("Missing replay schema"))?;
        format!("last-address/{schema}-{commit}")
    };
    let catalog = ledger_catalog(serde_json::from_slice(&fs::read(
        "server/releaseNotes.json",
    )?)?);
    let last = catalog
        .last()
        .ok_or_else(|| crate::diagnostic::configuration("Missing release notes"))?;
    let started = now();
    let (live, earlier) = if release > 0
        && let Some(client) = db
    {
        publish(client, release as i64, &commit, &catalog).await?
    } else {
        (
            json!({"number":release,"commit":commit,"notes":highlights(&[last])}),
            Vec::new(),
        )
    };
    Ok(json!({
        "hello": version, "heistEdition":trace7_heist::EDITION, "role":"player", "livePointers":true,
        "release": {"live":live,"earlier":earlier,"started":started,"browser":manifest["browser"],
            "notes":manifest["notes"],"opening":manifest["opening"]}
    }))
}

#[cfg(all(test, unix))]
mod initialize;

#[cfg(test)]
#[tokio::test]
#[ignore = "isolated local PostgreSQL"]
async fn releases_claim_superseded_entries_once_and_retain_previous_highlights() {
    super::testdb::isolated(|mut db| async move {
        let entries: Vec<Change> = serde_json::from_value(json!([
            {"id":"one","title":"Old","changes":["withdrawn"]},
            {"id":"two","title":"Updated","changes":["new"],"supersedes":"one"},
            {"id":"three","title":"Other","changes":["third"]}
        ]))
        .unwrap();
        let (first, history) = publish(&mut db, 1, "first", &entries[..2]).await.unwrap();
        assert!(history.is_empty());
        assert_eq!(first["notes"], json!({"title":"Updated","changes":["new"]}));
        assert_eq!(
            first,
            publish(&mut db, 1, "first", &entries).await.unwrap().0
        );
        assert!(publish(&mut db, 1, "other", &entries).await.is_err());
        let (second, _) = publish(&mut db, 2, "second", &entries).await.unwrap();
        assert_eq!(second["notes"]["changes"], json!(["third"]));
        for n in 3..10 {
            publish(&mut db, n, "maintenance", &entries).await.unwrap();
        }
        let (live, earlier) = publish(&mut db, 10, "maintenance", &entries).await.unwrap();
        assert_eq!(live["notes"]["changes"], json!([]));
        assert_eq!(earlier.len(), 7);
        assert_eq!(earlier[6], second);
    })
    .await;
}
