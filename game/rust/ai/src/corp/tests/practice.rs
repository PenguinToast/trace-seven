//! tests/ai/worldsPractice.test.ts. The seat knows the public opponent
//! registration. All subsequent choices go back through the same policy.
use super::office::{Office, pool};
use crate::{List, Memory, Offer, Seat, tests::pilot::Pilot};
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
    Uid, id,
};

const MAGDALENE: &str = "magdalene_keino_chemutai_cryptarchitect";

fn kill() -> List {
    pool(&[
        ("public_trail", 1),
        ("end_of_the_line", 1),
        ("hedge_fund", 3),
    ])
}
fn safe() -> List {
    pool(&[("hedge_fund", 3)])
}
fn runner(identity: Option<&str>) -> Office {
    let mut t = Office::prepared(Pilot::rig(Runner));
    if let Some(print) = identity {
        t.game.runner.identity.id = id(print).unwrap();
    }
    t.opponent = kill();
    t
}
fn count(t: &Office, print: &str) -> usize {
    t.game.rig.iter().filter(|p| p.id.name() == print).count()
}
fn add(t: &mut Office, print: &str, n: usize) {
    for _ in 0..n {
        t.add(print);
    }
}

fn action(t: &Office) -> Offer {
    t.pick()
}
fn respond(t: &mut Office) -> Offer {
    let v = t.observe();
    let d = crate::decide(&v, &Memory::default(), t.context()).unwrap();
    let a = t.game.actions()[d.index].clone();
    t.apply(a);
    v.offers.into_iter().nth(d.index).unwrap()
}
fn discard(t: &mut Office) {
    t.game.runner.clicks = 0;
    t.apply(Action::EndTurn);
    for _ in 0..60 {
        if t.game.active != Runner || t.game.winner.is_some() {
            return;
        }
        if t.game.side == Corp || t.game.actions().contains(&Action::Continue) {
            t.pass();
        } else {
            respond(t);
        }
    }
    panic!("discard stalled {:?}", t.game.actions());
}
#[test]
fn opening_clicks_are_worth_a_ritual_only_with_a_sustainable_stack() {
    let mut t = runner(Some(MAGDALENE));
    let ritual = t.add("ritual");
    assert_eq!(action(&t).card, t.handle(ritual));
    t.game.runner.clicks = 2;
    assert_ne!(action(&t).card, t.handle(ritual));
    t.game.runner.clicks = 4;
    t.game.runner.deck.truncate(1);
    assert_ne!(action(&t).card, t.handle(ritual));
}
#[test]
fn use_installed_income_before_paying_for_a_second_copy() {
    let mut t = runner(None);
    let live = t.rig("coalescence");
    t.game.piece_mut(live).unwrap().power = 3;
    let spare = t.add("coalescence");
    t.game.runner.credits = 2;
    assert_eq!(action(&t).card, t.handle(live));
    t.game.piece_mut(live).unwrap().power = 0;
    assert_eq!(action(&t).card, t.handle(spare));
    t.rig("conduit");
    t.rig("unity");
    assert_ne!(action(&t).card, t.handle(spare));
}
#[test]
fn a_missing_breaker_is_discarded_for_install_only_if_affordable() {
    for cash in [1, 2] {
        let mut t = runner(Some(MAGDALENE));
        t.opponent = safe();
        let gauss = t.add("gauss");
        add(&mut t, "pinhole_threading", 5);
        t.game.runner.credits = cash;
        discard(&mut t);
        assert_eq!(t.game.rig.iter().any(|p| p.uid == gauss), cash == 2);
        assert_eq!(t.game.runner.hand.iter().any(|p| p.uid == gauss), cash == 1);
        assert_eq!(t.game.runner.credits, if cash == 2 { 0 } else { cash });
    }
}
#[test]
fn the_discarded_copy_can_be_installed_even_with_one_left_in_grip() {
    let mut t = runner(Some(MAGDALENE));
    add(&mut t, "simulchip", 2);
    add(&mut t, "pinhole_threading", 4);
    t.game.runner.credits = 1;
    discard(&mut t);
    assert_eq!(count(&t, "simulchip"), 1);
    assert_eq!(
        t.game
            .runner
            .hand
            .iter()
            .filter(|p| p.id.name() == "simulchip")
            .count(),
        1
    );
    assert_eq!(t.game.runner.credits, 0);
}
#[test]
fn a_first_program_discount_replaces_spent_income_in_full_memory() {
    let mut t = runner(Some(MAGDALENE));
    t.rig("dzmz_optimizer");
    let spent = t.rig("coalescence");
    t.game.piece_mut(spent).unwrap().power = 0;
    for _ in 0..10 {
        if trace7_rules::runner::unused_memory(&t.game) == 0 {
            break;
        }
        t.rig("fermenter");
    }
    assert_eq!(trace7_rules::runner::unused_memory(&t.game), 0);
    t.game.serial += 2;
    let gauss = t.add("gauss");
    add(&mut t, "pinhole_threading", 5);
    t.game.runner.credits = 1;
    discard(&mut t);
    assert!(t.game.rig.iter().any(|p| p.uid == gauss));
    assert!(t.game.runner.discard.iter().any(|p| p.uid == spent));
    assert_eq!(t.game.runner.credits, 0);
}
#[test]
fn a_second_discount_needs_enough_remaining_programs_it_can_make_cheaper() {
    for card in ["fermenter", "gauss"] {
        let mut t = runner(Some(MAGDALENE));
        t.rig("dzmz_optimizer");
        t.game.runner.deck.clear();
        for _ in 0..3 {
            t.top(card);
        }
        t.top("deep_dive");
        t.add("dzmz_optimizer");
        add(&mut t, "pinhole_threading", 5);
        t.own = pool(&[
            ("dzmz_optimizer", 2),
            (card, 3),
            ("deep_dive", 1),
            ("pinhole_threading", 5),
        ]);
        discard(&mut t);
        assert_eq!(
            count(&t, "dzmz_optimizer"),
            if card == "gauss" { 2 } else { 1 }
        );
    }
}
#[test]
fn a_bonus_click_can_cost_core_damage_only_with_sustainable_grip_and_no_tag_threat() {
    let mut t = runner(Some(MAGDALENE));
    let boost = t.add("basilar_synthgland_2kvj");
    add(&mut t, "pinhole_threading", 3);
    t.opponent = safe();
    assert_eq!(action(&t).card, t.handle(boost));
    t.opponent = kill();
    assert_ne!(action(&t).card, t.handle(boost));
    t.opponent = safe();
    t.game.runner.tags = 1;
    assert_ne!(action(&t).card, t.handle(boost));
    t.game.runner.tags = 0;
    t.game.runner.hand.remove(0);
    assert_ne!(action(&t).card, t.handle(boost));
}

