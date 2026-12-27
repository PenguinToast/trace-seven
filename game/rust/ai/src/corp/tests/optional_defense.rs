//! Optional defensive decisions through the public Corp observation.
use super::{
    office::{Office, pool},
    rez_review::attack,
    turn_assets::start,
};
use trace7_rules::{
    Action,
    Side::Corp,
    Uid,
    priority::{self, Decision, Mode},
};

#[test]
fn preserve_a_forced_wall_unless_it_spends_the_remote_score() {
    use trace7_rules::Side::Runner;
    for credits in [3, 4] {
        let mut t = Office::standard();
        let wall = t.put("ice_wall", "rd");
        t.put("project_beale", "new");
        t.game.corp.credits = credits;
        t.game.side = Runner;
        t.game.active = Runner;
        t.game.runner.clicks = 1;
        t.add("forged_activation_orders");
        t.choose(|a| a.id == trace7_rules::id("forged_activation_orders").ok());
        t.apply(Action::Select(wall));
        let keep = credits == 4;
        assert_eq!(t.step().answer, Some(keep));
        assert_eq!(t.game.corp.credits, 3);
        assert_eq!(t.piece(wall).rezzed, keep);
    }
}

#[test]
fn next_design_protects_rd_before_refilling_an_agenda_free_opening_hand() {
    let mut t = Office::deal("opening", "reboot-precon-17", "reboot-precon-6");
    let corp = &mut t.game.corp;
    corp.deck.append(&mut corp.hand);
    for print in [
        "hedge_fund",
        "sweeps_week",
        "reboot_green_level_clearance",
        "shipment_from_sansan",
        "reboot_rototurret",
    ] {
        let index = corp.deck.iter().position(|p| p.id.name() == print).unwrap();
        corp.hand.push(corp.deck.remove(index));
    }
    let guard = corp.hand.last().unwrap().uid;
    t.apply(Action::Keep);
    t.apply(Action::Keep);
    let credits = t.game.corp.credits;
    assert_eq!(
        t.step().id,
        Some(trace7_rules::id("reboot_rototurret").unwrap())
    );
    assert_eq!(t.step().server.as_deref(), Some("rd"));
    assert_eq!(t.site(guard), "rd");
    assert_eq!(t.game.corp.hand.len(), 5);
    assert_eq!(t.game.corp.credits, credits);
}

#[test]
fn every_skirmish_tier_keeps_descent_in_play_at_turn_start() {
    for level in 0..=2 {
        let mut t = Office::new();
        t.level = level;
        let guard = t.live("descent", "rd");
        start(&mut t);
        assert_eq!(t.site(guard), "rd");
        assert!(t.piece(guard).rezzed, "level={level}");
    }
}

fn laboratory(t: &mut Office) {
    let mut p = t.copy("lightning_laboratory");
    p.faceup = true;
    p.agenda = 1;
    t.game.corp.scored.push(p);
}

fn question(t: &mut Office) {
    for _ in 0..30 {
        let menu = t.game.actions();
        if t.game.side == Corp && menu.contains(&Action::Answer(true)) {
            return;
        }
        match priority::policy(&t.game, &menu, Mode::Smart, true) {
            Decision::Pass(i) => t.apply(menu[i].clone()),
            Decision::Stop if menu.contains(&Action::Continue) => t.apply(Action::Continue),
            _ => panic!("missing optional question: {menu:?}"),
        }
    }
    panic!("no optional question")
}

#[test]
fn keep_all_the_counters_on_an_empty_or_fully_rezzed_server() {
    for (site, copies) in [("hq", 1), ("rd", 2)] {
        let mut t = Office::standard();
        let ice = t.live("palisade", "rd");
        for _ in 0..copies {
            laboratory(&mut t);
        }
        attack(&mut t, site);
        question(&mut t);
        // A recommendation has no special access to either deck list.
        let v = t.observe();
        let choice = crate::decide(
            &v,
            &crate::Memory::default(),
            crate::Context {
                level: crate::ARCHITECT,
                ..Default::default()
            },
        )
        .unwrap();
        let hint = &v.offers[choice.index];
        if copies == 1 {
            assert_eq!(hint.answer, Some(false));
        } else {
            assert_eq!(hint.mode.as_deref(), Some("skip-window"));
        }
        t.step();
        assert!(t.game.corp.scored.iter().all(|p| p.agenda == 1));
        assert!(!t.game.actions().contains(&Action::Answer(true)));
        finish_run(&mut t);
        while t.game.runner.clicks > 0 {
            t.apply(Action::Credit);
            t.settle();
        }
        t.apply(Action::EndTurn);
        t.ai_both_until(32, |t| t.game.active == Corp);
        assert!(t.piece(ice).rezzed);
    }
}

