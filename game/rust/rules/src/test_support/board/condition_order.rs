//! tests/engine/conditionOrder.test.ts. Earlier reactions can supply a
//! missing target or the credits to pay a later instruction.
use super::{
    Board,
    agenda::hold_agendas,
    identity::{discard, exact, identity, through, top, turn},
    roots::{
        answer, archived, begin, edit, finish, has, install, installed, live, piece, question,
        select, site, start, table,
    },
};
use crate::observation::PickPurpose;
use crate::{
    Action, Phase,
    Side::{Corp, Runner},
    TriggerPlan, Uid,
    runner::{self, Choice},
    view::view,
};
use serde_json::json;

#[test]
fn borehole_can_supply_luanas_bad_publicity_in_the_same_window() {
    for initial in [0, 1] {
        let mut b = table();
        let luana = live(&mut b, "luana_campos", "new");
        let drill = live(&mut b, "superdeep_borehole", "new");
        b.game.bad_pub = initial;
        let credits = b.game.corp.credits;
        let top = b.game.corp.deck[0].uid;
        begin(&mut b);
        if initial > 0 {
            through(&mut b, |b| !b.game.trigger_order().is_empty());
            assert_eq!(b.game.trigger_order(), [luana, drill]);
            exact(&mut b, Action::Select(luana));
        }
        question(&mut b, luana);
        assert!(b.game.trigger_order().is_empty());
        assert_eq!(piece(&b, drill).publicity, 5 + i16::from(initial));
        answer(&mut b, luana, true);
        finish(&mut b);
        assert_eq!(b.game.bad_pub, initial);
        assert_eq!(piece(&b, luana).publicity, 1);
        assert_eq!(b.game.corp.credits, credits + 3);
        assert!(has(&b.game.corp.hand, top));
        assert_eq!(b.game.corp.hand.len(), 7);
    }
}

fn rig() -> Board {
    let mut b = table();
    b.game.turn = 1;
    b.game.serial = 2;
    b.game.side = Runner;
    b.game.active = Runner;
    b.game.phase = Phase::Action;
    for (side, print) in [(Corp, "hedge_fund"), (Runner, "sure_gamble")] {
        let p = b.game.player_mut(side);
        p.clicks = 4;
        p.credits = 30;
        p.hand.clear();
        p.deck.clear();
        for _ in 0..8 {
            top(&mut b, print);
        }
    }
    b
}

fn alarm(b: &mut Board, clock: Uid, credits: i16) {
    assert!(
        matches!(b.game.runner_pending, Some(runner::Pending::OptionalRun { source, .. }) if source == clock)
    );
    assert_eq!(b.game.runner.credits, credits);
    exact(b, Action::Runner(Choice::Confirm(false)));
    finish(b);
    assert_eq!(b.game.runner.credits, credits);
    assert!(b.game.run.is_none());
}

#[test]
fn alarm_clock_waits_for_rezeki_and_still_requires_consent() {
    let mut b = rig();
    identity(&mut b, "earth_station_sea_headquarters");
    let clock = install(&mut b, "alarm_clock", "");
    install(&mut b, "rezeki", "");
    b.game.runner.credits = 0;
    runner::start(&mut b.game).unwrap();
    b.game.resolve_forced().unwrap();
    alarm(&mut b, clock, 1);
}

#[test]
fn optional_run_uses_the_hq_click_toll_without_an_activation_click() {
    let mut b = rig();
    let clock = install(&mut b, "alarm_clock", "");
    let tax = live(&mut b, "cold_site_server", "hq");
    edit(&mut b, tax).power = 3;
    b.game.runner.credits = 3;
    for clicks in [2, 3] {
        let mut b = b.reopen();
        b.game.runner.clicks = clicks;
        runner::start(&mut b.game).unwrap();
        b.game.resolve_forced().unwrap();
        if clicks == 2 {
            assert!(b.game.runner_pending.is_none());
            finish(&mut b);
        } else {
            alarm(&mut b, clock, 3);
        }
        assert_eq!(b.game.runner.clicks, clicks);
    }
}

