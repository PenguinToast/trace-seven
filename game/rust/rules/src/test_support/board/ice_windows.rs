//! Tests/matches/ice.test.ts. Each legal answer is submitted both before
//! and after restoration by the shared match driver.
use super::{
    Board,
    cost_cases::{attack, break_row, choose, pick_action, position, proceed, resolve},
};
use crate::{
    Action, Kind, Piece,
    Side::{Corp, Runner},
    Uid,
    corp_extra::orders::Choice as Order,
    run::{self, Window},
    view,
};
use serde_json::{Value, json};

#[derive(Default, Clone, Copy)]
struct Outcome {
    end: bool,
    credits: i16,
    corp: i16,
    tags: u16,
    core: u8,
    hand: isize,
    click: i8,
    stack: isize,
    hq: isize,
    trash: &'static [&'static str],
}

// Every omitted field checks that the corresponding resource is unaffected.
macro_rules! cases {
    ($($print:literal, $branch:expr => { $($field:ident: $value:expr),* }),+ $(,)?) => {
        [$(($print, $branch, Outcome { $($field: $value,)* ..Outcome::default() })),+]
    }
}

mod alternatives;
mod copies;
mod inward;
mod traces;

fn encounter(print: &str) -> Board {
    attack(json!(print), json!({}))
}

fn site<'a>(b: &'a Board, server: &str) -> &'a [Piece] {
    &b.game.server(server).unwrap().ice
}

fn has(cards: &[Piece], uid: Uid) -> bool {
    cards.iter().any(|p| p.uid == uid)
}

#[track_caller]
fn picks(b: &mut Board, path: &[&str]) {
    for key in path {
        choose(b, key);
    }
}

// Match the particular question a scenario overrides. In an unrelated
// decision the reference driver selects the first legal action.
#[track_caller]
fn finish(b: &mut Board, answer: impl Fn(&Board, &Value) -> bool) {
    for _ in 0..32 {
        proceed(b);
        if b.game
            .run
            .as_ref()
            .is_none_or(|r| r.phase == Window::Movement)
        {
            return;
        }
        let offers = b.offers();
        let index = offers.iter().position(|a| answer(b, a)).unwrap_or(0);
        b.choose_index(index, None);
    }
    panic!("did not finish encounter")
}

fn keep_defenders(b: &mut Board) {
    finish(b, |b, a| {
        b.game.replacement.is_some() && (a["mode"] == "decline" || a["defaultDecline"] == true)
    });
}

#[test]
fn installed_copies_trashed_on_a_run_are_the_chosen_physical_targets() {
    let programs = &["corroder", "crypsis"];
    let program = &["corroder"];
    let cases: &[(&str, &[&str])] = &[
        ("ansel_1_0", program),
        ("ansel_2_0", program),
        ("anvil", program),
        ("archer", programs),
        ("assassin", program),
        ("bloop", programs),
        ("bulwark", program),
        ("bumi_1_0", program),
        ("cloud_eater", program),
        ("cobra", program),
        ("colossus", program),
        ("conundrum", program),
        ("enforcer_1_0", &["corroder", "desperado"]),
        ("grim", program),
        ("hagen", &["crypsis"]),
        ("holmegaard", program),
        ("ichi_1_0", programs),
        ("ichi_2_0", programs),
        ("information_overload", program),
        ("its_a_trap", program),
        ("lab_dog", &["desperado"]),
        ("lancelot", program),
        ("lycan", program),
        ("markus_1_0", program),
        ("nebula", program),
        ("negotiator", program),
        ("next_diamond", program),
        ("next_gold", program),
        ("orion", program),
        ("rototurret", program),
        ("sagittarius", program),
        ("sapper", program),
        ("sorocaban_blade", &["daily_casts"]),
        ("stavka", programs),
        ("swordsman", &["crypsis"]),
        ("taurus", &["desperado"]),
        ("tithonium", &["corroder", "crypsis", "daily_casts"]),
        ("trebuchet", program),
        ("tribunal", &["corroder", "crypsis", "aurora"]),
        ("tyr", program),
        ("winchester", &["corroder", "desperado"]),
        ("zed_2_0", &["desperado", "akamatsu_mem_chip"]),
    ];
    for &(print, losses) in cases {
        let mut b = encounter(print);
        let targets: Vec<_> = losses
            .iter()
            .map(|name| {
                b.game
                    .rig
                    .iter()
                    .find(|p| p.id.name() == *name)
                    .unwrap()
                    .uid
            })
            .collect();
        finish(&mut b, |_, a| {
            a["pickPurpose"] == "install" && a["mode"] == "decline"
        });
        assert_eq!(b.game.rig.len(), 7 - targets.len(), "{print}");
        for uid in targets {
            assert!(
                has(&b.game.runner.discard, uid),
                "{print} lost a different copy"
            );
        }
        if print == "ansel_1_0" {
            assert_eq!(b.game.corp.hand.len(), 4);
            assert_eq!(b.game.corp.discard.len(), 2);
            let installed: Vec<_> = b
                .game
                .servers
                .iter()
                .flat_map(|s| s.ice.iter().chain(&s.root))
                .map(|p| p.id.name())
                .collect();
            assert_eq!(installed, [print]);
        }
    }
}

