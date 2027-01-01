//! Observe the stops produced by the timing policy, keeping legal menus intact.
use super::super::settle_priority;
use super::*;
use crate::priority::{self, Decision, Mode, Opening, Pause};

fn smart() -> Game {
    let mut g = table();
    g.manual_windows = [false; 2];
    g.formats = ["standard".into(), "standard".into()];
    g
}

fn next_stop(g: &mut Game) -> Vec<Action> {
    let done = |g: &Game| {
        g.winner.is_some()
            || (g.run.is_none() && matches!(g.phase, Phase::Action | Phase::Response))
    };
    settle_priority(g, 64, |g| {
        if done(g) {
            return Decision::Stop;
        }
        let mut menu = g.actions();
        priority::policy(g, &menu, Mode::Smart, true).map_pass(|i| menu.swap_remove(i))
    });
    if done(g) { vec![] } else { g.actions() }
}

fn walk(
    g: &mut Game,
    side: Side,
    mut decide: impl FnMut(&Game, &[Action]) -> Option<Action>,
) -> Vec<&'static str> {
    let mut windows = Vec::new();
    for _ in 0..120 {
        let menu = next_stop(g);
        if menu.is_empty() {
            return windows;
        }
        if g.side == side
            && !run::combined_movement(g)
            && let Some(w) = g.window()
        {
            windows.push(w);
        }
        let choice = decide(g, &menu)
            .or_else(|| {
                [Action::Continue, Action::Encounter(Choice::Leave)]
                    .into_iter()
                    .find(|a| menu.contains(a))
            })
            .unwrap_or_else(|| menu[0].clone());
        g.apply(choice).unwrap();
    }
    panic!("run did not end")
}

fn start(g: &mut Game, print: &str) {
    g.side = Runner;
    g.active = Runner;
    g.phase = Phase::Action;
    match print {
        "maintenance_access" | "pinhole_threading" | "chastushka" => {
            let card = add(g, print);
            select(g, |a| matches!(a,Action::Play{uid,..}if *uid==card));
        }
        "virtuoso" => {
            put(g, print, "");
            g.runner_state.this_turn.mark = Some("archives".into());
            approach(g, "archives");
        }
        "plain" => approach(g, "archives"),
        _ => {
            let uid = put(g, print, "");
            g.phase = Phase::Action;
            g.side = Runner;
            select(
                g,
                |a| matches!(a,Action::Ability{uid:source,..} if *source==uid),
            );
        }
    }
}

// smartApproach:16
#[test]
fn redirects_preserve_the_last_rez_bluff_even_without_a_private_choice() {
    for source in ["maintenance_access", "baker", "no stealth", "plain"] {
        for target in ["hq", "rd"] {
            let mut g = smart();
            put(&mut g, "manegarm_skunkworks", target);
            g.corp.credits = 0;
            if source == "baker" {
                put(&mut g, "mantle", "");
            }
            start(
                &mut g,
                if source == "no stealth" {
                    "baker"
                } else {
                    source
                },
            );
            let windows = walk(&mut g, Corp, |_, _| None);
            let expected = source == "baker" || source == "maintenance_access" && target == "hq";
            assert_eq!(
                windows,
                if expected {
                    vec!["approach-server"]
                } else {
                    vec![]
                },
                "{source} {target}"
            );
        }
    }
}

// smartApproach:31
#[test]
fn one_final_rez_window_for_replacement_or_followup_access() {
    for source in [
        "eru_ayase_pessoa",
        "beatriz_friere_gonzalez",
        "pinhole_threading",
        "virtuoso",
    ] {
        for card in ["angelique_garza_correa", "manegarm_skunkworks"] {
            let mut g = smart();
            put(&mut g, card, if source == "virtuoso" { "hq" } else { "rd" });
            start(&mut g, source);
            assert_eq!(
                walk(&mut g, Corp, |_, _| None),
                ["approach-server"],
                "{source} {card}"
            );
        }
    }
}

// smartApproach:47
#[test]
fn post_run_breach_ignores_a_defense_that_expires_before_it() {
    let mut g = smart();
    add(&mut g, "hedge_fund");
    rez(&mut g, "perfect_recall", "rd");
    start(&mut g, "virtuoso");
    assert!(walk(&mut g, Corp, |_, _| None).is_empty());
    assert_eq!(
        g.this_turn
            .breached
            .iter()
            .filter(|s| s.as_str() == "hq")
            .count(),
        1
    );
}

fn check(g: &mut Game, side: Side, source: Uid, legal: bool) {
    let menu = next_stop(g);
    assert_eq!(g.side, side);
    if g.phase != Phase::End {
        assert_eq!(
            priority::pause(g, &menu, Opening::Policy(Mode::Smart)),
            Some(Pause::Board)
        );
    }
    assert_eq!(
        menu.iter()
            .any(|a| matches!(a,Action::Ability{uid,..}if *uid==source)),
        legal,
        "{menu:?}"
    );
    assert!(menu.contains(&Action::Continue));
}

