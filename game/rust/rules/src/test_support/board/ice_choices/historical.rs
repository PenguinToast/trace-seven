//! Live runs and isolated subroutines from tests/engine/historicalIce.test.ts.
//! Preserve copy identity through the same decisions as the reference rules.
use super::super::ice_rows::{approach, drive, piece, restore};
use super::*;
use crate::run::strength;
use crate::{Phase, runner, view};
use trace7_cards::Event;

fn grip(g: &mut Game, n: usize) {
    for _ in 0..n {
        add(g, "sure_gamble");
    }
}

fn enter(g: &mut Game, window: Window) {
    drive(
        g,
        |g| g.phase == Phase::Run && g.run.as_ref().is_some_and(|r| r.phase == window),
        |_, _| None,
    );
}

fn score(g: &mut Game, print: &str) -> Uid {
    let uid = add(g, print);
    let card = g.take(uid).unwrap();
    g.add_to_score_area(card, Corp, false).unwrap();
    uid
}

#[track_caller]
fn choose(g: &mut Game, yes: impl Fn(&Action) -> bool) {
    let menu = g.actions();
    let selected = menu
        .iter()
        .find(|a| yes(a))
        .unwrap_or_else(|| panic!("missing action in {menu:?}"));
    g.apply(selected.clone()).unwrap();
}

fn ability(g: &mut Game, card: Uid) {
    choose(g, |a| matches!(a,Action::Ability{uid,..} if *uid==card))
}

fn full(g: &Game, source: Uid) -> Option<Action> {
    g.actions()
        .into_iter()
        .find(|a| matches!(a,Action::Encounter(Choice::FullBreak{uid,..}) if *uid==source))
}

fn pick_one(g: &mut Game, uid: Uid) {
    choose(g, |a| candidate(a) == Some(uid))
}

fn projection(g: &Game, seat: crate::Side) -> serde_json::Value {
    view::view(g, seat, &g.actions())
}

fn ice_row(g: &Game, site: &str) -> Vec<Uid> {
    ids(&g.server(site).unwrap().ice)
}

// historicalIce:13
#[test]
fn gordian_keeps_paid_strength_for_this_run_only() {
    let mut g = table();
    let blade = put(&mut g, "gordian_blade", "");
    let inner = rez(&mut g, "enigma", "rd");
    rez(&mut g, "enigma", "rd");
    approach(&mut g, "rd");
    enter(&mut g, Window::EncounterIce);
    for _ in 0..2 {
        choose(
            &mut g,
            |a| matches!(a,Action::Encounter(Choice::Pump{uid,amount:1,..}) if *uid==blade),
        );
    }
    g.apply(full(&g, blade).unwrap()).unwrap();
    enter(&mut g, Window::Movement);
    let mut g = restore(&g);
    enter(&mut g, Window::EncounterIce);
    assert_eq!(g.run.as_ref().unwrap().ice, Some(inner));
    assert_eq!(strength(&g, blade), Some(4));
    drive(&mut g, |g| g.run.is_none(), |_, _| None);
    approach(&mut g, "rd");
    assert_eq!(strength(&g, blade), Some(2));
}

// historicalIce:25
#[test]
fn chum_survives_its_own_trash_and_expires_after_one_encounter() {
    let mut g = table();
    grip(&mut g, 5);
    let third = rez(&mut g, "hourglass", "rd");
    let middle = rez(&mut g, "hourglass", "rd");
    let chum = rez(&mut g, "chum", "rd");
    let base = strength(&g, middle).unwrap();
    approach(&mut g, "rd");
    enter(&mut g, Window::Movement);
    g.trash_by(Corp, chum).unwrap();
    g.settle().unwrap();
    enter(&mut g, Window::EncounterIce);
    assert_eq!(strength(&g, middle), Some(base + 2));
    enter(&mut g, Window::Movement);
    assert_eq!(g.runner.hand.len(), 2);
    assert_eq!(strength(&g, middle), Some(base));
    enter(&mut g, Window::EncounterIce);
    assert_eq!(g.run.as_ref().unwrap().ice, Some(third));
    enter(&mut g, Window::Movement);
    assert_eq!(g.runner.hand.len(), 2);
}

// historicalIce:40
#[test]
fn archer_only_requires_a_forfeit_for_its_paid_rez() {
    let mut g = table();
    let ice = put(&mut g, "archer", "rd");
    assert_eq!(g.discounted_rez_cost(piece(&g, ice), 0), None);
    score(&mut g, "offworld_office");
    let price = g.discounted_rez_cost(piece(&g, ice), 0).unwrap();
    g.begin_rez(ice, price).unwrap();
    play(&mut g, |_, _| None);
    assert!(piece(&g, ice).rezzed);
    assert!(g.corp.scored.is_empty());
    let free = rez(&mut g, "archer", "rd");
    assert!(piece(&g, free).rezzed);
}

// historicalIce:51
#[test]
fn alpha_and_wyrm_recheck_the_live_row_and_strength() {
    let mut g = table();
    let inner = rez(&mut g, "ice_wall", "rd");
    let outer = rez(&mut g, "ice_wall", "rd");
    let alpha = put(&mut g, "alpha", "");
    let wyrm = put(&mut g, "wyrm", "");
    encounter(&mut g, outer);
    assert!(g.breaker_restriction(piece(&g, alpha)).is_none());
    g.run.as_mut().unwrap().ice = Some(inner);
    assert!(g.breaker_restriction(piece(&g, alpha)).is_some());
    g.trash_by(Corp, outer).unwrap();
    assert!(g.breaker_restriction(piece(&g, alpha)).is_none());
    ability(&mut g, wyrm);
    assert_eq!(strength(&g, inner), Some(0));
    assert!(full(&g, wyrm).is_some());
    g.place_advancement(inner, 1).unwrap();
    assert!(full(&g, wyrm).is_none());
}

