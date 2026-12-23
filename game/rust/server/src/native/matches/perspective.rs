//! A recorded pair has stable, location-based slots. The caller authorizes
//! the requested perspective before reading either private annotation.
use super::{ManualMatch, SIDES};
use serde_json::{Map, Value, json};
use trace7_live::manual::card;

const INVALID: &str = "Invalid recorded board";

/// Called only after full-view authorization. Neither seat annotation
/// contains deck order, so take the sequence from this exact checkpoint.
pub(super) fn reveal_decks(game: &ManualMatch, view: &mut Value) {
    for side in SIDES {
        view[side.name()]["deckOrder"] = game
            .trusted_game()
            .player(side)
            .deck
            .iter()
            .map(|p| Value::from(card(p.id).id.as_str()))
            .collect();
    }
}

/// Printing pins were checked against the player's deck when they readied.
/// Only a physical disclosure or authorized decklist can expose one. A
/// title in a prompt, in chat or in a named-card choice is insufficient.
pub(super) fn printings(seats: &Value, snapshot: &Value) -> Value {
    fn face(card: &Value, add: &mut impl FnMut(&str)) {
        for key in ["id", "seenId"] {
            if let Some(id) = card[key].as_str() {
                add(id);
            }
        }
        pile(&card["hosted"], add);
    }
    fn pile(cards: &Value, add: &mut impl FnMut(&str)) {
        if let Some(cards) = cards.as_array() {
            for card in cards {
                face(card, add);
            }
        }
    }
    let catalogs = SIDES.map(|side| seats[side.name()]["printings"].as_object());
    let mut result = Map::new();
    if catalogs.iter().flatten().any(|pins| !pins.is_empty()) {
        let mut add = |id: &str| {
            if let Some(code) = catalogs.iter().flatten().find_map(|pins| pins.get(id)) {
                result.insert(id.to_owned(), code.clone());
            }
        };
        let view = &snapshot["view"];
        for side in SIDES {
            let player = &view[side.name()];
            face(&player["identity"], &mut add);
            for key in ["hand", "discard", "scored", "other"] {
                pile(&player[key], &mut add);
            }
            if let Some(deck) = player["deckOrder"].as_array() {
                deck.iter().filter_map(Value::as_str).for_each(&mut add);
            }
        }
        pile(&view["rig"], &mut add);
        pile(&view["archivesRevealed"], &mut add);
        if let Some(sites) = view["servers"].as_array() {
            for site in sites {
                pile(&site["ice"], &mut add);
                pile(&site["root"], &mut add);
            }
        }
        for key in ["focus", "accessing", "priorAccess", "runSource"] {
            face(&view[key], &mut add);
        }
        face(&view["run"]["temporaryIce"], &mut add);
        for key in ["decklist", "opponentDecklist"] {
            if let Some(list) = snapshot[key].as_object() {
                for id in list.keys() {
                    add(id);
                }
            }
        }
    }
    Value::Object(result)
}

// Keep only facts independently visible at the same location in both views.
// Equal-sized piles retain every slot, including cards with just a uid.
fn common(a: &Value, b: &Value) -> Result<Option<Value>, String> {
    Ok(match (a, b) {
        (Value::Object(left), Value::Object(right)) => {
            if left.get("uid") != right.get("uid") {
                return Err(INVALID.into());
            }
            let mut fields = Map::new();
            for (key, x) in left {
                if matches!(
                    key.as_str(),
                    "seenId" | "selected" | "overadvanceBenefit" | "identityAbility" | "hand"
                ) {
                    continue;
                }
                if let Some(y) = right.get(key)
                    && let Some(value) = common(x, y)?
                {
                    fields.insert(key.clone(), value);
                }
            }
            Some(Value::Object(fields))
        }
        (Value::Array(left), Value::Array(right)) => {
            if left.len() != right.len() {
                return Err(INVALID.into());
            }
            let mut cards = Vec::with_capacity(left.len());
            for (x, y) in left.iter().zip(right) {
                cards.push(common(x, y)?.ok_or(INVALID)?);
            }
            Some(Value::Array(cards))
        }
        _ => (a == b).then(|| a.clone()),
    })
}

