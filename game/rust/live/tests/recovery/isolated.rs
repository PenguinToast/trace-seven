//! tests/server/frozenPositions.test.ts:105, isolated decisions and cold
//! match forks. The TypeScript oracle is pinned to the original settlement
//! digests in cases.json. Rust verifies the board, unique legal choices,
//! every sampled answer and the next question after a checkpoint round trip.
//! A cold path must also reach its next action phase or victory.
use super::{
    CASES, FIXTURES, Game, ManualMatch, Side, Value, history, id, json, reload, settle, view,
};
use std::collections::HashMap;
use trace7_archive::digest;
use trace7_rules::observation::PickPurpose;

use trace7_rules::{Action, Phase, Piece};

type Aliases = HashMap<String, String>;

#[path = "branches.rs"]
mod branches;

#[path = "committed.rs"]
mod committed;
#[path = "continuations.rs"]
mod continuations;
#[path = "early.rs"]
mod early;
#[path = "first.rs"]
mod first;
#[path = "funding.rs"]
mod funding;
#[path = "installs.rs"]
mod installs;
#[path = "instructions.rs"]
mod instructions;
#[path = "interruptions.rs"]
mod interruptions;
#[path = "knowledge.rs"]
mod knowledge;
#[path = "later.rs"]
mod later;
#[path = "physical.rs"]
mod physical;
#[path = "raids.rs"]
mod raids;
#[path = "replace.rs"]
mod replace;
#[path = "second.rs"]
mod second;
#[path = "semantic.rs"]
mod semantic;
#[path = "snapshot.rs"]
mod snapshot;
#[path = "standalone.rs"]
mod standalone;
#[path = "synchronous.rs"]
mod synchronous;
#[path = "transfers.rs"]
mod transfers;

fn material(g: &Game) -> Value {
    let pile = |zone: &[Piece]| {
        zone.iter()
            .map(|p| {
                let host = p.host.map(|u| g.piece(u).unwrap().id);
                if [p.advancement, p.credits, p.virus, p.agenda, p.power] == [0; 5]
                    && !p.rezzed
                    && host.is_none()
                {
                    json!(p.id)
                } else {
                    json!([
                        p.id,
                        p.rezzed,
                        p.advancement,
                        p.credits,
                        p.virus,
                        p.agenda,
                        p.power,
                        host
                    ])
                }
            })
            .collect::<Vec<_>>()
    };
    let mut state = json!({
        "active":g.active,"turn":g.turn,"serial":g.serial,"cursor":g.random_index,"winner":g.winner,
        "badPub":g.bad_pub,"tags":g.runner.tags,"core":g.runner.core,"rig":pile(&g.rig),
        "run":g.run.as_ref().map(|r|r.displayed()).filter(|r| !r.is_interruption()).map(|r|(&r.server,r.position,r.credits)),
        "servers":g.servers.iter().map(|s|(&s.id,pile(&s.ice),pile(&s.root))).collect::<Vec<_>>(),
    });
    for (seat, p) in [("runner", &g.runner), ("corp", &g.corp)] {
        state[seat] = json!([p.identity.id, p.credits, p.clicks, p.points]);
        state[format!("{seat}.deck")] = digest(&serde_json::to_vec(&pile(&p.deck)).unwrap()).into();
        for (k, ps) in [
            ("hand", &p.hand),
            ("discard", &p.discard),
            ("scored", &p.scored),
        ] {
            state[format!("{seat}.{k}")] = pile(ps).into();
        }
        let mut other = pile(&p.removed);
        other.extend(pile(&p.resolving));
        // An installation awaiting a host has left its prior pile, but
        // the incoming card is held by the prompt until a host is chosen.
        if seat == "runner"
            && let Some(
                trace7_rules::runner::Pending::Host { incoming }
                | trace7_rules::runner::Pending::Searched {
                    found: incoming, ..
                }
                | trace7_rules::runner::Pending::VariableInstall { incoming, .. }
                | trace7_rules::runner::Pending::Memory { incoming, .. },
            ) = &g.runner_pending
        {
            other.extend(pile(std::slice::from_ref(incoming)));
        }
        for held in g
            .hosted
            .iter()
            .filter(|c| c.id.card().side == p.identity.id.card().side)
        {
            other.extend(pile(std::slice::from_ref(held)));
        }
        state[format!("{seat}.other")] = other.into();
    }
    state
}

fn same(expected: &Value, actual: &Value, step: &str) {
    for (k, v) in expected.as_object().unwrap() {
        assert_eq!(v, &actual[k], "{step} {k}");
    }
}

fn revealed_grip(g: &Game) -> bool {
    use trace7_rules::{
        Effect,
        cards::{CorpEffect, Selection},
    };
    matches!(
        g.prompt.map(|p| p.effect),
        Some(Effect::Corp(CorpEffect::SelectCards(
            Selection::TrashRevealedGrip
        )))
    )
}

