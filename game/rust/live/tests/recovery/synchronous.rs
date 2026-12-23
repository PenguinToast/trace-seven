//! tests/server/frozenPositions.test.ts:105. These saved inline rules
//! can settle or yield. Recover the actual active source and its remaining
//! instruction, leaving any payment or earlier effect committed.
use super::{
    Action, CASES, FIXTURES, Game, ManualMatch, Phase, Piece, Value, json, material, reload, same,
};
use std::collections::BTreeMap;
use trace7_archive::digest;
use trace7_rules::{Server, definition};

// These fixtures have no seat replay frames. Piles marked "board" link
// back to observable facts. Resolve the omniscient variant for this
// test-only inventory, keeping physical copies separate.
fn omni(v: &Value) -> &Value {
    if let Some(choices) = v["$v"].as_array() {
        let mut visible = choices
            .chunks_exact(2)
            .filter(|pair| pair[0].as_u64().unwrap() & 4 != 0);
        let choice = visible.next().unwrap();
        assert!(visible.next().is_none());
        &choice[1]
    } else {
        v
    }
}
fn load(
    index: usize,
    sample: &Value,
    candidate: Option<(usize, usize)>,
) -> (Game, u32, super::Aliases) {
    let s = &sample["settlement"];
    let root = &s["image"]["root"];
    let board = &s["facts"]["board"];
    let mut g = super::snapshot::shell(sample);
    g.pool_version = super::snapshot::pool(index, root["cardPoolVersion"].as_i64(), sample);
    g.next_remote = u16::try_from(root["installs"]["lastRemote"].as_u64().unwrap()).unwrap() + 1;
    let archive = s["image"]["pieces"].as_object().unwrap();
    let ids = archive
        .keys()
        .enumerate()
        .map(|(n, k)| (k.as_str(), n as u32))
        .collect::<BTreeMap<_, _>>();
    let mut filler = g.runner.identity.clone();
    let cards = archive
        .iter()
        .map(|(key, p)| {
            g.rotate(&mut filler);
            let counter = |k: &str| p["counters"][k].as_i64().unwrap_or_default();
            let piece: Piece = serde_json::from_value(json!({
                "uid": ids[key.as_str()],
                "handle": filler.handle,
                "id": p["id"],
                "host": p["host"].as_str().map(|h| ids[h]),
                "rezzed": p["rezzed"],
                "faceup": p["faceup"],
                "installed": p["installed"].as_i64().unwrap().max(0),
                "credits": counter("credit"),
                "advancement": counter("advancement"),
                "virus": counter("virus"),
                "agenda": counter("agenda"),
                "power": counter("power")
            }))
            .unwrap();
            (key.as_str(), piece)
        })
        .collect::<BTreeMap<_, _>>();
    let piece = |v: &Value| cards[omni(v).as_str().unwrap()].clone();
    let pile = |v: &Value| v.as_array().unwrap().iter().map(piece).collect::<Vec<_>>();
    for (side, p) in [("runner", &mut g.runner), ("corp", &mut g.corp)] {
        let raw = &root[side];
        let seat = &board[side];
        let zone = |name: &str| {
            if raw[name] == "board" {
                omni(&seat[name])
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| piece(&omni(p)["uid"]))
                    .collect()
            } else {
                pile(&raw[name])
            }
        };
        p.identity = piece(&raw["identity"]);
        p.hand = zone("hand");
        p.deck = zone("deck");
        p.scored = zone("scored");
        p.discard = zone("discard");
        let (hosted, resolving): (Vec<_>, Vec<_>) =
            zone("other").into_iter().partition(|p| p.host.is_some());
        p.resolving = resolving;
        g.hosted.extend(hosted);
        p.credits = seat["credits"].as_i64().unwrap().try_into().unwrap();
        p.clicks = seat["clicks"].as_i64().unwrap().try_into().unwrap();
        p.points = seat["points"].as_i64().unwrap().try_into().unwrap();
        p.core = raw["core"].as_i64().unwrap().try_into().unwrap();
    }
    // A set-aside Current is inert. Only an active play in the
    // resolving area can modify the first core damage of this turn.
    for (key, piece) in &cards {
        let saved = &archive[*key];
        if piece.id.card().has_subtype("current")
            && piece.faceup
            && saved["zone"] == "other"
            && saved["marks"]["playing"] == 1
            && saved["marks"]["resolving"] == 1
        {
            let owner = piece.id.card().side;
            assert!(g.player(owner).resolving.iter().any(|p| p.uid == piece.uid));
            assert!(g.current.is_none());
            g.current = Some(
                serde_json::from_value(json!({
                    "source":piece.uid, "owner":owner, "remove_on_expiry":false
                }))
                .unwrap(),
            );
        }
    }
    g.runner.tags = board["runner"]["tags"]
        .as_i64()
        .unwrap()
        .try_into()
        .unwrap();
    g.bad_pub = board["corp"]["badPub"]
        .as_i64()
        .unwrap()
        .try_into()
        .unwrap();
    g.rig = pile(&root["rig"]);
    g.servers = root["servers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| Server {
            id: s["id"].as_str().unwrap().into(),
            ice: pile(&s["ice"]),
            root: pile(&s["root"]),
        })
        .collect();
    g.serial = root["serial"].as_i64().unwrap().try_into().unwrap();
    g.turn = root["turn"].as_i64().unwrap().try_into().unwrap();
    g.goal = root["goal"].as_i64().unwrap().try_into().unwrap();
    g.random_index = root["randomIndex"].as_i64().unwrap().try_into().unwrap();
    g.active = serde_json::from_value(root["active"].clone()).unwrap();
    g.side = g.active;
    g.installed_hq = root["flags"]["installedHQ"].as_i64().is_some_and(|n| n > 0);
    g.manual_windows = [true; 2];
    let reference = &s["progress"];
    let uid = if let Some(key) = reference
        .get("p")
        .or_else(|| reference.get("announcedBy"))
        .and_then(|p| p["$piece"].as_str())
    {
        let p = &archive[key];
        if let Some(live) = p["uid"].as_str().filter(|uid| *uid != key) {
            // An event may refer to a transient copy of an installation.
            // Identity survives only when it shares both marks and counters.
            assert_eq!(p["marks"], live);
            assert_eq!(p["counters"], live);
            assert_eq!(p["id"], archive[live]["id"]);
            assert_eq!(p["installed"], archive[live]["installed"]);
            ids[live]
        } else {
            ids[key]
        }
    } else {
        let mut matches = cards
            .values()
            .filter(|p| p.id.name() == s["owner"]["card"].as_str().unwrap());
        let (slot, count) = candidate.unwrap_or((0, 1));
        assert_eq!(matches.clone().count(), count);
        let uid = matches.nth(slot).unwrap().uid;
        uid
    };
    g.bind(sample["match"]["seed"].as_str().unwrap(), ["starter"; 2])
        .unwrap();
    if let Some(run) = root.get("run").filter(|run| !run.is_null()) {
        let rows = run["subs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|sub| (sub["broken"] == true, sub["fired"] == true))
            .collect::<Vec<_>>();
        let route = json!({"run":[run["server"],run["position"],run["credits"]], "phase":run["phase"], "source":run["source"],
            "ice":run["ice"],"rows":rows,"successful":run["successful"],"stolen":run["stolen"]});
        let printed = run["subs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|sub| {
                let addr = &sub["instruction"];
                (addr[0].as_str().unwrap(), addr[1].as_i64().unwrap())
            })
            .collect::<Vec<_>>();
        super::instructions::restore_run(
            &mut g,
            sample["match"]["seed"].as_str().unwrap(),
            &route,
            &printed,
            |name| ids[name],
        );
    }
    let aliases = cards
        .iter()
        .map(|(key, p)| (g.handle(p), (*key).to_owned()))
        .collect();
    (g, uid, aliases)
}

