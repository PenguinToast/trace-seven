mod counters;
mod crew;
mod journal;
mod outcome;
mod payments;
mod removal;
mod selective;
mod transactions;
mod wagers;

use super::super::{SIDES, board, events::Slots, fixed_game, perspective};
use super::*;
use trace7_live::manual::Binding;

fn submit(game: &mut ManualMatch, action: trace7_live::manual::Action) -> [Value; 2] {
    submit_as(game, action, "choice")
}

fn submit_as(
    game: &mut ManualMatch,
    action: trace7_live::manual::Action,
    kind: &str,
) -> [Value; 2] {
    use crate::native::matches::selective::binding;
    use trace7_live::manual::Activity;

    let actor = game.trusted_game().side;
    let index = game
        .menu(actor)
        .iter()
        .position(|a| *a == action)
        .unwrap_or_else(|| panic!("expected {action:?} in {:?}", game.menu(actor)));
    let slots = Slots::capture(game);
    game.begin_recording();
    game.apply(actor, game.revision(), index).unwrap();
    let current = {
        let mut events = Events::capture(game);
        events.bind_slots(&slots);
        SIDES.map(|viewer| {
            let mut view = board::view(game, viewer);
            events.project(game, viewer, actor, kind, &mut view);
            view
        })
    };
    let at = binding(game);
    let (_, frame) = at
        .save_step(game, game.trusted_game().activity(), None)
        .unwrap();
    let (restored, activity) = at.resume_step::<Activity>(&frame).unwrap();
    *game = restored;
    let mut events = Events::derive(game, &activity);
    events.bind_slots(&slots);
    SIDES.map(|viewer| {
        let mut v = board::view(game, viewer);
        events.project(game, viewer, actor, kind, &mut v);
        for field in ["events", "logCount", "resources", "boardReceipts"] {
            assert_eq!(v[field], current[viewer as usize][field], "{field}");
        }
        v
    })
}

#[test]
fn puzzle_hands_are_placed_without_drawing() {
    let game = ManualMatch::from_puzzle(&json!({
        "id":"placement","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"hand":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5}
    }))
    .unwrap();
    assert_eq!(game.trusted_game().corp.hand.len(), 1);
    let mut views = SIDES.map(|viewer| board::view(&game, viewer));
    let opening = Events::capture(&game);
    for (viewer, view) in SIDES.into_iter().zip(&mut views) {
        opening.project(&game, viewer, Side::Corp, "opening", view);
        for key in ["log", "events"] {
            assert!(
                view[key].as_array().is_none_or(Vec::is_empty),
                "unexpected {key}: {}",
                view[key]
            );
        }
    }
}

#[test]
fn opening_to_rd_access_masks_discard_and_card_across_priority_passes() {
    use super::super::receipts::Anchors;
    let mut game = fixed_game("private-archives", "starter");
    let mut anchors: [Anchors; 2] = Default::default();
    let mut start = [None, None];
    let mut discarded = [false; 2];
    let mut previous = SIDES.map(|viewer| board::view(&game, viewer));
    let mut logs = SIDES.map(|_| Vec::new());
    let mut observed = None;
    let opening = Events::capture(&game);
    for viewer in SIDES {
        let i = viewer as usize;
        opening.project(&game, viewer, Side::Corp, "opening", &mut previous[i]);
        logs[i].extend_from_slice(previous[i]["log"].as_array().unwrap());
        let deal = previous[i]["events"].as_array().unwrap();
        assert_eq!(deal.len(), 2);
        for (draw, side) in deal.iter().zip(SIDES) {
            assert_eq!(draw["kind"], "draw");
            assert_eq!(draw["side"], json!(side));
            assert_eq!(draw["count"], 5);
        }
    }
    for _ in 0..50 {
        let actor = game.trusted_game().side;
        let acting = game.acting_view(actor).unwrap();
        let menu = acting["actions"].as_array().unwrap();
        let pick = menu
            .iter()
            .position(|a| {
                matches!(a["kind"].as_str(), Some("keep" | "continue"))
                    || (actor == Side::Corp && a["kind"] == "credit")
                    || (a["kind"] == "run" && a["server"] == "rd")
            })
            .unwrap_or(0);
        let kind = menu[pick]["kind"].as_str().unwrap();
        let slots = Slots::capture(&game);
        game.begin_recording();
        game.apply(actor, game.revision(), pick).unwrap();
        // Recreate visibility from the authenticated game, with only
        // the unobservable activity of this resolution recorded alongside it.
        let binding = Binding {
            key: &[1; 32],
            id: "rd",
            seed: "private-archives",
            formats: ["starter"; 2],
            step: game.revision() as u32,
        };
        let (_, frame) = binding
            .save_step(&game, game.trusted_game().activity(), None)
            .unwrap();
        let (restored, activity) = binding
            .read_step::<trace7_live::manual::Activity>(&frame)
            .unwrap();
        let mut events = Events::derive(&restored, &activity);
        events.bind_slots(&slots);
        events.offsets(&previous);
        events.anchors = std::mem::take(&mut anchors);
        let mut next = SIDES.map(|viewer| board::view(&restored, viewer));
        for viewer in SIDES {
            let i = viewer as usize;
            let projection = events.project(&restored, viewer, actor, kind, &mut next[i]);
            anchors[i] = projection.anchors;
            let rows = next[i]["events"].as_array().unwrap();
            for (j, event) in rows.iter().enumerate() {
                if event["kind"] == "transfer" {
                    assert_eq!(event["from"], "hand");
                    assert_eq!(event["destination"], "discard");
                    assert_eq!(event["handUid"].is_string(), viewer == Side::Corp);
                    assert_eq!(event["offset"], 1);
                    assert_eq!(rows[j + 1]["kind"], "discard");
                    assert_eq!(rows[j + 1]["at"], event["at"].as_u64().unwrap() + 1);
                    discarded[i] = true;
                }
                if event.get("start").is_some() {
                    start[i] = Some(event["eventId"].as_str().unwrap().to_owned());
                }
                if event["kind"] == "successfulRun" {
                    assert_eq!(
                        event["outcome"],
                        json!({"kind":"success","server":"rd","iceAhead":0})
                    );
                    assert_eq!(
                        event["cause"],
                        json!({"kind":"event","event":start[i].as_ref().unwrap()})
                    );
                }
            }
            logs[i].extend_from_slice(next[i]["log"].as_array().unwrap());
            assert_eq!(next[i]["logCount"], logs[i].len());
            let count = previous[i]["eventCount"].as_u64().unwrap()
                + next[i]["events"].as_array().unwrap().len() as u64;
            assert_eq!(next[i]["eventCount"], count);
            if kind == "credit" {
                assert_eq!(next[i]["resources"][0]["owner"], next[i]["logCount"]);
                assert_eq!(next[i]["receipts"], true);
            }
        }
        previous = next;
        if previous[1]["phase"] == "access" {
            observed = Some(super::super::timeline::test_views(
                &restored, events, actor, kind, &previous,
            ));
            break;
        }
    }
    assert_eq!(discarded, [true; 2]);
    let common = [
        "Corp draws 5 cards",
        "Runner draws 5 cards",
        "Corp keeps their hand",
        "Runner keeps their hand",
        "Turn 1 · Corp",
        "Corp draws 1 card",
        "Corp gains 1 credit",
        "Corp gains 1 credit",
        "Corp gains 1 credit",
        "Corp discards 1",
        "Turn 1 · Runner",
        "Runner runs R&D",
        "Successful run on R&D",
    ];
    assert_eq!(logs[1].pop().unwrap(), "Access Urtica Cipher");
    let [public, full] = observed.unwrap();
    assert_eq!(public["logCount"], previous[0]["logCount"]);
    assert_eq!(full["logCount"], previous[1]["logCount"]);
    assert_eq!(
        public["eventCount"].as_u64().unwrap() + 1,
        full["eventCount"]
    );
    assert_eq!(
        full["log"].as_array().unwrap().last().unwrap(),
        "Access Urtica Cipher"
    );
    for hidden in [&previous[0], &public] {
        assert!(
            hidden["events"]
                .as_array()
                .unwrap()
                .iter()
                .all(|e| e.get("access").is_none())
        );
    }
    for seen in [&previous[1], &full] {
        let access = &seen["events"].as_array().unwrap().last().unwrap()["access"];
        assert_eq!(
            access,
            &json!({"id":"urtica_cipher","from":"rd","index":1,"total":1})
        );
    }
    for log in logs {
        assert_eq!(log, common);
    }
}

