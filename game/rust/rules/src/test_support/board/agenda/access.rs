//! Agenda accesses and run windows from tests/matches/agenda{Access,Run}.test.ts.
//! Every public answer goes through the board driver's live and restored paths.
use super::super::identity as legacy;
use super::*;

pub(super) fn runner(servers: Value) -> Value {
    let mut p = table(servers);
    p["side"] = "runner".into();
    p["active"] = "runner".into();
    p
}

pub(super) fn observer(print: &str, sites: Value) -> Value {
    let mut p = runner(sites);
    p["corp"]["scored"] = json!([print]);
    p
}

fn observing(print: &str) -> Value {
    observer(
        print,
        json!([
            {"id":"hq","ice":[{"id":"ice_wall","counters":{"advancement":1}},"fire_wall"]},
            {"id":"remote1","root":[{"id":"pad_campaign","rezzed":true}]}
        ]),
    )
}

pub(in super::super) fn hold_agendas(b: &mut Board, print: &str, copies: usize, counters: i16) {
    for _ in 0..copies {
        let mut card = legacy::copy(b, print);
        card.faceup = true;
        card.agenda = counters;
        b.game.enter_score_area(card, Side::Corp, false).unwrap();
    }
}

pub(super) fn proceed(b: &mut Board) {
    for _ in 0..30 {
        if !b.game.actions().contains(&Action::Continue) {
            return;
        }
        b.kind("continue");
    }
    panic!("no next run decision");
}

pub(super) fn run(p: Value, site: &str) -> Board {
    let mut b = Board::open(p);
    b.run(site);
    proceed(&mut b);
    b
}

pub(super) fn rd(print: &str) -> Value {
    let mut p = runner(json!([{"id":"hq","ice":["ice_wall","fire_wall"]}]));
    p["corp"]["scored"] = json!([]);
    p["corp"]["deck"]
        .as_array_mut()
        .unwrap()
        .insert(0, print.into());
    p["rig"].as_array_mut().unwrap().push("mimic".into());
    p
}

fn access(print: &str) -> Board {
    run(rd(print), "rd")
}

#[track_caller]
pub(super) fn steal(b: &mut Board) {
    b.choose(|a| a["access"] == "steal");
}

fn can_steal(b: &Board) -> bool {
    b.offers().iter().any(|a| a["access"] == "steal")
}

#[test]
fn award_bait_advances_only_the_selected_ice_by_the_selected_amount() {
    for n in [-1, 0, 1, 2] {
        let mut b = access("award_bait");
        if n < 0 {
            pick(&mut b, "decline");
        } else {
            b.card("ice_wall");
            assert_eq!(focus(&b), "ice_wall");
            amount(&mut b, n);
        }
        assert_eq!(b.game.side, Side::Runner);
        steal(&mut b);
        assert_eq!(installed(&b, "ice_wall").unwrap().advancement, n.max(0));
        assert_eq!(installed(&b, "fire_wall").unwrap().advancement, 0);
        assert_eq!(b.game.runner.scored[0].id.name(), "award_bait");
    }
}

#[test]
fn reboot_award_bait_can_place_three_advancement_counters() {
    let mut b = access("reboot_award_bait");
    b.card("fire_wall");
    amount(&mut b, 3);
    assert_eq!(installed(&b, "fire_wall").unwrap().advancement, 3);
}

#[test]
fn optional_income_and_protection_resolve_before_the_steal() {
    for yes in [false, true] {
        let mut b = access("explode_a_palooza");
        answer(&mut b, yes);
        assert_eq!(b.game.corp.credits, if yes { 25 } else { 20 });
        steal(&mut b);
        assert_eq!(b.game.runner.scored.len(), 1);
        let mut b = access("reboot_plausible_deniability");
        answer(&mut b, yes);
        assert_eq!(b.game.corp.credits, if yes { 18 } else { 20 });
        assert_eq!(can_steal(&b), !yes);
        if !yes {
            steal(&mut b);
        }
        assert_eq!(b.game.runner.scored.len(), usize::from(!yes));
    }
}