/// Some isolated activities are captured between selecting a physical
/// target and applying its effect. Reopen only a selector that leaves the
/// authenticated material untouched. Keep all costs already paid.
fn selected(g: &mut Game, record: &Value, aliases: &super::Aliases) -> Action {
    let resume = &record["resume"];
    let Some(key) = resume["select"].as_str() else {
        return Action::Continue;
    };
    let index = record["index"].as_u64().unwrap() as usize;
    let progress = &FIXTURES[index]["settlement"]["progress"];
    let copy = progress[key]["$piece"]
        .as_str()
        .expect("committed physical target");
    let before = material(g);
    g.apply(Action::Continue).unwrap();
    same(&before, &material(g), "selector");
    g.generation = 0;
    let mut matches = g.actions().into_iter().filter(|action| {
        let uid = match action {
            Action::Select(uid) | Action::Runner(trace7_rules::runner::Choice::Pick(uid)) => *uid,
            _ => return false,
        };
        g.piece(uid)
            .is_some_and(|p| aliases.get(&g.handle(p)).map(String::as_str) == Some(copy))
    });
    let action = matches.next().expect("physical selection");
    assert!(matches.next().is_none(), "ambiguous physical selection");
    action
}

fn settle(mut g: Game, record: &Value, seed: &str, aliases: &super::Aliases) -> ManualMatch {
    if record["resume"]["run"] == true {
        assert!(g.run.is_some());
        g.phase = Phase::Run;
        g.passed = false;
        g.side = g.active.other();
    } else {
        g.phase = Phase::Response;
        g.passed = true;
    }
    let answer = selected(&mut g, record, aliases);
    let game = ManualMatch::opened(g);
    let key = format!("settle-{}", record["index"]);
    let (mut game, parent) = reload(&game, seed, &key, 0, None);
    let side = game.trusted_game().side;
    let advance = game.menu(side).iter().position(|a| *a == answer).unwrap();
    let mut expected = material(game.trusted_game());
    let already_trashed = [&game.trusted_game().corp, &game.trusted_game().runner]
        .into_iter()
        .flat_map(|p| p.discard.iter().map(|c| c.uid))
        .collect::<Vec<_>>();
    game.begin_recording();
    game.apply(side, game.revision(), advance).unwrap();
    for entry in &game.trusted_game().activity().events {
        if let trace7_rules::Occurrence::Trash { card, .. } = entry.fact {
            assert!(
                !already_trashed.contains(&card.uid),
                "duplicate trash after committed cost"
            );
        }
    }
    if let Some(stop) = record.get("stop") {
        use trace7_rules::{Occurrence, run::RunStop};
        let mut outcomes = game
            .trusted_game()
            .activity()
            .events
            .iter()
            .filter_map(|event| {
                let Occurrence::RunEnded {
                    successful,
                    stopped,
                    ice_ahead,
                    via,
                } = &event.fact
                else {
                    return None;
                };
                assert!(!successful);
                let (server, why) = stopped.as_ref().unwrap();
                assert_eq!(server, stop["server"].as_str().unwrap());
                assert_eq!(stop["iceAhead"], *ice_ahead);
                // Original probes with no announced cause record just a stop.
                // Native resolution can identify a public ice even in isolation.
                if stop["kind"] == "stop" && *why == RunStop::Ice {
                    let source = via.as_ref().unwrap();
                    assert_eq!(source.print.name(), record["owner"].as_str().unwrap());
                } else {
                    assert_eq!(stop["kind"], why.name());
                }
                if let Some(uid) = stop.get("sourceUid") {
                    let source = via.as_ref().unwrap();
                    let piece = game.trusted_game().piece(source.uid).unwrap();
                    assert_eq!(uid, &aliases[&game.trusted_game().handle(piece)]);
                    assert_eq!(stop["sourceId"], source.print.name());
                }
                Some(())
            });
        assert_eq!(outcomes.next(), Some(()));
        assert_eq!(outcomes.next(), None);
    }
    let (restored, _) = reload(&game, seed, &key, 1, Some(&parent));
    let after = restored.trusted_game();
    if let Some(next) = record["next"].as_array() {
        assert_eq!(json!([after.side, after.phase_name()]), json!(&next[..2]));
        assert!(!next[2].as_array().unwrap().is_empty());
        super::orders(&restored, aliases, &next[2]);
    } else {
        assert!(matches!(
            after.phase,
            Phase::Response | Phase::Action | Phase::End | Phase::Finished
        ));
    }
    expected
        .as_object_mut()
        .unwrap()
        .extend(record["delta"].as_object().unwrap().clone());
    same(&expected, &material(after), "after");
    restored
}

