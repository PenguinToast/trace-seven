use super::*;
use crate::{runner, view::action};
use trace7_cards::ice::BreakLimit;

mod choices;
mod duration;
mod encounters;
mod fees;
mod passing;
mod plans;
mod prevention;
mod selective;
mod support;

fn full(g: &Game, source: Uid) -> Option<Action> {
    g.actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::FullBreak { uid, .. }) if *uid == source))
}

fn encounter(g: &mut Game, server: &str) {
    g.apply(Action::Run(server.into())).unwrap();
    pass(g, Window::EncounterIce);
}

#[test]
fn a_paid_breaker_boost_outside_a_run_spends_the_cost_without_retaining_strength() {
    let mut g = table();
    g.phase = crate::Phase::Response;
    let program = install(&mut g, "gordian_blade");
    let base = strength(&g, program);
    let before = g.runner.credits;
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Pump{ uid, .. }) if *uid == program))
        .unwrap();
    restore(&g).apply(action.clone()).unwrap();
    g.begin_recording();
    g.apply(action).unwrap();
    assert!(g.run.is_none());
    // A paid, printed ability still has a price and quoted benefit, even
    // when it cannot change the retained strength of the program.
    assert!(g.activity().events.iter().any(|e| {
        matches!(e.fact, crate::Occurrence::Credits(t)
            if t.purpose == Some(crate::PaymentReason::Pump(1)) && t.delta == -1)
    }));
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::Boost { .. }))
    );
    assert_eq!(g.runner.credits, before - 1);
    assert_eq!(strength(&g, program), base);
}

#[test]
fn a_restored_split_pump_links_strength_to_the_authorized_payment() {
    use crate::{Occurrence, Pool};
    let mut g = table();
    install(&mut g, "hadrians_wall");
    let program = install(&mut g, "cleaver");
    g.bad_pub = 1;
    g.manual_funding[Runner as usize] = true;
    encounter(&mut g, "hq");
    g.apply(Encounter(Choice::Pump {
        uid: program,
        cost: 2,
        amount: 1,
    }))
    .unwrap();
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Funding(1)).unwrap();
    let entries = &g.activity().events;
    let debit = entries
        .iter()
        .find(|e| matches!(e.fact, Occurrence::Credits(t) if t.pool == Pool::Run && t.delta == -1))
        .unwrap();

    let boost = entries
        .iter()
        .find(|e| matches!(e.fact, Occurrence::Boost { source, .. } if source.uid == program))
        .unwrap();
    assert_eq!(boost.parent, Some(debit.id));
    assert_eq!(boost.origin, debit.origin);
    // Two debits fund exactly one pump, even after reopening the quote.
    // The pool share must point to the same payment as the strength gain.
    let parts = entries
        .iter()
        .filter_map(|e| match e.fact {
            Occurrence::Credits(t) => Some((t.pool, t.delta, t.purpose)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        parts,
        [
            (Pool::Run, -1, Some(crate::PaymentReason::Pump(1))),
            (
                Pool::Credits,
                -1,
                Some(crate::PaymentReason::FundingShare(debit.id)),
            ),
        ]
    );
}

#[test]
fn run_boosts_survive_restored_end_reactions_while_encounter_boosts_expire() {
    let mut g = table();
    install(&mut g, "ice_wall");
    let long = install(&mut g, "reboot_pipeline");
    let short = install(&mut g, "cleaver");
    let wheel = install(&mut g, "the_turning_wheel");
    let hardware = install(&mut g, "autoscripter");
    let base = strength(&g, short).unwrap();
    encounter(&mut g, "hq");
    breakers::apply_boost(&mut g, long, 4);
    breakers::apply_boost(&mut g, short, 1);
    assert_eq!(strength(&g, long), Some(5));
    assert_eq!(strength(&g, short), Some(base + 1));

    pass(&mut g, Window::RunEnd);
    let mut g = restore(&g);
    assert_eq!(strength(&g, long), Some(5));
    assert_eq!(strength(&g, short), Some(base));
    assert!(g.actions().contains(&Encounter(Choice::Order(hardware))));
    g.apply(Encounter(Choice::Order(wheel))).unwrap();
    assert!(g.run.is_none());
    assert_eq!(strength(&g, long), Some(1));
    assert_eq!(g.piece(wheel).unwrap().power, 1);
    assert!(g.runner.discard.iter().any(|p| p.uid == hardware));
}

#[test]
fn granted_strength_does_not_take_a_long_pump_duration() {
    let mut g = table();
    install(&mut g, "enigma");
    let support = install(&mut g, "takobi");
    let target = install(&mut g, "gordian_blade");
    let ai = install(&mut g, "mayfly");
    g.piece_mut(support).unwrap().power = 2;
    encounter(&mut g, "hq");
    let base = strength(&g, target).unwrap();
    g.apply(Action::Ability {
        uid: support,
        index: 0,
    })
    .unwrap();
    assert_eq!(g.piece(support).unwrap().power, 0);
    assert_eq!(strength(&g, target), Some(base));
    let mut g = restore(&g);
    let pick = |uid| Action::Runner(runner::Choice::Pick(uid));
    assert!(!g.actions().contains(&pick(ai)));
    g.apply(pick(target)).unwrap();
    assert_eq!(g.piece(support).unwrap().power, 0);
    assert_eq!(strength(&g, target), Some(base + 3));
    let clear = full(&g, target).unwrap();
    g.apply(clear).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.piece(support).unwrap().power, 1);
    pass(&mut g, Window::Movement);
    assert_eq!(strength(&g, target), Some(base));
}

#[test]
fn the_boost_target_sees_the_paid_cost_and_a_legacy_prompt_still_pays_it_once() {
    let mut g = table();
    install(&mut g, "enigma");
    let source = install(&mut g, "takobi");
    let target = install(&mut g, "gordian_blade");
    install(&mut g, "mayfly");
    let activate = Action::Ability {
        uid: source,
        index: 0,
    };
    let pick = Action::Runner(runner::Choice::Pick(target));
    encounter(&mut g, "hq");
    let base = strength(&g, target).unwrap();
    g.piece_mut(source).unwrap().power = 1;
    assert!(!g.actions().contains(&activate));
    g.piece_mut(source).unwrap().power = 3;
    g.begin_recording();
    g.apply(activate).unwrap();
    for mut paid in [restore(&g), g.clone()] {
        assert_eq!(paid.actions(), std::slice::from_ref(&pick));
        assert_eq!(strength(&paid, target), Some(base));
        for seat in [Corp, Runner] {
            let board = crate::view::view(&paid, seat, &paid.actions());
            assert_eq!(board["rig"][0]["counters"]["power"], 1);
            let choices = board["actions"].as_array().map_or(0, Vec::len);
            assert_eq!(choices, usize::from(seat == Runner));
        }
        paid.apply(pick.clone()).unwrap();
        assert_eq!(paid.piece(source).unwrap().power, 1);
        assert_eq!(strength(&paid, target), Some(base + 3));
        assert_eq!(active(&paid).unwrap().phase, Window::EncounterIce);
    }
    // The previous reader saved this question before paying. The amount
    // still due is part of the prompt, independent of the live balance.
    g.piece_mut(source).unwrap().power = 3;
    let Some(runner::Pending::BoostBreaker { unpaid_power, .. }) = &mut g.runner_pending else {
        panic!("missing boost target");
    };
    *unpaid_power = 2;
    let mut old = restore(&g);
    old.apply(pick).unwrap();
    assert_eq!(old.piece(source).unwrap().power, 1);
    assert_eq!(strength(&old, target), Some(base + 3));
}

#[test]
fn an_adjacent_swap_offers_only_live_neighbors_after_the_payment_reaction() {
    let mut g = table();
    let source = install(&mut g, "surfer");
    let inner = install(&mut g, "enigma");
    let outer = install(&mut g, "ice_wall");
    selective::begin(&mut g, false, true);
    let activate = Action::Ability {
        uid: source,
        index: 0,
    };
    let pick = Action::Runner(runner::Choice::Pick(inner));
    let before = g.runner.credits;
    g.apply(activate.clone()).unwrap();
    selective::spend_overclock(&mut g, 2, 1);
    for mut paid in [restore(&g), g] {
        let mut lost = paid.clone();
        lost.trash(inner).unwrap();
        plans::decline_damage(&mut lost);
        assert_eq!(lost.runner.credits, before - 1);
        assert!(lost.runner_pending.is_none());
        assert_eq!(active(&lost).unwrap().phase, Window::EncounterIce);
        assert_eq!(active(&lost).unwrap().ice, Some(outer));
        assert!(!lost.actions().contains(&activate));
        assert!(lost.actions().contains(&Continue));

        plans::decline_damage(&mut paid);
        assert_eq!(paid.actions(), std::slice::from_ref(&pick));
        paid.apply(pick.clone()).unwrap();
        assert_eq!(paid.runner.credits, before - 1);
        assert_eq!(active(&paid).unwrap().ice, Some(outer));
        assert_eq!(active(&paid).unwrap().position, 1);
    }
}

#[test]
fn power_adjustment_changes_both_program_strength_and_memory() {
    let mut g = table();
    let uid = install(&mut g, "puffer");
    let base = strength(&g, uid).unwrap();
    let choose = |n| Action::Runner(runner::Choice::Amount(n));
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert!(!g.actions().contains(&choose(-1)));
    g.apply(choose(1)).unwrap();
    assert_eq!(runner::memory(&g), 2);
    assert_eq!(strength(&g, uid), Some(base + 1));
    while g.phase != crate::Phase::Action {
        g.apply(Continue).unwrap();
    }
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    let mut g = restore(&g);
    g.apply(choose(-1)).unwrap();
    assert_eq!(runner::memory(&g), 1);
    assert_eq!(strength(&g, uid), Some(base));
}

#[test]
fn installed_designation_only_triggers_on_the_same_server_until_detach() {
    let mut g = table();
    let uid = install(&mut g, "plague");
    g.trigger(uid, crate::Event::Installed).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    assert!(
        !g.actions()
            .contains(&Action::Runner(runner::Choice::Assign(None)))
    );
    g.apply(Action::Runner(runner::Choice::Assign(Some("rd".into()))))
        .unwrap();
    for site in ["hq", "rd"] {
        let mut copy = g.clone();
        start(&mut copy, site, None, trace7_cards::Run::ANY).unwrap();
        assert_eq!(
            copy.matches_trigger(copy.piece(uid).unwrap(), crate::Event::SuccessfulRun),
            site == "rd"
        );
    }
    g.trash(uid).unwrap();
    assert!(g.runner_state.designated.is_empty());
}

#[test]
fn host_install_contract_and_shared_virus_strength_are_rechecked() {
    let mut g = table();
    let live = install(&mut g, "ice_wall");
    let hidden = install(&mut g, "enigma");
    g.piece_mut(hidden).unwrap().rezzed = false;
    let parasite = crate::id("parasite").unwrap();
    assert_eq!(
        g.ice_hosts_for(parasite).map(|p| p.uid).collect::<Vec<_>>(),
        [live]
    );
    assert_eq!(g.ice_hosts_for(crate::id("trypano").unwrap()).count(), 2);
    let uid = install(&mut g, "parasite");
    g.piece_mut(uid).unwrap().host = Some(live);
    let shared = install(&mut g, "hivemind");
    assert_eq!(strength(&g, live), Some(1));
    g.piece_mut(shared).unwrap().virus = 1;
    let mut g = restore(&g);
    g.settle().unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == live && p.faceup));
    assert!(g.runner.discard.iter().any(|p| p.uid == uid));
    assert!(g.rig.iter().any(|p| p.uid == shared));
    assert_eq!(g.server("hq").unwrap().ice[0].uid, hidden);
}

#[test]
fn optional_virus_growth_at_threshold_preserves_unrezzed_ice_privacy() {
    let mut g = table();
    let host = install(&mut g, "enigma");
    g.piece_mut(host).unwrap().rezzed = false;
    let uid = install(&mut g, "trypano");
    let program = g.piece_mut(uid).unwrap();
    program.host = Some(host);
    program.virus = 4;
    runner::start(&mut g).unwrap();
    g.settle().unwrap();
    let mut no = restore(&g);
    no.apply(Action::Answer(false)).unwrap();
    assert_eq!(no.piece(uid).unwrap().virus, 4);
    let mut yes = restore(&g);
    yes.apply(Action::Answer(true)).unwrap();
    assert!(yes.corp.discard.iter().any(|p| p.uid == host && !p.faceup));
    assert!(yes.runner.discard.iter().any(|p| p.uid == uid));
}

#[test]
fn event_and_ice_discounts_combine_independently_of_install_discounts() {
    let mut g = table();
    let id = crate::id("tailgate").unwrap();
    g.runner_state.offer_install_discount(2);
    assert_eq!(runner::printed_cost(&g, id), 3);
    install(&mut g, "ice_wall");
    assert_eq!(runner::printed_cost(&g, id), 2);
    install(&mut g, "ghosttongue");
    assert_eq!(runner::printed_cost(&g, id), 1);
    install(&mut g, "ice_wall");
    install(&mut g, "ice_wall");
    assert_eq!(runner::printed_cost(&g, id), 0);
}

