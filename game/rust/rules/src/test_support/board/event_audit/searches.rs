//! Search failure is a deliberate choice even with valid cards available.
use super::*;

#[test]
fn declining_to_find_a_valid_card_preserves_other_costs_tags_and_steals() {
    for print in [
        "special_order",
        "beta_build",
        "test_run",
        "code_siphon",
        "into_the_depths",
        "trade_in",
    ] {
        let mut b = opening();
        let hw = (print == "trade_in").then(|| install(&mut b, "grimoire", ""));
        let t = top(&mut b, if hw.is_some() { "grimoire" } else { "corroder" });
        let agenda = if print == "code_siphon" {
            top(&mut b, "project_atlas")
        } else {
            hand(&mut b, "project_atlas")
        };
        if print == "into_the_depths" {
            install(&mut b, "ice_wall", "hq");
        }
        start(&mut b, Runner);
        launch(&mut b, print);
        for _ in 0..30 {
            let options = b.offers();
            let offered = |pick: Pick<'_>| {
                options
                    .iter()
                    .enumerate()
                    .position(|(i, a)| pick.offered(&b, a, i))
            };
            if offered(Card(t)).is_some() {
                break;
            }
            let action = hw
                .and_then(|uid| offered(Card(uid)))
                .or_else(|| offered(Site("hq")))
                .or_else(|| offered(Mode("install-a-program-from-the-stack")))
                .or_else(|| offered(Answer(true)))
                .or_else(|| offered(Area(trace7_cards::selection::ProgramArea::Stack)))
                .or_else(|| offered(Number(0)))
                .or_else(|| offered(Kind("continue")))
                .or_else(|| (options.len() == 1).then_some(0))
                .unwrap_or_else(|| panic!("{print}: missing search in {options:?}"));
            b.choose_index(action, None);
        }
        assert!(
            b.offers().iter().any(|a| a["card"] == b.game.uid(t)),
            "{print}"
        );
        b.finish_script(print, &[Mode("decline")], &[Site("hq")]);
        assert!(b.game.rig.is_empty());
        assert!(has(&b.game.runner.deck, t));
        assert_eq!(b.game.runner.tags, u16::from(print == "code_siphon"));
        assert!(b.game.runner.hand.is_empty());
        if let Some(uid) = hw {
            assert!(has(&b.game.runner.discard, uid));
        }
        assert_eq!(
            b.game.runner.credits,
            30 - cost(print)
                + if hw.is_some() {
                    cost("grimoire") / 2
                } else {
                    0
                }
        );
        if matches!(print, "beta_build" | "into_the_depths") {
            assert!(has(&b.game.runner.scored, agenda));
        }
        if print == "code_siphon" {
            assert!(has(&b.game.corp.deck, agenda));
        }
    }
}

#[test]
fn declining_discounted_installs_resolves_the_correct_disposal_for_each_inspected_stack() {
    for (print, remaining) in [
        ("the_price", 7),
        ("frantic_coding", 1),
        ("eureka", 10),
        ("spark_of_inspiration", 11),
    ] {
        let mut b = runner();
        b.game.runner.deck.clear();
        for _ in 0..10 {
            top(&mut b, "sure_gamble");
        }
        let program = top(&mut b, "corroder");
        resolve(&mut b, print, &[Mode("decline")]);
        assert_eq!(b.game.runner.deck.len(), remaining, "{print}");
        assert!(has(
            if print == "spark_of_inspiration" {
                &b.game.runner.deck
            } else {
                &b.game.runner.discard
            },
            program
        ));
        assert_eq!(b.game.runner.credits, 30 - cost(print));
    }
}

#[test]
fn selecting_zero_grip_cards_does_not_prevent_the_subsequent_effects() {
    for print in [
        "illumination",
        "mass_install",
        "freelance_coding_contract",
        "fear_the_masses",
        "emergent_creativity",
    ] {
        let mut b = runner();
        let fear = print == "fear_the_masses";
        let t = hand(&mut b, if fear { print } else { "corroder" });
        let program = top(&mut b, "mimic");
        let agenda = if fear {
            hand(&mut b, "project_atlas")
        } else {
            top(&mut b, "project_atlas")
        };
        launch(&mut b, print);
        b.finish_script(print, &[Mode("decline")], &[Card(program)]);
        let searched = print == "emergent_creativity";
        assert!(has(&b.game.runner.hand, t), "{print}");
        assert_eq!(installed(&b, program), searched);
        assert_eq!(has(&b.game.runner.deck, program), !searched);
        assert_eq!(
            b.game.runner.credits,
            30 - cost(print) - if searched { cost("mimic") } else { 0 }
        );
        if fear {
            assert_eq!(b.game.corp.deck.len(), 9);
            assert!(has(&b.game.corp.hand, agenda));
        }
        if print == "illumination" {
            assert!(has(&b.game.runner.scored, agenda));
        }
    }
}

