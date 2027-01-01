//! Numeric recommendations should be usable on the quoting player's
//! actual menu without revealing hidden alternatives to the opponent.
use super::super::{
    identity::{amount, start},
    operation_costs::scored,
    roots::{ability, site},
};
use super::*;

fn recommendations(b: &Board) -> Vec<(usize, i16)> {
    b.offers()
        .into_iter()
        .enumerate()
        .filter(|(_, a)| a["amountOffer"]["preferred"] == true)
        .map(|(i, a)| {
            let n = a["mode"].as_i64().expect("numeric amount") as i16;
            assert_eq!(a["amountOffer"]["value"], n);
            (i, n)
        })
        .collect()
}

#[track_caller]
fn suggested(b: &mut Board, n: i16) {
    let picks = recommendations(b);
    assert_eq!(picks.len(), 1, "{:?}", b.offers());
    assert_eq!(picks[0].1, n);
    b.choose_index(picks[0].0, None);
}

#[test]
fn ip_enforcement_prefers_the_largest_affordable_printed_value() {
    for funds in [2, 5] {
        let mut b = fixture();
        let small = scored(&mut b, Runner, "hostile_takeover");
        let large = scored(&mut b, Runner, "global_food_initiative");
        b.game.runner.tags = 4;
        b.game.corp.credits = funds;
        let (x, recovered) = if funds == 2 { (1, small) } else { (3, large) };
        play(&mut b, "ip_enforcement");
        suggested(&mut b, x);
        if b.game.actions().contains(&Action::Select(recovered)) {
            select(&mut b, recovered);
        }
        b.choose(|a| a["server"] == "new");
        assert_eq!(b.game.runner.tags, 4 - x as u16);
        assert_eq!(b.game.corp.credits, funds - x);
        assert!(installed(&b, recovered));
        assert_eq!(piece(&b, recovered).advancement, 1);
    }
}

#[test]
fn psychographics_prefers_a_winning_score_then_the_cheapest_reachable_score() {
    for win in [false, true] {
        let mut b = table();
        let op = hand(&mut b, "psychographics");
        let small = install(&mut b, "hostile_takeover", "new");
        let large = install(&mut b, "offworld_office", "new");
        let remote = site(&b, large);
        live(&mut b, "sansan_city_grid", &remote);
        for uid in [small, large] {
            b.game.piece_mut(uid).unwrap().advancement = 1;
        }
        b.game.runner.tags = 5;
        if win {
            b.game.corp.points = b.game.goal_for(Corp) - 2;
        }
        start(&mut b, Corp);
        play_copy(&mut b, op);
        let runner = crate::view::view(&b.game, Runner, &b.game.actions());
        assert!(runner["actions"].as_array().unwrap().is_empty());
        let credits = b.game.corp.credits;
        let (x, target) = if win { (2, large) } else { (1, small) };
        suggested(&mut b, x);
        select(&mut b, target);
        assert_eq!(b.game.corp.credits, credits - x);
        assert_eq!(
            piece(&b, target).advancement,
            b.game.requirement(piece(&b, target))
        );
        score(&mut b, target);
        assert_eq!(b.game.winner, win.then_some(Corp));
    }
}

#[test]
fn ip_enforcement_suggests_zero_when_no_printed_cost_is_reachable() {
    let mut b = fixture();
    let large = scored(&mut b, Runner, "global_food_initiative");
    b.game.runner.tags = 2;
    let balance = b.game.corp.credits;
    play(&mut b, "ip_enforcement");
    suggested(&mut b, 0);
    assert_eq!(b.game.corp.credits, balance);
    assert_eq!(b.game.runner.tags, 2);
    assert!(has(&b.game.runner.scored, large));
}

#[test]
fn scoring_locks_and_too_few_tags_leave_the_amount_open_and_ice_selectable() {
    for lock in [false, true] {
        let mut b = fixture();
        let agenda = install(&mut b, "project_atlas", "new");
        let wall = install(&mut b, "ice_wall", "rd");
        b.game.runner.tags = if lock { 4 } else { 2 };
        if lock {
            b.game.prevent_score(wall, agenda);
        }
        play(&mut b, "psychographics");
        assert!(recommendations(&b).is_empty(), "lock={lock}");
        amount(&mut b, 1);
        assert!(recommendations(&b).is_empty());
        select(&mut b, wall);
        assert_eq!(piece(&b, wall).advancement, 1);
        assert_eq!(piece(&b, agenda).advancement, 0);
    }
}

