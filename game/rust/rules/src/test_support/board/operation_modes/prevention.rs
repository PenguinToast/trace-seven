//! Printed prevention offers, prices and outcomes from preventionChoices.
//! Each decision is applied to the original game and an independent restore.
use super::super::{
    identity::copy,
    program_audit::{fixture as rig, put},
    roots::explicit,
};
use super::*;
use crate::{
    DamageType::{self, Core, Meat, Net},
    view,
};
use serde_json::{Value, json};

#[track_caller]
fn hit(b: &mut Board, n: usize, kind: DamageType) {
    b.game.damage(n, kind).unwrap();
    b.game.settle().unwrap();
}

fn quote(b: &Board, kind: DamageType, amount: usize) -> Vec<Value> {
    let g = &b.game;
    let board = view::view(g, g.side, &g.actions());
    let actions = board["actions"].as_array().unwrap();
    let damage = &board["incomingDamage"];
    assert_eq!(damage["amount"], amount, "{actions:?}");
    assert_eq!(
        damage["type"],
        match kind {
            Core => "core",
            Meat => "meat",
            Net => "net",
        }
    );
    let restored = b.reopen().offers();
    assert_eq!(*actions, restored);
    let mut declines = 0;
    let mut offered = Vec::new();
    for action in actions {
        assert_eq!(action["kind"], "choice");
        let terms = &action["terms"];
        let numbered = action["mode"].is_number();
        if numbered {
            assert_eq!(action["pickPurpose"], "preventDamage");
        } else {
            assert!(action["answer"].is_boolean());
            assert_eq!(actions.len(), 2);
        }
        if action["answer"] == false || action["mode"] == 0 {
            assert!(terms.is_null());
            declines += 1;
            continue;
        }
        let prevention = &terms["prevention"];
        let n = prevention["amount"]
            .as_u64()
            .unwrap_or_else(|| panic!("{action:?}")) as usize;
        assert!((1..=amount).contains(&n));
        if numbered {
            assert_eq!(action["mode"], n);
        }
        assert_ne!(terms["cost"].is_object(), prevention["gain"].is_object());
        assert_eq!(terms["effect"], json!({"key":"Prevent {0}","args":{"0":n}}));
        offered.push(action.clone());
    }
    assert_eq!(declines, 1);
    assert!(!offered.is_empty());
    offered
}

#[track_caller]
fn prevent(b: &mut Board, kind: DamageType, incoming: usize, n: usize) {
    let offers = quote(b, kind, incoming);
    let offer = offers
        .iter()
        .find(|a| a["terms"]["prevention"]["amount"] == n)
        .unwrap_or_else(|| panic!("{offers:?}"));
    let action = if offer["answer"] == true {
        Action::Answer(true)
    } else {
        Action::Prevent(n)
    };
    explicit(b, action);
}

fn hq(b: &mut Board) {
    finish(b);
    explicit(b, Action::Run("hq".into()));
}

#[test]
fn airblade_power_and_condenser_revenue_price_the_remaining_damage_separately() {
    let mut b = rig();
    let air = put(&mut b, "airbladex_jsrf_ed");
    let condenser = live(&mut b, "prana_condenser", "new");
    let credits = b.game.corp.credits;
    hq(&mut b);
    hit(&mut b, 4, Net);
    assert_eq!(b.game.side, Runner);
    let offers = quote(&b, Net, 4);
    let power = piece(&b, air).power;
    for a in &offers {
        let terms = &a["terms"];
        assert_eq!(
            terms["cost"],
            json!({"key":"{0} power","args":{"0":a["mode"]}})
        );
        assert_eq!(terms["detail"].is_object(), a["mode"] == power);
    }
    assert_eq!(offers.last().unwrap()["mode"], 3);
    explicit(&mut b, Action::Prevent(3));
    assert_eq!(b.game.side, Corp);
    let benefit = &quote(&b, Net, 1)[0]["terms"]["prevention"];
    assert_eq!(benefit["amount"], 1);
    assert_eq!(
        benefit["gain"],
        json!({"key":"@join","args":{"separator":" · ","0":{"key":"Gain {0}₡","args":{"0":3}},"1":{"key":"{0} power","args":{"0":"+1"}}}})
    );
    explicit(&mut b, Action::Answer(true));
    assert!(b.game.winner.is_none());
    assert!(has(&b.game.runner.discard, air));
    assert_eq!(piece(&b, condenser).power, 1);
    assert_eq!(b.game.corp.credits, credits + 3);
}