fn orders(game: &ManualMatch, aliases: &Aliases, expected: &Value) -> Vec<usize> {
    use trace7_rules::{
        Effect,
        cards::{CorpEffect, behavior::Decision, selection::Instead},
        prevention::Inspection,
    };
    let g = game.trusted_game();
    // Declining a card selection finishes the picker. A preceding yes/no
    // question (for example, whether to search at all) remains distinct.
    if g.prompt.is_some_and(|prompt| match prompt.effect {
        Effect::Corp(
            CorpEffect::FetchRezzed(_)
            | CorpEffect::RepeatScore { optional: true }
            | CorpEffect::PlayCurrent,
        ) => true,
        Effect::Resolve(event) => matches!(
            g.decision_for(prompt.source, event),
            Ok(Decision::FromHand { optional: true, .. })
        ),
        _ => false,
    }) {
        let seen = game.observation(g.side).unwrap();
        let menu = game.menu(g.side);
        let i = menu
            .iter()
            .position(|a| *a == Action::Answer(false))
            .unwrap();
        assert_eq!(seen.offers[i].mode.as_deref(), Some("decline"));
        assert_eq!(seen.offers[i].answer, None);
    }
    let bind_values = expected
        .as_array()
        .is_some_and(|rows| rows.iter().any(|o| o.get("value").is_some()));
    let check_activations = expected.as_array().is_some_and(|rows| {
        rows.iter()
            .any(|option| option.get("dynamic").is_some() || option.get("creditCost").is_some())
    });
    // Bind the old physical answers to typed selections, never to the
    // displayed order or the first matching print. Check what the UI and
    // policy can see before adding a handle to the test's comparison row.
    let effect = g.prompt.map(|p| p.effect);
    let rd = matches!(effect, Some(Effect::ReplaceBreach(Instead::TrashTopRd(_))));
    let private_pile = rd || matches!(effect, Some(Effect::Corp(CorpEffect::ReplaceHeapTrash)));
    // Some historical selectors sent only a copy key. A decline isn't a card.
    let handle_only = expected.as_array().is_some_and(|options| {
        options
            .iter()
            .filter(|o| o["kind"] == "select")
            .all(|o| o.get("card").is_some() && o.get("id").is_none())
    });
    let opposing_hand = |a: &Action| {
        let Action::Select(uid) = a else { return None };
        g.player(g.side.other()).hand.iter().find(|p| p.uid == *uid)
    };
    let mut hand_picks = game
        .menu(g.side)
        .iter()
        .filter_map(opposing_hand)
        .peekable();
    let seen =
        (private_pile || hand_picks.peek().is_some()).then(|| game.observation(g.side).unwrap());
    let reveal = revealed_grip(g);
    if matches!(effect, Some(Effect::Inspect(_)))
        || reveal
        || g.prevention
            .as_ref()
            .is_some_and(|p| matches!(p.inspection, Some(Inspection::Choose)))
    {
        // Inspecting the opposing hand must not reveal its order.
        assert!(hand_picks.map(|p| p.id.name()).is_sorted());
    }
    let actual = game
        .menu(g.side)
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let mut row = view::action(g, a);
            if let (Action::Select(uid), Some(seen)) = (a, &seen)
                && (private_pile || opposing_hand(a).is_some())
            {
                let piece = g.piece(*uid).unwrap();
                assert_eq!(row["id"], piece.id.name());
                assert!(row.get("card").is_none());
                assert_eq!(row["cardPick"], true);
                assert!(row.get("deckPosition").is_none());
                let offer = &seen.offers[i];
                assert_eq!(offer.id, Some(piece.id));
                assert!(offer.card_pick && offer.card.is_none() && offer.deck_position.is_none());
                if reveal {
                    // Vera asks by title. The policy knows this is a trash,
                    // while the browser and frozen choices remain anonymous.
                    assert_eq!(g.side, Side::Corp);
                    assert_eq!(row["kind"], "choice");
                    assert_eq!(row["pickByTitle"], true);
                    assert!(row.get("pickPurpose").is_none());
                    assert_eq!(offer.kind, "select");
                    assert_eq!(offer.pick_purpose, Some(PickPurpose::Trash));
                } else {
                    assert_eq!(row["kind"], offer.kind.key());
                }
                if private_pile || row["kind"] == "select" {
                    assert_eq!(offer.kind, "select");
                    if rd {
                        assert!(g.corp.deck.iter().any(|p| p.uid == *uid));
                    }
                    if handle_only {
                        row.as_object_mut().unwrap().remove("id");
                    }
                    if !rd || handle_only {
                        row["card"] = json!(g.uid(*uid));
                    }
                }
            }
            if let Some(amount) = row["amountOffer"].get("value") {
                row["amount"] = amount.clone();
            }
            row.as_object_mut().unwrap().retain(|k, _| {
                matches!(
                    k.as_str(),
                    "kind" | "id" | "mode" | "server" | "amount" | "answer" | "card" | "access"
                ) || (check_activations && matches!(k.as_str(), "dynamic" | "creditCost"))
            });
            if bind_values && row["kind"] == "choice" {
                let fields = row.as_object_mut().unwrap();
                fields.remove("answer");
                fields.remove("mode");
                if let Action::Select(uid) = a {
                    // Historical private grip pickers used a copy key for
                    // duplicate prints only. Resolve the key locally.
                    let duplicate = expected
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|o| o["id"] == row["id"] && o.get("value").is_some());
                    if duplicate {
                        row["value"] = json!(aliases[&g.uid(*uid)]);
                    }
                } else {
                    row["value"] = semantic::value(g, aliases, a);
                }
            }
            if let Some(card) = row["card"].as_str().and_then(|name| aliases.get(name)) {
                row["card"] = card.clone().into();
            }
            row
        })
        .collect::<Vec<_>>();
    if let Some(digest_names) = expected.get("names") {
        // Large card-name menus need only one canonical digest. Every
        // selected print must still map to exactly one native button.
        let mut names = actual
            .iter()
            .enumerate()
            .map(|(index, option)| {
                let name = option["id"].as_str().unwrap();
                assert_eq!(*option, json!({"kind":"choice","id":name}));
                (name, index)
            })
            .collect::<Vec<_>>();
        names.sort_unstable();
        assert!(names.windows(2).all(|pair| pair[0].0 != pair[1].0));
        let (ids, indices): (Vec<_>, Vec<_>) = names.into_iter().unzip();
        assert_eq!(digest_names, &digest(&serde_json::to_vec(&ids).unwrap()));
        return indices;
    }
    let mut indices = Vec::new();
    for option in expected.as_array().unwrap() {
        let hits = actual
            .iter()
            .enumerate()
            .filter_map(|(i, row)| (row == option).then_some(i))
            .collect::<Vec<_>>();
        assert_eq!(hits.len(), 1, "expected {option}, got {}", json!(actual));
        assert!(!indices.contains(&hits[0]));
        indices.push(hits[0]);
    }
    assert_eq!(
        indices.len(),
        actual.len(),
        "unexpected menu: {}",
        json!(actual)
    );
    indices
}