#[test]
fn stealing_pays_with_the_chosen_program_installed_pair_or_grip_card() {
    let mut drone = access("sds_drone_deployment");
    steal(&mut drone);
    drone.card("mimic");
    assert_eq!(drone.game.runner.discard[0].id.name(), "mimic");
    let mut degree = access("degree_mill");
    steal(&mut degree);
    degree.card("akamatsu_mem_chip");
    degree.card("corroder");
    assert_eq!(degree.game.runner.deck.len(), 7);
    assert_eq!(
        degree
            .game
            .rig
            .iter()
            .map(|p| p.id.name())
            .collect::<Vec<_>>(),
        ["daily_casts", "mimic"]
    );
    let mut mind = access("reboot_mindmap_optimization");
    steal(&mut mind);
    mind.card("sure_gamble");
    assert_eq!(mind.game.runner.hand.len(), 4);
    for b in [drone, degree, mind] {
        assert_eq!(b.game.runner.scored.len(), 1);
    }
}

#[test]
fn optional_archives_recovery_returns_priority_after_a_steal() {
    for yes in [false, true] {
        let mut b = access("the_basalt_spire");
        steal(&mut b);
        answer(&mut b, yes);
        assert_eq!(b.game.side, if yes { Side::Corp } else { Side::Runner });
        if yes {
            b.card("hedge_fund");
        }
        assert_eq!(b.game.corp.hand.len(), if yes { 4 } else { 3 });
        assert_eq!(b.game.runner.scored.len(), 1);
        assert_eq!(
            b.game
                .corp
                .discard
                .iter()
                .any(|p| p.id.name() == "hedge_fund"),
            !yes
        );
        assert_eq!(b.game.side, Side::Runner);
        assert!(b.game.run.is_none());
    }
}

#[test]
fn basalt_smart_recovery_waits_for_consent_then_returns_runner_priority() {
    let mut position = rd("the_basalt_spire");
    position["corp"]["discard"] = json!(["hedge_fund"]);
    let mut b = run(position, "rd");
    steal(&mut b);
    let mut manual = b.reopen();
    manual.game.manual_windows[Side::Corp as usize] = true;
    assert_eq!(b.game.actions(), manual.game.actions());
    let recovered = b.game.corp.discard[0].uid;
    let mut declined = b.reopen();
    answer(&mut declined, false);
    assert_eq!(declined.game.corp.discard[0].uid, recovered);
    answer(&mut b, true);
    answer(&mut manual, true);
    assert_eq!(manual.game.actions(), [Action::Select(recovered)]);
    manual.card("hedge_fund");
    assert_eq!(b.game.side, Side::Runner);
    assert!(b.game.run.is_none());
    assert!(b.game.corp.discard.is_empty());
    assert!(b.game.corp.hand.iter().any(|p| p.uid == recovered));
    assert_eq!(b.game.actions(), manual.game.actions());
}

#[test]
fn divested_trust_can_forfeit_decline_or_skip_both_copies() {
    for (copies, forfeit) in [(1, true), (1, false), (2, false)] {
        let mut b = legacy::opening();
        hold_agendas(&mut b, "divested_trust", copies, 0);
        legacy::start(&mut b, Side::Runner);
        legacy::top(&mut b, "hostile_takeover");
        b.run("rd");
        proceed(&mut b);
        let bank = b.game.corp.credits;
        steal(&mut b);
        if copies == 2 {
            pick(&mut b, "skip-window");
        } else {
            answer(&mut b, forfeit);
        }
        assert_eq!(b.game.runner.scored.len(), usize::from(!forfeit));
        assert_eq!(b.game.corp.scored.len(), copies - usize::from(forfeit));
        assert_eq!(b.game.corp.credits - bank, if forfeit { 5 } else { 0 });
        assert!(b.game.run.is_none());
    }
}

