//! Check an anonymous database export locally, without operator credentials
//! or a writable database. Never echo submitted content or parser messages.
use super::{drafts, matches};
use serde::Deserialize;
use serde_json::Value;
use std::io::{BufRead, Read};
use trace7_live::manual::ManualMatch;

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Source {
    Draft,
    Published,
    Snapshot,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    source: Source,
    definition: Value,
}

#[derive(Default)]
struct Counts {
    complete: usize,
    lines: usize,
    unfinished: usize,
    failed: usize,
}

impl Counts {
    fn summary(&self, source: &str) {
        println!(
            "{source}: {} verified ({} lines), {} unfinished, {} failed.",
            self.complete, self.lines, self.unfinished, self.failed
        );
    }
}

fn verify(mut entry: Entry) -> Result<Option<usize>, &'static str> {
    let p = &mut entry.definition;
    let draft = entry.source == Source::Draft;
    if draft {
        drafts::migrate(p);
    }
    let lines = || super::super::lines(p);
    // A fresh attempt opens at the current pool. Verification separately
    // rehearses the author's solution under its original catalog pin.
    if drafts::check_publication(p).is_ok() {
        ManualMatch::from_puzzle(p).map_err(|_| "opening")?;
        return Ok(Some(lines().count()));
    }
    drafts::check_format(p).map_err(|_| "setup or script format")?;
    if !draft {
        return Err("publication or replay");
    }
    // The editor permits a valid prefix, including an empty line. A stale
    // decision must not be mistaken for an unfinished but playable draft.
    for (index, _) in lines().enumerate() {
        let (result, _) = matches::diagnostic_options(p, index).map_err(|_| "editor")?;
        if !result["error"].is_null()
            || result["validCount"] != result["moves"].as_array().map_or(0, Vec::len)
        {
            return Err("draft replay");
        }
    }
    Ok(None)
}

pub(super) fn audit(mut input: impl BufRead) -> Result<(), String> {
    let mut counts = [Counts::default(), Counts::default(), Counts::default()];
    let mut line = String::new();
    let mut rows = 0;
    const MAX: u64 = 4 * 1024 * 1024;
    loop {
        line.clear();
        let n = input
            .by_ref()
            .take(MAX + 1)
            .read_line(&mut line)
            .map_err(|_| "Could not read community puzzles")?;
        if n == 0 {
            break;
        }
        rows += 1;
        if n as u64 > MAX {
            return Err(format!("Community puzzle row {rows} is too large."));
        }
        let entry: Entry = serde_json::from_str(&line)
            .map_err(|_| format!("Malformed community puzzle row {rows}."))?;
        let count = &mut counts[entry.source as usize];
        match verify(entry) {
            Ok(Some(lines)) => {
                count.complete += 1;
                count.lines += lines;
            }
            Ok(None) => count.unfinished += 1,
            Err(reason) => {
                count.failed += 1;
                eprintln!("Community puzzle row {rows} failed ({reason}).");
            }
        }
    }
    if rows == 0 {
        return Err("No community puzzle rows supplied.".into());
    }
    for (label, count) in ["draft", "published", "snapshot"].into_iter().zip(&counts) {
        count.summary(label);
    }
    if counts.iter().any(|c| c.failed != 0) {
        Err("Some community puzzles need attention.".into())
    } else {
        Ok(())
    }
}

#[test]
fn only_an_unpublished_prefix_can_end_before_the_goal() {
    let mut p = super::shipped()
        .unwrap()
        .into_iter()
        .find(|p| p["id"] == "cover-charge")
        .unwrap();
    p["hints"] = serde_json::json!(["", ""]);
    p["insight"] = "".into();
    let check = |source, definition: &Value| {
        verify(Entry {
            source,
            definition: definition.clone(),
        })
    };
    for source in [Source::Draft, Source::Published, Source::Snapshot] {
        assert_eq!(check(source, &p), Ok(Some(1)));
    }
    p["moves"].as_array_mut().unwrap().truncate(1);
    assert_eq!(check(Source::Draft, &p), Ok(None));
    assert!(check(Source::Published, &p).is_err());
    assert!(check(Source::Snapshot, &p).is_err());
    p["moves"][0]["credits"] = 99.into();
    assert!(check(Source::Draft, &p).is_err());
}