fn check(record: &Value, probe: impl FnOnce(&ManualMatch, &str, &str)) {
    let index = record["index"].as_u64().unwrap() as usize;
    let case = &CASES[index];
    eprintln!(
        "frozen position {index} {} from {}",
        case["ids"][0], case["source"]
    );
    assert_eq!(case["ids"][0], record["owner"]);
    assert_eq!(case["expected"]["before"], record["before"]);

    let fixture = &FIXTURES[index];
    let seed = fixture["match"]["seed"].as_str().unwrap();
    let history = history(fixture["frames"].as_array().unwrap());
    let snapshot::Snapshot {
        game: mut g,
        aliases,
        names,
        material: mut before,
        condition_slots,
    } = snapshot::read(index, fixture, history.head().unwrap());
    if let Some(encounter) = record
        .get("encounter")
        .or_else(|| record.get("standalone"))
        .or_else(|| record.get("route"))
    {
        before["run"] = encounter["run"].clone();
    }
    let mut rows = before.as_object().unwrap().iter().collect::<Vec<_>>();
    rows.sort_by_key(|row| row.0);
    assert_eq!(
        record["material"],
        digest(&serde_json::to_vec(&rows).unwrap()),
        "initial snapshot"
    );
    // Reproduce only the exact split of the authenticated legacy pile.
    // Keep relative order within both piles, including duplicate prints.
    for (side, slot) in condition_slots {
        let other = before[format!("{}.other", side.name())]
            .as_array_mut()
            .unwrap();
        let condition = other.remove(slot);
        other.push(condition);
    }
    for (key, side, seat, player) in [
        ("points", Side::Corp, "corp", &mut g.corp),
        ("runnerPoints", Side::Runner, "runner", &mut g.runner),
    ] {
        let Some(points) = record.get(key) else {
            continue;
        };
        // Convert the unrefreshed cached score only after authenticating
        // the initial material, and check it against the TS scoring rules.
        player.points = player
            .scored
            .iter()
            .map(|p| p.score_points(side).unwrap())
            .sum();
        assert_eq!(points, player.points);
        before[seat][3] = points.clone();
    }
    if let Some(migration) = record.get("firstMigrate") {
        first::migrate(&mut g, migration, &aliases);
        before = material(&g);
    }
    if let Some(migration) = record.get("secondMigrate") {
        second::migrate(&mut g, migration, &aliases);
        before = material(&g);
    }
    if record["retiredLater"] == true {
        return later::retired(g, seed, record, fixture, case, before, &names);
    }
    if record["retiredDivision"] == true {
        return transfers::retired(g, seed, history.head().unwrap(), record, &aliases);
    }
    if record["retiredTarget"] == true {
        return first::obsolete(g, seed, history.head().unwrap(), record);
    }
    if record["closeRaid"] == true {
        return raids::close(g, seed, record, fixture, case, before, &names);
    }
    let encounter_trigger = case["ids"][1] == "@trigger" && record.get("route").is_some();
    let mut game = if record.get("first").is_some() {
        first::resume(g, seed, history.head().unwrap(), record, &aliases)
    } else if record.get("second").is_some() {
        second::resume(g, seed, history.head().unwrap(), record, &aliases)
    } else if record.get("early").is_some() {
        early::resume(g, seed, history.head().unwrap(), record, &aliases)
    } else if record.get("later").is_some() {
        later::resume(g, seed, history.head().unwrap(), record, &aliases)
    } else if record.get("transfers").is_some() {
        transfers::resume(g, seed, history.head().unwrap(), record, &aliases)
    } else if record.get("stage").is_some() {
        instructions::resume(g, seed, history.head().unwrap(), record)
    } else if let Some(encounter) = record.get("encounter") {
        interruptions::encounter(g, encounter, &aliases)
    } else if record.get("standalone").is_some() {
        standalone::fire(g, history.head().unwrap())
    } else if case["ids"][1] == "@encounter" {
        interruptions::encounter(g, &record["route"], &aliases)
    } else if encounter_trigger {
        continuations::encounter_trigger(g, record, &aliases)
    } else if record.get("route").is_some() {
        continuations::through_run(g, record, &aliases)
    } else if case["ids"][1] == "@play" && case["ids"][2] == "@trigger" {
        continuations::exposure(g, history.head().unwrap())
    } else if case["ids"][1] == "@rez" {
        continuations::rez(g, history.head().unwrap())
    } else if case["ids"][1] == "@turn-start" || case["ids"][1] == "@turn-end" {
        continuations::turn(g, history.head().unwrap())
    } else if case["ids"][1] == "@access-card" {
        continuations::access(g, history.head().unwrap())
    } else if case["ids"][1] == "@damage" {
        standalone::prevent(g, history.head().unwrap())
    } else if case["ids"] == json!([record["owner"], "@play"]) {
        reopen(g, record, history.head().unwrap())
    } else {
        interruptions::resume(g, history.head().unwrap())
    };
    if record["manual"] == true {
        // Match the isolated generator's first yield, before any forced
        // selection. Verify this policy survives the opening checkpoint.
        game.set_priority([true; 2], false, false);
    }
    if record["reservedGrip"].is_string() {
        later::reserved(&before, game.trusted_game(), &names, record);
    }
    same(&before, &material(game.trusted_game()), "before");
    assert_eq!(record["actor"], json!(game.trusted_game().side));
    let key = format!("play-{index}");
    probe(&game, seed, &key);
    let (cold, parent) = reload(&game, seed, &key, 0, None);
    let aliases = if record["earlyAliases"] == true {
        snapshot::current_aliases(cold.trusted_game(), &names)
    } else {
        aliases
    };
    let menu = orders(&cold, &aliases, &installs::current_actions(&cold, record));
    let answer_sets = &case["expected"]["answers"];
    if let Some(answers) = record["answers"].as_array() {
        assert_eq!(answers.len(), answer_sets.as_object().unwrap().len());
        let mut seen = std::collections::HashSet::new();
        for fork in answers {
            let rank = fork["rank"].to_string();
            assert!(seen.insert(rank.clone()));
            assert_eq!(fork["receipt"], answer_sets[rank]);
            if record.get("retiredDecline") == Some(&fork["pick"]) {
                continue;
            }
            let child = branch(cold.clone(), &menu, fork);
            if let Some(stop) = fork.get("stop") {
                let mut outcomes = child
                    .trusted_game()
                    .activity()
                    .events
                    .iter()
                    .filter_map(|e| {
                        if let trace7_rules::Occurrence::RunEnded {
                            successful,
                            stopped,
                            ice_ahead,
                            ..
                        } = &e.fact
                        {
                            assert!(!successful);
                            let (server, cause) = stopped.as_ref().expect("reported stop");
                            Some(json!([server, cause.name(), ice_ahead]))
                        } else {
                            None
                        }
                    });
                assert_eq!(stop, &outcomes.next().unwrap_or(Value::Null));
                assert!(outcomes.next().is_none(), "duplicate termination");
            }
            let (restored, _) = reload(&child, seed, &key, 1, Some(&parent));
            if let Some(expected) = fork.get("resolution") {
                resolution(
                    child.trusted_game(),
                    restored.trusted_game(),
                    &names,
                    expected,
                );
            }
            if let Some(fact) = fork.get("fact") {
                let uid = names
                    .iter()
                    .position(|name| name == &record["stage"]["source"])
                    .unwrap() as u32;
                checkpoint_fact(restored.trusted_game(), &names, uid, fact);
            }
            verify_answer(
                &restored,
                child.trusted_game(),
                &before,
                fork,
                &names,
                record.get("standalone").is_some() || encounter_trigger,
            );
        }
    } else {
        let paths = record["paths"].as_array().unwrap();
        assert_eq!(paths.len(), answer_sets.as_array().unwrap().len());
        for (n, path) in paths.iter().enumerate() {
            if record.get("retiredDecline") == Some(&path[0]["pick"]) {
                // No current move can reach this old branch. Authenticate
                // its recorded path without executing the retired answer.
                let steps = path.as_array().unwrap();
                assert_eq!(steps.len(), answer_sets[n].as_array().unwrap().len());
                for (j, step) in steps.iter().enumerate() {
                    assert_eq!(step["token"], fixture["paths"][n][j]);
                    assert_eq!(step["receipt"], answer_sets[n][j]);
                }
                continue;
            }
            let mut game = cold.clone();
            let mut parent = parent.clone();
            let mut options = menu.clone();
            let mut expected = before.clone();
            assert_eq!(
                path.as_array().unwrap().len(),
                answer_sets[n].as_array().unwrap().len()
            );
            for (j, fork) in path.as_array().unwrap().iter().enumerate() {
                assert_eq!(fork["token"], fixture["paths"][n][j]);
                assert_eq!(fork["receipt"], answer_sets[n][j]);
                let prior = game.trusted_game().run.as_ref();
                let forced = prior.filter(|r| r.forced_encounter()).and_then(|r| r.ice);
                let revealed = revealed_grip(game.trusted_game()).then(|| {
                    let chosen = options[fork["pick"].as_u64().unwrap() as usize];
                    let Action::Select(uid) = &game.menu(Side::Corp)[chosen] else {
                        panic!("expected a revealed grip card");
                    };
                    *uid
                });
                let child = branch(game, &options, fork);
                let (restored, frame) = reload(&child, seed, &key, j as u32 + 1, Some(&parent));
                if let Some(uid) = revealed {
                    // The frozen grip contains three copies of one print.
                    // Counts cannot prove which copy was trashed.
                    for state in [&child, &restored] {
                        let runner = &state.trusted_game().runner;
                        assert!(!runner.hand.iter().any(|p| p.uid == uid));
                        assert_eq!(runner.discard.iter().filter(|p| p.uid == uid).count(), 1);
                    }
                }
                // A temporary encounter can span a trace. The breach resumes
                // with its original access copy and no dangling ice reference.
                if let Some(ice) = forced
                    && let Some(r) = restored.trusted_game().run.as_ref()
                    && !r.forced_encounter()
                    && restored.trusted_game().piece(ice).is_none()
                {
                    assert_ne!(r.run_effects().last_encountered, Some(ice));
                    assert_ne!(r.ice, Some(ice));
                }
                if let Some(allocation) = fork.get("allocation") {
                    funding::check_allocation(restored.trusted_game(), &names, allocation);
                }
                options = verify_answer(
                    &restored,
                    child.trusted_game(),
                    &expected,
                    fork,
                    &names,
                    false,
                );
                expected = material(restored.trusted_game());
                parent = frame;
                game = restored;
            }
            assert!(matches!(
                game.trusted_game().phase,
                Phase::Action | Phase::Finished
            ));
        }
    }
}