fn defend(list: &[(&str, u16)]) -> bool {
    let mut t = Office::new();
    t.opponent = pool(list);
    laboratory(&mut t);
    t.live("palisade", "rd");
    let second = t.put("afshar", "rd");
    t.rig("self_modifying_code");
    t.game.corp.credits = 0;
    t.game.runner.credits = 10;
    attack(&mut t, "rd");
    question(&mut t);
    let offer = t.step();
    assert_eq!(offer.answer, Some(list[1].0 == "cleaver"), "{offer:?}");
    if offer.answer == Some(true) {
        let selected = t.step();
        assert_eq!(selected.kind, "select");
    }
    t.piece(second).rezzed
}

#[test]
fn a_listed_fetchable_breaker_changes_whether_an_extra_defense_is_worth_a_counter() {
    assert!(!defend(&[("self_modifying_code", 1), ("sure_gamble", 3)]));
    assert!(defend(&[("self_modifying_code", 1), ("cleaver", 1)]));
}

fn encounter(t: &mut Office, ice: Uid, bank: i16) {
    t.game.runner.credits = bank;
    attack(t, "rd");
    t.game.run.as_mut().unwrap().credits = 4;
    question(t);
    assert_eq!(t.game.run.as_ref().unwrap().ice, Some(ice));
    t.step();
}

fn finish_run(t: &mut Office) {
    for _ in 0..32 {
        if t.game.run.is_none() {
            break;
        }
        let menu = t.game.actions();
        let pick = menu
            .iter()
            .find(|a| matches!(a, Action::Continue))
            .unwrap_or(&menu[0]);
        t.apply(pick.clone());
    }
    assert!(t.game.run.is_none());
    t.settle();
}

#[test]
fn drain_only_pool_credits_and_keep_the_advancement_against_run_credits() {
    let mut t = Office::standard();
    let ice = t.live("mestnichestvo", "rd");
    t.game.piece_mut(ice).unwrap().advancement = 1;
    encounter(&mut t, ice, 0);
    assert_eq!(t.piece(ice).advancement, 1);
    finish_run(&mut t);
    encounter(&mut t, ice, 5);
    assert_eq!(t.piece(ice).advancement, 0);
    assert_eq!(t.game.runner.credits, 2);
    assert_eq!(t.game.run.as_ref().unwrap().credits, 4);
}

#[test]
fn reveal_two_useful_rows_without_spending_the_cards_in_hq() {
    let mut t = Office::standard();
    t.live("galahad", "hq");
    t.add("excalibur");
    let stop = t.add("galahad");
    let hit = t.add("merlin");
    attack(&mut t, "hq");
    for _ in 0..20 {
        if t.game.side == Corp && t.observe().offers.iter().any(|a| a.kind == "select") {
            break;
        }
        t.pass();
    }
    let picks = [t.step().id, t.step().id];
    for print in ["merlin", "galahad"] {
        assert!(
            picks.contains(&Some(trace7_rules::id(print).unwrap())),
            "{picks:?}"
        );
    }
    assert!(t.in_hq(stop) && t.in_hq(hit));
}

fn reach_rez(t: &mut Office) {
    for _ in 0..12 {
        if t.game.side == Corp && t.observe().offers.iter().any(|a| a.kind == "rez") {
            return;
        }
        t.pass();
    }
    panic!("missing approach rez")
}

fn rez_on_approach(t: &mut Office) {
    reach_rez(t);
    t.choose(|a| a.kind == "rez");
}

#[test]
fn hafrun_keeps_hq_when_a_lock_would_not_change_passage() {
    for level in 0..=2 {
        for tools in [&[][..], &["carmen"], &["cleaver", "cleaver"]] {
            let mut t = Office::new();
            t.level = level;
            let cost = t.add("hedge_fund");
            t.put("hafrun", "rd");
            let resource = t.rig("dr_nuka_vrolyck");
            t.game.piece_mut(resource).unwrap().power = 2;
            for print in tools {
                t.rig(print);
            }
            attack(&mut t, "rd");
            rez_on_approach(&mut t);
            assert_eq!(t.step().answer, Some(false), "level={level}, {tools:?}");
            assert!(t.in_hq(cost));
        }
    }
}

#[test]
fn hafrun_after_a_committed_payment_prefers_a_redundant_breaker_to_an_unrelated_card() {
    let mut t = Office::new();
    let cost = t.add("hedge_fund");
    t.put("hafrun", "rd");
    t.rig("dr_nuka_vrolyck");
    t.rig("carmen");
    let copies = [t.rig("cleaver"), t.rig("cleaver")];
    attack(&mut t, "rd");
    rez_on_approach(&mut t);
    assert_eq!(t.pick().answer, Some(false));
    t.apply(Action::Select(cost));
    t.step();
    let run = t.game.run.as_ref().unwrap();
    assert!(copies.iter().any(|&uid| run.break_lock(uid).is_some()));
}

