use super::*;
use crate::{
    pay,
    run::{Window, strength},
};
use Action::Runner as Pick;

#[test]
fn funding_an_encounter_install_tracks_the_confirmed_heap_copy_across_restore() {
    let mut g = table();
    install(&mut g, "enigma");
    let mut card = g.runner.deck.pop().unwrap();
    card.id = id("black_orchestra").unwrap();
    card.faceup = true;
    let incoming = card.uid;
    g.runner.hand[0].id = card.id;
    let other = g.runner.hand[0].uid;
    g.runner.discard.push(card);
    g.bad_pub = 1;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("hq".into())).unwrap();
    let yes = Pick(Choice::Confirm(true));
    for _ in 0..16 {
        if g.actions().contains(&yes) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    let credits = g.runner.credits;
    g.apply(yes).unwrap();
    assert_eq!(g.runner.credits, credits);
    assert_eq!(g.runner.discard[0].uid, incoming);
    for from_run in [0, 1] {
        let mut branch = restore(&g);
        let payment = branch.funding.as_ref().unwrap();
        assert_eq!(payment.target(&branch).unwrap().uid, incoming);
        let menu = branch.actions();
        let seat = branch.observe(Runner, &menu).unwrap();
        assert_eq!(seat.focus.unwrap().uid, branch.uid(incoming));
        assert!(branch.observe(crate::Side::Corp, &menu).is_err());
        branch.apply(Action::Funding(from_run)).unwrap();
        assert_eq!(branch.runner.credits, credits - (3 - from_run));
        assert_eq!(branch.runner.hand[0].uid, other);
        assert!(branch.rig.iter().any(|p| p.uid == incoming));
    }
}

#[test]
fn a_revealed_installation_keeps_its_target_distinct_from_the_credit_source() {
    let mut g = table();
    g.phase = Phase::Response;
    let bank = install(&mut g, "paladin_poemu");
    g.piece_mut(bank).unwrap().credits = 1;
    let source = install(&mut g, "prognostic_q_loop");
    g.runner.deck[0].id = id("corroder").unwrap();
    let incoming = g.runner.deck[0].uid;
    let remaining = g.runner.deck.len() - 1;
    let hidden = g.uid(g.runner.deck[1].uid);
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    g.apply(Action::Answer(true)).unwrap();
    let mut g = restore(&g);
    let bill = g.funding.as_ref().unwrap();
    assert_eq!(bill.target(&g).unwrap().uid, incoming);
    assert_eq!(bill.focus(&g).unwrap().uid, bank);
    let menu = g.actions();
    let seen = g.observe(Runner, &menu).unwrap();
    assert_eq!(seen.runner.deck, remaining as i64);
    assert_eq!(seen.runner.other.len(), 1);
    assert_eq!(seen.runner.other[0].uid, g.uid(incoming));
    for side in [Runner, crate::Side::Corp] {
        let board = crate::view::view(&g, side, &menu);
        assert_eq!(board["runner"]["deck"], remaining);
        assert_eq!(board["runner"]["other"][0]["uid"], g.uid(incoming));
        assert!(!board.to_string().contains(&hidden));
    }
    let credits = g.runner.credits;
    g.apply(Action::Funding(1)).unwrap();
    assert_eq!(g.runner.credits, credits - 1);
    assert_eq!(g.piece(bank).unwrap().credits, 0);
    assert_eq!(g.runner.deck.len(), remaining);
    assert!(g.rig.iter().any(|p| p.uid == incoming));
}