// The fixture was captured after paying for the play. Undo exactly that
// payment, then let the ordinary play command populate the native task stack.
// This is only valid for a source whose first question leaves the same state.
fn reopen(mut g: Game, record: &Value, pos: &trace7_archive::Position) -> ManualMatch {
    let source = id(record["owner"].as_str().unwrap().split('/').next().unwrap()).unwrap();
    let side = source.card().side;
    let cp = trace7_live::Checkpoint::load(pos).unwrap();
    let played = cp.runtime.resolution.active.first().unwrap();
    let uid = continuations::physical_copy(&cp, played.progress.get("p").unwrap());
    assert_eq!(g.piece(uid).unwrap().id, source);
    // A play cost can remove the physical source before its first prompt.
    // Put that copy alone back through ordinary play to regenerate the cost.
    let p = g.player_mut(side);
    if let Some(i) = p.removed.iter().position(|card| card.uid == uid) {
        assert!(record.get("completed").is_none());
        p.resolving.push(p.removed.remove(i));
    }
    let pos = p
        .resolving
        .iter()
        .position(|p| p.uid == uid)
        .expect("missing source");
    // An isolated answer can complete its printed instruction while the
    // enclosing play is still resolving. Stage the remaining instructions
    // on that exact copy. Do not replay payment or finish the outer play.
    if let Some(at) = record["completed"].as_u64() {
        let uid = g.player(side).resolving[pos].uid;
        let def = trace7_rules::definition(source).unwrap();
        let effects = &def.play[at as usize..];
        assert!(!effects.is_empty());
        g.effects(side, uid, effects).unwrap();
        g.phase = Phase::Response;
        g.passed = true;
        let mut game = ManualMatch::opened(g);
        let action = game
            .menu(side)
            .iter()
            .position(|a| *a == Action::Continue)
            .unwrap();
        game.apply(side, game.revision(), action).unwrap();
        game.set_priority([false; 2], false, false);
        game.set_smart(true, [true; 2]);
        return game;
    }
    replay_play(g, side, pos)
}

fn replay_play(mut g: Game, side: Side, pos: usize) -> ManualMatch {
    let mut card = g.player_mut(side).resolving.remove(pos);
    let source = card.id;
    card.faceup = false;
    card.credits = 0;
    let uid = card.uid;
    let cost = if side == Side::Runner {
        g.runner_hand_cost(&card)
    } else {
        g.operation_cost(source)
    };
    let clicks = g.play_clicks(source);
    let p = g.player_mut(side);
    p.hand.push(card);
    p.clicks += clicks;
    p.credits += cost;
    g.manual_windows = [true; 2];
    let mut game = ManualMatch::opened(g);
    let play = game
        .menu(side)
        .iter()
        .position(|a| a == &Action::Play { uid, cost })
        .expect("unavailable play");
    game.apply(side, game.revision(), play).unwrap();
    game.set_priority([false; 2], false, false);
    game.set_smart(true, [true; 2]);
    game
}