#[test]
fn only_confirmed_steals_pay_credits_clicks_and_damage() {
    for (print, credits, clicks, damage) in [
        ("bellona", 5, 0, 0),
        ("melies_city_luxury_line", 0, 1, 0),
        ("napd_contract", 4, 0, 0),
        ("reboot_napd_contract", 3, 0, 0),
        ("ikawah_project", 2, 1, 0),
        ("reboot_ikawah_project", 2, 1, 0),
        ("fetal_ai", 2, 0, 0),
        ("reboot_fetal_ai", 2, 0, 0),
        ("obokata_protocol", 0, 0, 4),
    ] {
        for yes in [false, true] {
            let mut b = access(print);
            let before = b.game.runner.hand.len();
            assert_eq!(
                before,
                if print.ends_with("fetal_ai") { 3 } else { 5 },
                "{print}"
            );
            let decision = if yes { "steal" } else { "leave" };
            b.choose(|a| a["access"] == decision);
            let r = &b.game.runner;
            assert_eq!(r.scored.len(), usize::from(yes), "{print}");
            assert_eq!(r.credits, 12 - if yes { credits } else { 0 }, "{print}");
            assert_eq!(r.clicks, 2 - if yes { clicks } else { 0 }, "{print}");
            assert_eq!(
                r.hand.len(),
                before - if yes { damage } else { 0 },
                "{print}"
            );
        }
    }
}

pub(in super::super) fn bids(b: &mut Board, corp: i16, runner: i16) {
    assert_eq!(b.game.side, Side::Corp);
    amount(b, corp);
    assert_eq!(b.game.side, Side::Runner);
    amount(b, runner);
}

#[test]
fn matching_secret_bids_allow_the_steal_and_prevent_core_damage() {
    for bid in [1, 2] {
        for print in ["the_future_perfect", "reboot_the_future_perfect"] {
            let mut b = access(print);
            bids(&mut b, 1, bid);
            assert_eq!(can_steal(&b), bid == 1);
            if bid == 1 {
                steal(&mut b);
                assert_eq!(b.game.runner.scored.len(), 1);
            }
        }
        let mut b = score("see_how_they_run");
        bids(&mut b, 1, bid);
        assert_eq!(b.game.runner.core, u8::from(bid != 1));
        assert_eq!(b.game.runner.tags, 3);
        assert_eq!(b.game.runner.hand.len(), 4);
    }
}

#[test]
fn mismatched_bids_give_the_corp_control_of_hq_access() {
    for bid in [0, 1] {
        let mut b = run(observer("dedicated_neural_net", json!([])), "hq");
        bids(&mut b, 0, bid);
        if bid == 1 {
            assert_eq!(b.game.side, Side::Corp);
            b.card("hostile_takeover");
            steal(&mut b);
            assert_eq!(b.game.runner.scored[0].id.name(), "hostile_takeover");
        } else {
            assert_eq!(b.game.side, Side::Runner);
        }
    }
}

#[test]
fn only_successful_agenda_traces_trash_connections_or_give_tags() {
    for success in [true, false] {
        let mut p = setup("paper_trail");
        p["rig"].as_array_mut().unwrap().push("kati_jones".into());
        let mut b = score_position(p);
        let bid = if success { 0 } else { 6 };
        bids(&mut b, 0, bid);
        assert_eq!(
            b.game.rig.iter().any(|p| p.id.name() == "kati_jones"),
            !success
        );
        for print in ["restructured_datapool", "reboot_restructured_datapool"] {
            let mut b = activated::active(print);
            bids(&mut b, 2, bid);
            assert_eq!(b.game.runner.tags, if success { 3 } else { 2 });
        }
    }
}

#[test]
fn access_damage_tags_and_scoring_precede_stealing() {
    let mut b = run(
        runner(
            json!([{"id":"remote1","root":[{"id":"city_works_project","counters":{"advancement":1}}]}]),
        ),
        "remote1",
    );
    assert_eq!(b.game.runner.hand.len(), 2);
    steal(&mut b);
    assert_eq!(b.game.runner.scored.len(), 1);
    for (print, tags) in [("tgtbt", 3), ("reboot_tgtbt", 4)] {
        let mut b = access(print);
        assert_eq!(b.game.runner.tags, tags);
        steal(&mut b);
        assert_eq!(b.game.runner.scored.len(), 1);
    }
    let b = access("quantum_predictive_model");
    assert_eq!(b.game.corp.scored[0].id.name(), "quantum_predictive_model");
    assert!(b.game.runner.scored.is_empty());
}

