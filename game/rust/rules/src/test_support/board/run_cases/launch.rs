//! Main engine rulings where an earlier payment, replacement or encounter
//! constrains what a later decision can do.
use super::super::ice_rows::{encounter, fire};
use super::*;
use crate::corp_extra::orders::Choice::Predict;

fn corporation() -> Game {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g
}

// engine:321
#[test]
fn placing_counters_on_either_side_does_not_count_as_advancing() {
    ruling!(seamless_launch);
    for (name, site) in [("cleaver", ""), ("nico_campaign", "new")] {
        let mut g = corporation();
        g.corp.identity.id = id("weyland_consortium_built_to_last").unwrap();
        let target = put(&mut g, name, site);
        g.serial += 1;
        let operation = add(&mut g, "seamless_launch");
        click_window(&mut g);
        let before = g.corp.credits;
        let price = piece(&g, operation).id.card().cost.unwrap();
        select(
            &mut g,
            |a| matches!(a,Action::Play{uid,..} if *uid==operation),
        );
        let mut g = restore(&g);
        if g.actions().contains(&Action::Select(target)) {
            g.apply(Action::Select(target)).unwrap();
        }
        assert_eq!(piece(&g, target).advancement, 2);
        assert_eq!(g.corp.credits, before - price);
    }
}

// engine:334
#[test]
fn inward_replacement_keeps_the_empty_movement_position_then_approaches_the_new_ice() {
    ruling!(bran_1_0);
    let mut g = table();
    let outer = rez(&mut g, "bran_1_0", "rd");
    let incoming = add(&mut g, "diviner");
    click_window(&mut g);
    g.apply(Action::Run("rd".into())).unwrap();
    drive(
        &mut g,
        |g| at(g, Window::Movement),
        |_, menu| {
            menu.iter().find(|a| matches!(a,Action::Encounter(Choice::InstallIce(uid))|Action::Select(uid) if *uid==incoming || *uid==outer)).cloned()
        },
    );
    let mut g = restore(&g);
    let r = g.run.as_ref().unwrap();
    assert_eq!(r.ice, Some(outer));
    assert_eq!(r.position, 2);
    assert!(g.corp.discard.iter().any(|p| p.uid == outer));
    assert_eq!(g.server("rd").unwrap().ice[0].uid, incoming);
    assert!(!piece(&g, incoming).rezzed);
    g.apply(Action::Continue).unwrap();
    until(&mut g, Window::ApproachIce);
    assert_eq!(g.run.as_ref().unwrap().ice, Some(incoming));
    until(&mut g, Window::Movement);
    let r = g.run.as_ref().unwrap();
    assert_eq!(r.ice, Some(incoming));
    assert_eq!(r.position, 1);
    drive(
        &mut g,
        |g| g.actions().contains(&Action::Encounter(Choice::JackOut)),
        |_, _| None,
    );
    g.apply(Action::Encounter(Choice::JackOut)).unwrap();
    assert!(!piece(&g, incoming).rezzed);
}

// engine:358
#[test]
fn trashing_a_campaign_on_access_does_not_pay_its_final_draw() {
    ruling!(nico_campaign);
    let mut g = table();
    let campaign = rez(&mut g, "nico_campaign", "new");
    click_window(&mut g);
    let before = g.corp.hand.len();
    g.apply(Action::Run("remote1".into())).unwrap();
    drive(
        &mut g,
        |g| {
            g.actions()
                .iter()
                .any(|a| matches!(a, Action::Encounter(Choice::Trash(_))))
        },
        |_, _| None,
    );
    let mut g = restore(&g);
    select(&mut g, |a| matches!(a, Action::Encounter(Choice::Trash(_))));
    finish(&mut g, |_, _| None);
    assert_eq!(g.corp.hand.len(), before);
    assert!(g.corp.discard.iter().any(|p| p.uid == campaign));
}

// engine:367
#[test]
fn an_effect_that_loses_a_click_can_still_be_played_on_the_last_click() {
    ruling!(creative_commission);
    for name in ["creative_commission", "vrcation"] {
        let mut g = table();
        let event = add(&mut g, name);
        g.runner.clicks = 1;
        select(&mut g, |a| matches!(a,Action::Play{uid,..} if *uid==event));
        assert_eq!(g.runner.clicks, 0);
        assert!(g.runner.discard.iter().any(|p| p.uid == event));
    }
}