#[test]
fn interface_restrictions_gate_the_plan_but_allow_a_manual_boost() {
    let mut g = table();
    let inner = install(&mut g, "ice_wall");
    let outer = install(&mut g, "hadrians_wall");
    let alpha = install(&mut g, "alpha");
    let omega = install(&mut g, "omega");
    encounter(&mut g, "hq");
    assert_eq!(active(&g).unwrap().ice, Some(outer));
    let pump = Encounter(Choice::Pump {
        uid: omega,
        cost: 1,
        amount: 1,
    });
    assert!(g.actions().contains(&pump));
    assert!(action(&g, &pump)["breakQuote"].is_null());
    assert!(full(&g, omega).is_none());
    assert!(g.apply_break(pump, &g.uid(outer), vec![0]).is_err());
    g.apply(full(&g, alpha).unwrap()).unwrap();
    pass(&mut g, Window::Movement);
    pass(&mut g, Window::EncounterIce);
    let g = restore(&g);
    assert_eq!(active(&g).unwrap().ice, Some(inner));
    assert!(full(&g, alpha).is_none());
    assert!(full(&g, omega).is_some());
}

#[test]
fn central_and_marked_interfaces_follow_the_protected_site() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let central = install(&mut g, "breach");
    let marked = install(&mut g, "tunnel_vision");
    g.runner_state.this_turn.mark = Some("hq".into());
    let mut remote = g.clone();
    encounter(&mut g, "hq");
    assert!(full(&g, central).is_some());
    assert!(full(&g, marked).is_some());
    let card = remote.take(ice).unwrap();
    remote.servers.push(crate::Server {
        id: "remote1".into(),
        root: vec![],
        ice: vec![card],
    });
    encounter(&mut remote, "remote1");
    assert!(full(&remote, central).is_none());
    assert!(full(&remote, marked).is_none());
}

#[test]
fn removing_hardware_trashes_only_the_first_fully_broken_outermost_ice() {
    let mut g = table();
    let inner = install(&mut g, "ice_wall");
    let outer = install(&mut g, "ice_wall");
    let program = install(&mut g, "corroder");
    let source = install(&mut g, "hippo");
    encounter(&mut g, "hq");
    g.apply(full(&g, program).unwrap()).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.runner.removed.iter().any(|p| p.uid == source));
    assert!(g.corp.discard.iter().any(|p| p.uid == outer));
    assert!(g.server("hq").unwrap().ice.iter().any(|p| p.uid == inner));
}

#[test]
fn full_break_awards_are_per_encounter_or_per_turn_across_restore() {
    for (program, prices) in [("nfr", [1, 1]), ("makler", [1, 2])] {
        let mut g = table();
        install(&mut g, "ice_wall");
        install(&mut g, "ice_wall");
        let uid = install(&mut g, program);
        encounter(&mut g, "hq");
        for (i, net) in prices.into_iter().enumerate() {
            if i > 0 {
                pass(&mut g, Window::Movement);
                pass(&mut g, Window::EncounterIce);
            }
            let before = g.runner.credits;
            g.apply(full(&g, uid).unwrap()).unwrap();
            g = restore(&g);
            g.settle().unwrap();
            assert_eq!(before - g.runner.credits, net);
            if program == "nfr" {
                assert_eq!(strength(&g, uid), Some(2 + i as i16));
            }
        }
    }
}

#[test]
fn link_waives_memory_in_the_grip_and_in_the_rig_until_link_is_lost() {
    let mut g = table();
    let first = install(&mut g, "dyson_mem_chip");
    install(&mut g, "dyson_mem_chip");
    install(&mut g, "creeper");
    g.runner.hand[0].id = id("gs_shrike_m2").unwrap();
    assert_eq!(runner::link(&g), 2);
    assert_eq!(runner::memory(&g), 0);
    assert_eq!(runner::memory_cost(&g, &g.runner.hand[0]), 0);
    g.trash(first).unwrap();
    assert_eq!(runner::memory(&g), 1);
    assert_eq!(runner::memory_cost(&g, &g.runner.hand[0]), 1);
}

#[test]
fn live_costs_and_printed_strength_follow_public_facts() {
    let mut g = table();
    let shibboleth = install(&mut g, "shibboleth");
    let maven = install(&mut g, "maven");
    let nanotk = install(&mut g, "nanotk");
    install(&mut g, "hadrians_wall");
    assert_eq!(strength(&g, maven), Some(3));
    assert_eq!(strength(&g, shibboleth), Some(3));
    assert_eq!(strength(&g, nanotk), Some(1));
    g.corp.points = 4;
    encounter(&mut g, "hq");
    assert_eq!(strength(&g, shibboleth), Some(1));
    assert_eq!(strength(&g, nanotk), Some(2));

    let mut g = table();
    install(&mut g, "ice_wall");
    let uid = install(&mut g, "tremolo");
    install(&mut g, "marrow");
    install(&mut g, "ghosttongue");
    encounter(&mut g, "hq");
    let row = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Break {uid:p,..}) if *p==uid))
        .unwrap();
    assert_eq!(action(&g, &row)["breakQuote"]["price"], 1);
    let before = g.runner.credits;
    g.apply(row).unwrap();
    assert_eq!(g.runner.credits, before - 1);
}

#[test]
fn encounter_bonus_is_snapshotted_and_end_rewards_resolve_once() {
    let mut g = table();
    install(&mut g, "hadrians_wall");
    let berserker = install(&mut g, "berserker");
    let tycoon = install(&mut g, "tycoon");
    let before = g.corp.credits;
    encounter(&mut g, "hq");
    assert_eq!(strength(&g, berserker), Some(4));
    let late = install(&mut g, "berserker");
    assert_eq!(strength(&g, late), Some(2));
    g.apply(full(&g, tycoon).unwrap()).unwrap();
    assert_eq!(g.corp.credits, before);
    g = restore(&g);
    pass(&mut g, Window::Movement);
    assert_eq!(g.corp.credits, before + 2);
    assert_eq!(strength(&g, berserker), Some(2));
    pass(&mut g, Window::JackOut);
    g.apply(Encounter(Choice::JackOut)).unwrap();
    assert_eq!(g.corp.credits, before + 2);
}

#[test]
fn partial_break_triggers_on_end_the_run_for_only_the_used_copy() {
    let mut g = table();
    let ice = install(&mut g, "rototurret");
    let used = install(&mut g, "faerie");
    let idle = install(&mut g, "faerie");
    encounter(&mut g, "hq");
    let first = Encounter(Choice::Break {
        uid: used,
        cost: 0,
        count: BreakLimit::Fixed(1),
    });
    g.apply_break(first, &g.uid(ice), vec![0]).unwrap();
    g = restore(&g);
    assert!(g.rig.iter().any(|p| p.uid == used));
    while g.run.is_some() {
        g.apply(Continue).unwrap();
    }
    assert!(g.runner.discard.iter().any(|p| p.uid == used));
    assert!(g.rig.iter().any(|p| p.uid == idle));
}

#[test]
fn ordinary_paid_abilities_precede_click_and_program_breaks_after_restore() {
    let mut g = table();
    let ice = install(&mut g, "eli_1_0");
    let uid = install(&mut g, "self_modifying_code");
    g.runner.deck[0].id = id("corroder").unwrap();
    encounter(&mut g, "hq");
    let mut g = restore(&g);
    let click = Encounter(Choice::ClickBreak(1));
    assert_eq!(
        g.actions(),
        [Action::Ability { uid, index: 0 }, click.clone(), Continue]
    );
    let clicks = g.runner.clicks;
    g.apply(click).unwrap();
    assert_eq!(active(&g).unwrap().focus, Some(ice));
    assert_eq!(
        g.actions(),
        [Encounter(Choice::Sub(0)), Encounter(Choice::Sub(1))]
    );
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    assert_eq!(g.runner.clicks, clicks - 1);
    let rows = &active(&g).unwrap().subs;
    assert!(!rows[0].broken && rows[1].broken);

    let mut g = table();
    install(&mut g, "reboot_fenris");
    let uid = install(&mut g, "reboot_pipeline");
    let guide = install(&mut g, "reboot_study_guide");
    encounter(&mut g, "hq");
    let mut g = restore(&g);
    let clear = Encounter(Choice::FullBreak {
        uid,
        cost: 6,
        boost: 4,
    });
    assert_eq!(
        g.actions(),
        [
            Action::Ability {
                uid: guide,
                index: 0
            },
            clear.clone(),
            Encounter(Choice::Pump {
                uid,
                cost: 2,
                amount: 2
            }),
            Continue,
        ]
    );
    let before = g.runner.credits;
    g.apply(clear).unwrap();
    assert_eq!(g.runner.credits, before - 6);
    assert!(active(&g).unwrap().subs.iter().all(|s| s.broken));
    assert_eq!(g.piece(guide).unwrap().power, 0);
}

#[test]
fn encounter_pumps_precede_click_breaks_and_shortcuts_follow_their_rig_copy() {
    let mut g = table();
    let ice = install(&mut g, "eli_1_0");
    let printed = install(&mut g, "faust");
    let decoder = install(&mut g, "gordian_blade");
    let counter = install(&mut g, "botulus");
    let tool = g.piece_mut(counter).unwrap();
    tool.host = Some(ice);
    tool.virus = 2;
    encounter(&mut g, "hq");
    for reversed in [false, true] {
        if reversed {
            g.rig.reverse();
        }
        let menu = restore(&g).actions();
        let position = |action: Action| menu.iter().position(|a| *a == action).unwrap();
        let pump = |source| {
            menu.iter()
                .position(|a| {
                    matches!(a,
                        Encounter(Choice::Pump{uid, ..}) if *uid == source
                    )
                })
                .unwrap()
        };
        let click = position(Encounter(Choice::ClickBreak(1)));
        let all = position(full(&g, counter).unwrap());
        assert!(pump(printed) < click && click < all && click < pump(decoder));
        assert_eq!(all < pump(decoder), reversed);
    }
}

#[test]
fn printed_encounter_and_install_abilities_follow_their_physical_cards_in_either_order() {
    for first in [true, false] {
        let mut g = table();
        install(&mut g, "wraparound");
        let breaker = install(&mut g, "reboot_d4v1d");
        let search = install(&mut g, "self_modifying_code");
        if !first {
            g.rig.reverse();
        }
        g.piece_mut(breaker).unwrap().power = 3;
        g.runner.deck[0].id = id("corroder").unwrap();
        encounter(&mut g, "hq");
        let use_card = |uid| Action::Ability { uid, index: 0 };
        let abilities = if first {
            [breaker, search]
        } else {
            [search, breaker]
        };
        let [a, b] = abilities.map(use_card);
        assert_eq!(g.actions(), [a, b, Continue]);
        let mut g = restore(&g);
        g.apply(use_card(breaker)).unwrap();
        assert_eq!(g.piece(breaker).unwrap().power, 2);
        assert!(active(&g).unwrap().subs[0].broken);
        assert_eq!(g.actions(), [use_card(search), Continue]);
    }
}

#[test]
fn paid_power_persists_and_changes_break_eligibility() {
    let mut g = table();
    install(&mut g, "enigma");
    let uid = install(&mut g, "study_guide");
    encounter(&mut g, "hq");
    let charge = Action::Ability { uid, index: 0 };
    let row = action(&g, &charge);
    assert_eq!(row["terms"]["boardPrice"]["credits"], 2);
    assert_eq!(row["creditCost"], 2);
    assert!(full(&g, uid).is_none());
    let before = g.runner.credits;
    g.apply(charge.clone()).unwrap();
    g = restore(&g);
    assert!(full(&g, uid).is_none());
    g.apply(charge).unwrap();
    assert_eq!(g.runner.credits, before - 4);
    g.apply(full(&g, uid).unwrap()).unwrap();
    pass(&mut g, Window::Movement);
    assert_eq!(strength(&g, uid), Some(2));
}

#[test]
fn double_click_interfaces_allow_two_rows_but_charge_the_full_pair() {
    let mut g = table();
    let ice = install(&mut g, "eli_2_0");
    encounter(&mut g, "hq");
    let use_ice = Encounter(Choice::ClickBreak(2));
    g.runner.clicks = 3;
    assert_eq!(action(&g, &use_ice)["breakCount"], 2);
    assert!(
        g.apply_break(use_ice.clone(), &g.uid(ice), vec![0, 1, 2])
            .is_err()
    );
    let mut one = restore(&g);
    one.apply_break(use_ice.clone(), &g.uid(ice), vec![0])
        .unwrap();
    assert_eq!(one.runner.clicks, 1);
    assert!(!one.actions().contains(&use_ice));
    g.apply_break(use_ice, &g.uid(ice), vec![0, 2]).unwrap();
    assert_eq!(g.runner.clicks, 1);
    assert_eq!(
        active(&g)
            .unwrap()
            .subs
            .iter()
            .map(|s| s.broken)
            .collect::<Vec<_>>(),
        [true, false, true]
    );
}

#[test]
fn a_saved_uninstall_reaction_resolves_from_the_destination_once() {
    // Construct the boundary directly. The reader must work independently
    // of the version which originally committed this move.
    let mut g = table();
    let uid = install(&mut g, "nanuq");
    let pending =
        runner::Trigger::new(&g, g.piece(uid).unwrap(), Event::Uninstalled, None).unwrap();
    let p = g.take(uid).unwrap();
    g.discard_card(p);
    runner::queue_observers(&mut g, vec![pending]).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.runner.discard[0].uid, uid);
    g.settle().unwrap();
    let mut g = restore(&g);
    g.settle().unwrap();
    assert_eq!(g.runner.removed.len(), 1);
    assert_eq!(g.runner.removed[0].uid, uid);
    assert!(g.runner.discard.is_empty());
}