fn check(record: &Value) {
    if let Some(n) = record["resume"]["sources"].as_u64() {
        // Some board-wide instructions have no physical source reference.
        // Test every matching copy against the same exact consequences.
        assert!(n > 1);
        for candidate in 0..n as usize {
            check_source(record, Some((candidate, n as usize)));
        }
    } else {
        check_source(record, None);
    }
}

fn check_source(record: &Value, candidate: Option<(usize, usize)>) {
    let index = record["index"].as_u64().unwrap() as usize;
    let expected = &CASES[index];
    let sample = &FIXTURES[index];
    let seed = sample["match"]["seed"].as_str().unwrap();
    let (mut g, uid, aliases) = load(index, sample, candidate);
    let name = record["owner"].as_str().unwrap();
    let activity = &sample["settlement"];
    if let Some(mechanic) = name.strip_prefix('@') {
        assert_eq!(activity["owner"]["mechanic"], mechanic);
    } else {
        assert_eq!(activity["owner"]["card"], name);
    }
    assert_eq!(expected["ids"], json!([format!("settle:{name}")]));
    assert_eq!(expected["expected"], json!({"settled": record["receipt"]}));
    assert!(
        !record["delta"].as_object().unwrap().is_empty()
            || record.get("next").is_some()
            || record.get("stop").is_some()
    );
    let before = material(&g);
    let mut rows = before.as_object().unwrap().iter().collect::<Vec<_>>();
    rows.sort_by_key(|row| row.0);
    assert_eq!(
        record["initial"],
        digest(&serde_json::to_vec(&rows).unwrap()),
        "initial"
    );
    let physical = g.piece(uid).unwrap().id;
    let print = if name.starts_with('@') {
        for field in ["print", "searchId"] {
            if let Some(id) = activity["progress"][field].as_str() {
                assert_eq!(physical.name(), id);
            }
        }
        physical
    } else {
        super::id(name).unwrap()
    };
    if physical != print {
        // When a double-sided card is trashed its physical front is in
        // the discard but the back owns the interrupted instruction.
        assert!(definition(print).unwrap().modifiers.iter().any(|modifier|matches!(modifier,trace7_rules::cards::Modifier::FrontPrint(front) if *front==physical.name())));
    }
    let route = &record["resume"];
    if let Some(data) = route.get("committed") {
        let payment: super::committed::Commitment = serde_json::from_value(data.clone()).unwrap();
        let tasks = payment.tasks(&mut g, uid, &sample["settlement"], &aliases);
        let staged = super::instructions::pending(g, seed, tasks);
        settle(staged, record, seed, &aliases);
        return;
    }
    let def = definition(print).unwrap();
    let completed = route["completed"].as_u64().unwrap() as usize;
    // Reconstruct only the unresolved suffix, exactly once. In particular
    // do not re-pay an ability or put a trashed source back into play.
    let triggered;
    let captured;
    let body;
    let instructions = if let Some(resume) = route.get("instruction") {
        let instruction: super::instructions::Body =
            serde_json::from_value(resume.clone()).unwrap();
        body = instruction.effects(&g, uid, None);
        &body[..]
    } else if let Some(event) = route.get("event") {
        let event = serde_json::from_value(event.clone()).unwrap();
        triggered = trace7_rules::cards::effects(print, event).collect::<Vec<_>>();
        triggered.as_slice()
    } else if let Some(counter) = route["counter"].as_str() {
        let progress = &sample["settlement"]["progress"];
        let amount = progress
            .get("n")
            .or_else(|| progress.get("amount"))
            .or_else(|| progress.get("count"))
            .unwrap();
        let amount: i16 = amount.as_i64().unwrap().try_into().unwrap();
        let owner = print.card().side;
        let piece = g
            .player(owner)
            .discard
            .iter()
            .find(|p| p.uid == uid)
            .expect("already trashed");
        assert_eq!((piece.credits, piece.power, piece.advancement), (0, 0, 0));
        let mut counters = g.ability_counters(piece);
        match counter {
            "virus" => counters.physical_viruses = amount,
            "credits" => counters.credits = amount,
            "power" => counters.power = amount,
            "advancement" => counters.advancement = amount,
            _ => panic!("unknown captured counter"),
        }
        let [ability] = def.abilities else {
            panic!("ambiguous cash-out")
        };
        captured = [ability.cash_out_effect(counters).expect("cash-out effect")];
        &captured
    } else if let Some(id) = route["ability"].as_u64() {
        def.ability(id as usize).unwrap().effects()
    } else {
        assert_eq!(route["play"], true);
        def.play
    };
    assert!(completed < instructions.len());
    let mut remaining = &instructions[completed..];
    if let Some(yes) = route["accepted"].as_bool() {
        use trace7_rules::cards::{CorpEffect::SelectCards, Effect, Selection, behavior::Decision};
        // The original payment and any effects it triggered have already
        // happened. Read the printed continuation without paying again.
        assert!(
            g.player(print.card().side)
                .discard
                .iter()
                .any(|p| p.uid == uid)
        );
        remaining = match *remaining {
            [Effect::Resolve(event)] => {
                let mut preview = g.clone();
                let side = print.card().side;
                preview
                    .ask(side, side, uid, Effect::Resolve(event))
                    .unwrap();
                let Decision::Choose(choice) = preview.decision_for(uid, event).unwrap() else {
                    panic!("not a binary instruction");
                };
                let steps = choice.branch(yes).instructions().unwrap();
                let [Effect::TrashSelf | Effect::TrashSourceAsCost, tail @ ..] = steps else {
                    panic!("expected a paid trash");
                };
                tail
            }
            // Selection::OfferRootSwap becomes SwapRoot on acceptance,
            // scheduled before the source pays its trash cost.
            [Effect::Corp(SelectCards(Selection::OfferRootSwap))] if yes => {
                &[Effect::Corp(SelectCards(Selection::SwapRoot(None)))]
            }
            _ => panic!("unexpected paid instruction"),
        };
    }
    assert!(!remaining.is_empty());
    if matches!(
        remaining,
        [trace7_rules::Effect::Runner(
            trace7_rules::cards::RunnerEffect::ClearRunCredits
        )]
    ) {
        let source = g
            .rig
            .iter()
            .find(|p| p.uid == uid)
            .expect("run credit source is installed");
        let mut state = json!(g.runner_state);
        state["run_credit_source"] = json!([uid, source.handle]);
        g.runner_state = serde_json::from_value(state).unwrap();
    }
    g.effects(print.card().side, uid, remaining).unwrap();
    settle(g, record, seed, &aliases);
}

