//! Isolate each printed arrow so repeated text, conditional effects, and
//! optional payments can be checked without the neighboring arrows firing.
use super::*;
use crate::{DamageType, Occurrence, run::Choice, view};
use trace7_cards::ice::RowLabel;

mod matrix;

#[derive(Debug, Clone, Copy)]
enum Condition {
    Always,
    Tagged,
    Trace(i16),
    Clicks(u8),
    Credits(i16),
}
use Condition::*;

#[derive(Debug, Clone, Copy, Default)]
struct Outcome {
    ended: bool,
    corp: i16,
    runner: i16,
    clicks: i16,
    tags: u16,
    damage: usize,
    core: u8,
    draw: usize,
    power: i16,
    trash: Option<&'static str>,
    self_trash: bool,
}

fn scenario(print: &str) -> (Game, Uid) {
    let mut g = table();
    let ice = rez(&mut g, print, "hq");
    encounter(&mut g, ice);
    for _ in 0..5 {
        add(&mut g, "sure_gamble");
    }
    (g, ice)
}

fn check_rows(condition: Condition, result: Outcome, rows: &[(&str, usize)]) {
    let variants: &[(bool, bool)] = match condition {
        Always => &[(true, false)],
        Tagged => &[(true, false), (true, true), (false, false)],
        _ => &[(true, false), (false, false)],
    };
    for &(print, number) in rows {
        for &(applies, paparazzi) in variants {
            let context = format!(
                "{print} #{number}, {condition:?}, applies={applies}, paparazzi={paparazzi}"
            );
            let (mut g, ice) = scenario(print);
            if paparazzi {
                put(&mut g, "paparazzi", "");
                g = restore(&g);
                assert!(g.is_tagged());
                assert_eq!(g.effective_tags(), 0);
            } else if matches!(condition, Tagged) {
                g.runner.tags = u16::from(applies);
            }
            let target = result.trash.map(|card| put(&mut g, card, ""));
            let corp = g.corp.credits;
            let runner = g.runner.credits;
            let clicks = i16::from(g.runner.clicks);
            let tags = g.runner.tags;
            let hand = g.corp.hand.len();
            let power = piece(&g, ice).power;
            let (corp_bid, runner_bid, credits, spent) = match condition {
                Trace(base) => (1, base + i16::from(!applies), 0, 0),
                Credits(n) if !applies => (0, 0, n, 0),
                Clicks(n) if !applies => (0, 0, 0, i16::from(n)),
                _ => (0, 0, 0, 0),
            };
            let index = run::live_subroutines(&g, piece(&g, ice))
                .position(|row| matches!(row.label, RowLabel::Printed(i) if i + 1 == number))
                .unwrap_or_else(|| panic!("missing row {context}"));
            g.begin_recording();
            fire(&mut g, ice, index);
            play(&mut g, |g, menu| {
                if matches!(condition, Trace(_)) && menu.iter().any(|a| matches!(a, Action::Bid(_)))
                {
                    return Some(Action::Bid(if g.side == Corp {
                        corp_bid
                    } else {
                        runner_bid
                    }));
                }
                if matches!(condition, Credits(_) | Clicks(_))
                    && menu
                        .iter()
                        .any(|a| matches!(a, Action::Encounter(Choice::Spend(_) | Choice::Pay(_))))
                {
                    return menu
                        .iter()
                        .find(|a| {
                            matches!(a, Action::Encounter(Choice::Spend(_) | Choice::Pay(_)))
                                != applies
                        })
                        .cloned();
                }
                if result.draw > 0 && menu.contains(&Action::Answer(true)) {
                    return Some(Action::Answer(true));
                }
                None
            });
            let expected = if applies { result } else { Outcome::default() };
            assert_eq!(g.run.is_none(), expected.ended, "{context}");
            assert_eq!(g.corp.credits, corp + expected.corp - corp_bid, "{context}");
            assert_eq!(
                g.runner.credits,
                runner + expected.runner - runner_bid - credits,
                "{context}"
            );
            assert_eq!(
                i16::from(g.runner.clicks),
                clicks + expected.clicks - spent,
                "{context}"
            );
            assert_eq!(g.runner.tags, tags + expected.tags, "{context}");
            assert_eq!(g.runner.hand.len(), 5 - expected.damage, "{context}");
            assert_eq!(g.runner.core, expected.core, "{context}");
            if expected.damage > 0 {
                let kind = if expected.core == 0 {
                    DamageType::Net
                } else {
                    DamageType::Core
                };
                assert!(g.activity().events.iter().any(|e| matches!(e.fact, Occurrence::Damage {kind: k, amount, ..} if k == kind && amount == expected.damage)), "{context}");
            }
            assert_eq!(g.corp.hand.len(), hand + expected.draw, "{context}");
            if !expected.self_trash {
                assert_eq!(piece(&g, ice).power, power + expected.power, "{context}");
            }
            assert_eq!(
                g.corp.discard.iter().any(|p| p.uid == ice),
                expected.self_trash,
                "{context}"
            );
            assert_eq!(
                g.installed().any(|p| p.uid == ice),
                !expected.self_trash,
                "{context}"
            );
            if let Some(uid) = target {
                assert_eq!(
                    g.runner.discard.iter().any(|p| p.uid == uid),
                    expected.trash.is_some(),
                    "{context}"
                );
                assert_eq!(
                    g.installed().any(|p| p.uid == uid),
                    expected.trash.is_none(),
                    "{context}"
                );
            }
        }
    }
}

fn check_breaks(price: Condition, count: usize, prints: &[&str]) {
    for &print in prints {
        let (mut g, ice) = scenario(print);
        let cost = match price {
            Credits(n) => {
                g.runner.credits = n - 1;
                Choice::CreditBreak(n)
            }
            Clicks(n) => {
                g.runner.clicks = n - 1;
                Choice::ClickBreak(n)
            }
            _ => unreachable!(),
        };
        let offer = Action::Encounter(cost);
        assert!(!g.actions().contains(&offer), "{print}");
        match price {
            Credits(_) => g.runner.credits += 1,
            Clicks(_) => g.runner.clicks += 1,
            _ => unreachable!(),
        }
        assert!(g.actions().contains(&offer), "{print}");
        assert_eq!(
            view::action(&g, &offer)["breakQuote"]["per"],
            count,
            "{print}"
        );
        let n = g.run.as_ref().unwrap().subs.len();
        let chosen: Vec<_> = (n.saturating_sub(count)..n).collect();
        g.apply_break(offer, &g.uid(ice), chosen.clone()).unwrap();
        match price {
            Credits(_) => assert_eq!(g.runner.credits, 0, "{print}"),
            Clicks(_) => assert_eq!(g.runner.clicks, 0, "{print}"),
            _ => unreachable!(),
        }
        for (i, row) in g.run.as_ref().unwrap().subs.iter().enumerate() {
            assert_eq!(row.broken, chosen.contains(&i), "{print} #{i}");
        }
    }
}

#[test]
fn each_printed_instruction_resolves_at_the_exact_threshold() {
    matrix::printed_cases();
}

#[test]
fn printed_break_prices_and_selection_limits_apply_to_the_selected_rows() {
    matrix::break_cases();
}