#[test]
fn discard_install_restores_the_batch_and_spends_credits_before_ending() {
    let mut g = table();
    g.runner.identity.id = id("magdalene_keino_chemutai_cryptarchitect").unwrap();
    let mut old = g.runner.deck.pop().unwrap();
    old.id = id("cleaver").unwrap();
    old.faceup = true;
    g.runner.discard.push(old);
    g.runner.hand[0].id = id("window").unwrap();
    let hardware = g.runner.hand[0].uid;
    let event = g.runner.hand[1].uid;
    g.draw(Runner, 2).unwrap();
    g.discard_step().unwrap();
    g.apply(Action::Discard(event)).unwrap();
    g.apply(Action::Discard(hardware)).unwrap();
    let mut g = restore(&g);
    assert_eq!(
        g.actions(),
        vec![Pick(Choice::Pick(hardware)), Pick(Choice::Pass)]
    );
    let mut skip = restore(&g);
    skip.apply(Pick(Choice::Pass)).unwrap();
    assert!(skip.runner.discard.iter().any(|p| p.uid == hardware));
    assert_eq!(skip.phase, crate::Phase::End);
    let fee = cost(&g, g.piece(hardware).unwrap());
    let credits = g.runner.credits;
    g.apply(Pick(Choice::Pick(hardware))).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == hardware));
    assert_eq!(g.runner.credits, credits - fee);
    assert_eq!(g.phase, crate::Phase::End);
}

#[test]
fn smart_keeps_a_paid_window_for_new_income_or_a_waived_trade_after_discard() {
    use crate::priority::{Decision, Mode, policy};
    for source in ["coalescence", "simulchip"] {
        let mut g = table();
        g.runner.identity.id = id("magdalene_keino_chemutai_cryptarchitect").unwrap();
        let mut target = g.runner.deck.pop().unwrap();
        target.id = id("cleaver").unwrap();
        target.faceup = true;
        let program = target.uid;
        g.runner.discard.push(target);
        g.runner_state.this_turn.trashed_program = true;
        g.runner.hand[0].id = id(source).unwrap();
        let uid = g.runner.hand[0].uid;
        g.draw(Runner, 1).unwrap();
        g.discard_step().unwrap();
        g.apply(Action::Discard(uid)).unwrap();
        g.apply(Pick(Choice::Pick(uid))).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.window(), Some("end-window"));
        let decision = |g: &crate::Game| policy(g, &g.actions(), Mode::Smart, true);
        assert_eq!(decision(&g), Decision::Stop);
        g.runner.hand[0].id = id("dirty_laundry").unwrap();
        g.runner.deck.reverse();
        assert_eq!(decision(&g), Decision::Stop);
        let mut older = g.clone();
        older.piece_mut(uid).unwrap().installed -= 1;
        assert!(matches!(decision(&older), Decision::Pass(_)));
        let credits = g.runner.credits;
        g.apply(Action::Ability { uid, index: 0 }).unwrap();
        if source == "coalescence" {
            assert_eq!(g.runner.credits, credits + 2);
        } else {
            assert!(g.actions().contains(&Pick(Choice::Pick(program))));
        }
    }
}

#[test]
fn hardware_draw_uses_the_first_install_even_if_the_console_arrives_later() {
    for first in [true, false] {
        let mut g = table();
        if !first {
            play(&mut g, "window");
            advance(&mut g);
        }
        let before = g.runner.hand.len();
        play(&mut g, "masterwork_v37");
        assert_eq!(g.runner.hand.len(), before - 1 + usize::from(first));
    }
}

#[test]
fn installing_a_console_only_resolves_surviving_install_observers() {
    for (replacement, draws) in [("swift", 0), ("masterwork_v37", 1)] {
        let mut g = table();
        let old = install(&mut g, "masterwork_v37");
        let before = g.runner.hand.len();
        let deck = g.runner.deck.len();
        play(&mut g, replacement);
        assert_eq!(g.runner.discard.last().unwrap().uid, old);
        assert_eq!(g.runner.hand.len(), before - 1 + draws);
        assert_eq!(g.runner.deck.len(), deck - draws);
    }
}

#[test]
fn bottom_draw_pays_the_corp_for_one_real_draw_each_turn() {
    let mut g = table();
    g.corp.identity.id = id("palana_foods_sustainable_growth").unwrap();
    let uid = install(&mut g, "window");
    let before = g.corp.credits;
    for _ in 0..2 {
        let last = g.runner.deck.last().unwrap().uid;
        g.apply(Action::Ability { uid, index: 0 }).unwrap();
        assert_eq!(g.runner.hand.last().unwrap().uid, last);
        assert_eq!(g.corp.credits, before + 1);
        advance(&mut g);
        g = restore(&g);
    }
}