#[test]
fn return_costs_survive_a_program_removing_itself_on_uninstall() {
    let mut g = table();
    let leave = install(&mut g, "nanuq");
    let price = g.piece(leave).unwrap().id.card().cost.unwrap();
    let mut returned = g.clone();
    assert_eq!(returned.return_to_hand(leave).unwrap(), price);
    assert!(returned.runner.hand.iter().any(|p| p.uid == leave));
    let mut returned = restore(&returned);
    returned.settle().unwrap();
    assert!(returned.runner.removed.iter().any(|p| p.uid == leave));
    assert!(!returned.runner.hand.iter().any(|p| p.uid == leave));
    for event in [Event::Stolen, Event::Scored] {
        let mut copy = restore(&g);
        runner::notify(&mut copy, event).unwrap();
        copy.settle().unwrap();
        assert!(copy.runner.removed.iter().any(|p| p.uid == leave));
    }
    g.trash(leave).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == leave));
    g.settle().unwrap();
    assert_eq!(g.runner.removed.len(), 1);
    g.runner.hand[0].id = id("nanuq").unwrap();
    g.trash(g.runner.hand[0].uid).unwrap();
    assert_eq!(g.runner.removed.len(), 1);
    assert_eq!(g.runner.discard.last().unwrap().id.name(), "nanuq");
}

#[test]
fn rez_tax_stacks_only_for_the_printed_ice_subtype() {
    let mut g = table();
    let gate = install(&mut g, "enigma");
    let barrier = install(&mut g, "ice_wall");
    let price = |g: &Game, uid| g.ice_rez_cost(g.piece(uid).unwrap()).unwrap();
    let gate_price = price(&g, gate);
    let barrier_price = price(&g, barrier);
    install(&mut g, "xanadu");
    install(&mut g, "cats_cradle");
    assert_eq!(price(&g, gate), gate_price + 2);
    assert_eq!(price(&g, barrier), barrier_price + 1);
}

#[test]
fn per_activation_strength_outlasts_paid_pumps_but_expires_with_the_run() {
    let mut g = table();
    install(&mut g, "hadrians_wall");
    let breaker = install(&mut g, "snowball");
    encounter(&mut g, "hq");
    g.apply(full(&g, breaker).unwrap()).unwrap();
    g = restore(&g);
    pass(&mut g, Window::Movement);
    assert_eq!(strength(&g, breaker), Some(3));
    pass(&mut g, Window::JackOut);
    g.apply(Encounter(Choice::JackOut)).unwrap();
    assert_eq!(strength(&g, breaker), Some(1));
}

#[test]
fn previously_broken_ice_restricts_only_the_same_program_copy() {
    let mut g = table();
    install(&mut g, "rototurret");
    install(&mut g, "rototurret");
    let first = install(&mut g, "mongoose");
    let second = install(&mut g, "mongoose");
    encounter(&mut g, "hq");
    g.apply(full(&g, first).unwrap()).unwrap();
    pass(&mut g, Window::Movement);
    pass(&mut g, Window::EncounterIce);
    g = restore(&g);
    assert!(full(&g, first).is_none());
    assert!(full(&g, second).is_some());
}

#[test]
fn nested_breaks_retain_the_target_lock_but_restore_the_parents_first_break() {
    let mut g = table();
    let inner = install(&mut g, "rototurret");
    let outer = install(&mut g, "rototurret");
    let first = install(&mut g, "mongoose");
    let second = install(&mut g, "mongoose");
    encounter(&mut g, "hq");
    let original = active(&g).unwrap().row_id(0).unwrap();
    encounter_ice(&mut g, inner).unwrap();
    g.settle().unwrap();
    g.apply(full(&g, first).unwrap()).unwrap();

    // The old reader expects the live facts under breaks but the parent's
    // allowance beside its rows. A run-wide target is never suspended.
    let saved = serde_json::to_value(active(&g).unwrap()).unwrap();
    assert_eq!(saved["breaks"]["activated"], true);
    assert_eq!(
        saved["breaks"]["targets"],
        serde_json::json!([[first, inner]])
    );
    let parent = &saved["forced"][0];
    assert_eq!(parent["activated"], false);
    assert_eq!(parent["index"], 1);
    assert!(parent.get("breaks").is_none());
    assert!(parent.get("targets").is_none());

    for mut branch in [restore(&g), g] {
        for _ in 0..12 {
            if !active(&branch).unwrap().forced_encounter() {
                break;
            }
            branch.apply(Continue).unwrap();
        }
        let run = active(&branch).unwrap();
        assert_eq!((run.ice, run.row_id(0)), (Some(outer), Some(original)));
        assert!(!run.allowances.activated);
        assert!(run.subs.iter().all(|row| !row.broken));
        branch.trash(inner).unwrap();
        branch.settle().unwrap();
        let saved = serde_json::to_value(active(&branch).unwrap()).unwrap();
        assert_eq!(saved["breaks"]["targets"], serde_json::json!([[first, 0]]));
        let branch = restore(&branch);
        assert!(full(&branch, first).is_none());
        assert!(full(&branch, second).is_some());
    }
}

#[test]
fn skip_next_ice_does_not_break_or_fire_its_rows() {
    let mut g = table();
    install(&mut g, "hadrians_wall");
    install(&mut g, "quandary");
    let driver = install(&mut g, "mass_driver");
    encounter(&mut g, "hq");
    g.apply(full(&g, driver).unwrap()).unwrap();
    pass(&mut g, Window::Movement);
    g = restore(&g);
    pass(&mut g, Window::EncounterIce);
    pass(&mut g, Window::Movement);
    assert!(
        active(&g)
            .unwrap()
            .subs
            .iter()
            .all(|s| !s.broken && !s.fired)
    );
}

#[test]
fn breaking_can_prevent_access_without_preventing_a_successful_run() {
    let mut g = table();
    install(&mut g, "ice_wall");
    let eater = install(&mut g, "eater");
    encounter(&mut g, "hq");
    g.apply(full(&g, eater).unwrap()).unwrap();
    g = restore(&g);
    while g.run.is_some() {
        g.apply(Continue).unwrap();
    }
    assert_eq!(g.this_turn.successful.servers(), ["hq"]);
    assert_eq!(g.this_turn.breached, ["hq"]);
}

#[test]
fn program_prices_depend_on_both_trash_actor_and_origin() {
    let mut g = table();
    let print = id("boi_tata").unwrap();
    let prices = |game: &Game| {
        let b = breaker(game, print).unwrap();
        (b.break_cost, b.pump_cost)
    };
    let installed = install(&mut g, "corroder");
    let mut opponent = g.clone();
    opponent.trash_by(Corp, installed).unwrap();
    assert_eq!(prices(&opponent), (2, 3));
    g.trash_by(Runner, g.runner.hand[0].uid).unwrap();
    assert_eq!(prices(&g), (2, 3));
    g.trash_by(Runner, installed).unwrap();
    g = restore(&g);
    assert_eq!(prices(&g), (1, 2));
    g.serial += 1;
    assert_eq!(prices(&g), (2, 3));
}

#[test]
fn full_break_uninstalls_ice_without_revealing_its_new_hand_handle() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let previous = g.uid(ice);
    let program = install(&mut g, "ankusa");
    encounter(&mut g, "hq");
    g.apply(full(&g, program).unwrap()).unwrap();
    g = restore(&g);
    assert!(g.server("hq").unwrap().ice.is_empty());
    assert!(g.corp.hand.iter().any(|p| p.uid == ice && !p.rezzed));
    assert_ne!(g.uid(ice), previous);
    pass(&mut g, Window::Movement);
    assert_eq!(active(&g).unwrap().passed, 0);
}

#[test]
fn power_limits_a_selective_pump_and_is_debited_once_per_batch() {
    let mut g = table();
    let ice = install(&mut g, "eli_2_0");
    let lady = install(&mut g, "cerberus_lady_h1");
    g.trigger(lady, Event::Installed).unwrap();
    g.settle().unwrap();
    assert_eq!(g.piece(lady).unwrap().power, 4);
    encounter(&mut g, "hq");
    let mut all = restore(&g);
    let entire = full(&all, lady).unwrap();
    assert_eq!(action(&all, &entire)["breakCounter"]["count"], 2);
    all.begin_recording();
    all.apply(entire).unwrap();
    assert_eq!(all.piece(lady).unwrap().power, 2);
    let costs: Vec<_> = all
        .activity()
        .events
        .iter()
        .filter_map(|entry| {
            if let crate::Occurrence::Counter {
                card,
                kind: crate::CounterKind::Power,
                delta,
                remaining,
                ..
            } = &entry.fact
                && card.uid == lady
            {
                assert_eq!(entry.origin.cause, crate::Cause::Card(*card));
                Some((*delta, *remaining))
            } else {
                None
            }
        })
        .collect();
    // Two printed activations each pay one counter. The quote is the sum.
    assert_eq!(costs, [(-1, 3), (-1, 2)]);
    let activations: Vec<_> = all
        .activity()
        .events
        .iter()
        .filter_map(|entry| {
            matches!(entry.fact, crate::Occurrence::Broken { source, .. } if source.uid == lady)
                .then_some(entry.origin.invocation)
        })
        .collect();
    assert_eq!(activations.len(), 2);
    assert_ne!(activations[0], activations[1]);
    assert!(active(&all).unwrap().subs.iter().all(|s| s.broken));

    g.piece_mut(lady).unwrap().power = 1;
    assert!(full(&g, lady).is_none());
    let pump = Encounter(Choice::Pump {
        uid: lady,
        cost: 1,
        amount: 1,
    });
    let quote = action(&g, &pump);
    assert_eq!(quote["breakQuote"]["max"], 2);
    assert_eq!(quote["breakQuote"]["breakCounter"]["count"], 1);
    assert!(
        g.apply_break(pump.clone(), &g.uid(ice), vec![0, 1, 2])
            .is_err()
    );
    g.apply_break(pump, &g.uid(ice), vec![1, 2]).unwrap();
    assert_eq!(g.piece(lady).unwrap().power, 0);
    assert!(!active(&g).unwrap().subs[0].broken);
    assert!(
        g.actions()
            .iter()
            .all(|a| !matches!(a,Encounter(Choice::Break{uid,..}) if *uid==lady))
    );
}

#[test]
fn a_paid_break_retains_its_invocation_until_the_target_is_selected() {
    let mut g = table();
    install(&mut g, "enigma");
    let uid = install(&mut g, "gordian_blade");
    encounter(&mut g, "hq");
    g.begin_recording();
    let before = g.runner.credits;
    g.apply(Encounter(Choice::Break {
        uid,
        cost: 1,
        count: BreakLimit::Fixed(1),
    }))
    .unwrap();
    let payment = g
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, crate::Occurrence::Credits(t) if t.purpose == Some(crate::PaymentReason::Break)))
        .unwrap()
        .origin;
    let mut resumed = restore(&g);
    resumed.begin_recording();
    resumed.apply(Encounter(Choice::Sub(1))).unwrap();
    assert_eq!(resumed.runner.credits, before - 1);
    assert!(resumed.activity().events.iter().any(|entry| {
        entry.origin == payment
            && matches!(&entry.fact, crate::Occurrence::Broken { source, paid: 1, indices, .. }
                if source.uid == uid && indices == &[1])
    }));
}

#[test]
fn sacrificing_a_breaker_commits_cost_before_the_row_prompt() {
    let mut g = table();
    install(&mut g, "enigma");
    let spike = install(&mut g, "crowbar");
    let pay = Encounter(Choice::Break {
        uid: spike,
        cost: 0,
        count: BreakLimit::Fixed(3),
    });
    encounter(&mut g, "hq");
    assert!(!g.actions().contains(&pay));
    install(&mut g, "mimic");
    assert!(g.actions().contains(&pay));
    assert!(full(&g, spike).is_none());
    assert_eq!(
        action(&g, &pay)["breakQuote"]["otherCostMessage"]["key"],
        "Trash this card"
    );
    let paid_by = crate::Source::from(g.piece(spike).unwrap());
    g.begin_recording();
    g.apply(pay).unwrap();
    g = restore(&g);
    g.begin_recording();
    assert!(g.runner.discard.iter().any(|p| p.uid == spike));
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    g.apply(Encounter(Choice::Done)).unwrap();
    assert!(active(&g).unwrap().subs[1].broken);
    assert!(!active(&g).unwrap().subs[0].broken);
    assert!(g.activity().events.iter().any(|entry| matches!(&entry.fact,
        crate::Occurrence::Broken {source, indices, live:1, full:false, ..}
        if *source==paid_by && indices==&[1]
    )));
}

#[test]
fn break_reactions_can_stop_the_next_payment_without_undoing_the_first() {
    for (budget, expected) in [(2, 1), (4, 2)] {
        let mut g = table();
        install(&mut g, "gold_farmer");
        let program = install(&mut g, "corroder");
        g.runner.credits = budget;
        encounter(&mut g, "hq");
        let all = full(&g, program).unwrap();
        g.apply(all).unwrap();
        let g = restore(&g);
        assert_eq!(
            active(&g).unwrap().subs.iter().filter(|s| s.broken).count(),
            expected
        );
        assert_eq!(g.runner.credits, 0);
    }
}

