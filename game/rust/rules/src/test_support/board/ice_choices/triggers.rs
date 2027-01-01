//! tests/engine/auditIceTriggers.test.ts
use super::*;
use crate::{Event, Kind, Phase};
use trace7_cards::ice::Alternative;

fn begin(g: &mut Game, site: &str) {
    let n = g.server(site).unwrap().ice.len();
    run::begin(g, site, n, None, trace7_cards::Run::ANY).unwrap();
    g.settle().unwrap();
}

#[track_caller]
fn advance_until(
    g: &mut Game,
    stop: impl Fn(&Game) -> bool,
    mut answer: impl FnMut(&Game, &[Action]) -> Option<Action>,
) {
    for _ in 0..80 {
        if stop(g) || g.run.is_none() || g.winner.is_some() {
            return;
        }
        let menu = g.actions();
        let a = answer(g, &menu)
            .or_else(|| menu.contains(&Action::Continue).then_some(Action::Continue))
            .or_else(|| menu.first().cloned())
            .unwrap_or_else(|| panic!("empty menu {:?}", g.phase));
        assert!(menu.contains(&a), "{a:?} absent from {menu:?}");
        g.apply(a).unwrap();
    }
    panic!("run stalled in {:?} {:?}", g.phase, g.actions())
}

fn at(g: &Game, phase: Window) -> bool {
    g.phase == Phase::Run && g.run.as_ref().is_some_and(|r| r.phase == phase)
}

#[track_caller]
fn through(
    g: &mut Game,
    mut choose: impl FnMut(&Game, &[Action]) -> Option<Action>,
    mut mark: impl FnMut(&mut Game),
) {
    begin(g, "hq");
    let mut select = |g: &Game, a: &[Action]| {
        if g.phase == Phase::Run && g.run.as_ref().unwrap().phase.paid().is_some() {
            None
        } else {
            choose(g, a)
        }
    };
    advance_until(g, |g| at(g, Window::EncounterIce), &mut select);
    if at(g, Window::EncounterIce) {
        mark(g);
    }
    advance_until(
        g,
        |g| at(g, Window::Movement) || at(g, Window::ApproachServer),
        select,
    );
}

fn clear(g: &mut Game) {
    for row in &mut g.run.as_mut().unwrap().subs {
        row.broken = true;
    }
}

