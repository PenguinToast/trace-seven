//! A delivered frame contains the whole decision's events. Counts still
//! include previous frames and exclude decisions private to another seat.
use super::*;
use trace7_live::manual::{EventId, Location, Rule, cards::Central};

fn record(t: &Table, steps: impl IntoIterator<Item = Activity>) -> Vec<Frame> {
    let mut frames: Vec<Frame> = vec![];
    let mut tracks = None;
    let mut seq = 0;
    for mut step in steps {
        for e in &mut step.events {
            seq += 1;
            e.id = EventId::from_raw(seq);
        }
        let mut facts = Events::derive(&t.game, &step);
        facts.bind_slots(&Slots::capture(&t.game));
        if let Some(previous) = frames.last() {
            facts.offsets(&previous.seats);
        }
        let seats = SIDES.map(|seat| {
            let mut v = board::view(&t.game, seat);
            facts.project(&t.game, seat, Runner, "continue", &mut v);
            v
        });
        let (observers, next) = crate::native::matches::timeline::test_tracks(
            &t.game,
            facts,
            Runner,
            "continue",
            &seats,
            tracks.as_deref(),
        );
        tracks = Some(next);
        frames.push(Frame {
            seats,
            observers: Some(observers),
        });
    }
    frames
}
fn caption() -> Activity {
    gain_audit::journal([(Cause::Rule(Rule::Turn), Fact::StandaloneBreach(Central::Rd))])
}

#[test]
fn seventy_caption_only_steps_cannot_create_or_retire_a_draw_event() {
    let t = ledger::table(SYNDICATE, json!(["ice_wall"]), json!([]), json!([]), 5, 0);
    let card = Source::from(&t.game.trusted_game().runner.deck[0]);
    let draw = gain_audit::journal([(
        Cause::Rule(Rule::Turn),
        Fact::Draw {
            side: Runner,
            cards: vec![card],
        },
    )]);
    let frames = record(&t, std::iter::once(draw).chain((0..70).map(|_| caption())));
    let first = frames[0].view("runner");
    let event = &first["events"][0];
    assert_eq!(event["kind"], "draw");
    assert_eq!(event["cause"], json!({"kind":"rule","rule":"turn"}));
    assert!(event["eventId"].is_string());
    for (i, frame) in frames.iter().enumerate() {
        let v = frame.view("runner");
        assert_eq!(v["eventCount"], 1);
        assert_eq!(v["logCount"], i + 1);
        if i != 0 {
            assert_eq!(v["events"], json!([]));
        }
    }
    assert_eq!(&frames[0].view("runner")["events"][0], event);
}

#[test]
fn a_silent_burst_is_complete_then_the_next_delivery_has_only_the_new_event() {
    let t = ledger::table(SYNDICATE, json!(["ice_wall"]), json!([]), json!([]), 5, 0);
    let card = Source::from(&t.game.trusted_game().corp.deck[0]);
    let removals = |n| {
        gain_audit::journal((0..n).map(|_| {
            (
                Cause::Rule(Rule::Turn),
                Fact::Removed {
                    card,
                    from: Location::Deck,
                    public: false,
                    reason: Removal::Cleanup,
                },
            )
        }))
    };
    let frames = record(&t, [removals(64), caption(), removals(1)]);
    for viewer in ["corp", "runner", "public", "omni"] {
        let mut ids = std::collections::BTreeSet::new();
        for (i, (delivered, count, logs)) in [(64, 64, 0), (0, 64, 1), (1, 65, 1)]
            .into_iter()
            .enumerate()
        {
            let v = frames[i].view(viewer);
            assert_eq!(v["eventCount"], count);
            assert_eq!(v["logCount"], logs);
            let events = v["events"].as_array().unwrap();
            assert_eq!(events.len(), delivered);
            for event in events {
                assert_eq!(event["kind"], "remove");
                assert!(ids.insert(event["eventId"].as_str().unwrap().to_string()));
            }
        }
        assert_eq!(ids.len(), 65);
    }
}

#[test]
fn two_private_two_card_breaches_count_only_authorized_accesses_even_without_captions() {
    let t = ledger::table(
        SYNDICATE,
        json!(["spin_doctor", "spin_doctor"]),
        json!([]),
        json!([]),
        5,
        0,
    );
    let steps =
        (0..2).map(|_| {
            gain_audit::journal(t.game.trusted_game().corp.deck.iter().enumerate().map(
                |(i, card)| {
                    (
                        Cause::Rule(Rule::Access),
                        Fact::Accessed {
                            card: Source::from(card),
                            direct: false,
                            from: "rd".into(),
                            index: i + 1,
                            total: Some(2),
                            public: false,
                        },
                    )
                },
            ))
        });
    let frames = record(&t, steps);
    for viewer in ["corp", "runner", "omni", "public"] {
        let count = if matches!(viewer, "runner" | "omni") {
            2
        } else {
            0
        };
        let mut seen = std::collections::BTreeSet::new();
        for (i, frame) in frames.iter().enumerate() {
            let mut v = frame.view(viewer);
            v.as_object_mut()
                .unwrap()
                .retain(|k, _| !matches!(k.as_str(), "log" | "logMessages" | "logCount"));
            assert_eq!(v["eventCount"], count * (i + 1));
            let events = v["events"].as_array().unwrap();
            assert_eq!(events.len(), count);
            for e in events {
                assert_eq!(e["kind"], "run");
                assert_eq!(e["access"]["id"], "spin_doctor");
                assert!(seen.insert(e["eventId"].as_str().unwrap().to_owned()));
                assert!(e["access"].get("uid").is_none());
            }
            let delivered = events
                .iter()
                .filter(|e| !seen.contains(e["eventId"].as_str().unwrap()))
                .count();
            assert_eq!(delivered, 0);
        }
    }
}