fn branch(mut child: ManualMatch, menu: &[usize], fork: &Value) -> ManualMatch {
    child.begin_recording();
    let actor = child.trusted_game().side;
    let chosen = menu[fork["pick"].as_u64().unwrap() as usize];
    let early_choice = fork
        .get("earlySettle")
        .map(|_| child.menu(actor)[chosen].clone());
    child.apply(actor, child.revision(), chosen).unwrap();
    if fork["emptySearch"] == true {
        // The cold trace includes a private decline after the last
        // candidate disappeared. Verify it is still the only legal answer.
        let game = child.trusted_game();
        let Some(trace7_rules::runner::Pending::StackInstall {
            source,
            replacing: Some((_, true)),
        }) = &game.runner_pending
        else {
            panic!("expected a replacement search");
        };
        assert_eq!(game.piece(*source).unwrap().id.name(), "world_tree");
        assert_eq!(game.side, Side::Runner);
        assert_eq!(
            child.menu(Side::Runner),
            &[Action::Runner(trace7_rules::runner::Choice::Pass)]
        );
        assert!(child.menu(Side::Corp).is_empty());
        child.apply(Side::Runner, child.revision(), 0).unwrap();
    }
    if let Some(choice) = early_choice {
        early::settle(&mut child, fork, choice);
    }
    if fork.get("transferSettle").is_some() {
        transfers::settle(&mut child, fork);
        return child;
    }
    if fork.get("laterSettle").is_some() {
        later::settle(&mut child, fork);
    }
    if fork.get("firstSettle").is_some() {
        first::settle(&mut child, fork);
    }
    if fork["soleInstall"] == true {
        // The earlier trigger order was a decision. The sole remaining
        // mandatory install target now advances automatically to destination.
        let [Action::Select(target)] = child.menu(Side::Corp) else {
            panic!("expected one install")
        };
        assert_eq!(
            child.trusted_game().piece(*target).unwrap().id.name(),
            fork["print"]
        );
        child
            .apply_automatic(Side::Corp, child.revision(), 0)
            .unwrap();
    }
    if fork["terminal"] == true {
        assert!(fork["next"].is_null());
        settle(&mut child);
        assert!(child.trusted_game().winner.is_some());
    } else if !fork["next"].is_null() {
        settle(&mut child);
    } else if matches!(
        child.trusted_game().runner_pending,
        Some(trace7_rules::runner::Pending::Memory {
            requested: false,
            ..
        })
    ) {
        // A program installation may yield an optional memory review the
        // original caller did not request. Execute only an authorized Keep.
        use trace7_rules::priority::{self, Decision, Mode};
        let menu = child.menu(Side::Runner);
        if let Decision::Pass(i) = priority::policy(child.trusted_game(), menu, Mode::Smart, true) {
            assert_eq!(menu[i], Action::Runner(trace7_rules::runner::Choice::Keep));
            child
                .apply_automatic(Side::Runner, child.revision(), i)
                .unwrap();
        }
    }
    child
}

/// Additional consequences not visible in the pile and balance digest.
/// These selections spend nothing yet and several physical targets can
/// produce identical menus. Read the pending rule on the restored frame.
fn pending_subject(g: &Game) -> (&'static str, trace7_rules::Uid) {
    use trace7_rules::{
        Effect,
        cards::{CorpEffect, Orders, Selection},
        run::Window,
    };
    match g.phase {
        Phase::Choice if g.prevention.is_some() => {
            let (selected, _) = g
                .prevention
                .as_ref()
                .unwrap()
                .selection(g)
                .expect("selected prevention ability");
            ("prevent-damage", selected.uid)
        }
        Phase::Choice => {
            let prompt = g.prompt.as_ref().unwrap();
            match prompt.effect {
                Effect::PreventEncounter(_) => ("prevent-encounter", prompt.source),
                Effect::Corp(CorpEffect::Orders(Orders::DestinationFor { .. })) => {
                    ("destination", prompt.source)
                }
                Effect::Corp(CorpEffect::IcePosition) => ("position", prompt.source),
                Effect::Corp(CorpEffect::SelectCards(Selection::FireIce)) => {
                    ("subroutine", prompt.source)
                }
                Effect::Corp(CorpEffect::SelectCards(Selection::PenaltyFor(uid, _))) => {
                    ("penalty", uid)
                }
                effect => panic!("unexpected follow-up effect {effect:?}"),
            }
        }
        Phase::Replace => ("replacement", g.replacement.as_ref().unwrap().uid),
        Phase::Run => {
            let run = g.run.as_ref().unwrap();
            match run.phase {
                Window::CopyRow => ("subroutine", run.focus.unwrap()),
                Window::InstallAt => ("destination", run.installing.unwrap()),
                phase => panic!("unexpected follow-up run phase {phase:?}"),
            }
        }
        phase => panic!("unexpected follow-up phase {phase:?}"),
    }
}

// Some answers leave the same piles and balances. Check the actual
// journal of the answer, and the durable terms after a cold restart.
fn resolution(child: &Game, restored: &Game, names: &[String], expected: &Value) {
    use trace7_rules::{DamageType, Occurrence as Fact, run::live_subroutines};
    let events = &child.activity().events;
    let actual = if expected.get("breached").is_some() {
        let replacements: Vec<_> = events
            .iter()
            .filter_map(|entry| {
                let Fact::BreachReplaced { server, .. } = &entry.fact else {
                    return None;
                };
                let source = entry.origin.cause.source().expect("replacement source");
                Some((server, &names[source.uid as usize]))
            })
            .collect();
        json!({"breached": restored.this_turn.breached.iter().any(|s| s == "hq"), "replacements": replacements})
    } else if expected.get("prevented").is_some() {
        let mut prevented = 0;
        let mut damage = None;
        for entry in events {
            match &entry.fact {
                Fact::DamagePrevented(receipt) => {
                    assert_eq!(receipt.kind, DamageType::Core);
                    assert_eq!(receipt.remaining + receipt.prevented, 3);
                    prevented += receipt.prevented;
                }
                Fact::Damage {
                    kind,
                    amount,
                    lethal,
                    ..
                } => {
                    assert_eq!(*kind, DamageType::Core);
                    assert!(
                        damage.replace((*amount, *lethal)).is_none(),
                        "duplicate hit"
                    );
                }
                _ => {}
            }
        }
        let (core, lethal) = damage.expect("settled damage");
        json!({"prevented": prevented, "core": core, "lethal": lethal})
    } else if expected.get("designated").is_some() {
        let [(uid, server)] = restored.runner_state.designated.as_slice() else {
            panic!("expected exactly one committed server")
        };
        json!({"designated": [&names[*uid as usize], server]})
    } else {
        let mut choices = events.iter().filter_map(|e| match e.fact {
            Fact::TypeChosen(kind) => Some(kind),
            _ => None,
        });
        let kind = choices.next().expect("declared type");
        assert!(choices.next().is_none());
        // Isolated instruction fixtures begin after activation. Resolve the
        // encounter by its frozen physical handle, even with duplicate ice.
        let ice = restored
            .piece(restored.run.as_ref().unwrap().ice.unwrap())
            .unwrap();
        json!({"type": kind, "ice": names[ice.uid as usize], "granted": live_subroutines(restored, ice).count()})
    };
    assert_eq!(expected, &actual, "answer consequences");
}

