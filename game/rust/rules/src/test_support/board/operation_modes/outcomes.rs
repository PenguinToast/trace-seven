//! Play through outcomes with the same physical copies before and after
//! each restored decision, including combined effects on the next play.
use super::super::{identity::amount, roots::site};
use super::*;

// The source scenarios use an effect-granted play. This pays any printed
// additional clicks, independently of the basic action used to play a card.
pub(super) fn grant(b: &mut Board, uid: Uid) {
    b.game.phase = Phase::Response;
    b.game.begin_recording();
    b.game.play_operation(uid).unwrap();
    b.game.settle().unwrap();
}

#[test]
fn crackdown_damages_only_successes_at_protected_servers_even_when_the_ice_is_unrezzed() {
    let mut b = fixture();
    let ice = install(&mut b, "palisade", "rd");
    top(&mut b, "hedge_fund");
    let op = play(&mut b, "argus_crackdown");
    finish(&mut b);
    assert_eq!(b.game.lockdown().unwrap().uid, op);
    let other = hand(&mut b, "argus_crackdown");
    assert!(!playable(&b, other));
    runner(&mut b);
    b.run("archives");
    finish(&mut b);
    assert_eq!(b.game.runner.hand.len(), 5);
    b.run("rd");
    finish(&mut b);
    assert!(!piece(&b, ice).rezzed);
    assert_eq!(b.game.runner.hand.len(), 3);
}

#[test]
fn bigger_picture_can_add_a_tag_then_transfer_only_the_runner_pool() {
    let mut b = fixture();
    let op = hand(&mut b, "bigger_picture");
    assert!(!playable(&b, op));
    b.game.runner.tags = 2;
    b.game.runner.credits = 7;
    play_copy(&mut b, op);
    b.choose(|a| a["mode"] == "tag");
    assert_eq!(b.game.runner.tags, 3);
    play(&mut b, "bigger_picture");
    b.choose(|a| a["mode"] == "take");
    amount(&mut b, 2);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(b.game.corp.credits, 12);
}

#[test]
fn caveat_emptor_click_modifiers_cancel_across_opposite_branches() {
    let mut b = fixture();
    play(&mut b, "caveat_emptor");
    boolean(&mut b, false);
    assert_eq!(b.game.corp.credits, 10);
    assert_eq!(b.game.next_clicks, 1);
    play(&mut b, "caveat_emptor");
    boolean(&mut b, true);
    assert_eq!(b.game.corp.credits, 11);
    assert_eq!(b.game.next_clicks, 0);
}

#[test]
fn drm_blocks_a_different_ready_agenda_after_installing_the_searched_copy() {
    let mut b = fixture();
    let ready = agenda(&mut b, "greenmail", "new");
    let found = top(&mut b, "bellona");
    assert!(b.game.may_score_installed(piece(&b, ready)));
    assert!(piece(&b, ready).advancement >= b.game.requirement(piece(&b, ready)));
    play(&mut b, "digital_rights_management");
    select(&mut b, found);
    select(&mut b, found);
    if !installed(&b, found) {
        b.choose(|a| a["server"] == "new");
    }
    assert!(installed(&b, found));
    assert_ne!(site(&b, found), site(&b, ready));
    assert!(!b.game.may_score_installed(piece(&b, ready)));
    assert!(!b.game.actions().contains(&Action::Score(ready)));
}

#[test]
fn distributed_tracing_after_a_steal_enables_hardware_only_retribution() {
    let mut b = fixture();
    let trace = hand(&mut b, "distributed_tracing");
    let punishment = hand(&mut b, "retribution");
    let chip = install(&mut b, "simulchip", "");
    let resource = install(&mut b, "paules_cafe", "");
    b.game.corp.clicks = 2;
    for uid in [trace, punishment] {
        assert!(!b.game.can_grant_operation(piece(&b, uid)));
    }
    b.game.last_runner.stole = true;
    grant(&mut b, trace);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.corp.clicks, 1);
    grant(&mut b, punishment);
    assert!(offered(&b, resource).is_none());
    select(&mut b, chip);
    assert!(has(&b.game.runner.discard, chip));
    assert!(installed(&b, resource));
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.corp.credits, 1);
}

