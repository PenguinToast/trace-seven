//! Install and spending cases from tests/matches/hardwarePayments.test.ts.
use super::{
    runner_table::{Pick::*, Table},
    *,
};
use crate::{Action, Side, runner, view};

// hardwarePayments:7
#[test]
fn hosted_program_is_trashed_at_turn_end_only_if_it_spent_credits() {
    for pay in [false, true] {
        let mut t = Table::new("flame_out");
        let b = t.add("cleaver");
        t.rez("ice_wall");
        t.play();
        t.play_card(b, &[Card(t.source)]);
        assert_eq!(t.b.game.piece(b).unwrap().host, Some(t.source));
        t.run("hq", if pay { &[Kind("dynamic-ability")] } else { &[] });
        assert_eq!(t.b.game.runner.credits, t.balance - 3);
        assert_eq!(t.piece().credits, if pay { 8 } else { 9 });
        t.end_turn();
        assert_eq!(t.discarded(b), pay);
        assert_eq!(t.in_rig(b), !pay);
    }
}

// hardwarePayments:23
#[test]
fn the_loss_of_the_second_chip_trashes_the_two_memory_program_and_the_coherence_chip() {
    let mut t = Table::new("q_coherence_chip");
    let a = t.rig("netchip");
    let b = t.rig("netchip");
    let breaker = t.add("garrote");
    let event = t.add("independent_thinking");
    t.play();
    t.play_card(breaker, &[Card(a)]);
    assert_eq!(t.b.game.piece(breaker).unwrap().host, Some(a));
    assert_eq!(runner::memory(&t.b.game), 0);
    t.play_card(event, &[Card(b), Mode("decline")]);
    assert!(t.discarded(b));
    assert!(t.in_rig(a));
    assert!(t.discarded(breaker));
    assert!(t.discarded(t.source));
}

// hardwarePayments:40
#[test]
fn a_new_ai_subtype_invalidates_an_existing_host_and_trashes_its_attachment() {
    let mut t = Table::new("dinosaurus");
    let b = t.add("cleaver");
    let a = t.add("adjusted_matrix");
    t.play();
    t.play_card(b, &[Card(t.source)]);
    assert_eq!(runner::memory(&t.b.game), 0);
    assert_eq!(run::strength(&t.b.game, b), Some(5));
    t.play_card(a, &[]);
    assert!(t.in_rig(t.source));
    assert!(t.discarded(a));
    assert!(t.discarded(b));
}

// hardwarePayments:54
#[test]
fn switching_hosts_preserves_the_boost_between_encounters_but_not_between_runs() {
    let mut t = Table::new("gamedragon_pro");
    let a = t.rig("torch");
    let b = t.rig("corroder");
    t.rez("hadrians_wall");
    t.rez("hadrians_wall");
    t.play_with(&[Card(a)]);
    t.end_turn();
    t.end_with(&[Card(b)]);
    assert_eq!(t.piece().host, Some(b));
    assert_eq!(run::strength(&t.b.game, b), Some(3));
    let balance = t.b.game.runner.credits;
    t.run("hq", &[Kind("dynamic-ability"), Kind("dynamic-ability")]);
    assert_eq!(t.b.game.runner.credits, balance - 8);
    assert_eq!(run::strength(&t.b.game, b), Some(3));
}

// hardwarePayments:71
#[test]
fn companion_reward_for_install_is_available_on_spending_again_next_turn() {
    let mut t = Table::new("keiko");
    let a = t.add("trickster_taka");
    t.rig("cleaver");
    t.rez("ice_wall");
    t.play();
    t.play_card(a, &[]);
    assert_eq!(
        t.b.game.runner.credits,
        t.balance - cost("trickster_taka") + 1
    );
    t.end_turn();
    t.end_turn();
    let before = t.b.game.piece(a).unwrap().credits;
    t.b.game.runner.credits = 0;
    t.run("hq", &[Kind("dynamic-ability")]);
    assert_eq!(t.b.game.piece(a).unwrap().credits, before - 1);
    assert_eq!(t.b.game.runner.credits, 1);
}