#[test]
fn completed_accesses_keep_their_own_origin_and_audience_across_identical_prints() {
    use trace7_live::manual::{Activity, Cause, Origin, Rule, id};
    let game = fixed_game("access-history", "starter");
    let g = game.trusted_game();
    let print = id("hedge_fund").unwrap();
    let card = |i: usize| Source {
        print,
        ..Source::from(&g.corp.hand[i])
    };
    let mut boards = SIDES.map(|side| board::view(&game, side));
    let mut activity = Activity::default();
    for (i, (from, index, total, public)) in [
        ("hq", 1, Some(1), true),
        ("rd", 1, Some(2), false),
        ("rd", 2, Some(2), true),
        ("archives", 1, None, true),
    ]
    .into_iter()
    .enumerate()
    {
        activity.events.push(JournalEntry {
            id: trace7_rules::EventId::from_raw(i as u64 + 1),
            origin: Origin {
                public_slot: false,
                face: 0,
                invocation: i as u64 + 1,
                cause: Cause::Rule(Rule::Access),
            },
            parent: None,
            fact: Fact::Accessed {
                origin: None,
                bottom: false,
                card: card(i),
                direct: false,
                from: from.into(),
                index,
                total,
                public,
            },
        });
    }
    activity.events.push(JournalEntry {
        id: trace7_rules::EventId::from_raw(5),
        origin: Origin {
            public_slot: false,
            face: 0,
            invocation: 5,
            cause: Cause::Rule(Rule::Access),
        },
        parent: None,
        fact: Fact::RemainingArchives {
            cards: vec![card(0), card(1)],
            index: 2,
        },
    });
    let events = Events::derive(&game, &activity);
    for viewer in SIDES {
        events.project(
            &game,
            viewer,
            Side::Runner,
            "continue",
            &mut boards[viewer as usize],
        );
    }
    let [public, omni] =
        super::super::timeline::test_views(&game, events, Side::Runner, "continue", &boards);
    for (view, private) in [
        (&boards[0], false),
        (&boards[1], true),
        (&public, false),
        (&omni, true),
    ] {
        let entries = view["events"].as_array().unwrap();
        let next = 1 + usize::from(private);
        assert_eq!(entries.len(), next + 3);
        assert_eq!(
            entries[0]["access"],
            json!({"id":"hedge_fund","from":"hq","index":1,"total":1})
        );
        assert_eq!(
            entries[next]["access"],
            json!({"id":"hedge_fund","from":"rd","index":2,"total":2})
        );
        assert_eq!(
            entries[next + 1]["access"],
            json!({"id":"hedge_fund","from":"archives","index":1})
        );
        assert!(entries[next + 2].get("access").is_none());
        for i in [0, next, next + 1] {
            assert_eq!(view["log"][i], "Access Hedge Fund");
            assert_eq!(view["logMessages"][i]["side"], "runner");
        }
        assert_eq!(
            view["log"][next + 2],
            "Access 2 remaining cards in Archives"
        );
    }
    for view in [&boards[1], &omni] {
        assert_eq!(
            view["events"][1]["access"],
            json!({"id":"hedge_fund","from":"rd","index":1,"total":2})
        );
    }
}

#[test]
fn campaign_last_payment_binds_its_draw_and_trash_before_the_compulsory_draw() {
    use trace7_live::manual::Action;
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"payout","target":{"kind":"points"},"side":"corp","active":"runner","clicks":0,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund","hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","root":[{"id":"nico_campaign","rezzed":true,"counters":{"credit":3}}]}]
    })).unwrap();
    game.set_priority([true; 2], false, false);
    let mut prior = SIDES.map(|side| board::view(&game, side));
    let uid = prior[0]["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "remote1")
        .unwrap()["root"][0]["uid"]
        .clone();
    let mut captions = Vec::new();
    let mut gain = None;
    for _ in 0..18 {
        let actor = game.trusted_game().side;
        let Some(i) = game
            .menu(actor)
            .iter()
            .position(|a| matches!(a, Action::EndTurn | Action::Continue))
        else {
            break;
        };
        let slots = Slots::capture(&game);
        game.begin_recording();
        game.apply(actor, game.revision(), i).unwrap();
        let binding = Binding {
            key: &[7; 32],
            id: "payout",
            seed: "puzzle/payout",
            formats: ["puzzle"; 2],
            step: game.revision() as u32,
        };
        let (_, frame) = binding
            .save_step(&game, game.trusted_game().activity(), None)
            .unwrap();
        let (restored, activity) = binding
            .read_step::<trace7_live::manual::Activity>(&frame)
            .unwrap();
        let mut boards = SIDES.map(|side| board::view(&restored, side));
        let mut events = Events::derive(&restored, &activity);
        events.bind_slots(&slots);
        events.offsets(&prior);
        for side in SIDES {
            events.project(&restored, side, actor, "pass", &mut boards[side as usize]);
        }
        let view = perspective::project(&boards, "public").unwrap();
        for line in view["logMessages"].as_array().unwrap() {
            captions.push(line["raw"].clone());
            if line["cause"]["id"] == "nico_campaign" {
                assert_eq!(line["action"]["uid"], uid);
                let action = gain.get_or_insert_with(|| line["action"].clone());
                assert_eq!(line["action"], *action);
            }
        }
        if let Some(rows) = view["resources"].as_array() {
            let rows = rows
                .iter()
                .filter(|r| r["sourceId"] == "nico_campaign")
                .collect::<Vec<_>>();
            if !rows.is_empty() {
                assert_eq!(rows.len(), 2);
                assert_eq!(rows[0]["kind"], "storedCredits");
                assert_eq!(rows[0]["bankUid"], uid);
                assert_eq!(rows[0]["amount"], -3);
                assert_eq!(rows[1]["kind"], "credits");
                assert_eq!(rows[1]["sourceUid"], uid);
                assert_eq!(rows[1]["amount"], 3);
                assert_eq!(rows[0]["owner"], rows[1]["owner"]);
                assert_eq!(rows[0]["cause"], rows[1]["cause"]);
                assert_eq!(rows[0]["cause"]["kind"], "event");
            }
        }
        let mut compact = playback::compact(view.clone()).unwrap();
        playback::messages::expand(&mut compact).unwrap();
        for k in ["logMessages", "log", "events", "resources"] {
            assert_eq!(compact[k], view[k]);
        }
        if captions
            .last()
            .is_some_and(|text| text == "Corp draws 1 card")
        {
            assert!(gain.is_some());
            assert!(captions.ends_with(&[
                json!("Corp gains 3 credits · Nico Campaign"),
                json!("Trashed Nico Campaign"),
                json!("Corp draws 1 card · Nico Campaign"),
                json!("Corp draws 1 card")
            ]));
            return;
        }
        prior = boards;
    }
    panic!("did not reach the first compulsory draw: {captions:?}");
}

#[test]
fn a_rez_and_derez_in_one_decision_have_separate_receipts_even_if_the_board_is_unchanged() {
    use trace7_live::manual::{Activity, Cause, Origin, Rule};
    let game = ManualMatch::from_puzzle(&json!({
        "id":"activation","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","root":["nico_campaign"]}]
    }))
    .unwrap();
    let p = &game.trusted_game().server("remote1").unwrap().root[0];
    let card = Source::from(p);
    let mut after = SIDES.map(|side| board::view(&game, side));
    let origin = Origin {
        public_slot: false,
        face: 0,
        invocation: 1,
        cause: Cause::Rule(Rule::Action),
    };
    let history = Activity {
        break_activations: Vec::new(),
        clicks: vec![],
        modifiers: vec![],
        events: vec![
            JournalEntry {
                id: trace7_rules::EventId::from_raw(1),
                parent: None,
                origin,
                fact: Fact::Rezzed { card, paid: 2 },
            },
            JournalEntry {
                id: trace7_rules::EventId::from_raw(2),
                parent: Some(trace7_rules::EventId::from_raw(1)),
                origin,
                fact: Fact::Derezzed {
                    card,
                    by: Side::Corp,
                    lock: None,
                },
            },
        ],
    };
    let events = Events::derive(&game, &history);
    for side in SIDES {
        let view = &mut after[side as usize];
        events.project(&game, side, Side::Corp, "rez", view);
        assert_eq!(view["boardReceipts"][0]["kind"], "rez");
        assert_eq!(view["boardReceipts"][1]["kind"], "derez");
        assert_eq!(
            view["boardReceipts"][0]["uid"],
            game.trusted_game().journal_handle(card)
        );
        assert_eq!(
            view["boardReceipts"][1]["event"],
            view["events"][1]["eventId"]
        );
        assert_eq!(
            view["events"][1]["cause"],
            json!({"kind":"event","event":view["events"][0]["eventId"]})
        );
        assert_eq!(
            view["logMessages"][0]["message"]["args"]["credits"],
            json!({"key":"{n} credits","args":{"n":2}})
        );
        let mut compressed = playback::compact(view.clone()).unwrap();
        playback::messages::expand(&mut compressed).unwrap();
        assert_eq!(compressed["log"], view["log"]);
    }
}