#[test]
fn deja_vu_allows_recovering_zero_or_one_virus() {
    for first in [true, false] {
        let mut b = runner();
        let a = discard(&mut b, "datasucker");
        let other = first.then(|| discard(&mut b, "imp"));
        launch(&mut b, "deja_vu");
        if first {
            answer(&mut b, Card(a));
        }
        b.finish_script("deja_vu", &[Mode("decline")], &[]);
        if let Some(imp) = other {
            assert!(has(&b.game.runner.discard, imp));
        }
        assert_eq!(has(&b.game.runner.hand, a), first);
        assert_eq!(has(&b.game.runner.discard, a), !first);
        assert_eq!(b.game.runner.hand.len(), usize::from(first));
        assert_eq!(b.game.runner.credits, 30 - cost("deja_vu"));
    }
}

#[test]
fn meeting_of_minds_can_skip_the_search_or_miss_and_reveal_the_held_connection() {
    for search in [false, true] {
        let mut b = runner();
        let t = hand(&mut b, "kati_jones");
        let u = top(&mut b, "kati_jones");
        launch(&mut b, "meeting_of_minds");
        b.finish_script(
            "meeting_of_minds",
            &[Branch(false), Answer(search)],
            &[Mode("decline"), Card(t), Mode("decline")],
        );
        assert!(has(&b.game.runner.hand, t));
        assert!(has(&b.game.runner.deck, u));
        assert_eq!(
            b.game.runner.credits,
            30 - cost("meeting_of_minds") + i16::from(search)
        );
        if search {
            assert!(reveals(&b).contains(&piece(&b, t).id));
        }
    }
}

#[test]
fn privileged_access_leaves_the_agenda_and_can_skip_either_install_at_threat_three() {
    for resource in [true, false] {
        for program in [true, false] {
            let mut b = runner();
            top(&mut b, "global_food_initiative");
            top(&mut b, "project_atlas");
            run(&mut b, "rd");
            run(&mut b, "rd");
            let r = discard(&mut b, "daily_casts");
            let t = discard(&mut b, "corroder");
            let atlas = discard(&mut b, "project_atlas");
            resolve(
                &mut b,
                "privileged_access",
                &[
                    Mode("install-a-resource"),
                    if resource { Card(r) } else { Mode("decline") },
                    if program { Card(t) } else { Mode("decline") },
                ],
            );
            assert_eq!(b.game.runner.tags, 1);
            assert!(has(&b.game.corp.discard, atlas));
            for (uid, take) in [(t, program), (r, resource)] {
                assert_eq!(installed(&b, uid), take);
                assert_eq!(has(&b.game.runner.discard, uid), !take);
            }
            assert_eq!(
                b.game.runner.credits,
                30 - cost("privileged_access") - 2 * i16::from(program) - i16::from(resource)
            );
        }
    }
}

#[test]
fn compile_can_decline_before_choosing_a_pile_and_leave_both_intact_through_turn_end() {
    let mut b = opening();
    live(&mut b, "pop_up_window", "hq");
    top(&mut b, "corroder");
    let heap = discard(&mut b, "mimic");
    let agenda = hand(&mut b, "project_atlas");
    start(&mut b, Runner);
    let stack = hand_ids(&b.game.runner.deck);
    let card = resolve(&mut b, "compile", &[Site("hq"), Decline, Mode("pay")]);
    assert!(has(&b.game.runner.scored, agenda));
    assert!(b.installs.is_empty());
    for end in [false, true] {
        if end {
            end_runner(&mut b);
        }
        assert_eq!(hand_ids(&b.game.runner.deck), stack);
        assert_eq!(hand_ids(&b.game.runner.discard), [heap, card]);
        assert!(b.game.rig.is_empty());
    }
}

