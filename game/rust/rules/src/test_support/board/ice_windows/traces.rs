//! Trace and psi matrices from iceCopiesAndTraces.test.ts.
use super::*;

fn bid(b: &mut Board, corp: i16, runner: i16) {
    for n in [corp, runner] {
        choose(b, &format!("#{n}"));
    }
}

#[test]
fn winning_each_trace_and_tying_it_at_printed_strength_have_distinct_effects() {
    let traces: &[(&str, &[i16], Outcome)] = &cases! {
        "caduceus", &[3,2] => { corp:3, end:true },
        "draco", &[2] => { end:true, tags:1 },
        "executive_functioning", &[4] => { core:1, hand:-1 },
        "flare", &[6] => { trash:&["desperado"], hand:-2, end:true },
        "gemini", &[2] => { hand:-1 },
        "gutenberg", &[7] => { tags:1 },
        "hunter", &[3] => { tags:1 },
        "ip_block", &[3] => { tags:1 },
        "muckraker", &[1,2,3] => { tags:3, end:true },
        "news_hound", &[3] => { tags:1 },
        "resistor", &[4] => { end:true },
        "salvage", &[2,2] => { tags:2 },
        "shadow", &[3] => { tags:1 },
        "shinobi", &[1,2,3] => { hand:-6, end:true },
        "snoop", &[3] => {},
        "surveyor", &[2,2] => { tags:2, end:true },
        "sync_bre", &[4,2] => { tags:1 },
        "thoth", &[4,4] => { credits:-1, hand:-1 },
        "turnpike", &[5] => { tags:1 },
        "uroboros", &[4,4] => { end:true },
        "veritas", &[2] => { tags:1 },
        "vikram_1_0", &[4,4] => { hand:-2, core:2 },
        "viktor_2_0", &[2] => {},
        "viper", &[3,3] => { click:-1, end:true },
        "virgo", &[2] => { tags:1 },
        "waiver", &[5] => { hand:-6 },
    };
    for &(print, bids, hit) in traces {
        for win in [false, true] {
            let ice = if print == "salvage" {
                json!({"id":print,"counters":{"advancement":2}})
            } else {
                json!(print)
            };
            let mut b = attack(ice, json!({"runner":{"hand":vec!["sure_gamble";6]}}));
            for &n in bids {
                bid(&mut b, 0, if win { 0 } else { n });
            }
            resolve(&mut b);
            let e = if win { hit } else { Outcome::default() };
            let spent: i16 = if win { 0 } else { bids.iter().sum() };
            let loss = match print {
                "turnpike" => 1,
                "veritas" => 2,
                _ => 0,
            };
            let gain = if matches!(print, "shadow" | "veritas") {
                2
            } else {
                0
            };
            let r = &b.game.runner;
            assert_eq!(r.hand.len() as isize, 6 + e.hand, "{print} {win}");
            assert_eq!(r.core, e.core, "{print} {win}");
            assert_eq!(r.clicks as i8, 3 + e.click, "{print} {win}");
            assert_eq!(
                r.tags,
                e.tags + u16::from(matches!(print, "thoth" | "ip_block")),
                "{print} {win}"
            );
            assert_eq!(r.credits, 16 - spent + e.credits - loss, "{print} {win}");
            assert_eq!(b.game.corp.credits, 16 + e.corp + gain, "{print} {win}");
            assert_eq!(
                b.game.run.is_none(),
                e.end || matches!(print, "ip_block" | "viktor_2_0"),
                "{print} {win}"
            );
            for &trash in e.trash {
                assert!(r.discard.iter().any(|p| p.id.name() == trash));
            }
            match print {
                "snoop" | "viktor_2_0" => assert_eq!(site(&b, "hq")[0].power, i16::from(win)),
                "sync_bre" => assert_eq!(
                    b.game.run.as_ref().unwrap().run_effects().access_penalty,
                    usize::from(win)
                ),
                "uroboros" => assert_eq!(b.game.runner_state.turn_effects.runs_blocked, win),
                _ => (),
            }
        }
    }
}

#[test]
fn strength_five_applies_an_additional_effect_even_on_a_tie() {
    for print in ["gemini", "virgo", "sagittarius", "taurus"] {
        for strength in [4, 5] {
            for tie in [true, false] {
                let mut b = encounter(print);
                let hits = usize::from(!tie) + usize::from(strength == 5);
                let runner = if tie { strength } else { 0 };
                let kind = match print {
                    "taurus" => Some(Kind::Hardware),
                    "sagittarius" => Some(Kind::Program),
                    _ => None,
                };
                let targets = |b: &Board| {
                    b.game
                        .rig
                        .iter()
                        .filter(|p| Some(p.id.card().kind) == kind)
                        .count()
                };
                let before = targets(&b);
                bid(&mut b, strength - 2, runner);
                resolve(&mut b);
                assert_eq!(b.game.corp.credits, 16 - (strength - 2));
                assert_eq!(b.game.runner.credits, 16 - runner);
                assert_eq!(
                    b.game.runner.hand.len(),
                    if print == "gemini" { 5 - hits } else { 5 }
                );
                assert_eq!(
                    b.game.runner.tags as usize,
                    if print == "virgo" { hits } else { 0 }
                );
                if kind.is_some() {
                    assert_eq!(targets(&b), before - hits);
                    assert_eq!(b.game.rig.len(), 7 - hits);
                }
            }
        }
    }
}

#[test]
fn equal_and_unequal_secret_bids_charge_both_players_then_apply_the_printed_result() {
    for print in ["aiki", "chetana", "mamba", "mganga"] {
        for matched in [true, false] {
            let mut b = encounter(print);
            bid(&mut b, 2, if matched { 2 } else { 1 });
            resolve(&mut b);
            let extra = if print == "chetana" { 2 } else { 0 };
            assert_eq!(b.game.corp.credits, 14 + extra);
            assert_eq!(b.game.runner.credits, if matched { 14 } else { 15 } + extra);
            match print {
                "aiki" => assert_eq!(b.game.runner.hand.len(), if matched { 3 } else { 5 }),
                "chetana" => assert_eq!(b.game.runner.hand.len(), if matched { 5 } else { 0 }),
                "mamba" => assert_eq!(site(&b, "hq")[0].power, i16::from(!matched)),
                _ => {
                    assert!(b.game.corp.discard.iter().any(|p| p.id.name() == print));
                    assert_eq!(b.game.runner.hand.len(), if matched { 4 } else { 3 });
                }
            }
        }
    }
}

#[test]
fn sunny_ties_the_trace_at_zero_credits_then_steals_the_hq_agenda() {
    let mut b = attack(
        json!({"id":"veritas","rezzed":true}),
        json!({"rig":[], "corp":{"hand":["project_atlas"]},
            "runner":{"identity":"sunny_lebeau_security_specialist","credits":0}}),
    );
    assert_eq!(b.game.corp.hand[0].id.name(), "project_atlas");
    let agenda = b.game.corp.hand[0].uid;
    for _ in 0..36 {
        if b.game.run.is_none() {
            break;
        }
        let menu = b.game.actions();
        let select = menu
            .iter()
            .position(|a| {
                matches!(
                    a,
                    Action::Bid(0)
                        | Action::Continue
                        | Action::Encounter(run::Choice::Steal | run::Choice::Central)
                )
            })
            .unwrap_or_else(|| panic!("{menu:?}"));
        b.choose_index(select, None);
    }
    assert!(b.game.run.is_none());
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(b.game.runner.tags, 0);
    assert!(b.game.runner.scored.iter().any(|c| c.uid == agenda));
    assert!(b.accesses.iter().any(|server| server == "hq"));
}
