//! Old captures occasionally contain only a focused source for a decision.
//! Require an unambiguous effect on that copy. Preserve the acting seat's
//! original reference and leave the saved move and historical effects intact.
use super::{Bindings, Boundary, StepRef, Value, json};
use trace7_archive::Viewer;
use trace7_live::manual::{ManualMatch, import::playback_candidates};
use trace7_rules::{Cause, DamageType, Game, Occurrence, Side, Source, run, runner::Pending};

/// Early external firings kept the ice but omitted the selected index.
/// Try the legal rows of that one ice only. A matching effect must identify
/// exactly one row before ordinary settlement and full board verification.
/// The resulting witness must never be persisted as a historical index.
pub(super) fn firing(
    game: &ManualMatch,
    links: &Bindings,
    step: &StepRef<'_>,
    played: &Value,
    b: &Boundary,
) -> Option<Vec<ManualMatch>> {
    let g = game.trusted_game();
    if played.as_object()?.len() != 3
        || played["kind"] != "choice"
        || played["actor"] != "corp"
        || g.side != Side::Corp
        || g.run.is_some()
    {
        return None;
    }
    let ice = g.piece(g.external_firing_ice()?)?;
    let card = &played["source"];
    if card["uid"] != g.handle(ice) || card["id"] != ice.id.name() {
        return None;
    }
    let seat = game.observation(Side::Corp).ok()?;
    let rows = seat
        .offers
        .iter()
        .filter(|o| o.pick_purpose == Some("fireSub"))
        .filter_map(|o| o.sub_index)
        .collect::<Vec<_>>();
    if rows.is_empty() {
        return None;
    }
    let old = step
        .history
        .position(step.position.parent())
        .ok()?
        .project(Viewer::Corp)
        .ok()?;
    if old["focus"]["id"] != card["id"]
        || old["focus"]["uid"]
            .as_str()
            .and_then(|k| links.account(k))
            .is_none_or(|uid| card["uid"] != uid)
    {
        return Some(vec![]);
    }
    let [event, rest @ ..] = links.fresh(&b.board)? else {
        return None;
    };
    if event["kind"] != "run"
        || event["side"] != "corp"
        || event.as_object()?.len() != 3
        || !event["at"].is_number()
    {
        return None;
    }
    let source = Source::from(ice);
    let mut found = vec![];
    for index in rows {
        let command =
            json!({"kind":"subroutine","actor":"corp","effect":"fire","ice":card,"index":index});
        for path in playback_candidates(game, &command, &b.following, step.position, |k| {
            links.account(k)
        }) {
            let end = path.trusted_game();
            let fired = end.activity().events.iter().any(|e| {
                matches!(e.fact, Occurrence::Fired { index: i, copied: true, .. } if i == index)
                    && e.origin.cause == Cause::Subroutine(source)
            });
            if fired
                && b.board["runner"]["tags"] == end.runner.tags
                && consequence(&path, links, card, b, rest)
            {
                found.push(path);
            }
        }
    }
    if found.len() > 1 {
        found.clear();
    }
    Some(found)
}

fn consequence(
    game: &ManualMatch,
    links: &Bindings,
    ice: &Value,
    b: &Boundary,
    events: &[Value],
) -> bool {
    // Even when a row stops before its result, the archived next question
    // can prove that this row offered the recorded target. Do not answer it.
    if events.is_empty() {
        let mut follow = b.following.clone();
        if follow["kind"] != "select"
            || follow["actor"] != "corp"
            || links.resolve(&mut follow).is_err()
            || follow["source"] != *ice
        {
            return false;
        }
        let Some([target]) = follow["targets"].as_array().map(Vec::as_slice) else {
            return false;
        };
        return game.observation(Side::Corp).is_ok_and(|seat| {
            seat.offers.iter().any(|o| {
                o.card_pick
                    && o.pick_purpose.is_some()
                    && o.pick_purpose == follow["purpose"].as_str()
                    && o.id.is_some_and(|id| target["id"] == id.name())
                    && o.card.as_ref().is_some_and(|uid| target["uid"] == *uid)
            })
        });
    }
    let [hit, tail @ ..] = events else {
        return false;
    };
    if hit["kind"] != "damage"
        || hit["sourceUid"]
            .as_str()
            .and_then(|old| links.account(old))
            .is_none_or(|uid| ice["uid"] != uid)
        || !tail.iter().all(|e| e["kind"] == "resolve")
    {
        return false;
    }
    let mut hits = game
        .trusted_game()
        .activity()
        .events
        .iter()
        .filter_map(|e| {
            let Occurrence::Damage {
                kind,
                amount,
                lethal,
                ..
            } = e.fact
            else {
                return None;
            };
            let name = match kind {
                DamageType::Net => "net",
                DamageType::Core => "core",
                DamageType::Meat => "meat",
            };
            Some((name, amount, lethal))
        });
    hits.next().is_some_and(|(kind, n, lethal)| {
        hit["type"] == kind && hit["amount"] == n && hit["lethal"] == lethal
    }) && hits.next().is_none()
}