#[test]
fn each_unpaid_toll_charges_only_the_other_rows_that_resolve() {
    #[derive(Clone, Copy, PartialEq)]
    enum Penalty {
        Net,
        End,
        Tag,
        Trash,
    }
    use Penalty::*;
    for (print, rows, price, penalty) in [
        ("attini", 3, 2, Net),
        ("pup", 2, 1, Net),
        ("reboot_mastiff", 3, 1, Net),
        ("endless_eula", 6, 1, End),
        ("gold_farmer", 2, 3, End),
        ("grubber", 2, 3, End),
        ("paywall", 1, 1, End),
        ("pop_up_window", 1, 1, End),
        ("reboot_bowstring", 1, 3, End),
        ("data_ward", 1, 3, Tag),
        ("lamplighter", 1, 3, Tag),
        ("swarm", 1, 3, Trash),
    ] {
        let origin = if print == "swarm" {
            attack(json!({"id":print,"counters":{"advancement":1}}), json!({}))
        } else {
            encounter(print)
        };
        for skip in 0..=rows {
            let mut b = origin.reopen();
            for row in 0..rows {
                if b.game.run.is_none() {
                    break;
                }
                choose(&mut b, if row == skip { "resolve" } else { "pay" });
            }
            resolve(&mut b);
            let unpaid = skip < rows;
            let ended = unpaid && matches!(penalty, End | Tag);
            let paid = if ended {
                skip
            } else {
                rows - i16::from(unpaid)
            };
            assert_eq!(
                b.game.runner.credits,
                16 - i16::from(print == "paywall") - price * paid,
                "{print} row {skip}"
            );
            assert_eq!(b.game.run.is_none(), ended, "{print} row {skip}");
            assert_eq!(
                b.game.runner.tags,
                u16::from(unpaid && penalty == Tag),
                "{print} row {skip}"
            );
            assert_eq!(
                b.game.runner.hand.len(),
                5 - usize::from(unpaid && penalty == Net),
                "{print} row {skip}"
            );
            assert_eq!(
                b.game.rig.len(),
                7 - usize::from(unpaid && penalty == Trash),
                "{print} row {skip}"
            );
        }
    }
}

#[test]
fn optional_draws_affect_hq_and_later_hand_size_checks() {
    for (print, count) in [
        ("eli_2_0", 1),
        ("flywheel", 2),
        ("nerine_2_0", 2),
        ("piranhas", 1),
        ("unsmiling_tsarevna", 2),
        ("sleipnir", 1),
        ("tapestry", 1),
        ("anansi", 1),
    ] {
        for draw in [false, true] {
            let mut b = encounter(print);
            finish(&mut b, |_, a| {
                a["answer"] == draw
                    || a["id"]
                        == if print == "sleipnir" && draw {
                            "adonis_campaign"
                        } else if print == "tapestry" && draw {
                            "ice_wall"
                        } else {
                            "decline"
                        }
                    || (!draw && a["mode"] == "decline")
            });
            assert_eq!(
                b.game.corp.hand.len(),
                4 + usize::from(draw) * (count - usize::from(print == "tapestry")),
                "{print} draw {draw}"
            );
            match print {
                "piranhas" => assert_eq!(b.game.run.is_none(), draw),
                "sleipnir" => assert_eq!(b.game.corp.discard.len(), 2 - usize::from(draw)),
                "tapestry" => assert_eq!(
                    b.game.corp.deck[0].id.name(),
                    if draw { "ice_wall" } else { "hedge_fund" }
                ),
                "anansi" => assert_eq!(b.game.runner.hand.len(), 1 + usize::from(draw)),
                _ => (),
            }
        }
    }
}

#[test]
fn paying_a_click_toll_is_separate_from_the_penalty() {
    for print in ["pulse", "jaguarundi", "troll", "turing"] {
        for spend in [true, false] {
            let mut b = attack(
                json!(print),
                json!({"corp":{"scored":["project_atlas","project_atlas"]}}),
            );
            finish(&mut b, |_, a| {
                a["mode"] == if spend { "spend" } else { "resolve" }
            });
            assert_eq!(
                b.game.runner.clicks,
                3 - u8::from(spend) * if print == "turing" { 3 } else { 1 },
                "{print} spend {spend}"
            );
            if print == "jaguarundi" {
                assert_eq!(b.game.runner.tags, if spend { 1 } else { 2 });
            } else {
                assert_eq!(b.game.run.is_some(), spend, "{print}");
            }
        }
    }
}