// hardwarePayments:89
#[test]
fn the_hosted_fracter_can_break_a_code_gate_with_a_click() {
    let mut t = Table::new("adjusted_matrix");
    t.rig("cleaver");
    t.rez("lotus_field");
    t.play();
    t.run("hq", &[Use("cleaver"), Granted(t.source)]);
    assert_eq!(t.b.game.runner.clicks, 3);
    assert_eq!(t.b.game.runner.credits, t.balance - 2);
    assert!(!t.b.game.this_turn.successful.is_empty());
}

// hardwarePayments:100
#[test]
fn the_processors_alternate_pump_reduces_the_total_barrier_cost() {
    let mut t = Table::new("dedicated_processor");
    t.rig("cleaver");
    t.rez("hadrians_wall");
    t.play();
    t.run("hq", &[Granted(t.source), Kind("dynamic-ability")]);
    assert_eq!(t.b.game.runner.credits, t.balance - 3);
    assert!(!t.b.game.this_turn.successful.is_empty());
}

// hardwarePayments:120
#[test]
fn recurring_credits_match_the_breaker_class_and_refresh_only_next_turn() {
    for (print, breaker, ice, gross, discount) in [
        ("dyson_fractal_generator", "cleaver", "ice_wall", 1, 1),
        ("silencer", "garrote", "rototurret", 2, 1),
        ("lockpick", "torch", "enigma", 2, 1),
        ("cyberfeeder", "torch", "enigma", 2, 1),
        ("the_toolbox", "torch", "enigma", 2, 2),
        ("lockpick", "cleaver", "ice_wall", 1, 0),
        ("dyson_fractal_generator", "garrote", "rototurret", 2, 0),
        ("silencer", "torch", "enigma", 2, 0),
    ] {
        let mut t = Table::new(print);
        t.rig(breaker);
        t.rez(ice);
        t.play();
        for n in [1, 2] {
            t.run("hq", &[Kind("dynamic-ability")]);
            assert_eq!(
                t.b.game.runner.credits,
                t.balance - n * gross + discount,
                "{print} {breaker} {n}"
            );
        }
        t.end_turn();
        t.end_turn();
        let before = t.b.game.runner.credits;
        t.run("hq", &[Kind("dynamic-ability")]);
        assert_eq!(
            t.b.game.runner.credits,
            before - gross + discount,
            "{print} {breaker}"
        );
    }
}

// hardwarePayments:137
#[test]
fn eligible_program_and_virus_installs_consume_the_expected_discount() {
    for print in ["cybsoft_macrodrive", "cyberfeeder", "dzmz_optimizer"] {
        let mut t = Table::new(print);
        let a = t.add("cleaver");
        let b = t.add("datasucker");
        t.play();
        t.play_card(a, &[]);
        assert_eq!(
            t.b.game.runner.credits,
            t.balance - if print == "cyberfeeder" { 3 } else { 2 }
        );
        t.play_card(b, &[]);
        assert_eq!(t.b.game.runner.credits, t.balance - 3);
    }
}

// hardwarePayments:149
#[test]
fn event_discounts_apply_once_and_the_restricted_terminal_only_funds_a_run() {
    for print in ["prepaid_voicepad", "public_terminal"] {
        let mut t = Table::new(print);
        let a = t.add("sure_gamble");
        let b = t.add("dirty_laundry");
        t.play();
        t.play_card(a, &[]);
        assert_eq!(
            t.b.game.runner.credits,
            t.balance + if print == "public_terminal" { 4 } else { 5 }
        );
        t.play_card(b, &[Site("hq")]);
        assert_eq!(t.b.game.runner.credits, t.balance + 8);
    }
}

// hardwarePayments:160
#[test]
fn hq_ice_funds_hq_breaks_but_not_the_same_break_on_rd() {
    let mut t = Table::new("maui");
    t.rig("torch");
    t.put("ice_wall", "hq", false);
    t.rez("enigma");
    t.put("enigma", "rd", true);
    t.play();
    for site in ["rd", "hq"] {
        t.run(site, &[Kind("dynamic-ability")]);
        assert_eq!(t.b.game.runner.credits, t.balance - 2, "{site}");
    }
}