#[test]
fn heartbeat_can_trash_harbinger_without_moving_it_to_the_heap() {
    let mut b = rig();
    let beat = put(&mut b, "heartbeat");
    let harbinger = put(&mut b, "harbinger");
    hit(&mut b, 1, Core);
    prevent(&mut b, Core, 1, 1);
    explicit(&mut b, Action::Select(harbinger));
    assert_eq!(b.game.runner.core, 0);
    assert!(installed(&b, beat));
    assert!(!piece(&b, harbinger).faceup);
}

#[test]
fn full_prevention_consumes_exactly_the_listed_source_or_price() {
    for (name, kind, n) in [
        ("biometric_spoofing", Core, 2),
        ("jarogniew_mercs", Meat, 4),
        ("net_shield", Net, 1),
        ("deus_x", Net, 2),
        ("crash_space", Meat, 3),
        ("reboot_crash_space", Meat, 3),
        ("plascrete_carapace", Meat, 4),
    ] {
        let mut b = rig();
        let p = put(&mut b, name);
        let credits = b.game.runner.credits;
        hit(&mut b, n, kind);
        prevent(&mut b, kind, n, n);
        let retained = name == "net_shield";
        assert_eq!(
            b.game.runner.credits,
            credits - i16::from(retained),
            "{name}"
        );
        assert_eq!(installed(&b, p), retained, "{name}");
        assert_eq!(has(&b.game.runner.discard, p), !retained, "{name}");
        assert!(b.game.winner.is_none(), "{name}");
    }
}

#[test]
fn partial_prevention_leaves_one_net_damage_to_resolve() {
    let mut b = rig();
    let bio = put(&mut b, "bio_modeled_network");
    let grip = hand(&mut b, "sure_gamble");
    hit(&mut b, 3, Net);
    prevent(&mut b, Net, 3, 2);
    assert!(has(&b.game.runner.discard, bio));
    assert!(has(&b.game.runner.discard, grip));
    assert!(b.game.runner.hand.is_empty());
    assert!(b.game.winner.is_none());
}

#[test]
fn caldera_and_feedback_filter_charge_the_quoted_type_specific_prices() {
    for kind in [Net, Core] {
        for name in ["caldera", "feedback_filter"] {
            let mut b = rig();
            let p = put(&mut b, name);
            b.game.runner.credits = 6;
            hit(&mut b, 2, kind);
            prevent(&mut b, kind, 2, 2);
            let trash = kind == Core && name == "feedback_filter";
            assert_eq!(b.game.runner.credits, if trash { 6 } else { 0 });
            assert_eq!(installed(&b, p), !trash);
            assert_eq!(has(&b.game.runner.discard, p), trash);
            assert_eq!(b.game.runner.core, 0);
        }
    }
}

#[test]
fn monolith_trashes_the_chosen_program_and_the_remaining_damage_takes_the_other() {
    for kind in [Net, Core] {
        for name in ["monolith", "reboot_monolith"] {
            let mut b = rig();
            put(&mut b, name);
            let programs = ["cloak", "sahasrara"].map(|p| hand(&mut b, p));
            hit(&mut b, 2, kind);
            prevent(&mut b, kind, 2, 1);
            explicit(&mut b, Action::Select(programs[0]));
            assert_eq!(b.game.runner.core, u8::from(kind == Core));
            for card in programs {
                assert!(has(&b.game.runner.discard, card));
            }
            assert!(b.game.winner.is_none());
        }
    }
}

#[test]
fn sacrificial_clone_preserves_the_program_and_virtual_resource_only() {
    for name in ["sacrificial_clone", "reboot_sacrificial_clone"] {
        let mut b = rig();
        let clone = put(&mut b, name);
        let grip = hand(&mut b, "sure_gamble");
        let hardware = put(&mut b, "akamatsu_mem_chip");
        let program = put(&mut b, "cache");
        let vir = put(&mut b, "ice_carver");
        b.game.runner.tags = 2;
        hit(&mut b, 7, Meat);
        prevent(&mut b, Meat, 7, 7);
        for p in [hardware, clone, grip] {
            assert!(has(&b.game.runner.discard, p));
        }
        assert!(installed(&b, program) && installed(&b, vir));
        assert_eq!(b.game.runner.tags, 0);
        assert_eq!(b.game.runner.credits, 0);
        assert!(b.game.winner.is_none());
    }
}

