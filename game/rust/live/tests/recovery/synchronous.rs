//! tests/server/frozenPositions.test.ts:105. These saved inline rules
//! can settle or yield. Recover the actual active source and its remaining
//! instruction, leaving any payment or earlier effect committed.
#[path = "synchronous/steps.rs"]
mod steps;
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
    let mut cards = archive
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
    // A draw batch reserves a contiguous block of handles. Restore
    // that block in draw order so the picker cannot include an older copy.
    if let Some(drawn) = s["progress"]["drawn"].as_array() {
        for card in drawn {
            let key = card["$piece"].as_str().unwrap();
            g.rotate(cards.get_mut(key).unwrap());
        }
    }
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
        (p.removed, p.resolving) = resolving.into_iter().partition(|piece| {
            let (_, saved) = archive.iter().nth(piece.uid as usize).unwrap();
            saved["marks"]["removed"] == 1
        });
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
            super::snapshot::activate_current(&mut g, piece);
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
    g.this_turn.installed_hq = root["flags"]["installedHQ"].as_i64().is_some_and(|n| n > 0);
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
    } else if s["owner"]["mechanic"] == "opening" {
        g.corp.identity.uid
    } else if let Some(group) = reference["group"].as_array() {
        ids[group.first().unwrap()["$piece"].as_str().unwrap()]
    } else {
        let mut matches = cards
            .values()
            .filter(|p| p.id.name() == s["owner"]["card"].as_str().unwrap());
        let (slot, count) = candidate.unwrap_or((0, 1));
        assert_eq!(matches.clone().count(), count);
        matches.nth(slot).unwrap().uid
    };
    g.bind(sample["match"]["seed"].as_str().unwrap(), ["starter"; 2])
        .unwrap();
    if let Some(run) = root.get("run").filter(|run| !run.is_null()) {
        let rows = run["subs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|sub| (sub["status"] == "broken", sub["status"] == "fired"))
            .collect::<Vec<_>>();
        let mut route = json!({"run":[run["server"],run["position"],run["credits"]], "phase":run["phase"], "source":run["source"],
            "ice":run["ice"],"rows":rows,"successful":run["successful"],"stolen":run["stolen"]});
        let mut grants = vec![];
        let printed = run["subs"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, sub)| {
                use super::instructions::Address;
                let addr = &sub["instruction"];
                let print = addr[0].as_str().unwrap();
                if let Some(n) = addr[1].as_i64() {
                    return Address::Printed(print, n);
                }
                if addr[1] == "printed" {
                    // Variable-length repeated printed rows share one
                    // template. Check all addresses before ordinal binding.
                    assert!(
                        run["subs"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .all(|s| s["instruction"] == *addr)
                    );
                    return Address::Printed(print, i as i64 + 1);
                }
                let by = if print == "granted" {
                    assert_eq!(addr[1], "end-run");
                    let [source] = run["persistent"].as_array().unwrap().as_slice() else {
                        panic!("ambiguous row source")
                    };
                    let key = source.as_str().unwrap();
                    let live = archive[key]["uid"].as_str().unwrap();
                    let copy = g.piece(ids[live]).expect("persistent source");
                    assert_eq!(copy.id, cards[key].id);
                    assert!(matches!(
                        trace7_rules::definition(copy.id)
                            .unwrap()
                            .granted
                            .unwrap()
                            .instruction,
                        trace7_rules::cards::ice::Subroutine::EndRun
                    ));
                    grants.push(json!({"Other":[copy.uid,copy.id]}));
                    copy.id
                } else {
                    assert_eq!(addr[1], "granted");
                    let by = trace7_rules::id(print).unwrap();
                    assert!(
                        run["beforeSubs"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|sub| sub["$subroutine"] == *addr)
                    );
                    grants.push(json!({"Prefix":[ids[run["ice"].as_str().unwrap()],1,by]}));
                    by
                };
                Address::Granted(by)
            })
            .collect::<Vec<_>>();
        // The previous ice's inactive rows can still be present at the
        // approach of the exchanged ice. Only the new approach is live.
        let printed = if index == 1699 {
            // Leave No Trace has just derezzed the final target. The TS
            // record retains its fired row for display after the run ends.
            assert_eq!(run["phase"], "run-end");
            assert_eq!(run["ended"], true);
            let ice = g.piece(ids[run["ice"].as_str().unwrap()]).unwrap();
            assert!(!ice.rezzed);
            assert_eq!(
                printed,
                [super::instructions::Address::Printed(ice.id.name(), 1)]
            );
            assert_eq!(rows, [(false, true)]);
            route["rows"] = json!([]);
            Vec::new()
        } else if index == 552 {
            assert_eq!(run["phase"], "approach-ice");
            assert_eq!(
                g.piece(ids[run["ice"].as_str().unwrap()])
                    .unwrap()
                    .id
                    .name(),
                "palisade"
            );
            assert_eq!(
                printed,
                [super::instructions::Address::Printed("tatu_bola", 1)]
            );
            assert_eq!(rows, [(false, false)]);
            route["rows"] = json!([]);
            Vec::new()
        } else {
            printed
        };
        // A live rig grant is already regenerated by the native encounter.
        // Keep the physical address in the expected printed layout once.
        if index == 553 {
            assert_eq!(grants.len(), 1);
            assert!(
                g.rig
                    .iter()
                    .any(|p| p.id.name() == "stick_and_poke" && p.faceup)
            );
            grants.clear();
        }
        if !grants.is_empty() {
            route["grants"] = json!(grants);
        }
        super::instructions::restore_run(
            &mut g,
            sample["match"]["seed"].as_str().unwrap(),
            &route,
            &printed,
            |name| ids[name],
        );
        for (row, saved) in g
            .run
            .as_mut()
            .unwrap()
            .subs
            .iter_mut()
            .zip(run["subs"].as_array().unwrap())
        {
            if let Some(by) = saved["by"].as_str() {
                row.by = Some(ids[by])
            }
        }
        for (key, count) in run["boosts"].as_object().into_iter().flatten() {
            if let Some((name, ice)) = key
                .strip_prefix("type:")
                .and_then(|tail| tail.split_once(':'))
            {
                assert_eq!(count, 1);
                let mut origins = g.rig.iter().filter(|p| {
                    let (source, _) = ids.iter().find(|(_, uid)| **uid == p.uid).unwrap();
                    archive[*source]["marks"]["painted"] == 1
                });
                let origin = trace7_rules::Source::from(origins.next().unwrap());
                assert!(origins.next().is_none());
                g.run.as_mut().unwrap().added_types.push((
                    origin,
                    ids[ice],
                    name.to_owned().into(),
                ));
            }
        }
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
fn selected(g: &mut Game, record: &Value, aliases: &super::Aliases, original: &Value) -> Action {
    let resume = &record["resume"];
    let Some(key) = resume["select"].as_str() else {
        return Action::Continue;
    };
    let index = record["index"].as_u64().unwrap() as usize;
    let progress = &FIXTURES[index]["settlement"]["progress"];
    let copy = progress[key]["$piece"]
        .as_str()
        .expect("committed physical target");
    // A paid release task holds its detached physical cards until the
    // picker is reached. Compare the pickup with the original full inventory.
    let before = if resume["step"] == "DetachedOffer" {
        original.clone()
    } else {
        material(g)
    };
    if resume["step"] != "ProgramSwap" {
        g.apply(Action::Continue).unwrap();
    }
    same(&before, &material(g), "selector");
    g.generation = 0;
    let mut matches = g.actions().into_iter().filter(|action| {
        let uid = match action {
            Action::Select(uid) | Action::Runner(trace7_rules::runner::Choice::Pick(uid)) => *uid,
            Action::Install {
                uid,
                server: Some(site),
                cost: 0,
            } if resume["install"] == *site => *uid,
            _ => return false,
        };
        g.piece(uid)
            .is_some_and(|p| aliases.get(&g.handle(p)).map(String::as_str) == Some(copy))
    });
    let action = matches.next().expect("physical selection");
    assert!(matches.next().is_none(), "ambiguous physical selection");
    action
}

#[derive(serde::Deserialize)]
enum RunFact {
    Bypassed {
        ice: String,
        print: String,
    },
    ExtraAccess(usize),
    Weaken {
        ice: String,
        amount: i16,
    },
    Returned {
        source: String,
        ice: String,
    },
    Subtype {
        source: String,
        ice: String,
        name: String,
        previous: Option<String>,
    },
    Boost {
        source: String,
        amount: i16,
    },
    Break {
        source: String,
        ice: String,
        row: usize,
    },
}

// An interrupted instruction can change a run without changing any pile
// or balance. Check its ordered activity before dropping the frame and
// the corresponding authoritative state after reading it back.
fn verify_run_fact(
    fact: &Value,
    before_access: usize,
    prior: &[(bool, bool, Option<trace7_rules::Uid>)],
    live: &Game,
    after: &Game,
    aliases: &super::Aliases,
) {
    use trace7_rules::{
        Occurrence,
        run::{self, Window},
    };
    let current = after.run.as_ref().expect("ongoing run");
    let journal = &live.activity().events;
    match serde_json::from_value::<RunFact>(fact.clone()).unwrap() {
        RunFact::Bypassed { ice, print } => {
            let hits = journal
                .iter()
                .filter_map(|e| {
                    if let Occurrence::Bypassed { ice, public, .. } = &e.fact {
                        assert!(*public);
                        Some(ice)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            let [target] = hits.as_slice() else {
                panic!("expected one bypass")
            };
            assert_eq!(target.print.name(), print);
            assert_eq!(current.bypassed, Some(target.uid));
            let piece = after.piece(target.uid).unwrap();
            assert_eq!(aliases[&after.handle(piece)], ice);
            assert_eq!(current.phase, Window::Displaced);
        }
        RunFact::Subtype {
            source,
            ice,
            name,
            previous,
        } => {
            let target = current.ice.unwrap();
            let card = after.piece(target).unwrap();
            assert_eq!(aliases[&after.handle(card)], ice);
            assert!(after.ice_has_type(card, &name));
            let grants = journal
                .iter()
                .filter_map(|e| {
                    if let Occurrence::EncounterSubtype { ice, subtype } = &e.fact {
                        Some((ice.uid, subtype))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            assert_eq!(grants, [(target, &name)]);
            assert!(current.added_types.iter().any(|(declaration, uid, value)| {
                *uid == target
                    && *value == name
                    && aliases[&after.handle(after.piece(declaration.uid).unwrap())] == source
            }));
            if let Some(existing) = previous {
                assert!(after.ice_has_type(card, &existing))
            }
        }
        RunFact::Weaken { ice, amount } => {
            let target = current.ice.unwrap();
            assert_eq!(aliases[&after.handle(after.piece(target).unwrap())], ice);
            assert_eq!(json!(current)["weakened"], amount);
            assert!(amount > 0);
        }
        RunFact::Returned { source, ice } => {
            let target = current.ice.unwrap();
            let card = after.piece(target).unwrap();
            assert_eq!(aliases[&after.handle(card)], ice);
            assert!(!card.rezzed);
            assert_eq!(current.phase, Window::Displaced);
            let mut returns = journal.iter().filter_map(|e| match e.fact {
                Occurrence::Returned {
                    card,
                    hand: Some(hand),
                    ..
                } => Some((card, hand)),
                _ => None,
            });
            let (before, returned) = returns.next().expect("breaker returned to grip");
            assert!(returns.next().is_none());
            assert_eq!(before.uid, returned.uid);
            assert_eq!(aliases[&after.public_handle(before.handle)], source);
            assert!(
                after
                    .runner
                    .hand
                    .iter()
                    .any(|p| p.uid == returned.uid && p.handle == returned.handle)
            );
        }
        RunFact::Boost { source, amount } => {
            let hits = journal
                .iter()
                .filter_map(|e| {
                    if let Occurrence::Boost {
                        source,
                        ice,
                        from,
                        to,
                        ..
                    } = &e.fact
                    {
                        Some((source, ice, from, to))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            let [(boosted, ice, from, to)] = hits.as_slice() else {
                panic!("expected one boost")
            };
            assert_eq!(current.ice, Some(ice.uid));
            assert_eq!(
                aliases[&after.handle(after.piece(boosted.uid).unwrap())],
                source
            );
            assert_eq!(**to - **from, amount);
            assert_eq!(run::strength(after, boosted.uid), Some(**to));
        }
        RunFact::Break { source, ice, row } => {
            let hits = journal
                .iter()
                .filter_map(|e| {
                    if let Occurrence::Broken {
                        source,
                        ice,
                        indices,
                        ..
                    } = &e.fact
                    {
                        Some((source.uid, ice.uid, indices))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            let [(tool, target, indices)] = hits.as_slice() else {
                panic!("expected one break")
            };
            assert_eq!(indices.as_slice(), [row]);
            assert_eq!(current.ice, Some(*target));
            assert_eq!(aliases[&after.handle(after.piece(*tool).unwrap())], source);
            assert_eq!(aliases[&after.handle(after.piece(*target).unwrap())], ice);
            let status = &current.subs[row];
            assert!(status.broken);
            assert_eq!(status.by, Some(*tool));
            for (i, (prev, next)) in prior.iter().zip(&current.subs).enumerate() {
                if i != row {
                    assert_eq!(*prev, (next.broken, next.fired, next.by))
                }
            }
        }
        RunFact::ExtraAccess(n) => {
            let extra = journal
                .iter()
                .filter_map(|e| {
                    if let Occurrence::ExtraAccess(n) = e.fact {
                        Some(n)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            assert_eq!(extra, [n]);
            assert_eq!(run::remaining(after), before_access + n);
        }
    }
}

#[test]
fn settle_board_disclosures_and_costs() {
    verify_settlements(include_str!("disclosures.json"), 9);
}

#[derive(serde::Deserialize)]
enum Settlement {
    TurnBoost {
        target: String,
        amount: i16,
    },
    SuccessCopy(String),
    Strength {
        source: String,
        ice: String,
        amount: i16,
    },
    Hosted {
        source: String,
        target: String,
    },
    RemoveProgram {
        source: String,
        target: String,
    },
    ReturnProgram {
        source: String,
        target: String,
    },
    DenyTitle(String),
    Power {
        copy: String,
        amount: i16,
    },
    PreventedHit {
        source: String,
        count: usize,
    },
    FreeSteal {
        source: String,
        title: String,
    },
    LeaseExpired {
        source: String,
        server: String,
    },
    RunDenied {
        ice: String,
        server: String,
    },
    NoRezzedTargets(Vec<String>),
    CompletedModes(String),
    DelayedTrash {
        source: String,
        target: String,
    },
    NoAgenda,
    ScoreLock {
        target: String,
    },
    ProtectedRows {
        ice: String,
    },
    ArchivesRevealed,
    Look {
        print: String,
    },
    Facedown(Vec<String>),
    TooFew(usize),
    Remaining {
        source: String,
        count: i16,
    },
    Flipped {
        source: String,
    },
    Removed {
        copy: String,
    },
    Disclosed {
        copy: String,
        print: String,
        from: String,
    },
    GripStrength {
        copy: String,
        amount: i16,
    },
}

fn verify_settlement(
    record: &Value,
    live: &Game,
    after: &Game,
    aliases: &super::Aliases,
    seed: &str,
) {
    use trace7_rules::{Effect, Location, Occurrence, Side};
    let sample = &FIXTURES[record["index"].as_u64().unwrap() as usize]["settlement"];
    let find = |copy: &str| {
        let uid = sample["image"]["pieces"]
            .as_object()
            .unwrap()
            .keys()
            .position(|name| name == copy)
            .unwrap() as u32;
        after.piece(uid).expect("physical copy")
    };
    // Exercise the persisted obligation at its actual later boundary.
    let later = |source: &str, effect: Effect| {
        let card = find(source);
        let task = trace7_rules::effects::Task::Apply {
            owner: card.id.card().side,
            source: card.uid,
            subject: None,
            event: None,
            sibling: None,
            effect,
        };
        let mut g = super::instructions::pending(after.clone(), seed, vec![task]);
        g.phase = Phase::Response;
        g.side = g.active;
        g.passed = true;
        g.apply(Action::Continue).unwrap();
        g
    };
    match serde_json::from_value::<Settlement>(record["settlement"].clone()).unwrap() {
        Settlement::TurnBoost { target, amount } => {
            let uid = find(&target).uid;
            assert_eq!(
                json!(after.runner_state)["turn_strength"],
                json!([[uid, amount]])
            );
        }
        Settlement::SuccessCopy(copy) => {
            let source = find(&copy);
            assert_eq!(
                json!(after.run.as_ref().unwrap())["deferred"],
                json!([source.uid])
            );
            let g = later(
                &copy,
                Effect::Runner(trace7_rules::cards::RunnerEffect::ShuffleCopy),
            );
            assert!(
                g.actions()
                    .contains(&Action::Runner(trace7_rules::runner::Choice::Pick(
                        source.uid
                    )))
            );
        }
        Settlement::Strength {
            source,
            ice,
            amount,
        } => {
            let id = find(&ice).uid;
            let p = find(&source);
            let run = after.run.as_ref().unwrap();
            assert_eq!(
                run.run_effects().ice_boosts,
                [(after.handle(p), p.id, id, amount)]
            );
            let mut baseline = after.clone();
            baseline
                .run
                .as_mut()
                .unwrap()
                .fixture_effects()
                .ice_strength
                .clear();
            assert_eq!(
                trace7_rules::run::strength(after, id).unwrap(),
                trace7_rules::run::strength(&baseline, id).unwrap() + amount
            );
        }
        Settlement::Hosted { source, target } => {
            let p = find(&target);
            let host = find(&source);
            assert_eq!(p.host, Some(host.uid));
            assert!(p.faceup && !p.rezzed);
            assert!(live.activity().events.iter().any(|e|matches!(e.fact,Occurrence::HostedFaceup{card,host:h} if card.uid==p.uid && h.uid==host.uid)));
        }
        Settlement::RemoveProgram { source, target } => {
            let uid = find(&target).uid;
            let mut g = later(
                &source,
                Effect::RunnerPile(trace7_rules::cards::selection::RunnerPile::ExpiringInstall),
            );
            if !g.runner.removed.iter().any(|p| p.uid == uid) {
                g.apply(Action::Select(uid)).unwrap();
            }
            assert!(g.runner.removed.iter().any(|p| p.uid == uid));
            assert!(!g.rig.iter().any(|p| p.uid == uid));
        }
        Settlement::ReturnProgram { source, target } => {
            let uid = find(&target).uid;
            let g = later(
                &source,
                Effect::Runner(trace7_rules::cards::RunnerEffect::ReturnRunProgram),
            );
            assert_eq!(g.runner.deck.last().unwrap().uid, uid);
            assert!(!g.rig.iter().any(|p| p.uid == uid));
        }
        Settlement::DenyTitle(source) => {
            let p = find(&source);
            assert!(after.cannot_steal(p, &after.steal_taxes(p)));
            let mut next = after.clone();
            next.serial += 1;
            assert!(!next.cannot_steal(p, &next.steal_taxes(p)));
        }

        Settlement::Power { copy, amount } => {
            let p = find(&copy);
            assert_eq!(p.power, amount);
            assert!(after.rig.iter().any(|q| q.uid == p.uid));
        }
        Settlement::PreventedHit { source, count } => {
            let events = live
                .activity()
                .events
                .iter()
                .filter_map(|x| match &x.fact {
                    Occurrence::DamagePrevented(r) => Some((r.card.uid, r.prevented, r.remaining)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(events, [(find(&source).uid, count, 0)]);
        }
        Settlement::FreeSteal { source, title } => {
            let waivers = &after.run.as_ref().unwrap().run_effects().free_steals;
            assert_eq!(waivers.len(), 1);
            assert_eq!(waivers[0].0.name(), title);
            assert_eq!(waivers[0].1.uid, find(&source).uid);
        }
        Settlement::LeaseExpired { source, server } => {
            assert!(after.corp.scored.iter().any(|p| p.uid == find(&source).uid));
            assert!(after.server(&server).unwrap().ice.iter().all(|p| !p.rezzed));
        }
        Settlement::RunDenied { ice, server } => {
            assert!(
                after
                    .server(&server)
                    .unwrap()
                    .ice
                    .iter()
                    .any(|p| p.uid == find(&ice).uid && p.rezzed)
            );
            assert!(after.run.is_none());
            assert!(
                !live
                    .activity()
                    .events
                    .iter()
                    .any(|e| matches!(e.fact, Occurrence::RunStarted { .. }))
            );
        }
        Settlement::NoRezzedTargets(remaining) => {
            for copy in remaining {
                assert!(!find(&copy).rezzed)
            }
            assert!(after.prompt.is_none());
        }
        Settlement::CompletedModes(copy) => {
            assert!(after.corp.scored.iter().any(|p| p.uid == find(&copy).uid));
            assert!(after.prompt.is_none());
        }
        Settlement::DelayedTrash { source, target } => {
            let delays = json!(after.run.as_ref().unwrap());
            let rows = delays["trash_on_end"].as_array().unwrap();
            let source = find(&source).uid;
            let target = find(&target).uid;
            assert_eq!(
                rows.iter()
                    .filter(|item| item["source"] == source && item["target"] == target)
                    .count(),
                1
            );
        }
        Settlement::NoAgenda => {
            // A resumed optional return has no targets in either pile.
            // The original draw stands without a synthetic decline.
            assert!(
                after
                    .corp
                    .discard
                    .iter()
                    .chain(&after.corp.hand)
                    .all(|p| p.id.card().kind != trace7_rules::Kind::Agenda)
            );
            assert_eq!(after.side, trace7_rules::Side::Corp);
            assert_eq!(after.phase, trace7_rules::Phase::Action);
            assert!(after.prompt.is_none());
        }
        Settlement::ScoreLock { target } => assert_eq!(
            after.scoring_lock(find(&target).uid).unwrap().target,
            Some(find(&target).uid)
        ),
        Settlement::ProtectedRows { ice } => {
            let r = after.run.as_ref().unwrap();
            assert_eq!(r.ice, Some(find(&ice).uid));
            assert_eq!(r.subs.len(), 3);
            let limits = after.break_limits(
                after
                    .rig
                    .iter()
                    .find(|p| p.id.card().has_subtype("icebreaker"))
                    .unwrap()
                    .uid,
            );
            assert_eq!(limits.printed, 0);
            assert!(limits.total > 0);
        }
        Settlement::ArchivesRevealed => assert!(after.corp.discard.iter().all(|p| p.faceup)),
        Settlement::Look { print } => {
            let events = live
                .activity()
                .events
                .iter()
                .filter_map(|e| match &e.fact {
                    Occurrence::Look {
                        side,
                        deck,
                        ids,
                        public_count,
                        ..
                    } => Some((*side, *deck, ids.clone(), *public_count)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(
                events,
                [(
                    Side::Runner,
                    Side::Corp,
                    vec![super::id(&print).unwrap()],
                    true
                )]
            );
        }
        Settlement::Facedown(copies) => {
            assert_eq!(after.rig.len(), copies.len());
            for copy in copies {
                assert!(!find(&copy).faceup)
            }
        }
        Settlement::TooFew(n) => assert!(after.runner.hand.len() < n),
        Settlement::Remaining { source, count } => assert_eq!(find(&source).credits, count),
        Settlement::Flipped { source } => assert_eq!(find(&source).face, 1),
        Settlement::Removed { copy } => {
            let p = find(&copy);
            let seat = after.player(p.id.card().side);
            assert_eq!(
                seat.removed.iter().filter(|card| card.uid == p.uid).count(),
                1
            );
            assert!(seat.resolving.iter().all(|card| card.uid != p.uid));
        }
        Settlement::Disclosed { copy, print, from } => {
            let p = find(&copy);
            assert_eq!(aliases[&after.handle(p)], copy);
            assert_eq!(p.id.name(), print);
            let (actor, location) = match from.as_str() {
                "hand" => {
                    assert!(after.corp.hand.iter().any(|q| q.uid == p.uid));
                    (Side::Corp, Location::Hand)
                }
                "installed" => {
                    assert!(p.runner_seen && !p.rezzed);
                    (Side::Runner, Location::Installed(None))
                }
                _ => panic!("unsupported disclosure"),
            };
            let seen = live
                .activity()
                .events
                .iter()
                .filter_map(|e| match &e.fact {
                    Occurrence::Reveal {
                        side, ids, from, ..
                    } => Some((*side, ids.clone(), from.clone())),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(seen, [(actor, vec![p.id], Some(location))]);
        }
        Settlement::GripStrength { copy, amount } => {
            let p = find(&copy);
            let run = json!(after.run.as_ref().unwrap());
            assert_eq!(run["breaks"]["grip_boosts"], json!([[p.uid, amount]]));
        }
    }
}

fn settle(g: Game, record: &Value, seed: &str, aliases: &super::Aliases) -> ManualMatch {
    let before = material(&g);
    settle_after(g, record, seed, aliases, before)
}

fn settle_after(
    mut g: Game,
    record: &Value,
    seed: &str,
    aliases: &super::Aliases,
    mut expected: Value,
) -> ManualMatch {
    if record["resume"]["run"] == true {
        assert!(g.run.is_some());
        g.phase = Phase::Run;
        g.passed = false;
        // The fixture pass hands priority to the player finishing the
        // paid activation, even in an encounter on the Corp turn.
        g.side = match record["resume"]["committed"].as_str() {
            Some("PaidPump" | "PaidInteraction" | "PaidInterface") => trace7_rules::Side::Corp,
            _ => g.active.other(),
        };
    } else if record["resume"]["step"] != "ProgramSwap" {
        g.phase = Phase::Response;
        g.passed = true;
    }
    let answer = if record["resume"]["step"] == "EnterOnAccess" {
        // Breach is an automatic boundary with no pass option. An inert
        // declined prompt advances the queue without redirecting the outer run.
        let seat = g.side;
        g.ask(
            seat,
            seat,
            g.player(seat).identity.uid,
            trace7_rules::Effect::OptionalDraw(0),
        )
        .unwrap();
        Action::Answer(false)
    } else if record["resume"]["interface"] == true {
        let index = record["index"].as_u64().unwrap() as usize;
        let data = &FIXTURES[index]["settlement"];
        let key = data["progress"]["p"]["$piece"].as_str().unwrap();
        let uid = data["image"]["pieces"]
            .as_object()
            .unwrap()
            .keys()
            .position(|s| s == key)
            .unwrap() as u32;
        let r = g.run.as_mut().unwrap();
        let amount = data["image"]["root"]["run"]["boosts"][key]
            .as_i64()
            .unwrap();
        assert_eq!(data["progress"]["tax"], 1);
        let mut body = json!(r);
        body["boosts"] = json!([[uid, amount]]);
        *r = serde_json::from_value(body).unwrap();
        g.side = trace7_rules::Side::Runner;
        Action::Encounter(trace7_rules::run::Choice::Interface(uid))
    } else {
        selected(&mut g, record, aliases, &expected)
    };
    let game = ManualMatch::opened(g);
    let key = format!("settle-{}", record["index"]);
    let (mut game, parent) = reload(&game, seed, &key, 0, None);
    let side = game.trusted_game().side;
    let advance = game.menu(side).iter().position(|a| *a == answer).unwrap();
    let before_access = trace7_rules::run::remaining(game.trusted_game());
    let prior = game
        .trusted_game()
        .run
        .iter()
        .flat_map(|run| run.subs.iter().map(|s| (s.broken, s.fired, s.by)))
        .collect::<Vec<_>>();
    let starting_top = game.trusted_game().corp.deck.first().map(|p| p.uid);
    let already_trashed = [&game.trusted_game().corp, &game.trusted_game().runner]
        .into_iter()
        .flat_map(|p| p.discard.iter().map(|c| c.uid))
        .collect::<Vec<_>>();
    game.begin_recording();
    game.apply(side, game.revision(), advance).unwrap();
    if record["resume"]["settleGroup"] == true {
        let seat = game.trusted_game().side;
        let choices = game.menu(seat);
        assert_eq!(choices.len(), 2);
        assert!(choices.iter().all(|a|matches!(a,Action::Select(uid) if game.trusted_game().piece(*uid).unwrap().id.name()=="echo")));
        game.apply(seat, game.revision(), 0).unwrap();
    }
    if record["resume"]["emptyBreach"] == true {
        let seat = game.trusted_game().side;
        let menu = game.menu(seat);
        assert_eq!(menu.len(), 2);
        let cards = &game.trusted_game().corp.discard;
        assert_eq!(cards.len(), menu.len());
        for card in cards {
            assert!(
                menu.contains(&Action::Encounter(trace7_rules::run::Choice::Archives(
                    card.uid
                )))
            );
        }
    }
    if record["resume"]["accept"] == true {
        let seat = game.trusted_game().side;
        let choice = game
            .menu(seat)
            .iter()
            .position(|a| *a == Action::Answer(true))
            .unwrap();
        game.apply(seat, game.revision(), choice).unwrap();
    }
    if record["resume"]["passStart"] == true {
        for _ in 0..4 {
            let phase = game.trusted_game().phase;
            if phase == Phase::Action {
                break;
            }
            assert!(matches!(phase, Phase::Start | Phase::Response));
            let seat = game.trusted_game().side;
            assert_eq!(game.menu(seat), &[Action::Continue]);
            game.apply(seat, game.revision(), 0).unwrap();
        }
    }
    for entry in &game.trusted_game().activity().events {
        if let trace7_rules::Occurrence::Trash { card, .. } = entry.fact {
            assert!(
                !already_trashed.contains(&card.uid),
                "duplicate trash after committed cost"
            );
        }
    }
    if record["resume"]["launch"] == true {
        use trace7_rules::run::Window;
        // Reach the recorded movement decision through the native paid
        // windows. A sole target is unambiguous. One fixture crosses an
        // additional optional rez, for which the reviewed line passes.
        let mut decline = record["resume"].get("declineRez");
        for _ in 0..6 {
            let g = game.trusted_game();
            let seat = g.side;
            let options = game.menu(seat);
            match options {
                [Action::Runner(trace7_rules::runner::Choice::Run(_))] => {}
                [Action::Continue]
                    if g.run.as_ref().is_some_and(|r| {
                        matches!(
                            r.phase,
                            Window::Initiation | Window::ApproachIce | Window::Movement
                        )
                    }) => {}
                [Action::Rez { uid, cost }, Action::Continue]
                    if seat == trace7_rules::Side::Corp
                        && g.run
                            .as_ref()
                            .is_some_and(|r| r.phase == Window::Initiation) =>
                {
                    let quote = decline.take().expect("unexpected optional rez");
                    assert_eq!(quote["id"], g.piece(*uid).unwrap().id.name());
                    assert_eq!(quote["cost"], *cost);
                    game.apply(seat, game.revision(), 1).unwrap();
                    continue;
                }
                _ => break,
            }
            game.apply(seat, game.revision(), 0).unwrap();
        }
        assert!(decline.is_none());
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
    if record.get("settlement").is_some() {
        verify_settlement(record, game.trusted_game(), after, aliases, seed);
    }
    if let Some(fact) = record.get("runFact") {
        verify_run_fact(
            fact,
            before_access,
            &prior,
            game.trusted_game(),
            after,
            aliases,
        );
    }
    if let Some(next) = record["next"].as_array() {
        assert_eq!(json!([after.side, after.phase_name()]), json!(&next[..2]));
        assert!(!next[2].as_array().unwrap().is_empty());
        if let Some(draw) = record["openingDraw"].as_str() {
            // The new hand handle is not the handle of the hidden top card.
            let uid = starting_top.unwrap();
            let card = after.corp.hand.iter().find(|q| q.uid == uid).unwrap();
            let mut names = aliases.clone();
            assert!(names.insert(after.handle(card), draw.to_owned()).is_none());
            super::orders(&restored, &names, &next[2]);
        } else {
            super::orders(&restored, aliases, &next[2]);
        }
    } else if record["resume"]["emptyBreach"] == true {
        let r = after.run.as_ref().unwrap();
        assert!(r.is_interruption());
        assert_eq!(r.server, "archives");
        assert_eq!(after.phase, Phase::Run);
    } else if record["resume"]["run"] == true && record.get("runFact").is_some() {
        assert_eq!(after.phase, Phase::Run);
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
    let mut actual = material(after);
    if record["resume"]["offRun"] == true {
        let r = after.run.as_ref().unwrap();
        assert!(r.is_interruption());
        actual["run"] = json!([r.server, r.position, r.credits]);
    }
    same(&expected, &actual, "after");
    restored
}

/// A TS fixture cursor counts committed components. Income and its draw or
/// publicity can already be separated by a saved interruption. Preserve a
/// whole unstarted instruction so that its native reaction timing still runs.
pub(super) fn remaining(
    instructions: &[trace7_rules::Effect],
    mut completed: usize,
) -> Vec<trace7_rules::Effect> {
    use trace7_rules::Effect;

    let mut pending = Vec::new();
    for &effect in instructions {
        if completed == 0 {
            pending.push(effect);
            continue;
        }
        completed -= 1;
        if let Effect::GainTogether {
            cards, publicity, ..
        } = effect
        {
            // The income is already in the saved pool. Only the uncommitted
            // components can run, without firing a second income reaction.
            if cards > 0 {
                if completed > 0 {
                    completed -= 1;
                } else {
                    pending.push(Effect::Draw(cards.try_into().expect("legacy draw count")));
                }
            }
            if publicity > 0 {
                if completed > 0 {
                    completed -= 1;
                } else {
                    pending.push(Effect::BadPublicity(publicity));
                }
            }
        }
    }
    assert_eq!(completed, 0, "cursor beyond printed instruction");
    assert!(!pending.is_empty(), "no pending instruction");
    pending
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
            || record.get("runFact").is_some()
            || record.get("settlement").is_some()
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
    if physical != print && record["resume"]["committed"] == "PaidInteraction" {
        let grants = g
            .rig
            .iter()
            .filter(|p| p.id == print && p.host == Some(uid) && p.faceup);
        assert_eq!(grants.count(), 1);
    } else if physical != print {
        // When a double-sided card is trashed its physical front is in
        // the discard but the back owns the interrupted instruction.
        assert!(definition(print).unwrap().modifiers.iter().any(|modifier|matches!(modifier,trace7_rules::cards::Modifier::FrontPrint(front) if *front==physical.name())));
    }
    let route = &record["resume"];
    if route["interface"] == true {
        settle(g, record, seed, &aliases);
        return;
    }
    if let Some(data) = route.get("step") {
        let step: steps::Step = serde_json::from_value(data.clone()).unwrap();
        let tasks = step.tasks(&mut g, uid, activity);
        let staged = super::instructions::pending(g, seed, tasks);
        settle_after(staged, record, seed, &aliases, before);
        return;
    }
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
            .or_else(|| progress.get("max"))
            .unwrap();
        let amount: i16 = amount.as_i64().unwrap().try_into().unwrap();
        captured = [super::instructions::cash_out(&g, uid, counter, amount)];
        &captured
    } else if let Some(id) = route["ability"].as_u64() {
        def.ability(id as usize).unwrap().effects()
    } else {
        assert_eq!(route["play"], true);
        def.play
    };
    let pending = remaining(instructions, completed);
    let mut remaining = pending.as_slice();
    let decision;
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
                decision = preview.decision_for(uid, event).unwrap();
                let Decision::Choose(choice) = &decision else {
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

#[test]
fn restore_paid_encounter_and_access_effects() {
    verify_settlements(include_str!("runfacts.json"), 18);
}

#[test]
fn reach_the_pending_menu_without_repaying_the_opening_cost() {
    verify_settlements(include_str!("menus.json"), 12);
}

#[test]
fn settle_encounter_abilities_after_payment_or_trash() {
    verify_settlements(include_str!("paid-interactions.json"), 9);
}

#[test]
fn settle_interrupted_opening_and_run_reactions() {
    verify_settlements(include_str!("settle-resumes.json"), 4);
}

#[test]
fn restore_private_target_and_run_options() {
    verify_settlements(include_str!("settle-picks.json"), 17);
}

#[test]
fn settle_legal_paid_reactions_and_reverse_installations() {
    verify_settlements(include_str!("settle-decisions.json"), 13);
}

#[test]
fn retain_paid_targets_and_settle_material_once() {
    verify_settlements(include_str!("settle-material.json"), 16);
}

#[test]
fn resume_committed_interfaces_releases_and_targeted_access() {
    verify_settlements(include_str!("settle-continuations.json"), 8);
}

#[test]
fn settle_passives_knowledge_and_draw_conditions() {
    verify_settlements(include_str!("settle-reactions.json"), 11);
}

#[test]
fn stop_when_the_final_target_or_remaining_cost_is_gone() {
    verify_settlements(include_str!("settle-guards.json"), 6);
}

#[test]
fn continue_detached_choices_purchases_and_waivers_after_costs() {
    verify_settlements(include_str!("settle-obligations.json"), 9);
}

#[test]
fn restore_run_and_turn_obligations_for_the_physical_target() {
    verify_settlements(include_str!("settle-delayed.json"), 6);
}
