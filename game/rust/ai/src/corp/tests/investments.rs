//! An unrezzed defense is a choice to invest in this threat, not an
//! automatic debit. Spend paid layers only for a lock that can matter.
use super::office::*;
use crate::decide;
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
    Uid, id,
};

fn approach(t: &mut Office, wall: Uid) {
    let s = t.site(wall);
    let clicks = t.game.runner.clicks;
    t.game.side = Runner;
    t.game.active = Runner;
    t.game.phase = Phase::Action;
    t.game.runner.clicks += 1;
    t.apply(Action::Run(s));
    assert_eq!(t.game.runner.clicks, clicks);
    for _ in 0..12 {
        if t.game.side == Corp
            && t.observe()
                .offers
                .iter()
                .any(|a| a.kind == "rez" && a.card == t.handle(wall))
        {
            return;
        }
        t.apply(Action::Continue);
    }
    panic!("no approach rez for {wall:?}")
}

#[test]
fn leave_a_funded_fracter_to_pay_the_toll_but_protect_assets_and_other_servers() {
    let defends = |event: bool, gate: bool, credits, asset: bool| {
        let mut t = Office::listed(&[("gauss", 1), ("pinhole_threading", 1)]);
        let ice = t.put("palisade", "new");
        t.rig("gauss");
        t.game.serial += 1;
        t.game.corp.credits = 3;
        t.game.runner.credits = credits;
        t.game.runner.clicks = 3;
        if gate {
            t.put("manegarm_skunkworks", &t.site(ice));
        }
        if asset {
            t.put("nico_campaign", &t.site(ice));
        }
        approach(&mut t, ice);
        let mut v = t.observe();
        if event {
            v.run.as_mut().unwrap().source = Some(id("pinhole_threading").unwrap());
        }
        let choice = decide(&v, &t.memory, t.context()).unwrap();
        v.offers[choice.index].card == t.handle(ice)
    };
    assert!(!defends(false, false, 7, false));
    assert!(defends(true, false, 7, false));
    assert!(!defends(false, true, 7, false));
    assert!(defends(false, true, 1, false));
    assert!(defends(false, true, 7, true));
}

fn lock(t: &mut Office, ice: Uid) -> bool {
    approach(t, ice);
    let card = t.handle(ice);
    t.choose(|a| a.kind == "rez" && a.card == card);
    for _ in 0..12 {
        if t.game.side != Corp || t.game.phase != Phase::Choice {
            break;
        }
        t.step();
    }
    t.game
        .printed_ability_lock(t.piece(ice))
        .is_some_and(|(_, lock)| lock.subtype == "bioroid")
}

#[test]
fn keep_a_paid_palisade_unless_the_lock_stops_the_last_click() {
    for fracter in [false, true] {
        let mut t = Office::listed(&[("gauss", 1), ("euler", 1)]);
        let wall = t.live("palisade", "new");
        let ice = t.put("hakarl_1_0", "hq");
        t.add("send_a_message");
        if fracter {
            t.rig("gauss");
        }
        t.game.serial += 1;
        t.rig("euler");
        t.add("sure_gamble");
        t.game.runner.points = t.game.goal_for(Runner) - 3;
        t.game.runner.clicks = 1;
        t.game.runner.credits = 9;
        t.game.corp.credits = 5;
        let locked = lock(&mut t, ice);
        assert_eq!(t.piece(wall).rezzed, fracter);
        assert_eq!(locked, !fracter);
    }
}
#[test]
fn lock_a_second_bioroid_when_there_is_time_to_pivot_to_the_scoring_room() {
    let mut t = Office::listed(&[("gauss", 1)]);
    let tyr = t.live("tyr", "new");
    t.put("offworld_office", &t.site(tyr));
    let wall = t.live("palisade", "new");
    let ice = t.put("hakarl_1_0", "hq");
    t.rig("gauss");
    t.game.runner.clicks = 3;
    t.game.corp.credits = 5;
    let locked = lock(&mut t, ice);
    assert!(t.piece(tyr).rezzed && !t.piece(wall).rezzed && locked);
}
