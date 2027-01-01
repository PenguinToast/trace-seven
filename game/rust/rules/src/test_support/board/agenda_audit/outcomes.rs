//! Printed score and access outcomes, including cards that keep their
//! abilities after changing score areas.
use super::super::{
    identity::{copy, discard},
    roots::{edit, finish, site},
};
use super::*;
use crate::{Event, Occurrence, view::view};

fn fixture() -> Board {
    let mut b = board();
    b.game.corp.credits = 5;
    b.game.runner.credits = 5;
    b.game.goal = 7;
    for _ in 0..5 {
        hand(&mut b, "sure_gamble");
    }
    b
}

#[test]
fn both_ares_hints_ignore_rig_size_and_survive_overadvancement() {
    for print in ["project_ares", "reboot_project_ares"] {
        let mut b = fixture();
        let source = agenda(&mut b, print, "new");
        let benefit = |b: &Board| {
            let board = view(&b.game, Corp, &[]);
            let handle = b.game.uid(source);
            let root = board["servers"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|server| server["root"].as_array().unwrap())
                .find(|p| p["uid"] == handle)
                .unwrap();
            assert_eq!(root["overadvanceBenefit"], true, "{print}");
        };
        benefit(&b);
        for name in ["corroder", "clone_chip", "daily_casts"] {
            install(&mut b, name, "");
        }
        benefit(&b);
        edit(&mut b, source).advancement += 3;
        benefit(&b);
    }
}

#[test]
fn fixed_agenda_charges_ignore_excess_advancement() {
    for (name, n) in [
        ("flower_sermon", 5),
        ("lotus_haze", 3),
        ("proprionegation", 1),
        ("transport_monopoly", 2),
        ("the_basalt_spire", 2),
    ] {
        let mut b = fixture();
        let uid = score(&mut b, name, 2);
        assert!(has(&b.game.corp.scored, uid));
        assert_eq!(piece(&b, uid).agenda, n, "{name}");
        assert_eq!(piece(&b, uid).advancement, 0);
    }
}

#[test]
fn remastered_converts_its_last_counter_into_yagis_fourth_advancement() {
    let mut b = fixture();
    let remaster = score(&mut b, "remastered_edition", 0);
    assert_eq!(piece(&b, remaster).agenda, 1);
    assert_eq!(
        view(&b.game, Runner, &[])["corp"]["scored"][0]["scoreEffect"],
        true
    );
    let yagi = agenda(&mut b, "project_yagi_uda", "new");
    choose(&mut b, remaster);
    if offered(&b, yagi) && b.game.phase == Phase::Choice {
        choose(&mut b, yagi);
    }
    assert_eq!(piece(&b, remaster).agenda, 0);
    assert_ne!(
        view(&b.game, Runner, &[])["corp"]["scored"][0]["scoreEffect"],
        true
    );
    assert_eq!(piece(&b, yagi).advancement, 4);
    exact(&mut b, Action::Score(yagi));
    assert_eq!(piece(&b, yagi).agenda, 1);
}