#[test]
fn paparazzi_prevents_meat_but_not_net_damage() {
    let mut b = rig();
    put(&mut b, "paparazzi");
    hit(&mut b, 9, Meat);
    assert!(b.game.winner.is_none());
    hit(&mut b, 1, Net);
    assert_eq!(b.game.reason.as_deref(), Some("flatline"));
}

#[test]
fn ramujan_mills_the_protected_core_damage_from_the_stack() {
    let mut b = rig();
    let ram = put(&mut b, "ramujan_reliant_550_bmi");
    let before = b.game.runner.deck.len();
    hit(&mut b, 1, Core);
    prevent(&mut b, Core, 1, 1);
    assert!(has(&b.game.runner.discard, ram));
    assert_eq!(b.game.runner.deck.len(), before - 1);
    assert_eq!(b.game.runner.core, 0);
}

#[test]
fn guru_can_be_retained_once_and_then_prevents_even_without_funds() {
    let mut b = rig();
    let guru = put(&mut b, "guru_davinder");
    b.game.runner.credits = 4;
    hit(&mut b, 5, Net);
    explicit(&mut b, Action::Answer(true));
    assert_eq!(b.game.runner.credits, 0);
    hit(&mut b, 5, Meat);
    assert!(has(&b.game.runner.discard, guru));
    assert!(b.game.winner.is_none());
}

#[test]
fn the_noble_path_applies_automatic_prevention_during_its_run() {
    let mut b = rig();
    let mut event = copy(&mut b, "the_noble_path");
    let source = event.uid;
    event.faceup = true;
    b.game.runner.resolving.push(event);
    hq(&mut b);
    b.game.run.as_mut().unwrap().source = Some(source);
    hit(&mut b, 4, Core);
    assert_eq!(b.game.runner.core, 0);
    assert!(b.game.winner.is_none());
}

#[test]
fn sanctuary_pays_with_the_entire_grip_to_stop_meat_damage() {
    let mut b = rig();
    let citadel = put(&mut b, "citadel_sanctuary");
    hand(&mut b, "sure_gamble");
    hit(&mut b, 5, Meat);
    prevent(&mut b, Meat, 5, 5);
    assert!(has(&b.game.runner.discard, citadel));
    assert!(b.game.runner.hand.is_empty());
}

#[test]
fn on_the_lam_is_a_live_preventer_only_as_a_hosted_condition() {
    let mut b = rig();
    let host = put(&mut b, "tech_trader");
    let card = copy(&mut b, "on_the_lam");
    let lam = card.uid;
    b.game.attach_condition(card, host).unwrap();
    let credits = b.game.runner.credits;
    hit(&mut b, 3, Core);
    prevent(&mut b, Core, 3, 3);
    assert_eq!(b.game.runner.credits, credits + 1);
    assert!(has(&b.game.runner.discard, lam));
    assert!(installed(&b, host));
    assert_eq!(b.game.runner.core, 0);
}

#[test]
fn recon_drone_only_pays_for_the_access_damage_before_declining_the_steal() {
    let mut b = rig();
    let drone = put(&mut b, "recon_drone");
    top(&mut b, "fetal_ai");
    let before = b.game.runner.credits;
    explicit(&mut b, Action::Run("rd".into()));
    for _ in 0..24 {
        if b.game.prevention.is_some() {
            break;
        }
        explicit(&mut b, Action::Continue);
    }
    prevent(&mut b, Net, 2, 2);
    explicit(&mut b, Action::Encounter(crate::run::Choice::Leave));
    assert!(has(&b.game.runner.discard, drone));
    assert_eq!(b.game.runner.credits, before - 2);
    assert!(b.game.runner.scored.is_empty());
}

#[test]
fn muresh_prevents_only_the_first_meat_damage_batch_of_the_turn() {
    for (name, n) in [("muresh_bodysuit", 1), ("reboot_muresh_bodysuit", 2)] {
        let mut b = rig();
        put(&mut b, name);
        hit(&mut b, n, Meat);
        assert!(b.game.winner.is_none());
        assert!(b.game.prevention.is_none());
        hit(&mut b, 1, Meat);
        assert_eq!(b.game.reason.as_deref(), Some("flatline"));
    }
}