#[test]
fn three_public_mode_actions_keep_the_original_activation_after_it_returns_to_hq() {
    use trace7_live::manual::{CorpChoice, cards::orders::modes::ModeId};
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":1,
        "corp":{"identity":SYNDICATE,"credits":5,"deck":["hedge_fund","ice_wall","palisade"]},
        "runner":{"identity":CATALYST,"credits":5,"deck":["diesel"]},
        "servers":[{"id":"remote1","root":[{"id":"wall_to_wall","rezzed":true}]}]
    }));
    let g = t.game.trusted_game();
    let wall = &g.server("remote1").unwrap().root[0];
    let source = wall.uid;
    let visible = g.handle(wall);
    let mut state = g.clone();
    state.objective = None;
    t.game = ManualMatch::opened(state);
    t.step(Action::Credit);
    t.step(Action::EndTurn);
    // Pass both end and start windows before choosing the first mode.
    for _ in 0..4 {
        if !t
            .game
            .menu(t.game.trusted_game().side)
            .contains(&Action::Continue)
        {
            break;
        }
        t.apply(Action::Continue);
    }
    assert_eq!(t.game.trusted_game().window(), None);
    t.step(Action::CorpChoice(CorpChoice::Mode(ModeId::Return)));
    let g = t.game.trusted_game();
    let returned = g.corp.hand.iter().find(|p| p.uid == source).unwrap();
    let private = g.handle(returned);
    assert_ne!(private, visible);
    for mode in [ModeId::Gain, ModeId::Draw] {
        t.step(Action::CorpChoice(CorpChoice::Mode(mode)));
    }
    for viewer in ["corp", "runner", "public", "omni"] {
        let actions = history(&t, viewer, "logMessages")
            .into_iter()
            .filter_map(|mut row| {
                (row["action"]["id"] == "wall_to_wall").then(|| row["action"].take())
            })
            .collect::<Vec<_>>();
        assert_eq!(actions.len(), 3, "{viewer}: {actions:?}");
        assert_eq!(actions[0]["kind"], "ability");
        assert_eq!(actions[0]["uid"], visible);
        assert_eq!(actions[1], actions[0]);
        assert_eq!(actions[2], actions[0]);
        if matches!(viewer, "runner" | "public") {
            assert!(
                t.frames
                    .iter()
                    .all(|frame| !frame.view(viewer).to_string().contains(&private))
            );
        }
    }
}

#[test]
fn private_play_captions_use_the_authorized_anchor_while_public_rule_reminders_follow_their_event()
{
    let t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":SYNDICATE,"credits":5,"hand":["hedge_fund"],"deck":["ice_wall"]},
        "runner":{"identity":CATALYST,"credits":5,"deck":["diesel"]}
    }));
    let g = t.game.trusted_game();
    let secret = Source::from(&g.corp.hand[0]);
    let play = Cause::Play(secret);
    let mut journal = gain_audit::journal([
        (
            play,
            Fact::Played {
                card: secret,
                from: Location::Hand,
                grant: None,
                click_cost: 1,
            },
        ),
        (
            Cause::Rule(Rule::Turn),
            Fact::Draw {
                side: Runner,
                cards: vec![Source::from(&g.runner.deck[0])],
            },
        ),
        (play, Fact::StandaloneBreach(Central::Rd)),
        (Cause::Rule(Rule::Turn), Fact::StandaloneBreach(Central::Hq)),
    ]);
    journal.events[0].origin.public_slot = false;
    journal.events[2].origin = journal.events[0].origin;
    journal.events[3].parent = Some(journal.events[1].id);
    let frames = record(&t, [journal]);
    for seat in ["corp", "runner", "public", "omni"] {
        let v = frames[0].view(seat);
        let links = v["events"].as_array().unwrap();
        let logs = v["logMessages"].as_array().unwrap();
        let draw = links.iter().find(|e| e["kind"] == "draw").unwrap();
        let row = logs.last().unwrap();
        assert_eq!(
            row["cause"],
            json!({"kind":"event","event":draw["eventId"]}),
            "{seat}: {row}"
        );
        let prior = &logs[logs.len() - 2];
        if matches!(seat, "corp" | "omni") {
            let played = links.iter().find(|e| e["kind"] == "play").unwrap();
            assert_eq!(prior["cause"]["kind"], "card");
            assert_eq!(prior["cause"]["id"], "hedge_fund");
            assert_eq!(prior["cause"]["playEvent"], played["eventId"]);
            assert_ne!(prior["cause"]["playEvent"], draw["eventId"]);
        } else {
            assert_eq!(prior["cause"], json!({"kind":"hidden"}), "{seat}: {prior}");
            assert!(!prior.to_string().contains("hedge_fund"));
            assert!(!prior.to_string().contains(&g.handle(&g.corp.hand[0])));
        }
    }
}