#[test]
fn discount_choice_only_charges_the_program_for_the_original_instruction() {
    for (event, offers_charge) in [("rigging_up", true), ("rejig", false)] {
        let mut g = table();
        let target = if offers_charge {
            g.runner.hand[1].id = id("hyperbaric").unwrap();
            g.runner.hand[1].uid
        } else {
            install(&mut g, "hyperbaric")
        };
        play(&mut g, event);
        if !offers_charge {
            g.apply(Pick(Choice::Pick(target))).unwrap();
        }
        g = restore(&g);
        g.apply(Pick(Choice::Pick(target))).unwrap();
        if offers_charge {
            assert!(g.runner_state.installation_ids);
        }
        assert_eq!(g.piece(target).unwrap().power, 1);
        assert_eq!(
            matches!(g.runner_pending, Some(Pending::ChargeInstalled { .. })),
            offers_charge
        );
    }
}

#[test]
fn installation_discount_precedes_the_counter_trigger_and_optional_charge() {
    let mut g = table();
    g.runner.credits = 0;
    g.runner.hand[1].id = id("hyperbaric").unwrap();
    let incoming = g.runner.hand[1].uid;
    let event = play(&mut g, "rigging_up");
    assert_eq!(g.actions(), [Pick(Choice::Pick(incoming))]);
    g = restore(&g);
    g.apply(Pick(Choice::Pick(incoming))).unwrap();
    assert_eq!(strength(&g, incoming), Some(1));
    assert_eq!(g.runner.resolving[0].uid, event);
    g = restore(&g);
    g.apply(Pick(Choice::Confirm(true))).unwrap();
    assert_eq!(strength(&g, incoming), Some(2));
    assert_eq!(g.runner.credits, 0);
    assert_eq!(printed_cost(&g, id("hyperbaric").unwrap()), 3);
    let pump = Action::Ability {
        uid: incoming,
        index: 0,
    };
    assert!(!g.actions().contains(&pump));
    g.runner.credits = 2;
    g.apply(pump).unwrap();
    assert_eq!(strength(&g, incoming), Some(3));
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.phase, Phase::Response);
    assert_eq!(g.runner.clicks, 3);
}

#[test]
fn first_rd_run_charges_before_draw_then_access_reactions_use_the_updated_quota() {
    let mut g = table();
    g.runner.identity.id = id("captain_padma_isbister_intrepid_explorer").unwrap();
    let drone = play(&mut g, "devadatta_drone");
    install(&mut g, "pretty_mary_da_silva");
    advance(&mut g);
    let cards = g.runner.hand.len();
    play(&mut g, "joy_ride");
    assert_eq!(g.actions(), [Pick(Choice::Pick(drone)), Pick(Choice::Pass)]);
    assert_eq!(g.piece(drone).unwrap().power, 2);
    g = restore(&g);
    g.apply(Pick(Choice::Pick(drone))).unwrap();
    assert_eq!(g.piece(drone).unwrap().power, 3);
    pass_run(&mut g);
    assert_eq!(g.runner.hand.len(), cards + 4);
    assert_eq!(
        g.actions(),
        [Pick(Choice::Confirm(false)), Pick(Choice::Confirm(true))]
    );
    let mut no_spend = restore(&g);
    no_spend.apply(Pick(Choice::Confirm(false))).unwrap();
    assert_eq!(no_spend.phase, Phase::Run);
    assert_eq!(no_spend.piece(drone).unwrap().power, 3);
    g.apply(Pick(Choice::Confirm(true))).unwrap();
    assert_eq!(run::remaining(&g), 2);
    assert_eq!(g.piece(drone).unwrap().power, 2);
    g = restore(&g);
    g.apply(Pick(Choice::Confirm(true))).unwrap();
    let leave = Action::Encounter(run::Choice::Leave);
    for i in 1..=3 {
        assert_eq!(g.run.as_ref().unwrap().breach.index, i);
        g.apply(leave.clone()).unwrap();
    }
    assert!(g.run.is_none());
    advance(&mut g);
    g.apply(Action::Run("rd".into())).unwrap();
    assert_eq!(g.phase, Phase::Run);
    assert_eq!(g.piece(drone).unwrap().power, 2);
}

