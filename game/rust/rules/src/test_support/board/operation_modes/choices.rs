//! tests/engine/auditOperationChoices.test.ts
use super::*;

#[test]
fn genotyping_recycles_exactly_four_including_one_of_the_two_milled_copies() {
    let mut b = fixture();
    let archived: [_; 4] = std::array::from_fn(|_| discard(&mut b, "ice_wall"));
    let [a, c, d] = std::array::from_fn(|i| b.game.corp.deck[i].uid);
    let op = play(&mut b, "genotyping");
    select(&mut b, a);
    for uid in &archived[..3] {
        select(&mut b, *uid);
    }
    finish(&mut b);
    assert!(has(&b.game.corp.removed, op));
    assert!(has(&b.game.corp.discard, c));
    assert!(has(&b.game.corp.deck, d));
    assert!(has(&b.game.corp.deck, a));
    for (i, uid) in archived.into_iter().enumerate() {
        assert_eq!(has(&b.game.corp.deck, uid), i < 3);
        assert_eq!(has(&b.game.corp.discard, uid), i == 3);
    }
}

#[test]
fn distract_the_masses_can_return_an_old_and_a_new_archive_copy() {
    let mut b = fixture();
    let [a, c] = std::array::from_fn(|i| b.game.corp.hand[i].uid);
    let old = discard(&mut b, "hedge_fund");
    let credits = b.game.runner.credits;
    let op = play(&mut b, "distract_the_masses");
    for uid in [a, c, old, a] {
        select(&mut b, uid);
    }
    finish(&mut b);
    assert_eq!(b.game.runner.credits, credits + 2);
    assert!(has(&b.game.corp.deck, a));
    assert!(has(&b.game.corp.discard, c));
    assert!(has(&b.game.corp.deck, old));
    assert!(has(&b.game.corp.removed, op));
}

#[test]
fn special_report_rotates_only_the_selected_hidden_copies() {
    let mut b = fixture();
    let [a, c, keep] = std::array::from_fn(|i| b.game.corp.hand[i].uid);
    let old = [a, c, keep].map(|uid| piece(&b, uid).handle);
    let length = b.game.corp.hand.len();
    play(&mut b, "special_report");
    select(&mut b, a);
    select(&mut b, c);
    decline(&mut b);
    finish(&mut b);
    assert_ne!(piece(&b, a).handle, old[0]);
    assert_ne!(piece(&b, c).handle, old[1]);
    assert_eq!(piece(&b, keep).handle, old[2]);
    assert!(has(&b.game.corp.hand, keep));
    assert_eq!(b.game.corp.hand.len(), length);
}

#[test]
fn myoshu_requires_scoring_an_agenda_installed_before_this_turn() {
    let mut b = fixture();
    let first = agenda(&mut b, "hostile_takeover", "new");
    let op = hand(&mut b, "myoshu");
    score(&mut b, first);
    finish(&mut b);
    assert!(!playable(&b, op));
    assert!(has(&b.game.corp.hand, op));
    let older = agenda(&mut b, "hostile_takeover", "new");
    b.game.serial += 1;
    score(&mut b, older);
    let points = b.game.corp.points;
    play_copy(&mut b, op);
    assert!(has(&b.game.corp.scored, op));
    assert_eq!(b.game.corp.points, points + 2);
}

#[test]
fn reprisal_accepts_stack_return_meat_or_core_damage_before_removal() {
    for print in ["threat_assessment", "wake_up_call", "riot_suppression"] {
        let mut b = fixture();
        b.game.last_runner.trashed_corp = true;
        b.game.corp.credits = 10;
        let target = install(&mut b, "kati_jones", "");
        let grip = b.game.runner.hand.len();
        let op = play(&mut b, print);
        if b.game.actions().contains(&Action::Select(target)) {
            select(&mut b, target);
        }
        boolean(&mut b, print == "riot_suppression");
        finish(&mut b);
        assert!(has(&b.game.corp.removed, op), "{print}");
        assert_eq!(b.game.runner.tags, 0);
        assert_eq!(b.game.next_clicks, 0);
        if print == "threat_assessment" {
            assert_eq!(b.game.runner.deck[0].uid, target);
        } else {
            assert!(installed(&b, target));
            assert_eq!(
                b.game.runner.hand.len(),
                grip - if print == "wake_up_call" { 4 } else { 1 }
            );
            assert_eq!(b.game.runner.core, u8::from(print == "riot_suppression"));
        }
    }
}

