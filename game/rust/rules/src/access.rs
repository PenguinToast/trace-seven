use super::{
    Game,
    Side::{Corp, Runner},
};
use crate::{
    Action, Phase, id,
    run::{Choice, Window},
    test_support::{install, restore, table},
    view,
};
fn breach(g: &mut Game, server: &str) {
    g.apply(Action::Run(server.into())).unwrap();
    for _ in 0..20 {
        if g.prompt.is_some() || g.run.as_ref().is_some_and(|r| r.phase == Window::Access) {
            return;
        }
        g.apply(Action::Continue).unwrap();
    }
    panic!("access not reached")
}

#[test]
fn an_access_can_score_a_non_agenda_without_stealing_or_offer_to_remove_it() {
    let mut g = table();
    g.corp.deck[0].id = id("nightmare_archive").unwrap();
    let uid = g.corp.deck[0].uid;
    breach(&mut g, "rd");
    assert_eq!(g.phase, Phase::Choice);
    for seat in [Corp, Runner] {
        assert_eq!(
            view::view(&g, seat, &[])["accessing"]["id"],
            "nightmare_archive"
        );
    }
    let mut alt = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.points, -1);
    assert_eq!(g.runner.scored[0].uid, uid);
    assert!(!g.stolen_this_turn);
    assert!(g.run.is_none());
    alt.apply(Action::Answer(false)).unwrap();
    assert_eq!(alt.corp.removed[0].uid, uid);
    assert_eq!(alt.runner.core, 1);
    assert_eq!(alt.runner.points, 0);
    assert!(alt.run.is_none());
}

#[test]
fn scoring_or_removing_an_installed_card_clears_its_installation() {
    let mut g = table();
    let uid = install(&mut g, "nightmare_archive");
    let mut p = g.take(uid).unwrap();
    p.rezzed = false;
    p.installed = g.serial;
    p.runner_seen = true;
    p.advancement = 1;
    let mut remote = crate::Server::new("remote1".to_owned());
    remote.root.push(p);
    g.servers.push(remote);
    breach(&mut g, "remote1");
    for yes in [true, false] {
        let mut resumed = restore(&g);
        resumed.apply(Action::Answer(yes)).unwrap();
        let moved = if yes {
            &resumed.runner.scored[0]
        } else {
            &resumed.corp.removed[0]
        };
        assert_eq!(moved.uid, uid);
        assert_eq!((moved.installed, moved.advancement), (0, 0));
        assert!(!moved.runner_seen);
    }
}

#[test]
fn a_restored_access_offer_checks_the_source_owner_and_the_responding_seat() {
    let mut g = table();
    g.corp.deck[0].id = id("nightmare_archive").unwrap();
    breach(&mut g, "rd");
    let mut wrong_owner = restore(&g);
    wrong_owner.prompt.as_mut().unwrap().owner = Runner;
    g.side = Corp;
    for mut invalid in [wrong_owner, g] {
        assert!(invalid.actions().is_empty());
        assert!(invalid.bind("seed", ["starter"; 2]).is_err());
        assert!(invalid.apply(Action::Answer(true)).is_err());
        assert_eq!(invalid.runner.points, 0);
    }
}

#[test]
fn after_a_steal_run_credits_pay_first_and_the_winning_agenda_ends_immediately() {
    let mut g = table();
    g.corp.identity.id = id("thule_subsea_safety_below").unwrap();
    g.corp.deck[0].id = id("ontological_dependence").unwrap();
    g.runner.credits = 1;
    g.bad_pub = 1;
    breach(&mut g, "rd");
    let steal = Action::Encounter(Choice::Steal);
    let mut win = g.clone();
    win.runner.points = win.goal - 1;
    win.apply(steal.clone()).unwrap();
    assert_eq!(win.winner, Some(Runner));
    assert!(win.prompt.is_none());
    g.apply(steal).unwrap();
    let clicks = g.runner.clicks;
    let mut alt = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(
        (g.runner.credits, g.runner.clicks, g.runner.core),
        (0, clicks - 1, 0)
    );
    alt.apply(Action::Answer(false)).unwrap();
    assert_eq!(
        (alt.runner.credits, alt.runner.clicks, alt.runner.core),
        (1, clicks, 1)
    );
    let p = &alt.runner.scored[0];
    assert_eq!(alt.requirement(p), p.id.card().advancement.unwrap() - 1);
}

fn ambush(advancement: i16) -> (Game, crate::Uid) {
    let mut g = table();
    let uid = install(&mut g, "cerebral_overwriter");
    let mut p = g.take(uid).unwrap();
    p.rezzed = false;
    p.advancement = advancement;
    let mut remote = crate::Server::new("remote1".to_owned());
    remote.root.push(p);
    g.servers.push(remote);
    (g, uid)
}

#[test]
fn smart_timing_can_skip_an_empty_ambush_but_cannot_withdraw_a_saved_offer() {
    let (mut g, uid) = ambush(0);
    let mut smart = restore(&g);
    smart.manual_windows[Corp as usize] = false;
    breach(&mut smart, "remote1");
    assert!(smart.prompt.is_none());
    assert_eq!(smart.run.unwrap().access, Some(uid));

    breach(&mut g, "remote1");
    assert_eq!(g.side, Corp);
    g.manual_windows[Corp as usize] = false;
    let mut resumed = restore(&g);
    resumed.apply(Action::Answer(false)).unwrap();
    assert_eq!(resumed.run.unwrap().access, Some(uid));
    assert_eq!(resumed.corp.credits, 5);
}

#[test]
fn declining_a_paid_ambush_keeps_the_same_access_and_costs_nothing() {
    let (mut g, uid) = ambush(2);
    breach(&mut g, "remote1");
    assert_eq!(g.side, Corp);
    let mut no = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    no.apply(Action::Answer(false)).unwrap();
    assert_eq!((g.corp.credits, g.runner.core), (2, 2));
    assert_eq!((no.corp.credits, no.runner.core), (5, 0));
    for game in [g, no] {
        assert_eq!(game.side, Runner);
        assert_eq!(game.run.unwrap().access, Some(uid));
    }
}
