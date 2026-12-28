//! Offline authoring commands. Only a complete position and every verified
//! line can be published. Rechecking an ID never mutates its original deal.
mod community;
mod fields;
use super::{drafts, setup};
use crate::native::matches;
use serde_json::{Value, json};
use std::{collections::BTreeSet, env, fs, process::ExitCode};
use tokio_postgres::Client;

fn diagnostic(p: &Value) -> String {
    for (line, _) in super::lines(p).enumerate() {
        if let Ok((v, options)) = matches::diagnostic_options(p, line)
            && v["verified"] != true
        {
            let mut message = format!(
                "Incomplete solution, line {}, after {} decisions.",
                line + 1,
                v["validCount"]
            );
            for movement in options {
                message.push('\n');
                message.push_str(&movement.to_string());
            }
            return message;
        }
    }
    "Incomplete solution. Check the position and the opponent's replies.".into()
}

pub(super) fn check(input: &Value, ignored: &mut BTreeSet<String>) -> Result<Value, String> {
    if !input.is_object() {
        return Err("Expected a single puzzle object".into());
    }
    let mut p = input.clone();
    fields::filter(&mut p, ignored);
    let id = p["id"].as_str().ok_or("Invalid puzzle ID")?;
    if super::community(&p["id"]).is_some() {
        return Err("IDs of the form user-<UUID> are reserved for community puzzles.".into());
    }
    let err = |key: &str| format!("{id} · Invalid {key}");
    if !setup::description(&p)
        || !p["hints"].as_array().is_some_and(|a| {
            a.iter()
                .chain([&p["insight"], &p["title"]])
                .all(|s| s.as_str().is_some_and(|s| !s.trim().is_empty()))
        })
    {
        return Err(err("title, description or hints"));
    }
    setup::catalog_fields(&p).map_err(err)?;
    for (line, script) in super::lines(&p).enumerate() {
        for (n, movement) in script["moves"]
            .as_array()
            .ok_or_else(|| err("moves"))?
            .iter()
            .enumerate()
        {
            if !matches::valid_solver_move(&p["side"], movement) {
                let prefix = if line == 0 {
                    String::new()
                } else {
                    format!("alternatives[{}].", line - 1)
                };
                return Err(err(&format!("{prefix}moves[{n}]")));
            }
        }
    }
    drafts::check_format(&p).map_err(|e| format!("{id} · {e}"))?;
    if setup::check_details(&p).is_err() {
        return Err(err("intel"));
    }
    matches::check_scripts(&p, true).map_err(|_| format!("{id} · {}", diagnostic(&p)))?;
    Ok(p)
}

pub(super) async fn get(db: &Client, id: &str) -> Result<Option<Value>, String> {
    let Some(row) = db
        .query_opt("SELECT definition FROM puzzle_catalog WHERE id=$1", &[&id])
        .await
        .map_err(|_| "Could not read the puzzle catalog")?
    else {
        return Ok(None);
    };
    let p: Value = row
        .try_get(0)
        .map_err(|_| "Could not decode the puzzle definition")?;
    Ok(Some(p))
}

pub(super) async fn import(
    db: &Client,
    input: &Value,
    ignored: &mut BTreeSet<String>,
) -> Result<bool, String> {
    let p = check(input, ignored)?;
    let id = p["id"].as_str().ok_or("Invalid puzzle ID")?;
    let added = db
        .execute(
            "INSERT INTO puzzle_catalog(id,definition) VALUES($1,$2) ON CONFLICT(id) DO NOTHING",
            &[&id, &p],
        )
        .await
        .map_err(|_| "Could not update the puzzle catalog")?;
    if added == 1 {
        return Ok(true);
    }
    // Only the exact first-party editions recognized for demonstration
    // playback are interchangeable. Export the stored original unchanged.
    if get(db, id).await?.as_ref().map(matches::printed_puzzle) != Some(matches::printed_puzzle(&p))
    {
        return Err(format!(
            "Already published a different puzzle as {id}. Use a new ID."
        ));
    }
    Ok(false)
}