fn grid(b: &mut Board) -> (Uid, Uid) {
    let charlotte = live(b, "charlotte_cacador", "new");
    let remote = site(b, charlotte);
    (charlotte, live(b, "la_costa_grid", &remote))
}

#[test]
fn the_first_advancement_enables_charlotte_before_the_mandatory_draw() {
    let mut b = table();
    let (charlotte, grid) = grid(&mut b);
    let credits = b.game.corp.credits;
    let top = b.game.corp.deck[0].uid;
    begin(&mut b);
    select(&mut b, grid, charlotte);
    question(&mut b, charlotte);
    assert_eq!(piece(&b, charlotte).advancement, 1);
    answer(&mut b, charlotte, true);
    finish(&mut b);
    assert_eq!(piece(&b, charlotte).advancement, 0);
    assert_eq!(b.game.corp.credits, credits + 4);
    assert!(has(&b.game.corp.hand, top));
    assert_eq!(b.game.corp.hand.len(), 7);
}

fn smart_menu(b: &Board) -> Vec<Action> {
    let policy = b.game.automation();
    b.game
        .actions()
        .into_iter()
        .filter(|a| policy.useful_offer(a))
        .collect()
}

#[test]
fn a_runner_order_can_defer_only_unavailable_instructions_and_keeps_run_consent() {
    let mut b = rig();
    let maemi = install(&mut b, "mystic_maemi", "");
    let clock = install(&mut b, "alarm_clock", "");
    let art = install(&mut b, "urban_art_vernissage", "");
    let hosted = piece(&b, maemi).credits;
    let credits = b.game.runner.credits;
    runner::start(&mut b.game).unwrap();
    b.game.resolve_forced().unwrap();

    let order = |uid| Action::Runner(Choice::Order(uid));
    let legal = b.game.legal_actions();
    assert_eq!(legal.len(), 3);
    assert!(legal.contains(&order(art)));
    let plan = smart_menu(&b);
    assert_eq!(plan.len(), 2);
    assert!(plan.contains(&order(maemi)) && plan.contains(&order(clock)));
    let offered = view(&b.game, Runner, &plan);
    assert_eq!(
        offered["reaction"]["order"]["cards"],
        json!([b.game.uid(maemi), b.game.uid(clock)])
    );
    assert!(view(&b.game, Corp, &[])["reaction"]["order"].is_null());
    let mut resumed = b.reopen();
    resumed.game.manual_windows[Runner as usize] = true;
    assert_eq!(resumed.game.legal_actions(), legal);
    assert!(resumed.game.check_order(&legal, TriggerPlan::Order).is_ok());
    for invalid in [[maemi, art], [maemi, maemi], [art, clock]] {
        assert!(
            resumed
                .game
                .check_order(&invalid.map(order), TriggerPlan::Order)
                .is_err()
        );
    }
    b.game
        .apply_order(&[maemi, clock].map(order), TriggerPlan::Order)
        .unwrap();
    assert_eq!(piece(&b, maemi).credits, hosted + 1);
    let mut resumed = b.reopen();
    alarm(&mut resumed, clock, credits);
    assert_eq!(piece(&resumed, maemi).credits, hosted + 1);
}