fn types() -> [(Kind, &'static str); 4] {
    [
        (Kind::Event, "sure_gamble"),
        (Kind::Hardware, "desperado"),
        (Kind::Program, "corroder"),
        (Kind::Resource, "kati_jones"),
    ]
}

fn name(actions: &[Action], kind: Kind) -> Option<Action> {
    let action = Action::CorpChoice(Order::Type(kind));
    actions.contains(&action).then_some(action)
}

#[test]
fn each_encounter_payment_checks_prevention_and_only_applies_its_own_cost() {
    use Alternative::*;
    for (print, damage, tags, base) in [
        ("seraph", 2, 1, LoseCredits(3)),
        ("cloud_eater", 3, 2, CorpTrashesInstalled),
    ] {
        for (protection, mode) in [
            ("", base),
            ("", PayTags(tags)),
            ("short", PayTags(tags)),
            ("guru", PayTags(tags)),
            ("jesminder", PayNet(damage)),
            ("both", base),
        ] {
            let mut g = table();
            let stop_tag = matches!(protection, "jesminder" | "both");
            if stop_tag {
                g.runner.identity.id =
                    crate::id("jesminder_sareen_girl_behind_the_curtain").unwrap();
            }
            rez(&mut g, print, "hq");
            let program = put(&mut g, "corroder", "");
            if matches!(protection, "guru" | "both") {
                put(&mut g, "guru_davinder", "");
            }
            let size = damage - u8::from(protection == "short");
            for _ in 0..size {
                add(&mut g, "sure_gamble");
            }
            let mut asked = false;
            through(
                &mut g,
                |g, a| {
                    if g.side == Corp {
                        assert_eq!(mode, CorpTrashesInstalled);
                        return pick(a, program);
                    }
                    asked = true;
                    let option = |alt| Action::Encounter(Choice::Alternative(alt));
                    assert_eq!(a.contains(&option(PayTags(tags))), !stop_tag);
                    assert_eq!(
                        a.contains(&option(PayNet(damage))),
                        !matches!(protection, "both" | "short" | "guru")
                    );
                    Some(option(mode))
                },
                clear,
            );
            assert_eq!(asked, protection != "both", "{print} {protection}");
            assert_eq!(
                g.runner.tags,
                if mode == PayTags(tags) {
                    u16::from(tags)
                } else {
                    0
                }
            );
            assert_eq!(
                g.runner.hand.len(),
                usize::from(size - if mode == PayNet(damage) { damage } else { 0 })
            );
            assert_eq!(
                g.runner.credits,
                if mode == LoseCredits(3) { 27 } else { 30 }
            );
            assert_eq!(has(&g.rig, program), mode != CorpTrashesInstalled);
            assert_eq!(
                has(&g.runner.discard, program),
                mode == CorpTrashesInstalled
            );
        }
    }
}

#[test]
fn cloud_eater_expires_when_the_rez_turn_ends() {
    let mut g = table();
    rez(&mut g, "cloud_eater", "hq");
    let target = put(&mut g, "corroder", "");
    g.serial += 1;
    through(&mut g, |_, a| panic!("unexpected payment {a:?}"), clear);
    assert_eq!(g.runner.tags, 0);
    assert!(has(&g.rig, target));
}

#[test]
fn prevented_damage_cannot_be_spent_in_place_of_ending_the_run() {
    for print in ["semak_samun", "wotan", "fairchild"] {
        let (mut g, ice) = setup(print, 3);
        if print == "semak_samun" {
            put(&mut g, "guru_davinder", "");
        } else {
            g.runner_state.prevent_damage = true;
        }
        let last = run::live_subroutines(&g, g.piece(ice).unwrap()).count() - 1;
        row(&mut g, ice, last, |_, a| panic!("unpayable {print} {a:?}"));
        assert!(ended(&g));
        assert_eq!(g.runner.hand.len(), 3);
        assert_eq!(g.runner.core, 0);
    }
}

#[test]
fn optional_rez_instructions_can_be_declined_with_eligible_targets() {
    for print in [
        "ablative_barrier",
        "anemone",
        "bumi_1_0",
        "hafrun",
        "hakarl_1_0",
        "klevetnik",
        "stavka",
        "unsmiling_tsarevna",
    ] {
        let mut g = table();
        let ice = put(&mut g, print, "hq");
        let other = rez(&mut g, "ice_wall", "rd");
        let pay = add(&mut g, "ice_wall");
        let grip = add(&mut g, "sure_gamble");
        add(&mut g, "diesel");
        let resource = put(&mut g, "daily_casts", "");
        let trojan = put(&mut g, "botulus", "");
        g.runner.points = 3;
        encounter(&mut g, ice);
        g.rez(ice, 0).unwrap();
        let mut asked = false;
        play(&mut g, |_, a| {
            if asked {
                return None;
            }
            asked = true;
            Some(decline(a).unwrap_or_else(|| panic!("{print} {a:?}")))
        });
        assert!(asked && g.piece(ice).unwrap().rezzed, "{print}");
        assert!(has(&g.server("rd").unwrap().ice, other) && g.piece(other).unwrap().rezzed);
        assert!(has(&g.corp.hand, pay) && has(&g.runner.hand, grip));
        assert!(has(&g.rig, trojan));
        assert!(!g.suppressed(resource));
        assert_eq!(g.runner.credits, 30);
        let r = g.run.as_ref().unwrap();
        assert!(
            !r.run_effects()
                .printed_limits
                .iter()
                .any(|(target, _)| *target == ice)
        );
        assert!(r.break_lock(trojan).is_none());
        assert!(g.blocked_breaks.is_empty());
        if print == "stavka" {
            assert_eq!(
                run::strength(&g, ice),
                g.piece(ice).unwrap().id.card().strength
            );
        }
    }
}

#[test]
fn wave_distinguishes_declining_searching_and_taking_the_ice() {
    for choice in ["decline", "shuffle", "take"] {
        let mut g = table();
        let ice = put(&mut g, "wave", "hq");
        let target = zone(&mut g, "ice_wall", "deck");
        let original = ids(&g.corp.deck);
        encounter(&mut g, ice);
        g.rez(ice, 0).unwrap();
        play(&mut g, |_, a| {
            if a.contains(&Action::Answer(false)) && a.contains(&Action::Answer(true)) {
                return Some(Action::Answer(choice != "decline"));
            }
            if choice == "shuffle" {
                return decline(a);
            }
            pick(a, target)
        });
        assert_eq!(has(&g.corp.hand, target), choice == "take");
        assert_eq!(has(&g.corp.deck, target), choice != "take");
        let deck = ids(&g.corp.deck);
        if choice == "decline" {
            assert_eq!(deck, original);
        } else {
            assert_ne!(
                deck.into_iter()
                    .filter(|p| *p != target)
                    .collect::<Vec<_>>(),
                original[1..]
            );
        }
    }
}

#[test]
fn each_subtype_combination_expires_when_the_copy_derezzes() {
    for print in ["chimera", "lycian_multi_munition"] {
        let mut g = table();
        let ice = put(&mut g, print, "hq");
        for mask in 1u8..=7 {
            if print == "chimera" && !mask.is_power_of_two() {
                continue;
            }
            g.rez(ice, 0).unwrap();
            play(&mut g, |_, _| {
                Some(Action::CorpChoice(Order::GainTypes(mask)))
            });
            let types = ["barrier", "sentry", "code gate"];
            for (i, kind) in types.iter().enumerate() {
                assert_eq!(
                    g.ice_has_type(g.piece(ice).unwrap(), kind),
                    mask & (1 << i) != 0
                );
            }
            g.trigger(ice, Event::TurnEnded).unwrap();
            play(&mut g, |_, _| None);
            assert!(!g.piece(ice).unwrap().rezzed);
            for kind in types {
                assert!(!g.ice_has_type(g.piece(ice).unwrap(), kind));
            }
        }
    }
}

#[test]
fn draco_may_spend_any_remaining_credits_on_power() {
    for n in 0..=5 {
        let mut g = table();
        let ice = put(&mut g, "draco", "hq");
        g.corp.credits = 6;
        let cost = g.discounted_rez_cost(g.piece(ice).unwrap(), 0).unwrap();
        g.begin_rez(ice, cost).unwrap();
        play(&mut g, |_, a| {
            assert_eq!(a.len(), 6);
            Some(Action::CorpChoice(Order::Amount(n)))
        });
        assert_eq!(g.corp.credits, 5 - n);
        assert_eq!(g.piece(ice).unwrap().power as i16, n);
        assert_eq!(run::strength(&g, ice).unwrap(), n);
    }
}

#[test]
fn publicity_remains_an_option_when_a_real_tag_could_be_removed() {
    for print in ["piranhas", "valentao"] {
        let mut g = table();
        let ice = put(&mut g, print, "hq");
        g.runner.tags = 1;
        let cost = g.discounted_rez_cost(g.piece(ice).unwrap(), 0).unwrap();
        g.begin_rez(ice, cost).unwrap();
        play(&mut g, |_, _| Some(Action::Answer(true)));
        assert!(g.piece(ice).unwrap().rezzed);
        assert_eq!(g.bad_pub, 1);
        assert_eq!(g.runner.tags, 1);
        assert_eq!(g.corp.credits, 25);
    }
}

#[test]
fn optional_advancement_on_encounter_respects_target_cost_and_threshold() {
    for print in [
        "matrix_analyzer",
        "vasilisa",
        "oduduwa",
        "syailendra",
        "mestnichestvo",
    ] {
        for accept in [false, true] {
            let mut g = table();
            let ice = rez(&mut g, print, "hq");
            let target = put(&mut g, "ice_wall", "rd");
            g.piece_mut(ice).unwrap().advancement = 3;
            let before = g.corp.credits;
            through(
                &mut g,
                |_, a| {
                    if accept {
                        pick(a, target).or(Some(Action::Answer(true)))
                    } else {
                        decline(a)
                    }
                },
                clear,
            );
            assert_eq!(
                g.piece(ice).unwrap().advancement,
                match print {
                    "oduduwa" => 4,
                    "mestnichestvo" if accept => 2,
                    _ => 3,
                },
                "{print}"
            );
            assert_eq!(
                g.piece(target).unwrap().advancement,
                match print {
                    "oduduwa" if accept => 4,
                    "mestnichestvo" => 0,
                    _ => i16::from(accept),
                },
                "{print}"
            );
            assert_eq!(
                g.corp.credits,
                before - i16::from(accept && matches!(print, "vasilisa" | "matrix_analyzer"))
            );
            assert_eq!(
                g.runner.credits,
                if accept && print == "mestnichestvo" {
                    27
                } else {
                    30
                }
            );
        }
    }
}

#[test]
fn satellite_grid_cannot_pay_the_mestnichestvo_advance_cost() {
    for n in [0, 1] {
        let mut g = table();
        let ice = rez(&mut g, "mestnichestvo", "hq");
        rez(&mut g, "satellite_grid", "hq");
        g.piece_mut(ice).unwrap().advancement = n;
        let mut offered = false;
        through(
            &mut g,
            |_, actions| {
                let yes = Action::Answer(true);
                if actions.contains(&yes) {
                    offered = true;
                    Some(yes)
                } else {
                    None
                }
            },
            clear,
        );
        assert_eq!(offered, n > 0);
        assert_eq!(g.runner.credits, 30 - 3 * n);
        let card = g.piece(ice).unwrap();
        assert_eq!(card.advancement, 0);
        assert_eq!(g.advancement(card), 1);
    }
}

#[test]
fn encounter_costs_resolve_before_the_first_printed_instruction() {
    use Choice::{AcceptTag, EndRun, Pay, Resolve, Spend};
    use trace7_cards::ice::Penalty;
    for (print, mode, tags, clicks, cost, end) in [
        ("data_raven", EndRun, 0, 0, 0, true),
        ("data_raven", AcceptTag(1), 1, 0, 0, false),
        ("data_ward", Pay(3), 0, 0, 3, false),
        ("data_ward", Resolve(Penalty::Tag), 1, 0, 0, false),
        ("jaguarundi", Spend(1), 0, 1, 0, false),
        ("jaguarundi", Resolve(Penalty::Tag), 1, 0, 0, false),
        ("troll", Spend(1), 0, 1, 0, false),
        ("troll", Resolve(Penalty::EndRun), 0, 0, 0, true),
    ] {
        let mut g = table();
        rez(&mut g, print, "hq");
        g.runner.points = 4;
        through(
            &mut g,
            |g, a| bids(g, a, 0, 0).or(Some(Action::Encounter(mode))),
            clear,
        );
        assert_eq!(ended(&g), end, "{print} {mode:?}");
        assert_eq!(g.runner.tags, tags, "{print} {mode:?}");
        assert_eq!(g.runner.clicks, 4 - clicks);
        assert_eq!(g.runner.credits, 30 - cost);
    }
}

#[test]
fn declining_authenticator_keeps_the_tag_off_and_both_rows_fire() {
    let mut g = table();
    rez(&mut g, "authenticator", "hq");
    let before = g.corp.credits;
    through(&mut g, |_, a| decline(a), |_| {});
    assert_eq!(g.runner.tags, 0);
    assert_eq!(g.corp.credits, before + 2);
    assert!(ended(&g));
}

#[test]
fn saisentan_only_adds_damage_if_the_first_hit_trashes_the_named_type() {
    for (kind, print) in types() {
        for matching in [true, false] {
            let mut g = table();
            rez(&mut g, "saisentan", "hq");
            let held = if matching {
                print
            } else if kind == Kind::Event {
                "corroder"
            } else {
                "sure_gamble"
            };
            for _ in 0..7 {
                add(&mut g, held);
            }
            through(&mut g, |_, a| name(a, kind), |_| {});
            assert_eq!(g.runner.hand.len(), if matching { 1 } else { 4 });
            assert!(!ended(&g));
        }
    }
}

#[test]
fn engram_flush_can_skip_one_matching_reveal_then_trash_the_next() {
    for (kind, print) in types() {
        let mut g = table();
        rez(&mut g, "engram_flush", "hq");
        let chosen = add(&mut g, print);
        let other = add(
            &mut g,
            if kind == Kind::Event {
                "corroder"
            } else {
                "sure_gamble"
            },
        );
        let mut reveals = 0;
        through(
            &mut g,
            |_, a| {
                if let Some(action) = name(a, kind) {
                    return Some(action);
                }
                pick(a, chosen)?;
                assert_eq!(a.len(), 2);
                reveals += 1;
                if reveals == 1 {
                    decline(a)
                } else {
                    pick(a, chosen)
                }
            },
            |_| {},
        );
        assert_eq!(reveals, 2);
        assert!(has(&g.runner.discard, chosen));
        assert!(has(&g.runner.hand, other));
    }
}

#[test]
fn peeping_tom_collects_one_toll_per_matching_card() {
    for (kind, print) in types() {
        let mut g = table();
        rez(&mut g, "peeping_tom", "hq");
        add(&mut g, print);
        add(&mut g, print);
        add(
            &mut g,
            if kind == Kind::Event {
                "corroder"
            } else {
                "sure_gamble"
            },
        );
        let mut tolls = 0;
        through(
            &mut g,
            |_, a| {
                if let Some(action) = name(a, kind) {
                    return Some(action);
                }
                if a.contains(&Action::Answer(false)) {
                    tolls += 1;
                    return Some(Action::Answer(tolls == 1));
                }
                None
            },
            |_| {},
        );
        assert_eq!(tolls, 2);
        assert!(ended(&g));
        assert_eq!(g.runner.tags, 1);
        assert_eq!(g.runner.hand.len(), 3);
    }
}

#[test]
fn grail_only_adds_the_revealed_rows_and_leaves_the_sources_in_hq() {
    for print in ["galahad", "merlin", "lancelot"] {
        for n in 0..=2 {
            let mut g = table();
            rez(&mut g, print, "hq");
            let choices = [add(&mut g, "merlin"), add(&mut g, "lancelot")];
            let excluded = add(&mut g, "ice_wall");
            let program = put(&mut g, "corroder", "");
            for _ in 0..3 {
                add(&mut g, "sure_gamble");
            }
            through(
                &mut g,
                |_, a| {
                    assert!(pick(a, excluded).is_none());
                    choices[..n]
                        .iter()
                        .find_map(|id| pick(a, *id))
                        .or_else(|| decline(a))
                },
                |g| {
                    let rows = &mut g.run.as_mut().unwrap().subs;
                    assert_eq!(rows.len(), n + 1);
                    rows[0].broken = true;
                },
            );
            assert_eq!(g.runner.hand.len(), if n > 0 { 1 } else { 3 });
            assert_eq!(has(&g.runner.discard, program), n == 2);
            assert_eq!(has(&g.rig, program), n != 2);
            assert!(choices.iter().all(|id| has(&g.corp.hand, *id)));
            assert!(!ended(&g));
        }
    }
}

#[test]
fn anvil_remains_breakable_if_the_corp_keeps_its_other_ice() {
    let mut g = table();
    let ice = rez(&mut g, "anvil", "hq");
    let other = rez(&mut g, "ice_wall", "rd");
    let mut asked = false;
    through(
        &mut g,
        |_, a| {
            asked = true;
            decline(a)
        },
        |g| {
            assert!(
                !g.run
                    .as_ref()
                    .unwrap()
                    .run_effects()
                    .printed_limits
                    .iter()
                    .any(|(uid, _)| *uid == ice)
            );
            clear(g)
        },
    );
    assert!(asked);
    assert!(has(&g.server("rd").unwrap().ice, other));
    assert!(!ended(&g));
}

#[test]
fn konjin_can_win_and_decline_the_encounter_after_both_payments() {
    let mut g = table();
    rez(&mut g, "konjin", "hq");
    rez(&mut g, "tollbooth", "rd");
    let before = g.corp.credits;
    let mut asked = false;
    through(
        &mut g,
        |g, a| {
            bids(g, a, 2, 1).or_else(|| {
                asked = true;
                decline(a)
            })
        },
        clear,
    );
    assert!(asked);
    assert_eq!(g.runner.credits, 29);
    assert_eq!(g.corp.credits, before - 2);
    assert!(!ended(&g));
}

pub(super) fn ability(g: &mut Game, uid: Uid) {
    let menu = g.actions();
    let action = menu
        .iter()
        .find(|a| matches!(a,Action::Ability{uid:card,..} if *card==uid))
        .unwrap_or_else(|| panic!("no ability on {uid} among {menu:?}"))
        .clone();
    g.apply(action).unwrap();
}

#[test]
fn mic_trashes_itself_when_the_runner_refuses_to_spend_a_click() {
    let mut g = table();
    let ice = rez(&mut g, "m_i_c", "hq");
    begin(&mut g, "hq");
    advance_until(
        &mut g,
        |g| at(g, Window::ApproachIce) && g.side == Corp,
        |_, _| None,
    );
    ability(&mut g, ice);
    play(&mut g, |_, _| {
        Some(Action::Encounter(Choice::Resolve(
            trace7_cards::ice::Penalty::EndRun,
        )))
    });
    assert!(has(&g.corp.discard, ice));
    assert!(ended(&g));
    assert_eq!(g.runner.clicks, 4);
}

#[test]
fn passing_tatu_bola_or_thimblerig_can_leave_the_original_positions_unchanged() {
    for print in ["tatu_bola", "thimblerig"] {
        let mut g = table();
        let ice = rez(&mut g, print, "hq");
        let other = if print == "thimblerig" {
            rez(&mut g, "ice_wall", "rd")
        } else {
            add(&mut g, "ice_wall")
        };
        let before = g.corp.credits;
        let mut asked = false;
        through(
            &mut g,
            |_, a| {
                assert!(pick(a, other).is_some(), "{print} {a:?}");
                asked = true;
                decline(a)
            },
            clear,
        );
        assert!(asked && g.piece(ice).unwrap().rezzed);
        assert_eq!(g.corp.credits, before);
        assert!(has(&g.server("hq").unwrap().ice, ice));
        if print == "thimblerig" {
            assert!(has(&g.server("rd").unwrap().ice, other));
        } else {
            assert!(has(&g.corp.hand, other));
        }
    }
}

pub(super) fn complete(
    g: &mut Game,
    site: &str,
    answer: impl FnMut(&Game, &[Action]) -> Option<Action>,
) {
    begin(g, site);
    advance_until(g, |_| false, answer)
}

#[test]
fn tributary_can_only_offer_its_first_move_once_per_turn() {
    let mut g = table();
    let ice = rez(&mut g, "tributary", "rd");
    let mut asked = 0;
    for _ in 0..2 {
        complete(&mut g, "hq", |g, a| {
            if g.side == Corp && g.prompt.is_some_and(|p| p.source == ice) {
                asked += 1;
                return decline(a);
            }
            None
        });
        assert!(has(&g.server("rd").unwrap().ice, ice));
    }
    assert_eq!(asked, 1);
}

#[test]
fn declining_archangel_skips_the_trace_and_leaves_the_accessed_copy_in_place() {
    let mut g = table();
    let ice = zone(&mut g, "archangel", "deck");
    let target = put(&mut g, "corroder", "");
    let mut asked = false;
    complete(&mut g, "rd", |g, a| {
        assert!(!a.contains(&Action::Bid(0)));
        if g.side == Corp && g.prompt.is_some_and(|p| p.source == ice) {
            asked = true;
            return decline(a);
        }
        None
    });
    assert!(asked);
    assert_eq!(g.corp.credits, 30);
    assert!(has(&g.corp.deck, ice));
    assert!(has(&g.rig, target));
}

#[test]
fn access_resumes_after_forced_encounters_and_allows_paying_the_trash_cost() {
    for (print, cost) in [("sapper", 2), ("herald", 1), ("chrysalis", 1)] {
        let mut g = table();
        let ice = zone(&mut g, print, "deck");
        let tool = put(&mut g, "corroder", "");
        for _ in 0..2 {
            add(&mut g, "sure_gamble");
        }
        complete(&mut g, "rd", |_, a| {
            a.iter()
                .find(|a| matches!(a, Action::Encounter(Choice::Trash(_))))
                .cloned()
        });
        assert!(has(&g.corp.discard, ice), "{print}");
        assert_eq!(g.runner.credits, 30 - cost);
        assert_eq!(has(&g.runner.discard, tool), print == "sapper");
        assert_eq!(has(&g.rig, tool), print != "sapper");
        assert_eq!(
            g.runner.hand.len(),
            if print == "chrysalis" { 0 } else { 2 }
        );
        assert_eq!(g.corp.credits, if print == "herald" { 32 } else { 30 });
    }
}

#[test]
fn formicary_can_stay_unrezzed_on_its_original_server() {
    let mut g = table();
    let ice = put(&mut g, "formicary", "rd");
    let mut asked = false;
    complete(&mut g, "hq", |g, a| {
        if g.side == Corp && g.prompt.is_some_and(|p| p.source == ice) {
            asked = true;
            return decline(a);
        }
        None
    });
    assert!(asked);
    assert!(has(&g.server("rd").unwrap().ice, ice));
    assert!(!g.piece(ice).unwrap().rezzed);
    assert_eq!(g.corp.credits, 30);
}

pub(super) fn as_corp(g: &mut Game) {
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Action;
}

#[test]
fn descent_can_remain_installed_with_counters_and_hosted_program_intact() {
    let mut g = table();
    let ice = rez(&mut g, "descent", "hq");
    let trojan = put(&mut g, "botulus", "");
    g.piece_mut(ice).unwrap().advancement = 1;
    as_corp(&mut g);
    g.trigger(ice, Event::TurnStarted).unwrap();
    let mut asked = false;
    play(&mut g, |_, a| {
        asked = true;
        decline(a)
    });
    assert!(asked);
    assert!(has(&g.server("hq").unwrap().ice, ice));
    assert_eq!(g.piece(ice).unwrap().advancement, 1);
    assert!(has(&g.rig, trojan));
    assert_eq!(g.piece(trojan).unwrap().host, Some(ice));
}

#[test]
fn descent_skips_an_empty_offer_and_shuffles_only_after_moving_an_agenda() {
    for with_agenda in [false, true] {
        let mut g = table();
        let ice = add(&mut g, "descent");
        let agenda = with_agenda.then(|| zone(&mut g, "offworld_office", "discard"));
        let draw = g.corp.deck[0].uid;
        let cursor = g.random_index;
        as_corp(&mut g);
        g.begin_recording();
        ability(&mut g, ice);
        assert!(has(&g.corp.hand, draw));
        if let Some(uid) = agenda {
            assert!(g.actions().contains(&Action::Answer(false)));
            g = super::super::ice_rows::restore(&g);
            g.begin_recording();
            g.apply(Action::Select(uid)).unwrap();
            assert!(has(&g.corp.deck, uid));
        }
        assert!(!g.actions().contains(&Action::Answer(false)));
        assert_eq!(g.random_index > cursor, with_agenda);
        let shuffles = g
            .activity()
            .events
            .iter()
            .filter(|event| matches!(event.fact, crate::Occurrence::Shuffled { side: Corp, .. }))
            .count();
        assert_eq!(shuffles, usize::from(with_agenda));
    }
}

#[test]
fn expending_descent_draws_even_when_both_agendas_stay_in_place() {
    let mut g = table();
    let ice = add(&mut g, "descent");
    let draw = g.corp.deck[0].uid;
    let a = add(&mut g, "project_atlas");
    let b = zone(&mut g, "offworld_office", "discard");
    as_corp(&mut g);
    ability(&mut g, ice);
    play(&mut g, |_, a| decline(a));
    assert!(has(&g.corp.discard, ice));
    assert_eq!(g.corp.credits, 29);
    assert_eq!(g.corp.clicks, 3);
    assert!(has(&g.corp.hand, draw) && has(&g.corp.hand, a));
    assert!(has(&g.corp.discard, b));
}

#[test]
fn agenda_returns_prepend_in_selection_order_before_one_shuffle() {
    let mut g = table();
    let ice = add(&mut g, "descent");
    let a = add(&mut g, "project_atlas");
    let b = zone(&mut g, "offworld_office", "discard");
    as_corp(&mut g);
    ability(&mut g, ice);
    let cursor = g.random_index;
    let old = g.corp.deck[0].uid;
    let handle = g.piece(a).unwrap().handle;
    g.apply(Action::Select(a)).unwrap();
    assert_eq!((g.corp.deck[0].uid, g.corp.deck[1].uid), (a, old));
    assert_ne!(g.corp.deck[0].handle, handle);
    assert!(!g.corp.deck[0].faceup);
    assert_eq!(g.random_index, cursor);
    let mut restored = super::super::ice_rows::restore(&g);
    for pos in [&mut g, &mut restored] {
        assert!(!pos.actions().contains(&Action::Select(a)));
        pos.apply(Action::Select(b)).unwrap();
        assert!(pos.random_index > cursor);
        assert!(has(&pos.corp.deck, a) && has(&pos.corp.deck, b));
    }
    assert_eq!(g.random_index, restored.random_index);
    assert!(
        g.corp
            .deck
            .iter()
            .map(|p| p.uid)
            .eq(restored.corp.deck.iter().map(|p| p.uid))
    );
}

#[test]
fn tocsin_skips_an_empty_stage_but_only_shuffles_after_both_searches() {
    for print in ["archer", "rainbow"] {
        let mut g = table();
        let ice = add(&mut g, "tocsin");
        let hit = zone(&mut g, print, "deck");
        as_corp(&mut g);
        let before = g.random_index;
        ability(&mut g, ice);
        // Archer is offered at the second stage. Taking Rainbow at the
        // first stage removes the only Sentry from the second search.
        assert_eq!(g.actions(), [Action::Select(hit), Action::Answer(false)]);
        assert_eq!(g.random_index, before);
        let mut g = super::super::ice_rows::restore(&g);
        g.begin_recording();
        g.apply(Action::Select(hit)).unwrap();
        assert!(g.prompt.is_none());
        assert!(has(&g.corp.hand, hit));
        assert_eq!(
            g.activity()
                .events
                .iter()
                .filter(|e| matches!(e.fact, crate::Occurrence::Shuffled { side: Corp, .. }))
                .count(),
            1
        );
    }
}

#[test]
fn expending_tocsin_allows_skipping_either_type_independently() {
    for mask in 0..4 {
        let mut g = table();
        let ice = add(&mut g, "tocsin");
        let barrier = zone(&mut g, "ice_wall", "deck");
        let sentry = zone(&mut g, "archer", "deck");
        as_corp(&mut g);
        ability(&mut g, ice);
        play(&mut g, |_, a| {
            if mask & 1 != 0 && pick(a, barrier).is_some() {
                return pick(a, barrier);
            }
            if mask & 2 != 0 && pick(a, sentry).is_some() {
                return pick(a, sentry);
            }
            decline(a)
        });
        assert!(has(&g.corp.discard, ice));
        assert_eq!(g.corp.credits, 29);
        assert_eq!(g.corp.clicks, 3);
        for (uid, bit) in [(barrier, 1), (sentry, 2)] {
            assert_eq!(has(&g.corp.hand, uid), mask & bit != 0);
            assert_eq!(has(&g.corp.deck, uid), mask & bit == 0);
        }
    }
}

#[test]
fn slot_machine_bottoms_one_before_counting_the_three_possible_matches() {
    for n in 1..=3 {
        let mut g = table();
        let ice = rez(&mut g, "slot_machine", "hq");
        let target = put(&mut g, "kati_jones", "");
        let before = g.corp.credits;
        zone(
            &mut g,
            if n == 3 { "dirty_laundry" } else { "corroder" },
            "deck",
        );
        zone(&mut g, if n >= 2 { "diesel" } else { "desperado" }, "deck");
        zone(&mut g, "sure_gamble", "deck");
        let removed = zone(&mut g, "corroder", "deck");
        through(
            &mut g,
            |_, a| {
                if pick(a, target).is_some() {
                    assert!(pick(a, ice).is_some());
                    return pick(a, target);
                }
                pick(a, removed)
            },
            |_| {},
        );
        assert_eq!(g.runner.deck.last().unwrap().uid, removed);
        assert_eq!(g.runner.credits, 27);
        assert_eq!(g.corp.credits, before + if n >= 2 { 3 } else { 0 });
        assert_eq!(
            g.piece(target).unwrap().advancement,
            if n == 3 { 3 } else { 0 }
        );
        assert!(!ended(&g));
    }
}

#[test]
fn publicly_naming_nonmatching_types_never_selects_a_runner_card() {
    for print in ["engram_flush", "peeping_tom", "saisentan"] {
        for kind in [
            Kind::Agenda,
            Kind::Asset,
            Kind::Ice,
            Kind::Operation,
            Kind::Upgrade,
            Kind::Identity,
        ] {
            let mut g = table();
            let ice = rez(&mut g, print, "hq");
            for _ in 0..6 {
                add(&mut g, "sure_gamble");
            }
            g.begin_recording();
            through(&mut g, |_, a| name(a, kind), |_| {});
            assert!(g.activity().events.iter().any(
                |e| matches!(e.fact,crate::Occurrence::TypeChosen(k) if k==kind)
                    && matches!(e.origin.cause,crate::Cause::Card(card) if card.uid==ice)
            ));
            assert_eq!(
                g.runner.hand.len(),
                if print == "saisentan" { 3 } else { 6 }
            );
            assert_eq!(g.runner.tags, 0);
            assert!(!ended(&g));
        }
    }
}

#[test]
fn miraju_derezzes_after_redirecting_both_jack_out_answers() {
    for leave in [true, false] {
        let mut g = table();
        let ice = rez(&mut g, "miraju", "hq");
        through(
            &mut g,
            |_, a| {
                if a.contains(&Action::Answer(leave)) {
                    Some(Action::Answer(leave))
                } else {
                    None
                }
            },
            clear,
        );
        if let Some(r) = &g.run {
            assert_eq!(r.server, "archives");
        }
        assert_eq!(ended(&g), leave);
        assert!(!g.piece(ice).unwrap().rezzed);
    }
}

#[test]
fn builder_spends_a_click_and_keeps_counters_on_the_outermost_slot() {
    for dest in ["archives", "rd", "hq"] {
        let mut g = table();
        let ice = rez(&mut g, "builder", "hq");
        let other = put(&mut g, "ice_wall", dest);
        g.piece_mut(ice).unwrap().advancement = 2;
        as_corp(&mut g);
        ability(&mut g, ice);
        play(&mut g, |_, a| server(a, dest));
        assert_eq!(ids(&g.server(dest).unwrap().ice), [other, ice]);
        assert_eq!(g.piece(ice).unwrap().advancement, 2);
        assert_eq!(g.corp.clicks, 3);
    }
}

#[test]
fn advancement_choices_can_pick_either_seats_normally_ineligible_target() {
    for print in ["akhet", "slot_machine", "clairvoyant_monitor"] {
        for runner in [true, false] {
            let mut g = table();
            rez(&mut g, print, "hq");
            let rig = put(&mut g, "corroder", "");
            let root = put(&mut g, "crisium_grid", "rd");
            through(
                &mut g,
                |g, a| bids(g, a, 1, 0).or_else(|| pick(a, if runner { rig } else { root })),
                |_| {},
            );
            let n = if print == "slot_machine" { 3 } else { 1 };
            assert_eq!(
                g.piece(rig).unwrap().advancement,
                if runner { n } else { 0 }
            );
            assert_eq!(
                g.piece(root).unwrap().advancement,
                if runner { 0 } else { n }
            );
            assert!(!g.piece(root).unwrap().rezzed);
        }
    }
}

#[test]
fn crick_and_ablative_barrier_charge_for_outer_ice_but_not_root_slots() {
    for print in ["crick", "ablative_barrier"] {
        for origin in ["hand", "discard"] {
            if origin == "hand" && print == "crick" {
                continue;
            }
            for outer in [true, false] {
                let mut g = table();
                let ice = if print == "crick" {
                    rez(&mut g, print, "hq")
                } else {
                    put(&mut g, print, "hq")
                };
                let inner = put(&mut g, "palisade", "rd");
                let wall = zone(&mut g, "ice_wall", origin);
                let upgrade = zone(&mut g, "crisium_grid", origin);
                let agenda = add(&mut g, "project_atlas");
                let (target, other) = if outer {
                    (wall, upgrade)
                } else {
                    (upgrade, wall)
                };
                let before = g.corp.credits;
                g.runner.points = 3;
                encounter(&mut g, ice);
                if print == "crick" {
                    fire(&mut g, ice, 0);
                } else {
                    g.rez(ice, 0).unwrap();
                }
                play(&mut g, |_, a| {
                    assert!(pick(a, agenda).is_none());
                    pick(a, target).or_else(|| server(a, "rd"))
                });
                let site = g.server("rd").unwrap();
                assert_eq!(
                    ids(&site.ice),
                    if outer {
                        vec![inner, wall]
                    } else {
                        vec![inner]
                    },
                    "{print} {origin} {outer}"
                );
                assert_eq!(ids(&site.root), if outer { vec![] } else { vec![upgrade] });
                assert_eq!(g.corp.credits, before - i16::from(outer));
                assert!(has(
                    if origin == "hand" {
                        &g.corp.hand
                    } else {
                        &g.corp.discard
                    },
                    other
                ));
                assert!(has(&g.corp.hand, agenda));
            }
        }
    }
}

#[test]
fn archer_charges_only_the_chosen_agenda_and_its_points() {
    let mut g = table();
    let ice = put(&mut g, "archer", "hq");
    let [small, large] = ["hostile_takeover", "project_atlas"].map(|print| {
        let uid = add(&mut g, print);
        let card = g.take(uid).unwrap();
        g.add_to_score_area(card, Corp, false).unwrap();
        uid
    });
    let before = g.corp.credits;
    let price = g.discounted_rez_cost(g.piece(ice).unwrap(), 0).unwrap();
    g.begin_rez(ice, price).unwrap();
    play(&mut g, |_, a| pick(a, small));
    assert!(g.piece(ice).unwrap().rezzed);
    assert_eq!(ids(&g.corp.scored), [large]);
    assert_eq!(g.corp.points, 2);
    assert_eq!(g.corp.credits, before - 4);
}

#[test]
fn bloop_can_derez_a_distant_harmonic_leaving_the_local_copy_active() {
    let mut g = table();
    let local = rez(&mut g, "echo", "hq");
    let distant = rez(&mut g, "pulse", "rd");
    let ice = put(&mut g, "bloop", "hq");
    let price = g.discounted_rez_cost(g.piece(ice).unwrap(), 0).unwrap();
    g.begin_rez(ice, price).unwrap();
    play(&mut g, |_, a| pick(a, distant));
    assert!(g.piece(ice).unwrap().rezzed && g.piece(local).unwrap().rezzed);
    assert!(!g.piece(distant).unwrap().rezzed);
    assert!(has(&g.server("rd").unwrap().ice, distant));
}

// Adjacent auditIceChoices scenarios that require a complete encounter.
#[test]
fn either_hudson_row_limits_the_actual_interface_breach_to_one_access() {
    for i in [0, 1] {
        let mut g = table();
        let ice = rez(&mut g, "hudson_1_0", "rd");
        put(&mut g, "r_d_interface", "");
        let second = zone(&mut g, "project_atlas", "deck");
        let first = zone(&mut g, "project_atlas", "deck");
        begin(&mut g, "rd");
        advance_until(&mut g, |g| at(g, Window::EncounterIce), |_, _| None);
        let subs = &mut g.run.as_mut().unwrap().subs;
        assert_eq!(subs.len(), 2);
        subs[1 - i].broken = true;
        advance_until(
            &mut g,
            |_| false,
            |_, a| {
                a.iter()
                    .find(|a| matches!(a, Action::Encounter(Choice::Steal)))
                    .cloned()
            },
        );
        assert!(has(&g.runner.scored, first));
        assert!(has(&g.corp.deck, second));
        assert!(g.piece(ice).unwrap().rezzed);
    }
}

#[test]
fn the_duplicate_saisentan_arrow_adds_a_single_hit_without_recursion() {
    let mut g = table();
    let ice = rez(&mut g, "saisentan", "hq");
    rez(&mut g, "tl_dr", "hq");
    let program = add(&mut g, "corroder");
    for _ in 0..5 {
        add(&mut g, "sure_gamble");
    }
    begin(&mut g, "hq");
    advance_until(
        &mut g,
        |g| at(g, Window::EncounterIce) && g.run.as_ref().unwrap().ice == Some(ice),
        |_, a| name(a, Kind::Event),
    );
    let rows = &mut g.run.as_mut().unwrap().subs;
    assert_eq!(rows.len(), 6);
    for (i, row) in rows.iter_mut().enumerate() {
        row.broken = i != 1;
    }
    advance_until(&mut g, |g| at(g, Window::Movement), |_, _| None);
    assert!(has(&g.runner.hand, program));
    assert_eq!(g.runner.hand.len(), 4);
}

#[test]
fn assigned_replacement_damage_still_comes_from_the_named_ice() {
    let mut g = table();
    let ice = rez(&mut g, "saisentan", "hq");
    put(&mut g, "tsakhia_bankhar_gantulga", "");
    for _ in 0..7 {
        add(&mut g, "sure_gamble");
    }
    g.begin_turn(Runner).unwrap();
    g.settle().unwrap();
    let assign = Action::Runner(crate::runner::Choice::Assign(Some("hq".into())));
    for _ in 0..6 {
        if g.phase == Phase::Action {
            break;
        }
        let menu = g.actions();
        let action = if menu.contains(&assign) {
            assign.clone()
        } else {
            Action::Continue
        };
        assert!(menu.contains(&action), "{menu:?}");
        g.apply(action).unwrap();
    }
    assert_eq!(g.phase, Phase::Action);
    assert_eq!(g.runner_state.turn_effects.assignments[0].site, "hq");
    let mut g = super::super::ice_rows::restore(&g);
    g.begin_recording();
    through(&mut g, |_, a| name(a, Kind::Event), |_| {});
    assert_eq!(g.runner.hand.len(), 1);
    let hits: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter(|e| matches!(e.fact, crate::Occurrence::Damage { .. }))
        .collect();
    assert_eq!(hits.len(), 6);
    for pair in hits.chunks_exact(2) {
        assert!(matches!(pair[0].origin.cause, crate::Cause::Subroutine(card) if card.uid == ice));
        assert_eq!(pair[1].parent, Some(pair[0].id));
        assert_eq!(pair[1].origin.invocation, pair[0].origin.invocation);
    }
}

#[test]
fn a_granted_core_hit_cannot_trigger_the_matching_net_bonus() {
    let mut g = table();
    let ice = rez(&mut g, "saisentan", "hq");
    for _ in 0..5 {
        add(&mut g, "sure_gamble");
    }
    begin(&mut g, "hq");
    g.run
        .as_mut()
        .unwrap()
        .run_effects_mut()
        .run_types
        .push((ice, "bioroid".to_owned()));
    let op = g.create_copy(crate::id("wetwork_refit").unwrap()).unwrap();
    g.play_card(op).unwrap();
    play(&mut g, |_, a| pick(a, ice));
    advance_until(
        &mut g,
        |g| at(g, Window::EncounterIce),
        |_, a| name(a, Kind::Event),
    );
    let rows = &mut g.run.as_mut().unwrap().subs;
    assert_eq!(rows.len(), 4);
    for row in &mut rows[1..] {
        row.broken = true;
    }
    advance_until(&mut g, |g| at(g, Window::Movement), |_, _| None);
    assert_eq!(g.runner.core, 1);
    assert_eq!(g.runner.hand.len(), 4);
}

#[test]
fn a_restored_damage_bonus_cannot_recurse_or_suppress_another_copy() {
    // tests/engine/recovery.test.ts. Pause at the second prevention window
    // so the first Saisentan's bonus is the pending effect when we restore.
    let mut g = table();
    let first = rez(&mut g, "saisentan", "hq");
    let second = rez(&mut g, "saisentan", "rd");
    put(&mut g, "caldera", "");
    for _ in 0..7 {
        add(&mut g, "sure_gamble");
    }
    g.begin_recording();
    begin(&mut g, "hq");
    advance_until(
        &mut g,
        |g| at(g, Window::EncounterIce),
        |_, a| name(a, Kind::Event),
    );
    for row in &mut g.run.as_mut().unwrap().subs[1..] {
        row.broken = true;
    }
    advance_until(&mut g, |g| g.prevention.is_some(), |_, _| None);
    g.apply(Action::Prevent(0)).unwrap();
    assert!(g.prevention.is_some());
    assert_eq!(g.runner.hand.len(), 6);
    let mut g = super::super::ice_rows::restore(&g);
    g.begin_recording();
    g.apply(Action::Prevent(0)).unwrap();
    assert_eq!(g.runner.hand.len(), 5);
    assert!(g.prevention.is_none());
    advance_until(&mut g, |g| at(g, Window::Movement), |_, _| None);
    run::grant(&mut g, second, crate::id("project_kusanagi").unwrap()).unwrap();
    run::encounter_ice(&mut g, second).unwrap();
    g.settle().unwrap();
    advance_until(
        &mut g,
        |g| at(g, Window::EncounterIce),
        |_, a| name(a, Kind::Event),
    );
    let run = g.run.as_mut().unwrap();
    assert_eq!(run.ice, Some(second));
    assert_eq!(run.subs.iter().filter(|s| s.granted).count(), 1);
    for row in &mut run.subs {
        row.broken = !row.granted;
    }
    for _ in 0..2 {
        advance_until(&mut g, |g| g.prevention.is_some(), |_, _| None);
        g.apply(Action::Prevent(0)).unwrap();
    }
    assert_eq!(g.runner.hand.len(), 3);
    assert!(g.prevention.is_none());
    let hits: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter(|e| matches!(e.fact, crate::Occurrence::Damage { .. }))
        .map(|e| match e.origin.cause {
            crate::Cause::Subroutine(ice) => ice.uid,
            _ => panic!("damage missing its subroutine source"),
        })
        .collect();
    assert_eq!(hits, [first, second, second]);
}

#[test]
fn the_matching_bonus_keeps_its_damage_parent_through_a_second_prevention_window() {
    let mut g = table();
    let ice = rez(&mut g, "saisentan", "hq");
    put(&mut g, "caldera", "");
    for _ in 0..4 {
        add(&mut g, "sure_gamble");
    }
    g.begin_recording();
    begin(&mut g, "hq");
    advance_until(
        &mut g,
        |g| at(g, Window::EncounterIce),
        |_, a| name(a, Kind::Event),
    );
    for row in &mut g.run.as_mut().unwrap().subs[1..] {
        row.broken = true;
    }
    advance_until(&mut g, |g| g.prevention.is_some(), |_, _| None);
    g.apply(Action::Prevent(0)).unwrap();
    let hit = g
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, crate::Occurrence::Damage { .. }))
        .unwrap();
    assert_eq!(g.runner.hand.len(), 3);
    assert!(g.prevention.is_some());
    for prevent in [0, 1] {
        let mut restored = super::super::ice_rows::restore(&g);
        restored.begin_recording();
        restored.apply(Action::Prevent(prevent)).unwrap();
        assert_eq!(restored.runner.hand.len(), 2 + prevent);
        assert_eq!(restored.runner.credits, 30 - prevent as i16 * 3);
        assert!(restored.prevention.is_none());
        if prevent == 0 {
            let bonus = restored
                .activity()
                .events
                .iter()
                .find(|e| matches!(e.fact, crate::Occurrence::Damage { .. }))
                .unwrap();
            assert_eq!(bonus.parent, Some(hit.id));
            assert!(
                matches!(bonus.origin.cause, crate::Cause::Subroutine(card) if card.uid == ice)
            );
        }
    }
}