fn trace(print: &str) -> Game {
    let mut g = table();
    rez(&mut g, print, "rd");
    approach(&mut g, "rd");
    drive(
        &mut g,
        |g| g.actions().contains(&Action::Bid(0)),
        |_, _| None,
    );
    assert_eq!(g.side, Corp);
    assert!(projection(&g, Corp)["traceBid"].is_object());
    restore(&g)
}

// historicalIce:67
#[test]
fn hunters_bid_survives_reordered_choices_and_a_saved_tie() {
    let mut g = trace("hunter");
    let zero = Action::Bid(0);
    let terms = serde_json::to_vec(&g.offer_terms(&zero)).unwrap();
    let mut menu = g.actions();
    menu.reverse();
    let chosen = menu
        .into_iter()
        .find(|a| serde_json::to_vec(&g.offer_terms(a)).unwrap() == terms && a == &zero)
        .unwrap();
    g.apply(chosen).unwrap();
    assert_eq!(projection(&g, Runner)["traceBid"]["corp"], 0);
    let mut g = restore(&g);
    g.apply(Action::Bid(3)).unwrap();
    assert_eq!(g.runner.tags, 0);
}

// historicalIce:86
#[test]
fn femme_pays_for_senseis_granted_row_before_tollbooth_can_charge() {
    let mut g = table();
    let ice = rez(&mut g, "tollbooth", "rd");
    put(&mut g, "femme_fatale", "");
    rez(&mut g, "sensei", "rd");
    let before = g.runner.credits;
    approach(&mut g, "rd");
    enter(&mut g, Window::Bypass);
    assert_eq!(g.run.as_ref().unwrap().ice, Some(ice));
    g.apply(Action::Answer(true)).unwrap();
    enter(&mut g, Window::Movement);
    assert_eq!(g.runner.credits, before - 2);
    assert!(!ended(&g));
}

// historicalIce:103
#[test]
fn data_hound_exposes_only_the_winning_margin_to_corp_and_reorders_it() {
    let mut g = trace("data_hound");
    let initial = ids(&g.runner.deck);
    g.apply(Action::Bid(2)).unwrap();
    g.apply(Action::Bid(1)).unwrap();
    let mut g = restore(&g);
    assert_eq!(projection(&g, Corp)["actions"].as_array().unwrap().len(), 3);
    assert!(
        projection(&g, Runner)["actions"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    g.apply(g.actions()[0].clone()).unwrap();
    let mut g = restore(&g);
    g.apply(g.actions()[1].clone()).unwrap();
    play(&mut g, |_, _| None);
    assert!(has(&g.runner.discard, initial[0]));
    let mut expected = initial[1..].to_vec();
    expected.swap(0, 1);
    assert_eq!(ids(&g.runner.deck), expected);
}

// historicalIce:124
#[test]
fn tmi_loses_a_tie_and_chimera_gets_only_the_most_recent_subtype() {
    let mut g = table();
    let tmi = put(&mut g, "tmi", "rd");
    g.rez(tmi, 0).unwrap();
    play(&mut g, |g, a| bids(g, a, 0, 2));
    assert!(!piece(&g, tmi).rezzed);
    let ice = put(&mut g, "chimera", "rd");
    for (mask, kind) in [(2, "sentry"), (1, "barrier")] {
        g.rez(ice, 0).unwrap();
        play(&mut g, |_, _| {
            Some(Action::CorpChoice(Order::GainTypes(mask)))
        });
        assert!(g.ice_has_type(piece(&g, ice), kind));
        if mask == 2 {
            g.trigger(ice, Event::TurnEnded).unwrap();
            play(&mut g, |_, _| None);
            assert!(!piece(&g, ice).rezzed);
        }
    }
    assert!(!g.ice_has_type(piece(&g, ice), "sentry"));
}

// historicalIce:138
#[test]
fn initial_power_purchases_match_and_darwin_requires_fresh_payment() {
    let mut g = table();
    let atman = add(&mut g, "atman");
    runner::install_free(&mut g, atman).unwrap();
    play(&mut g, |_, _| {
        Some(Action::Runner(runner::Choice::Amount(2)))
    });
    let draco = put(&mut g, "draco", "rd");
    g.rez(draco, 0).unwrap();
    play(&mut g, |_, _| Some(Action::CorpChoice(Order::Amount(2))));
    assert_eq!(strength(&g, atman), Some(2));
    assert_eq!(strength(&g, draco), strength(&g, atman));
    let darwin = put(&mut g, "darwin", "");
    let before = g.runner.credits;
    for accept in [true, false] {
        g.serial += 1;
        g.trigger(darwin, Event::TurnStarted).unwrap();
        play(&mut g, |_, _| Some(Action::Answer(accept)));
        assert_eq!(piece(&g, darwin).virus, 1);
        assert_eq!(g.runner.credits, before - 1);
    }
}

mod defenders;
mod encounters;
mod grants;
mod interfaces;
mod late;
mod nested;
mod order;
mod priority;
mod programs;
mod pursuit;
mod reboot;
mod routes;
mod rulings;
