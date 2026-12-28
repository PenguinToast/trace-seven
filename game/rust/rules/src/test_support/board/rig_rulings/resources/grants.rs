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

/// Mixed solo games can name the Reboot identities with an Unlimited DJ.
fn reboot_guest(name: &str) -> (Game, Uid, Uid) {
    let mut g = setup();
    g.formats = ["history:reboot-new_normal:".into(), "unlimited".into()];
    g.runner.identity.id = id("gabriel_santiago_consummate_professional").unwrap();
    let owner = add(&mut g, "dj_fenris");
    let guest = host_guest(&mut g, owner, name);
    pass(&mut g);
    (g, owner, guest)
}

#[test]
fn sonias_heap_permission_price_and_counter_share_the_active_host() {
    let (mut g, owner, guest) = reboot_guest("reboot_sonia_nahar_steadfast_salvager");
    let first = discard(&mut g, "unity");
    let second = discard(&mut g, "unity");
    let grip = add(&mut g, "unity");
    let other = discard(&mut g, "corroder");
    let install = |uid, cost| Action::Install {
        uid,
        cost,
        server: None,
    };
    let offered = |g: &Game, card| {
        g.actions()
            .iter()
            .any(|a| matches!(a, Action::Install { uid, .. } if *uid == card))
    };
    assert!(!offered(&g, other));
    g.runner.credits = 7;
    g.apply(install(first, 3)).unwrap();
    pass(&mut g);
    assert_eq!(g.runner.credits, 4);
    assert_eq!(piece(&g, owner).power, 1);
    assert_eq!(piece(&g, guest).power, 0);
    assert_eq!(g.runner.identity.power, 0);
    for mut branch in [restore(&g), g] {
        assert!(branch.actions().contains(&install(grip, 3)));
        let mut blocked = branch.clone();
        blocked.runner_state.muted.push((owner, blocked.serial));
        assert!(!offered(&blocked, second));
        blocked.runner_state.muted.clear();
        rez(&mut blocked, "blacklist", "new");
        pass(&mut blocked);
        assert!(blocked.heap_locked());
        assert!(!offered(&blocked, second));
        assert!(blocked.actions().contains(&install(grip, 3)));
        let mut gone = branch.clone();
        gone.return_to_hand(owner).unwrap();
        pass(&mut gone);
        assert!(!offered(&gone, second));
        assert!(branch.apply(install(second, 3)).is_err());
        branch.runner.credits = 3;
        assert!(!offered(&branch, second));
        branch.runner.credits = 4;
        branch.begin_recording();
        branch.apply(install(second, 4)).unwrap();
        pass(&mut branch);
        assert_eq!(branch.runner.credits, 0);
        assert_eq!(piece(&branch, owner).power, 2);
        assert_eq!(piece(&branch, guest).power, 0);
        assert!(branch.activity().modifiers.iter().any(|change| matches!(change,
            crate::ModifierChange::Price { source: Some(s), base: 3, paid: 4, amount: 1, .. }
                if s.uid == owner
        )));
    }
}

#[test]
fn an_install_grant_preserves_the_chosen_zone_and_its_additional_cost() {
    let (mut g, owner, _) = reboot_guest("reboot_sonia_nahar_steadfast_salvager");
    g.piece_mut(owner).unwrap().power = 1;
    let hand = add(&mut g, "unity");
    let heap = discard(&mut g, "unity");
    g.runner.credits = 1;
    cast(&mut g, "modded");
    let pick = |uid| Action::Runner(runner::Choice::Pick(uid));
    assert!(g.actions().contains(&pick(hand)));
    assert!(g.actions().contains(&pick(heap)));
    for (mut branch, chosen, remaining) in [(g.clone(), hand, 1), (restore(&g), heap, 0)] {
        branch.apply(pick(chosen)).unwrap();
        pass(&mut branch);
        assert!(has(&branch.rig, chosen));
        assert_eq!(branch.runner.credits, remaining);
        assert_eq!(piece(&branch, owner).power, 1 + i16::from(chosen == heap));
    }
}

