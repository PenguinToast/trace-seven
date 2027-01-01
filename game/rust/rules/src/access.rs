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
fn leaving_a_private_rd_access_keeps_the_card_hidden_until_the_runner_reveals_it() {
    let mut g = table();
    let source = install(&mut g, "aeneas_informant");
    let print = id("pad_campaign").unwrap();
    g.corp.deck[0].id = print;
    breach(&mut g, "rd");
    g.apply(Action::Encounter(Choice::Leave)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.prompt.unwrap().source, source);
    let waiting = view::view(&g, Corp, &[]);
    assert!(waiting.get("accessing").is_none());
    assert!(waiting.get("promptMessage").is_none());
    let credits = g.runner.credits;
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.runner.credits, credits);
    assert!(!decline.revealed.contains(&print));
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.credits, credits + 1);
    assert!(g.revealed.contains(&print));
}

#[test]
fn required_access_trash_only_removes_leave_if_the_runner_can_pay() {
    let mut g = table();
    install(&mut g, "neutralize_all_threats");
    g.corp.deck[0].id = id("pad_campaign").unwrap();
    breach(&mut g, "rd");
    assert!(!g.actions().contains(&Action::Encounter(Choice::Leave)));
    g.runner.credits = 0;
    assert_eq!(g.actions(), [Action::Encounter(Choice::Leave)]);
}

#[test]
fn trashing_the_first_operation_retires_only_its_own_access_obligations() {
    let mut g = table();
    g.runner.identity.id = id("edward_kim_humanitys_hammer").unwrap();
    install(&mut g, "neutralize_all_threats");
    install(&mut g, "r_d_interface");
    let operation = id("measured_response").unwrap();
    g.corp.deck[0].id = operation;
    g.corp.deck[1].id = operation;
    let next = g.corp.deck[1].uid;
    let credits = g.runner.credits;

    breach(&mut g, "rd");
    let mut g = restore(&g);
    let order = Action::Runner(crate::runner::Choice::Order(g.runner.identity.uid));
    assert_eq!(g.actions().len(), 2);
    assert!(g.actions().contains(&order));
    g.apply(order).unwrap();
    assert_eq!(g.corp.discard.len(), 1);
    assert_eq!(g.corp.discard[0].id, operation);
    assert_eq!(g.runner.credits, credits);
    assert_eq!(g.accessed_card(), Some(next));
    assert!(g.actions().contains(&Action::Encounter(Choice::Trash(3))));
    g.apply(Action::Encounter(Choice::Leave)).unwrap();
    assert_eq!(g.corp.deck[0].uid, next);
    assert!(g.run.is_none());
}

#[test]
fn delayed_access_credits_fund_the_first_private_steal_after_restore() {
    let mut g = table();
    let print = id("power_to_the_people").unwrap();
    let p = &mut g.runner.hand[0];
    p.id = print;
    let play = Action::Play {
        uid: p.uid,
        cost: print.card().cost.unwrap_or_default(),
    };
    g.apply(play).unwrap();
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    g.runner.credits = 0;
    g.corp.deck[0].id = id("bellona").unwrap();
    let mut g = restore(&g);
    breach(&mut g, "rd");
    assert_eq!(g.runner.credits, 7);
    assert!(g.actions().contains(&Action::Encounter(Choice::Steal)));
    assert!(view::view(&g, Corp, &[]).get("accessing").is_none());
    assert!(g.runner_state.delayed.is_empty());
}

#[test]
fn bellona_blocks_an_unaffordable_steal_without_revealing_rd() {
    let mut g = table();
    g.corp.deck[0].id = id("bellona").unwrap();
    let agenda = g.corp.deck[0].uid;
    g.runner.credits = 4;
    let trash_bank = install(&mut g, "azimat");
    g.piece_mut(trash_bank).unwrap().credits = 1;
    breach(&mut g, "rd");
    let mut g = restore(&g);
    let leave = Action::Encounter(Choice::Leave);
    assert_eq!(g.actions(), std::slice::from_ref(&leave));
    let v = view::view(&g, Runner, &g.actions());
    assert_eq!(
        v["pickHintMessage"]["args"],
        serde_json::json!({"0":5,"1":4})
    );
    let hidden = view::view(&g, Corp, &[]);
    assert!(hidden.get("pickHintMessage").is_none());
    assert!(hidden.get("accessing").is_none());
    assert!(g.apply(Action::Encounter(Choice::Steal)).is_err());
    g.apply(leave).unwrap();
    assert_eq!(g.corp.deck[0].uid, agenda);
    assert_eq!((g.runner.credits, g.runner.points), (4, 0));
}

