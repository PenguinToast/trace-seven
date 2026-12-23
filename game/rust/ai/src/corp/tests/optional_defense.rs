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