fn verify_settlements(data: &str, expected: usize) {
    let records: Vec<Value> = serde_json::from_str(data).unwrap();
    assert_eq!(records.len(), expected);
    let mut seen = std::collections::HashSet::new();
    for record in &records {
        let index = record["index"].as_u64().unwrap() as usize;
        assert!(seen.insert(index));
        eprintln!(
            "frozen position {index} {} from {}",
            record["owner"], CASES[index]["source"]
        );
        check(record);
    }
}

#[test]
fn restore_inline_during_a_run() {
    verify_settlements(include_str!("running.json"), 15);
}

#[test]
fn restore_first_question() {
    verify_settlements(include_str!("yielding.json"), 46);
}

#[test]
fn resume_inline() {
    verify_settlements(include_str!("synchronous.json"), 52);
}

#[test]
fn settle_trashed_sources() {
    verify_settlements(include_str!("cashouts.json"), 7);
}

// Two early inline probes kept only a cost or a card, without a board.
// Their receipts hash the fields after the resumed rule has completed.
#[test]
fn apply_committed_rez_discount() {
    let saved = &FIXTURES[482]["settlement"];
    let name = saved["owner"]["card"].as_str().unwrap();
    assert_eq!(CASES[482]["ids"], json!([format!("settle:{name}")]));
    let cost = saved["progress"]["cost"].as_i64().unwrap() as i16;
    let printed = definition(super::id(name).unwrap()).unwrap();
    let Some(trace7_rules::cards::rez::Cost::Forfeit {
        discount: Some(reduce),
        ..
    }) = printed.rez_cost
    else {
        panic!("missing forfeit discount")
    };
    let fields = digest(&serde_json::to_vec(&[cost]).unwrap());
    assert_eq!(
        CASES[482]["expected"],
        json!({"settled": &fields[..22], "result": reduce.price(cost)})
    );
}