#[test]
fn breaking_two_printed_rows_costs_both_losses_but_granted_rows_are_exempt() {
    let mut g = table();
    let ice = install(&mut g, "gold_farmer");
    let program = install(&mut g, "tycoon");
    encounter(&mut g, "hq");
    let before = g.runner.credits;
    let mut paid = restore(&g);
    paid.apply(full(&g, program).unwrap()).unwrap();
    assert_eq!(paid.runner.credits, before - 3);

    current(&mut g).unwrap().subs.push(Sub {
        granted: true,
        ..Sub::default()
    });
    let use_once = Encounter(Choice::Break {
        uid: program,
        cost: 1,
        count: BreakLimit::Fixed(2),
    });
    g.apply_break(use_once, &g.uid(ice), vec![1, 2]).unwrap();
    assert_eq!(g.runner.credits, before - 2);
    assert!(!active(&g).unwrap().subs[0].broken);
}

#[test]
fn an_ice_income_trigger_uses_the_broken_row_and_not_the_pump() {
    let mut g = table();
    install(&mut g, "bailiff");
    let program = install(&mut g, "corroder");
    encounter(&mut g, "hq");
    let before = g.corp.credits;
    g.apply(Encounter(Choice::Pump {
        uid: program,
        cost: 1,
        amount: 1,
    }))
    .unwrap();
    assert_eq!(g.corp.credits, before);
    let all = full(&g, program).unwrap();
    g.apply(all).unwrap();
    assert_eq!(g.corp.credits, before + 1);
}

#[test]
fn subtype_protection_blocks_only_breaks_and_their_combined_plans() {
    let mut g = table();
    install(&mut g, "swordsman");
    let ai = install(&mut g, "mayfly");
    let killer = install(&mut g, "mimic");
    encounter(&mut g, "hq");
    let pump = Encounter(Choice::Pump {
        uid: ai,
        cost: 1,
        amount: 1,
    });
    assert!(action(&g, &pump).get("breakQuote").is_none());
    g.apply(pump).unwrap();
    assert!(full(&g, ai).is_none());
    assert!(full(&g, killer).is_some());
}

#[test]
fn printed_selection_limits_leave_granted_rows_available() {
    let mut g = table();
    let ice = install(&mut g, "afshar");
    let program = install(&mut g, "buzzsaw");
    encounter(&mut g, "hq");
    current(&mut g).unwrap().subs.push(Sub {
        granted: true,
        ..Sub::default()
    });
    let activation = Encounter(Choice::Break {
        uid: program,
        cost: 1,
        count: BreakLimit::Fixed(2),
    });
    let quote = action(&g, &activation);
    assert_eq!(quote["breakQuote"]["nativeLimit"], 1);
    assert_eq!(quote["breakQuote"]["native"], serde_json::json!([0, 1]));
    assert!(
        g.apply_break(activation.clone(), &g.uid(ice), vec![0, 1])
            .is_err()
    );
    g.apply(activation).unwrap();
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    let mut g = restore(&g);
    assert!(!g.actions().contains(&Encounter(Choice::Sub(0))));
    g.apply(Encounter(Choice::Sub(2))).unwrap();
    assert_eq!(g.break_limits(program).total, 0);
}

#[test]
fn per_ice_and_per_encounter_limits_apply_to_the_physical_copy() {
    let mut g = table();
    let host = install(&mut g, "enigma");
    let first = install(&mut g, "slap_vandal");
    let second = install(&mut g, "slap_vandal");
    g.piece_mut(first).unwrap().host = Some(host);
    g.piece_mut(second).unwrap().host = Some(host);
    encounter(&mut g, "hq");
    let one = Encounter(Choice::Break {
        uid: first,
        cost: 1,
        count: BreakLimit::Fixed(1),
    });
    let two = Encounter(Choice::Break {
        uid: second,
        cost: 1,
        count: BreakLimit::Fixed(1),
    });
    g.apply_break(one.clone(), &g.uid(host), vec![0]).unwrap();
    let mut g = restore(&g);
    assert!(!g.actions().contains(&one));
    assert!(g.actions().contains(&two));
    g.apply(two).unwrap();
    assert_eq!(g.runner.credits, 10);
}

#[test]
fn a_nested_encounter_restores_the_open_window_and_its_break_limits() {
    let mut g = table();
    let host = install(&mut g, "enigma");
    let outer = install(&mut g, "slap_vandal");
    let inner = install(&mut g, "slap_vandal");
    for uid in [outer, inner] {
        g.piece_mut(uid).unwrap().host = Some(host);
    }
    let ability = |uid| {
        Encounter(Choice::Break {
            uid,
            cost: 1,
            count: BreakLimit::Fixed(1),
        })
    };
    encounter(&mut g, "hq");
    g.apply_break(ability(outer), &g.uid(host), vec![0])
        .unwrap();
    let first = active(&g).unwrap().row_id(0).unwrap();
    assert!(active(&g).unwrap().in_priority);

    // A fresh encounter with the same ice grants each copy another use.
    encounter_ice(&mut g, host).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    assert!(g.actions().contains(&ability(outer)));
    g.apply_break(ability(inner), &g.uid(host), vec![1])
        .unwrap();
    let mut g = restore(&g);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();

    let r = active(&g).unwrap();
    assert!(r.in_priority && r.phase == Window::EncounterIce);
    assert_eq!(r.row_id(0), Some(first));
    assert!(r.subs[0].broken && !r.subs[1].broken);
    assert!(!g.actions().contains(&ability(outer)));
    assert!(g.actions().contains(&ability(inner)));
    assert_eq!(g.runner.credits, 10);
}

#[test]
fn bypass_uses_the_printed_subtype_and_preserves_the_old_window() {
    let mut g = table();
    let host = install(&mut g, "enigma");
    let right = install(&mut g, "abagnale");
    let wrong = install(&mut g, "demara");
    encounter(&mut g, "hq");
    assert!(!g.actions().contains(&Action::Ability {
        uid: wrong,
        index: 0
    }));
    g.apply(Action::Ability {
        uid: right,
        index: 0,
    })
    .unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == right));
    let mut g = restore(&g);
    assert_eq!(active(&g).unwrap().phase, Window::Displaced);
    assert_eq!(active(&g).unwrap().bypassed, Some(host));
    pass(&mut g, Window::Movement);
    assert_eq!(g.runner.clicks, 3);
    assert_eq!(active(&g).unwrap().passed, 1);
}

#[test]
fn counter_pump_plans_spend_exactly_the_required_balance() {
    for (ice, print, kind, n) in [
        ("hadrians_wall", "propeller", "power", 4),
        ("hammer", "hantu", "virus", 1),
    ] {
        let mut g = table();
        let ice = install(&mut g, ice);
        let program = install(&mut g, print);
        g.trigger(program, Event::Installed).unwrap();
        g.settle().unwrap();
        encounter(&mut g, "hq");
        let pump = Encounter(Choice::Pump {
            uid: program,
            cost: 0,
            amount: 2,
        });
        let expected = serde_json::json!({"type":kind,"count":n});
        let shortcut = full(&g, program).unwrap();
        assert_eq!(action(&g, &shortcut)["counterBoost"], expected);
        assert_eq!(action(&g, &pump)["breakQuote"]["counterBoost"], expected);
        let mut all = restore(&g);
        all.apply(shortcut).unwrap();
        assert!(active(&all).unwrap().subs.iter().all(|s| s.broken));
        g.begin_recording();
        g.apply_break(pump, &g.uid(ice), vec![0]).unwrap();
        let mut charged = Vec::new();
        let mut boosts = Vec::new();
        for e in &g.activity().events {
            match e.fact {
                crate::Occurrence::Counter {
                    card, delta: -1, ..
                } if card.uid == program => {
                    charged.push(e.id);
                }
                crate::Occurrence::Boost { source, .. } if source.uid == program => {
                    boosts.push(e.parent.expect("counter consumed by this pump"));
                }
                _ => {}
            }
        }
        assert_eq!(charged.len(), n);
        assert_eq!(boosts, charged);
        assert_eq!(g.runner.credits, 11);
        let p = g.piece(program).unwrap();
        assert_eq!(p.power + p.virus, if kind == "virus" { 1 } else { 0 });
        assert!(active(&g).unwrap().subs[0].broken);
        assert!(!active(&g).unwrap().subs[1].broken);
    }
}

#[test]
fn ordinary_and_discounted_breaks_remain_distinct_across_restore() {
    let mut g = table();
    let ice = install(&mut g, "enigma");
    let uid = install(&mut g, "euler");
    let serial = g.serial;
    g.piece_mut(uid).unwrap().installed = serial;
    encounter(&mut g, "hq");
    let ordinary = Encounter(Choice::Break {
        uid,
        cost: 2,
        count: BreakLimit::Fixed(2),
    });
    let free = Encounter(Choice::Alternate { uid, cost: 0 });
    assert!(g.actions().contains(&ordinary));
    assert!(g.actions().contains(&free));
    assert!(action(&g, &ordinary).get("breakQuote").is_none());
    assert!(g.apply_break(ordinary, &g.uid(ice), vec![1]).is_err());
    let all = full(&g, uid).unwrap();
    assert_eq!(action(&g, &all)["creditCost"], 0);
    g.apply_break(free.clone(), &g.uid(ice), vec![1]).unwrap();
    let mut g = restore(&g);
    g.apply(free).unwrap();
    assert_eq!(g.runner.credits, 12);
}

#[test]
fn hammer_ignores_killer_breaks_when_counting_the_shared_other_allowance() {
    let mut g = table();
    let host = install(&mut g, "hammer");
    let killer = install(&mut g, "alias");
    let ai = install(&mut g, "mayfly");
    let another = install(&mut g, "crypsis");
    encounter(&mut g, "hq");
    for uid in [killer, ai] {
        let pump = g
            .actions()
            .into_iter()
            .find(|a| matches!(a,Encounter(Choice::Pump{uid:key,..}) if *key==uid))
            .unwrap();
        let row = if uid == killer { 0 } else { 1 };
        g.apply_break(pump, &g.uid(host), vec![row]).unwrap();
    }
    assert_eq!(g.break_limits(another).total, 0);
    assert!(full(&g, killer).is_some());
}

#[test]
fn turn_start_growth_accepts_restricted_ability_credits_after_restore() {
    for funded in [false, true] {
        let mut g = table();
        let uid = install(&mut g, "darwin");
        let host = install(&mut g, "cloak");
        g.runner.credits = 0;
        g.piece_mut(host).unwrap().credits = i16::from(funded);
        g.trigger(uid, trace7_cards::Event::TurnStarted).unwrap();
        g.settle().unwrap();
        if funded {
            assert!(g.actions().contains(&Action::Answer(true)));
            let mut declined = restore(&g);
            declined.apply(Action::Answer(false)).unwrap();
            assert_eq!(declined.piece(host).unwrap().credits, 1);
            assert_eq!(strength(&declined, uid), Some(0));
            g = restore(&g);
            g.apply(Action::Answer(true)).unwrap();
        } else {
            assert!(g.prompt.is_none());
        }
        assert_eq!(strength(&g, uid), Some(i16::from(funded)));
        assert_eq!(g.piece(host).unwrap().credits, 0);
        assert_eq!(g.runner.credits, 0);
    }
}

#[test]
fn encounter_upkeep_belongs_only_to_the_copy_that_broke() {
    for counters in [0, 1] {
        let mut g = table();
        install(&mut g, "ice_wall");
        let used = install(&mut g, "crypsis");
        let other = install(&mut g, "crypsis");
        g.piece_mut(used).unwrap().virus = counters;
        encounter(&mut g, "hq");
        g.apply(full(&g, used).unwrap()).unwrap();
        while g.prompt.is_none() && g.run.as_ref().is_some_and(|r| r.phase != Window::Movement) {
            g.apply(Continue).unwrap();
        }
        if counters > 0 {
            let accept = Action::Answer(true);
            assert_eq!(action(&g, &accept)["mode"], "virus");
            let mut decline = restore(&g);
            decline.apply(Action::Answer(false)).unwrap();
            assert!(decline.runner.discard.iter().any(|p| p.uid == used));
            g = restore(&g);
            g.apply(accept).unwrap();
            assert_eq!(g.piece(used).unwrap().virus, 0);
            assert!(g.rig.iter().any(|p| p.uid == used));
        } else {
            assert!(g.runner.discard.iter().any(|p| p.uid == used));
        }
        assert!(g.rig.iter().any(|p| p.uid == other));
    }
}