fn checkpoint_fact(g: &Game, names: &[String], source: u32, fact: &Value) {
    use trace7_rules::{cards::ice::RowLabel, run::live_subroutines};
    let source = g.piece(source).unwrap();
    let run = || g.run.as_ref().expect("run in progress");
    for (key, expected) in fact.as_object().unwrap() {
        let actual = match key.as_str() {
            "isolated_choice" => first::fact(g, names, source, expected),
            "used" => json!(source.used == Some(g.serial)),
            "painted" => {
                let state=json!(&g.runner_state);
                json!(state["painted"].as_array().unwrap().iter().map(|row|{
                    let name=&names[row[0].as_u64().unwrap() as usize];
                    let subtype=match row[1].as_str().unwrap(){
                        "Barrier"=>"barrier","Sentry"=>"sentry","CodeGate"=>"code gate",_=>panic!("unexpected paint subtype")
                    };
                    json!([name,subtype])
                }).collect::<Vec<_>>())
            }
            "strengths" => {
                let state=json!(run());
                json!(state["breaks"]["bonuses"].as_array().unwrap().iter().map(|row|{
                    json!([names[row[0].as_u64().unwrap() as usize],row[1]])
                }).collect::<Vec<_>>())
            }
            "prohibited" => {
                let saved=json!(g);
                json!(saved["blocked_breaks"].as_array().expect("restricted class").iter().map(|class| match class.as_str().unwrap(){
                    "Barrier"=>"barrier","Sentry"=>"sentry","CodeGate"=>"code gate",_=>panic!("invalid blocked subtype")
                }).collect::<Vec<_>>())
            }
            "designated"=>json!(g.runner_state.turn_effects.chosen_breach.iter().filter(|(uid,_,serial)|*uid==source.uid && *serial==g.serial).map(|(_,server,_)|server).collect::<Vec<_>>()),
            "rd_position" => {
                let target = names.iter().position(|uid| uid == expected[0].as_str().unwrap()).unwrap();
                let index = g.corp.deck.iter().position(|p| p.uid == target as u32).unwrap();
                json!([names[target], index])
            }
            "run_targets" => {
                let state = json!(g.runner_state);
                let assigned = state["run_targets"].as_array().into_iter().flatten()
                    .filter(|pair| pair[0] == source.uid).map(|pair| &pair[1]).collect::<Vec<_>>();
                json!(assigned)
            }
            "defenders"=>json!(g.servers.iter().map(|site|(&site.id, site.ice.iter().map(|p|&names[p.uid as usize]).collect::<Vec<_>>())).collect::<Vec<_>>()),
            "prevented" => json!(run())["encounter_prevented"].clone(),
            "recurring" => json!(g.runner.identity.credits),
            "handPenalty" => json!(g.runner_state)["next_turn_hand_penalty"].clone(),
            "prediction" => {
                let saved = json!(run());
                if let Some(list) = saved["predictions"].as_array() {
                    assert_eq!(list.len(),1);
                    assert_eq!(list[0][0],source.uid);
                    list[0][1].clone()
                } else { json!(-1) }
            }
            "ice" => json!(g.server(&run().server).unwrap().ice.iter().map(|p|&names[p.uid as usize]).collect::<Vec<_>>()),
            "borrowed" => json!(live_subroutines(g,source).filter(|r| matches!(r.label,RowLabel::Borrowed(_))).count()),
            "types" => {
                let types=expected.as_array().unwrap();
                assert!(!types.is_empty());
                for t in types { assert!(g.ice_has_type(source,t.as_str().unwrap())); }
                continue;
            }
            "grants" => json!(g.servers.iter().flat_map(|s|&s.ice).flat_map(|ice| {
                live_subroutines(g,ice).filter(|row| matches!(row.label,RowLabel::GrantedBy(id,_) if id==source.id))
                    .map(|_| &names[ice.uid as usize])
            }).collect::<Vec<_>>()),
            _ => panic!("unknown checkpoint fact {key}"),
        };
        assert_eq!(expected, &actual, "{key} for {}", source.id.name());
    }
}

fn verify_answer(
    child: &ManualMatch,
    resolved: &Game,
    before: &Value,
    fork: &Value,
    names: &[String],
    standalone: bool,
) -> Vec<usize> {
    let mut expected = before.clone();
    expected
        .as_object_mut()
        .unwrap()
        .extend(fork["delta"].as_object().unwrap().clone());
    let end = child.trusted_game();
    let aliases = &snapshot::current_aliases(end, names);
    same(&expected, &material(end), "after");
    if let Some(facts) = fork.get("physical") {
        physical::verify(end, names, facts);
    }
    if let Some(install) = fork.get("rootCopy") {
        let site = end.server(install[0].as_str().unwrap()).unwrap();
        let copy = &site.root[install[1].as_u64().unwrap() as usize];
        assert_eq!(
            install[2], names[copy.uid as usize],
            "installed physical copy"
        );
    }
    if let Some(subject) = fork.get("subject") {
        let (role, uid) = pending_subject(end);
        assert_eq!(*subject, json!([role, names[uid as usize]]));
    }
    if let Some(forfeited) = fork.get("forfeited") {
        let removed = end
            .corp
            .removed
            .iter()
            .map(|p| &aliases[&end.handle(p)])
            .collect::<Vec<_>>();
        assert_eq!(*forfeited, json!(removed));
    }
    if let Some(mark) = fork["mark"].as_str() {
        let target = end
            .servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice))
            .chain(&end.rig)
            .find(|p| aliases.get(&end.handle(p)).map(String::as_str) == fork["target"].as_str())
            .expect("marked copy");
        let saved = serde_json::to_value(&end.runner_state).unwrap();
        match mark {
            "turn_strength" => assert_eq!(saved[mark], json!([[target.uid, 2]])),
            "extra_rez" => assert_eq!(saved[mark], json!([[target.uid, end.serial, 2]])),
            "designated" => assert_eq!(
                end.runner_state.designated,
                [(target.uid, fork["server"].as_str().unwrap().into())]
            ),
            "disabled" => {
                for program in &end.rig {
                    assert_eq!(
                        end.program_restriction(program).is_some(),
                        program.uid == target.uid
                    );
                }
            }
            "rez_observers" => {
                let source = end
                    .runner
                    .discard
                    .iter()
                    .find(|p| {
                        aliases.get(&end.handle(p)).map(String::as_str) == fork["source"].as_str()
                    })
                    .expect("delayed source");
                assert_eq!(saved[mark], json!([[source.uid, target.uid]]));
            }
            _ => assert_eq!(saved[mark], json!([target.uid])),
        }
    }
    if let Some(info) = fork.get("information") {
        knowledge::verify(resolved, end, aliases, before, info);
    }
    if fork.get("second").is_some() && second::verify(end, names, fork) {
        assert!(fork["next"].is_null());
        return Vec::new();
    }
    if fork.get("later").is_some() && later::verify(end, names, fork) {
        assert!(fork["next"].is_null());
        return Vec::new();
    }
    if fork.get("first").is_some() && first::verify(end, names, fork) {
        assert!(fork["next"].is_null());
        return Vec::new();
    }
    if let Some(target) = fork["lapsedExposure"].as_str() {
        let uid = names.iter().position(|name| name == target).unwrap() as trace7_rules::Uid;
        assert!(end.corp.discard.iter().any(|card| card.uid == uid));
        assert!(fork["next"][0] == "runner" && fork["next"][1] == "choice");
        assert_eq!(end.phase, Phase::Action);
        assert_eq!(end.side, Side::Corp);
        assert!(child.menu(Side::Runner).is_empty());
        return Vec::new();
    }
    if let Some(next) = fork["next"].as_array() {
        assert_eq!(json!([end.side, end.phase_name()]), json!(&next[..2]));
        if next[2].is_null() {
            Vec::new()
        } else {
            orders(child, aliases, &next[2])
        }
    } else if let Some(window) = fork["resumeWindow"].as_str() {
        assert_eq!(end.phase, Phase::Run);
        assert_eq!(end.side, Side::Runner);
        assert_eq!(end.phase_name(), window);
        Vec::new()
    } else if let Some(target) = fork["redirect"].as_str() {
        // A redirect continues with the outer ice. No encounter status
        // from the old visit may carry over.
        let r = end.run.as_ref().unwrap();
        assert_eq!(end.phase, Phase::Run);
        assert_eq!(r.phase, trace7_rules::run::Window::ApproachIce);
        assert!(r.subs.is_empty());
        let ice = end.piece(r.ice.unwrap()).unwrap();
        assert_eq!(aliases[&end.handle(ice)], target);
        Vec::new()
    } else {
        assert!(
            matches!(
                end.phase,
                Phase::Action | Phase::Response | Phase::End | Phase::Finished
            ) || (standalone
                && end.phase == Phase::Run
                && end
                    .run
                    .as_ref()
                    .is_some_and(|r| r.phase == trace7_rules::run::Window::EncounterIce)),
            "unsettled {:?} {:?}",
            end.phase,
            end.run.as_ref().map(|r| r.phase)
        );
        Vec::new()
    }
}