#[test]
fn zero_purchase_preserves_installed_upgrade() {
    let saved = &FIXTURES[483]["settlement"];
    let amount = saved["progress"]["amount"].as_i64().unwrap() as i16;
    let key = saved["progress"]["p"]["$piece"].as_str().unwrap();
    let raw = &saved["image"]["pieces"][key];
    let name = raw["id"].as_str().unwrap();
    assert_eq!(CASES[483]["ids"], json!([format!("settle:{name}")]));
    assert_eq!(saved["owner"]["card"], name);
    let deck = |identity, name| trace7_rules::Deck {
        identity: super::id(identity).unwrap(),
        copies: vec![super::id(name).unwrap(); 12],
        format: "starter".into(),
    };
    let mut g = Game::new(
        "settlement",
        [
            deck("the_syndicate_profit_over_principle", name),
            deck("the_catalyst_convention_breaker", "sure_gamble"),
        ],
    )
    .unwrap();
    let mut card = g.corp.hand.pop().unwrap();
    card.installed = raw["installed"].as_u64().unwrap().try_into().unwrap();
    card.rezzed = raw["rezzed"].as_bool().unwrap();
    card.faceup = raw["faceup"].as_bool().unwrap();
    let uid = card.uid;
    let site = raw["server"].as_str().unwrap();
    g.servers
        .iter_mut()
        .find(|s| s.id == site)
        .unwrap()
        .root
        .push(card.clone());
    let (rule, budget) = trace7_rules::corp_extra::orders::amount(&g, uid).unwrap();
    assert!((0..=(rule.limit)(budget)).contains(&amount));
    let quote = (rule.quote)(budget, amount);
    assert_eq!(quote.pay, Some(0));
    g.effects(trace7_rules::Side::Corp, uid, &quote.then)
        .unwrap();
    let initial = g.corp.credits;
    let restored = settle(
        g,
        &json!({"index":483,"delta":{}}),
        "settlement",
        &super::Aliases::new(),
    );
    let after = restored.trusted_game();
    assert_eq!(after.corp.credits, initial);
    let kept = after
        .server(site)
        .unwrap()
        .root
        .iter()
        .find(|p| p.uid == uid)
        .unwrap();
    assert_eq!(kept, &card);
    assert_eq!(kept.power, 0);
    let card = kept;
    let fields = json!([
        amount,
        [
            key,
            name,
            card.rezzed,
            card.faceup,
            raw["zone"],
            null,
            {"power": card.power},
            raw["marks"]
        ]
    ]);
    assert_eq!(
        CASES[483]["expected"]["settled"],
        &digest(&serde_json::to_vec(&fields).unwrap())[..22]
    );
}

#[test]
fn accepted_costs() {
    verify_settlements(include_str!("accepted.json"), 14);
}

#[test]
fn resume_paid_amounts_and_targets() {
    verify_settlements(include_str!("obligations.json"), 33);
}

#[test]
fn resume_printed_payouts() {
    verify_settlements(include_str!("calculated.json"), 6);
}

#[test]
fn outstanding_instructions() {
    verify_settlements(include_str!("suffixes.json"), 59);
}

#[test]
fn settle_after_payments_reactions_and_run_stops() {
    verify_settlements(include_str!("effects.json"), 55);
}
