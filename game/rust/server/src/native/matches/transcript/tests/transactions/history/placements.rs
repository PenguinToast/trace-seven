use super::*;
use trace7_rules::{corp_extra::orders::Choice as CorpChoice, runner::resource::Choice as Recover};

fn rig(rig: Value, ice: Value) -> Table {
    Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":SYNDICATE,"credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":5,"hand":["cleaver"],"deck":["cleaver","diesel","overclock"]},
        "rig":rig,
        "servers":[{"id":"rd","ice":ice}]
    }))
}

// deckPlacementLog:7
#[test]
fn buffer_drive_places_the_trashed_copy_only_on_consent_and_recovers_to_the_other_end() {
    for accept in [true, false] {
        let mut t = rig(
            json!(["buffer_drive",{"id":"solidarity_badge","counters":{"power":1}}]),
            json!([{"id":"tithe","rezzed":true}]),
        );
        t.game.set_priority([true; 2], false, false);
        let g = t.game.trusted_game();
        let card = g.runner.hand[0].uid;
        let drive = g.rig[0].uid;
        let recover = Action::Runner(Choice::Resource(Recover::Card(card)));
        t.step(Action::Run("rd".into()));
        if !accept {
            t.step(Action::Runner(Choice::Resource(Recover::Decline)));
            assert!(
                t.game
                    .trusted_game()
                    .runner
                    .discard
                    .iter()
                    .any(|p| p.uid == card)
            );
            for seat in VIEWERS {
                assert!(
                    !history(&t, seat, "events")
                        .iter()
                        .any(|e| e["kind"] == "order")
                );
            }
            t.step(Action::Ability {
                uid: drive,
                index: 0,
            });
        }
        t.step(recover);
        let stack = &t.game.trusted_game().runner.deck;
        assert_eq!(
            if accept { stack.last() } else { stack.first() }
                .unwrap()
                .uid,
            card
        );
        let key = if accept {
            "Runner puts {card} on the bottom of the stack"
        } else {
            "Runner puts {card} on top of the stack"
        };
        for seat in VIEWERS {
            let rows = history(&t, seat, "logMessages");
            let orders: Vec<_> = rows
                .iter()
                .filter(|row| mentions(&row["message"], key))
                .collect();
            assert_eq!(orders.len(), 1, "{rows:?}");
            assert_eq!(orders[0]["cause"]["id"], "buffer_drive");
            assert_eq!(
                orders[0]["message"]["args"]["0"]["args"]["card"]["args"]["0"],
                "Cleaver"
            );
            assert_eq!(
                history(&t, seat, "events")
                    .iter()
                    .filter(|e| e["kind"] == "order")
                    .count(),
                1
            );
        }
    }
}

// deckPlacementLog:30
#[test]
fn the_class_act_keeps_the_bottomed_card_anonymous_and_announces_it_before_the_draw() {
    let mut t = rig(json!(["the_class_act"]), json!([]));
    let uid = t.game.trusted_game().runner.deck[0].uid;
    t.step(Action::Draw);
    t.step(Action::Select(uid));
    assert_eq!(t.game.trusted_game().runner.deck.last().unwrap().uid, uid);
    for seat in VIEWERS {
        let rows = history(&t, seat, "logMessages");
        let [.., placement, draw] = rows.as_slice() else {
            panic!("{rows:?}")
        };
        assert_eq!(placement["cause"]["id"], "the_class_act");
        let action = &placement["message"]["args"]["0"];
        assert_eq!(
            action["key"],
            "Runner puts {card} on the bottom of the stack"
        );
        assert_eq!(action["args"]["card"], json!({"key":"a card"}));
        assert_eq!(draw["raw"], "runner draws 1 card");
        assert!(!placement.to_string().to_lowercase().contains("cleaver"));
    }
}

// deckPlacementLog:47
#[test]
fn lethe_names_only_faceup_archives_cards_at_the_time_of_recovery() {
    for faceup in [true, false] {
        let mut t = Table::position(json!({
            "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
            "corp":{"identity":SYNDICATE,"credits":5,"deck":["hedge_fund"],
                "discard":[{"id":"palisade","faceup":faceup}]},
            "runner":{"identity":CATALYST,"credits":5},
            "servers":[{"id":"rd","ice":[{"id":"lethe","rezzed":true}]}]
        }));
        let uid = t.game.trusted_game().corp.discard[0].uid;
        t.step(Action::Run("rd".into()));
        t.step(Action::Select(uid));
        t.step(Action::CorpChoice(CorpChoice::Bottom(false)));
        assert_eq!(t.game.trusted_game().corp.deck[0].uid, uid);
        for seat in VIEWERS {
            let rows = history(&t, seat, "logMessages");
            // A second subroutine may already be firing in this frame.
            let mut placements = rows
                .iter()
                .filter(|row| mentions(&row["message"], "Corp puts {card} on top of {server}"));
            let placement = placements.next().unwrap_or_else(|| panic!("{rows:?}"));
            assert!(placements.next().is_none());
            assert_eq!(placement["action"]["id"], "lethe", "{placement}");
            assert_eq!(placement["action"]["kind"], "subroutine");
            let event = history(&t, seat, "events")
                .into_iter()
                .find(|e| e["eventId"] == placement["cause"]["event"])
                .unwrap();
            assert_eq!(event["action"], placement["action"]);
            let action = &placement["message"]["args"]["0"];
            assert_eq!(action["key"], "Corp puts {card} on top of {server}");
            assert_eq!(action["args"]["server"]["key"], "R&D");
            let expected = if faceup {
                json!({"key":"@card","args":{"0":"Palisade"}})
            } else {
                json!({"key":"a card"})
            };
            assert_eq!(action["args"]["card"], expected);
            assert_eq!(placement.to_string().contains("Palisade"), faceup);
        }
    }
}
