//! tests/ai/policy.test.ts. Restrict the first tests to basic clicks,
//! matching the independent policy inputs used in the reference scenarios.
use super::office::Office;
use crate::{ARCHITECT, Memory, Seat, decide};
use trace7_rules::observation::OfferKind;
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
    id,
    observation::Offer,
    run::Window,
};

fn actor(runner: bool) -> Office {
    let mut t = Office::prepared(crate::tests::pilot::Pilot::rig(if runner {
        Runner
    } else {
        Corp
    }));
    t.practice = false;
    t.game.phase = Phase::Action;
    t.game.corp.clicks = 3;
    if runner {
        t.game.active = Runner;
        t.game.side = Runner;
    }
    t
}
fn think(t: &Office) -> Offer {
    let mut v = t.observe();
    v.offers.retain(|a| {
        !matches!(
            a.kind,
            OfferKind::Rez | OfferKind::Ability | OfferKind::Score
        )
    });
    let i = decide(&v, &t.memory, t.context()).unwrap().index;
    v.offers.swap_remove(i)
}

#[test]
fn a_flooded_short_deck_still_waits_for_a_funded_scoring_room() {
    for level in 0..=ARCHITECT {
        let mut t = actor(false);
        t.level = level;
        t.game.corp.deck.truncate(2);
        for _ in 0..5 {
            t.add("offworld_office");
        }
        t.game.corp.clicks = 2;
        t.game.corp.credits = 5;
        assert_ne!(think(&t).kind, "play", "{level}");
        let wall = t.put("pharos", "new");
        assert_ne!(think(&t).kind, "play", "{level}");
        t.game.corp.credits = 11;
        assert_eq!(think(&t).server, Some(t.site(wall)), "{level}");
    }
}

#[test]
fn reserve_the_rez_credits_and_do_not_advance_an_already_scorable_copy() {
    let mut t = actor(false);
    let wall = t.put("pharos", "new");
    let p = t.put("offworld_office", &t.site(wall));
    t.game.piece_mut(wall).unwrap().advancement = 1;
    t.add("seamless_launch");
    t.game.corp.credits = 7;
    t.game.corp.clicks = 1;
    assert_ne!(think(&t).kind, "advance");
    t.game.piece_mut(p).unwrap().advancement = 4;
    assert_ne!(think(&t).card, t.handle(p));
}

#[test]
fn prefer_a_score_from_a_two_advance_agenda_even_without_defense() {
    let mut t = actor(false);
    let p = t.add("greenmail");
    assert_eq!(think(&t).card, t.handle(p));
    let q = t.put("greenmail", "new");
    t.game.corp.clicks = 2;
    assert_eq!(think(&t).card, t.handle(q));
}

#[test]
fn only_the_new_copy_has_the_first_turn_scoring_lock() {
    let mut t = actor(false);
    t.game.corp.clicks = 2;
    let fresh = t.put("vulnerability_audit", "new");
    t.game.piece_mut(fresh).unwrap().advancement = 2;
    assert_ne!(think(&t).card, t.handle(fresh));
    let older = t.put("vulnerability_audit", "new");
    let prior = t.game.serial - 2;
    let p = t.game.piece_mut(older).unwrap();
    p.installed = prior;
    p.advancement = 2;
    assert_eq!(think(&t).card, t.handle(older));
}

#[test]
fn draw_to_survive_the_possible_advanced_ambush_then_attack() {
    let mut t = actor(true);
    let uid = t.put("urtica_cipher", "new");
    t.game.piece_mut(uid).unwrap().advancement = 2;
    for _ in 0..3 {
        t.add("sure_gamble");
    }
    assert_eq!(think(&t).kind, "draw");
    t.add("sure_gamble");
    assert_eq!(think(&t).server, Some(t.site(uid)));
}

#[test]
fn install_a_temporary_answer_then_retry_the_failed_remote() {
    let mut t = actor(true);
    let p = t.put("offworld_office", "new");
    t.game.piece_mut(p).unwrap().advancement = 1;
    let site = t.site(p);
    t.live("palisade", &site);
    let uid = t.add("mayfly");
    for _ in 0..4 {
        t.add("sure_gamble");
    }
    t.game.runner.clicks = 2;
    let v = t.observe();
    t.memory.runs.observe(&v, ARCHITECT);
    t.memory.runs.recalled_visits().insert(site.clone(), 1);
    assert_eq!(think(&t).card, t.handle(uid));
    t.rig("mayfly");
    t.game.runner.clicks = 1;
    assert_eq!(think(&t).server, Some(site));
}

#[test]
fn do_not_sell_the_last_breaker_of_a_class_for_income() {
    let mut t = actor(true);
    let p = t.add("spec_work");
    t.rig("num");
    t.rig("cleaver");
    let value = |t: &Office| {
        let v = t.observe();
        let a = v.offers.iter().find(|a| a.card == t.handle(p)).unwrap();
        Seat::new(&v, &Memory::default(), t.context()).play(a)
    };
    assert!(value(&t) < 0);
    t.rig("boi_tata");
    assert!(value(&t) > 0);
}

#[test]
fn include_all_installed_programs_before_budgeting_for_the_last_breaker() {
    let mut t = actor(true);
    t.identity("jinteki_restoring_humanity");
    t.game.runner.identity.id = id("captain_padma_isbister_intrepid_explorer").unwrap();
    let wall = t.put("ballista", "new");
    let site = t.site(wall);
    t.put("la_costa_grid", &site);
    t.rig("orca");
    t.rig("k2cp_turbine");
    let p = t.rig("coalescence");
    t.game.piece_mut(p).unwrap().power = 1;
    t.game.runner.credits = 9;
    t.game.corp.credits = 6;
    for name in ["swift", "overclock", "sure_gamble", "sure_gamble"] {
        t.add(name);
    }
    let drill = t.add("mayfly");
    let r = t.observe().runner;
    assert_eq!(r.max_memory, r.memory);
    assert_eq!(think(&t).server, Some(site));
    t.rig("dzmz_optimizer");
    t.rig("dzmz_optimizer");
    let r = t.observe().runner;
    assert_eq!(r.max_memory - r.memory, 2);
    assert_eq!(think(&t).card, t.handle(drill));
}

#[test]
fn include_the_live_rez_surcharge_in_the_remote_reserve() {
    for event in [false, true] {
        let mut t = actor(true);
        let wall = t.put("palisade", "new");
        t.put("send_a_message", &t.site(wall));
        t.put("whitespace", "rd");
        t.game.corp.credits = 6;
        if event {
            let p = t.add("tread_lightly");
            let handle = t.handle(p);
            t.choose(|a| a.kind == "play" && a.card == handle);
            if t.game.run.is_none() {
                t.choose(|a| a.mode.as_deref() == Some("rd"));
            }
        } else {
            t.apply(Action::Run("rd".into()));
        }
        for _ in 0..16 {
            if t.game.side == Corp
                && t.game
                    .run
                    .as_ref()
                    .is_some_and(|r| r.phase == Window::ApproachIce)
            {
                break;
            }
            t.pass();
        }
        let v = t.observe();
        assert_eq!(v.side, Corp);
        let chosen = decide(&v, &Memory::default(), t.context()).unwrap();
        assert_eq!(
            v.offers[chosen.index].kind,
            if event { "continue" } else { "rez" }
        );
    }
}
mod encounters;