#[test]
fn search_in_an_encounter_reserves_two_payments_and_restores_the_same_window() {
    let mut g = table();
    let code = install(&mut g, "self_modifying_code");
    install(&mut g, "palisade");
    g.runner.deck[0].id = id("gauss").unwrap();
    let found = g.runner.deck[0].uid;
    g.bad_pub = 2;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("hq".into())).unwrap();
    while g.run.as_ref().unwrap().phase != Window::EncounterIce {
        g.apply(Action::Continue).unwrap();
    }
    let initial = g.runner.credits;
    g.apply(Action::Ability {
        uid: code,
        index: 0,
    })
    .unwrap();
    assert!(g.funding.is_some());
    assert!(g.rig.iter().any(|p| p.uid == code));
    g = restore(&g);
    g.apply(Action::Funding(1)).unwrap();
    assert_eq!(g.runner.discard.last().unwrap().uid, code);
    assert_eq!(g.actions(), [Pick(Choice::Pick(found)), Pick(Choice::Pass)]);
    let pick = Pick(Choice::Pick(found));
    // The remaining bad publicity can be allocated to the installation.
    assert!(crate::view::action(&g, &pick).get("poolAfter").is_none());
    let before = g.random_index;
    g = restore(&g);
    g.apply(Pick(Choice::Pick(found))).unwrap();
    assert!(g.funding.is_some());
    g = restore(&g);
    g.apply(Action::Funding(1)).unwrap();
    assert!(g.random_index > before);
    assert_eq!(g.runner.credits, initial - 2);
    assert_eq!(g.runner.clicks, 3);
    assert_eq!(g.phase, Phase::Run);
    assert_eq!(g.run.as_ref().unwrap().phase, Window::EncounterIce);
    assert_eq!(strength(&g, found), Some(4));
    assert!(
        g.actions()
            .iter()
            .any(|a| matches!(a,Action::Encounter(run::Choice::Break{uid,..}) if *uid==found))
    );
    g.serial += 1;
    assert_eq!(strength(&g, found), Some(1));
}

#[test]
fn search_install_quotes_the_pool_after_the_activation_has_been_paid() {
    let mut g = table();
    g.phase = Phase::Response;
    let code = install(&mut g, "self_modifying_code");
    g.runner.deck[0].id = id("gauss").unwrap();
    let pick = Pick(Choice::Pick(g.runner.deck[0].uid));
    g.apply(Action::Ability {
        uid: code,
        index: 0,
    })
    .unwrap();
    let mut g = restore(&g);
    let quoted = crate::view::action(&g, &pick);
    g.apply(pick).unwrap();
    assert_eq!(quoted["poolAfter"], g.runner.credits);
}

