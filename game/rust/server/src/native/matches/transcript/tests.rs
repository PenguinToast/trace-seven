use super::super::{SIDES, board, fixed_game, perspective};
use super::*;
use trace7_live::manual::Binding;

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
    let opening = Events::capture(&game, Side::Corp, "opening", None, &views);
    for (viewer, view) in SIDES.into_iter().zip(&mut views) {
        opening.project(&game, viewer, Side::Corp, "opening", String::new(), view);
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
    let mut game = fixed_game("private-archives", "starter");
    let mut previous = SIDES.map(|viewer| board::view(&game, viewer));
    let mut logs = SIDES.map(|_| Vec::new());
    let opening = Events::capture(&game, Side::Corp, "opening", None, &previous);
    for viewer in SIDES {
        let i = viewer as usize;
        opening.project(
            &game,
            viewer,
            Side::Corp,
            "opening",
            String::new(),
            &mut previous[i],
        );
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
        let boards = SIDES.map(|seat| board::view(&restored, seat));
        let events = Events::derive(&restored, actor, kind, Some(&previous), &boards, &activity);
        let mut next = SIDES.map(|viewer| board::view(&restored, viewer));
        for viewer in SIDES {
            let i = viewer as usize;
            events.project(
                &restored,
                viewer,
                actor,
                kind,
                "private choice".into(),
                &mut next[i],
            );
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
            break;
        }
    }
    let common = [
        "corp draws 5 cards",
        "runner draws 5 cards",
        "corp keeps their hand",
        "runner keeps their hand",
        "Turn 1 · corp",
        "corp draws 1 card",
        "corp gains 1 credit",
        "corp gains 1 credit",
        "corp gains 1 credit",
        "corp discards 1",
        "Turn 1 · runner",
        "Runner runs R&D",
        "Successful run on R&D",
    ];
    assert_eq!(logs[0].pop().unwrap(), "Opponent decision");
    assert_eq!(logs[1].pop().unwrap(), "Access Urtica Cipher");
    let public = perspective::project(&previous, "public").unwrap();
    let full = perspective::project(&previous, "omni").unwrap();
    assert_eq!(
        public["log"].as_array().unwrap().last().unwrap(),
        "Decision"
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
            id: i as u64 + 1,
            origin: Origin {
                invocation: i as u64 + 1,
                cause: Cause::Rule(Rule::Access),
            },
            parent: None,
            fact: Fact::Accessed {
                card: card(i),
                from: from.into(),
                index,
                total,
                public,
            },
        });
    }
    activity.events.push(JournalEntry {
        id: 5,
        origin: Origin {
            invocation: 5,
            cause: Cause::Rule(Rule::Access),
        },
        parent: None,
        fact: Fact::RemainingArchives {
            cards: vec![card(0), card(1)],
            index: 2,
        },
    });
    let events = Events::derive(&game, Side::Runner, "continue", None, &boards, &activity);
    for viewer in SIDES {
        events.project(
            &game,
            viewer,
            Side::Runner,
            "continue",
            String::new(),
            &mut boards[viewer as usize],
        );
    }
    let public = perspective::project(&boards, "public").unwrap();
    let omni = perspective::project(&boards, "omni").unwrap();
    for view in [&boards[0], &boards[1], &public, &omni] {
        let entries = view["events"].as_array().unwrap();
        assert_eq!(entries.len(), 5);
        assert_eq!(
            entries[0]["access"],
            json!({"id":"hedge_fund","from":"hq","index":1,"total":1})
        );
        assert_eq!(
            entries[2]["access"],
            json!({"id":"hedge_fund","from":"rd","index":2,"total":2})
        );
        assert_eq!(
            entries[3]["access"],
            json!({"id":"hedge_fund","from":"archives","index":1})
        );
        assert!(entries[4].get("access").is_none());
        for i in [0, 2, 3] {
            assert_eq!(view["log"][i], "Access Hedge Fund");
            assert_eq!(view["logMessages"][i]["side"], "runner");
        }
        assert_eq!(view["log"][4], "Access 2 remaining cards in Archives");
    }
    for view in [&boards[0], &public] {
        assert!(view["events"][1].get("access").is_none());
        assert!(!view["logMessages"][1].to_string().contains("Hedge Fund"));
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
        let events = Events::derive(&restored, actor, "pass", Some(&prior), &boards, &activity);
        for side in SIDES {
            events.project(
                &restored,
                side,
                actor,
                "pass",
                String::new(),
                &mut boards[side as usize],
            );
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
            .is_some_and(|text| text == "corp draws 1 card")
        {
            assert!(gain.is_some());
            assert!(captions.ends_with(&[
                json!("corp gains 3 credits · Nico Campaign"),
                json!("Trashed Nico Campaign"),
                json!("corp draws 1 card · Nico Campaign"),
                json!("corp draws 1 card")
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
    let before = SIDES.map(|side| board::view(&game, side));
    let mut after = before.clone();
    let origin = Origin {
        invocation: 1,
        cause: Cause::Rule(Rule::Action),
    };
    let history = Activity {
        events: vec![
            JournalEntry {
                id: 1,
                parent: None,
                origin,
                fact: Fact::Rezzed { card, paid: 2 },
            },
            JournalEntry {
                id: 2,
                parent: Some(1),
                origin,
                fact: Fact::Derezzed {
                    card,
                    by: Side::Corp,
                },
            },
        ],
    };
    let events = Events::derive(&game, Side::Corp, "rez", Some(&before), &after, &history);
    for side in SIDES {
        let view = &mut after[side as usize];
        events.project(&game, side, Side::Corp, "rez", String::new(), view);
        assert_eq!(view["boardReceipts"][0]["kind"], "rez");
        assert_eq!(view["boardReceipts"][1]["kind"], "derez");
        assert_eq!(
            view["boardReceipts"][0]["uid"],
            game.trusted_game().journal_handle(card)
        );
        assert_eq!(view["boardReceipts"][1]["event"], 2);
        assert_eq!(
            view["events"][1]["cause"],
            json!({"kind":"event","event":1})
        );
        assert_eq!(
            view["logMessages"][0]["message"]["args"]["credits"],
            language::credits(2)
        );
        let mut compressed = playback::compact(view.clone()).unwrap();
        playback::messages::expand(&mut compressed).unwrap();
        assert_eq!(compressed["log"], view["log"]);
    }
}

#[test]
fn repeated_effects_share_only_their_own_disclosure_and_local_links() {
    use trace7_live::manual::{Activity, Cause, Origin};
    let game = fixed_game("concealed-origin", "starter");
    let piece = &game.trusted_game().corp.hand[0];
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
            invocation,
            cause: Cause::Card(card),
        };
        activity.events.push(JournalEntry {
            id: invocation * 2,
            parent: None,
            origin,
            fact: Fact::Credits(Transaction {
                side: Side::Corp,
                pool: Pool::Credits,
                delta: 1,
                loss: false,
            }),
        });
        activity.events.push(JournalEntry {
            id: invocation * 2 + 1,
            parent: Some(invocation * 2),
            origin,
            fact: Fact::Draw {
                side: Side::Corp,
                count: 1,
            },
        });
    }
    let events = Events::derive(
        &game,
        Side::Corp,
        "choice",
        Some(&prior),
        &boards,
        &activity,
    );
    for viewer in SIDES {
        let i = viewer as usize;
        events.project(
            &game,
            viewer,
            Side::Corp,
            "choice",
            "must not name a hidden card".into(),
            &mut boards[i],
        );
        let view = &boards[i];
        for n in 0..2 {
            assert_eq!(view["resources"][n]["owner"], i * 50 + 13 + n * 2);
            assert_eq!(view["resources"][n]["cause"]["event"], i * 30 + 8 + n * 2);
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
                    "must not name",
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
        invocation: 1,
        cause: Cause::Rule(Rule::Action),
    };
    let activity = Activity {
        events: vec![
            JournalEntry {
                id: 2,
                parent: None,
                origin,
                fact: Fact::Counter {
                    card,
                    kind: CounterKind::Credits,
                    delta: -2,
                    remaining: 1,
                },
            },
            JournalEntry {
                id: 3,
                parent: Some(2),
                origin,
                fact: Fact::Credits(Transaction {
                    side: Side::Corp,
                    pool: Pool::Credits,
                    delta: 2,
                    loss: false,
                }),
            },
        ],
    };
    let events = Events::derive(&game, Side::Corp, "play", Some(&boards), &boards, &activity);
    for (side, view) in SIDES.into_iter().zip(&mut boards) {
        events.project(&game, side, Side::Corp, "play", String::new(), view);
        let rows = view["resources"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_ne!(rows[0]["owner"], rows[1]["owner"]);
    }
}

#[test]
fn hosted_payment_has_one_debit_and_no_private_bank_identity() {
    use trace7_live::manual::{Activity, Cause, Origin, Rule};
    let game = fixed_game("private-bank", "starter");
    let card = Source::from(&game.trusted_game().corp.hand[0]);
    let mut boards = SIDES.map(|side| board::view(&game, side));
    let origin = Origin {
        invocation: 1,
        cause: Cause::Rule(Rule::Action),
    };
    let activity = Activity {
        events: vec![JournalEntry {
            id: 2,
            parent: None,
            origin,
            fact: Fact::Credits(Transaction {
                side: Side::Corp,
                pool: Pool::Hosted { card, remaining: 1 },
                delta: -2,
                loss: false,
            }),
        }],
    };
    let events = Events::derive(&game, Side::Corp, "play", Some(&boards), &boards, &activity);
    for viewer in SIDES {
        let view = &mut boards[viewer as usize];
        events.project(&game, viewer, Side::Corp, "play", String::new(), view);
        let rows = view["resources"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["kind"], "storedCredits");
        assert_eq!(rows[0]["amount"], -2);
        assert_eq!(rows[0]["reason"], "paid");
        assert_eq!(rows[0]["owner"], 1);
        assert_eq!(rows[0].get("bankUid").is_some(), viewer == Side::Corp);
    }
    let public = perspective::project(&boards, "public").unwrap();
    assert_eq!(public["resources"][0]["amount"], -2);
    assert!(public["resources"][0].get("bankUid").is_none());
}

#[test]
fn score_journal_retains_the_two_physical_copies_and_delayed_points() {
    use trace7_live::manual::{Activity, Cause, Origin, Rule, id};
    let game = fixed_game("stolen-agenda", "starter");
    let g = game.trusted_game();
    let print = id("project_vacheron").unwrap();
    let card = |i: usize| Source {
        print,
        ..Source::from(&g.corp.hand[i])
    };
    let [left, joined] = [card(0), card(1)];
    let mut before = SIDES.map(|side| board::view(&game, side));
    let mut after = before.clone();
    for i in 0..2 {
        before[i]["run"] = json!({"server":"hq"});
        before[i]["runner"]["scored"] = json!([{"uid":g.journal_handle(left),"id":print.name()}]);
        after[i]["runner"]["scored"] = json!([{"uid":g.journal_handle(joined),"id":print.name()}]);
    }
    let origin = Origin {
        invocation: 1,
        cause: Cause::Rule(Rule::Action),
    };
    let activity = Activity {
        events: vec![
            JournalEntry {
                id: 2,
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
                id: 3,
                parent: Some(2),
                origin,
                fact: Fact::Scored {
                    from: trace7_live::manual::Location::Hand,
                    card: joined,
                    side: Side::Runner,
                    points: 0,
                },
            },
            JournalEntry {
                id: 4,
                parent: Some(3),
                origin,
                fact: Fact::Counter {
                    card: joined,
                    kind: CounterKind::Agenda,
                    delta: -1,
                    remaining: 0,
                },
            },
        ],
    };
    let events = Events::derive(
        &game,
        Side::Runner,
        "choice",
        Some(&before),
        &after,
        &activity,
    );
    let view = &mut after[1];
    events.project(
        &game,
        Side::Runner,
        Side::Runner,
        "choice",
        String::new(),
        view,
    );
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
        events: vec![JournalEntry {
            id: 1,
            parent: None,
            origin: Origin {
                invocation: 1,
                cause: Cause::Rule(Rule::Action),
            },
            fact: Fact::Damage {
                kind: DamageType::Meat,
                amount: 1,
                lethal: false,
                lost: vec![card],
            },
        }],
    };
    let mut views = SIDES.map(|side| board::view(&game, side));
    let events = Events::derive(&game, Side::Corp, "choice", Some(&views), &views, &activity);
    for side in SIDES {
        let view = &mut views[side as usize];
        events.project(&game, side, Side::Corp, "choice", "Damage".into(), view);
        let hit = &view["events"][0];
        assert_eq!(hit["type"], "meat");
        assert_eq!(hit["lost"][0]["id"], card.print.name());
        assert_eq!(hit["lost"][0]["uid"].is_string(), side == Side::Runner);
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
    game.begin_recording();
    game.apply(Runner, game.revision(), play).unwrap();
    let mut played = SIDES.map(|side| board::view(&game, side));
    let events = Events::capture(&game, Runner, "play", Some(&prior), &played);
    let anchors = SIDES.map(|s| {
        events.project(
            &game,
            s,
            Runner,
            "play",
            String::new(),
            &mut played[s as usize],
        )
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
    game.begin_recording();
    assert_eq!(game.menu(Runner).len(), 2);
    game.apply(Runner, game.revision(), 0).unwrap(); // accept Steelskin's draw
    let mut after = SIDES.map(|side| board::view(&game, side));
    let mut events = Events::capture(&game, Runner, "choice", Some(&played), &after);
    events.anchors = anchors;
    for side in SIDES {
        let i = side as usize;
        let view = &mut after[i];
        events.project(&game, side, Runner, "choice", String::new(), view);
        let (n, play) = played[i]["events"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .find(|(_, e)| e["kind"] == "play")
            .unwrap();
        let play_event = prior[i]["eventCount"].as_u64().unwrap() + n as u64 + 1;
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
        assert_eq!(msg["cause"]["playAt"], play["at"]);
        assert_eq!(view["resources"][0]["action"], play["action"]);
    }
}