#[test]
fn mutually_assured_destruction_resolves_the_rezzed_batch_together_before_end_of_the_line() {
    let mut b = fixture();
    let destruction = hand(&mut b, "mutually_assured_destruction");
    let end = hand(&mut b, "end_of_the_line");
    let asset = live(&mut b, "nico_campaign", "new");
    let ice = live(&mut b, "palisade", "rd");
    let spare = live(&mut b, "tithe", "hq");
    let hidden = install(&mut b, "whitespace", "hq");
    b.game.corp.credits = 7;
    b.game.corp.clicks = 3;
    assert!(!b.game.can_grant_operation(piece(&b, end)));
    grant(&mut b, destruction);
    let menu = crate::view::view(&b.game, Corp, &b.game.actions());
    assert!(menu.get("focus").is_none());
    assert_eq!(menu["promptMessage"]["key"], "Choose rezzed cards to trash");
    assert_eq!(
        menu["pickHintMessage"]["key"],
        "Give the Runner 1 tag for each card trashed."
    );
    for uid in [ice, asset] {
        assert!(offered(&b, hidden).is_none());
        select(&mut b, uid);
        assert!(installed(&b, ice) && installed(&b, asset));
    }
    assert!(offered(&b, hidden).is_none());
    decline(&mut b);
    assert_eq!(b.game.corp.clicks, 1);
    assert_eq!(b.game.runner.tags, 2);
    let batch: Vec<_> = b
        .game
        .activity()
        .events
        .iter()
        .filter_map(|e| match e.fact {
            crate::Occurrence::Trash {
                card,
                by: Some(Corp),
                ..
            } => Some((card.uid, e.origin.invocation)),
            _ => None,
        })
        .collect();
    assert_eq!(batch.len(), 2);
    assert_eq!(batch[0].1, batch[1].1);
    for uid in [ice, asset] {
        assert!(batch.iter().any(|&(id, _)| id == uid));
        assert!(has(&b.game.corp.discard, uid));
    }
    assert!(piece(&b, spare).rezzed);
    grant(&mut b, end);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.hand.len(), 1);
    assert_eq!(b.game.corp.credits, 0);
}

#[test]
fn extract_can_cash_out_unrezzed_assets_to_afford_vulture_fund() {
    let mut b = fixture();
    let asset = install(&mut b, "nico_campaign", "new");
    b.game.corp.credits = 3;
    play(&mut b, "extract");
    assert_eq!(b.game.corp.credits, 6);
    select(&mut b, asset);
    assert!(has(&b.game.corp.discard, asset));
    assert_eq!(b.game.corp.credits, 9);
    play(&mut b, "vulture_fund");
    assert_eq!(b.game.corp.credits, 16);
    assert_eq!(b.game.bad_pub, 1);
}

#[test]
fn flood_the_market_counts_only_protected_remote_roots() {
    let mut b = fixture();
    let target = install(&mut b, "sacrifice_zone_expansion", "new");
    let second = install(&mut b, "nico_campaign", "new");
    for root in [target, second] {
        let s = site(&b, root);
        install(&mut b, "tithe", &s);
    }
    install(&mut b, "nico_campaign", "new");
    install(&mut b, "tithe", "new");
    install(&mut b, "tithe", "rd");
    install(&mut b, "mavirus", "rd");
    b.game.corp.clicks = 1;
    let op = hand(&mut b, "flood_the_market");
    grant(&mut b, op);
    select(&mut b, target);
    assert_eq!(piece(&b, target).advancement, 2);
    assert_eq!(b.game.corp.credits, 2);
    assert_eq!(b.game.corp.clicks, 0);
}

#[test]
fn measured_response_checks_threat_recent_success_and_an_exact_eight_credit_buyout() {
    for credits in [7, 8] {
        let mut b = fixture();
        let op = hand(&mut b, "measured_response");
        b.game.last_runner.successful.ensure_total(1);
        let first = agenda(&mut b, "bellona", "new");
        score(&mut b, first);
        finish(&mut b);
        assert!(!playable(&b, op));
        let second = agenda(&mut b, "greenmail", "new");
        score(&mut b, second);
        finish(&mut b);
        b.game.last_runner.successful.clear();
        assert!(!playable(&b, op));
        b.game.last_runner.successful.ensure_total(1);
        b.game.runner.credits = credits;
        play_copy(&mut b, op);
        if credits == 8 {
            boolean(&mut b, true);
        } else if pending(&b) {
            assert!(!b.game.actions().contains(&Action::Answer(true)));
            boolean(&mut b, false);
        }
        assert_eq!(b.game.runner.credits, if credits == 8 { 0 } else { 7 });
        assert_eq!(b.game.runner.hand.len(), if credits == 8 { 5 } else { 1 });
    }
}

