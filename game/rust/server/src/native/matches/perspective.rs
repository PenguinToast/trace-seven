//! A recorded pair has stable, location-based slots. The caller authorizes
//! the requested perspective before reading either private annotation.
use super::{ManualMatch, SIDES};
use serde::{Deserialize, Serialize};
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
pub(super) fn printings(pins: [Option<&Value>; 2], snapshot: &Value) -> Value {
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
    let catalogs = pins.map(|pins| pins.and_then(Value::as_object));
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

// Access identifies a print, never a physical copy or its slot in HQ.
// A private R&D access is present only on the Runner's annotation.
#[derive(Deserialize, Serialize)]
struct Access<'a> {
    id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    from: Option<&'a str>,
    index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    total: Option<usize>,
}

#[derive(Deserialize, Serialize, PartialEq)]
struct GripCard<'a> {
    uid: &'a str,
    id: &'a str,
}

fn public_hand(side: &str, views: &[Value; 2]) -> Result<Value, String> {
    let [corp, runner] = views.each_ref().map(|v| v[side]["hand"].as_array());
    let (corp, runner) = (corp.ok_or(INVALID)?, runner.ok_or(INVALID)?);
    if corp.len() != runner.len() {
        return Err(INVALID.into());
    }
    // Board::hand_visible grants the Corp the entire grip for openGrip.
    // Even if every card in HQ has been accessed, that grant is Runner-only.
    if side == "runner" && corp.first().is_some_and(|face| face["id"].is_string()) {
        let grip: Option<Vec<_>> = corp
            .iter()
            .zip(runner)
            .map(|(seen, owned)| {
                let card = GripCard::deserialize(seen).ok()?;
                (card == GripCard::deserialize(owned).ok()?).then_some(card)
            })
            .collect();
        if let Some(cards) = grip {
            return Ok(json!(cards));
        }
    }
    Ok((0..corp.len())
        .map(|i| json!({"uid":format!("hidden-{side}-{i}")}))
        .collect())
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
            // Only the viewer missing the face receives its owner's side.
            // Preserve that marker on an otherwise anonymous attachment.
            if fields.contains_key("uid")
                && fields.contains_key("hostedState")
                && !fields.contains_key("id")
            {
                let hidden = if left.contains_key("id") { right } else { left };
                if let Some(side @ ("corp" | "runner")) =
                    hidden.get("hostedSide").and_then(Value::as_str)
                {
                    fields.insert("hostedSide".into(), side.into());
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

mod transcript;

pub(super) fn project(views: &[Value; 2], perspective: &str) -> Result<Value, String> {
    recorded(views, &Default::default(), perspective)
}

pub(super) fn recorded(
    views: &[Value; 2],
    masked: &[Vec<usize>; 2],
    perspective: &str,
) -> Result<Value, String> {
    with_history(views, views, masked, perspective)
}

pub(super) fn with_history(
    views: &[Value; 2],
    history: &[Value; 2],
    masked: &[Vec<usize>; 2],
    perspective: &str,
) -> Result<Value, String> {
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
            let fields = seat.as_object_mut().ok_or(INVALID)?;
            fields.remove("earlyChoice");
            fields.remove("movementChoice");
            return Ok(seat);
        }
        "public" => false,
        "omni" => true,
        _ => return Err("Unknown replay perspective".into()),
    };
    let mut out = json!({"actions":[]});
    transcript::captions(&mut out, history, full, masked)?;
    transcript::project(&mut out, history, full);
    if history[0]["logCount"] != history[1]["logCount"] {
        return Err(INVALID.into());
    }
    if let Some(n) = history[0].get("logCount") {
        out["logCount"] = n.clone();
    }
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
    // Both recorded seats use Game::public_piece, never private HQ or
    // grip visibility, to expose a run's originating card.
    if let Some(value) = runner.get("runSource")
        && corp.get("runSource") == Some(value)
        && let Ok(source) = GripCard::deserialize(value)
    {
        out["runSource"] = json!(source);
    }
    // Access may outlive Runner priority, e.g. a Corp reaction on R&D.
    if let Some(value) = runner.get("accessing")
        && (full || corp.get("accessing") == Some(value))
        && let Ok(access) = Access::deserialize(value)
    {
        out["accessing"] = json!(access);
    }
    if full {
        // Each owner has all faces for their piles and installations.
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
        if let Some(focus) = acting.get("focus") {
            out["focus"] = focus.clone();
        }
        if let Some(prior) = acting.get("priorAccess") {
            out["priorAccess"] = prior.clone();
        }
    } else {
        // Public boards use Runner orientation. During a breach both seats
        // can see an accessed HQ card, but spectators cannot track it.
        out["side"] = "runner".into();
        for key in ["corp", "runner", "servers", "rig"] {
            out[key] = common(&corp[key], &runner[key])?.ok_or(INVALID)?;
        }
        for side in ["corp", "runner"] {
            out[side]["hand"] = public_hand(side, views)?;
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
        runner["accessing"] = json!({"id":"secret-hq","from":"hq","index":1});
        runner["log"] = json!(["secret bid"]);
        [corp, runner]
    }

    #[test]
    fn public_replay_hides_unconfirmed_access_and_all_private_faces() {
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
        let omni = recorded(&views, &[vec![0], vec![]], "omni").unwrap();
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
    fn a_public_hq_access_names_the_card_without_identifying_its_hand_slot() {
        // As in tests/engine/observables.test.ts, even an entirely breached HQ
        // has anonymous spectator slots during and after the access.
        let mut views = recording();
        views[0]["corp"]["hand"][0]["id"] = "hedge_fund".into();
        views[1]["corp"]["hand"] = views[0]["corp"]["hand"].clone();
        for v in &mut views {
            v["accessing"] = json!({"id":"hedge_fund","from":"hq","index":1,"total":1,
                "uid":"corp.hand.0"});
        }
        let view = project(&views, "public").unwrap();
        assert_eq!(
            view["accessing"],
            json!({"id":"hedge_fund","from":"hq","index":1,"total":1})
        );
        assert_eq!(view["corp"]["hand"], json!([{"uid":"hidden-corp-0"}]));
        assert!(!view.to_string().contains("corp.hand.0"));
        for v in &mut views {
            v.as_object_mut().unwrap().remove("accessing");
        }
        let closed = project(&views, "public").unwrap();
        assert!(closed.get("accessing").is_none());
        assert_eq!(closed["corp"]["hand"], view["corp"]["hand"]);
    }

    #[test]
    fn private_rd_access_stays_with_the_runner_across_a_corp_decision() {
        let mut views = recording();
        for v in &mut views {
            v["decision"] = "corp".into();
        }
        views[1]["accessing"] = json!({"id":"project_beale","from":"rd","index":1});
        for mode in ["public", "corp"] {
            assert!(project(&views, mode).unwrap().get("accessing").is_none());
        }
        for mode in ["runner", "omni"] {
            assert_eq!(
                project(&views, mode).unwrap()["accessing"],
                views[1]["accessing"]
            );
        }
    }

    #[test]
    fn only_an_entire_open_grip_can_be_followed_by_spectators() {
        let mut views = recording();
        let grip = json!([{"uid":"g1","id":"sure_gamble"},{"uid":"g2","id":"unity"}]);
        for v in &mut views {
            v["runner"]["hand"] = grip.clone();
        }
        assert_eq!(project(&views, "public").unwrap()["runner"]["hand"], grip);
        for masked in [json!({"uid":"hidden-1"}), json!({"uid":"g1","id":"unity"})] {
            views[0]["runner"]["hand"][1] = masked;
            assert_eq!(
                project(&views, "public").unwrap()["runner"]["hand"],
                json!([{"uid":"hidden-runner-0"},{"uid":"hidden-runner-1"}])
            );
        }
    }

    #[test]
    fn a_hidden_attachment_keeps_its_side_but_never_its_face() {
        let mut views = recording();
        for seat in &mut views {
            seat["rig"][0]["hosted"][0]["hostedState"] = "held".into();
            seat["servers"][0]["root"][0]["hosted"] =
                json!([{"uid":"child","hostedState":"installed"}]);
        }
        views[0]["rig"][0]["hosted"][0]["hostedSide"] = "runner".into();
        views[0]["servers"][0]["root"][0]["hosted"][0]["id"] = "offworld_office".into();
        views[1]["servers"][0]["root"][0]["hosted"][0]["hostedSide"] = "corp".into();
        let public = project(&views, "public").unwrap();
        assert_eq!(
            public["rig"][0]["hosted"][0],
            json!({"uid":"rig.0.hosted.0","hostedState":"held","hostedSide":"runner"})
        );
        assert_eq!(
            public["servers"][0]["root"][0]["hosted"][0],
            json!({"uid":"child","hostedState":"installed","hostedSide":"corp"})
        );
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
    fn the_previous_access_is_private_to_runner_and_omniscient_views() {
        let mut views = recording();
        views[1]["priorAccess"] = json!({"id":"secret-rd","index":1,"summary":"Left in R&D"});
        for viewer in ["public", "corp"] {
            assert!(
                project(&views, viewer)
                    .unwrap()
                    .get("priorAccess")
                    .is_none()
            );
        }
        for viewer in ["runner", "omni"] {
            assert_eq!(
                project(&views, viewer).unwrap()["priorAccess"],
                views[1]["priorAccess"]
            );
        }
    }

    #[test]
    fn following_a_seat_never_reveals_a_conditional_movement_choice() {
        let mut views = recording();
        views[1]["movementChoice"] = json!({"state":"queued","choice":"jack-out"});
        for audience in ["runner", "corp", "omni", "public"] {
            assert!(
                project(&views, audience)
                    .unwrap()
                    .get("movementChoice")
                    .is_none()
            );
        }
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
        let pins = SIDES.map(|s| seats[s.name()].get("printings"));
        let mut out = json!({"view":project(&views,"public").unwrap()});
        out["view"]["actions"] = json!([{"id":"secret-hq"}]);
        assert_eq!(printings(pins, &out), json!({"host":"a"}));
        out["view"] = project(&views, "omni").unwrap();
        assert_eq!(
            printings(pins, &out),
            json!({"secret-hq":"x","secret-root":"y","secret-hosted":"z","host":"a"})
        );
    }
}