#[test]
fn exact_batch_enforces_a_pair_unless_only_one_target_remains() {
    let mut g = table();
    let ice = install(&mut g, "enigma");
    let uid = install(&mut g, "savant");
    let pair = Encounter(Choice::Break {
        uid,
        cost: 2,
        count: BreakLimit::Fixed(2),
    });
    encounter(&mut g, "hq");
    assert_eq!(action(&g, &pair)["breakQuote"]["fixedBatch"], true);
    assert!(g.apply_break(pair.clone(), &g.uid(ice), vec![1]).is_err());
    let mut legacy = g.clone();
    legacy.pool_version = 5;
    assert!(
        legacy
            .apply_break(pair.clone(), &legacy.uid(ice), vec![1])
            .is_err()
    );
    legacy
        .apply_break(pair.clone(), &legacy.uid(ice), vec![0, 1])
        .unwrap();
    assert!(active(&legacy).unwrap().subs.iter().all(|s| s.broken));
    let mut direct = g.clone();
    direct
        .apply_break(pair.clone(), &g.uid(ice), vec![0, 1])
        .unwrap();
    g.apply(pair).unwrap();
    g = restore(&g);
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    for game in [direct, g] {
        assert_eq!(game.runner.credits, 10);
        assert!(
            active(&game)
                .unwrap()
                .subs
                .iter()
                .all(|s| s.by == Some(uid))
        );
    }
}

#[test]
fn virus_paid_breaks_pay_only_for_selected_rows_after_tag_trigger() {
    let mut g = table();
    let ice = install(&mut g, "rototurret");
    let uid = install(&mut g, "god_of_war");
    g.trigger(uid, trace7_cards::Event::TurnStarted).unwrap();
    g.settle().unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.tags, 1);
    encounter(&mut g, "hq");
    let all = full(&g, uid).unwrap();
    assert_eq!(action(&g, &all)["breakCounter"]["count"], 2);
    let mut quick = restore(&g);
    quick.apply(all).unwrap();
    assert_eq!(quick.piece(uid).unwrap().virus, 0);
    let first = Encounter(Choice::Break {
        uid,
        cost: 0,
        count: BreakLimit::Fixed(1),
    });
    assert_eq!(
        action(&g, &first)["breakQuote"]["breakCounter"]["type"],
        "virus"
    );
    g.apply_break(first, &g.uid(ice), vec![1]).unwrap();
    assert_eq!(g.runner.credits, 12);
    assert_eq!(g.piece(uid).unwrap().virus, 1);
    assert!(!active(&g).unwrap().subs[0].broken);
}

#[test]
fn hosted_reductions_follow_the_ice_and_respect_its_floor() {
    let mut g = table();
    let inner = install(&mut g, "ice_wall");
    let lot = install(&mut g, "lotus_field");
    let outer = install(&mut g, "hadrians_wall");
    let monkey = install(&mut g, "monkeywrench");
    g.piece_mut(monkey).unwrap().host = Some(outer);
    assert_eq!(strength(&g, outer), Some(5));
    assert_eq!(strength(&g, inner), Some(0));
    assert_eq!(strength(&g, lot), Some(4));
    let chisel = install(&mut g, "chisel");
    g.piece_mut(chisel).unwrap().host = Some(outer);
    g = restore(&g);
    encounter(&mut g, "hq");
    assert_eq!(g.piece(chisel).unwrap().virus, 1);
    assert_eq!(strength(&g, outer), Some(4));
}

#[test]
fn a_forced_encounter_orders_hosted_traces_and_heap_installs_by_active_seat() {
    let decline = Action::Runner(runner::Choice::Confirm(false));
    for active in [Runner, Corp] {
        let mut g = table();
        g.active = active;
        g.side = active;
        let ice = install(&mut g, "enigma");
        let copies = std::array::from_fn::<_, 2, _>(|_| {
            let mut operation = g.corp.hand.pop().unwrap();
            operation.id = id("eavesdrop").unwrap();
            let uid = operation.uid;
            g.attach_condition(operation, ice).unwrap();
            uid
        });
        let mut breaker = g.runner.deck.pop().unwrap();
        breaker.id = id("black_orchestra").unwrap();
        breaker.faceup = true;
        let uid = breaker.uid;
        g.runner.discard.push(breaker);
        forced::encounter_ice(&mut g, ice).unwrap();
        g.settle().unwrap();
        for seat in [active, active.other()] {
            assert_eq!(g.side, seat);
            g = restore(&g);
            if seat == Runner {
                assert!(g.actions().contains(&decline));
                assert!(g.trigger_order().is_empty());
                assert_eq!(g.runner.tags, if active == Runner { 0 } else { 2 });
                g.apply(decline.clone()).unwrap();
            } else {
                assert_eq!(g.actions(), copies.map(Action::Select));
                g.apply(Action::Select(copies[1])).unwrap();
                for _ in 0..2 {
                    assert_eq!(g.side, Corp);
                    g.apply(Action::Bid(0)).unwrap();
                    assert_eq!(g.side, Runner);
                    g.apply(Action::Bid(0)).unwrap();
                }
            }
        }
        assert_eq!(g.runner.tags, 2);
        assert!(g.runner.discard.iter().any(|p| p.uid == uid));
        assert_eq!(g.phase_name(), "encounter-ice");
        assert!(g.actions().contains(&Continue));
    }
}

#[test]
fn losing_the_encountered_ice_cancels_the_remaining_heap_installs() {
    use runner::Choice::{Confirm, Order};

    let mut g = table();
    let ice = install(&mut g, "afshar");
    let chisel = install(&mut g, "chisel");
    let p = g.piece_mut(chisel).unwrap();
    p.host = Some(ice);
    p.virus = 1;
    assert_eq!(strength(&g, ice), Some(0));
    let [first, second] = std::array::from_fn(|_| {
        let mut copy = g.runner.deck.pop().unwrap();
        copy.id = id("black_orchestra").unwrap();
        copy.faceup = true;
        let uid = copy.uid;
        g.runner.discard.push(copy);
        uid
    });
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Action::Runner(Order(first))).unwrap();
    g.apply(Action::Runner(Confirm(false))).unwrap();
    let mut g = restore(&g);
    assert!(g.actions().contains(&Action::Runner(Order(second))));
    g.apply(Action::Runner(Order(chisel))).unwrap();
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
    assert_eq!(g.corp.discard.last().unwrap().uid, ice);
    assert_eq!(
        g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [first, second, chisel]
    );
    assert!(!g.actions().contains(&Action::Runner(Confirm(true))));
}

#[test]
fn zero_on_entry_trashes_the_host_but_reaching_zero_mid_encounter_does_not() {
    for initial in [0, 1] {
        let mut g = table();
        let host = install(&mut g, "ice_wall");
        let chisel = install(&mut g, "chisel");
        let p = g.piece_mut(chisel).unwrap();
        p.host = Some(host);
        p.virus = initial;
        g.apply(Action::Run("hq".into())).unwrap();
        if initial > 0 {
            // Chisel destroys the ice before paid priority ever opens.
            pass(&mut g, Window::Movement);
            assert!(g.corp.discard.iter().any(|p| p.uid == host));
            assert!(g.runner.discard.iter().any(|p| p.uid == chisel));
        } else {
            pass(&mut g, Window::EncounterIce);
            assert_eq!(strength(&g, host), Some(0));
            assert!(g.installed().any(|p| p.uid == host));
        }
    }
}

#[test]
fn charge_only_after_the_first_activation_against_the_host() {
    let mut g = table();
    let host = install(&mut g, "enigma");
    let cap = install(&mut g, "flux_capacitor");
    g.piece_mut(cap).unwrap().host = Some(host);
    let breaker = install(&mut g, "study_guide");
    g.piece_mut(breaker).unwrap().power = 3;
    encounter(&mut g, "hq");
    let pay = Encounter(Choice::Break {
        uid: breaker,
        cost: 1,
        count: BreakLimit::Fixed(1),
    });
    g.apply_break(pay.clone(), &g.uid(host), vec![0]).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Pick(breaker)))
        .unwrap();
    assert_eq!(g.piece(breaker).unwrap().power, 4);
    g.apply(pay).unwrap();
    assert!(g.runner_pending.is_none());
}

#[test]
fn program_recurring_balances_respect_server_and_payment_target() {
    use crate::pay;
    let mut g = table();
    let cev = install(&mut g, "cezve");
    let par = install(&mut g, "paricia");
    let mult = install(&mut g, "multithreader");
    for uid in [cev, par, mult] {
        g.piece_mut(uid).unwrap().credits = 2;
    }
    let asset = install(&mut g, "pad_campaign");
    let other = install(&mut g, "enigma");
    let hardware = install(&mut g, "endurance");
    assert_eq!(pay::ability(&g, mult), 14);
    assert_eq!(pay::ability(&g, hardware), 12);
    g.apply(Action::Run("hq".into())).unwrap();
    assert_eq!(pay::ordinary(&g), 14);
    assert_eq!(pay::ability(&g, mult), 16);
    g.run.as_mut().unwrap().breach.access = Some(asset);
    assert_eq!(pay::trash(&g), 16);
    g.run.as_mut().unwrap().breach.access = Some(other);
    assert_eq!(pay::trash(&g), 14);
    g.run.as_mut().unwrap().server = "remote1".into();
    assert_eq!(pay::trash(&g), 12);
}

#[test]
fn returning_a_breaker_requires_every_row_from_that_copy_and_a_separate_payment() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let uid = install(&mut g, "saker");
    let other = install(&mut g, "saker");
    let derez = Action::Ability { uid, index: 0 };
    encounter(&mut g, "hq");
    assert!(!g.actions().contains(&derez));
    g.apply(full(&g, uid).unwrap()).unwrap();
    let mut g = restore(&g);
    assert!(!g.actions().contains(&Action::Ability {
        uid: other,
        index: 0
    }));
    g.runner.credits = 1;
    assert!(!g.actions().contains(&derez));
    g.runner.credits = 2;
    g.apply(derez).unwrap();
    assert_eq!(g.runner.credits, 0);
    assert!(!g.piece(ice).unwrap().rezzed);
    assert!(g.runner.hand.iter().any(|p| p.uid == uid));
}

#[test]
fn strength_limited_interface_must_pay_to_weaken_before_it_can_break() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let uid = install(&mut g, "wyrm");
    encounter(&mut g, "hq");
    assert!(full(&g, uid).is_none());
    let weaken = Action::Ability { uid, index: 0 };
    assert_eq!(action(&g, &weaken)["creditCost"], 1);
    g.apply(weaken).unwrap();
    assert_eq!(strength(&g, ice), Some(0));
    let mut g = restore(&g);
    g.apply(full(&g, uid).unwrap()).unwrap();
    assert_eq!(g.runner.credits, 8);
}

#[test]
fn bypass_selects_a_physical_hidden_copy_and_pays_per_encountered_row() {
    let mut g = table();
    install(&mut g, "hadrians_wall");
    let ice = install(&mut g, "hadrians_wall");
    g.piece_mut(ice).unwrap().rezzed = false;
    let source = install(&mut g, "femme_fatale");
    g.trigger(source, Event::Installed).unwrap();
    g.settle().unwrap();
    let pick = Action::Runner(runner::Choice::Pick(ice));
    let row = action(&g, &pick);
    assert_eq!(row["pickPurpose"], "markIce");
    assert!(row["id"].is_null());
    let mut g = restore(&g);
    g.apply(pick).unwrap();
    for seat in [Corp, Runner] {
        let v = crate::view::view(&g, seat, &g.actions());
        assert_eq!(v["choices"][0]["card"], g.uid(ice));
        assert_eq!(v["choices"][0]["source"], g.uid(source));
    }
    let mut reset = g.clone();
    reset.return_to_hand(ice).unwrap();
    assert!(crate::view::view(&reset, Runner, &[])["choices"].is_null());
    g.piece_mut(ice).unwrap().rezzed = true;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Bypass);
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.credits, 10);
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
    pass(&mut g, Window::EncounterIce);
    assert_ne!(active(&g).unwrap().ice, Some(ice));
}

#[test]
fn full_break_supplies_the_last_counter_for_a_later_barrier_bypass() {
    let mut g = table();
    install(&mut g, "ice_wall");
    install(&mut g, "ice_wall");
    let uid = install(&mut g, "curupira");
    g.piece_mut(uid).unwrap().power = 2;
    encounter(&mut g, "hq");
    g.apply(full(&g, uid).unwrap()).unwrap();
    assert_eq!(g.piece(uid).unwrap().power, 3);
    pass(&mut g, Window::Movement);
    pass(&mut g, Window::Bypass);
    let mut g = restore(&g);
    let before = g.runner.credits;
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.piece(uid).unwrap().power, 0);
    assert_eq!(g.runner.credits, before);
    assert_eq!(passed_count(&g), 2);
}

#[test]
fn a_counter_and_a_trash_mode_cannot_share_a_multi_activation_payment() {
    let mut g = table();
    let ice = install(&mut g, "tithe");
    let uid = install(&mut g, "revolver");
    g.trigger(uid, Event::Installed).unwrap();
    g.settle().unwrap();
    assert_eq!(g.piece(uid).unwrap().power, 6);
    encounter(&mut g, "hq");
    let power = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Break { uid: source, .. }) if *source == uid))
        .unwrap();
    let trash = Action::Ability { uid, index: 0 };
    assert!(g.actions().contains(&trash));
    let seat = g.observe(Runner, &g.actions()).unwrap();
    let modes = seat
        .offers
        .iter()
        .filter_map(|o| o.ability_mode)
        .collect::<Vec<_>>();
    assert_eq!(modes, ["power", "trash"]);
    assert_eq!(action(&g, &power)["abilityMode"], "power");
    assert_eq!(action(&g, &trash)["abilityMode"], "trash");
    assert_eq!(action(&g, &trash)["breakQuote"]["max"], 1);
    assert!(
        g.apply_break(trash.clone(), &g.uid(ice), vec![0, 1])
            .is_err()
    );
    g.apply_break(power, &g.uid(ice), vec![1]).unwrap();
    assert_eq!(g.piece(uid).unwrap().power, 5);
    let mut g = restore(&g);
    g.apply(trash).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == uid));
    assert!(active(&g).unwrap().subs.iter().all(|row| row.broken));
}