#[test]
fn both_viewers_identify_the_active_continuous_effects_in_each_score_area() {
    let mut b = fixture();
    for owner in [Corp, Runner] {
        for print in [
            "superconducting_hub",
            "salvo_testing",
            "offworld_office",
            "oracle_thinktank",
            "let_them_dream",
        ] {
            let mut p = copy(&mut b, print);
            p.faceup = true;
            b.game.enter_score_area(p, owner, false).unwrap();
        }
    }
    for viewer in [Corp, Runner] {
        let v = view(&b.game, viewer, &[]);
        let active = |owner: &str| {
            v[owner]["scored"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|p| p["scoreEffect"] == true)
                .map(|p| p["id"].as_str().unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(active("corp"), ["superconducting_hub", "salvo_testing"]);
        assert_eq!(active("runner"), ["oracle_thinktank", "let_them_dream"]);
    }
}

#[test]
fn vacheron_transfers_all_four_counters_without_its_active_effect() {
    let mut b = fixture();
    let mut p = copy(&mut b, "project_vacheron");
    let uid = p.uid;
    p.faceup = true;
    b.game.enter_score_area(p, Runner, false).unwrap();
    assert_eq!(
        view(&b.game, Corp, &[])["runner"]["scored"][0]["scoreEffect"],
        true
    );
    let outgoing = score(&mut b, "offworld_office", 0);
    b.game.swap_scores(outgoing, uid).unwrap();
    let projection = view(&b.game, Runner, &[]);
    let transferred = &projection["corp"]["scored"][0];
    assert_eq!(transferred["counters"]["agenda"], 4);
    assert_eq!(transferred["scoreEffect"], false);
}

#[test]
fn stegodon_can_derez_hosted_ice_on_the_attacked_server() {
    let mut b = fixture();
    score(&mut b, "stegodon_mk_iv", 0);
    let center = live(&mut b, "awakening_center", "rd");
    let address = format!("host/{}", b.game.uid(center));
    let guest = live(&mut b, "eli_1_0", &address);
    let protecting = live(&mut b, "palisade", "rd");
    let before = b.game.corp.credits;
    act(&mut b, Runner);
    b.hold(Runner, "approach-ice");
    b.run("rd");
    assert!(!offered(&b, protecting));
    assert!(offered(&b, guest));
    assert!(b.game.actions().contains(&Action::Answer(false)));
    let mut declined = crate::test_support::restore(&b.game);
    declined.apply(Action::Answer(false)).unwrap();
    assert!(declined.piece(guest).unwrap().rezzed);
    assert_eq!(declined.corp.credits, before);
    choose(&mut b, guest);
    assert!(!piece(&b, guest).rezzed);
    assert!(piece(&b, protecting).rezzed);
    assert_eq!(piece(&b, guest).host, Some(center));
    assert_eq!(b.game.corp.credits, before + 1);
}

#[test]
fn stegodon_excludes_the_attacked_protector_and_weakens_only_this_run() {
    let mut b = fixture();
    score(&mut b, "stegodon_mk_iv", 0);
    let attacked = live(&mut b, "palisade", "rd");
    let other = live(&mut b, "tithe", "hq");
    let breaker = install(&mut b, "cleaver", "");
    let strength = |b: &Board| crate::run::strength(&b.game, breaker).unwrap();
    let before = strength(&b);
    let credits = b.game.corp.credits;
    act(&mut b, Runner);
    b.hold(Runner, "approach-ice");
    b.run("rd");
    assert!(!offered(&b, attacked));
    choose(&mut b, other);
    assert!(piece(&b, attacked).rezzed && !piece(&b, other).rezzed);
    assert_eq!(strength(&b), before - 2);
    assert_eq!(b.game.corp.credits, credits + 1);
    crate::run::finish(&mut b.game).unwrap();
    b.game.settle().unwrap();
    passes(&mut b);
    b.run("rd");
    assert_eq!(strength(&b), before);
}

#[test]
fn untagged_trash_effects_only_offer_the_correct_card_type() {
    for (print, program) in [("above_the_law", false), ("sds_drone_deployment", true)] {
        let mut b = fixture();
        let breaker = install(&mut b, "cleaver", "");
        let resource = install(&mut b, "paules_cafe", "");
        let (target, safe) = if program {
            (breaker, resource)
        } else {
            (resource, breaker)
        };
        score(&mut b, print, 0);
        assert_eq!(b.game.runner.tags, 0);
        assert!(!offered(&b, safe));
        if installed(&b, target) {
            choose(&mut b, target);
        }
        assert!(has(&b.game.runner.discard, target));
        assert!(installed(&b, safe));
    }
}

#[test]
fn kimberlite_matches_printed_prices_after_a_free_rez_and_excludes_facedown_cards() {
    let mut b = fixture();
    let ice = live(&mut b, "palisade", "hq");
    let breaker = install(&mut b, "cleaver", "");
    let console = install(&mut b, "carnivore", "");
    let hidden = install(&mut b, "leech", "");
    edit(&mut b, hidden).faceup = false;
    score(&mut b, "kimberlite_field", 0);
    for target in [ice, breaker] {
        if installed(&b, target) {
            assert!(!offered(&b, console) && !offered(&b, hidden));
            choose(&mut b, target);
        }
    }
    assert!(has(&b.game.corp.discard, ice));
    assert!(has(&b.game.runner.discard, breaker));
    assert!(installed(&b, console) && installed(&b, hidden));
}

fn revealed_by(b: &Board, uid: Uid, source: Uid) -> bool {
    b.game.activity().events.iter().any(|e| {
        matches!(&e.fact,Occurrence::Reveal{side:Corp, ids,..} if ids.as_slice()==[piece(b,uid).id])
            && e.origin.cause.source().is_some_and(|s| s.uid == source)
    })
}

#[test]
fn dream_publicly_reveals_greenmail_before_burying_it() {
    let mut b = fixture();
    let target = discard(&mut b, "greenmail");
    let source = score(&mut b, "let_them_dream", 0);
    b.choose(|a| a["mode"] == "archives" || a["server"] == "archives");
    if offered(&b, target) {
        choose(&mut b, target);
    }
    let revealed = revealed_by(&b, target, source);
    b.choose(|a| a["mode"] == "bottom");
    assert_eq!(b.game.corp.deck.last().unwrap().uid, target);
    assert!(revealed || revealed_by(&b, target, source));
}

#[test]
fn reporting_reveals_and_stacks_the_operation_for_a_later_post_truth_draw() {
    let mut b = fixture();
    let source = score(&mut b, "embedded_reporting", 1);
    let target = b.game.corp.deck[2].uid;
    b.game.scored_reactions(Event::DiscardEnded, false).unwrap();
    b.game.settle().unwrap();
    boolean(&mut b, true);
    choose(&mut b, target);
    assert_eq!(piece(&b, source).agenda, 1);
    assert!(revealed_by(&b, target, source));
    assert_eq!(b.game.corp.deck[0].uid, target);
    b.game.serial += 2;
    score(&mut b, "post_truth_dividend", 0);
    boolean(&mut b, true);
    assert!(has(&b.game.corp.hand, target));
}

#[test]
fn either_score_area_supports_a_partial_return_after_drawing_four() {
    for side in [Corp, Runner] {
        let mut b = fixture();
        let uid = if side == Corp {
            score(&mut b, "next_big_thing", 0)
        } else {
            steal(&mut b, "next_big_thing")
        };
        assert!(has(&b.game.player(side).scored, uid));
        assert!(b.game.agenda_ability_sources().any(|p| p.uid == uid));
        assert_eq!(piece(&b, uid).agenda, 1);
        let drawn = ids(&b.game.corp.deck[..4]);
        act(&mut b, Corp);
        b.game.corp.clicks = 1;
        choose(&mut b, uid);
        choose(&mut b, drawn[0]);
        decline(&mut b);
        assert_eq!(b.game.corp.clicks, 0);
        assert_eq!(piece(&b, uid).agenda, 0);
        assert!(has(&b.game.corp.deck, drawn[0]));
        assert!(drawn[1..].iter().all(|&uid| has(&b.game.corp.hand, uid)));
    }
}

#[test]
fn bellona_gain_and_revontulet_loss_both_resolve() {
    let mut b = fixture();
    live(&mut b, "magistrate_revontulet", "new");
    let credits = b.game.corp.credits;
    score(&mut b, "bellona", 0);
    if b.game.trigger_order().len() == 2 {
        b.card("bellona");
    }
    assert_eq!(b.game.corp.credits, credits + 5);
    assert_eq!(b.game.runner.credits, 2);
}

#[test]
fn salvo_can_deal_core_damage_on_its_own_score_and_again_alongside_the_click() {
    let mut b = fixture();
    score(&mut b, "salvo_testing", 0);
    boolean(&mut b, true);
    assert_eq!(b.game.runner.core, 1);
    let clicks = b.game.corp.clicks;
    score(&mut b, "melies_city_luxury_line", 0);
    if b.game.trigger_order().len() == 2 {
        b.card("melies_city_luxury_line");
    }
    boolean(&mut b, true);
    assert_eq!(b.game.runner.core, 2);
    assert_eq!(b.game.runner.hand.len(), 3);
    assert_eq!(b.game.corp.clicks, clicks + 1);
}

#[test]
fn see_how_they_run_tags_before_both_bids_then_selects_the_damage_type() {
    for bid in [1, 2] {
        let mut b = fixture();
        score(&mut b, "see_how_they_run", 0);
        for (side, amount) in [(Corp, 1), (Runner, bid)] {
            assert_eq!(b.game.runner.tags, 1);
            assert_eq!(b.game.side, side);
            super::super::identity::amount(&mut b, amount);
        }
        assert_eq!(b.game.corp.credits, 4);
        assert_eq!(b.game.runner.credits, 5 - bid);
        assert_eq!(b.game.runner.hand.len(), 4);
        assert_eq!(b.game.runner.core, u8::from(bid == 2));
    }
}

#[test]
fn stealing_fujii_deals_two_net_and_basalt_can_recover_the_chosen_operation() {
    let mut b = fixture();
    let recovery = discard(&mut b, "hedge_fund");
    steal(&mut b, "fujii_asset_retrieval");
    assert_eq!(b.game.runner.hand.len(), 3);
    assert_eq!(b.game.runner.core, 0);
    steal(&mut b, "the_basalt_spire");
    boolean(&mut b, true);
    if offered(&b, recovery) {
        choose(&mut b, recovery);
    }
    assert!(has(&b.game.corp.hand, recovery));
}

#[test]
fn headline_tags_either_way_but_only_scored_witch_hunt_resets_at_action_end() {
    for side in [Corp, Runner] {
        let mut b = fixture();
        b.game.runner.tags = 4;
        for print in ["tomorrows_headline", "witch_hunt"] {
            if side == Corp {
                score(&mut b, print, 0);
            } else {
                steal(&mut b, print);
            }
        }
        assert_eq!(b.game.bad_pub, 1);
        assert_eq!(b.game.runner.tags, 5);
        let pending = |b: &Board| {
            view(&b.game, side, &[])[if side == Corp { "corp" } else { "runner" }]["scored"][1]["scoreEffect"]
                == true
        };
        assert_eq!(pending(&b), side == Corp);
        act(&mut b, side);
        b.game.player_mut(side).clicks = 0;
        b.kind("end-turn");
        assert_eq!(b.game.runner.tags, if side == Corp { 3 } else { 5 });
        assert!(!pending(&b));
    }
}

#[test]
fn sacrifice_zone_rewards_only_one_advance_action_then_damages_once_elsewhere() {
    let mut b = fixture();
    let zone = install(&mut b, "sacrifice_zone_expansion", "new");
    let credits = b.game.corp.credits;
    score(&mut b, "stoke_the_embers", 0);
    if b.game.phase == Phase::Choice {
        choose(&mut b, zone);
    }
    assert_eq!(b.game.corp.credits, credits + 3);
    for _ in 0..2 {
        passes(&mut b);
        exact(&mut b, Action::Advance(zone));
    }
    assert_eq!(b.game.corp.credits, credits + 4);
    assert_eq!(piece(&b, zone).advancement, 3);
    act(&mut b, Runner);
    b.game.serial += 1;
    let remote = site(&b, zone);
    for (server, expected) in [(remote.as_str(), 5), ("rd", 4), ("rd", 4)] {
        b.run(server);
        passes(&mut b);
        if b.game.actions().contains(&Action::Answer(true)) {
            boolean(&mut b, true);
        }
        // Finish before the Runner would have to steal the test agenda.
        if b.game.run.is_some() {
            assert!(b.game.run.as_ref().unwrap().successful);
            crate::run::finish(&mut b.game).unwrap();
            b.game.settle().unwrap();
        }
        finish(&mut b);
        assert_eq!(b.game.runner.hand.len(), expected);
    }
    assert_eq!(piece(&b, zone).advancement, 2);
}