#[test]
fn a_new_target_invalidates_the_queued_order_on_both_sides_of_a_restart() {
    let mut b = table();
    let (charlotte, grid) = grid(&mut b);
    let trap = live(&mut b, "clearinghouse", "new");
    edit(&mut b, trap).advancement = 2;
    let csr = live(&mut b, "csr_campaign", "new");
    begin(&mut b);
    through(&mut b, |b| !b.game.trigger_order().is_empty());
    let legal = b.game.legal_actions();
    assert_eq!(legal, [charlotte, grid, trap, csr].map(Action::Select));
    let planned = smart_menu(&b);
    assert_eq!(planned, [grid, trap, csr].map(Action::Select));
    let before = view(&b.game, Corp, &planned);
    assert_eq!(
        before["reaction"]["order"]["cards"],
        json!([b.game.uid(grid), b.game.uid(trap), b.game.uid(csr)])
    );
    let mut manual = b.reopen();
    manual.game.manual_windows[Corp as usize] = true;
    assert_eq!(manual.game.legal_actions(), legal);
    assert_eq!(manual.game.actions(), legal);
    assert!(
        manual
            .game
            .apply_order(&[grid, trap].map(Action::Select), TriggerPlan::Order)
            .is_err()
    );
    assert!(
        manual
            .game
            .apply_order(
                &[grid, trap, charlotte].map(Action::Select),
                TriggerPlan::Order
            )
            .is_err()
    );
    b.game.apply_order(&planned, TriggerPlan::Order).unwrap();
    let queued = view(&b.game, Corp, &b.game.actions())["reaction"]["queued"].clone();
    assert_eq!(
        queued
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["id"].clone())
            .collect::<Vec<_>>(),
        [json!("clearinghouse"), json!("csr_campaign")]
    );
    // Moving the advancement elsewhere keeps the same ready instructions.
    // Changing preferences after authorization cannot reinterpret that list.
    let mut other = b.reopen();
    other.game.manual_windows[Corp as usize] = true;
    select(&mut other, grid, grid);
    question(&mut other, trap);
    assert!(other.game.trigger_order().is_empty());
    assert_eq!(
        other.game.queued_order(Corp).unwrap().collect::<Vec<_>>(),
        [(csr, None)]
    );
    // Board::choose_index applies this answer on both the live and reopened game.
    select(&mut b, grid, charlotte);
    let next = smart_menu(&b);
    assert_eq!(next, [charlotte, trap, csr].map(Action::Select));
    let v = view(&b.game, Corp, &next);
    assert_eq!(v["reaction"]["ordering"], true);
    assert!(v["reaction"].get("queued").is_none());
    assert_eq!(view(&b.game, Runner, &next)["actions"], json!([]));
}

fn dividend(b: &mut Board, print: &str) -> Uid {
    hold_agendas(b, print, 1, 1);
    b.game.corp.scored.last().unwrap().uid
}

#[test]
fn sericulture_targets_ice_then_roots_then_the_rig_even_when_only_the_rig_remains() {
    for corp_installed in [false, true] {
        let mut b = table();
        let silk = dividend(&mut b, "sericulture_expansion");
        let mut targets = Vec::new();
        if corp_installed {
            let root = install(&mut b, "anoetic_void", "hq");
            let ice = install(&mut b, "palisade", "hq");
            targets.extend([Action::Select(ice), Action::Select(root)]);
        }
        let rig = install(&mut b, "gordian_blade", "");
        targets.push(Action::Select(rig));
        b.game.corp.hand.clear();
        start(&mut b);
        through(&mut b, |b| b.game.prompt.is_some());
        answer(&mut b, silk, true);
        assert_eq!(piece(&b, silk).agenda, 0);
        assert_eq!(b.game.actions(), targets);
        let offered = b.game.observe(Corp, &targets).unwrap();
        assert!(
            offered
                .offers
                .iter()
                .all(|o| o.pick_purpose == Some(PickPurpose::Advance))
        );
        exact(&mut b, Action::Select(rig));
        turn(&mut b, Runner);
        assert_eq!(piece(&b, rig).advancement, 2);
    }
}