#[test]
fn power_purchase_hides_unrezzed_strength_and_commits_once_after_split_funding() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let source = install(&mut g, "atman");
    let credits = install(&mut g, "multithreader");
    g.piece_mut(credits).unwrap().credits = 2;
    g.manual_funding[Runner as usize] = true;
    let buy = |n| Action::Runner(runner::Choice::Amount(n));

    let mut hidden = g.clone();
    hidden.piece_mut(ice).unwrap().rezzed = false;
    hidden.trigger(source, Event::Installed).unwrap();
    hidden.settle().unwrap();
    assert_eq!(action(&hidden, &buy(4))["amountOffer"]["preferred"], true);

    g.trigger(source, Event::Installed).unwrap();
    g.settle().unwrap();
    assert_eq!(action(&g, &buy(1))["amountOffer"]["preferred"], true);
    g.apply(buy(2)).unwrap();
    assert!(g.funding.is_some());
    assert_eq!(strength(&g, source), Some(0));
    let mut g = restore(&g);
    g.apply(Action::Funding(1)).unwrap();
    assert_eq!(g.piece(credits).unwrap().credits, 1);
    assert_eq!(g.runner.credits, 11);
    assert_eq!(strength(&g, source), Some(2));
    encounter(&mut g, "hq");
    assert!(full(&g, source).is_none());
    g.piece_mut(ice).unwrap().advancement = 1;
    assert!(full(&g, source).is_some());
}

#[test]
fn temporary_counter_budget_reserves_boost_credits_and_expires_on_runner_turn_end() {
    let mut g = table();
    install(&mut g, "hadrians_wall");
    let source = install(&mut g, "mammon");
    g.trigger(source, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    let buy = Action::Runner(runner::Choice::Amount(2));
    assert_eq!(action(&g, &buy)["amountOffer"]["preferred"], true);
    let mut g = restore(&g);
    g.apply(buy).unwrap();
    assert_eq!(g.piece(source).unwrap().power, 2);
    runner::turn_end(&mut g).unwrap();
    g.settle().unwrap();
    assert_eq!(g.piece(source).unwrap().power, 0);
}

#[test]
fn repeated_central_breaches_offer_extra_cards_without_spending_viruses() {
    for (server, print) in [("hq", "nerve_agent"), ("rd", "medium")] {
        let mut g = table();
        let source = install(&mut g, print);
        g.piece_mut(source).unwrap().virus = 4;
        g.apply(Action::Run(server.into())).unwrap();
        for _ in 0..24 {
            if g.runner_pending.is_some() {
                break;
            }
            g.apply(Continue).unwrap();
        }
        assert_eq!(g.piece(source).unwrap().virus, 5);
        let choose = |n| Action::Runner(runner::Choice::Amount(n));
        assert_eq!(action(&g, &choose(4))["amountOffer"]["preferred"], true);
        assert!(!g.actions().contains(&choose(5)));
        let mut g = restore(&g);
        g.apply(choose(2)).unwrap();
        assert_eq!(active(&g).unwrap().breach.total, 3);
        assert_eq!(g.piece(source).unwrap().virus, 5);
    }
}

#[test]
fn a_stealth_payment_can_buy_all_rows_or_just_the_chosen_set() {
    for (name, count) in [("dai_v", 2), ("switchblade", 1)] {
        let mut g = table();
        let ice = install(&mut g, "tithe");
        let uid = install(&mut g, name);
        encounter(&mut g, "hq");
        let use_card = Action::Ability { uid, index: 0 };
        assert!(!g.actions().contains(&use_card));
        let credits = install(&mut g, "penumbral_toolkit");
        g.piece_mut(credits).unwrap().credits = 3;
        if name == "switchblade" {
            g.apply(Encounter(Choice::Pump {
                uid,
                cost: 1,
                amount: 7,
            }))
            .unwrap();
        }
        assert!(g.actions().contains(&use_card));
        let mut g = restore(&g);
        let observed = g.observe(g.side, &g.actions()).unwrap();
        let tool = observed.rig.iter().find(|p| p.uid == g.uid(uid)).unwrap();
        assert_eq!(tool.stealth, if name == "switchblade" { 2 } else { 3 });
        if name == "switchblade" {
            assert_eq!(action(&g, &use_card)["breakQuote"]["price"], 1);
            g.apply_break(use_card, &g.uid(ice), vec![1]).unwrap();
        } else {
            assert!(action(&g, &use_card)["breakQuote"].is_null());
            g.apply(use_card).unwrap();
        }
        assert_eq!(
            active(&g).unwrap().subs.iter().filter(|s| s.broken).count(),
            count
        );
        assert_eq!(g.piece(credits).unwrap().credits, 1);
        assert_eq!(g.runner.credits, 12);
    }
}

#[test]
fn bypass_by_trash_pays_the_installed_source_and_skips_damage() {
    let mut g = table();
    install(&mut g, "tithe");
    let uid = install(&mut g, "laser_pointer");
    let hand = g.runner.hand.len();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Bypass);
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == uid));
    assert_eq!(g.runner.hand.len(), hand);
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
}

#[test]
fn hosted_income_checks_the_physical_ice_at_pass_and_the_attacked_server_at_success() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    g.piece_mut(ice).unwrap().rezzed = false;
    let other = install(&mut g, "enigma");
    let p = g.take(other).unwrap();
    g.server_mut("rd").unwrap().ice.push(p);
    for print in ["kyuban", "stowaway"] {
        for host in [ice, other] {
            let uid = install(&mut g, print);
            g.piece_mut(uid).unwrap().host = Some(host);
        }
    }
    let before = g.runner.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Movement);
    assert_eq!(g.runner.credits, before + 2);
    let mut g = restore(&g);
    pass(&mut g, Window::Access);
    assert_eq!(g.runner.credits, before + 4);
}

#[test]
fn second_click_gain_during_runs_returns_the_program_to_grip() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let uid = install(&mut g, "pichacao");
    g.piece_mut(uid).unwrap().host = Some(ice);
    g.gain_clicks(Runner, 2).unwrap();
    g.piece_mut(ice).unwrap().rezzed = false;
    g.apply(Action::Run("hq".into())).unwrap();
    assert_eq!(g.run_click_gains(), 0);
    let mut first = g.clone();
    g.gain_clicks(Runner, 2).unwrap();
    assert_eq!(g.run_click_gains(), 1);
    for game in [&mut first, &mut g] {
        for _ in 0..10 {
            if game.actions().contains(&Action::Answer(true)) {
                break;
            }
            game.apply(Continue).unwrap();
        }
        let before = game.runner.clicks;
        *game = restore(game);
        game.apply(Action::Answer(true)).unwrap();
        assert_eq!(game.runner.clicks, before + 1);
    }
    assert!(first.rig.iter().any(|p| p.uid == uid));
    assert!(
        g.runner
            .hand
            .iter()
            .any(|p| p.uid == uid && p.host.is_none())
    );
}

#[test]
fn subtype_choice_follows_the_encounter_across_save_and_enables_a_new_interface() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let program = install(&mut g, "pelangi");
    g.piece_mut(program).unwrap().virus = 2;
    let killer = install(&mut g, "carmen");
    encounter(&mut g, "hq");
    assert!(full(&g, killer).is_none());
    let add = Action::Ability {
        uid: program,
        index: 0,
    };
    g.apply(add.clone()).unwrap();
    let mut g = restore(&g);
    let choose = runner::subtype_choice;
    assert_eq!(g.actions().len(), 21);
    assert_eq!(action(&g, &choose("barrier"))["message"]["present"], true);
    assert_eq!(action(&g, &choose("sentry"))["message"]["type"], "sentry");
    g.apply(choose("sentry")).unwrap();
    assert_eq!(g.piece(program).unwrap().virus, 1);
    assert!(!g.actions().contains(&add));
    let mut g = restore(&g);
    assert!(g.ice_has_type(g.piece(ice).unwrap(), "sentry"));
    g.apply(full(&g, killer).unwrap()).unwrap();
    pass(&mut g, Window::Movement);
    assert!(!g.ice_has_type(g.piece(ice).unwrap(), "sentry"));
}

#[test]
fn pelangi_uses_the_saved_pool_and_the_granted_name_expires_on_movement() {
    for version in [1, 4, 5, trace7_catalog::CURRENT_CARD_POOL] {
        let mut g = table();
        g.pool_version = version;
        let ice = install(&mut g, "eli_1_0");
        let pelangi = install(&mut g, "pelangi");
        let breaker = install(&mut g, "sadyojata");
        g.piece_mut(pelangi).unwrap().virus = 2;
        encounter(&mut g, "hq");
        assert!(full(&g, breaker).is_none());
        g.apply(Action::Ability {
            uid: pelangi,
            index: 0,
        })
        .unwrap();
        let menu = g.actions();
        let offers: Vec<_> = menu.iter().map(|a| action(&g, a)).collect();
        let mut g = restore(&g);
        assert_eq!(
            offers,
            g.actions()
                .iter()
                .map(|a| action(&g, a))
                .collect::<Vec<_>>()
        );
        let psi = runner::subtype_choice("psi");
        assert_eq!(menu.len(), if version < 5 { 11 } else { 21 });
        assert_eq!(menu.contains(&psi), version >= 5);
        assert!(g.apply(Action::Runner(runner::Choice::Amount(0))).is_err());
        if version < 5 {
            assert!(g.apply(psi).is_err());
            assert_eq!(g.actions(), menu);
        } else {
            let mut approved = g.clone();
            approved.apply(psi).unwrap();
            assert!(approved.ice_has_type(approved.piece(ice).unwrap(), "psi"));
        }
        let granted = if version < 5 { "sentry" } else { "next" };
        g.apply(runner::subtype_choice(granted)).unwrap();
        let mut g = restore(&g);
        assert!(g.ice_has_type(g.piece(ice).unwrap(), granted));
        g.apply(full(&g, breaker).unwrap()).unwrap();
        pass(&mut g, Window::Movement);
        assert!(!g.ice_has_type(g.piece(ice).unwrap(), granted));
    }
}

#[test]
fn host_rez_and_derez_income_waits_for_the_selected_ice() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let other = install(&mut g, "enigma");
    let uid = install(&mut g, "saci");
    g.piece_mut(uid).unwrap().host = Some(ice);
    g.piece_mut(ice).unwrap().rezzed = false;
    let before = g.runner.credits;
    g.derez(other).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.credits, before);
    g.rez(ice, 1).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.credits, before + 3);
    let mut g = restore(&g);
    g.derez(ice).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.credits, before + 6);
}

#[test]
fn printed_install_restrictions_apply_to_stack_and_heap_quotes() {
    let mut g = table();
    let virus = id("tapwrm").unwrap();
    g.runner.deck[0].id = virus;
    let mut copy = g.runner.deck.pop().unwrap();
    copy.id = virus;
    g.runner.discard.push(copy);
    g.this_turn.successful.push("remote1".into());
    assert_eq!(runner::programs(&g).count(), 0);
    assert_eq!(runner::heap_programs(&g).count(), 0);
    g.this_turn.successful.push("archives".into());
    assert_eq!(runner::programs(&g).count(), 1);
    assert_eq!(runner::heap_programs(&g).count(), 1);
    let before = g.runner.credits;
    let source = install(&mut g, "tapwrm");
    g.corp.credits = 14;
    g.trigger(source, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.credits, before + 2);
}

#[test]
fn a_paid_derez_needs_every_row_broken_but_not_by_its_source() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let breaker = install(&mut g, "corroder");
    let uid = install(&mut g, "crescentus");
    let act = Action::Ability { uid, index: 0 };
    encounter(&mut g, "hq");
    assert!(!g.actions().contains(&act));
    g.apply(full(&g, breaker).unwrap()).unwrap();
    let mut g = restore(&g);
    g.apply(act).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == uid));
    assert!(!g.piece(ice).unwrap().rezzed);
}

#[test]
fn losing_credits_rewards_once_per_loss_and_never_on_payment_or_an_empty_pool() {
    let mut g = table();
    install(&mut g, "ixodidae");
    let before = g.runner.credits;
    g.corp.credits = 4;
    g.pay(Corp, 1).unwrap();
    assert_eq!(g.runner.credits, before);
    g.gain(Corp, -6).unwrap();
    assert_eq!(g.corp.credits, 0);
    assert_eq!(g.runner.credits, before + 1);
    g.lose_credits(Corp, 2);
    assert_eq!(g.runner.credits, before + 1);
    g.purge().unwrap();
    g.settle().unwrap();
    g.gain(Corp, 2).unwrap();
    g.lose_credits(Corp, 1);
    assert_eq!(g.runner.credits, before + 1);
}