#[test]
fn bellona_quotes_an_optional_fee_and_charges_before_a_winning_steal() {
    let mut g = table();
    g.corp.deck[0].id = id("bellona").unwrap();
    let agenda = g.corp.deck[0].uid;
    g.runner.credits = 6;
    g.goal = 3;
    breach(&mut g, "rd");
    let steal = Action::Encounter(Choice::Steal);
    let leave = Action::Encounter(Choice::Leave);
    assert_eq!(g.actions(), [steal.clone(), leave.clone()]);
    let offer = view::action(&g, &steal);
    assert_eq!(
        offer["labelMessage"],
        serde_json::json!({"key":"@join","args":{"separator":" · ",
            "0":{"key":"Steal {0}","args":{"0":{"key":"@card","args":{"0":"Bellona"}}}},
            "1":{"key":"{0}₡","args":{"0":5}}
        }})
    );
    assert_eq!(offer["creditCost"], 5);
    assert_eq!(offer["poolAfter"], 1);
    let mut decline = restore(&g);
    decline.apply(leave).unwrap();
    assert_eq!(decline.corp.deck[0].uid, agenda);
    assert_eq!(decline.runner.credits, 6);
    let mut accept = restore(&g);
    accept.apply(steal).unwrap();
    assert_eq!(accept.runner.credits, 1);
    assert_eq!(accept.runner.scored[0].uid, agenda);
    assert_eq!(accept.winner, Some(Runner));
}

#[test]
fn bellona_allows_run_credits_and_restores_a_pending_steal_payment() {
    let mut g = table();
    g.corp.deck[0].id = id("bellona").unwrap();
    g.manual_funding[Runner as usize] = true;
    g.runner.credits = 4;
    g.bad_pub = 2;
    breach(&mut g, "rd");
    let steal = Action::Encounter(Choice::Steal);
    assert!(view::action(&g, &steal).get("poolAfter").is_none());
    g.apply(steal).unwrap();
    assert_eq!((g.runner.credits, g.runner.points), (4, 0));
    assert_eq!(
        view::view(&g, Runner, &[])["funding"]["reasonMessage"],
        serde_json::json!({"key":"@join","args":{"separator":" · ",
            "0":{"key":"Steal cost"},"1":{"key":"@card","args":{"0":"Bellona"}}
        }})
    );
    assert!(view::view(&g, Corp, &[]).get("funding").is_none());
    let mut g = restore(&g);
    g.apply(Action::Funding(2)).unwrap();
    assert_eq!((g.runner.credits, g.runner.points), (1, 3));
    assert!(g.funding.is_none());
}

#[test]
fn bellona_archives_preview_is_repriced_after_the_first_steal() {
    let mut g = table();
    g.runner.credits = 6;
    g.corp.discard = g.corp.hand.split_off(3);
    g.corp.discard.truncate(2);
    for p in &mut g.corp.discard {
        p.id = id("bellona").unwrap();
    }
    g.apply(Action::Run("archives".into())).unwrap();
    for _ in 0..20 {
        if g.run
            .as_ref()
            .is_some_and(|r| r.phase == Window::SelectAccess)
        {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    let first = Action::Encounter(Choice::Archives(g.corp.discard[0].uid));
    let picker = view::action(&g, &first);
    assert_eq!(picker["pickVerbMessage"]["key"], "Access · {0}₡ to steal");
    assert_eq!(picker["pickVerbMessage"]["args"]["0"], 5);
    g.apply(first).unwrap();
    g.apply(Action::Encounter(Choice::Steal)).unwrap();
    assert_eq!(g.runner.credits, 1);
    assert_eq!(g.actions(), [Action::Encounter(Choice::Leave)]);
    assert_eq!(g.corp.discard.len(), 1);
}

#[test]
fn bellona_pays_the_corp_only_when_scored() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Response;
    g.corp.clicks = 3;
    let uid = install(&mut g, "bellona");
    let agenda = g.piece_mut(uid).unwrap();
    agenda.rezzed = false;
    agenda.advancement = agenda.id.card().advancement.unwrap();
    let before = g.corp.credits;
    g.apply(Action::Score(uid)).unwrap();
    assert_eq!((g.corp.credits, g.corp.points), (before + 5, 3));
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
    assert_eq!(smart.run.unwrap().breach.access, Some(uid));

    breach(&mut g, "remote1");
    assert_eq!(g.side, Corp);
    let offered = g.actions();
    assert!(offered.contains(&Action::Answer(true)));
    g.manual_windows[Corp as usize] = false;
    let mut resumed = restore(&g);
    assert_eq!(resumed.actions(), offered);
    let mut paid = resumed.clone();
    paid.apply(Action::Answer(true)).unwrap();
    assert_eq!((paid.corp.credits, paid.runner.core), (2, 0));
    resumed.apply(Action::Answer(false)).unwrap();
    assert_eq!(resumed.run.unwrap().breach.access, Some(uid));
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
        assert_eq!(game.run.unwrap().breach.access, Some(uid));
    }
}