#[test]
fn sericulture_waits_for_an_install_and_saves_the_counter_if_it_never_happens() {
    for use_counter in [false, true] {
        let mut b = table();
        let silk = dividend(&mut b, "sericulture_expansion");
        let project = dividend(&mut b, "project_ingatan");
        let ice = archived(&mut b, "palisade");
        b.game.corp.hand.clear();
        start(&mut b);
        through(&mut b, |b| b.game.prompt.is_some());
        assert!(b.game.trigger_order().is_empty());
        answer(&mut b, project, use_counter);
        if use_counter {
            if b.game.actions().contains(&Action::Select(ice)) {
                exact(&mut b, Action::Select(ice));
            }
            b.choose(|a| a["server"] == "hq");
            assert!(installed(&b, ice));
            answer(&mut b, silk, true);
            if b.game.actions().contains(&Action::Select(ice)) {
                exact(&mut b, Action::Select(ice));
            }
        }
        turn(&mut b, Runner);
        for uid in [silk, project] {
            assert_eq!(piece(&b, uid).agenda, i16::from(!use_counter));
        }
        assert_eq!(piece(&b, ice).advancement, if use_counter { 2 } else { 0 });
    }
}

#[test]
fn plutus_can_use_the_payout_for_a_previously_unaffordable_transaction() {
    let mut b = table();
    let plutus = live(&mut b, "plutus", "new");
    live(&mut b, "refuge_campaign", "new");
    let fund = discard(&mut b, "hedge_fund");
    b.game.corp.credits = 3;
    begin(&mut b);
    question(&mut b, plutus);
    assert_eq!(b.game.corp.credits, 5);
    select(&mut b, plutus, fund);
    finish(&mut b);
    assert_eq!(b.game.corp.credits, 9);
    assert!(has(&b.game.corp.removed, fund));
}

#[test]
fn an_empty_install_can_be_declined_automatically_but_still_spent_manually() {
    for manual in [false, true] {
        let mut b = table();
        b.game.manual_windows[Corp as usize] = manual;
        discard(&mut b, "hedge_fund");
        let project = dividend(&mut b, "project_ingatan");
        b.game.corp.hand.clear();
        start(&mut b);
        if manual {
            through(&mut b, |b| b.game.prompt.is_some());
            answer(&mut b, project, true);
        }
        turn(&mut b, Runner);
        assert_eq!(piece(&b, project).agenda, i16::from(!manual));
    }
}

#[test]
fn hearts_moves_only_from_a_source_with_a_different_legal_destination() {
    let mut b = table();
    let hearts = live(&mut b, "hearts_and_minds", "new");
    let agenda = install(&mut b, "offworld_office", "new");
    edit(&mut b, hearts).advancement = 1;
    edit(&mut b, agenda).advancement = 1;
    begin(&mut b);
    question(&mut b, hearts);
    assert!(!b.game.actions().contains(&Action::Select(agenda)));
    select(&mut b, hearts, hearts);
    assert_eq!(piece(&b, agenda).advancement, 2);
    assert!(b.game.actions().contains(&Action::Answer(false)));
    select(&mut b, hearts, agenda);
    finish(&mut b);
    assert_eq!(piece(&b, hearts).advancement, 0);
    assert_eq!(piece(&b, agenda).advancement, 3);
}

#[test]
fn valentina_only_offers_tag_removal_while_tagged_and_decline_stays_distinct() {
    for tags in [0, 1] {
        let mut b = rig();
        b.game.runner.points = 3;
        b.game.runner.tags = tags;
        let credits = b.game.runner.credits;
        install(&mut b, "valentina_ferreira_carvalho", "");
        let remove = Action::Runner(Choice::Mode(crate::runner::Mode::RemoveTags));
        let decline = Action::Runner(Choice::Mode(crate::runner::Mode::Decline));
        let menu = b.game.actions();
        assert_eq!(menu.contains(&remove), tags == 1);
        assert!(menu.contains(&decline));
        exact(&mut b, if tags == 1 { remove } else { decline });
        finish(&mut b);
        assert_eq!(b.game.runner.tags, 0);
        assert_eq!(
            b.game.runner.credits,
            credits + i16::try_from(tags).unwrap()
        );
    }
}