#[test]
fn repeated_ice_rewards_honor_the_selected_order_across_search_and_charging() {
    let mut g = table();
    for _ in 0..3 {
        let uid = install(&mut g, "palisade");
        g.piece_mut(uid).unwrap().rezzed = false;
    }
    g.runner.deck[0].id = id("hyperbaric").unwrap();
    let found = g.runner.deck[0].uid;
    g.runner.credits = 1;
    let event = play(&mut g, "into_the_depths");
    g.apply(Pick(Choice::Run("hq".into()))).unwrap();
    pass_run(&mut g);
    assert_eq!(run::passed_count(&g), 3);
    assert_eq!(
        g.actions(),
        [Mode::Gain, Mode::Program, Mode::Charge].map(|m| Pick(Choice::Mode(m)))
    );
    let prompt = crate::view::view(&g, Runner, &g.actions());
    assert_eq!(prompt["effectChoices"]["limit"], 3);
    assert_eq!(
        prompt["effectChoices"]["rows"][1]["warningMessage"]["key"],
        "Shuffle only"
    );
    assert_eq!(
        prompt["effectChoices"]["rows"][2]["warningMessage"]["key"],
        "No card to charge"
    );
    assert_eq!(prompt["actions"][1]["terms"]["cue"], "install");
    assert!(
        crate::view::view(&g, Side::Corp, &g.actions())
            .get("effectChoices")
            .is_none()
    );
    let mut unable = restore(&g);
    unable.apply(Pick(Choice::Mode(Mode::Program))).unwrap();
    assert_eq!(unable.actions(), [Pick(Choice::Pass)]);
    g.apply(Pick(Choice::Mode(Mode::Gain))).unwrap();
    assert_eq!(g.runner.credits, 4);
    assert!(!g.actions().contains(&Pick(Choice::Mode(Mode::Gain))));
    g = restore(&g);
    let prompt = crate::view::view(&g, Runner, &g.actions());
    assert_eq!(prompt["effectChoices"]["rows"][0]["taken"], 1);
    assert!(
        prompt["effectChoices"]["rows"][1]
            .get("warningMessage")
            .is_none()
    );
    assert_eq!(
        prompt["actions"][0]["mode"],
        "install-a-program-from-the-stack"
    );
    g.apply(Pick(Choice::Mode(Mode::Program))).unwrap();
    g = restore(&g);
    // Smart timing resolves the last mode only after the new card
    // has gained its first power counter and become a valid target.
    let mut smart = restore(&g);
    smart.manual_windows[Runner as usize] = false;
    smart.apply(Pick(Choice::Pick(found))).unwrap();
    assert_eq!(smart.piece(found).unwrap().power, 2);
    assert!(smart.runner_pending.is_none());
    g.apply(Pick(Choice::Pick(found))).unwrap();
    assert_eq!(g.runner.credits, 1);
    assert_eq!(g.actions(), [Pick(Choice::Mode(Mode::Charge))]);
    g.apply(Pick(Choice::Mode(Mode::Charge))).unwrap();
    assert_eq!(g.actions(), [Pick(Choice::Pick(found))]);
    g = restore(&g);
    g.apply(Pick(Choice::Pick(found))).unwrap();
    assert_eq!(strength(&g, found), Some(2));
    pass_run(&mut g);
    assert_eq!(g.runner.discard.last().unwrap().uid, event);
}

#[test]
fn charge_needs_a_target_and_recurring_trash_credits_do_not_pay_for_it() {
    let mut g = table();
    let chart = install(&mut g, "stoneship_chart_room");
    let azimat = play(&mut g, "azimat");
    let credits = g.runner.credits;
    assert_eq!(pay::trash(&g), credits + 2);
    assert_eq!(pay::ability(&g, chart), credits);
    let draw = Action::Ability {
        uid: chart,
        index: 0,
    };
    let charge = Action::Ability {
        uid: chart,
        index: 1,
    };
    assert!(g.actions().contains(&draw));
    assert!(!g.actions().contains(&charge));
    let mut drawing = restore(&g);
    drawing.apply(draw).unwrap();
    assert_eq!(drawing.runner.hand.len(), g.runner.hand.len() + 2);
    let target = install(&mut g, "devadatta_drone");
    g.piece_mut(target).unwrap().power = 1;
    g.apply(charge).unwrap();
    assert_eq!(g.actions(), [Pick(Choice::Pick(target))]);
    g.apply(Pick(Choice::Pick(target))).unwrap();
    assert_eq!(g.piece(target).unwrap().power, 2);
    assert_eq!(g.runner.discard.last().unwrap().uid, chart);
    pay::trash_pay(&mut g, 2).unwrap();
    assert_eq!(g.piece(azimat).unwrap().credits, 0);
    start(&mut g).unwrap();
    assert_eq!(g.piece(azimat).unwrap().credits, 2);
}

#[test]
fn automatic_return_preserves_the_two_install_choices_and_restores_temporary_strength() {
    let mut g = table();
    g.manual_windows[Runner as usize] = false;
    let gauss = install(&mut g, "gauss");
    assert_eq!(strength(&g, gauss), Some(1));
    g.runner.hand.truncate(2);
    g.runner.hand[1].id = id("marjanah").unwrap();
    g.runner.credits = 1;
    let second = g.runner.hand[1].uid;
    play(&mut g, "rejig");
    assert_eq!(
        g.actions(),
        [second, gauss].map(|uid| Pick(Choice::Pick(uid)))
    );
    let row = crate::view::action(&g, &Pick(Choice::Pick(gauss)));
    assert_eq!(row["pickPurpose"], "install");
    assert_eq!(row["installCost"], 0);
    g.apply(Pick(Choice::Pick(gauss))).unwrap();
    assert_eq!(strength(&g, gauss), Some(4));
    assert_eq!(g.runner.credits, 1);
}