fn shipped() -> Result<Vec<Value>, String> {
    let mut all = Vec::new();
    for book in [
        include_str!("../../../../../puzzles/catalog.json"),
        include_str!("../../../../../puzzles/expansion.json"),
    ] {
        all.extend(serde_json::from_str::<Vec<Value>>(book).map_err(|e| e.to_string())?);
    }
    Ok(all)
}

fn check_all(ignored: &mut BTreeSet<String>) -> Result<usize, String> {
    let mut ids = BTreeSet::new();
    for puzzle in shipped()? {
        let p = check(&puzzle, ignored)?;
        let id = p["id"].as_str().ok_or("Invalid puzzle ID")?;
        if !ids.insert(id.to_owned()) {
            return Err(format!("Duplicate puzzle ID {id}"));
        }
    }
    if ids.is_empty() {
        return Err("Empty puzzle catalog".into());
    }
    Ok(ids.len())
}

fn read(path: &str) -> Result<Value, String> {
    let f = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_slice(&f).map_err(|e| format!("{path}: {e}"))
}

async fn database() -> Result<Client, String> {
    if env::var_os("DATABASE_URL").is_none_or(|url| url.is_empty()) {
        return Err("Set DATABASE_URL or run through ./postgres run".into());
    }
    trace7_database::native::connect().await
}

// The offline author command intentionally displays the author's validation
// errors and solution options. They must never become service diagnostics.
pub(crate) async fn puzzle_cli() -> Option<ExitCode> {
    let mut args = env::args().skip(1);
    if args.next().as_deref() != Some("puzzle") {
        return None;
    }
    Some(match execute(args).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Puzzle command failed: {error:?}");
            ExitCode::FAILURE
        }
    })
}

async fn execute(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let mut ignored = BTreeSet::new();
    match (args.next().as_deref(), args.next().as_deref(), args.next()) {
        (Some("check-community"), None, None) => return community::audit(std::io::stdin().lock()),
        (Some("check"), None, None) => println!("Verified {} puzzles.", check_all(&mut ignored)?),
        (Some("check"), Some(path), None) => {
            let p = check(&read(path)?, &mut ignored)?;
            println!("Verified {}.", p["id"].as_str().unwrap());
        }
        (Some("export"), Some(id), None) if !id.is_empty() => {
            let p = get(&database().await?, id)
                .await?
                .ok_or_else(|| format!("Unknown puzzle {id}"))?;
            println!(
                "{}",
                serde_json::to_string_pretty(&p).map_err(|e| e.to_string())?
            );
        }
        (Some("import"), Some(path), None) if !path.is_empty() => {
            let added = import(&database().await?, &read(path)?, &mut ignored).await?;
            println!(
                "{}",
                if added {
                    "Published puzzle."
                } else {
                    "Puzzle already published."
                }
            );
        }
        _ => {
            return Err(
                "Usage: trace7-server puzzle check [file.json] | check-community | export id | import file.json"
                    .into(),
            );
        }
    }
    if !ignored.is_empty() {
        eprintln!("Ignored unknown puzzle fields {}", json!(ignored));
    }
    Ok(())
}

#[test]
fn successful_replay_does_not_rewrite_an_unversioned_recording() {
    let mut p = shipped()
        .unwrap()
        .into_iter()
        .find(|p| p["id"] == "pocket-change")
        .unwrap();
    p["id"] = "legacy-copy".into();
    p["solutionVersion"] = drafts::TIMING.into();
    let mut ignored = BTreeSet::new();
    assert_eq!(check(&p, &mut ignored).unwrap(), p);
    p.as_object_mut().unwrap().remove("solutionVersion");
    let mut reopened = check(&p, &mut ignored).unwrap();
    assert_eq!(reopened, p);
    drafts::migrate(&mut reopened);
    assert_eq!(reopened, p);
}

#[test]
fn every_bundled_solution_passes_the_same_validation_and_replay_as_an_import() {
    let mut ignored = BTreeSet::new();
    assert_eq!(check_all(&mut ignored).unwrap(), shipped().unwrap().len());
    assert!(ignored.is_empty(), "{ignored:?}");
}