fn grip_source<'a>(
    g: &Game,
    links: &Bindings,
    uid: trace7_rules::Uid,
    payment: &'a Value,
    board: &Value,
) -> Option<&'a Value> {
    let source = &payment["source"];
    (payment["actor"] == "runner"
        && payment["kind"] == "trash"
        && board["runSource"]["uid"] == source["uid"]
        && board["runSource"]["id"] == source["id"]
        && links.bound_copy(g, source) == Some(uid))
    .then_some(source)
}

#[test]
fn a_grip_payment_needs_the_same_bound_run_source_on_the_prior_trash() {
    use super::bindings::{duplicate_deal, snapshot};
    let mut g = duplicate_deal();
    let uid = g.runner.hand[0].uid;
    let mut links = Bindings::default();
    let board = snapshot(&g);
    links.verify(&g, &board).unwrap();
    let left = &board["runner"]["hand"][0];
    let right = &board["runner"]["hand"][1];
    let prior = json!({"runSource":left});
    let mut payment = json!({"actor":"runner","kind":"trash","source":left});
    assert_eq!(grip_source(&g, &links, uid, &payment, &prior), Some(left));
    payment["source"] = right.clone();
    assert!(grip_source(&g, &links, uid, &payment, &prior).is_none());
    let other = json!({"runSource":right});
    assert!(grip_source(&g, &links, uid, &payment, &other).is_none());
    let stale = g.runner.hand.remove(1).uid;
    assert!(grip_source(&g, &links, stale, &payment, &other).is_none());
}

pub(super) fn recover(
    g: &Game,
    links: &Bindings,
    step: &StepRef<'_>,
    played: &Value,
    after: &Value,
) -> Option<Value> {
    // A grip cost could name its source only on the preceding access
    // command. Require the same physical run event, still paying that
    // exact cost. The ordinary payment decoder checks every selected copy.
    if played["kind"] == "select"
        && played["actor"] == "runner"
        && played["purpose"] == "trash"
        && played.get("source").is_none()
        && played.as_object()?.len() == 4
        && g.side == Side::Runner
        && g.phase == trace7_rules::Phase::Run
    {
        let run = g.run.as_ref()?;
        let uid = run.focus?;
        if run.phase != run::Window::GripCost || run.source != Some(uid) {
            return None;
        }
        let prior = step.history.position(step.position.parent()).ok()?;
        let payment = prior.visible_move(Viewer::Runner).ok()?;
        let board = prior.trusted_omni().ok()?;
        let source = grip_source(g, links, uid, &payment, &board)?;
        let targets = played["targets"].as_array()?;
        if targets.iter().any(|t| links.bound_copy(g, t).is_none()) {
            return None;
        }
        let mut command = played.clone();
        command["source"] = source.clone();
        return Some(command);
    }
    if played["kind"] != "choice"
        || played["actor"] != "runner"
        || played.as_object()?.len() != 3
        || g.side != Side::Runner
    {
        return None;
    }
    let source = &played["source"];
    let uid = source["uid"].as_str()?;
    let prior = step.history.position(step.position.parent()).ok()?;
    let seat = prior.project(Viewer::Runner).ok()?;
    if seat["focus"]["uid"] != uid || seat["focus"]["id"] != source["id"] {
        return None;
    }
    if let Some(Pending::ChooseSubtype { source: grant, ice }) = g.runner_pending.as_ref() {
        let card = g.piece(*ice)?;
        if links.account(uid)? != g.uid(*grant)
            || links.account(seat["run"]["ice"].as_str()?)? != g.handle(card)
        {
            return None;
        }
        let end = step.position.project(Viewer::Runner).ok()?;
        let added = new_subtype(&seat, &end, card.id.name())?;
        return g
            .ice_subtypes()
            .contains(&added)
            .then(|| json!({"actor":"runner","kind":"subtypes","source":source,"types":[added]}));
    }

    // An access alias is not an HQ handle. The private copy only validates
    // that this same agenda reached the score area in this transition.
    let p = run::viewed_access(g, Side::Runner)?;
    if source["id"] != p.id.name() || g.access_position(p.uid).0 != "hq" {
        return None;
    }
    let prior = prior.trusted_omni().ok()?;
    let physical = stolen_copy(&prior, after, links.fresh(after)?)?;
    if links.account(physical)? != g.handle(p) {
        return None;
    }
    // Never turn a missing answer into consent for additional costs.
    let price = g.steal_quote(p);
    if price.fee != 0
        || price.clicks != 0
        || price.net != 0
        || price.card_cost.is_some()
        || price.taxes.grip != 0
        || price.taxes.requires_copy
    {
        return None;
    }
    Some(json!({"actor":"runner","kind":"steal","card":source}))
}