#[test]
fn stolen_agendas_apply_their_printed_changes_and_counters() {
    for (print, effect, change) in [
        ("fujii_asset_retrieval", Grip, -2),
        ("sting", Grip, -1),
        ("tomorrows_headline", Tags, 1),
        ("oracle_thinktank", Tags, 1),
        ("clone_retirement", Publicity, 1),
        ("witch_hunt", Publicity, 1),
        ("vulcan_coverup", Publicity, 1),
        ("reboot_vulcan_coverup", Publicity, 1),
        ("hyperloop_extension", Bank, 3),
        ("improved_protein_source", Wallet, 4),
    ] {
        let mut b = access(print);
        let before = effect.read(&b.game);
        steal(&mut b);
        assert_eq!(effect.read(&b.game), before + change, "{print}");
    }
    for (print, credits, agenda) in [
        ("ssl_endorsement", 9, 0),
        ("next_big_thing", 0, 1),
        ("project_vacheron", 0, 4),
    ] {
        let mut b = access(print);
        steal(&mut b);
        let card = &b.game.runner.scored[0];
        assert_eq!((card.credits, card.agenda), (credits, agenda), "{print}");
        if print == "project_vacheron" {
            assert_eq!(b.game.runner.points, 0);
            finish_turn(&mut b);
            finish_turn(&mut b);
            assert_eq!(b.game.runner.scored[0].agenda, 3);
        }
    }
    let mut b = access("bacterial_programming");
    steal(&mut b);
    answer(&mut b, false);
    assert_eq!(b.game.corp.deck[0].id.name(), "ice_wall");
    assert_eq!(b.game.side, Side::Runner);
    assert!(b.game.run.is_none());
    let mut b = run(
        runner(
            json!([{"id":"remote1","root":["send_a_message"]},{"id":"hq","ice":[{"id":"eli_1_0","rezzed":false}]}]),
        ),
        "remote1",
    );
    steal(&mut b);
    b.card("eli_1_0");
    assert!(installed(&b, "eli_1_0").unwrap().rezzed);
}

#[test]
fn run_events_and_prevention_interrupt_the_agenda() {
    let mut p = observing("better_citizen_program");
    p["runner"]["hand"] = json!(["account_siphon"]);
    let mut b = Board::open(p);
    b.card("account_siphon");
    answer(&mut b, true);
    assert_eq!(b.game.runner.tags, 3);
    let mut p = rd("fetal_ai");
    p["rig"] = json!(["net_shield"]);
    p["servers"] = json!([]);
    p["corp"]["scored"] = json!(["hostile_takeover"]);
    let mut b = run(p, "rd");
    answer(&mut b, true);
    assert_eq!(b.game.runner.hand.len(), 4);
    steal(&mut b);
    assert_eq!(b.game.runner.credits, 9);
}

#[test]
fn first_run_income_can_draw_pay_or_decline() {
    use crate::corp_extra::orders::Choice::Mode;
    use trace7_cards::orders::modes::ModeId::{Decline, Draw, Gain};
    for (choice, hand, bank) in [(Draw, 4, 20), (Gain, 3, 21), (Decline, 3, 20)] {
        let mut b = run(observing("advanced_concept_hopper"), "rd");
        let index = b
            .game
            .actions()
            .iter()
            .position(|a| *a == Action::CorpChoice(Mode(choice)))
            .unwrap();
        b.choose_index(index, None);
        assert_eq!(b.game.corp.hand.len(), hand);
        assert_eq!(b.game.corp.credits, bank);
    }
}