#[test]
fn hafrun_cannot_lock_a_replacement_in_the_heap() {
    let mut t = Office::new();
    let cost = t.add("hedge_fund");
    t.put("hafrun", "rd");
    t.rig("dr_nuka_vrolyck");
    t.rig("simulchip");
    t.rig("conduit");
    let target = t.rig("propeller");
    t.game.piece_mut(target).unwrap().power = 4;
    let mut spare = t.copy("euler");
    spare.faceup = true;
    t.game.runner.discard.push(spare);
    attack(&mut t, "rd");
    rez_on_approach(&mut t);
    // Simulchip can replace the breaker, but that new installation
    // isn't a target for a payment already made by a previous policy.
    assert_eq!(t.pick().answer, Some(false));
    t.apply(Action::Select(cost));
    t.step();
    assert!(t.game.run.as_ref().unwrap().break_lock(target).is_some());
}

#[test]
fn hafrun_pays_to_lock_the_breaker_needed_on_this_or_an_inner_layer() {
    for level in 0..=2 {
        for inner in [false, true] {
            for first in [false, true] {
                let mut t = Office::new();
                t.level = level;
                let cost = t.add("hedge_fund");
                let prize = t.add("offworld_office");
                if inner {
                    // Both tools pass Hafrún for 1 credit. Only Cleaver passes Palisade.
                    t.live("palisade", "rd");
                    t.rig("buzzsaw");
                }
                t.put("hafrun", "rd");
                let resource = t.rig("dr_nuka_vrolyck");
                t.game.piece_mut(resource).unwrap().power = 2;
                t.rig("carmen");
                let target = t.rig("cleaver");
                if first {
                    t.game.rig.reverse();
                }
                attack(&mut t, "rd");
                check_hafrun_lock(&mut t, target, true);
                assert!(
                    !t.in_hq(cost) && t.in_hq(prize),
                    "level={level}, inner={inner}"
                );
            }
        }
    }
}

fn check_hafrun_lock(t: &mut Office, target: Uid, pay: bool) {
    rez_on_approach(t);
    let payment = t.step();
    if pay {
        assert_eq!(payment.kind, "select");
        t.step();
        assert!(t.game.run.as_ref().unwrap().break_lock(target).is_some());
    } else {
        assert_eq!(payment.answer, Some(false));
    }
}

#[test]
fn hafrun_locks_a_directive_only_with_enough_clicks_to_use_it() {
    use trace7_rules::Side::Runner;
    for remaining in [1, 2] {
        let mut t = Office::new();
        t.add("hedge_fund");
        t.put("hafrun", "rd");
        t.rig("carmen");
        let directive = t.rig("always_be_running");
        t.game.side = Runner;
        t.game.active = Runner;
        t.game.runner.clicks = remaining + 1;
        t.apply(Action::Run("rd".into()));
        check_hafrun_lock(&mut t, directive, remaining == 2);
    }
}

#[test]
fn hafrun_prices_only_the_ice_beyond_an_inside_job_bypass() {
    use trace7_rules::Side::Runner;
    for inner in [false, true] {
        let mut t = Office::new();
        t.add("hedge_fund");
        if inner {
            t.live("palisade", "rd");
        }
        t.put("hafrun", "rd");
        t.rig("carmen");
        let target = t.rig("cleaver");
        let event = t.add("inside_job");
        t.game.side = Runner;
        t.game.active = Runner;
        let handle = t.handle(event);
        t.choose(|a| a.kind == "play" && a.card == handle);
        t.choose(|a| a.mode.as_deref() == Some("rd"));
        reach_rez(&mut t);
        assert_eq!(t.pick().kind == "rez", inner);
        // Even if an older policy already paid for the rez, the
        // discard is a separate decision on the resulting board.
        check_hafrun_lock(&mut t, target, inner);
    }
}

#[test]
fn muting_a_central_access_resource_is_worth_the_gift_only_while_loaded() {
    for power in [0, 2] {
        let mut t = Office::standard();
        t.game.corp.credits = 10;
        t.put("klevetnik", "rd");
        let resource = t.rig("the_twinning");
        t.game.piece_mut(resource).unwrap().power = power;
        attack(&mut t, "rd");
        rez_on_approach(&mut t);
        let chosen = t.pick();
        if power > 0 {
            assert_eq!(chosen.card, t.handle(resource), "{chosen:?}");
        } else {
            assert!(crate::choices::closes_selection(&chosen), "{chosen:?}");
        }
    }
}