// engine:377
#[test]
fn initiating_rd_can_charge_hardware_with_two_power_counters() {
    ruling!(captain_padma_isbister_intrepid_explorer);
    let mut g = table();
    g.runner.identity.id = id("captain_padma_isbister_intrepid_explorer").unwrap();
    let hardware = put(&mut g, "t400_memory_diamond", "");
    g.piece_mut(hardware).unwrap().power = 2;
    click_window(&mut g);
    g.apply(Action::Run("rd".into())).unwrap();
    let mut g = restore(&g);
    drive(
        &mut g,
        |g| piece(g, hardware).power == 3,
        |g, menu| {
            menu.iter()
                .find(|a| view::action(g, a)["id"] == "t400_memory_diamond")
                .cloned()
        },
    );
    assert_eq!(piece(&g, hardware).power, 3);
}

#[test]
fn padma_finishes_the_conduit_charge_before_the_corp_orders_its_run_income() {
    use crate::runner::Choice::{Pass, Pick};

    let mut g = table();
    g.runner.identity.id = id("captain_padma_isbister_intrepid_explorer").unwrap();
    let hyperbaric = put(&mut g, "hyperbaric", "");
    g.piece_mut(hyperbaric).unwrap().power = 2;
    let conduit = put(&mut g, "conduit", "");
    let first = rez(&mut g, "tiered_subscription", "new");
    let second = rez(&mut g, "tiered_subscription", "new");
    let outer = rez(&mut g, "ice_wall", "rd");
    click_window(&mut g);
    let bank = g.corp.credits;
    let clicks = g.runner.clicks;
    let activate = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Ability { uid, .. } if *uid == conduit))
        .unwrap();
    let menu = g.apply_and_offer(activate).unwrap();
    assert_eq!(g.side, Runner);
    assert_eq!(
        menu,
        [Action::Runner(Pick(hyperbaric)), Action::Runner(Pass)]
    );
    assert_eq!(board(&g, Runner)["actions"][0]["card"], g.uid(hyperbaric));
    assert!(g.trigger_order().is_empty());
    assert_eq!(g.corp.credits, bank);

    for (answer, power) in [(Pick(hyperbaric), 3), (Pass, 2)] {
        let mut g = restore(&g);
        let order = g.apply_and_offer(Action::Runner(answer)).unwrap();
        assert_eq!(piece(&g, hyperbaric).power, power);
        assert_eq!(g.side, Corp);
        assert_eq!(order, [Action::Select(first), Action::Select(second)]);
        assert_eq!(g.corp.credits, bank);
        let mut g = restore(&g);
        g.begin_recording();
        let priority = g.apply_and_offer(Action::Select(second)).unwrap();
        let payouts: Vec<_> = g
            .activity()
            .events
            .iter()
            .filter(|e| matches!(e.fact, crate::Occurrence::Credits(t) if t.delta > 0))
            .map(|e| e.origin.cause.source().unwrap().uid)
            .collect();
        assert_eq!(payouts, [second, first]);
        assert_eq!(g.corp.credits, bank + 2);
        assert_eq!(g.runner.clicks, clicks - 1);
        assert_eq!(g.side, Runner);
        assert!(at(&g, Window::Initiation));
        assert!(priority.contains(&Action::Continue));
        assert_eq!(g.run.as_ref().unwrap().source, Some(conduit));
        until(&mut g, Window::ApproachIce);
        assert_eq!(g.run.as_ref().unwrap().ice, Some(outer));
        assert_eq!(piece(&g, hyperbaric).power, power);
        assert_eq!(g.corp.credits, bank + 2);
    }
}

// engine:387
#[test]
fn a_correct_prediction_pays_only_after_the_public_reveal() {
    ruling!(balanced_coverage.correct);
    for reveal in [false, true] {
        let mut g = corporation();
        rez(&mut g, "balanced_coverage", "new");
        click_window(&mut g);
        let before = g.corp.credits;
        g.begin_recording();
        g.corp_start_triggers().unwrap();
        g.settle().unwrap();
        assert!(
            g.actions()
                .contains(&Action::CorpChoice(Predict(crate::Kind::Resource)))
        );
        g.apply(Action::CorpChoice(Predict(crate::Kind::Operation)))
            .unwrap();
        let mut g = restore(&g);
        assert_eq!(g.corp.credits, before);
        assert_eq!(g.actions().len(), 2);
        g.apply(Action::Answer(reveal)).unwrap();
        assert_eq!(g.corp.credits, before + if reveal { 2 } else { 0 });
    }
}