// An installed facedown card has a physical slot even when only its
// controller can name the activation. A hand slot is never an account.
fn private_installation() -> ManualMatch {
    ManualMatch::from_puzzle(&json!({
        "id":"concealed-origin","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"hand":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","root":[{"id":"nico_campaign","rezzed":false}]}]
    }))
    .unwrap()
}

#[test]
fn repeated_effects_share_only_their_own_disclosure_and_local_links() {
    use trace7_live::manual::{Activity, Cause, Origin};
    let game = private_installation();
    let piece = &game.trusted_game().server("remote1").unwrap().root[0];
    let drawn = Source::from(&game.trusted_game().corp.hand[0]);
    let card = Source {
        uid: piece.uid,
        print: piece.id,
        handle: piece.handle,
    };
    let mut boards = SIDES.map(|side| board::view(&game, side));
    let mut prior = boards.clone();
    for (i, board) in prior.iter_mut().enumerate() {
        board["eventCount"] = (i * 30 + 7).into();
        board["logCount"] = (i * 50 + 12).into();
    }
    let mut activity = Activity::default();
    for invocation in [8901001, 8901002] {
        let origin = Origin {
            public_slot: false,
            face: 0,
            invocation,
            cause: Cause::Card(card),
        };
        activity.events.push(JournalEntry {
            id: trace7_rules::EventId::from_raw(invocation * 2),
            parent: None,
            origin,
            fact: Fact::Credits(Transaction {
                side: Side::Corp,
                pool: Pool::Credits,
                delta: 1,
                loss: false,
                purpose: None,
            }),
        });
        activity.events.push(JournalEntry {
            id: trace7_rules::EventId::from_raw(invocation * 2 + 1),
            parent: Some(trace7_rules::EventId::from_raw(invocation * 2)),
            origin,
            fact: Fact::Draw {
                side: Side::Corp,
                cards: vec![drawn],
            },
        });
    }
    let mut events = Events::derive(&game, &activity);
    events.offsets(&prior);
    for viewer in SIDES {
        let i = viewer as usize;
        events.project(&game, viewer, Side::Corp, "choice", &mut boards[i]);
        let view = &boards[i];
        for n in 0..2 {
            assert_eq!(view["resources"][n]["owner"], i * 50 + 13 + n * 2);
            assert_eq!(
                view["resources"][n]["cause"]["event"],
                view["events"][n * 2]["eventId"]
            );
        }
        assert_eq!(view["events"][1]["kind"], "draw");
        if viewer == Side::Corp {
            let first = &view["events"][0]["action"];
            assert!(first["key"].is_string());
            assert_eq!(&view["events"][1]["action"], first);
            assert_ne!(&view["events"][2]["action"], first);
            assert_eq!(first["uid"], game.trusted_game().handle(piece));
        } else {
            let hidden = json!({"kind":"hidden"});
            for event in view["events"].as_array().unwrap() {
                assert_eq!(event["cause"], hidden);
                assert!(event.get("action").is_none());
                assert!(event.get("source").is_none());
            }
            for key in ["events", "log", "logMessages", "resources"] {
                let text = view[key].to_string();
                for secret in [
                    card.print.name(),
                    card.print.card().title.as_str(),
                    &game.trusted_game().handle(piece),
                    "8901001",
                    "8901002",
                ] {
                    assert!(!text.contains(secret), "{key} exposed {secret}");
                }
            }
        }
    }
}

#[test]
fn adjacent_unrelated_bank_loss_and_income_have_distinct_owners() {
    use trace7_live::manual::{Activity, Cause, Origin, Rule};
    let game = fixed_game("independent-income", "starter");
    let card = Source::from(&game.trusted_game().corp.hand[0]);
    let mut boards = SIDES.map(|side| board::view(&game, side));
    let origin = Origin {
        public_slot: false,
        face: 0,
        invocation: 1,
        cause: Cause::Rule(Rule::Action),
    };
    let activity = Activity {
        break_activations: Vec::new(),
        clicks: vec![],
        modifiers: vec![],
        events: vec![
            JournalEntry {
                id: trace7_rules::EventId::from_raw(2),
                parent: None,
                origin,
                fact: Fact::Counter {
                    purpose: None,
                    card,
                    kind: CounterKind::Credits,
                    delta: -2,
                    remaining: 1,
                },
            },
            JournalEntry {
                id: trace7_rules::EventId::from_raw(3),
                parent: Some(trace7_rules::EventId::from_raw(2)),
                origin,
                fact: Fact::Credits(Transaction {
                    side: Side::Corp,
                    pool: Pool::Credits,
                    delta: 2,
                    loss: false,
                    purpose: None,
                }),
            },
        ],
    };
    let events = Events::derive(&game, &activity);
    for (side, view) in SIDES.into_iter().zip(&mut boards) {
        events.project(&game, side, Side::Corp, "play", view);
        let rows = view["resources"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_ne!(rows[0]["owner"], rows[1]["owner"]);
    }
}

#[test]
fn hosted_payment_has_one_debit_and_no_private_bank_identity() {
    use trace7_live::manual::{Activity, Cause, Origin, Rule};
    let game = private_installation();
    let g = game.trusted_game();
    for (piece, installed) in [
        (&g.server("remote1").unwrap().root[0], true),
        (&g.corp.hand[0], false),
    ] {
        let card = Source::from(piece);
        let mut boards = SIDES.map(|side| board::view(&game, side));
        let origin = Origin {
            public_slot: false,
            face: 0,
            invocation: 1,
            cause: Cause::Rule(Rule::Action),
        };
        let activity = Activity {
            break_activations: Vec::new(),
            clicks: vec![],
            modifiers: vec![],
            events: vec![JournalEntry {
                id: trace7_rules::EventId::from_raw(2),
                parent: None,
                origin,
                fact: Fact::Credits(Transaction {
                    side: Side::Corp,
                    pool: Pool::Hosted { card, remaining: 1 },
                    delta: -2,
                    loss: false,
                    purpose: None,
                }),
            }],
        };
        let events = Events::derive(&game, &activity);
        for viewer in SIDES {
            let view = &mut boards[viewer as usize];
            events.project(&game, viewer, Side::Corp, "play", view);
            let rows = view["resources"].as_array().unwrap();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0]["kind"], "storedCredits");
            assert_eq!(rows[0]["amount"], -2);
            assert_eq!(rows[0]["reason"], "paid");
            assert_eq!(rows[0]["owner"], 1);
            assert_eq!(
                rows[0].get("bankUid").is_some(),
                installed && viewer == Side::Corp
            );
            if installed && viewer == Side::Corp {
                assert_eq!(rows[0]["bankUid"], g.journal_handle(card));
            }
        }
        let public = perspective::project(&boards, "public").unwrap();
        assert_eq!(public["resources"][0]["amount"], -2);
        assert!(public["resources"][0].get("bankUid").is_none());
    }
}