#[test]
fn optional_run_triggers_derez_transfer_or_place_counters() {
    for yes in [false, true] {
        let target = if yes { "ice_wall" } else { "decline" };
        let mut b = run(observing("stegodon_mk_iv"), "rd");
        pick(&mut b, target);
        assert_eq!(installed(&b, "ice_wall").unwrap().rezzed, !yes);
        assert_eq!(b.game.corp.credits, if yes { 21 } else { 20 });
        let mut b = run(observing("reboot_adaptive_netbranes"), "rd");
        pick(&mut b, target);
        if yes {
            assert_eq!(b.game.side, Side::Corp);
            b.card("pad_campaign");
        }
        assert_eq!(
            installed(&b, "pad_campaign").unwrap().advancement,
            i16::from(yes)
        );
        assert_eq!(
            installed(&b, "ice_wall").unwrap().advancement,
            i16::from(!yes)
        );
        assert_eq!(b.game.side, Side::Runner);
        let mut b = run(observing("puppet_master"), "rd");
        pick(&mut b, target);
        assert_eq!(
            installed(&b, "ice_wall").unwrap().advancement,
            if yes { 2 } else { 1 }
        );
    }
}

#[test]
fn repeat_encounter_requires_one_credit_or_one_selected_hq_card() {
    for cost in ["decline", "pay", "trash"] {
        let mut p = observer(
            "sisyphus_protocol",
            json!([{"id":"rd","ice":["neural_katana"]}]),
        );
        p["runner"]["hand"] = json!(vec!["sure_gamble"; 7]);
        let mut b = run(p, "rd");
        pick(&mut b, cost);
        if cost == "trash" {
            assert_eq!(b.game.side, Side::Corp);
            assert_eq!(
                b.offers()
                    .iter()
                    .filter(|a| a["pickPurpose"] == "trash")
                    .count(),
                b.game.corp.hand.len()
            );
            b.card("pad_campaign");
        }
        proceed(&mut b);
        assert_eq!(
            b.game.runner.hand.len(),
            if cost == "decline" { 4 } else { 1 }
        );
        assert_eq!(b.game.corp.credits, if cost == "pay" { 19 } else { 20 });
        assert_eq!(b.game.corp.hand.len(), if cost == "trash" { 2 } else { 3 });
    }
}

#[test]
fn lightning_laboratory_can_decline_one_or_skip_all_copies() {
    for copies in [1, 2] {
        let mut b = legacy::opening();
        legacy::install(&mut b, "ice_wall", "hq");
        hold_agendas(&mut b, "lightning_laboratory", copies, 1);
        legacy::start(&mut b, Side::Runner);
        b.run("hq");
        proceed(&mut b);
        if copies == 1 {
            answer(&mut b, false);
        } else {
            pick(&mut b, "skip-window");
        }
        assert!(b.game.corp.scored.iter().all(|a| a.agenda == 1));
        assert!(!installed(&b, "ice_wall").unwrap().rezzed);
        assert!(!b.game.actions().contains(&Action::Answer(true)));
    }
}

// Identical cards are interchangeable for ordering only. The answer
// authorizes declining this exact group of outstanding instructions.
#[test]
fn a_joint_decline_cannot_retarget_another_copy_or_merge_unequal_counters() {
    use crate::corp_extra::orders::Choice::SkipWindow;

    fn pair(manual: bool, second: i16, replace: bool) -> Board {
        let mut b = legacy::opening();
        legacy::install(&mut b, "ice_wall", "hq");
        hold_agendas(&mut b, "lightning_laboratory", 1, 1);
        if replace {
            // Keep the active source, change only the other physical copy.
            legacy::discard(&mut b, "hedge_fund");
        }
        hold_agendas(&mut b, "lightning_laboratory", 1, second);
        legacy::start(&mut b, Side::Runner);
        b.game.manual_windows[Side::Corp as usize] = manual;
        b.run("hq");
        proceed(&mut b);
        b
    }
    let mut smart = pair(false, 1, false);
    let skip = smart
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::CorpChoice(SkipWindow { .. })))
        .expect("identical offers must have a joint decline");
    let mut other = pair(false, 1, true);
    let first = smart.game.corp.scored[0].uid;
    let sibling = smart.game.corp.scored[1].uid;
    let Action::CorpChoice(SkipWindow {
        source, remaining, ..
    }) = &skip
    else {
        unreachable!()
    };
    assert_eq!(*source, first);
    assert_eq!(
        remaining.iter().map(|(uid, _)| *uid).collect::<Vec<_>>(),
        [sibling]
    );
    assert_eq!(other.game.corp.scored[0].uid, first);
    assert_ne!(other.game.corp.scored[1].uid, sibling);
    let before = other.game.actions();
    assert!(other.game.apply(skip.clone()).is_err());
    assert_eq!(other.game.actions(), before);
    pick(&mut other, "skip-window");

    for (manual, second) in [(true, 1), (false, 2)] {
        let mut b = pair(manual, second, false);
        assert_eq!(b.game.trigger_order().len(), 2);
        let handle = b.game.uid(first);
        b.choose(|a| a["card"] == handle);
        if !manual {
            assert!(
                !b.game
                    .actions()
                    .iter()
                    .any(|a| matches!(a, Action::CorpChoice(SkipWindow { .. })))
            );
        }
        answer(&mut b, false);
        assert_eq!(b.game.prompt.unwrap().source, sibling);
        assert!(b.game.apply(skip.clone()).is_err());
        answer(&mut b, false);
        assert_eq!(b.game.corp.scored[0].agenda, 1);
        assert_eq!(b.game.corp.scored[1].agenda, second);
        assert!(!installed(&b, "ice_wall").unwrap().rezzed);
    }
    pick(&mut smart, "skip-window");
    assert!(!smart.game.actions().contains(&Action::Answer(true)));
}

