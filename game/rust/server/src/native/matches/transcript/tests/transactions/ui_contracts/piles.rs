use super::*;
use trace7_rules::runner::Choice;

const SEATS: [&str; 4] = ["corp", "runner", "public", "omni"];
pub(super) fn witnessed(t: &Table, viewer: &str, kind: &str) -> Vec<Value> {
    t.frames
        .iter()
        .flat_map(|f| {
            let view = f.view(viewer);
            cards(&view["events"])
                .iter()
                .filter(|e| e["kind"] == kind)
                .cloned()
                .collect::<Vec<_>>()
        })
        .collect()
}

fn batch(t: &Table, card: &str, kind: &str, zone: &str, expected: &[&str]) {
    for viewer in SEATS {
        let all = witnessed(t, viewer, kind);
        let events = all
            .iter()
            .filter(|e| e[if kind == "aside" { "from" } else { "zone" }] == zone)
            .collect::<Vec<_>>();
        let mut names = Vec::new();
        for e in &events {
            assert_eq!(e["action"]["id"], card, "{viewer}: {e}");
            assert!(e["eventId"].is_string());
            assert!(e["action"]["key"].is_string());
            assert_eq!(e["action"]["key"], events[0]["action"]["key"]);
            if kind == "aside" {
                names.extend(cards(&e["ids"]).iter().map(|v| v.as_str().unwrap()));
            } else {
                names.push(e["id"].as_str().unwrap());
            }
        }
        assert_eq!(names, expected, "{viewer}: {all:?}");
    }
}

#[test]
fn archives_discloses_exactly_the_two_new_copies_and_one_combined_caption() {
    let mut data = setup(Runner);
    data["turns"] = 3.into();
    let down = json!({"id":"hedge_fund","faceup":false});
    data["corp"]["discard"] = json!(["hedge_fund", down, down]);
    let mut t = Table::position(data);
    let g = t.game.trusted_game();
    let ids = [1, 2].map(|i| g.uid(g.corp.discard[i].uid));
    t.smart();
    t.step(Action::Run("archives".into()));
    until(&mut t, |t| t.game.trusted_game().run.is_none());
    for seat in SEATS {
        let v = t.frames.last().unwrap().view(seat);
        let all = cards(&v["archivesRevealed"]);
        assert_eq!(all.len(), 2);
        for (face, id) in all.iter().zip(&ids) {
            assert_eq!(face["uid"], *id);
            assert_eq!(face["id"], "hedge_fund");
        }
        assert_eq!(
            cards(&v["statChanges"])
                .iter()
                .filter(|s| s["stat"] == "faceup")
                .count(),
            2
        );
        assert_eq!(
            t.lines(seat)
                .iter()
                .filter(|line| line.contains("Archives") && line.contains("Hedge Fund"))
                .count(),
            1
        );
    }
    t.step(Action::Credit);
    for seat in SEATS {
        let v = t.frames.last().unwrap().view(seat);
        assert_eq!(cards(&v["archivesRevealed"]).len(), 2);
        assert!(
            cards(&v["statChanges"])
                .iter()
                .all(|s| s["stat"] != "faceup")
        );
    }
    t.step(Action::Run("archives".into()));
    until(&mut t, |t| t.game.trusted_game().run.is_none());
    for seat in SEATS {
        let v = t.frames.last().unwrap().view(seat);
        assert!(v.get("archivesRevealed").is_none());
    }
}

#[test]
fn the_price_keeps_all_four_trashes_in_order_across_strike_fund_and_a_duplicate_install() {
    let mut p = setup(Runner);
    let stack = ["overclock", "overclock", "strike_fund", "cleaver"];
    p["runner"]["deck"] = json!(stack);
    p["runner"]["discard"] = json!(["cleaver"]);
    p["runner"]["hand"] = json!(["the_price"]);
    let mut t = Table::position(p);
    let copy = t.game.trusted_game().runner.deck[3].uid;
    let id = t.game.trusted_game().uid(copy);
    t.choose(|a| matches!(a, Action::Play { .. }));
    assert_eq!(t.last()[1]["focus"]["id"], "strike_fund");
    batch(&t, "the_price", "trash", "deck", &stack);
    let answer = t.game.menu(Runner)[0].clone();
    t.apply(answer);
    choose(&mut t, |a| a["card"] == id);
    assert!(t.game.trusted_game().rig.iter().any(|p| p.uid == copy));
    batch(&t, "the_price", "trash", "deck", &stack);
}