#[test]
fn accepting_the_archives_offer_never_permits_jacking_out() {
    let mut b = fixture();
    install(&mut b, "ice_wall", "archives");
    let op = play(&mut b, "an_offer_you_cant_refuse");
    central(&mut b, "archives");
    boolean(&mut b, true);
    for _ in 0..24 {
        if b.game.run.is_none() {
            break;
        }
        assert!(
            !b.game
                .actions()
                .contains(&Action::Encounter(crate::run::Choice::JackOut))
        );
        exact(&mut b, Action::Continue);
    }
    assert!(b.game.run.is_none());
    assert_eq!(b.game.this_turn.successful.servers(), ["archives"]);
    assert!(has(&b.game.corp.discard, op));
    assert_eq!(b.game.corp.points, 0);
}

#[test]
fn kill_switch_survives_the_score_but_not_a_replacement_current() {
    let mut b = fixture();
    b.game.corp.credits = 20;
    let current = play(&mut b, "kill_switch");
    let first = agenda(&mut b, "hostile_takeover", "new");
    score(&mut b, first);
    finish(&mut b);
    assert_eq!(b.game.runner.core, 1);
    assert_eq!(b.game.current(Corp).unwrap().uid, current);
    play(&mut b, "lag_time");
    let next = agenda(&mut b, "hostile_takeover", "new");
    score(&mut b, next);
    finish(&mut b);
    assert!(has(&b.game.corp.discard, current));
    assert_eq!(b.game.runner.core, 1);
}

#[test]
fn paywall_rewards_each_success_even_at_the_same_server_but_not_a_failure() {
    let mut b = fixture();
    live(&mut b, "ice_wall", "hq");
    play(&mut b, "paywall_implementation");
    let credits = b.game.corp.credits;
    runner(&mut b);
    b.run("hq");
    finish(&mut b);
    assert!(b.game.this_turn.successful.is_empty());
    assert_eq!(b.game.corp.credits, credits);
    for n in 1..=2 {
        b.run("archives");
        finish(&mut b);
        assert_eq!(b.game.corp.credits, credits + n);
    }
}

#[test]
fn targeted_marketing_pays_on_every_named_install_until_replaced() {
    let mut b = fixture();
    let ad = play(&mut b, "targeted_marketing");
    exact(&mut b, Action::Name(id("daily_casts").unwrap()));
    finish(&mut b);
    let credits = b.game.corp.credits;
    install(&mut b, "kati_jones", "");
    assert_eq!(b.game.corp.credits, credits);
    for n in 1..=2 {
        install(&mut b, "daily_casts", "");
        assert_eq!(b.game.corp.credits, credits + n * 10);
    }
    play(&mut b, "paywall_implementation");
    let after = b.game.corp.credits;
    install(&mut b, "daily_casts", "");
    assert!(has(&b.game.corp.discard, ad));
    assert_eq!(b.game.corp.credits, after);
}

#[test]
fn rolling_brownout_taxes_both_sides_and_pays_for_the_first_event_only() {
    let mut b = fixture();
    b.game.corp.credits = 20;
    b.game.runner.credits = 20;
    play(&mut b, "rolling_brownout");
    let credits = b.game.corp.credits;
    play(&mut b, "hedge_fund");
    assert_eq!(b.game.corp.credits, credits + 3);
    runner(&mut b);
    for n in 1..=2 {
        play(&mut b, "sure_gamble");
        assert_eq!(b.game.corp.credits, credits + 4);
        assert_eq!(b.game.runner.credits, 20 + 3 * n);
    }
}

#[test]
fn cold_site_toll_scores_the_offer_on_a_decline_or_a_click_shortfall() {
    for payment in ["decline", "short", "pay"] {
        let mut b = fixture();
        let site = live(&mut b, "cold_site_server", "archives");
        b.game.piece_mut(site).unwrap().power = 1;
        b.game.runner.clicks = u8::from(payment != "short");
        let credits = b.game.runner.credits;
        let op = play(&mut b, "an_offer_you_cant_refuse");
        central(&mut b, "archives");
        if payment == "short" {
            exact(&mut b, Action::Runner(crate::runner::Choice::Pass));
        } else {
            assert!(
                matches!(&b.game.runner_pending, Some(crate::runner::Pending::RunToll { server, .. })
                    if server == "archives")
            );
            exact(
                &mut b,
                Action::Runner(crate::runner::Choice::Confirm(payment == "pay")),
            );
        }
        finish(&mut b);
        if payment == "pay" {
            assert_eq!(b.game.this_turn.successful.servers(), ["archives"]);
            assert_eq!(b.game.runner.credits, credits - 1);
            assert!(has(&b.game.corp.discard, op));
        } else {
            assert_eq!(b.game.runner.credits, credits);
            assert!(b.game.this_turn.ran.is_empty());
            assert!(has(&b.game.corp.scored, op));
            assert_eq!(b.game.corp.points, 1);
        }
    }
}