// Both seats receive one line per recorded event. Only the acting
// seat has the full label for a private choice, regardless of who acts next.
fn captions(views: &[Value; 2], full: bool) -> Result<Value, String> {
    let [a, b] = views.each_ref().map(|v| v["log"].as_array());
    let (Some(a), Some(b)) = (a, b) else {
        return Err(INVALID.into());
    };
    if a.len() != b.len() {
        return Err(INVALID.into());
    }
    let mut log = Vec::with_capacity(a.len());
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (x.as_str().ok_or(INVALID)?, y.as_str().ok_or(INVALID)?);
        log.push(Value::from(if x == y {
            x
        } else if !full {
            "Decision"
        } else if matches!(x, "Opponent decision" | "Runner decision") {
            y
        } else {
            x
        }));
    }
    Ok(Value::Array(log))
}

mod transcript;

pub(super) fn project(views: &[Value; 2], perspective: &str) -> Result<Value, String> {
    let [corp, runner] = views;
    if corp["side"] != "corp" || runner["side"] != "runner" {
        return Err(INVALID.into());
    }
    for view in views {
        for side in ["corp", "runner"] {
            if !view[side]["deckOrder"].is_null() || view[side]["deck"].is_array() {
                return Err(INVALID.into());
            }
        }
    }
    let full = match perspective {
        "corp" | "runner" => {
            let mut seat = if perspective == "corp" { corp } else { runner }.clone();
            seat["actions"] = json!([]);
            // Following a seat, even with both players' permission, does
            // not grant access to its uncommitted or interrupted answer.
            seat.as_object_mut().ok_or(INVALID)?.remove("earlyChoice");
            return Ok(seat);
        }
        "public" => false,
        "omni" => true,
        _ => return Err("Unknown replay perspective".into()),
    };
    let mut out = json!({"actions":[],"log":captions(views, full)?});
    transcript::project(&mut out, views, full);
    // The rules engine omits a private declaration from the other
    // player's annotation. Never infer publicity from the source card.
    let annotations = |seat: usize| -> Result<&[Value], String> {
        match views[seat].get("choices") {
            None => Ok(&[]),
            Some(rows) => rows
                .as_array()
                .map(Vec::as_slice)
                .ok_or_else(|| INVALID.into()),
        }
    };
    let (first, second) = (annotations(0)?, annotations(1)?);
    let choices: Vec<_> = if full {
        first
            .iter()
            .chain(second.iter().filter(|p| !first.contains(p)))
            .collect()
    } else {
        first.iter().filter(|p| second.contains(p)).collect()
    };
    if !choices.is_empty() {
        out["choices"] = json!(choices);
    }
    // The Corp annotation of a raid contains only public progress. Use
    // the Runner's learned reports exclusively for authorized full views.
    let raid = if full { runner } else { corp };
    if let Some(heist) = raid.get("heist") {
        out["heist"] = heist.clone();
    }
    for key in [
        "turn",
        "active",
        "decision",
        "phase",
        "winner",
        "winCondition",
        "mission",
        "logCount",
        "run",
        "archivesRevealed",
    ] {
        if corp.get(key) != runner.get(key) {
            // An early question belongs to its controller. The public
            // board remains in the underlying paid window.
            let (actor, waiting) = if corp["decision"] == "corp" {
                (corp, runner)
            } else {
                (runner, corp)
            };
            if key == "phase"
                && actor["phase"] == "choice"
                && actor["earlyChoice"]["state"] == "open"
                && ((waiting["phase"] == "approach-server"
                    && actor["run"]["phase"] == "approach-server")
                    || (actor["side"] == "corp"
                        && actor["active"] == "corp"
                        && waiting["phase"] == "start-window"
                        && actor["window"] == "start-window"
                        && waiting["window"] == "start-window"
                        && actor["run"].is_null()))
            {
                out[key] = waiting[key].clone();
                continue;
            }
            return Err(INVALID.into());
        }
        if let Some(value) = corp.get(key) {
            out[key] = value.clone();
        }
    }
    // Do not pass through arbitrary private counter changes. Recreate only
    // the public flips independently recorded for both seats.
    if out["archivesRevealed"].is_array() && views.iter().all(super::receipts::archives::occurred) {
        super::receipts::archives::append(&mut out);
    }
    if full {
        // Each owner has all faces for their piles and installations.
        // Only the current decision owner can see a temporary access.
        let acting = match corp["decision"].as_str() {
            Some("corp") => corp,
            Some("runner") => runner,
            _ => return Err(INVALID.into()),
        };
        out["side"] = acting["side"].clone();
        out["corp"] = corp["corp"].clone();
        out["runner"] = runner["runner"].clone();
        out["servers"] = corp["servers"].clone();
        out["rig"] = runner["rig"].clone();
        for key in ["focus", "accessing"] {
            if let Some(value) = acting.get(key) {
                out[key] = value.clone();
            }
        }
    } else {
        // Public boards use Runner orientation. During a breach both seats
        // can see an accessed HQ card, but spectators cannot track it.
        out["side"] = "runner".into();
        for key in ["corp", "runner", "servers", "rig"] {
            out[key] = common(&corp[key], &runner[key])?.ok_or(INVALID)?;
        }
        for side in ["corp", "runner"] {
            let count = corp[side]["hand"].as_array().ok_or(INVALID)?.len();
            if runner[side]["hand"].as_array().map(Vec::len) != Some(count) {
                return Err(INVALID.into());
            }
            out[side]["hand"] = (0..count)
                .map(|i| json!({"uid":format!("hidden-{side}-{i}")}))
                .collect();
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_server_never_appears_on_public_or_opponent_boards() {
        let mut seats = recording();
        seats[0]["choices"] = json!([{"server":"archives"},{"card":"ice"}]);
        seats[1]["choices"] = json!([{"card":"ice"}]);
        for view in ["corp", "omni"] {
            assert_eq!(
                project(&seats, view).unwrap()["choices"],
                seats[0]["choices"]
            );
        }
        for view in ["public", "runner"] {
            assert_eq!(
                project(&seats, view).unwrap()["choices"],
                seats[1]["choices"]
            );
        }
    }

    #[test]
    fn public_heist_history_preserves_progress_but_never_adds_runner_reports() {
        let mut seats = recording();
        seats[0]["heist"] = json!({"job":"lab","progress":1,"scouted":["rd"],"intel":[]});
        seats[1]["heist"] = seats[0]["heist"].clone();
        seats[1]["heist"]["scouts"] = json!({"rd":"palisade"});
        seats[1]["heist"]["ice"] = "barrier".into();
        seats[1]["heist"]["intel"] = json!(["palisade"]);
        for (index, perspective) in [(0, "corp"), (0, "public"), (1, "runner"), (1, "omni")] {
            assert_eq!(
                project(&seats, perspective).unwrap()["heist"],
                seats[index]["heist"]
            );
        }
    }

    fn recording() -> [Value; 2] {
        let corp = json!({
            "side":"corp", "decision":"runner", "turn":2, "phase":"access",
            "corp":{"hand":[{"uid":"corp.hand.0","id":"secret-hq"}],"deck":5},
            "runner":{"hand":[{"uid":"runner.hand.0"}],"deck":9},
            "rig":[{"uid":"rig.0","id":"host","hosted":[{"uid":"rig.0.hosted.0"}]}],
            "servers":[{"id":"remote1","root":[{"uid":"remote1.root.0","id":"secret-root",
                "facedown":true,"advancement":5,"counters":{"advancement":2}}]}],
            "actions":[], "log":["Opponent decision"]
        });
        let mut runner = corp.clone();
        runner["side"] = "runner".into();
        runner["servers"][0]["root"][0] =
            json!({"uid":"remote1.root.0","seenId":"secret-root","counters":{"advancement":2}});
        runner["runner"]["hand"][0]["id"] = "secret-grip".into();
        runner["rig"][0]["hosted"][0]["id"] = "secret-hosted".into();
        runner["focus"] = json!({"id":"secret-hq"});
        runner["accessing"] = json!({"id":"secret-hq","from":"hq"});
        runner["log"] = json!(["secret bid"]);
        [corp, runner]
    }

    #[test]
    fn public_replay_hides_shared_hq_access_and_all_private_faces() {
        let views = recording();
        let public = project(&views, "public").unwrap();
        assert!(!public.to_string().contains("secret"));
        assert!(public.get("focus").is_none() && public.get("accessing").is_none());
        assert_eq!(public["corp"]["hand"], json!([{"uid":"hidden-corp-0"}]));
        assert_eq!(
            public["servers"][0]["root"][0],
            json!({"uid":"remote1.root.0","counters":{"advancement":2}})
        );
        assert_eq!(
            public["rig"][0]["hosted"][0],
            json!({"uid":"rig.0.hosted.0"})
        );
        assert_eq!(public["log"], json!(["Decision"]));
        let omni = project(&views, "omni").unwrap();
        assert_eq!(omni["side"], "runner");
        assert_eq!(omni["corp"], views[0]["corp"]);
        for key in ["focus", "accessing", "log", "rig", "runner"] {
            assert_eq!(omni[key], views[1][key]);
        }
        assert_eq!(omni["servers"], views[0]["servers"]);
        for (i, name) in ["corp", "runner"].into_iter().enumerate() {
            assert_eq!(project(&views, name).unwrap(), views[i]);
        }
    }

    #[test]
    fn early_private_answers_keep_public_priority_and_hide_the_offer() {
        let mut views = recording();
        for v in &mut views {
            v["run"] = json!({"phase":"approach-server"});
        }
        views[0]["phase"] = "approach-server".into();
        views[1]["phase"] = "choice".into();
        assert!(project(&views, "public").is_err());
        views[1]["earlyChoice"] = json!({"state":"open","id":"secret"});
        let v = project(&views, "public").unwrap();
        assert_eq!(v["phase"], "approach-server");
        assert!(v.get("earlyChoice").is_none());
        assert!(v.get("focus").is_none());
    }

    #[test]
    fn rejects_unknown_or_misaligned_perspectives_and_private_decks() {
        let mut views = recording();
        assert!(project(&views, "unknown").is_err());
        views.swap(0, 1);
        assert!(project(&views, "runner").is_err());
        views.swap(0, 1);
        views[0]["rig"][0]["uid"] = "rig.1".into();
        assert!(project(&views, "public").is_err());
        views[0]["corp"]["deckOrder"] = json!(["private"]);
        assert!(project(&views, "omni").is_err());
    }

    #[test]
    fn a_private_printing_cannot_identify_a_hidden_copy() {
        let seats = json!({"corp":{"printings":{"secret-hq":"x","secret-root":"y"}},
            "runner":{"printings":{"secret-hosted":"z","host":"a"}}});
        let views = recording();
        let mut out = json!({"view":project(&views,"public").unwrap()});
        out["view"]["actions"] = json!([{"id":"secret-hq"}]);
        assert_eq!(printings(&seats, &out), json!({"host":"a"}));
        out["view"] = project(&views, "omni").unwrap();
        assert_eq!(
            printings(&seats, &out),
            json!({"secret-hq":"x","secret-root":"y","secret-hosted":"z","host":"a"})
        );
    }
}
