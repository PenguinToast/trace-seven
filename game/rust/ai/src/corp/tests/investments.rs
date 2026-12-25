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

#[test]
fn a_paid_inner_stop_can_save_the_next_score_on_the_same_server() {
    for (bank, active, protect) in [(3, true, false), (6, true, true), (3, false, true)] {
        let mut t = Office::listed(&[("carmen", 1), ("begemot", 1), ("sure_gamble", 10)]);
        let room = t.put("project_ingatan", "new");
        let site = t.site(room);
        if active {
            t.live("afshar", &site);
        }
        t.put("manegarm_skunkworks", &site);
        let outer = t.put("bumi_1_0", &site);
        t.rig("carmen");
        t.rig("begemot");
        t.game.corp.credits = bank;
        t.game.runner.credits = 13;
        t.game.runner.clicks = 0;
        approach(&mut t, outer);
        assert_eq!(t.step().card == t.handle(outer), protect, "{bank} {active}");
        if !protect {
            assert_eq!(t.game.corp.credits, 3);
            t.ai_both_until(80, |t| t.scored(room));
            assert!(t.scored(room));
        }
    }
}

#[test]
fn two_paid_rez_hits_need_two_separate_cards_to_discard() {
    let mut t = Office::standard();
    t.put("anemone", "new");
    t.put("anemone", "remote1");
    t.game.corp.hand.clear();
    t.add("project_ingatan");
    for spares in 0..=2 {
        let v = t.observe();
        let seat = crate::Seat::new(&v, &t.memory, t.context());
        let guard = seat.coverage_after(seat.server("remote1"), 6, None);
        assert_eq!(guard.passage, 2 * spares);
        t.add("hedge_fund");
    }
}

#[test]
fn the_last_card_in_hq_can_pay_a_lethal_rez_even_on_an_empty_remote() {
    for lethal in [false, true] {
        let mut t = Office::standard();
        let wall = t.put("anemone", "new");
        t.add("project_ingatan");
        t.game.corp.credits = 3;
        t.game.runner.hand.clear();
        if !lethal {
            for _ in 0..3 {
                let p = t.game.runner.deck.pop().unwrap();
                t.game.runner.hand.push(p);
            }
        }
        approach(&mut t, wall);
        assert_eq!(t.step().card == t.handle(wall), lethal);
        if lethal {
            t.ai_both_until(12, |t| t.game.winner.is_some());
            assert_eq!(t.game.winner, Some(Corp));
        }
    }
}

#[test]
fn a_free_rez_can_pay_on_encounter_even_when_hq_has_no_prize() {
    let mut t = Office::standard();
    let wall = t.put("pop_up_window", "hq");
    t.game.corp.credits = 0;
    approach(&mut t, wall);
    assert_eq!(t.step().card, t.handle(wall));
    t.ai_both_until(16, |t| t.game.corp.credits > 0);
    assert_eq!(t.game.corp.credits, 1);
}

#[test]
fn automatic_bypass_must_buy_a_following_encounter_or_a_rez_effect() {
    for (event, inner, outer, bank, recurring, defend) in [
        ("inside_job", false, "ice_wall", 6, 0, false),
        ("inside_job", false, "guard", 6, 0, true),
        ("inside_job", false, "envelopment", 6, 0, false),
        ("s_dobrado", false, "ice_wall", 6, 0, false),
        ("inside_job", true, "ice_wall", 6, 0, true),
        ("spear_phishing", false, "ice_wall", 6, 0, false),
        ("spear_phishing", true, "ice_wall", 6, 0, true),
        ("feint", true, "ice_wall", 6, 0, false),
        ("inside_job", false, "anemone", 6, 0, true),
        // Both rezzes draw on the same two recurring credits.
        ("inside_job", true, "ice_wall", 1, 2, false),
        ("inside_job", true, "ice_wall", 2, 2, true),
    ] {
        let mut t = Office::standard();
        t.add("project_ingatan");
        t.add("hedge_fund");
        if inner {
            t.put("afshar", "hq");
        }
        let wall = t.put(outer, "hq");
        let via = t.add(event);
        t.game.runner.credits = 7;
        t.game.runner.clicks = 4;
        t.game.corp.credits = bank;
        if recurring > 0 {
            let source = t.live("mumba_temple", "new");
            t.game.piece_mut(source).unwrap().credits = recurring;
        }
        t.game.side = Runner;
        t.game.active = Runner;
        t.game.phase = Phase::Action;
        let handle = t.handle(via);
        t.choose(|a| a.kind == "play" && a.card == handle);
        if t.game.run.is_none() {
            t.choose(|a| a.mode.as_deref() == Some("hq"));
        }
        for _ in 0..15 {
            if t.game.side == Corp
                && t.observe()
                    .offers
                    .iter()
                    .any(|a| a.kind == "rez" && a.card == t.handle(wall))
            {
                break;
            }
            t.apply(Action::Continue);
        }
        let action = t.step();
        assert_eq!(
            action.card == t.handle(wall),
            defend,
            "{event} {inner} {outer} bank={bank} recurring={recurring} {:?} {:?}",
            action.kind,
            action.id
        );
        if event == "inside_job" && inner && defend && recurring == 0 {
            // The first encounter consumed the bypass. The second must
            // use the live count, even though both ice began unrezzed.
            for _ in 0..20 {
                if t.game.side == Corp
                    && t.observe()
                        .offers
                        .iter()
                        .any(|a| a.kind == "rez" && a.id == id("afshar").ok())
                {
                    break;
                }
                t.apply(Action::Continue);
            }
            assert_eq!(t.observe().runner.passage.encounters, 1);
            assert_eq!(t.step().id, id("afshar").ok());
        }
    }
}