#[test]
fn score_journal_retains_the_two_physical_copies_and_delayed_points() {
    use trace7_live::manual::{Activity, Cause, Origin, Rule};
    let game = ManualMatch::from_puzzle(&json!({
        "id":"stolen-agenda","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "scored":["project_vacheron","project_vacheron"]}
    }))
    .unwrap();
    let g = game.trusted_game();
    let left = Source::from(&g.runner.scored[0]);
    let joined = Source::from(&g.runner.scored[1]);
    let mut after = SIDES.map(|side| board::view(&game, side));
    let origin = Origin {
        public_slot: false,
        face: 0,
        invocation: 1,
        cause: Cause::Rule(Rule::Action),
    };
    let activity = Activity {
        break_activations: Vec::new(),
        clicks: vec![],
        modifiers: vec![],
        events: vec![
            JournalEntry {
                id: trace7_rules::EventId::from_raw(2),
                parent: None,
                origin,
                fact: Fact::ScoreLeft {
                    reason: trace7_live::manual::ScoreExit::Forfeit,
                    card: left,
                    side: Side::Runner,
                    points: -3,
                },
            },
            JournalEntry {
                id: trace7_rules::EventId::from_raw(3),
                parent: Some(trace7_rules::EventId::from_raw(2)),
                origin,
                fact: Fact::Scored {
                    from: trace7_live::manual::Location::Hand,
                    card: joined,
                    side: Side::Runner,
                    points: 0,
                },
            },
            JournalEntry {
                id: trace7_rules::EventId::from_raw(4),
                parent: Some(trace7_rules::EventId::from_raw(3)),
                origin,
                fact: Fact::Counter {
                    purpose: None,
                    card: joined,
                    kind: CounterKind::Agenda,
                    delta: -1,
                    remaining: 0,
                },
            },
        ],
    };
    let events = Events::derive(&game, &activity);
    let view = &mut after[1];
    events.project(&game, Side::Runner, Side::Runner, "choice", view);
    let rows = view["events"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["kind"], "forfeit");
    assert_eq!(rows[0]["uid"], g.journal_handle(left));
    assert_eq!(rows[0]["points"], -3);
    assert_eq!(rows[1]["kind"], "steal");
    assert_eq!(rows[1]["uid"], g.journal_handle(joined));
    assert_eq!(rows[1]["from"], "hq");
    assert_eq!(rows[1]["points"], 0);
    assert_eq!(rows[2]["kind"], "effect");
    assert_eq!(view["boardReceipts"][0]["uid"], g.journal_handle(joined));
    assert_eq!(
        view["log"][2],
        "Project Vacheron · −1 agenda counter (0 total)"
    );
}

#[test]
fn damage_identifies_lost_prints_but_only_the_runner_can_link_a_grip_handle() {
    use trace7_live::manual::{Activity, Cause, Origin, Rule};
    let game = fixed_game("damage-privacy", "starter");
    let card = Source::from(&game.trusted_game().runner.hand[0]);
    let activity = Activity {
        break_activations: Vec::new(),
        clicks: vec![],
        modifiers: vec![],
        events: vec![JournalEntry {
            id: trace7_rules::EventId::from_raw(1),
            parent: None,
            origin: Origin {
                public_slot: false,
                face: 0,
                invocation: 1,
                cause: Cause::Rule(Rule::Action),
            },
            fact: Fact::Damage {
                kind: DamageType::Meat,
                amount: 1,
                lethal: false,
                installed_source: false,
                formula: None,
                lost: vec![card],
            },
        }],
    };
    let mut views = SIDES.map(|side| board::view(&game, side));
    let events = Events::derive(&game, &activity);
    for side in SIDES {
        let view = &mut views[side as usize];
        events.project(&game, side, Side::Corp, "choice", view);
        let hit = &view["events"][0];
        assert_eq!(hit["type"], "meat");
        assert_eq!(hit["lost"][0]["id"], card.print.name());
        assert_eq!(hit["lost"][0]["uid"].is_string(), side == Side::Runner);
        assert_eq!(view["eventCount"], 1);
        assert_eq!(view["logCount"], 2);
        assert_eq!(
            view["logMessages"][1]["cause"],
            json!({"kind":"event","event":view["events"][0]["eventId"]})
        );
        assert_eq!(
            view["log"][1],
            format!("Trashed {}", card.print.card().title)
        );
    }
}

#[test]
fn lethal_extra_cost_keeps_the_payment_without_claiming_a_play() {
    use crate::native::matches::events::Audience;
    use trace7_live::manual::{Action, Side::Runner};
    for (print, price) in [("finality", 2), ("running_hot", 1)] {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"lethal-cost", "target":{"kind":"points"}, "side":"runner", "clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
                "hand":[print],"deck":["sure_gamble"]}
        }))
        .unwrap();
        for _ in 0..2 {
            let actor = game.trusted_game().side;
            let Some(i) = game.menu(actor).iter().position(|a| a == &Action::Continue) else {
                break;
            };
            game.apply(actor, game.revision(), i).unwrap();
        }
        let play = game
            .menu(Runner)
            .iter()
            .position(|a| matches!(a, Action::Play { .. }))
            .unwrap();
        let slots = Slots::capture(&game);
        game.begin_recording();
        game.apply(Runner, game.revision(), play).unwrap();
        let mut events = Events::capture(&game);
        events.bind_slots(&slots);
        for (viewer, audience, knows_payment) in [
            (Side::Corp, Audience::Player, false),
            (Runner, Audience::Player, true),
            (Runner, Audience::Public, false),
            (Side::Corp, Audience::Omniscient, true),
        ] {
            events.audience = audience;
            let mut view = board::view(&game, viewer);
            let mut report = render(&game, viewer, Runner, "play", &events);
            // A trailing annotation must not take over the terminal line.
            report.caption(json!({"kind":"other","raw":"annotation"}));
            report.project_result(&events, game.trusted_game(), viewer, &mut view);
            report.write(game.trusted_game(), &mut view);
            assert_eq!(view["events"][0]["kind"], "damage");
            assert_eq!(
                view["resultCause"],
                json!({"kind":"event","event":view["events"][0]["eventId"]})
            );
            assert_eq!(view["flatline"]["source"], view["events"][0]["source"]);
            assert!(view.get("resultAction").is_none());
            let rows = view["logMessages"].as_array().unwrap();
            let result = rows.iter().find(|r| r["kind"] == "result").unwrap();
            assert_eq!(result["cause"], view["resultCause"]);
            assert!(rows.last().unwrap().get("cause").is_none());
            let debit = &view["resources"][0];
            assert_eq!(debit["amount"], -price);
            assert_eq!(debit["owner"], "payment");
            let cause = if knows_payment {
                assert_eq!(debit["sourceId"], print);
                json!({"kind":"card","id": print})
            } else {
                assert!(debit.get("sourceId").is_none());
                assert!(!debit.to_string().contains(print));
                json!({"kind":"hidden"})
            };
            assert_eq!(debit["cause"], cause);
            assert!(debit.get("sourceUid").is_none() && debit.get("action").is_none());
        }
    }
}

#[test]
fn paying_to_play_has_one_announcement_and_keeps_the_effect_separate() {
    use trace7_live::manual::{Action, Side::Corp};

    for (print, price, clicks) in [("boom", 4, 2), ("ipo", 8, 1)] {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"paid-play", "target":{"kind":"points"}, "side":"corp", "clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
                "hand":[print],"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
                "tags":2,"deck":["sure_gamble"]}
        }))
        .unwrap();
        for _ in 0..2 {
            let actor = game.trusted_game().side;
            let Some(i) = game.menu(actor).iter().position(|a| a == &Action::Continue) else {
                break;
            };
            game.apply(actor, game.revision(), i).unwrap();
        }
        let play = game
            .menu(Corp)
            .iter()
            .position(|a| matches!(a, Action::Play { .. }))
            .unwrap();
        let slots = Slots::capture(&game);
        game.begin_recording();
        game.apply(Corp, game.revision(), play).unwrap();
        let mut events = Events::capture(&game);
        events.bind_slots(&slots);
        for side in SIDES {
            let mut view = board::view(&game, side);
            events.project(&game, side, Corp, "play", &mut view);
            let played = &view["events"][0];
            assert_eq!(played["kind"], "play");
            assert_eq!(played["id"], print);
            assert_eq!(played["cause"], rule("play"));
            assert_eq!(played["clickCost"], clicks);
            let debit = &view["resources"][0];
            assert_eq!(debit["owner"], played["at"]);
            assert_eq!(
                debit["cause"],
                json!({"kind":"event","event":view["events"][0]["eventId"]})
            );
            assert_eq!(debit["action"], played["action"]);
            assert_eq!(debit["amount"], -price);
            assert_eq!(debit["reason"], "paid");
            assert!(debit.get("sourceUid").is_none());
            let effect = &view["events"][1];
            assert_eq!(effect["cause"]["playEvent"], played["eventId"]);
            assert_eq!(effect["action"], played["action"]);
            if print == "ipo" {
                assert_eq!(effect["type"], "gain");
                let cleanup = &view["events"][2];
                assert_eq!(cleanup["kind"], "resolve");
                assert_eq!(cleanup["ownerEvent"], played["eventId"]);
                assert_eq!(cleanup["at"], effect["at"]);
                assert_eq!(cleanup["offset"], 1);
                assert_eq!(cleanup["action"], played["action"]);
                assert_eq!(view["resources"][1]["amount"], 13);
                assert_eq!(view["resources"][1]["owner"], effect["at"]);
                let loss = &view["events"][3];
                // Terminal resolves after the public play. Only the owner
                // can name the expired instruction in the click receipt.
                let cause = if side == Corp {
                    json!({"kind":"card","id":print})
                } else {
                    json!({"kind":"hidden"})
                };
                assert_eq!(loss["cause"], cause);
                assert_eq!(view["logMessages"][2]["cause"], cause);
                assert!(loss.get("action").is_none());
                assert!(view["boardReceipts"].as_array().unwrap().iter().any(|r| {
                    r["kind"] == "clicks" && r["amount"] == -3 && r["event"] == loss["eventId"]
                }));
            } else {
                assert_eq!(effect["kind"], "damage");
            }
        }
    }
}