fn settle(t: &mut Office) {
    for _ in 0..100 {
        if t.game.winner.is_some()
            || t.game.phase == Phase::Action && t.game.run.is_none()
            || t.game.active != Runner
        {
            return;
        }
        if t.game.phase == Phase::Response && t.game.can_combine() {
            t.game.combine().unwrap();
            continue;
        }
        let menu = t.game.actions();
        if t.game.side == Corp || t.game.phase == Phase::Response {
            let chosen = menu
                .iter()
                .find(|a| matches!(a, Action::Continue))
                .unwrap_or(&menu[0])
                .clone();
            t.apply(chosen);
        } else {
            respond(t);
        }
    }
    panic!("stalled at {:?}", t.game.actions());
}
fn play(t: &mut Office, uid: Uid) {
    let handle = t.handle(uid);
    t.choose(|a| a.kind == "play" && a.card == handle);
    settle(t);
}
fn use_mode(t: &mut Office, uid: Uid, mode: Option<&'static str>) {
    let handle = t.handle(uid);
    t.choose(|a| {
        a.kind == "ability" && a.card == handle && mode.is_none_or(|m| a.ability_mode == Some(m))
    });
    settle(t);
}
fn archives(t: &mut Office) {
    t.apply(Action::Run("archives".into()));
    settle(t);
    assert!(!t.game.this_turn.successful.is_empty());
}
fn stolen(t: &Office, uid: Uid) -> bool {
    t.game.runner.scored.iter().any(|p| p.uid == uid)
}

mod responses;
mod rigs;