#[test]
fn gachapon_announces_the_prefix_once_then_removes_only_the_unselected_remainder() {
    let three = ["overclock", "overclock", "sure_gamble"];
    for n in [3, 6] {
        let mut p = setup(Runner);
        let stack = three.repeat(n / 3);
        p["runner"]["deck"] = json!(stack);
        p["rig"] = json!(["gachapon"]);
        let mut t = Table::position(p);
        t.choose(|a| matches!(a, Action::Ability { .. }));
        batch(&t, "gachapon", "aside", "deck", &stack);
        for _ in 0..6 {
            let g = t.game.trusted_game();
            if g.runner.resolving.is_empty() {
                break;
            }
            batch(&t, "gachapon", "remove", "aside", &[]);
            let pick = t.game.menu(g.side)[0].clone();
            t.apply(pick);
        }
        let g = t.game.trusted_game();
        assert_eq!(g.runner.deck.len(), 3);
        assert!(g.runner.resolving.is_empty());
        batch(&t, "gachapon", "aside", "deck", &stack);
        batch(
            &t,
            "gachapon",
            "remove",
            "aside",
            if n == 6 { &three } else { &[] },
        );
    }
}

#[test]
fn deep_dive_announces_exactly_eight_without_the_hidden_ninth_card() {
    let mut p = setup(Runner);
    p["runner"]["hand"] = json!(["deep_dive"]);
    let deck = [
        "hedge_fund",
        "petty_cash",
        "palisade",
        "hedge_fund",
        "ice_wall",
        "hedge_fund",
        "petty_cash",
        "ice_wall",
        "nico_campaign",
    ];
    p["corp"]["deck"] = json!(deck);
    let mut g = Table::position(p).game.trusted_game().clone();
    g.this_turn.successful = ["hq".into(), "rd".into(), "archives".into()].into();
    g.this_turn.ran = g.this_turn.successful.clone();
    let mut t = Table::new(ManualMatch::opened(g));
    t.choose(|a| matches!(a, Action::Play { .. }));
    batch(&t, "deep_dive", "aside", "deck", &deck[..8]);
}

#[test]
fn ashen_epilogue_removes_five_public_cards_without_exposing_its_draw() {
    let mut p = setup(Runner);
    p["runner"]["hand"] = json!(["ashen_epilogue"]);
    p["runner"]["deck"] = json!([
        "diesel",
        "cleaver",
        "overclock",
        "buzzsaw",
        "diesel",
        "diesel",
        "unity",
        "sure_gamble",
        "sure_gamble",
        "sure_gamble",
        "unity"
    ]);
    let mut t = Table::position(p);
    t.choose(|a| matches!(a, Action::Play { .. }));
    let g = t.game.trusted_game();
    let removed = g
        .runner
        .removed
        .iter()
        .map(|p| p.id.name())
        .filter(|id| *id != "ashen_epilogue")
        .collect::<Vec<_>>();
    assert_eq!(removed.len(), 5);
    batch(&t, "ashen_epilogue", "remove", "deck", &removed);
    for seat in ["corp", "public"] {
        let v = t.frames.last().unwrap().view(seat);
        let hand = cards(&v["runner"]["hand"]);
        assert!(!hand.is_empty() && hand.iter().all(|p| p.get("id").is_none()));
    }
}

#[test]
fn a_declined_bonus_preserves_the_private_look_in_omni_but_never_as_a_reveal() {
    let mut p = setup(Runner);
    let top = ["hedge_fund", "offworld_office", "ice_wall"];
    p["runner"]["hand"] = json!(["chrysopoeian_skimming"]);
    p["corp"]["deck"] = json!(top);
    p["corp"]["hand"] = json!([OFFICE]);
    let mut t = Table::position(p);
    t.choose(|a| matches!(a, Action::Play { .. }));
    t.choose(|a| matches!(a, Action::Answer(false) | Action::Runner(Choice::Decline)));
    for seat in SEATS {
        let events = witnessed(&t, seat, "look");
        if matches!(seat, "runner" | "omni") {
            assert_eq!(events.len(), 1);
            assert_eq!(events[0]["ids"], json!(top));
        } else {
            assert!(events.is_empty())
        }
        assert!(witnessed(&t, seat, "reveal").is_empty());
    }
}