#[test]
fn scoring_attributes_only_a_copy_already_public_before_the_score() {
    use trace7_live::manual::{Action, Side::Corp};
    for (print, public) in [
        ("city_works_project", true),
        ("oaktown_renovation", true),
        ("offworld_office", false),
    ] {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"agenda-owner","target":{"kind":"points"},"side":"corp","clicks":3,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
            "servers":[{"id":"remote1","root":[{"id":print,"counters":{"advancement":5}}]}]
        })).unwrap();
        let index = game
            .menu(Corp)
            .iter()
            .position(|a| matches!(a, Action::Score(_)))
            .unwrap();
        let before = Slots::capture(&game);
        game.begin_recording();
        game.apply(Corp, game.revision(), index).unwrap();
        let mut events = Events::capture(&game);
        events.bind_slots(&before);
        for viewer in SIDES {
            let mut v = board::view(&game, viewer);
            events.project(&game, viewer, Corp, "score", &mut v);
            let score = &v["events"][0];
            assert_eq!(score["kind"], "score", "{print}");
            assert_eq!(score["id"], print);
            assert_eq!(score["cause"], v["logMessages"][0]["cause"]);
            assert_eq!(score["action"], v["logMessages"][0]["action"]);
            if public {
                assert_eq!(score["action"]["kind"], "ability");
                assert_eq!(score["action"]["uid"], score["uid"]);
                assert_eq!(
                    score["cause"],
                    json!({"kind":"card","id":print,"uid":score["uid"]})
                );
            } else {
                assert_eq!(score["cause"], json!({"kind":"rule","rule":"score"}));
                assert!(score.get("action").is_none());
            }
        }
    }
}

#[test]
fn resource_slot_tracks_the_activation_even_when_the_source_changes_zones() {
    use trace7_live::manual::{
        Action,
        Side::{Corp, Runner},
        Source,
    };
    for (actor, print, amount) in [
        (Runner, "no_free_lunch", -1),
        (Corp, "breaking_news", 2),
        (Corp, "hostile_takeover", 1),
    ] {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"slot","target":{"kind":"points"},"side":actor,"clicks":3,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"tags":1,"deck":["sure_gamble"]},
            "servers":if actor == Corp {json!([{"id":"remote1","root":[{"id":print,"counters":{"advancement":2}}]}])} else {json!([])},
            "rig":if actor == Runner {json!([{"id":print}])} else {json!([])}
        })).unwrap();
        let g = game.trusted_game();
        let uid = (actor == Runner).then(|| g.journal_handle(Source::from(&g.rig[0])));
        let slot = game
            .menu(actor)
            .iter()
            .position(|a| match actor {
                Runner => matches!(a, Action::Ability { index: 1, .. }),
                Corp => matches!(a, Action::Score(_)),
            })
            .unwrap_or_else(|| panic!("{print} missing from {:?}", game.menu(actor)));
        let before = Slots::capture(&game);
        game.begin_recording();
        game.apply(actor, game.revision(), slot).unwrap();
        let mut events = Events::capture(&game);
        events.bind_slots(&before);
        for viewer in SIDES {
            let mut v = board::view(&game, viewer);
            events.project(&game, viewer, actor, "effect", &mut v);
            let movement = v["resources"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["kind"] == "tags" || r["kind"] == "badPub")
                .unwrap();
            assert_eq!(movement["sourceId"], print);
            assert_eq!(movement["amount"], amount);
            assert_eq!(movement["sourceUid"].as_str(), uid.as_deref(), "{movement}");
        }
    }
}

