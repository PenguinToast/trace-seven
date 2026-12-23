//! Offer and refit scenarios from tests/heist/drafts.test.ts. Collection
//! banking is performed by the browser after the last raid.
use super::*;
use crate::{Attempt, SIGNATURES, opponent::Opponent};
use std::collections::BTreeSet;

// Keep the expected mastery of each runner independent of trial pool order.
const ROSTER: [(&str, &str); 12] = [
    ("criminal", "pan_weave"),
    ("sable", "masterwork_v37"),
    ("muslihat", "prognostic_q_loop"),
    ("mercury", "malandragem"),
    ("loup", "carnivore"),
    ("hoshiko", "the_twinning"),
    ("anarch", "stargate"),
    ("topan", "bling"),
    ("shaper", "endurance"),
    ("lat", "world_tree"),
    ("tao", "sipa"),
    ("arissana", "muse"),
];

fn start(attempt: u64, runner: Runner, signature: &str, security: u8) -> Attempt {
    // The first entrance of each reviewed, unseeded district.
    let entrance = match attempt {
        2 | 3 => Job::Vault,
        6 => Job::Exchange,
        10 => Job::Lab,
        _ => panic!("no fixture for attempt {attempt}"),
    };
    let signature = print(signature);
    let route = Route::deal(attempt, None, signature, None, entrance).unwrap();
    let loadout = Loadout {
        runner,
        signature,
        // planHeist omits kitCount for these local drafts. The pool can use
        // all eight regular kits and the twelve mastery kits.
        kit_count: (SIGNATURES.len() + ROSTER.len()) as u8,
        loot: Vec::new(),
        guests: Vec::new(),
        suppliers: Vec::new(),
        lender: None,
        lead: None,
        sideboard: None,
        gear: None,
    };
    Attempt::new(
        route,
        loadout,
        Opponent::choose("private", None, &[]),
        security,
    )
    .unwrap()
}

fn win(attempt: Attempt, card: PrintId) -> Attempt {
    let next = attempt.route.next().first().map(|site| site.job);
    attempt.advance(true, next, Some(card)).unwrap()
}

fn unchanged(mut attempt: Attempt, key: &str) {
    let before = serde_json::to_value(&attempt).unwrap();
    attempt.offer_trial(key);
    assert_eq!(serde_json::to_value(attempt).unwrap(), before);
}

#[test]
fn a_second_debrief_is_required_before_drafting() {
    unchanged(start(2, Runner::Criminal, "docklands_pass", 1), "no trial");
}

#[test]
fn trial_pools_expand_without_redealing_saved_or_passed_offers() {
    let mut expected = BTreeSet::new();
    for (number, additions) in [
        (
            3,
            &[
                "malandragem",
                "endurance",
                "stargate",
                "pan_weave",
                "carnivore",
                "prognostic_q_loop",
            ][..],
        ),
        (6, &["masterwork_v37", "the_twinning", "sipa"][..]),
        (10, &["muse", "bling", "world_tree"][..]),
    ] {
        expected.extend(additions.iter().copied().map(print));
        let base = start(number, Runner::Criminal, "docklands_pass", 1);
        let mapped = base.route.current().unwrap().loot;
        let mut offered = BTreeSet::new();
        for index in 0..160 {
            let key = format!("won/{index}");
            let mut won = base.clone();
            won.offer_trial(&key);
            let site = won.route.current().unwrap();
            assert_eq!(site.loot, mapped);
            let trial = site.trial.unwrap();
            assert!(expected.contains(&trial));
            offered.insert(trial);
            let mut restored: Attempt =
                serde_json::from_value(serde_json::to_value(&won).unwrap()).unwrap();
            restored.offer_trial("second draw");
            assert_eq!(restored.route.current().unwrap(), site);
            let mut later = win(restored, mapped);
            later.offer_trial(&key);
            let second = later.route.current().unwrap();
            assert_ne!(second.loot, trial);
            assert_ne!(second.trial.unwrap(), trial);
        }
        assert_eq!(offered, expected);
    }
}

#[test]
fn three_trials_refit_the_opening_grip_and_keep_thirty_cards_without_a_second_console() {
    for (runner, (name, personal)) in Runner::ALL.into_iter().zip(ROSTER) {
        assert_eq!(serde_json::to_value(runner).unwrap(), name);
        for signature in SIGNATURES.into_iter().chain([personal]) {
            let mut h = start(10, runner, signature, 2);
            let mut taken = Vec::new();
            let mut console = h.loadout.signature.card().has_subtype("console");
            for i in 0..3 {
                h.offer_trial(&format!("{name}/{signature}/{i}"));
                let trial = h.route.current().unwrap().trial.unwrap();
                assert_ne!(trial, h.loadout.signature);
                assert!(!taken.contains(&trial));
                let next_console = trial.card().has_subtype("console");
                assert!(!console || !next_console, "{name}/{signature}/{i}");
                console |= next_console;
                taken.push(trial);
                h = win(h, trial);
                h.loadout.lead = Some(trial);
                let kit = &h.loadout;
                assert_eq!(kit.runner, runner);
                assert_eq!(kit.loot, taken);
                let pool = kit.choices(&h.route).unwrap();
                assert!(
                    kit.support(trial)
                        .unwrap()
                        .iter()
                        .all(|id| pool.cards.contains(id))
                );
                assert!(pool.legal(&kit.preset(h.route.job).unwrap()));
                let (deck, _, grip) = kit.prepare(&h.route).unwrap();
                assert_eq!(grip[0], trial);
                assert_eq!(
                    deck.cards[&kit.signature],
                    if signature == "jeitinho" { 3 } else { 2 }
                );
                assert_eq!(deck.cards[&trial], 1);
                assert_eq!(deck.cards[&print("side_hustle")], 1);
                assert_eq!(
                    deck.cards[&print("verbal_plasticity")],
                    if i == 0 { 2 } else { 1 }
                );
                assert_eq!(deck.cards[&print("sure_gamble")], 3);
                assert_eq!(deck.cards.values().copied().sum::<u8>(), 30);
                assert!(deck.cards.values().all(|&n| n <= 3));
            }
            assert_eq!(h.route.job, Job::Hq);
            unchanged(h, "finale");
        }
    }
}