#[test]
fn lightning_laboratory_can_rez_fewer_and_derez_other_ice() {
    let charged = json!({"id":"lightning_laboratory","counters":{"agenda":1}});
    let mut p = runner(json!([{"id":"rd","ice":[{"id":"fire_wall","rezzed":false},
        {"id":"eli_1_0","rezzed":false},"palisade","ice_wall"]}]));
    p["corp"]["scored"] = json!([charged]);
    let mut b = run(p, "rd");
    answer(&mut b, true);
    assert_eq!(b.game.corp.scored[0].agenda, 0);
    b.card("fire_wall");
    if b.offers()
        .iter()
        .any(|a| a["id"] == "eli_1_0" && a["kind"] != "rez")
    {
        pick(&mut b, "decline");
    }
    proceed(&mut b);
    assert!(installed(&b, "fire_wall").unwrap().rezzed);
    assert!(!installed(&b, "eli_1_0").unwrap().rezzed);
    while b.game.runner.clicks > 0 {
        b.kind("credit");
        proceed(&mut b);
    }
    if b.offers().iter().any(|a| a["kind"] == "end-turn") {
        b.kind("end-turn");
        proceed(&mut b);
    }
    b.card("palisade");
    b.card("ice_wall");
    assert!(!installed(&b, "palisade").unwrap().rezzed);
    assert!(!installed(&b, "ice_wall").unwrap().rezzed);
    assert!(installed(&b, "fire_wall").unwrap().rezzed);
}

#[track_caller]
pub(super) fn until(b: &mut Board, target: impl Fn(&Value) -> bool) {
    for _ in 0..25 {
        if let Some(i) = b.offers().iter().position(&target) {
            b.choose_index(i, None);
            return;
        }
        b.kind("continue");
    }
    panic!("missing run opportunity");
}

fn paid(b: &mut Board) {
    let source = b.game.uid(b.game.corp.scored[0].uid);
    until(b, |a| a["card"] == source);
}

pub(super) fn during_run(print: &str) -> Board {
    let mut p = runner(json!([{"id":"rd","ice":["ice_wall","neural_katana"]}]));
    p["corp"]["hand"] = json!(["enigma", "fire_wall"]);
    p["runner"]["hand"] = json!(vec!["sure_gamble"; 6]);
    let counter = if print == "labyrinthine_servers" {
        "power"
    } else {
        "agenda"
    };
    p["corp"]["scored"] = json!([{"id":print,"counters":{(counter):1}}]);
    let mut b = Board::open(p);
    b.hold(Side::Corp, "initiation");
    b.run("rd");
    if print != "labyrinthine_servers" {
        paid(&mut b);
    }
    b
}

#[test]
fn extra_net_damage_subroutine_fires_on_the_selected_sentry() {
    let mut b = during_run("project_kusanagi");
    b.card("neural_katana");
    until(&mut b, |a| a["kind"] == "jack-out");
    assert_eq!(b.game.runner.hand.len(), 2);
    assert_eq!(b.game.corp.scored[0].agenda, 0);
}