#[test]
fn restored_play_keeps_local_receipts_across_a_triggered_event_in_the_heap() {
    use super::super::receipts::Anchors;
    use trace7_live::manual::{Action, Side::Runner, id};

    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"play-trigger", "side":"runner", "clicks":4, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "hand":["guinea_pig","steelskin_scarring"],"deck":["sure_gamble","sure_gamble"]}
    }))
    .unwrap();
    for _ in 0..2 {
        let actor = game.trusted_game().side;
        let Some(i) = game.menu(actor).iter().position(|a| a == &Action::Continue) else {
            break;
        };
        game.apply(actor, game.revision(), i).unwrap();
    }
    let mut prior = SIDES.map(|side| board::view(&game, side));
    for (i, view) in prior.iter_mut().enumerate() {
        // Neither the event nor the caption offset can be taken from the
        // other seat. They can also differ from each other.
        view["logCount"] = (8 + i * 23).into();
        view["eventCount"] = (5 + i * 19).into();
    }
    let print = id("guinea_pig").unwrap();
    let play = game.menu(Runner).iter().position(|a| {
        matches!(a, Action::Play { uid, .. } if game.trusted_game().runner.hand.iter().any(|p| p.uid == *uid && p.id == print))
    }).unwrap();
    let slots = Slots::capture(&game);
    game.begin_recording();
    game.apply(Runner, game.revision(), play).unwrap();
    let mut played = SIDES.map(|side| board::view(&game, side));
    let mut events = Events::capture(&game);
    events.bind_slots(&slots);
    events.offsets(&prior);
    let anchors = SIDES.map(|s| {
        events
            .project(&game, s, Runner, "play", &mut played[s as usize])
            .anchors
    });
    let binding = Binding {
        key: &[7; 32],
        id: "play-trigger",
        seed: "puzzle/play-trigger",
        formats: ["puzzle"; 2],
        step: game.revision() as u32,
    };
    let (_, frame) = binding.save_step(&game, &anchors, None).unwrap();
    let (mut game, anchors) = binding.resume_step::<[Anchors; 2]>(&frame).unwrap();
    let slots = Slots::capture(&game);
    game.begin_recording();
    assert_eq!(game.menu(Runner).len(), 2);
    game.apply(Runner, game.revision(), 0).unwrap(); // accept Steelskin's draw
    let mut after = SIDES.map(|side| board::view(&game, side));
    let mut events = Events::capture(&game);
    events.bind_slots(&slots);
    events.offsets(&played);
    events.anchors = anchors;
    for side in SIDES {
        let i = side as usize;
        let view = &mut after[i];
        events.project(&game, side, Runner, "choice", view);
        let (_, play) = played[i]["events"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .find(|(_, e)| e["kind"] == "play")
            .unwrap();
        let play_event = play["eventId"].as_str().unwrap();
        assert_eq!(play["action"]["kind"], "play");
        let rows = view["events"].as_array().unwrap();
        let draw = rows.iter().find(|e| e["kind"] == "draw").unwrap();
        assert_eq!(draw["action"]["id"], "steelskin_scarring");
        assert_eq!(draw["action"]["kind"], "ability");
        assert_ne!(draw["action"]["key"], play["action"]["key"]);
        assert!(draw["cause"].get("playEvent").is_none());
        let gain = rows.iter().find(|e| e["type"] == "gain").unwrap();
        assert_eq!(gain["action"], play["action"]);
        assert_eq!(gain["cause"]["playEvent"], play_event);
        let msg = view["logMessages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["action"] == play["action"])
            .unwrap();
        assert_eq!(msg["cause"]["playEvent"], play["eventId"]);
        assert_eq!(view["resources"][0]["action"], play["action"]);
    }
}

#[test]
fn a_hidden_exchange_keeps_the_public_install_but_does_not_identify_the_old_slot() {
    use super::super::events::Audience;
    use Side::{Corp, Runner};
    use trace7_live::manual::{Activity, Cause, Location, Origin, Rule};
    let game = ManualMatch::from_puzzle(&json!({
        "id":"exchange","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"hand":["enigma"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"hq","ice":[{"id":"palisade"}],"root":[]}]
    }))
    .unwrap();
    let state = game.trusted_game();
    let card = Source::from(&state.server("hq").unwrap().ice[0]);
    let hand = Source::from(&state.corp.hand[0]);
    let incoming = Source {
        handle: card.handle + 100,
        ..card
    };
    let old = Source {
        handle: hand.handle + 100,
        ..hand
    };
    let origin = Origin {
        public_slot: false,
        face: 0,
        invocation: 1,
        cause: Cause::Rule(Rule::Action),
    };
    for announces_hq in [false, true] {
        let history = Activity {
            events: vec![
                JournalEntry {
                    id: trace7_rules::EventId::from_raw(2),
                    parent: None,
                    origin,
                    fact: Fact::Returned {
                        card: old,
                        from: Location::Installed(Some("hq".to_string())),
                        hand: Some(hand),
                        public: false,
                        reported: false,
                    },
                },
                JournalEntry {
                    id: trace7_rules::EventId::from_raw(3),
                    parent: Some(trace7_rules::EventId::from_raw(2)),
                    origin,
                    fact: Fact::Installed {
                        public: false,
                        server: Some("hq".to_string()),
                        card,
                        from: Location::Hand,
                        hand: Some(incoming),
                        host: None,
                        click_cost: 0,
                        swap: Some((old, announces_hq)),
                    },
                },
            ],
            ..Default::default()
        };
        for (viewer, audience, private) in [
            (Corp, Audience::Player, true),
            (Runner, Audience::Player, false),
            (Corp, Audience::Public, false),
            (Runner, Audience::Omniscient, true),
        ] {
            let mut facts = Events::derive(&game, &history);
            facts.audience = audience;
            let mut view = board::view(&game, viewer);
            facts.project(&game, viewer, Corp, "choice", &mut view);
            let events = view["events"].as_array().unwrap();
            let install = events.last().unwrap();
            assert_eq!(install["kind"], "install");
            assert_eq!(install.get("zone").is_some(), private);
            assert_eq!(install.get("handUid").is_some(), private);
            if private || announces_hq {
                assert_eq!(events[0]["kind"], "return");
                assert_eq!(events[0].get("handUid").is_some(), private);
                assert_eq!(view["boardReceipts"][0]["uid"], state.journal_handle(old));
            } else {
                assert_eq!(events.len(), 1);
                assert!(view["boardReceipts"].as_array().is_none_or(Vec::is_empty));
            }
        }
    }
}

#[test]
fn private_looks_surround_a_public_reveal_without_exposing_the_draw_handles() {
    use Side::{Corp, Runner};
    use trace7_live::manual::{Activity, Cause, Location, Origin, Rule, id};
    let game = fixed_game("private-inspections", "starter");
    let public = id("sure_gamble").unwrap();
    let hidden = id("the_class_act").unwrap();
    let card = Source::from(&game.trusted_game().runner.hand[0]);
    let origin = Origin {
        public_slot: false,
        face: 0,
        invocation: 75,
        cause: Cause::Rule(Rule::Action),
    };
    let facts = [
        Fact::Look {
            side: Runner,
            deck: Corp,
            ids: vec![hidden],
            public_count: true,
            revealed: false,
        },
        Fact::Reveal {
            side: Runner,
            ids: vec![public],
            from: Some(Location::Deck),
            by_source: false,
        },
        Fact::Look {
            side: Runner,
            deck: Corp,
            ids: vec![public],
            public_count: false,
            revealed: false,
        },
        Fact::Draw {
            side: Runner,
            cards: vec![card],
        },
    ];
    let history = Activity {
        break_activations: Vec::new(),
        clicks: vec![],
        modifiers: vec![],
        events: facts
            .into_iter()
            .enumerate()
            .map(|(i, fact)| JournalEntry {
                origin,
                id: trace7_rules::EventId::from_raw(i as u64 + 1),
                parent: None,
                fact,
            })
            .collect(),
    };
    let mut views = SIDES.map(|seat| board::view(&game, seat));
    let events = Events::derive(&game, &history);
    let audience = SIDES.map(|side| {
        events
            .project(&game, side, Runner, "choice", &mut views[side as usize])
            .masked
    });
    assert!(audience[Corp as usize].is_empty());
    assert!(audience[Runner as usize].is_empty());
    let runner = &views[Runner as usize]["events"];
    assert_eq!(runner[0]["kind"], "look");
    assert_eq!(runner[1]["ids"], json!(["sure_gamble"]));
    assert_eq!(runner[2]["kind"], "look");
    let handle = game.trusted_game().journal_handle(card);
    assert_eq!(runner[3]["uids"], json!([handle]));
    let corp = &views[Corp as usize];
    assert_eq!(corp["events"][0]["kind"], "peek");
    assert_eq!(corp["events"][0]["count"], 1);
    assert!(corp["events"][2].get("ids").is_none());
    let [public, omni] =
        super::super::timeline::test_views(&game, events, Runner, "choice", &views);
    for view in [corp, &public] {
        assert_eq!(view["events"][1]["kind"], "reveal");
        assert_eq!(view["events"][2]["kind"], "draw");
        assert_eq!(view["events"].as_array().unwrap().len(), 3);
        assert_eq!(view["log"].as_array().unwrap().len(), 2);
        assert!(view["events"][2].get("uids").is_none());
        assert!(!view["events"].to_string().contains("the_class_act"));
        assert!(!view["log"].to_string().contains("The Class Act"));
    }
    assert_eq!(omni["log"], views[Runner as usize]["log"]);
    assert_eq!(omni["events"][0], runner[0]);
    assert_eq!(omni["events"][3], runner[3]);
}

#[test]
fn a_shuffle_owns_the_whole_private_batch_and_erases_hand_links() {
    use super::super::events::Audience;
    use Side::{Corp, Runner};
    use trace7_live::manual::{Activity, EventId, Origin, Rule};

    let game = fixed_game("placement", "starter");
    let state = game.trusted_game();
    let card = Source::from(&state.runner.hand[0]);
    let entry = |id, fact| JournalEntry {
        id: EventId::from_raw(id),
        parent: None,
        origin: Origin {
            public_slot: false,
            face: 0,
            invocation: 1,
            cause: Cause::Rule(Rule::Action),
        },
        fact,
    };
    use trace7_live::manual::ShuffleBatch;
    for (shuffle, batch) in [
        (false, None),
        (true, None),
        (true, Some(ShuffleBatch::Hand(1))),
        (true, Some(ShuffleBatch::Hand(0))),
    ] {
        let mut activity = Activity::default();
        activity.events.push(entry(1, Fact::HandToDeck(card)));
        if shuffle {
            activity.events.push(entry(
                2,
                Fact::Shuffled {
                    side: Runner,
                    batch,
                },
            ));
        }
        for (viewer, audience, private) in [
            (Runner, Audience::Player, true),
            (Corp, Audience::Player, false),
            (Runner, Audience::Public, false),
            (Corp, Audience::Omniscient, true),
        ] {
            let mut events = Events::derive(&game, &activity);
            events.audience = audience;
            let mut view = board::view(&game, viewer);
            events.project(&game, viewer, Runner, "choice", &mut view);
            let [event] = view["events"].as_array().unwrap().as_slice() else {
                panic!("expected one board move: {}", view["events"]);
            };
            assert_eq!(event["kind"], if shuffle { "shuffle" } else { "transfer" });
            assert_eq!(event["side"], "runner");
            let counted = batch == Some(ShuffleBatch::Hand(1));
            assert_eq!(event.get("from").is_some(), !shuffle || counted);
            assert_eq!(
                event.get("count").and_then(Value::as_u64),
                counted.then_some(1)
            );
            if let Some(batch) = batch {
                let expected = if batch == ShuffleBatch::Hand(0) {
                    "Runner shuffles the stack"
                } else {
                    "Runner shuffles {n} card from the grip into the stack"
                };
                assert_eq!(view["logMessages"][0]["message"]["key"], expected);
            } else {
                assert!(view["logMessages"].as_array().is_none_or(Vec::is_empty));
            }
            assert_eq!(event.get("handUid").is_some(), private && !shuffle);
            assert!(event.get("id").is_none());
            assert!(event.get("uid").is_none());
        }
    }
}

#[test]
fn archived_search_shows_public_and_facedown_names_without_linking_an_opposing_hand() {
    use super::super::events::Audience;
    use Side::{Corp, Runner};
    use trace7_live::manual::{Activity, Location, Origin, Rule};

    let game = fixed_game("archives-recovery", "starter");
    let card = Source::from(&game.trusted_game().corp.hand[0]);
    for public in [false, true] {
        let activity = Activity {
            events: vec![JournalEntry {
                id: trace7_rules::EventId::from_raw(1),
                origin: Origin {
                    public_slot: false,
                    face: 0,
                    invocation: 1,
                    cause: Cause::Rule(Rule::Action),
                },
                parent: None,
                fact: Fact::ToHand {
                    card,
                    from: Location::Discard,
                    public,
                    revealed: false,
                },
            }],
            ..Activity::default()
        };
        let mut events = Events::derive(&game, &activity);
        for (viewer, audience, private) in [
            (Corp, Audience::Player, true),
            (Runner, Audience::Player, false),
            (Corp, Audience::Public, false),
            (Runner, Audience::Omniscient, true),
        ] {
            events.audience = audience;
            let mut view = board::view(&game, viewer);
            events.project(&game, viewer, Corp, "choice", &mut view);
            let event = &view["events"][0];
            assert_eq!(event["kind"], "recover");
            assert_eq!(event.get("handUid").is_some(), private);
            assert!(event.get("revealAt").is_none());
            assert!(event.get("revealed").is_none());
            let name = &view["logMessages"][0]["message"]["args"]["card"];
            if public || private {
                assert_eq!(name, &title(card));
            } else {
                assert_eq!(name, &language::msg("a facedown card"));
                assert!(
                    !view["log"]
                        .to_string()
                        .contains(card.print.card().title.as_str())
                );
            }
        }
    }
}

#[test]
fn a_transfer_after_a_private_peek_resumes_each_seats_event_offset() {
    use Side::{Corp, Runner};
    use trace7_live::manual::{Activity, Cause, Location, Origin, Rule};
    let game = fixed_game("peek-transfer", "starter");
    let card = Source::from(&game.trusted_game().runner.hand[0]);
    let history = |id, fact| Activity {
        break_activations: Vec::new(),
        clicks: vec![],
        modifiers: vec![],
        events: vec![JournalEntry {
            id: trace7_rules::EventId::from_raw(id),
            parent: None,
            origin: Origin {
                public_slot: false,
                face: 0,
                invocation: 1,
                cause: Cause::Rule(Rule::Action),
            },
            fact,
        }],
    };
    let peek = history(
        2,
        Fact::Look {
            side: Runner,
            deck: Runner,
            ids: vec![card.print],
            public_count: true,
            revealed: false,
        },
    );
    let events = Events::derive(&game, &peek);
    let mut views = SIDES.map(|side| board::view(&game, side));
    let anchors = SIDES.map(|side| {
        events
            .project(&game, side, Runner, "play", &mut views[side as usize])
            .anchors
    });
    let transfer = history(
        3,
        Fact::ToHand {
            card,
            from: Location::Deck,
            public: false,
            revealed: false,
        },
    );
    let mut events = Events::derive(&game, &transfer);
    events.anchors = serde_json::from_value(json!(anchors)).unwrap();
    events.offsets(&views);
    for (side, offset) in [(Corp, 2), (Runner, 1)] {
        let mut view = board::view(&game, side);
        events.project(&game, side, Runner, "choice", &mut view);
        let move_event = &view["events"][0];
        assert_eq!(move_event["kind"], "transfer");
        assert_eq!(move_event["offset"], offset);
        assert_eq!(move_event["at"], views[side as usize]["logCount"]);
        assert_eq!(move_event.get("handUid").is_some(), side == Runner);
        assert!(move_event.get("id").is_none());
    }
}

#[test]
fn faceup_set_aside_is_public_but_a_grip_transfer_never_exposes_its_new_handle() {
    use Side::Runner;
    use trace7_live::manual::{Activity, EventId, Location, Origin, Rule};

    let game = fixed_game("set-aside", "starter");
    let cards = &game.trusted_game().runner.hand;
    let card = Source::from(&cards[0]);
    let entry = |id, fact| JournalEntry {
        id: EventId::from_raw(id),
        parent: None,
        origin: Origin {
            public_slot: false,
            face: 0,
            invocation: 1,
            cause: Cause::Rule(Rule::Action),
        },
        fact,
    };
    let activity = Activity {
        break_activations: Vec::new(),
        clicks: vec![],
        modifiers: vec![],
        events: vec![
            entry(
                1,
                Fact::SetAside {
                    side: Runner,
                    ids: vec![card.print],
                    batch: false,
                },
            ),
            entry(
                2,
                Fact::ToHand {
                    card,
                    from: Location::Resolving,
                    public: false,
                    revealed: false,
                },
            ),
        ],
    };
    let events = Events::derive(&game, &activity);
    for seat in SIDES {
        let mut view = board::view(&game, seat);
        events.project(&game, seat, Runner, "choice", &mut view);
        let aside = &view["events"][0];
        assert_eq!(aside["kind"], "aside");
        assert_eq!(aside["ids"], json!([card.print.name()]));
        assert!(aside.get("uid").is_none());
        let transfer = &view["events"][1];
        assert_eq!(transfer["from"], "aside");
        assert_eq!(transfer.get("handUid").is_some(), seat == Runner);
        assert!(transfer.get("id").is_none());
    }
}

/// tests/engine/corpCardOutcomes.test.ts, the operation drawn by a parent
/// play has its own action but the grant belongs to that exact parent.
#[test]
fn a_drawn_operation_keeps_the_grant_without_sharing_the_parent_action() {
    use trace7_live::manual::{Action, Side::Corp, id};

    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"granted-play", "target":{"kind":"points"}, "side":"corp", "clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,
            "hand":["sudden_commandment"],"deck":["government_subsidy","hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]}
    }))
    .unwrap();
    for _ in 0..2 {
        let actor = game.trusted_game().side;
        let Some(i) = game.menu(actor).iter().position(|a| a == &Action::Continue) else {
            break;
        };
        game.apply(actor, game.revision(), i).unwrap();
    }
    let mut views = SIDES.map(|side| board::view(&game, side));
    let mut anchors = Default::default();
    let mut parent = SIDES.map(|_| Value::Null);
    let mut subsidy = None;
    for step in 0..2 {
        let pick = game
            .menu(Corp)
            .iter()
            .position(|a| match a {
                Action::Play { .. } => step == 0,
                Action::Select(uid) => {
                    game.trusted_game().piece(*uid).unwrap().id == id("government_subsidy").unwrap()
                }
                _ => false,
            })
            .unwrap();
        if let Action::Select(uid) = game.menu(Corp)[pick] {
            let card = Source::from(game.trusted_game().piece(uid).unwrap());
            subsidy = Some((uid, game.trusted_game().journal_handle(card)));
        }
        let slots = Slots::capture(&game);
        game.begin_recording();
        game.apply(Corp, game.revision(), pick).unwrap();
        let mut events = Events::capture(&game);
        events.bind_slots(&slots);
        events.offsets(&views);
        events.anchors = std::mem::take(&mut anchors);
        for side in SIDES {
            let i = side as usize;
            views[i] = board::view(&game, side);
            let command = if step == 0 { "play" } else { "select" };
            anchors[i] = events
                .project(&game, side, Corp, command, &mut views[i])
                .anchors;
            let played = views[i]["events"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["kind"] == "play")
                .unwrap();
            if step == 0 {
                assert_eq!(played["action"]["id"], "sudden_commandment");
                parent[i] = played["action"].clone();
            } else {
                assert_eq!(played["id"], "government_subsidy");
                assert_eq!(played["action"]["uid"], subsidy.as_ref().unwrap().1);
                assert_eq!(played["grantedBy"], parent[i]);
                assert_ne!(played["action"]["key"], parent[i]["key"]);
            }
        }
    }
    let corp = &game.trusted_game().corp;
    let (selected, _) = subsidy.unwrap();
    assert!(corp.discard.iter().any(|p| p.uid == selected));
    assert_eq!(corp.hand.len(), 1);
    assert_eq!(corp.credits, 34);
}