fn verify_group(data: &str, expected: usize) {
    let records: Vec<Value> = serde_json::from_str(data).unwrap();
    assert_eq!(records.len(), expected);
    let mut seen = std::collections::HashSet::new();
    for record in records {
        assert!(seen.insert(record["index"].as_u64().unwrap()));
        check(&record, |_, _, _| {});
    }
}

#[test]
fn isolated_plays() {
    verify_group(include_str!("isolated.json"), 101);
}
#[test]
fn cold_plays() {
    verify_group(include_str!("plays.json"), 26);
}

#[test]
fn interrupted_choices() {
    verify_group(include_str!("additional.json"), 126);
}

#[test]
fn encounter_forks() {
    verify_group(include_str!("encounters.json"), 41);
}

#[test]
fn standalone_instructions() {
    verify_group(include_str!("standalone.json"), 53);
}

#[test]
fn continuation_points() {
    verify_group(include_str!("continuations.json"), 56);
}

#[test]
fn paid_continuations() {
    verify_group(include_str!("decisions.json"), 8);
}

// tests/server/frozenPositions.test.ts:105. Current timing keeps the
// original actions but adds the expiring Cleaver pump at an open stop.
#[test]
fn movement_after_paid_runs() {
    verify_group(include_str!("movement.json"), 7);
}

#[test]
fn semantic_choices() {
    verify_group(include_str!("semantic.json"), 40);
}

#[test]
fn required_follow_up_targets() {
    verify_group(include_str!("pending.json"), 2);
}

#[test]
fn nested_exposure_and_encounter() {
    verify_group(include_str!("triggered.json"), 2);
}

#[test]
fn interrupted_rez_payments() {
    verify_group(include_str!("rez-payments.json"), 10);
}

#[test]
fn pending_printed_instructions() {
    verify_group(include_str!("staged.json"), 122);
}

#[test]
fn physical_copy_references() {
    verify_group(include_str!("physical.json"), 17);
}

#[test]
fn chosen_servers_and_temporary_modifiers() {
    verify_group(include_str!("designations.json"), 5);
}

#[test]
fn breach_reactions_and_nested_choices() {
    verify_group(include_str!("responses.json"), 41);
}

#[test]
fn nested_route_selections() {
    verify_group(include_str!("nested.json"), 20);
}

#[test]
fn paid_or_stopped_by_ice() {
    verify_group(include_str!("stops.json"), 13);
}

#[test]
fn previously_paid_traces_and_psi() {
    verify_group(include_str!("contests.json"), 22);
}

#[test]
fn resolving_play_owner() {
    verify_group(include_str!("closing.json"), 8);
}

#[test]
fn source_and_subject() {
    verify_group(include_str!("subjects.json"), 19);
}

#[test]
fn encounter_flags_and_borrowed_rows() {
    verify_group(include_str!("run-facts.json"), 6);
}

#[test]
fn successive_choices() {
    verify_group(include_str!("successive.json"), 21);
}

#[test]
fn restore_parent_run_after_interrupt() {
    verify_group(include_str!("in-run.json"), 33);
}

#[test]
fn resume_committed_play_and_turn_tasks() {
    verify_group(include_str!("suspended.json"), 18);
}