#[test]
fn the_rez_quote_and_resolving_choice_cannot_identify_a_facedown_trojan() {
    use trace7_rules::observation::IceRez;
    for (print, faceup, eligible) in [
        ("botulus", true, true),
        ("botulus", false, false),
        ("cleaver", false, false),
        ("cleaver", true, false),
    ] {
        let mut t = Office::new();
        let ice = t.put("bumi_1_0", "hq");
        let target = t.rig(print);
        let piece = t.game.piece_mut(target).unwrap();
        piece.faceup = faceup;
        if eligible {
            piece.host = Some(ice);
        }
        approach(&mut t, ice);
        let handle = t.handle(ice);
        let offer = t.choose(|a| a.kind == "rez" && a.card == handle);
        assert_eq!(
            offer.rez.ice.contains(&IceRez::MayTrashRunnerCard),
            eligible
        );
        assert_eq!(t.game.actions().contains(&Action::Select(target)), eligible);
        if eligible {
            t.apply(Action::Select(target));
            assert!(t.game.runner.discard.iter().any(|p| p.uid == target));
        }
    }
}

#[test]
fn optional_trash_offers_only_the_faceup_resource() {
    let mut t = Office::new();
    let agenda = t.put("above_the_law", "new");
    t.game.piece_mut(agenda).unwrap().advancement = 5;
    let target = t.rig("daily_casts");
    let hidden = t.rig("kati_jones");
    t.game.piece_mut(hidden).unwrap().faceup = false;
    t.choose(|a| a.kind == "score");
    let actions = t.game.actions();
    assert!(actions.contains(&Action::Select(target)));
    assert!(!actions.contains(&Action::Select(hidden)));
}

#[test]
fn charge_a_discard_breaker_on_rd_unless_a_free_decoder_covers_the_gate() {
    let rezzes = |free: bool| {
        let mut t = Office::listed(&[("faust", 1), ("yog_0", 1)]);
        let gate = t.put("enigma", "rd");
        t.rig("faust");
        if free {
            t.rig("yog_0");
        }
        for _ in 0..4 {
            t.add("sure_gamble");
        }
        t.game.corp.credits = 10;
        t.game.runner.credits = 10;
        approach(&mut t, gate);
        let v = t.observe();
        let choice = decide(&v, &t.memory, t.context()).unwrap();
        v.offers[choice.index].card == t.handle(gate)
    };
    assert!(rezzes(false));
    assert!(!rezzes(true));
}

#[test]
fn collect_payment_then_deny_the_extra_hq_accesses_even_with_clicks_left() {
    for multiple in [false, true] {
        let mut t = Office::standard();
        t.add("project_ingatan");
        t.add("hedge_fund");
        let ice = t.put("event_horizon", "hq");
        t.rig("carmen");
        t.game.corp.credits = 10;
        t.game.runner.credits = 10;
        t.game.runner.clicks = 4;
        t.game.side = Runner;
        t.game.active = Runner;
        t.game.phase = Phase::Action;
        if multiple {
            let event = t.add("legwork");
            let handle = t.handle(event);
            t.choose(|a| a.kind == "play" && a.card == handle);
        } else {
            t.apply(Action::Run("hq".into()));
        }
        let before = t.game.runner.credits;
        t.ai_both_until(40, |t| t.game.run.is_none());
        assert!(t.game.runner.credits < before);
        assert_eq!(t.game.corp.discard.iter().any(|p| p.uid == ice), multiple);
        if multiple {
            assert_eq!(t.game.runner.points, 0);
        }
    }
}

#[test]
fn an_ice_exchange_after_a_bypass_can_fund_a_new_lock() {
    for spare in [false, true] {
        let mut t = Office::standard();
        t.add("project_ingatan");
        if spare {
            t.add("enigma");
            t.add("pop_up_window");
        }
        let ice = t.put("tatu_bola", "hq");
        let event = t.add("inside_job");
        t.game.corp.credits = 5;
        t.game.runner.credits = 8;
        t.game.runner.clicks = 4;
        t.game.side = Runner;
        t.game.active = Runner;
        t.game.phase = Phase::Action;
        let handle = t.handle(event);
        t.choose(|a| a.kind == "play" && a.card == handle);
        if t.game.run.is_none() {
            t.choose(|a| a.mode.as_deref() == Some("hq"));
        }
        t.ai_both_until(40, |t| t.game.run.is_none());
        assert_eq!(t.game.corp.credits, if spare { 7 } else { 5 });
        assert_eq!(t.game.corp.hand.iter().any(|p| p.uid == ice), spare);
        if spare {
            assert!(
                !t.game
                    .corp
                    .hand
                    .iter()
                    .any(|p| p.id == id("enigma").unwrap())
            );
        }
    }
}