// smartApproach:57
#[test]
fn a_charged_public_card_does_not_disclose_private_eligibility() {
    for legal in [true, false] {
        let mut g = smart();
        rez(&mut g, "tithe", "hq");
        let mut agenda = g.corp.deck.pop().unwrap();
        agenda.id = id("project_yagi_uda").unwrap();
        agenda.faceup = true;
        agenda.agenda = 1;
        let uid = agenda.uid;
        g.corp.scored.push(agenda);
        add(&mut g, if legal { "palisade" } else { "hedge_fund" });
        approach(&mut g, "hq");
        check(&mut g, Corp, uid, legal);
        g.piece_mut(uid).unwrap().agenda = 0;
        assert!(matches!(
            priority::policy(&g, &g.actions(), Mode::Smart, true),
            Decision::Pass(_)
        ));
        let mut g = smart();
        g.runner.identity.id = id("arissana_rocha_nahu_street_artist").unwrap();
        let uid = g.runner.identity.uid;
        add(&mut g, if legal { "cleaver" } else { "sure_gamble" });
        put(&mut g, "palisade", "hq");
        approach(&mut g, "hq");
        check(&mut g, Runner, uid, legal);
        g.runner.identity.used = Some(g.serial);
        let menu = next_stop(&mut g);
        assert!(!menu.is_empty());
        assert_eq!(g.side, Corp);
        let mut g = smart();
        let grid = rez(&mut g, "vladisibirsk_city_grid", "new");
        g.piece_mut(grid).unwrap().advancement = 2;
        put(
            &mut g,
            if legal {
                "offworld_office"
            } else {
                "calvin_b4l3y"
            },
            "remote1",
        );
        g.phase = Phase::End;
        g.side = Corp;
        check(&mut g, Corp, grid, legal);
        g.piece_mut(grid).unwrap().advancement = 1;
        assert!(matches!(
            priority::policy(&g, &g.actions(), Mode::Smart, true),
            Decision::Pass(_)
        ));
    }
}

// smartApproach:89
#[test]
fn a_protected_remote_groups_early_rezzes_once() {
    for print in [
        "mitra_aman",
        "manegarm_skunkworks",
        "zato_city_grid",
        "offworld_office",
    ] {
        let mut g = smart();
        g.corp.identity.id = id("jinteki_restoring_humanity").unwrap();
        put(&mut g, print, "new");
        rez(&mut g, "palisade", "remote1");
        approach(&mut g, "remote1");
        assert_eq!(walk(&mut g, Corp, |_, _| None), ["initiation"], "{print}");
    }
}

// smartApproach:98
#[test]
fn an_unrevealed_inner_ice_covers_the_same_strength_threshold_as_rime() {
    for print in ["rime", "palisade"] {
        let mut g = smart();
        g.corp.identity.id = id("jinteki_restoring_humanity").unwrap();
        let inner = put(&mut g, print, "new");
        let outer = rez(&mut g, "palisade", "remote1");
        put(&mut g, "cleaver", "");
        g.runner.credits = 3;
        approach(&mut g, "remote1");
        let menu = next_stop(&mut g);
        assert_eq!(g.side, Corp);
        assert!(at(&g, Window::ApproachIce));
        assert_eq!(g.run.as_ref().unwrap().ice, Some(outer));
        assert_eq!(
            menu.iter()
                .any(|a| matches!(a,Action::Rez{uid,..}if *uid==inner)),
            print == "rime"
        );
    }
}

// smartApproach:113
#[test]
fn emergency_money_counts_the_toll_and_access_but_skips_replaced_or_empty_access() {
    for toll in ["manegarm_skunkworks", "cayambe_grid"] {
        let mut g = smart();
        rez(&mut g, toll, "new");
        let uid = put(&mut g, "coalescence", "");
        if toll == "cayambe_grid" {
            for _ in 0..2 {
                let ice = put(&mut g, "palisade", "remote1");
                g.piece_mut(ice).unwrap().advancement = 1;
            }
        }
        g.runner.credits = 3;
        g.runner.clicks = 1;
        approach(&mut g, "remote1");
        walk(&mut g, Runner, |_, a| {
            a.iter()
                .find(|a| {
                    matches!(a,Action::Ability{uid:u,..}if *u==uid)
                        || matches!(a, Action::Encounter(Choice::Pay(_)))
                })
                .cloned()
        });
        assert!(!g.this_turn.successful.is_empty(), "{toll}");
    }
    for target in ["hq", "rd", "archives", "chastushka"] {
        let mut g = smart();
        put(&mut g, "coalescence", "");
        put(&mut g, "no_free_lunch", "");
        g.corp.deck.clear();
        g.runner.credits = 1;
        if target == "chastushka" {
            add(&mut g, "hedge_fund");
            // The TS fixture invokes the paid event effect directly.
            g.runner.credits += id(target).unwrap().card().cost.unwrap();
            start(&mut g, target);
        } else {
            approach(&mut g, target);
        }
        assert_eq!(
            walk(&mut g, Runner, |_, _| None),
            Vec::<&str>::new(),
            "{target}"
        );
    }
}

// smartApproach:139
#[test]
fn delayed_access_reminders_depend_on_public_deck_size_only() {
    for n in [1, 2] {
        for print in ["bellona", "hedge_fund"] {
            let mut g = smart();
            g.corp.deck.truncate(n);
            for p in &mut g.corp.deck {
                p.id = id(print).unwrap();
            }
            let source = put(&mut g, "coalescence", "");
            put(&mut g, "devadatta_drone", "");
            g.runner.credits = 6;
            approach(&mut g, "rd");
            let windows = walk(&mut g, Runner, |g, a| {
                if run::combined_movement(g) {
                    return None;
                }
                a.iter()
                    .find(|a| {
                        matches!(a,Action::Ability{uid,..} if *uid==source)
                            || matches!(
                                a,
                                Action::Encounter(Choice::Steal)
                                    | Action::Runner(crate::runner::Choice::Confirm(true))
                                    | Action::Answer(true)
                            )
                    })
                    .cloned()
            });
            assert_eq!(
                windows.iter().filter(|w| **w == "approach-server").count(),
                if n == 1 { 0 } else { 2 },
                "{print} {n} {windows:?}"
            );
            assert_eq!(
                usize::try_from(g.runner.points).unwrap(),
                if print == "bellona" { n * 3 } else { 0 }
            );
        }
    }
}
mod runner;

mod corp;
mod ordering;
mod pass;
mod payment;