/// tests/server/frozenPositions.test.ts:64. The stored replay addresses a
/// question and a print, irrespective of the order the UI presents them in.
#[test]
fn an_archived_naming_decision_survives_reordered_and_reworded_choices() {
    let records: Vec<Value> = serde_json::from_str(include_str!("pinned.json")).unwrap();
    let index = CASES
        .as_array()
        .unwrap()
        .iter()
        .position(|case| case["ids"][0] == "targeted_marketing/runner-card")
        .unwrap();
    let record = records.iter().find(|r| r["index"] == index).unwrap();
    assert_eq!(record["before"], CASES[index]["expected"]["before"]);
    let fixture = &FIXTURES[index];
    let history = history(fixture["frames"].as_array().unwrap());
    let head = history.head().unwrap();
    let snapshot::Snapshot {
        game: g, aliases, ..
    } = snapshot::read(index, fixture, head);
    let mut opened = reopen(g, record, head);
    opened.set_priority([true; 2], false, false);
    let (cold, _) = reload(
        &opened,
        fixture["match"]["seed"].as_str().unwrap(),
        "reorder",
        0,
        None,
    );
    let side = Side::Corp;
    let menu = opened.menu(side);
    assert!(menu.len() > 50);
    assert_eq!(
        orders(&cold, &aliases, &record["actions"]).len(),
        menu.len()
    );
    let mut reversed = cold.menu(side).to_vec();
    reversed.reverse();
    let mut displayed = view::view(cold.trusted_game(), side, &reversed);
    let mut original = view::view(opened.trusted_game(), side, menu);
    let buttons = displayed["actions"].as_array_mut().unwrap();
    assert_eq!(buttons.len(), menu.len());
    for button in buttons.iter_mut() {
        button["labelMessage"] = json!({"key":"Choose"});
    }
    let mut choices = original["actions"].take();
    choices.as_array_mut().unwrap().reverse();
    assert_eq!(
        choices
            .as_array()
            .unwrap()
            .iter()
            .map(|v| &v["id"])
            .collect::<Vec<_>>(),
        buttons.iter().map(|v| &v["id"]).collect::<Vec<_>>()
    );
    displayed["actions"].take();
    assert_eq!(
        displayed, original,
        "other visible facts changed with the display menu"
    );
    assert_eq!(opened.view(Side::Runner), cold.view(Side::Runner));
    let terms = |game: &ManualMatch, options: &[Action]| {
        let mut question = Vec::new();
        game.write_decision(&mut question);
        let mut keys = std::collections::BTreeSet::new();
        for action in options {
            let mut bytes = Vec::new();
            game.write_offer(action, &mut bytes);
            assert!(keys.insert(bytes), "two labels authorized the same answer");
        }
        (question, keys)
    };
    assert_eq!(terms(&opened, menu), terms(&cold, &reversed));
    // The same slot now names another print and must settle differently.
    let settle = |i| {
        let mut played = cold.clone();
        played.apply(side, played.revision(), i).unwrap();
        let mut state = Vec::new();
        played.write_position(&mut state);
        state
    };
    assert_ne!(settle(0), settle(menu.len() - 1));
}

#[test]
fn pinned_naming_and_physical_target_recovery() {
    verify_group(include_str!("pinned.json"), 12);
}

#[test]
fn score_area_swaps_forfeits_and_triggered_choices() {
    verify_group(include_str!("scored.json"), 17);
}

#[test]
fn finish_the_active_play_after_a_nested_ability_or_destination() {
    verify_group(include_str!("unwinding.json"), 23);
}

#[test]
fn resume_access_reactions_and_parent_windows() {
    verify_group(include_str!("replies.json"), 25);
}

#[test]
fn distinguish_paid_break_and_pump() {
    verify_group(include_str!("activations.json"), 5);
}

#[test]
fn recover_prepaid_quotas_and_ice_destinations() {
    verify_group(include_str!("charges.json"), 10);
}

#[test]
fn resume_prevention_during_damage_access_and_tag_attempts() {
    // In 1160 On the Lam is hosted on Tech Trader. Each nonzero
    // prevention pays [trash] once, granting one credit before the
    // remaining damage, including a lethal hit (CR 1.19.4).
    verify_group(include_str!("protection.json"), 11);
}

#[test]
fn continue_saved_simultaneous_reactions() {
    verify_group(include_str!("simultaneous.json"), 20);
}

#[test]
fn resume_paid_runs_at_redirection_replacement_and_follow_up() {
    verify_group(include_str!("run-questions.json"), 19);
}

#[test]
fn continue_after_the_saved_target_bid_or_purchase() {
    verify_group(include_str!("routed.json"), 22);
}

#[test]
fn declarations_current_bids_and_required_archives_targets() {
    verify_group(include_str!("declarations.json"), 13);
}

#[test]
fn retain_encounter_triggers_bids_and_breaker_offers() {
    verify_group(include_str!("resumed-encounters.json"), 5);
}

#[test]
fn restore_the_public_server_and_type_before_target_selection() {
    verify_group(include_str!("bound-choices.json"), 3);
}

#[test]
fn funding_account_splits_after_access_activation_and_install() {
    verify_group(include_str!("funding.json"), 9);
}

#[test]
fn a_forced_encounter_returns_to_the_same_ice_after_a_checkpoint_and_delta() {
    use trace7_rules::run::Window;

    const SEED: &str = "nested-encounter";
    let mut board = snapshot::shell(&json!({"match": {"seed": SEED}}));
    board.side = Side::Runner;
    board.active = Side::Runner;
    board.phase = Phase::Action;
    board.runner.clicks = 4;
    board.turn = 1;
    board.serial = 2;
    board.manual_windows = [true; 2];
    let [inner, outer] = ["bandwidth", "konjin"].map(|name| {
        let mut ice = board.corp.deck.pop().unwrap();
        ice.id = id(name).unwrap();
        ice.rezzed = true;
        let uid = ice.uid;
        board.server_mut("hq").unwrap().ice.push(ice);
        uid
    });
    let mut game = ManualMatch::opened(board);
    let act = |game: &mut ManualMatch, action: Action| {
        let seat = game.trusted_game().side;
        let index = game.menu(seat).iter().position(|a| a == &action).unwrap();
        game.apply(seat, game.revision(), index).unwrap();
    };
    act(&mut game, Action::Run("hq".into()));
    for _ in 0..10 {
        if game.trusted_game().run.as_ref().unwrap().phase == Window::EncounterIce {
            break;
        }
        act(&mut game, Action::Continue);
    }
    act(&mut game, Action::Bid(0));
    act(&mut game, Action::Bid(1));
    act(&mut game, Action::Select(inner));
    let (mut game, frame) = reload(&game, SEED, "nested", 0, None);
    let run = game.trusted_game().run.as_ref().unwrap();
    assert_eq!(run.ice, Some(inner));
    let row = run.row_id(0).unwrap();
    act(&mut game, Action::Continue);
    let (mut game, _) = reload(&game, SEED, "nested", 1, Some(&frame));
    assert_eq!(
        game.trusted_game().run.as_ref().unwrap().row_id(0),
        Some(row)
    );
    act(&mut game, Action::Continue);
    let board = game.trusted_game();
    let run = board.run.as_ref().unwrap();
    assert_eq!(board.runner.tags, 1);
    assert_eq!(
        (run.ice, run.run_effects().encounters, run.passed),
        (Some(outer), 2, 0)
    );
    assert!(!run.forced_encounter());
    assert!(run.subs.is_empty());
}