#[test]
fn one_trash_event_tracks_actor_and_previous_zone_independently() {
    let mut g = table();
    let consume = install(&mut g, "consume");
    let digger = install(&mut g, "gravedigger");
    let act = |uid| Action::Ability { uid, index: 0 };
    assert!(!g.actions().contains(&act(consume)));
    let ice = install(&mut g, "ice_wall");
    g.trash_by(Corp, ice).unwrap();
    g.settle().unwrap();
    assert_eq!(g.piece(digger).unwrap().virus, 1);
    assert_eq!(g.piece(consume).unwrap().virus, 0);
    let operation = g.corp.hand[0].uid;
    g.trash_by(Runner, operation).unwrap();
    g.settle().unwrap();
    assert_eq!(g.piece(consume).unwrap().virus, 0);
    let mut declined = restore(&g);
    declined.apply(Action::Answer(false)).unwrap();
    assert_eq!(declined.piece(consume).unwrap().virus, 0);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.piece(digger).unwrap().virus, 1);
    assert_eq!(g.piece(consume).unwrap().virus, 1);
    let mut fork = restore(&g);
    let deck = fork.corp.deck.len();
    fork.apply(act(digger)).unwrap();
    assert_eq!(fork.corp.deck.len(), deck - 1);
    assert_eq!(fork.piece(digger).unwrap().virus, 0);
    assert_eq!(fork.piece(consume).unwrap().virus, 1);
    let credits = g.runner.credits;
    g.apply(act(consume)).unwrap();
    assert_eq!(g.runner.credits, credits + 2);
    assert_eq!(g.piece(consume).unwrap().virus, 0);
}

#[test]
fn banked_income_cashes_out_the_pre_trash_amount_after_restore() {
    let mut g = table();
    let uid = install(&mut g, "bankroll");
    g.piece_mut(uid).unwrap().credits = 3;
    g.trigger(uid, Event::SuccessfulRun).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.piece(uid).unwrap().credits, 4);
    let before = g.runner.credits;
    g.phase = Phase::Response;
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert_eq!(g.runner.credits, before + 4);
    assert!(
        g.runner
            .discard
            .iter()
            .any(|p| p.uid == uid && p.credits == 0)
    );
}

#[test]
fn exposing_unrezzed_ice_during_approach_offers_an_escape_once_per_run() {
    let mut g = table();
    let inside = install(&mut g, "enigma");
    let outside = install(&mut g, "ice_wall");
    for uid in [inside, outside] {
        g.piece_mut(uid).unwrap().rezzed = false;
    }
    install(&mut g, "snitch");
    let breaker = install(&mut g, "aumakua");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::ApproachIce);
    assert!(!g.piece(outside).unwrap().runner_seen);
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.piece(outside).unwrap().runner_seen);
    assert!(!g.piece(outside).unwrap().rezzed);
    assert_eq!(g.piece(breaker).unwrap().virus, 1);
    let mut jack = restore(&g);
    jack.apply(Action::Answer(true)).unwrap();
    assert!(jack.run.is_none());
    g.apply(Action::Answer(false)).unwrap();
    pass(&mut g, Window::Movement);
    pass(&mut g, Window::ApproachIce);
    assert_eq!(active(&g).unwrap().ice, Some(inside));
    assert!(!g.actions().contains(&Action::Answer(true)));
    assert!(!g.piece(inside).unwrap().runner_seen);
}

#[test]
fn blocked_exposure_withholds_identity_and_only_clean_breaches_grow_strength() {
    let mut g = table();
    let blocked = install(&mut g, "ice_wall");
    install(&mut g, "underway_grid");
    let uid = install(&mut g, "aumakua");
    g.piece_mut(blocked).unwrap().rezzed = false;
    g.expose(blocked).unwrap();
    g.settle().unwrap();
    assert!(!g.piece(blocked).unwrap().runner_seen);
    assert_eq!(g.piece(uid).unwrap().virus, 0);
    let mut steal = restore(&g);
    steal.corp.deck[0].id = id("offworld_office").unwrap();
    steal.apply(Action::Run("rd".into())).unwrap();
    pass(&mut steal, Window::Access);
    steal.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(steal.piece(uid).unwrap().virus, 0);
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    let mut g = restore(&g);
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert_eq!(g.piece(uid).unwrap().virus, 1);
}

#[test]
fn aumakua_checks_the_entire_breach_even_when_installed_during_it() {
    let mut g = table();
    let upgrade = install(&mut g, "tyrs_hand");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::SelectAccess);
    g.apply(Encounter(Choice::Root(upgrade))).unwrap();
    let price = g.trash_cost(g.piece(upgrade).unwrap()).unwrap();
    for (first, expected) in [(Choice::Leave, 1), (Choice::Trash(price), 0)] {
        let mut branch = restore(&g);
        branch.apply(Encounter(first)).unwrap();
        assert!(branch.actions().contains(&Encounter(Choice::Leave)));
        let program = install(&mut branch, "aumakua");
        for mut end in [restore(&branch), branch] {
            end.apply(Encounter(Choice::Leave)).unwrap();
            assert!(end.run.is_none());
            assert_eq!(end.piece(program).unwrap().virus, expected);
        }
    }
}

#[test]
fn equal_printed_rows_keep_distinct_targets_when_the_first_row_breaks() {
    let mut g = table();
    install(&mut g, "bran_1_0");
    let uid = install(&mut g, "cleaver");
    encounter(&mut g, "hq");
    let mut pick = None;
    for _ in 0..4 {
        let mut legal = g.actions();
        if let Some(a) = legal
            .iter()
            .position(|a| matches!(a,Encounter(Choice::Break{uid:id,..}) if *id==uid))
        {
            pick = Some(legal.remove(a));
            break;
        }
        let pump = legal
            .into_iter()
            .find(|a| matches!(a,Encounter(Choice::Pump{uid:id,..}) if *id==uid))
            .unwrap();
        g.apply(pump).unwrap();
    }
    g.apply(pick.unwrap()).unwrap();
    let rows = |g: &Game| {
        g.actions()
            .into_iter()
            .filter_map(|a| {
                if let Encounter(Choice::Sub(i)) = a {
                    Some(i)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(rows(&g), [0, 1, 2]);
    let last = active(&g).unwrap().row_id(2).unwrap();
    let tokens = |g: &Game| {
        g.run
            .as_ref()
            .unwrap()
            .subs
            .iter()
            .enumerate()
            .map(|(i, _)| g.row_handle(g.run.as_ref().unwrap().row_id(i).unwrap()))
            .collect::<Vec<_>>()
    };
    let handles = tokens(&g);
    assert_ne!(handles[1], handles[2]);
    let printed = crate::view::view(&g, Runner, &g.actions());
    let subs = &printed["servers"][0]["ice"][0]["subs"];
    assert_eq!(subs[1]["labelMessage"], subs[2]["labelMessage"]);
    g.apply(Encounter(Choice::Sub(0))).unwrap();
    let mut g = restore(&g);
    assert_eq!(rows(&g), [1, 2]);
    assert_eq!(tokens(&g), handles);
    assert_eq!(active(&g).unwrap().row_index(last), Some(2));
    g.begin_recording();
    g.apply(Encounter(Choice::Sub(2))).unwrap();
    assert_eq!(
        active(&g)
            .unwrap()
            .subs
            .iter()
            .map(|s| s.broken)
            .collect::<Vec<_>>(),
        [true, false, true]
    );
    assert!(
        g.activity()
            .events
            .iter()
            .any(|e| matches!(&e.fact,crate::Occurrence::Broken{indices,..} if indices==&[0,2]))
    );
}

#[test]
fn printed_threat_pump_costs_two_once_a_run_and_does_not_replace_a_normal_pump() {
    let mut g = table();
    install(&mut g, "hadrians_wall");
    let uid = install(&mut g, "pressure_spike");
    let boost = Action::Ability { uid, index: 0 };
    g.apply(Action::Run("hq".to_owned())).unwrap();
    pass(&mut g, Window::ApproachIce);
    assert!(!g.actions().contains(&boost));
    g.corp.points = 4;
    let normal = Encounter(Choice::Pump {
        uid,
        cost: 2,
        amount: 3,
    });
    assert!(g.actions().contains(&normal));
    assert!(g.actions().contains(&boost));
    pass(&mut g, Window::EncounterIce);
    // The normal activation keeps its identity. Its signed quote also binds
    // the currently available break shortcuts, which change after the pump.
    let quote = serde_json::to_vec(&g.offer_terms(&normal)).unwrap();
    assert!(g.actions().contains(&normal));
    let before = g.runner.credits;
    let base = strength(&g, uid).unwrap();
    assert!(g.actions().contains(&boost));
    let offered = action(&g, &boost);
    assert_eq!(offered["abilityMode"], "threat-pump");
    assert!(offered.get("abilityOrder").is_none());
    g.apply(boost.clone()).unwrap();
    let g = restore(&g);
    assert_eq!(strength(&g, uid), Some(base + 9));
    assert_eq!(g.runner.credits, before - 2);
    assert!(!g.actions().contains(&boost));
    assert!(g.actions().contains(&normal));
    assert_ne!(serde_json::to_vec(&g.offer_terms(&normal)).unwrap(), quote);
}

#[test]
fn trashing_grip_cards_for_strength_does_not_spend_the_virus_to_break() {
    let mut g = table();
    install(&mut g, "enigma");
    let uid = install(&mut g, "audrey_v2");
    g.piece_mut(uid).unwrap().virus = 1;
    encounter(&mut g, "hq");
    let before = strength(&g, uid).unwrap();
    let boost = Action::Ability { uid, index: 0 };
    assert_eq!(action(&g, &boost)["gripPump"], 3);
    let chosen = g.runner.hand[0].uid;
    g.apply(boost).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Pick(chosen)))
        .unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == chosen));
    assert_eq!(strength(&g, uid), Some(before + 3));
    assert_eq!(g.piece(uid).unwrap().virus, 1);
    g.apply(full(&g, uid).unwrap()).unwrap();
    assert!(active(&g).unwrap().subs.iter().all(|s| s.broken));
    assert_eq!(g.piece(uid).unwrap().virus, 0);
}

#[test]
fn strength_and_break_each_use_one_physical_virus_from_the_selected_program() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let uid = install(&mut g, "yusuf");
    let other = install(&mut g, "cache");
    g.piece_mut(other).unwrap().virus = 2;
    g.piece_mut(uid).unwrap().virus = 1;
    encounter(&mut g, "hq");
    let before = strength(&g, uid).unwrap();
    g.apply(Action::Ability { uid, index: 1 }).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Pick(other)))
        .unwrap();
    assert_eq!(strength(&g, uid), Some(before + 1));
    assert_eq!(g.piece(other).unwrap().virus, 1);
    g.apply_break(Action::Ability { uid, index: 0 }, &g.uid(ice), vec![0])
        .unwrap();
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Pick(uid))).unwrap();
    assert_eq!(g.piece(other).unwrap().virus, 1);
    assert_eq!(g.piece(uid).unwrap().virus, 0);
    assert!(active(&g).unwrap().subs[0].broken);
}

#[test]
fn access_trash_with_a_shared_virus_resumes_before_revealing_the_discard() {
    let mut g = table();
    install(&mut g, "cybersolutions_mem_chip");
    let source = install(&mut g, "imp");
    let pool = install(&mut g, "hivemind");
    let observer = install(&mut g, "audrey_v2");
    for uid in [source, pool] {
        g.piece_mut(uid).unwrap().virus = 1;
    }
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    let active = g.accessed_card().unwrap();
    let use_virus = Encounter(Choice::TrashWithVirus(source));
    for all in [false, true] {
        let mut blocked = restore(&g);
        let run = current(&mut blocked).unwrap();
        if all {
            run.run_effects_mut().disabled_programs = true;
        } else {
            run.run_effects_mut().disabled.push(source);
        }
        assert!(!blocked.actions().contains(&use_virus));
        assert!(blocked.apply(use_virus.clone()).is_err());
        assert_eq!(blocked.accessed_card(), Some(active));
        assert_eq!(blocked.piece(source).unwrap().virus, 1);
        assert_eq!(blocked.piece(pool).unwrap().virus, 1);
    }
    let row = action(&g, &use_virus);
    assert_eq!(row["access"], "trash");
    assert_eq!(row["accessSource"], "imp");
    g.apply(use_virus.clone()).unwrap();
    assert_eq!(g.accessed_card(), Some(active));
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Pick(pool))).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == active && p.faceup));
    assert_eq!(g.piece(source).unwrap().virus, 1);
    assert_eq!(g.piece(pool).unwrap().virus, 0);
    assert_eq!(g.piece(observer).unwrap().virus, 1);
    for _ in 0..6 {
        if g.actions().contains(&Action::Run("rd".into())) {
            break;
        }
        g.apply(Continue).unwrap();
    }
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    assert!(!g.actions().contains(&use_virus));
}