#[test]
fn fairchild_versions_mix_payment_and_trash_before_the_final_row() {
    for n in 1..=3 {
        for end in [true, false] {
            if end && n != 3 {
                continue;
            }
            let mut b = encounter(&format!("fairchild_{n}_0"));
            choose(&mut b, "pay");
            assert_eq!(b.game.runner.credits, 16 - n);
            choose(&mut b, "trash");
            assert_eq!(b.game.runner.credits, 16 - n);
            choose(&mut b, "desperado");
            if n == 3 {
                choose(&mut b, if end { "end" } else { "damage" });
            }
            resolve(&mut b);
            assert_eq!(b.game.runner.credits, 16 - n);
            assert!(!b.game.rig.iter().any(|p| p.id.name() == "desperado"));
            assert_eq!(b.game.runner.core, u8::from(n > 1 && !end));
            assert_eq!(b.game.run.is_none(), end);
        }
    }
}

#[test]
fn wotan_and_fairchild_stop_charging_after_the_first_refused_row() {
    for print in ["wotan", "fairchild"] {
        let accept = if print == "wotan" {
            ["spend", "pay", "corroder", "core"]
        } else {
            ["pay", "pay", "corroder", "damage"]
        };
        let refuse = ["resolve", "resolve", "decline", "end"];
        for paid in 0..=4 {
            let mut b = encounter(print);
            for pick in &accept[..paid] {
                choose(&mut b, pick);
                assert!(b.game.run.is_some());
            }
            if paid < 4 {
                choose(&mut b, refuse[paid]);
            }
            resolve(&mut b);
            assert_eq!(b.game.run.is_some(), paid == 4, "{print} paid {paid}");
            assert_eq!(b.game.runner.core, u8::from(paid == 4));
            assert_eq!(b.game.rig.len(), 7 - usize::from(paid >= 3));
            let cost = if print == "wotan" {
                3 * i16::from(paid >= 2)
            } else {
                4 * paid.min(2) as i16
            };
            assert_eq!(b.game.runner.credits, 16 - cost);
            assert_eq!(
                b.game.runner.clicks,
                if print == "wotan" && paid >= 1 { 1 } else { 3 }
            );
        }
    }
}

#[test]
fn each_named_card_type_is_checked_against_an_all_event_grip() {
    use Kind::*;
    for kind in [
        Agenda, Asset, Event, Hardware, Ice, Identity, Operation, Program, Resource, Upgrade,
    ] {
        let matching = kind == Event;
        let name = |print| {
            let mut b = attack(
                json!(print),
                json!({"runner":{"hand":vec!["sure_gamble";6]}}),
            );
            pick_action(&mut b, |a| *a == Action::CorpChoice(Order::Type(kind)));
            b
        };
        let mut b = name("saisentan");
        resolve(&mut b);
        assert_eq!(b.game.runner.hand.len(), if matching { 0 } else { 3 });
        let mut b = name("engram_flush");
        let runner = view::view(&b.game, Runner, &b.game.actions());
        let chosen = runner["choices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == "engram_flush")
            .unwrap();
        assert_eq!(
            chosen["valueMessage"]["key"]
                .as_str()
                .unwrap()
                .to_ascii_lowercase(),
            kind.name()
        );
        if matching {
            picks(&mut b, &["decline", "sure_gamble"]);
        }
        resolve(&mut b);
        assert_eq!(b.game.runner.hand.len(), if matching { 5 } else { 6 });
        let mut b = name("peeping_tom");
        let selected = b
            .game
            .activity()
            .events
            .iter()
            .find(
                |entry| matches!(entry.fact, crate::Occurrence::TypeChosen(value) if value == kind),
            )
            .expect("type declaration");
        assert_eq!(
            selected.origin.cause.source().unwrap().uid,
            b.game.run.as_ref().unwrap().ice.unwrap()
        );
        assert_eq!(
            b.game.run.as_ref().unwrap().subs.len(),
            if matching { 6 } else { 0 }
        );
        if matching {
            for n in 1..=2 {
                choose(&mut b, "yes");
                assert_eq!(b.game.runner.tags, n);
            }
            choose(&mut b, "no");
        }
        resolve(&mut b);
        assert_eq!(b.game.runner.tags, if matching { 2 } else { 0 });
        assert_eq!(b.game.run.is_none(), matching);
    }
}

// Authored rows are numbered from one. A sole target may already have
// resolved, so bind both the physical source and its offered instruction.
#[track_caller]
fn copy_row(b: &mut Board, print: &str, number: usize) {
    proceed(b);
    if matches!(
        b.game.run.as_ref().map(|r| r.phase),
        Some(Window::CopyIce(_))
    ) {
        choose(b, print);
    }
    let run = b.game.run.as_ref().unwrap();
    assert_eq!(run.phase, Window::CopyRow, "{print} row {number}");
    assert_eq!(b.game.piece(run.focus.unwrap()).unwrap().id.name(), print);
    pick_action(b, |a| *a == Action::Encounter(run::Choice::Sub(number - 1)));
}