#[test]
fn two_distinct_stack_reveals_with_same_title_keep_the_hand_handles_private() {
    use trace7_live::manual::{Location, Rule};
    let mut p = setup(Runner);
    p["runner"]["deck"] = json!(["cleaver", "overclock", "sure_gamble", "sure_gamble"]);
    let t = Table::position(p);
    let mut g = t.game.trusted_game().clone();
    let batch = g.runner.deck[..3].iter().map(|p| p.id).collect();
    let reveal = |side, ids| Fact::Reveal {
        side,
        ids,
        from: Some(Location::Deck),
        by_source: false,
    };
    let take = |g: &mut trace7_rules::Game, single| {
        let mut p = g.runner.deck.remove(2);
        g.rotate(&mut p);
        let source = Source::from(&p);
        let uid = g.handle(&p);
        g.runner.hand.push(p);
        (
            uid,
            Fact::ToHand {
                card: source,
                from: Location::Deck,
                public: false,
                revealed: single,
            },
        )
    };
    let (chosen, first) = take(&mut g, false);
    let print = g.runner.deck[2].id;
    let (last, second) = take(&mut g, true);
    assert_ne!(chosen, last);
    let mut events = gain_audit::journal(
        [
            reveal(Corp, batch),
            first,
            reveal(Runner, vec![print]),
            second,
        ]
        .into_iter()
        .map(|fact| (Cause::Rule(Rule::Action), fact)),
    );
    events.events[3].parent = Some(events.events[2].id);
    let frame = gain_audit::project(&t, g, &events);
    for viewer in SEATS {
        let v = frame.view(viewer);
        let [group, moved, single, linked] = cards(&v["events"]) else {
            panic!("missing public reveal or movement")
        };
        assert_eq!(group["kind"], "reveal");
        assert_eq!(group["side"], "corp");
        assert_eq!(group["ids"], json!(["cleaver", "overclock", "sure_gamble"]));
        assert_eq!(single["ids"], json!(["sure_gamble"]));
        assert_eq!(single["side"], "runner");
        assert!(moved.get("revealed").is_none());
        assert_eq!(linked["revealed"], true);
        assert_eq!(linked["revealEvent"], single["eventId"]);
        assert!(moved.get("revealEvent").is_none());
        for (movement, id) in [(moved, &chosen), (linked, &last)] {
            assert_eq!(movement["kind"], "transfer");
            assert_eq!(movement["from"], "deck");
            assert_eq!(movement["destination"], "hand");
            if matches!(viewer, "runner" | "omni") {
                assert_eq!(movement["handUid"], *id);
            } else {
                assert!(movement.get("handUid").is_none());
            }
        }
    }
}

#[test]
fn a_paid_access_trash_waits_for_the_signed_destination_on_reopen() {
    for shuffle in [false, true] {
        let mut data = setup(Runner);
        data["runner"]["identity"] = "rene_loup_arcemont_party_animal".into();
        data["runner"]["deck"] = json!(["diesel", "sure_gamble"]);
        data["servers"] = json!([{
            "id":"remote1", "root":[{"id":"marilyn_campaign","rezzed":true,"counters":{"credit":6}}]
        }]);
        let mut t = Table::position(data);
        t.step(Action::Run("remote1".into()));
        until(&mut t, |t| menu(t).iter().any(|a| a["access"] == "trash"));
        let moves = crate::native::matches::timeline::Decision::recorded_details(&t.game, Runner);
        let charge = moves.iter().find(|m| m["kind"] == "trash").unwrap();
        assert_eq!(charge["credits"], 3);
        assert_eq!(charge["card"]["id"], "marilyn_campaign");
        choose(&mut t, |a| a["access"] == "trash" && a["creditCost"] == 3);
        let g = t.game.trusted_game();
        assert_eq!(g.side, Corp);
        assert!(g.has_trash_destination());
        assert!(board::menu(&signed(&t), &t.game, Runner).is_empty());
        assert_eq!((g.runner.credits, g.runner.hand.len()), (12, 3));
        assert!(g.corp.discard.is_empty());
        choose(&mut t, |a| a["answer"] == shuffle);
        let g = t.game.trusted_game();
        assert!(!g.has_trash_destination());
        assert_eq!((g.runner.credits, g.runner.hand.len()), (13, 4));
        for seat in SEATS {
            let events = witnessed(&t, seat, "trash");
            assert_eq!(events.len(), 1, "{seat}");
            assert_eq!(events[0]["id"], "marilyn_campaign");
            assert_eq!(events[0]["destination"].as_str(), shuffle.then_some("deck"));
        }
        assert_eq!(
            g.corp
                .deck
                .iter()
                .any(|p| p.id.name() == "marilyn_campaign"),
            shuffle
        );
        assert_eq!(
            g.corp
                .discard
                .iter()
                .any(|p| p.id.name() == "marilyn_campaign"),
            !shuffle
        );
    }
}