#[test]
fn focus_group_waits_for_the_grip_reveal_before_suggesting_the_reachable_requirement() {
    let mut b = fixture();
    b.game.last_runner.successful.ensure_total(1);
    let target = install(&mut b, "project_atlas", "new");
    b.game.piece_mut(target).unwrap().advancement = 1;
    for _ in 0..3 {
        hand(&mut b, "sure_gamble");
    }
    let before = b.game.corp.credits;
    play(&mut b, "focus_group");
    assert!(recommendations(&b).is_empty());
    named_kind(&mut b, crate::Kind::Event);
    assert!(
        b.game
            .activity()
            .events
            .iter()
            .any(|e| matches!(&e.fact, crate::Occurrence::Reveal { ids, .. }
            if ids.iter().filter(|p| p.name()=="sure_gamble").count() >= 3))
    );
    suggested(&mut b, 2);
    if pending(&b) {
        assert!(recommendations(&b).is_empty());
        select(&mut b, target);
    }
    assert_eq!(b.game.corp.credits, before - price("focus_group") - 2);
    let p = piece(&b, target);
    assert!(b.game.may_score_installed(p) && p.advancement >= b.game.requirement(p));
}

#[test]
fn fast_break_leaves_the_next_mandatory_draw_available() {
    let mut b = fixture();
    for _ in 0..3 {
        scored(&mut b, Runner, "hostile_takeover");
    }
    b.game.corp.deck.truncate(2);
    play(&mut b, "fast_break");
    suggested(&mut b, 1);
    skip(&mut b);
    assert_eq!(b.game.corp.deck.len(), 1);
}

#[test]
fn withdrawing_prefers_all_hosted_credits_at_both_assets() {
    for print in ["sealed_vault", "long_term_investment"] {
        let mut b = fixture();
        let p = live(&mut b, print, "new");
        finish(&mut b);
        b.game.piece_mut(p).unwrap().credits = 8;
        b.game.corp.clicks = 1;
        let balance = b.game.corp.credits;
        ability(&mut b, p, usize::from(print == "sealed_vault"));
        suggested(&mut b, 8);
        assert_eq!(piece(&b, p).credits, 0);
        assert_eq!(b.game.corp.credits, balance + 8);
    }
}

#[test]
fn bigger_picture_recommends_only_the_tags_needed_to_empty_the_runner_pool() {
    for (funds, tags) in [(0, 0), (7, 2), (31, 6)] {
        let mut b = fixture();
        b.game.runner.tags = 6;
        b.game.runner.credits = funds;
        let balance = b.game.corp.credits;
        play(&mut b, "bigger_picture");
        b.choose(|a| a["mode"] == "take");
        suggested(&mut b, tags);
        assert_eq!(b.game.runner.tags, 6 - tags as u16);
        assert_eq!(b.game.runner.credits, if funds > 30 { 1 } else { 0 });
        assert_eq!(b.game.corp.credits, balance + funds.min(30));
    }
}

#[test]
fn ad_blitz_reserves_enough_to_rez_the_cheapest_advertisements_after_tax() {
    for taxed in [false, true] {
        let mut b = fixture();
        if taxed {
            install(&mut b, "donut_taganes", "");
        }
        b.game.corp.credits = 6;
        let first = hand(&mut b, "pad_campaign");
        let second = discard(&mut b, "pad_campaign");
        let costly = hand(&mut b, "adonis_campaign");
        play(&mut b, "ad_blitz");
        suggested(&mut b, if taxed { 1 } else { 2 });
        for uid in [first, second].into_iter().take(if taxed { 1 } else { 2 }) {
            // A single affordable campaign is selected automatically.
            if offered(&b, uid).is_some() {
                select(&mut b, uid);
            }
            if !installed(&b, uid) {
                b.choose(|a| a["server"] == "new");
            }
            assert!(piece(&b, uid).rezzed);
        }
        assert_eq!(b.game.corp.credits, if taxed { 2 } else { 0 });
        assert!(has(&b.game.corp.hand, costly));
        if taxed {
            assert!(has(&b.game.corp.discard, second));
        } else {
            assert_ne!(site(&b, first), site(&b, second));
        }
    }
}

#[test]
fn recruiting_trip_does_not_signal_a_hidden_sysop_in_the_suggested_amount() {
    for print in [Some("marcus_batty"), Some("hedge_fund"), None] {
        let mut b = fixture();
        b.game.corp.deck.clear();
        let target = print.map(|name| top(&mut b, name));
        let balance = b.game.corp.credits;
        play(&mut b, "recruiting_trip");
        let n = i16::from(target.is_some());
        suggested(&mut b, n);
        if let Some(uid) = target {
            if print == Some("marcus_batty") {
                select(&mut b, uid);
            }
            skip(&mut b);
            assert_eq!(has(&b.game.corp.hand, uid), print == Some("marcus_batty"));
            assert_eq!(has(&b.game.corp.deck, uid), print != Some("marcus_batty"));
        }
        assert_eq!(b.game.corp.credits, balance - n);
    }
}