fn offer_return_on_run_click(t: &mut Office, site: &str, names: &[&str]) {
    t.identity("seidr_laboratories_destiny_defined");
    t.live("enigma", site);
    for name in names {
        let mut card = t.copy(name);
        card.faceup = true;
        t.game.corp.discard.push(card);
    }
    attack(t, site);
    for _ in 0..20 {
        if t.game.side == Corp && t.observe().offers.iter().any(|a| a.kind == "select") {
            return;
        }
        t.pass();
    }
    panic!("expected a return from Archives");
}

#[test]
fn recover_a_prize_from_archives_but_keep_it_off_an_attacked_rd() {
    for (site, want) in [("archives", "offworld_office"), ("rd", "hedge_fund")] {
        let mut t = Office::standard();
        offer_return_on_run_click(&mut t, site, &["offworld_office", "hedge_fund"]);
        let chosen = t.step();
        assert_eq!(
            chosen.id,
            Some(trace7_rules::id(want).unwrap()),
            "{chosen:?}"
        );
        assert_eq!(t.game.corp.deck[0].id.name(), want);
    }
}

#[test]
fn a_free_return_to_rd_costs_the_next_draw() {
    for (site, bank, deck, choices, want) in [
        (
            "hq",
            30,
            8,
            &["ipo", "ultraviolet_clearance"][..],
            Some("ultraviolet_clearance"),
        ),
        ("hq", 30, 8, &["hedge_fund"], None),
        ("hq", 6, 8, &["ipo"], Some("ipo")),
        ("hq", 30, 1, &["ipo"], Some("ipo")),
        ("rd", 30, 8, &["ipo"], Some("ipo")),
        (
            "rd",
            30,
            8,
            &["hedge_fund", "green_level_clearance"],
            Some("green_level_clearance"),
        ),
    ] {
        let mut t = Office::standard();
        t.game.corp.credits = bank;
        t.game.corp.deck.truncate(deck);
        let next = t.game.corp.deck[0].uid;
        offer_return_on_run_click(&mut t, site, choices);
        let chosen = t.step();
        let pile = &t.game.corp.deck;
        if let Some(name) = want {
            assert_eq!(
                chosen.id,
                Some(trace7_rules::id(name).unwrap()),
                "{site} {bank} {choices:?}"
            );
            assert_eq!(pile[0].id.name(), name);
            assert_eq!(pile[1].uid, next);
        } else {
            assert_eq!(chosen.answer, Some(false));
            assert_eq!(pile[0].uid, next);
        }
    }
}

#[test]
fn keep_recovering_income_when_an_agenda_is_ready_to_develop() {
    for installed in [false, true] {
        let mut t = Office::standard();
        if installed {
            t.put("offworld_office", "new");
        } else {
            t.add("offworld_office");
        }
        offer_return_on_run_click(&mut t, "hq", &["hedge_fund"]);
        assert_eq!(t.step().id, Some(trace7_rules::id("hedge_fund").unwrap()));
    }
}

#[test]
fn a_second_encounter_can_finish_the_grip_without_rezzing_again() {
    let mut t = Office::standard();
    let mut scored = t.copy("sisyphus_protocol");
    scored.faceup = true;
    scored.agenda = 2;
    t.game.corp.scored.push(scored);
    t.game.corp.credits = 1;
    t.game.runner.hand.clear();
    t.add("sure_gamble");
    t.live("anemone", "rd");
    attack(&mut t, "rd");
    for _ in 0..36 {
        if t.game.side == Corp
            && t.observe()
                .offers
                .iter()
                .any(|a| a.mode.as_deref() == Some("pay"))
        {
            assert!(t.game.runner.hand.is_empty());
            assert_eq!(t.step().mode.as_deref(), Some("pay"));
            return;
        }
        let menu = t.game.actions();
        t.apply(
            menu.iter()
                .find(|a| matches!(a, Action::Continue))
                .unwrap_or(&menu[0])
                .clone(),
        );
    }
    panic!("missing repeated encounter");
}

#[test]
fn a_scored_optional_tag_punishes_the_first_breaker_install() {
    use trace7_rules::Side::Runner;
    let mut t = Office::standard();
    let mut source = t.copy("better_citizen_program");
    source.faceup = true;
    source.agenda = 2;
    t.game.corp.scored.push(source);
    t.game.side = Runner;
    t.game.active = Runner;
    t.game.runner.clicks = 4;
    t.game.runner.credits = 8;
    t.add("corroder");
    t.choose(|a| a.id == trace7_rules::id("corroder").ok());
    question(&mut t);
    assert_eq!(t.step().answer, Some(true));
    assert_eq!(t.game.runner.tags, 1);
}