/// A subtype picker adds exactly one type to this ice. If the answer
/// already applied, or if other types changed, the choice is unknowable.
fn new_subtype<'a>(prior: &Value, after: &'a Value, ice: &str) -> Option<&'a str> {
    fn types<'a>(board: &'a Value, ice: &str) -> Option<&'a [Value]> {
        let uid = board["run"]["ice"].as_str()?;
        let mut matches = board["servers"]
            .as_array()?
            .iter()
            .filter_map(|s| s["ice"].as_array())
            .flatten()
            .filter(|p| p["uid"] == uid && p["id"] == ice);
        let kinds = matches.next()?["iceTypes"].as_array()?;
        (matches.next().is_none()
            && kinds
                .iter()
                .enumerate()
                .all(|(i, v)| v.is_string() && !kinds[..i].contains(v)))
        .then_some(kinds)
    }
    if prior["run"]["ice"] != after["run"]["ice"]
        || prior["run"]["server"] != after["run"]["server"]
    {
        return None;
    }
    let old = types(prior, ice)?;
    let new = types(after, ice)?;
    if new.len() != old.len() + 1 || !old.iter().all(|t| new.contains(t)) {
        return None;
    }
    new.iter().find(|t| !old.contains(t))?.as_str()
}

#[test]
fn a_subtype_requires_one_unambiguous_addition_to_the_same_ice() {
    let board = |uid: &str, types: &[&str]| {
        json!({
            "run":{"server":"hq","ice":uid},
            "servers":[{"id":"hq","ice":[{"uid":uid,"id":"ice","iceTypes":types}]}],
        })
    };
    let prior = board("left", &["sentry"]);
    let added = board("left", &["barrier", "sentry"]);
    assert_eq!(new_subtype(&prior, &added, "ice"), Some("barrier"));
    for changed in [
        prior.clone(),
        board("right", &["barrier", "sentry"]),
        board("left", &["barrier", "barrier"]),
        board("left", &["barrier", "code gate"]),
        board("left", &["sentry", "barrier", "code gate"]),
    ] {
        assert_eq!(new_subtype(&prior, &changed, "ice"), None);
    }
}

fn stolen_copy<'a>(prior: &'a Value, after: &Value, events: &[Value]) -> Option<&'a str> {
    let [receipt] = events else { return None };
    let focus = &prior["focus"];
    let id = focus["id"].as_str()?;
    let uid = focus["uid"].as_str()?;
    let in_score = |frame: &Value| {
        frame["runner"]["scored"]
            .as_array()
            .map(|scored| scored.iter().any(|p| p["uid"] == uid && p["id"] == id))
    };
    let access = Bindings::access_receipt(prior)?;
    (access["from"] == "hq"
        && prior["corp"]["hand"]
            .as_array()?
            .iter()
            .any(|p| p["uid"] == uid && p["id"] == id)
        && receipt["kind"] == "steal"
        && receipt["side"] == "runner"
        && receipt["uid"] == uid
        && receipt["id"] == id
        && receipt["from"] == access["from"]
        && !in_score(prior)?
        && in_score(after)?
        && prior["runner"]["points"]
            .as_i64()?
            .checked_add(receipt["points"].as_i64()?)?
            == after["runner"]["points"].as_i64()?)
    .then_some(uid)
}

#[test]
fn an_unlabelled_access_needs_the_exact_receipt_and_destination() {
    let prior = json!({
        "phase":"access","decision":"runner","run":{"phase":"breach","server":"hq"},
        "focus":{"uid":"left","id":"agenda"},"logCount":3,
        "corp":{"hand":[{"uid":"left","id":"agenda"},{"uid":"right","id":"agenda"}]},
        "runner":{"points":1,"scored":[]},
        "events":[{"kind":"run","at":3,"side":"runner","access":{"from":"hq","id":"agenda","index":1}}]
    });
    let mut after = json!({"runner":{"points":3,"scored":[{"uid":"left","id":"agenda"}]}});
    let event =
        json!({"kind":"steal","side":"runner","from":"hq","id":"agenda","uid":"left","points":2});
    let exact = std::slice::from_ref(&event);
    assert_eq!(stolen_copy(&prior, &after, exact), Some("left"));
    for (key, value) in [
        ("uid", "right"),
        ("side", "corp"),
        ("from", "rd"),
        ("kind", "score"),
    ] {
        let mut wrong = event.clone();
        wrong[key] = value.into();
        assert_eq!(stolen_copy(&prior, &after, &[wrong]), None);
    }
    assert_eq!(
        stolen_copy(&prior, &after, &[event.clone(), event.clone()]),
        None
    );
    after["runner"]["scored"][0]["uid"] = "right".into();
    assert_eq!(stolen_copy(&prior, &after, exact), None);
}