#[test]
fn swapping_outermost_ice_allows_jacking_out_before_damage() {
    let mut b = during_run("project_yagi_uda");
    b.card("neural_katana");
    b.card("enigma");
    answer(&mut b, true);
    assert!(b.game.run.is_none());
    assert!(
        b.game
            .corp
            .hand
            .iter()
            .any(|p| p.id.name() == "neural_katana")
    );
    assert!(
        b.game
            .server("rd")
            .unwrap()
            .ice
            .iter()
            .any(|p| p.id.name() == "enigma")
    );
    assert_eq!(b.game.runner.hand.len(), 6);
}

#[test]
fn armored_servers_charges_one_grip_card_to_jack_out() {
    let mut b = during_run("armored_servers");
    until(&mut b, |a| a["kind"] == "jack-out");
    b.card("sure_gamble");
    assert_eq!(b.game.runner.hand.len(), 2);
    assert!(b.game.run.is_none());
}

#[test]
fn labyrinthine_servers_only_spends_power_when_preventing_jack_out() {
    for yes in [false, true] {
        let mut b = during_run("labyrinthine_servers");
        until(&mut b, |a| a["kind"] == "jack-out");
        answer(&mut b, yes);
        assert_eq!(b.game.corp.scored[0].power, i16::from(!yes));
        assert_eq!(b.game.run.is_some(), yes);
    }
}

#[test]
fn paid_agendas_redirect_end_block_success_deal_damage_or_remove_clicks() {
    let b = during_run("proprionegation");
    assert_eq!(b.game.run.as_ref().unwrap().server, "archives");
    assert!(during_run("nisei_mk_ii").game.run.is_none());
    assert!(
        during_run("transport_monopoly")
            .game
            .run
            .as_ref()
            .unwrap()
            .run_effects()
            .prevent_success
    );
    assert_eq!(during_run("house_of_knives").game.runner.hand.len(), 5);
    let b = during_run("false_lead");
    assert_eq!(b.game.runner.clicks, 0);
    assert!(b.game.corp.scored.is_empty());
}

#[test]
fn wotan_adds_one_end_the_run_to_the_approached_bioroid() {
    use trace7_cards::ice::{RowLabel, Subroutine};
    for print in ["project_wotan", "reboot_project_wotan"] {
        let mut p = runner(json!([{"id":"rd","ice":["eli_1_0"]}]));
        p["corp"]["scored"] = json!([{"id":print,"counters":{"agenda":1}}]);
        let mut b = Board::open(p);
        b.hold(Side::Corp, "approach-ice");
        b.run("rd");
        paid(&mut b);
        let ice = installed(&b, "eli_1_0").unwrap();
        let grants = crate::run::live_subroutines(&b.game, ice).filter(|r| {
            matches!(r.label, RowLabel::GrantedBy(from, _) if from.name() == print)
                && matches!(r.instruction, Subroutine::EndRun)
        });
        assert_eq!(grants.count(), 1);
        assert_eq!(b.game.corp.scored[0].agenda, 0);
    }
}

#[test]
fn ancestral_imager_damages_the_runner_after_jacking_out() {
    for (print, left) in [("ancestral_imager", 1), ("reboot_ancestral_imager", 0)] {
        let p = observer(
            print,
            json!([{"id":"rd","ice":["ice_wall","neural_katana"]}]),
        );
        let mut b = Board::open(p);
        b.run("rd");
        until(&mut b, |a| a["kind"] == "jack-out");
        assert_eq!(b.game.runner.hand.len(), left);
        assert!(b.game.run.is_none());
    }
}

#[test]
fn armored_servers_requires_a_grip_card_before_the_break() {
    let mut b = during_run("armored_servers");
    until(&mut b, |a| {
        a["id"] == "corroder" && a["breakCount"].as_u64().is_some_and(|n| n > 0)
    });
    b.card("sure_gamble");
    assert_eq!(b.game.runner.hand.len(), 2);
    assert!(b.game.run.as_ref().unwrap().subs[0].broken);
}