#[test]
fn horde_power_cycles_and_resumes_its_reward_on_the_host() {
    let (mut g, owner, guest) = reboot_guest("reboot_the_horde_defiant_disenfrancistos");
    let before = g.runner.credits;
    let mut first = g.clone();
    for _ in 0..2 {
        first.apply(Action::Run("rd".into())).unwrap();
        pass(&mut first);
        assert_eq!(first.runner.credits, before + 2);
        assert_eq!(piece(&first, owner).power, 1);
        assert_eq!(piece(&first, guest).power, 0);
    }
    g.piece_mut(owner).unwrap().power = 5;
    g.apply(Action::Run("rd".into())).unwrap();
    drive(
        &mut g,
        |g| matches!(g.runner_pending, Some(runner::Pending::Modes(_))),
        |_, _| None,
    );
    let gain = Action::Runner(runner::Choice::Mode(runner::Mode::Gain));
    // An instruction already underway keeps its alternatives even when
    // its owner no longer has the ability to trigger it again.
    let mut changed = g.clone();
    changed.piece_mut(guest).unwrap().faceup = false;
    assert_eq!(
        changed.ability_print(piece(&changed, owner)),
        id("dj_fenris").unwrap()
    );
    assert_eq!(restore(&changed).actions(), g.actions());
    // Isolate a lifecycle change during the reward. A Runner re-install
    // can retain the very same UID and handle on the same turn.
    let mut replacement = g.clone();
    let original = piece(&replacement, owner);
    let old = crate::Source::from(original);
    let binding = crate::installation::InstalledTarget::from(original);
    let prior = serde_json::to_vec(&old).unwrap();
    assert_eq!(serde_json::to_vec(&binding).unwrap(), prior);
    assert_eq!(
        serde_json::from_slice::<crate::installation::InstalledTarget>(&prior).unwrap(),
        binding
    );
    let mut card = replacement.take(owner).unwrap();
    card.power = 3;
    assert_eq!(crate::Source::from(&card), old);
    assert_ne!(crate::installation::InstalledTarget::from(&card), binding);
    replacement.rig.push(card);
    let mut replacement = restore(&replacement);
    replacement.apply(gain.clone()).unwrap();
    pass(&mut replacement);
    assert_eq!(replacement.runner.credits, before + 2);
    assert_eq!(piece(&replacement, owner).power, 3);
    for mut branch in [restore(&g), g] {
        let menu = branch.actions();
        assert_eq!(menu.len(), 5);
        assert!(menu.contains(&gain));
        assert_eq!(piece(&branch, owner).power, 6);
        let private = view::view(&branch, Runner, &menu);
        assert_eq!(private["focus"]["uid"], branch.uid(owner));
        assert_eq!(private["actions"].as_array().unwrap().len(), 5);
        let peer = view::view(&branch, Corp, &[]);
        assert!(peer["actions"].as_array().unwrap().is_empty());
        branch.apply(gain.clone()).unwrap();
        pass(&mut branch);
        assert_eq!(branch.runner.credits, before + 2);
        assert_eq!(piece(&branch, owner).power, 0);
        assert_eq!(piece(&branch, guest).power, 0);
        assert!(branch.apply(gain.clone()).is_err());
    }
}

#[test]
fn a_legacy_mode_prompt_still_resolves_against_its_original_owner() {
    let mut g = setup();
    g.runner.identity.id = id("reboot_the_horde_defiant_disenfrancistos").unwrap();
    g.runner.identity.power = 5;
    let credits = g.runner.credits;
    g.apply(Action::Run("rd".into())).unwrap();
    drive(
        &mut g,
        |g| matches!(g.runner_pending, Some(runner::Pending::Modes(_))),
        |_, _| None,
    );
    let signed = serde_json::to_vec(&g.decision_scope()).unwrap();
    let Some(runner::Pending::Modes(progress)) = &mut g.runner_pending else {
        unreachable!();
    };
    let old = serde_json::json!({
        "source": g.runner.identity.uid, "passed": 0, "picked": progress.picked
    });
    assert_eq!(serde_json::to_value(*progress).unwrap(), old);
    *progress = serde_json::from_value(old).unwrap();
    let mut g = restore(&g);
    assert_eq!(serde_json::to_vec(&g.decision_scope()).unwrap(), signed);
    assert_eq!(g.actions().len(), 5);
    g.apply(Action::Runner(runner::Choice::Mode(runner::Mode::Gain)))
        .unwrap();
    pass(&mut g);
    assert_eq!(g.runner.credits, credits + 2);
    assert_eq!(g.runner.identity.power, 0);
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
    let Action::Ability { index, .. } = action else {
        unreachable!()
    };
    let effective = run::granted::ability(&g, owner, owner, index).unwrap();
    let view = g.observe(Runner, std::slice::from_ref(&action)).unwrap();
    let offer = &view.offers[0];
    assert_eq!(offer.id, Some(piece(&g, owner).id));
    assert_eq!(offer.copied_ability, Some((piece(&g, guest).id, index)));
    assert_eq!(offer.direct_ability().unwrap().id, effective.id);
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