#[test]
fn even_a_free_forced_install_reviews_an_existing_console_before_replacement() {
    let mut g = table();
    g.manual_windows[Runner as usize] = false;
    let old = install(&mut g, "endurance");
    g.runner.hand[1].id = id("pennyshaver").unwrap();
    let target = g.runner.hand[1].uid;
    play(&mut g, "rigging_up");
    let pick = Pick(Choice::Pick(target));
    assert_eq!(g.actions(), std::slice::from_ref(&pick));
    let row = crate::view::action(&g, &pick);
    assert_eq!(row["installCost"], 0);
    assert_eq!(row["replaces"][0], "Endurance");
    assert!(g.rig.iter().any(|p| p.uid == old));
    g.apply(pick).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == old));
}

#[test]
fn a_charge_and_an_equipment_install_can_both_finish_the_same_payout() {
    let mut g = table();
    let source = install(&mut g, "environmental_testing");
    install(&mut g, "daeg_first_net_cat");
    let credits = g.runner.credits;
    g.add_power(source, 3).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.credits, credits);

    let mut charged = restore(&g);
    notify(&mut charged, Event::Stolen).unwrap();
    charged.settle().unwrap();
    let mut charged = restore(&charged);
    charged.apply(Pick(Choice::Pick(source))).unwrap();
    assert_eq!(charged.runner.credits, credits + 9);

    play(&mut g, "t400_memory_diamond");
    let cost = id("t400_memory_diamond").unwrap().card().cost.unwrap();
    assert_eq!(g.runner.credits, credits - cost + 9);
    for state in [g, charged] {
        assert!(state.runner.discard.iter().any(|p| p.uid == source));
    }
}

#[test]
fn first_spend_from_an_installed_card_earns_a_single_optional_access() {
    let mut g = table();
    let twinning = install(&mut g, "the_twinning");
    let companion = install(&mut g, "mystic_maemi");
    g.piece_mut(companion).unwrap().credits = 2;
    g.runner.credits = 0;
    for index in 0..2 {
        let event = crate::Source::from(&g.runner.hand[index]);
        pay::play(&mut g, event, 1).unwrap();
        g.settle().unwrap();
        assert_eq!(g.piece(twinning).unwrap().power, 1);
    }
    for server in ["hq", "rd"] {
        let mut run = restore(&g);
        run.apply(Action::Run(server.into())).unwrap();
        pass_run(&mut run);
        assert_eq!(
            run.actions(),
            [Pick(Choice::Amount(0)), Pick(Choice::Amount(1))]
        );
        let mut run = restore(&run);
        run.apply(Pick(Choice::Amount(1))).unwrap();
        assert_eq!(run.piece(twinning).unwrap().power, 0);
        assert_eq!(run.run.as_ref().unwrap().breach.total, 2);
    }
}

#[test]
fn first_run_on_mark_consumes_the_payout_even_if_it_fails() {
    let mut g = table();
    install(&mut g, "info_bounty");
    g.runner_state.this_turn.mark = Some("hq".into());
    let before = g.runner.credits;
    for blocked in [true, false] {
        let mut branch = g.clone();
        if blocked {
            install(&mut branch, "palisade");
        }
        branch.apply(Action::Run("hq".into())).unwrap();
        pass_run(&mut branch);
        let expected = before + if blocked { 0 } else { 2 };
        assert_eq!(branch.runner.credits, expected);
        advance(&mut branch);
        if blocked {
            branch.server_mut("hq").unwrap().ice[0].rezzed = false;
            branch.corp.credits = 0;
        }
        let mut second = restore(&branch);
        second.apply(Action::Run("hq".into())).unwrap();
        pass_run(&mut second);
        assert_eq!(second.runner.credits, expected);
    }
}