#[test]
fn identity_selection_logs_the_new_public_print_with_the_original_event() {
    use trace7_live::manual::{Action, Side::Runner, id};

    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"new-identity", "side":"runner", "clicks":4, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"andromeda_dispossessed_ristie","credits":5,"hand":["rebirth"]}
    }))
    .unwrap();
    for _ in 0..2 {
        let actor = game.trusted_game().side;
        let Some(i) = game.menu(actor).iter().position(|a| a == &Action::Continue) else {
            break;
        };
        game.apply(actor, game.revision(), i).unwrap();
    }
    let pick = game
        .menu(Runner)
        .iter()
        .position(|a| matches!(a, Action::Play { .. }))
        .unwrap();
    let before = SIDES.map(|s| board::view(&game, s));
    let slots = Slots::capture(&game);
    game.begin_recording();
    game.apply(Runner, game.revision(), pick).unwrap();
    let mut played = SIDES.map(|s| board::view(&game, s));
    let mut events = Events::capture(&game);
    events.bind_slots(&slots);
    events.offsets(&before);
    let anchors = SIDES.map(|s| {
        events
            .project(&game, s, Runner, "play", &mut played[s as usize])
            .anchors
    });
    let identity = id("gabriel_santiago_consummate_professional").unwrap();
    let choice = game
        .menu(Runner)
        .iter()
        .position(|a| a == &Action::Name(identity))
        .unwrap();
    let menu = game.acting_view(Runner).unwrap();
    assert_eq!(menu["actions"][choice]["cardPick"], true);
    assert_eq!(menu["actions"][choice]["id"], identity.name());
    assert!(played[0]["actions"].as_array().unwrap().is_empty());
    let slots = Slots::capture(&game);
    game.begin_recording();
    game.apply(Runner, game.revision(), choice).unwrap();
    let mut after = SIDES.map(|s| board::view(&game, s));
    let mut events = Events::capture(&game);
    events.bind_slots(&slots);
    events.offsets(&played);
    events.anchors = anchors;
    for side in SIDES {
        let i = side as usize;
        let view = &mut after[i];
        events.project(&game, side, Runner, "choice", view);
        assert_eq!(view["runner"]["identity"]["id"], identity.name());
        let index = view["log"]
            .as_array()
            .unwrap()
            .iter()
            .position(|line| line == identity.card().title.as_str())
            .unwrap();
        let receipt = &view["logMessages"][index];
        assert_eq!(receipt["side"], "runner");
        assert_eq!(receipt["action"]["id"], "rebirth");
        assert_eq!(receipt["action"]["kind"], "play");
        assert!(receipt["cause"]["playEvent"].is_string());
    }
}