// hardwarePayments:173
#[test]
fn hardware_from_grip_buys_two_spendable_run_credits() {
    let mut t = Table::new("methuselah");
    let a = t.add("grimoire");
    t.rig("torch");
    t.rez("enigma");
    t.play();
    t.run("hq", &[Card(a), Kind("dynamic-ability")]);
    assert_eq!(t.b.game.runner.credits, t.balance);
    assert!(t.discarded(a));
    assert_eq!(t.piece().credits, 0);
}

// hardwarePayments:185
#[test]
fn choosing_a_host_changes_memory_and_which_breaker_can_use_its_credit() {
    for host in [false, true] {
        let mut t = Table::new("omni_drive");
        let b = t.add("cleaver");
        t.rig("torch");
        t.rez("ice_wall");
        t.rez("enigma");
        t.play();
        t.play_card(
            b,
            &[if host {
                Card(t.source)
            } else {
                Mode("decline")
            }],
        );
        assert_eq!(runner::memory(&t.b.game), if host { 1 } else { 2 });
        t.run("hq", &[Kind("dynamic-ability"), Kind("dynamic-ability")]);
        assert_eq!(
            t.b.game.runner.credits,
            t.balance - if host { 5 } else { 6 }
        );
    }
}

// hardwarePayments:200
#[test]
fn an_installed_strength_bonus_only_applies_to_the_chosen_breaker() {
    let mut t = Table::new("the_personal_touch");
    let b = t.rig("corroder");
    let c = t.rig("torch");
    t.rez("wall_of_static");
    t.play_with(&[Card(b)]);
    assert_eq!(run::strength(&t.b.game, c), Some(4));
    t.run("hq", &[Kind("dynamic-ability")]);
    assert_eq!(t.b.game.runner.credits, t.balance - 1);
}

// hardwarePayments:211
#[test]
fn patchwork_payment_must_leave_enough_cards_for_the_additional_trash_cost() {
    for (accept, pay_first) in [(false, false), (false, true), (true, false)] {
        let mut t = Table::new("patchwork");
        let a = t.add("diesel");
        let s = t.add("steelskin_scarring");
        let event = t.add("moshing");
        if pay_first {
            let grip = &mut t.b.game.runner.hand;
            let first = grip.iter().position(|p| p.uid == event).unwrap();
            let second = grip.iter().position(|p| p.uid == s).unwrap();
            grip.swap(first, second);
        }
        let top = t.b.game.runner.deck[0].uid;
        t.play();
        assert_eq!(
            t.copies(),
            if pay_first {
                [s, event, a]
            } else {
                [event, s, a]
            }
        );
        if accept {
            t.play_card(event, &[Answer(true), Card(a), Card(top)]);
        } else {
            t.play_card(event, &[Answer(false)]);
            // A sacrifice can remove an earlier copy while the event is
            // reserved. Losing a different card to damage is observable.
            assert_eq!(t.copies(), [event, a]);
        }
        assert!(t.discarded(s));
        assert_eq!(t.discarded(event), accept);
        assert_eq!(t.copies().contains(&event), !accept);
        assert_eq!(
            t.b.game.runner.credits,
            t.balance + if accept { 3 } else { 0 }
        );
        assert_eq!(t.discarded(a), accept);
        assert_eq!(t.copies().contains(&a), !accept);
        assert_eq!(t.copies().len(), if accept { 3 } else { 2 });
    }
}

// hardwarePayments:228
#[test]
fn a_payment_reaction_can_cover_the_remaining_cost_or_leave_the_event_in_grip() {
    for accept in [false, true] {
        let mut t = Table::new("patchwork");
        let event = t.add("sure_gamble");
        let s = t.add("strike_fund");
        t.play();
        t.b.game.runner.credits = 1;
        t.play_card(event, &[Answer(accept)]);
        assert!(t.discarded(s));
        assert_eq!(t.discarded(event), accept);
        assert_eq!(t.copies().contains(&event), !accept);
        assert_eq!(t.b.game.runner.credits, if accept { 9 } else { 1 });
    }
}

