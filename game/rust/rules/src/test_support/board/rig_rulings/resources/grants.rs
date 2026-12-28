//! A hosted identity supplies rules text. Every action and observation
//! still belongs to the installed resource.
use super::*;
use crate::test_support::board::ice_rows::restore;

fn hosted(name: &str) -> (Game, Uid, Uid) {
    let mut g = setup();
    g.runner.identity.id = id("the_catalyst_convention_breaker").unwrap();
    let owner = add(&mut g, "dj_fenris");
    let guest = host_guest(&mut g, owner, name);
    (g, owner, guest)
}

#[test]
fn the_host_orders_both_liza_instructions_once_across_reopening() {
    let (mut g, owner, guest) = hosted("liza_talking_thunder_prominent_legislator");
    let other = rig(&mut g, "desperado");
    let credits = g.runner.credits;
    approach(&mut g, "archives");
    drive(&mut g, |g| at(g, Window::Success), |_, _| None);
    let order = |uid| Encounter(Choice::Order(uid));
    assert!(g.actions().contains(&order(owner)));
    assert!(g.actions().contains(&order(other)));
    assert!(!g.actions().contains(&order(guest)));
    assert!(g.runner.hand.is_empty());
    for mut branch in [restore(&g), g] {
        branch.apply(order(other)).unwrap();
        drive(&mut branch, done, |_, _| None);
        assert_eq!(branch.runner.credits, credits + 1);
        assert_eq!((branch.runner.hand.len(), branch.runner.tags), (2, 1));
        approach(&mut branch, "archives");
        drive(&mut branch, done, |_, _| None);
        assert_eq!(branch.runner.credits, credits + 2);
        assert_eq!((branch.runner.hand.len(), branch.runner.tags), (2, 1));
    }
}

#[test]
fn a_suppressed_grant_misses_the_first_central_even_after_it_returns() {
    let (mut g, owner, _) = hosted("liza_talking_thunder_prominent_legislator");
    g.runner_state.muted.push((owner, g.serial));
    for _ in 0..2 {
        approach(&mut g, "archives");
        drive(&mut g, done, |_, _| None);
        assert_eq!((g.runner.hand.len(), g.runner.tags), (0, 0));
        g.runner_state.muted.clear();
    }
}

#[test]
fn an_install_subject_uses_the_same_granted_text_for_matching_and_dispatch() {
    let (mut g, owner, _) = hosted("noise_hacker_extraordinaire");
    let deck = g.corp.deck.len();
    rig(&mut g, "corroder");
    assert_eq!(g.corp.deck.len(), deck);
    rig(&mut g, "datasucker");
    assert_eq!(g.corp.deck.len(), deck - 1);
    g.runner_state.muted.push((owner, g.serial));
    rig(&mut g, "datasucker");
    assert_eq!(g.corp.deck.len(), deck - 1);
}

#[test]
fn the_resource_owns_quetzals_break_and_turn_limit() {
    let (mut g, owner, guest) = hosted("quetzal_free_spirit");
    let ice = rez(&mut g, "hadrians_wall", "hq");
    encounter(&mut g, ice);
    let action = ability(&g, owner).unwrap();
    assert!(ability(&g, guest).is_none());
    for mut branch in [restore(&g), g] {
        branch.apply(action.clone()).unwrap();
        assert_eq!(piece(&branch, owner).used, Some(branch.serial));
        assert_eq!(piece(&branch, guest).used, None);
        // Older paid encounters retained the use on the hosted identity.
        let mut older = branch.clone();
        older.piece_mut(owner).unwrap().used = None;
        older.piece_mut(guest).unwrap().used = Some(older.serial);
        let resumed = restore(&older);
        assert_eq!(piece(&resumed, owner).used, Some(resumed.serial));
        assert_eq!(piece(&resumed, guest).used, None);
        assert_eq!(
            crate::observation::turn_limits(&branch, piece(&branch, owner), Runner),
            Some(vec![("Break 1", true)])
        );
        drive(&mut branch, done, |_, _| None);
        assert!(ability(&branch, owner).is_none());
        encounter(&mut branch, ice);
        assert!(ability(&branch, owner).is_none());
    }
}

#[test]
fn phoenix_observes_only_the_turns_first_success_after_a_resolved_subroutine() {
    let (mut g, owner, _) = hosted("ryo_phoenix_ono_out_of_the_ashes");
    add(&mut g, "hedge_fund");
    add(&mut g, "hedge_fund");
    rez(&mut g, "tithe", "hq");
    grip(&mut g, 4);
    let credits = g.runner.credits;
    for blocked in [true, false] {
        let mut branch = restore(&g);
        if blocked {
            branch.runner_state.muted.push((owner, branch.serial));
        }
        for _ in 0..2 {
            approach(&mut branch, "hq");
            drive(&mut branch, done, |_, _| None);
            branch.runner_state.muted.clear();
            assert_eq!(branch.runner.credits, credits + i16::from(!blocked));
            assert_eq!(branch.corp.hand.len(), 2 - usize::from(!blocked));
            let limits = crate::observation::turn_limits(&branch, piece(&branch, owner), Corp);
            assert_eq!(limits, Some(vec![("Credit and HQ trash", true)]));
            branch = restore(&branch);
        }
    }
}

#[test]
fn a_resource_can_start_wus_search_and_install_the_chosen_program() {
    let (mut g, owner, guest) = hosted("kabonesa_wu_netspace_thrillseeker");
    let program = top(&mut g, "corroder");
    let credits = g.runner.credits;
    let clicks = g.runner.clicks;
    assert!(ability(&g, guest).is_none());
    activate(&mut g, owner);
    for mut branch in [restore(&g), g] {
        drive(&mut branch, done, |g, m| {
            if !has(&g.rig, program) {
                target(g, m, program).or_else(|| prefer(m, Answer(true)))
            } else {
                None
            }
        });
        assert!(has(&branch.rig, program));
        assert_eq!(branch.runner.clicks, clicks - 1);
        assert_eq!(branch.runner.credits, credits - 1);
        for gone in [false, true] {
            let mut end = restore(&branch);
            if gone {
                end.return_to_hand(owner).unwrap();
                settle(&mut end);
                assert!(!has(&end.hosted, guest));
            } else {
                end.runner_state.muted.push((owner, end.serial));
            }
            let mut end = restore(&end);
            runner::turn_end(&mut end).unwrap();
            settle(&mut end);
            assert!(has(&end.runner.removed, program));
            assert!(!has(&end.rig, program));
        }
    }
}

#[test]
fn the_first_rez_has_one_tax_or_one_payout_from_the_host() {
    for (name, price, gain) in [
        ("reina_roja_freedom_fighter", 2, 0),
        ("los_data_hijacker", 1, 2),
    ] {
        let (mut g, _, _) = hosted(name);
        let before = g.runner.credits;
        for cost in [price, 1] {
            let ice = put(&mut g, "ice_wall", "hq");
            assert_eq!(g.discounted_rez_cost(piece(&g, ice), 0), Some(cost));
            g.rez(ice, cost).unwrap();
            settle(&mut g);
            assert_eq!(g.runner.credits, before + gain);
        }
    }
}