#[test]
fn tori_charges_two_to_replace_all_three_net_with_one_core_damage() {
    for name in ["tori_hanzo", "reboot_tori_hanzo"] {
        let mut b = rig();
        let tori = live(&mut b, name, "hq");
        hand(&mut b, "sure_gamble");
        hq(&mut b);
        let credits = b.game.corp.credits;
        b.game.damage_from(tori, 3, Net).unwrap();
        b.game.settle().unwrap();
        let offers = quote(&b, Net, 3);
        assert_eq!(offers[0]["terms"]["prevention"]["amount"], 3);
        assert_eq!(offers[0]["terms"]["detail"]["key"], "Do 1 core damage");
        explicit(&mut b, Action::Answer(true));
        assert_eq!(b.game.runner.core, 1);
        assert_eq!(b.game.corp.credits, credits - 2);
    }
}

#[test]
fn contingent_trace_does_not_quote_a_guaranteed_reduction() {
    for successful in [false, true] {
        let mut b = rig();
        let p = put(&mut b, "no_one_home");
        for _ in 0..3 {
            hand(&mut b, "sure_gamble");
        }
        hit(&mut b, 2, Net);
        let offers = b.offers();
        assert!(offers.iter().all(|a| a["terms"]["prevention"].is_null()));
        let detail = &offers[0]["terms"]["detail"];
        assert_eq!(detail["args"]["0"]["key"], "Trace unsuccessful");
        assert_eq!(
            detail["args"]["1"],
            json!({"key":"Prevent {0}","args":{"0":2}})
        );
        explicit(&mut b, Action::Answer(true));
        explicit(&mut b, Action::Bid(if successful { 2 } else { 0 }));
        explicit(&mut b, Action::Bid(0));
        assert_eq!(b.game.runner.hand.len(), if successful { 1 } else { 3 });
        assert!(has(&b.game.runner.discard, p));
    }
}

#[test]
fn every_registered_damage_preventer_has_a_price_and_outcome_case() {
    use crate::{
        Effect, Event,
        cards::behavior::{BranchChoice, Decision, Label, Payment},
        definition,
    };
    use std::collections::BTreeSet;
    // The operation and access opt-outs run before the hit exists. Inspect
    // those typed choices too, even if they have no before-damage trigger.
    let mut b = rig();
    let uid = hand(&mut b, "hedge_fund");
    let printed: BTreeSet<_> = trace7_catalog::prints()
        .filter_map(|id| {
            let d = definition(id)?;
            let before = d.prevention.is_some()
                || d.triggers
                    .iter()
                    .any(|t| matches!(t.on, Event::FirstNetDamageHere | Event::BeforeNetDamage));
            let opt_out = id.card().side == Corp
                && d.triggers.iter().any(|trigger| {
                    if d.callback(trigger.on).is_none() {
                        return false;
                    }
                    b.game.piece_mut(uid).unwrap().id = id;
                    b.game
                        .ask(Runner, Corp, uid, Effect::Resolve(trigger.on))
                        .unwrap();
                    let answer = b.game.decision_for(uid, trigger.on);
                    b.game.prompt = None;
                    b.game.phase = Phase::Action;
                    let Ok(Decision::Choose(choice)) = answer else {
                        return false;
                    };
                    matches!(
                        choice.yes.choice,
                        BranchChoice::Confirm {
                            label: Label::Prevent(..) | Label::PreventForClicks { .. },
                            ..
                        }
                    ) || matches!(choice.yes.payment, Payment::AvoidDamage { .. })
                });
            (before || opt_out).then(|| id.name())
        })
        .collect();
    assert_eq!(
        printed,
        BTreeSet::from([
            "airbladex_jsrf_ed",
            "prana_condenser",
            "mr_hendrik",
            // The same typed pre-hit payment is covered by transactions::avoidance.
            "thule_subsea_safety_below",
            "measured_response",
            "heartbeat",
            "biometric_spoofing",
            "jarogniew_mercs",
            "net_shield",
            "deus_x",
            "crash_space",
            "reboot_crash_space",
            "plascrete_carapace",
            "bio_modeled_network",
            "caldera",
            "feedback_filter",
            "monolith",
            "reboot_monolith",
            "sacrificial_clone",
            "reboot_sacrificial_clone",
            "paparazzi",
            "ramujan_reliant_550_bmi",
            "guru_davinder",
            "the_noble_path",
            "citadel_sanctuary",
            "on_the_lam",
            "recon_drone",
            "muresh_bodysuit",
            "reboot_muresh_bodysuit",
            "tori_hanzo",
            "reboot_tori_hanzo",
            "no_one_home",
        ])
    );
}
