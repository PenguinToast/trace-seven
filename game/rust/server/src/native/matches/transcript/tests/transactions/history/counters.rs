use super::*;

fn agenda(id: &str, root: Value, other: Value) -> Table {
    Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity": id,"credits":12,"deck":["hedge_fund"],"hand":["seamless_launch"],
                "discard":["seamless_launch"]},
        "runner":{"identity": CATALYST,"credits":5},
        "servers":[{"id":"remote1","root":[root]},{"id":"remote2","root":[other]}]
    }))
}

// counterLog:5
#[test]
fn a_basic_advance_and_a_two_counter_placement_are_distinct_and_keep_the_target_hidden() {
    let mut t = agenda(SYNDICATE, json!("offworld_office"), json!("urtica_cipher"));
    let target = t.game.trusted_game().server("remote1").unwrap().root[0].uid;
    t.step(Action::Advance(target));
    t.choose(|a| matches!(a, Action::Play { .. }));
    t.step(Action::Select(target));
    assert_eq!(t.game.trusted_game().piece(target).unwrap().advancement, 3);
    for viewer in VIEWERS {
        let rows = history(&t, viewer, "logMessages");
        assert_eq!(
            rows.iter()
                .filter(|r| r["cause"] == rule("advance"))
                .count(),
            1,
            "{rows:?}"
        );
        let placed: Vec<_> = rows
            .iter()
            .filter(|r| mentions(&r["message"], "Corp places {counter} on a facedown card"))
            .collect();
        assert_eq!(placed.len(), 1, "{rows:?}");
        assert_eq!(placed[0]["cause"]["id"], "seamless_launch");
        assert_eq!(
            placed[0]["message"]["args"]["0"]["args"]["counter"]["args"]["n"],
            2
        );
        assert!(
            !t.lines(viewer)
                .iter()
                .any(|s| s.contains("Offworld Office"))
        );
    }
}

// counterLog:23
#[test]
fn only_scoring_a_waiting_agenda_reports_issuaqs_power() {
    let id = "issuaq_adaptics_sustaining_diversity";
    for waited in [false, true] {
        let root = json!({"id":"offworld_office","counters":{"advancement":4}});
        let setup = agenda(id, root, json!("urtica_cipher"));
        let mut g = setup.game.trusted_game().clone();
        let target = g.server("remote1").unwrap().root[0].uid;
        // Puzzle installs default to a prior turn.
        g.piece_mut(target).unwrap().installed = g.serial - u32::from(waited);
        let mut t = Table::new(ManualMatch::opened(g));
        t.step(Action::Score(target));
        if !t.game.trusted_game().trigger_order().is_empty() {
            let identity = t.game.trusted_game().corp.identity.uid;
            t.step(Action::Select(identity));
        }
        assert_eq!(
            t.game.trusted_game().corp.identity.power,
            i16::from(waited),
            "{:?}",
            t.game.menu(Corp)
        );
        for viewer in VIEWERS {
            let rows = history(&t, viewer, "logMessages");
            let power: Vec<_> = rows
                .iter()
                .filter(|r| mentions(&r["message"], "{n} power counter"))
                .collect();
            assert_eq!(power.len(), usize::from(waited), "{rows:?}");
            if waited {
                assert!(power[0]["message"].to_string().contains("Issuaq"));
            }
        }
    }
}

// counterLog:39
#[test]
fn padmas_optional_charge_precedes_the_environmental_testing_payment() {
    let padma = "captain_padma_isbister_intrepid_explorer";
    for accepted in [false, true] {
        let mut t = Table::position(json!({
            "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
            "corp":{"identity":SYNDICATE,"credits":5,"deck":["hedge_fund"]},
            "runner":{"identity":padma,"credits":5},
            "rig":[{"id":"environmental_testing","counters":{"power":3}}]
        }));
        let uid = t.game.trusted_game().rig[0].uid;
        t.step(Action::Run("rd".into()));
        t.step(Action::Runner(if accepted {
            Choice::Pick(uid)
        } else {
            Choice::Pass
        }));
        let g = t.game.trusted_game();
        assert_eq!(g.runner.discard.iter().any(|p| p.uid == uid), accepted);
        assert_eq!(g.rig.iter().any(|p| p.uid == uid), !accepted);
        for viewer in VIEWERS {
            let rows = history(&t, viewer, "logMessages");
            let charges: Vec<_> = rows
                .iter()
                .enumerate()
                .filter(|(_, r)| r["cause"]["id"] == padma)
                .collect();
            assert_eq!(charges.len(), usize::from(accepted), "{rows:?}");
            if accepted {
                let (at, line) = charges[0];
                assert!(
                    line["message"]
                        .to_string()
                        .contains("Environmental Testing")
                );
                assert!(
                    rows[at + 1..]
                        .iter()
                        .any(|r| r["cause"]["id"] == "environmental_testing"
                            && mentions(&r["message"], "Runner gains {credits}")),
                    "{rows:?}"
                );
            }
        }
    }
}

// resourceChanges:540
#[test]
fn advance_reports_only_the_selected_bank_after_payment() {
    // The Root has the payment permission assigned to the TS stand-in bank.
    let mut t = agenda(
        SYNDICATE,
        json!("offworld_office"),
        json!({"id":"the_root","rezzed":true,"counters":{"credit":3}}),
    );
    t.game.set_manual_funding([true; 2]);
    let g = t.game.trusted_game();
    let target = &g.server("remote1").unwrap().root[0];
    let bank = &g.server("remote2").unwrap().root[0];
    let uid = target.uid;
    let handle = g.handle(target);
    let bank_id = json!({"uid":g.handle(bank),"id":"the_root"});
    let credits = bank.credits;
    for (paid, source) in [(0, json!("pool")), (1, bank_id)] {
        t.step(Action::Advance(uid));
        assert!(t.last()[Runner as usize].get("advancements").is_none());
        t.step(Action::Funding(paid));
        assert_eq!(
            t.last()[Runner as usize]["advancements"],
            json!([{"uid":handle,"amount":1,"source":source}])
        );
    }
    let g = t.game.trusted_game();
    assert_eq!(g.piece(uid).unwrap().advancement, 2);
    assert_eq!(g.server("remote2").unwrap().root[0].credits, credits - 1);
}

// resourceChanges:561
#[test]
fn two_copies_in_archives_do_not_rebind_an_advancement_to_an_earlier_play() {
    let mut t = agenda(SYNDICATE, json!("urtica_cipher"), json!("offworld_office"));
    let g = t.game.trusted_game();
    let target = &g.server("remote1").unwrap().root[0];
    let uid = target.uid;
    let card = &g.corp.hand[0];
    let play = card.uid;
    let expected = json!([{"uid":g.handle(target),"amount":2,"source":{"uid":g.handle(card),"id":"seamless_launch"}}]);
    t.choose(|a| matches!(a, Action::Play { .. }));
    assert!(t.last()[Runner as usize].get("advancements").is_none());
    t.step(Action::Select(uid));
    let g = t.game.trusted_game();
    assert_eq!(g.piece(uid).unwrap().advancement, 2);
    assert!(g.corp.discard.iter().any(|p| p.uid == play));
    assert_eq!(
        g.corp
            .discard
            .iter()
            .filter(|p| p.id.name() == "seamless_launch")
            .count(),
        2
    );
    for v in t.last() {
        assert_eq!(v["advancements"], expected);
    }
    t.step(Action::Credit);
    assert!(t.last()[Runner as usize].get("advancements").is_none());
}