#[test]
fn red_level_recomputes_install_warnings_after_drawing_an_asset_and_an_agenda() {
    let mut b = fixture();
    b.game.corp.hand.clear();
    let target = top(&mut b, "nico_campaign");
    let excluded = top(&mut b, "bellona");
    play(&mut b, "red_level_clearance");
    for (i, mode) in ["draw-2-cards", "install-a-non-agenda"]
        .into_iter()
        .enumerate()
    {
        assert!(offered(&b, excluded).is_none());
        let corp = crate::view::view(&b.game, Corp, &b.game.actions());
        let effects = &corp["effectChoices"];
        assert_eq!(effects["step"], i + 1);
        let rows = effects["rows"].as_array().unwrap();
        let row = |s: &str| rows.iter().find(|r| r["mode"] == s).unwrap();
        assert_eq!(
            row("install-a-non-agenda")["warningMessage"].is_object(),
            i == 0
        );
        assert_eq!(row("draw-2-cards")["taken"], i);
        b.choose(|a| a["mode"] == mode);
    }
    // The only eligible installation and its only destination may
    // resolve immediately. A subsequent regular action can play the agenda.
    if pending(&b) {
        assert!(offered(&b, excluded).is_none());
        if offered(&b, target).is_some() {
            select(&mut b, target);
        }
        if !installed(&b, target) {
            b.choose(|a| a["server"] == "new");
        }
    }
    assert!(has(&b.game.corp.hand, excluded));
    assert!(installed(&b, target));
    assert!(!piece(&b, target).rezzed);
    assert_eq!(b.game.corp.credits, 4);
}

#[test]
fn sprint_shuffles_together_a_new_draw_and_an_existing_hq_card() {
    let mut b = fixture();
    let old = b.game.corp.hand[0].uid;
    let [first, second, third] = [0, 1, 2].map(|i| b.game.corp.deck[i].uid);
    play(&mut b, "sprint");
    select(&mut b, old);
    select(&mut b, third);
    for uid in [old, third] {
        assert!(has(&b.game.corp.deck, uid));
    }
    for uid in [first, second] {
        assert!(has(&b.game.corp.hand, uid));
    }
    assert_eq!(b.game.corp.hand.len(), 6);
}

#[test]
fn scapenet_skips_empty_bid_pools_removes_only_eligible_targets_and_loses_ties() {
    for (resist, extra_chip) in [(0, false), (6, false), (7, false), (6, true)] {
        let mut b = fixture();
        let chip = install(&mut b, "simulchip", "");
        let spare = extra_chip.then(|| install(&mut b, "akamatsu_mem_chip", ""));
        let program = install(&mut b, "cleaver", "");
        b.game.last_runner.successful.ensure_total(1);
        let op = hand(&mut b, "scapenet");
        if resist == 0 {
            b.game.corp.credits = price("scapenet");
        }
        let pool = if resist == 0 { 0 } else { 7 };
        b.game.runner.credits = pool;
        play_copy(&mut b, op);
        if pool > 0 {
            for (side, bid) in [(Corp, 0), (Runner, resist)] {
                assert_eq!(b.game.side, side);
                assert!(offered(&b, program).is_none());
                let seat = crate::view::view(&b.game, side, &b.game.actions());
                assert_eq!(seat["traceBid"]["uid"], b.game.uid(op));
                assert!(seat.get("focus").is_none());
                exact(&mut b, Action::Bid(bid));
            }
        } else {
            assert!(!b.game.actions().contains(&Action::Bid(0)));
        }
        if let Some(spare) = spare {
            assert!(offered(&b, spare).is_some());
        }
        if resist < 7 && pending(&b) {
            assert!(offered(&b, program).is_none());
            select(&mut b, chip);
        }
        assert_eq!(installed(&b, chip), resist == 7);
        assert_eq!(has(&b.game.runner.removed, chip), resist < 7);
        assert!(spare.is_none_or(|spare| installed(&b, spare)));
        assert!(installed(&b, program));
        assert_eq!(b.game.runner.credits, pool - resist);
        assert!(!has(&b.game.runner.discard, chip));
    }
}