#[test]
fn compile_can_decline_after_looking_but_cannot_bypass_an_ice_wall() {
    let mut b = opening();
    live(&mut b, "ice_wall", "hq");
    let t = top(&mut b, "corroder");
    start(&mut b, Runner);
    resolve(
        &mut b,
        "compile",
        &[
            Site("hq"),
            Area(trace7_cards::selection::ProgramArea::Stack),
            Mode("decline"),
        ],
    );
    assert!(has(&b.game.runner.deck, t));
    assert!(b.game.rig.is_empty());
    assert!(b.game.this_turn.successful.is_empty());
}

#[test]
fn independent_thinking_may_trash_only_one_non_directive_or_nothing() {
    for trash in [false, true] {
        let mut b = runner();
        let p = install(&mut b, "corroder", "");
        let q = install(&mut b, "daily_casts", "");
        ready(&mut b, Runner);
        launch(&mut b, "independent_thinking");
        if trash {
            answer(&mut b, Card(p));
        }
        b.finish_script("independent_thinking", &[Mode("decline")], &[]);
        assert_eq!(b.game.runner.hand.len(), usize::from(trash));
        assert_eq!(installed(&b, p), !trash);
        assert_eq!(has(&b.game.runner.discard, p), trash);
        assert!(installed(&b, q));
    }
}

#[test]
fn harmony_ar_therapy_removes_the_event_when_retrieving_nothing() {
    let mut b = runner();
    let heap = discard(&mut b, "sure_gamble");
    let event = resolve(&mut b, "harmony_ar_therapy", &[Mode("decline")]);
    assert!(has(&b.game.runner.discard, heap));
    assert!(removed(&b, event));
}

#[test]
fn game_day_spends_the_extra_click_but_cannot_draw_above_the_limit() {
    let mut b = runner();
    for _ in 0..6 {
        hand(&mut b, "sure_gamble");
    }
    resolve(&mut b, "game_day", &[]);
    assert_eq!(b.game.runner.hand.len(), 6);
    assert_eq!(b.game.runner.clicks, 2);
}

#[test]
fn declining_the_only_stack_target_keeps_it_there_during_the_successful_breach() {
    for print in ["beta_build", "compile"] {
        let mut b = opening();
        b.game.runner.deck.clear();
        let p = top(&mut b, "corroder");
        live(&mut b, "pop_up_window", "hq");
        hand(&mut b, "hedge_fund");
        start(&mut b, Runner);
        launch(&mut b, print);
        if print == "compile" {
            answer(&mut b, Site("hq"));
            until(&mut b, |b| {
                b.offers().iter().enumerate().any(|(i, row)| {
                    Area(trace7_cards::selection::ProgramArea::Stack).offered(b, row, i)
                })
            });
            answer(&mut b, Area(trace7_cards::selection::ProgramArea::Stack));
        }
        b.finish_script(
            print,
            &[Mode("decline")],
            &[Site("hq"), Mode("pay"), Access("leave")],
        );
        assert!(b.installs.is_empty());
        assert!(has(&b.game.runner.deck, p));
        assert_eq!(b.accesses, ["hq"]);
        assert_eq!(b.game.this_turn.successful.len(), 1);
    }
}

#[test]
fn failed_search_does_not_grant_an_install_or_run_and_preserves_the_prior_trash() {
    for (print, target) in [
        ("hostage", "kati_jones"),
        ("planned_assault", "legwork"),
        ("emergent_creativity", "corroder"),
    ] {
        let mut b = runner();
        b.game.runner.deck.clear();
        let p = top(&mut b, target);
        let trash = (print == "emergent_creativity").then(|| hand(&mut b, "cleaver"));
        launch(&mut b, print);
        if let Some(uid) = trash {
            answer(&mut b, Card(uid));
        }
        b.finish_script(print, &[Mode("decline")], &[]);
        assert!(has(&b.game.runner.deck, p));
        assert!(b.game.this_turn.ran.is_empty());
        assert_eq!(b.game.runner.credits, 30 - cost(print));
        if let Some(uid) = trash {
            assert!(has(&b.game.runner.discard, uid));
        }
    }
}

#[test]
fn making_an_entrance_can_reverse_the_whole_prefix_without_trashing_any_card() {
    let mut b = runner();
    let mut cards = hand_ids(&b.game.runner.deck[..6]);
    cards.reverse();
    let event = launch(&mut b, "making_an_entrance");
    let order = cards.iter().copied().map(Card).collect::<Vec<_>>();
    b.finish_script("making_an_entrance", &[Mode("decline")], &order);
    assert_eq!(hand_ids(&b.game.runner.deck[..6]), cards);
    assert_eq!(hand_ids(&b.game.runner.discard), [event]);
}