// hardwarePayments:242
#[test]
fn income_from_a_companion_makes_the_run_toll_affordable_only_before_its_first_use() {
    for pay in [false, true] {
        let mut t = Table::new("chastushka");
        let companion = t.rig("mystic_maemi");
        t.rig("keiko");
        let tax = t.rez("cold_site_server");
        t.b.game.piece_mut(tax).unwrap().power = 1;
        t.b.game.piece_mut(companion).unwrap().credits = 3;
        t.b.game.runner.credits = 0;
        let destinations = |t: &Table, uid| {
            let handle = t.b.game.uid(uid);
            t.b.offers()
                .into_iter()
                .find(|row| row["card"] == handle)
                .unwrap()["runTargets"]
                .clone()
        };
        assert_eq!(destinations(&t, t.source), json!([]));
        t.b.game.runner_state.this_turn.companion = None;
        t.top(t.print, 1);
        let drawn = t.b.game.runner.deck[0].uid;
        t.b.kind("draw");
        t.b.until_action();
        assert_eq!(destinations(&t, drawn), json!(["hq"]));
        t.play_card(drawn, &[Answer(pay)]);
        assert_eq!(
            t.b.game.this_turn.ran.servers().iter().any(|s| s == "hq"),
            pay
        );
        assert_eq!(t.b.game.corp.discard.len(), if pay { 4 } else { 0 });
        assert_eq!(t.b.game.runner.credits, if pay { 0 } else { 1 });
        assert_eq!(t.b.game.piece(companion).unwrap().credits, 0);
    }
}

// hardwarePayments:269
#[test]
fn the_suggestion_preserves_stealth_for_an_extra_access_but_the_runner_can_override_it() {
    for preserve in [false, true] {
        let mut t = Table::new("mu_safecracker");
        let ghost = t.rig("ghost_runner");
        t.rig("cleaver");
        t.put("ice_wall", "rd", true);
        t.b.game.piece_mut(ghost).unwrap().credits = 2;
        t.top("hostile_takeover", 2);
        t.play();
        t.b.run("rd");
        t.b.kind("dynamic-ability");
        let g = &t.b.game;
        let menu = g.actions();
        let projected = view::view(g, Side::Runner, &menu);
        let handle = g.uid(ghost);
        let source = projected["funding"]["sources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["uid"] == handle)
            .unwrap();
        assert_eq!(source["suggested"], 0);
        let i = menu
            .iter()
            .position(|a| matches!(a,Action::Funding(n) if (*n==0)==preserve))
            .unwrap();
        t.b.choose_index(i, None);
        t.finish(if preserve { &[Answer(true)] } else { &[] });
        assert_eq!(t.b.game.runner.points, if preserve { 2 } else { 1 });
        assert_eq!(t.b.game.runner.credits, t.balance - i16::from(preserve));
        assert_eq!(t.discarded(ghost), preserve);
        assert_eq!(t.in_rig(ghost), !preserve);
    }
}

// hardwarePayments:291
#[test]
fn gained_ai_excludes_an_ineligible_host_even_with_a_prior_pool_pin() {
    for print in ["dedicated_processor", "gamedragon_pro"] {
        for pool in [1, crate::CURRENT_CARD_POOL] {
            let mut t = Table::new(print);
            t.b.game.pool_version = pool;
            let a = t.rig("corroder");
            let matrix = t.rig("adjusted_matrix");
            let b = t.rig("cleaver");
            let hidden = t.rig("torch");
            t.b.game.piece_mut(hidden).unwrap().faceup = false;
            let g = &t.b.game;
            assert_eq!(g.piece(matrix).unwrap().host, Some(a));
            assert!(g.is_ai(g.piece(a).unwrap()));
            let uid = g.uid(t.source);
            let target = g.uid(b);
            let menu = t.b.offers();
            let i = menu.iter().position(|a| a["card"] == uid).unwrap();
            if print == "dedicated_processor" {
                let sites = menu[i]["rigHosts"].as_array().unwrap();
                assert_eq!(sites.len(), 1);
                assert_eq!(sites[0]["uid"], target);
            }
            t.b.choose_index(i, None);
            if print == "gamedragon_pro" {
                let choices =
                    t.b.offers()
                        .into_iter()
                        .filter(|a| a["kind"] == "select")
                        .map(|a| a["card"].clone())
                        .collect::<Vec<_>>();
                assert_eq!(choices, [target]);
                t.finish(&[Card(b)]);
            }
            assert_eq!(t.piece().host, Some(b));
        }
    }
}