#[test]
fn counter_shortcuts_require_a_local_spend_and_preserve_shared_payment_choices() {
    let mut g = table();
    let digger = install(&mut g, "gravedigger");
    let pool = install(&mut g, "hivemind");
    let agent = install(&mut g, "reboot_neutralizing_agent");
    g.piece_mut(digger).unwrap().virus = 1;
    g.piece_mut(agent).unwrap().power = 3;
    let ability = |uid| Action::Ability { uid, index: 0 };
    assert!(g.actions().contains(&ability(digger)));
    assert!(g.actions().contains(&ability(agent)));
    assert!(action(&g, &ability(digger))["quickAbility"].is_object());

    g.piece_mut(pool).unwrap().virus = 1;
    assert!(action(&g, &ability(agent))["quickAbility"].is_object());
    assert!(action(&g, &ability(digger))["quickAbility"].is_null());
    let before = g.corp.deck.len();
    g.apply(ability(digger)).unwrap();
    assert_eq!(g.corp.deck.len(), before);
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Pick(pool))).unwrap();
    assert_eq!(g.corp.deck.len(), before - 1);
    assert_eq!(g.piece(pool).unwrap().virus, 0);
    assert_eq!(g.piece(digger).unwrap().virus, 1);
    assert!(action(&g, &ability(digger))["quickAbility"].is_object());
}

#[test]
fn shared_virus_payment_precedes_the_corp_private_hq_trash() {
    let mut g = table();
    let uid = install(&mut g, "hemorrhage");
    let pool = install(&mut g, "hivemind");
    g.piece_mut(uid).unwrap().virus = 1;
    g.piece_mut(pool).unwrap().virus = 1;
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert_eq!(g.side, Corp);
    let mut g = restore(&g);
    let target = g.corp.hand[0].uid;
    let old = g.uid(target);
    g.apply(Action::Select(target)).unwrap();
    assert_eq!(g.piece(pool).unwrap().virus, 0);
    assert_eq!(g.piece(uid).unwrap().virus, 0);
    assert!(g.corp.discard.iter().any(|p| p.uid == target && !p.faceup));
    assert_ne!(g.uid(target), old);
}

#[test]
fn moving_counters_after_trashing_uses_the_source_actual_balance() {
    let mut g = table();
    let uid = install(&mut g, "incubator");
    let pool = install(&mut g, "hivemind");
    let target = install(&mut g, "cache");
    g.piece_mut(uid).unwrap().virus = 3;
    g.piece_mut(pool).unwrap().virus = 2;
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    let mut g = restore(&g);
    assert!(g.runner.discard.iter().any(|p| p.uid == uid));
    g.apply(Action::Runner(runner::Choice::Pick(target)))
        .unwrap();
    assert_eq!(g.piece(target).unwrap().virus, 3);
    assert_eq!(g.piece(pool).unwrap().virus, 2);
    assert_eq!(g.viruses(g.piece(target).unwrap()), 5);
}

#[test]
fn shared_virus_counters_choose_each_payment_and_resume_the_same_break_plan() {
    let mut g = table();
    let ice = install(&mut g, "rototurret");
    let uid = install(&mut g, "god_of_war");
    let other = install(&mut g, "hivemind");
    g.piece_mut(uid).unwrap().virus = 1;
    g.piece_mut(other).unwrap().virus = 1;
    encounter(&mut g, "hq");
    let mut partial = restore(&g);
    partial
        .apply_break(
            Encounter(Choice::Break {
                uid,
                cost: 0,
                count: BreakLimit::Fixed(1),
            }),
            &g.uid(ice),
            vec![1],
        )
        .unwrap();
    let picks = |source| Action::Runner(runner::Choice::Pick(source));
    assert_eq!(partial.actions(), vec![picks(uid), picks(other)]);
    let mut partial = restore(&partial);
    partial.apply(picks(other)).unwrap();
    assert_eq!(partial.piece(uid).unwrap().virus, 1);
    assert_eq!(partial.piece(other).unwrap().virus, 0);
    assert!(!active(&partial).unwrap().subs[0].broken);
    assert!(active(&partial).unwrap().subs[1].broken);
    g.apply(full(&g, uid).unwrap()).unwrap();
    let mut g = restore(&g);
    g.apply(picks(uid)).unwrap();
    assert!(active(&g).unwrap().subs.iter().all(|s| s.broken));
    assert_eq!(g.piece(uid).unwrap().virus, 0);
    assert_eq!(g.piece(other).unwrap().virus, 0);
}

#[test]
fn shared_counter_effects_track_the_physical_pool_through_payout_and_purge() {
    let mut g = table();
    let virus = install(&mut g, "hivemind");
    let cache = install(&mut g, "cache");
    let breaker = install(&mut g, "darwin");
    let held = install(&mut g, "pheromones");
    g.piece_mut(virus).unwrap().virus = 2;
    g.piece_mut(cache).unwrap().virus = 1;
    g.phase = Phase::Response;
    assert_eq!(strength(&g, breaker), Some(2));
    g.apply(Action::Ability {
        uid: cache,
        index: 0,
    })
    .unwrap();
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Pick(virus)))
        .unwrap();
    assert_eq!(g.runner.credits, 13);
    assert_eq!(g.piece(cache).unwrap().virus, 1);
    assert_eq!(strength(&g, breaker), Some(1));
    runner::start(&mut g).unwrap();
    assert_eq!(g.piece(held).unwrap().credits, 1);
    g.purge().unwrap();
    assert_eq!(g.piece(held).unwrap().credits, 1);
    assert_eq!(strength(&g, breaker), Some(0));
}

#[test]
fn a_self_trashed_edge_break_waits_for_the_draw_then_breaks_the_current_first_row() {
    let mut g = table();
    install(&mut g, "eli_1_0");
    let warden = install(&mut g, "warden_fatuma");
    g.derez(warden).unwrap();
    install(&mut g, "reaver");
    install(&mut g, "the_class_act");
    let source = install(&mut g, "kongamato");
    encounter(&mut g, "hq");
    let original = active(&g).unwrap().row_id(0).unwrap();
    let hand = g.runner.hand.len();

    g.begin_recording();
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    let cost = g
        .activity()
        .events
        .iter()
        .find(|entry| {
            matches!(
                entry.fact, crate::Occurrence::Trash { card, .. } if card.uid == source
            )
        })
        .unwrap()
        .origin;
    assert_eq!(cost.cause.source().unwrap().uid, source);
    assert!(active(&g).unwrap().subs.iter().all(|s| !s.broken));
    assert_eq!(g.runner.hand.len(), hand);
    let bottom = g.runner.deck[0].uid;
    assert!(
        g.actions().contains(&Action::Select(bottom)),
        "{:?}",
        g.actions()
    );

    // Isolate a free rez during the real Class Act interruption. The
    // ability says "first" and the granted row now holds that position.
    g.rez(warden, 0).unwrap();
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Select(bottom)).unwrap();
    assert_eq!(g.runner.hand.len(), hand + 1);
    let r = active(&g).unwrap();
    assert_eq!(r.row_index(original), Some(1));
    assert_eq!(
        r.subs.iter().map(|s| s.broken).collect::<Vec<_>>(),
        [true, false, false]
    );
    assert_eq!(r.subs[0].by, Some(source));
    let entries = &g.activity().events;
    assert!(
        entries
            .iter()
            .all(|e| !matches!(e.fact, crate::Occurrence::Trash { .. }))
    );
    let breaks = entries
        .iter()
        .filter(|e| matches!(e.fact, crate::Occurrence::Broken { .. }))
        .map(|e| e.origin)
        .collect::<Vec<_>>();
    assert_eq!(breaks, [cost]);
}

#[test]
fn a_paid_edge_break_rechecks_the_position_only_in_the_original_encounter() {
    for (name, edge) in [("kongamato", 0), ("gbahali", 1)] {
        let mut g = table();
        let ice = install(&mut g, "eli_1_0");
        let warden = install(&mut g, "warden_fatuma");
        install(&mut g, "reaver");
        install(&mut g, "the_class_act");
        let source = install(&mut g, name);
        encounter(&mut g, "hq");
        grants::grant(&mut g, ice, id("marker").unwrap()).unwrap();
        assert_eq!(active(&g).unwrap().subs.len(), 4);
        g.apply(Action::Ability {
            uid: source,
            index: 0,
        })
        .unwrap();
        let bottom = Action::Select(g.runner.deck[0].uid);
        assert!(g.actions().contains(&bottom));
        assert!(g.runner.discard.iter().any(|p| p.uid == source));
        assert!(plans::broken(&g).is_empty());
        // Neither edge that existed before paying is still on the ice.
        current(&mut g).unwrap().run_effects_mut().grants.clear();
        g.derez(warden).unwrap();
        crate::run::encounter::refresh_rows(&mut g).unwrap();
        assert_eq!(active(&g).unwrap().subs.len(), 2);
        for mut live in [g.clone(), restore(&g)] {
            let mut later = live.clone();
            let run = current(&mut later).unwrap();
            run.run_effects_mut().encounters += 1;
            run.encounter_index = run.run_effects().encounters;
            later.apply(bottom.clone()).unwrap();
            assert!(plans::broken(&later).is_empty());

            let mut blocked = live.clone();
            current(&mut blocked).unwrap().subs[edge].broken = true;
            blocked.apply(bottom.clone()).unwrap();
            assert_eq!(plans::broken(&blocked), [edge]);
            assert_eq!(active(&blocked).unwrap().subs[edge].by, None);

            live.apply(bottom.clone()).unwrap();
            assert_eq!(plans::broken(&live), [edge]);
            assert_eq!(active(&live).unwrap().subs[edge].by, Some(source));
            assert_eq!(active(&live).unwrap().phase, Window::EncounterIce);
        }
    }
}

#[test]
fn a_paid_edge_break_never_falls_through_to_the_next_unbroken_subroutine() {
    let mut g = table();
    install(&mut g, "enigma");
    let first = install(&mut g, "kongamato");
    let second = install(&mut g, "kongamato");
    let last = install(&mut g, "gbahali");
    encounter(&mut g, "hq");
    let activate = |uid| Action::Ability { uid, index: 0 };
    g.apply(activate(first)).unwrap();
    assert!(g.run.as_ref().unwrap().subs[0].broken);
    assert!(!g.run.as_ref().unwrap().subs[1].broken);
    let mut g = restore(&g);
    assert!(!g.actions().contains(&activate(second)));
    g.apply(activate(last)).unwrap();
    assert!(g.fully_broken_this_encounter());
    assert!(g.rig.iter().any(|p| p.uid == second));
}

#[test]
fn a_grip_boost_tracks_the_current_hand_and_pays_before_choosing_a_breaker() {
    let mut g = table();
    install(&mut g, "enigma");
    let support = install(&mut g, "dean_lister");
    install(&mut g, "tech_trader");
    let breaker = install(&mut g, "gordian_blade");
    install(&mut g, "corroder");
    encounter(&mut g, "hq");
    let base = strength(&g, breaker).unwrap();
    let credits = g.runner.credits;
    let mut legacy = restore(&g);
    runner::interrupt(
        &mut legacy,
        runner::Pending::RunBoost {
            source: support,
            boost: trace7_cards::selection::RunBoost::Bind(crate::Event::Activated),
            selected: vec![],
        },
    )
    .unwrap();
    let mut legacy = restore(&legacy);
    legacy
        .apply(Action::Runner(runner::Choice::Pick(breaker)))
        .unwrap();
    assert_eq!(legacy.runner.credits, credits + 1);
    assert_eq!(
        strength(&legacy, breaker),
        Some(base + legacy.runner.hand.len() as i16)
    );
    g.apply(Action::Ability {
        uid: support,
        index: 0,
    })
    .unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == support));
    assert_eq!(g.runner.credits, credits + 1);
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Pick(breaker)))
        .unwrap();
    assert_eq!(g.runner.credits, credits + 1);
    assert_eq!(
        strength(&g, breaker),
        Some(base + g.runner.hand.len() as i16)
    );
    g.draw(Runner, 1).unwrap();
    g.settle().unwrap();
    assert_eq!(
        strength(&g, breaker),
        Some(base + g.runner.hand.len() as i16)
    );
}

#[test]
fn extra_central_access_pays_once_before_the_server_choice() {
    let mut g = table();
    install(&mut g, "enigma");
    let wheel = install(&mut g, "the_turning_wheel");
    g.piece_mut(wheel).unwrap().power = 2;
    encounter(&mut g, "hq");
    let use_wheel = Action::Ability {
        uid: wheel,
        index: 0,
    };
    g.apply(use_wheel.clone()).unwrap();
    assert_eq!(g.piece(wheel).unwrap().power, 0);
    assert_eq!(g.run.as_ref().unwrap().run_effects().central_access, [0, 0]);
    let choose = |site: &str| Action::Runner(runner::Choice::Assign(Some(site.to_owned())));
    assert_eq!(g.actions().len(), 2);
    for server in ["hq", "rd"] {
        assert!(g.actions().contains(&choose(server)));
    }
    // A paused pre-migration picker stored the outstanding price.
    let mut prior = g.clone();
    prior.piece_mut(wheel).unwrap().power = 2;
    prior.runner_pending = Some(runner::Pending::CentralAccess {
        source: wheel,
        amount: 1,
        unpaid_power: 2,
    });
    let mut prior = restore(&prior);
    prior.apply(choose("hq")).unwrap();
    assert_eq!(
        prior.run.as_ref().unwrap().run_effects().central_access,
        [1, 0]
    );
    assert_eq!(prior.piece(wheel).unwrap().power, 0);
    let mut g = restore(&g);
    g.apply(choose("rd")).unwrap();
    assert_eq!(g.run.as_ref().unwrap().run_effects().central_access, [0, 1]);
    assert_eq!(g.piece(wheel).unwrap().power, 0);
    assert!(!g.actions().contains(&use_wheel));
}