// engine:401
#[test]
fn a_nested_encounter_restores_the_outer_penalty_and_broken_row() {
    let mut g = table();
    let inner = rez(&mut g, "tithe", "hq");
    let outer = rez(&mut g, "palisade", "rd");
    add(&mut g, "sure_gamble");
    add(&mut g, "diesel");
    encounter(&mut g, outer);
    let before = run::strength(&g, outer).unwrap();
    let r = g.run.as_mut().unwrap();
    r.strengthen(outer, -2);
    r.subs[0].broken = true;
    run::encounter_ice(&mut g, inner).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    assert_eq!(g.run.as_ref().unwrap().ice, Some(inner));
    drive(
        &mut g,
        |g| g.run.as_ref().is_some_and(|r| r.ice == Some(outer)),
        |_, _| None,
    );
    let r = g.run.as_ref().unwrap();
    assert_eq!(r.run_effects().ice_strength, [(outer, -2)]);
    assert_eq!(run::strength(&g, outer), Some(before - 2));
    assert_eq!(g.runner.hand.len(), 1);
    assert!(r.subs[0].broken);
}

// engine:419
#[test]
fn the_active_identity_face_sets_both_the_public_toll_and_the_remote_limit() {
    let mut g = corporation();
    g.corp.identity.id = id("earth_station_sea_headquarters").unwrap();
    put(&mut g, "offworld_office", "new");
    let card = add(&mut g, "urtica_cipher");
    click_window(&mut g);
    let sites: Vec<_> = g
        .actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Install { uid, server, .. } if uid == card => server,
            _ => None,
        })
        .collect();
    assert_eq!(sites, ["remote1"]);
    let toll = |g: &Game, site: &str| run::fees::quote(g, g.server(site).unwrap()).credits;
    assert_eq!(toll(&g, "hq"), 1);
    g.corp.identity.face = 1;
    let g = restore(&g);
    assert_eq!(toll(&g, "hq"), 0);
    assert_eq!(toll(&g, "remote1"), 6);
    assert_eq!(board(&g, Runner)["corp"]["identity"]["face"], 1);
}

#[test]
fn a_directive_cannot_force_the_additional_grip_cost_of_trashing_an_upgrade() {
    let mut g = table();
    let target = rez(&mut g, "daniela_jorge_inacio", "hq");
    put(&mut g, "neutralize_all_threats", "");
    click_window(&mut g);
    add(&mut g, "sure_gamble");
    add(&mut g, "diesel");
    g.apply(Action::Run("hq".into())).unwrap();
    drive(
        &mut g,
        |g| {
            g.actions()
                .iter()
                .any(|a| matches!(a, Action::Encounter(Choice::Trash(_))))
        },
        |_, menu| {
            menu.iter()
                .find(|a| matches!(a,Action::Encounter(Choice::Root(uid)) if *uid==target))
                .cloned()
        },
    );
    let price = piece(&g, target).id.card().trash.unwrap();
    let before = g.runner.credits;
    assert!(g.actions().contains(&Action::Encounter(Choice::Leave)));
    let mut declined = restore(&g);
    declined.apply(Action::Encounter(Choice::Leave)).unwrap();
    assert_eq!(
        (declined.runner.credits, declined.runner.hand.len()),
        (before, 2)
    );
    assert!(
        declined
            .server("hq")
            .unwrap()
            .root
            .iter()
            .any(|p| p.uid == target)
    );
    let mut paid = restore(&g);
    paid.apply(Action::Encounter(Choice::Trash(price))).unwrap();
    assert_eq!(
        (paid.runner.credits, paid.runner.hand.len()),
        (before - price, 0)
    );
    assert!(paid.corp.discard.iter().any(|p| p.uid == target));
}

// engine:430
#[test]
fn a_grip_payment_and_the_installation_trash_surcharge_must_fit_together() {
    let mut g = table();
    let target = rez(&mut g, "daniela_jorge_inacio", "hq");
    put(&mut g, "carnivore", "");
    click_window(&mut g);
    for _ in 0..3 {
        add(&mut g, "sure_gamble");
    }
    g.apply(Action::Run("hq".into())).unwrap();
    drive(
        &mut g,
        |g| g.actions().contains(&Action::Encounter(Choice::Leave)),
        |_, menu| {
            menu.iter()
                .find(|a| matches!(a,Action::Encounter(Choice::Root(uid)) if *uid==target))
                .cloned()
        },
    );
    let mut g = restore(&g);
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a, Action::Encounter(Choice::TrashWithGrip { .. })))
    );
    g.apply(Action::Encounter(Choice::Leave)).unwrap();
    finish(&mut g, |_, _| None);
    drive(&mut g, |g| g.phase == Phase::Action, |_, _| None);
    let outside = put(&mut g, "ansel_1_0", "hq");
    fire(&mut g, outside, 2);
    assert!(g.run.is_none());
}