fn firing_steps(ice: &str) -> Vec<[Value; 2]> {
    use trace7_live::manual::{Action, Activity};
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"arrows","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["sure_gamble","jailbreak"]},
        "servers":[{"id":"hq","ice":[{"id":ice,"rezzed":true}],"root":[]}]
    })).unwrap();
    let mut frames = Vec::new();
    let mut anchors = Default::default();
    for _ in 0..20 {
        let actor = game.trusted_game().side;
        let index = game
            .menu(actor)
            .iter()
            .position(|a| matches!(a,Action::Run(site) if site=="hq"))
            .or_else(|| {
                game.menu(actor)
                    .iter()
                    .position(|a| matches!(a, Action::Continue | Action::Bid(0)))
            })
            .expect("run or paid window");
        let before = Slots::capture(&game);
        game.begin_recording();
        game.apply(actor, game.revision(), index).unwrap();
        if game.trusted_game().cascades().next().is_none() {
            continue;
        }
        let binding = Binding {
            key: &[3; 32],
            id: "arrows",
            seed: "puzzle/arrows",
            formats: ["puzzle"; 2],
            step: game.revision() as u32,
        };
        let (_, frame) = binding
            .save_step(&game, game.trusted_game().activity(), None)
            .unwrap();
        let (restored, activity) = binding.resume_step::<Activity>(&frame).unwrap();
        let mut events = Events::derive(&restored, &activity);
        events.bind_slots(&before);
        events.anchors = anchors;
        if let Some(last) = frames.last() {
            events.offsets(last);
        } else {
            events.log = [20; 2];
            events.counts = [10; 2];
        }
        let mut views = SIDES.map(|v| board::view(&restored, v));
        anchors = std::array::from_fn(|i| {
            events
                .project(&restored, SIDES[i], actor, "continue", &mut views[i])
                .anchors
        });
        let complete = restored.trusted_game().cascades().any(|c| c.complete);
        frames.push(views);
        if complete {
            return frames;
        }
        game = restored;
    }
    panic!("no completed firing");
}

#[test]
fn a_restored_cascade_follows_the_last_firing_not_its_credit_gain() {
    let mut views = firing_steps("tithe").pop().unwrap();
    for view in &views {
        let c = &view["cascades"][0];
        assert_eq!(c["owner"], view["logCount"].as_u64().unwrap() - 1);
        let events = view["events"].as_array().unwrap();
        let slot = events
            .iter()
            .position(|e| e["eventId"] == c["event"])
            .unwrap();
        assert_eq!(slot + 2, events.len());
        assert_eq!(c["action"], view["events"][slot]["action"]);
        assert_eq!(
            view["events"][slot + 1]["cause"],
            json!({"kind":"event","event":c["event"]})
        );
        assert_eq!(
            view["logMessages"].as_array().unwrap().last().unwrap()["cause"],
            json!({"kind":"event","event":c["event"]})
        );
        assert_eq!(
            c["rows"][0]["effects"][0],
            json!({"kind":"damage","type":"net","amount":1})
        );
        assert_eq!(
            c["rows"][1]["effects"][0],
            json!({"kind":"credits","side":"corp","before":5,"after":6})
        );
        assert_eq!(
            playback::compact(view.clone()).unwrap()["cascades"],
            view["cascades"]
        );
    }
    let public = perspective::project(&views, "public").unwrap();
    assert_eq!(public["cascades"], views[0]["cascades"]);
    views[1]["cascades"][0]["ice"]["uid"] = "private".into();
    assert!(
        perspective::project(&views, "public")
            .unwrap()
            .get("cascades")
            .is_none()
    );
}

#[test]
fn each_restored_trace_points_to_its_own_firing_through_both_bids() {
    let steps = firing_steps("winchester");
    for perspective in ["corp", "runner", "omni", "public"] {
        let mut bases = Vec::new();
        for pair in steps.windows(2) {
            let view = |views: &[Value; 2]| match perspective {
                "corp" => views[0].clone(),
                "runner" => views[1].clone(),
                _ => perspective::project(views, perspective).unwrap(),
            };
            let after = view(&pair[1]);
            let Some(trace) = after["events"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["kind"] == "trace")
            else {
                continue;
            };
            let before = view(&pair[0]);
            let firing = &before["cascades"][0];
            assert!(firing["event"].is_string());
            assert_eq!(trace["uid"], firing["ice"]["uid"]);
            assert_eq!(trace["action"], firing["action"]);
            assert_eq!(
                trace["cause"],
                json!({"kind":"event","event":firing["event"]})
            );
            assert_eq!(trace["success"], true);
            assert!(trace["consequenceMessage"]["key"].is_string());
            bases.push(trace["base"].as_i64().unwrap());
        }
        assert_eq!(bases, [4, 3, 3]);
    }
}

#[test]
fn community_titles_are_literal_after_restore_and_silent_decisions_remain_silent() {
    let game = ManualMatch::from_puzzle(&json!({
        "id":"user-00000000-0000-0000-0000-000000000000","title":"@join {0}",
        "target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5}
    }))
    .unwrap();
    let binding = Binding {
        key: &[7; 32],
        id: "opening",
        seed: "puzzle/user-00000000-0000-0000-0000-000000000000",
        formats: ["puzzle"; 2],
        step: 0,
    };
    let (_, frame) = binding
        .save_step(&game, game.trusted_game().activity(), None)
        .unwrap();
    let (mut game, journal) = binding
        .read_step::<trace7_live::manual::Activity>(&frame)
        .unwrap();
    let mut views = SIDES.map(|viewer| board::view(&game, viewer));
    for (viewer, view) in SIDES.into_iter().zip(&mut views) {
        Events::derive(&game, &journal).project(&game, viewer, Side::Corp, "opening", view);
        assert_eq!(view["log"], json!(["Puzzle · @join {0}"]));
        assert_eq!(
            view["logMessages"][0]["message"]["args"]["1"],
            json!({"key":"{0}","args":{"0":"@join {0}"}})
        );
        assert_eq!(view["eventCount"], 0);
    }
    game.begin_recording();
    let mut events = Events::capture(&game);
    events.offsets(&views);
    for viewer in SIDES {
        let mut view = board::view(&game, viewer);
        events.project(&game, viewer, Side::Corp, "choice", &mut view);
        assert_eq!(view["logCount"], 1);
        assert_eq!(view["log"], json!([]));
    }
}
