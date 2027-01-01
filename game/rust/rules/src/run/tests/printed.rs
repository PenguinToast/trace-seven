//! Suspended subroutines retain the firing copy and printed instruction.
use super::*;
use crate::run::cascade::Status;
use trace7_cards::Subroutine;
use trace7_cards::ice::{Penalty, Template};

fn start(g: &mut Game) {
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(g, Window::EncounterIce);
}

/// Isolate one instruction by marking the other rows as already dealt
/// with. Preserve the ordinary firing, interruption and encounter order.
fn fire(g: &mut Game, index: usize) {
    let rows = &mut current(g).unwrap().subs;
    assert!(index < rows.len());
    for (i, row) in rows.iter_mut().enumerate() {
        row.broken = i != index;
    }
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
}

#[test]
fn an_independent_granted_end_run_can_follow_the_second_repeat_of_a_variable_row() {
    let mut g = table();
    let ice = install(&mut g, "envelopment");
    g.piece_mut(ice).unwrap().power = 4;
    let breaker = install(&mut g, "cleaver");
    let grant = id("sensei").unwrap();
    start(&mut g);
    grants::grant(&mut g, ice, grant).unwrap();
    for _ in 0..4 {
        let menu = g.actions();
        if let Some(a) = menu
            .iter()
            .find(|a| matches!(a,Encounter(Choice::Break{uid,count:trace7_cards::ice::BreakLimit::Fixed(2),..}) if *uid==breaker))
        {
            g.apply(a.clone()).unwrap();
            break;
        }
        let pump = menu
            .iter()
            .find(|a| matches!(a,Encounter(Choice::Pump{uid,..}) if *uid==breaker))
            .unwrap();
        g.apply(pump.clone()).unwrap();
    }
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    let mut g = restore(&g);
    let run = active(&g).unwrap();
    assert_eq!(run.subs.len(), 6);
    assert_ne!(run.row_id(0), run.row_id(1));
    assert!(!run.subs[0].broken);
    assert_eq!(run.subs[1].by, Some(breaker));
    let p = g.piece(ice).unwrap();
    let rows = live_subroutines(&g, p)
        .map(|r| Template::capture(p.id, r.label).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(rows[0], rows[1]);
    assert_eq!(rows[5], Template::Granted(grant));
    assert!(g.actions().contains(&Encounter(Choice::Sub(5))));
    g.apply(Encounter(Choice::Sub(5))).unwrap();
    assert_eq!(
        active(&g)
            .unwrap()
            .subs
            .iter()
            .map(|s| s.broken)
            .collect::<Vec<_>>(),
        [false, true, false, false, false, true]
    );
}

/// Use the same grant as a live ice that takes on another card's text.
/// The donor owns the instruction, the encountered copy owns the firing.
fn borrowed(name: &str, index: usize) -> (Game, Uid, Uid) {
    let mut g = table();
    g.corp.hand[0].id = id("ice_wall").unwrap();
    let ice = install(&mut g, "palisade");
    let breaker = install(&mut g, "cleaver");
    install(&mut g, "prana_condenser");
    g.runner.tags = 1;
    start(&mut g);
    let donor = (name != "stick_and_poke").then(|| {
        let donor = install(&mut g, name);
        let card = g.server_mut("hq").unwrap().ice.pop().unwrap();
        g.server_mut("rd").unwrap().ice.push(card);
        donor
    });
    let print = id(name).unwrap();
    let template = if let Some(donor) = donor {
        grants::inherit(&mut g, ice, donor).unwrap();
        Template::Printed(print, index as u16)
    } else {
        grants::grant(&mut g, ice, print).unwrap();
        Template::Granted(print)
    };
    let row = live_subroutines(&g, g.piece(ice).unwrap())
        .position(|r| Template::capture(id("palisade").unwrap(), r.label) == Some(template))
        .unwrap();
    fire(&mut g, row);
    (g, ice, breaker)
}

#[test]
fn every_row_retains_its_original_template_and_consequence_through_a_second_copy() {
    use crate::observation::row::consequence;
    let first = id("loki").unwrap();
    let second = id("palisade").unwrap();
    for print in trace7_catalog::prints() {
        let Some(d) = definition(print) else { continue };
        let check = |template: Template| {
            let row = template.lookup().unwrap();
            assert_eq!(Template::capture(print, row.label), Some(template));
            let copy = template.borrowed().unwrap();
            let captured = Template::capture(first, copy.label).unwrap();
            assert_eq!(captured, template);
            let again = captured.borrowed().unwrap();
            assert_eq!(again.text_print(second), print);
            assert_eq!(
                consequence(second, again),
                consequence(print, row),
                "{template:?}"
            );
        };
        if d.granted.is_some() {
            check(Template::Granted(print));
        }
        if let Some(ice) = d.ice {
            if ice.extra.is_some() {
                check(Template::Generated(print));
            }
            for (index, sub) in ice.subs.iter().enumerate() {
                if matches!(sub, Subroutine::GrantNextIce | Subroutine::GrantOtherIce) {
                    assert!(d.granted.is_some(), "{}", print.name());
                }
                check(Template::Printed(print, index.try_into().unwrap()));
            }
        }
    }
}

#[test]
fn borrowed_installed_card_choices_move_the_selected_copy_to_the_printed_destination() {
    use trace7_cards::{CorpEffect, Effect, Selection, selection::Destination};
    let mut checked = Vec::new();
    for print in trace7_catalog::prints() {
        let Some(d) = definition(print) else { continue };
        let Some(ice) = d.ice else { continue };
        for (index, sub) in ice.subs.iter().enumerate() {
            let steps = match *sub {
                Subroutine::Resolve(steps) => steps,
                Subroutine::Trace(trace) => trace.success,
                _ => continue,
            };
            if !steps.iter().any(|e| {
                matches!(
                    e,
                    Effect::Corp(CorpEffect::SelectCards(Selection::Installed { .. }))
                )
            }) {
                continue;
            }
            let name = print.name();
            let (mut g, host, card) = borrowed(name, index);
            if matches!(sub, Subroutine::Trace(_)) {
                g.apply(Action::Bid(0)).unwrap();
                g = restore(&g);
                g.apply(Action::Bid(0)).unwrap();
            }
            let mut g = restore(&g);
            assert_eq!(g.prompt.map(|q| q.source), Some(host), "{name}");
            assert_eq!(g.side, Corp);
            assert!(
                g.actions().contains(&Action::Select(card)),
                "{name} {:?}",
                g.actions()
            );
            g.apply(Action::Select(card)).unwrap();
            let moved = match d.target().unwrap().destination {
                Destination::Grip => g.runner.hand.iter().any(|p| p.uid == card),
                Destination::Stack => g.runner.deck.first().unwrap().uid == card,
                Destination::StackBottom => g.runner.deck.last().unwrap().uid == card,
                Destination::ShuffleIntoStack => g.runner.deck.iter().any(|p| p.uid == card),
                _ => panic!("Check the destination for {name}"),
            };
            assert!(moved, "{name} row {index}");
            checked.push(name);
        }
    }
    for name in ["sandman", "sherlock_1_0", "sherlock_2_0", "archangel"] {
        assert!(checked.contains(&name), "{name}");
    }
}

#[test]
fn ice_grants_follow_swaps_and_expire_without_renumbering_other_rows() {
    let mut g = table();
    let donor = install(&mut g, "howler");
    let target = install(&mut g, "palisade");
    let active_ice = install(&mut g, "ice_wall");
    start(&mut g);
    grants::inherit(&mut g, target, donor).unwrap();
    grants::grant(&mut g, target, id("marker").unwrap()).unwrap();
    grants::grant(&mut g, active_ice, id("sensei").unwrap()).unwrap();
    let saved = active(&g).unwrap().row_id(1).unwrap();
    current(&mut g).unwrap().subs[1].broken = true;

    reroute::move_ice(&mut g, target, "rd", false).unwrap();
    crate::runner::swap_ice(&mut g, Corp, target, donor).unwrap();
    g.trash(donor).unwrap();
    let mut g = restore(&g);
    let card = g.piece(target).unwrap();
    assert!(g.ice_has_type(card, "trap"));
    assert_eq!(live_subroutines(&g, card).count(), 3);

    g.trash(target).unwrap();
    encounter::refresh_rows(&mut g).unwrap();
    let g = restore(&g);
    let removed = g.piece(target).unwrap();
    assert!(!g.ice_has_type(removed, "trap"));
    assert_eq!(live_subroutines(&g, removed).count(), 1);
    let run = active(&g).unwrap();
    assert_eq!(run.row_id(1), Some(saved));
    assert!(run.subs[1].broken);
}

#[test]
fn leaving_play_releases_only_the_selected_program_and_ice_in_the_suspended_run() {
    let mut g = table();
    let inner = install(&mut g, "unsmiling_tsarevna");
    let outer = install(&mut g, "bandwidth");
    let root = install(&mut g, "oaktown_grid");
    let charlatan = install(&mut g, "charlatan");
    let program = install(&mut g, "cleaver");
    let other = install(&mut g, "unity");
    start(&mut g);
    // Isolate the resolved target restrictions from the actions that
    // granted them. The bypass has already consumed Charlatan's use.
    let run = current(&mut g).unwrap();
    run.run_effects_mut().activated.push(charlatan);
    run.prepaid_bypass = Some(inner);
    run.run_effects_mut().disabled.extend([program, other]);
    run.run_effects_mut()
        .printed_limits
        .extend([(inner, 1), (outer, 1)]);
    access_root(&mut g, root).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    reroute::move_ice(&mut g, inner, "rd", false).unwrap();
    let run = g.active_run().unwrap();
    assert_eq!(run.prepaid_bypass, Some(inner));
    assert_eq!(run.run_effects().printed_limits, [(inner, 1), (outer, 1)]);
    g.trash(inner).unwrap();
    g.return_to_hand(program).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    g.apply(Encounter(Choice::Leave)).unwrap();
    let run = active(&g).unwrap();
    assert!(run.run_effects().activated.contains(&charlatan));
    assert_eq!(run.prepaid_bypass, None);
    assert_eq!(run.run_effects().printed_limits, [(outer, 1)]);
    assert_eq!(run.run_effects().disabled, [other]);
    assert!(g.source_disabled(g.piece(other).unwrap()));
    assert_eq!(g.break_limits(outer).printed, 1);
}

#[test]
fn a_direct_access_preserves_the_encounter_while_its_route_changes() {
    let mut g = table();
    let inner = install(&mut g, "ice_wall");
    let outer = install(&mut g, "bandwidth");
    let root = install(&mut g, "oaktown_grid");
    start(&mut g);
    g.strengthen_ice_for_run(inner, 3, false);
    let original = active(&g).unwrap().row_id(0).unwrap();
    access_root(&mut g, root).unwrap();
    g.settle().unwrap();
    assert_eq!(active(&g).unwrap().phase, Window::Access);
    for mut branch in [restore(&g), g] {
        branch.trash(inner).unwrap();
        branch.settle().unwrap();
        let parent = branch.active_run().unwrap();
        assert_eq!(parent.position, 1);
        assert!(parent.run_effects().ice_strength.is_empty());

        // Inserting inside the same suspended encounter restores the
        // distance but does not revive the lost installation's bonus.
        branch.install_inward(inner, "hq", 0).unwrap();
        branch.settle().unwrap();
        if branch.replacement.is_some() {
            branch.apply(Action::Answer(false)).unwrap();
        }
        assert_eq!(branch.active_run().unwrap().position, 2);
        reroute::move_ice(&mut branch, inner, "rd", false).unwrap();
        assert_eq!(branch.active_run().unwrap().position, 1);
        crate::runner::swap_ice(&mut branch, Corp, inner, outer).unwrap();
        let mut branch = restore(&branch);
        branch.apply(Encounter(Choice::Leave)).unwrap();
        let run = active(&branch).unwrap();
        assert_eq!(run.phase, Window::EncounterIce);
        assert_eq!(
            (run.server.as_str(), run.position, run.ice),
            ("rd", 1, Some(outer))
        );
        assert_eq!(run.row_id(0), Some(original));
        assert_eq!(run.passed, 0);
    }
}

#[test]
fn a_missing_encounter_target_finishes_end_effects_without_firing_or_passing() {
    let mut g = table();
    g.corp.identity.id = id("weyland_consortium_builder_of_nations").unwrap();
    let inner = install(&mut g, "bandwidth");
    let outer = install(&mut g, "ice_wall");
    g.piece_mut(outer).unwrap().advancement = 1;
    let grip = g.runner.hand.len();
    start(&mut g);
    g.trash(outer).unwrap();
    // The encounter and its saved end condition outlive the installation.
    current(&mut g).unwrap().ice = None;
    g.settle().unwrap();
    for mut branch in [restore(&g), g] {
        assert_eq!(active(&branch).unwrap().phase, Window::Displaced);
        pass(&mut branch, Window::Movement);
        let r = active(&branch).unwrap();
        assert_eq!((r.passed, r.ice_ahead(&branch)), (0, 1));
        assert_eq!(branch.runner.hand.len(), grip - 1);
        pass(&mut branch, Window::ApproachIce);
        assert_eq!(active(&branch).unwrap().ice, Some(inner));
        assert_eq!(branch.runner.hand.len(), grip - 1);
    }
}

#[test]
fn builder_of_nations_remembers_only_the_interrupted_advanced_ice() {
    let mut g = table();
    g.corp.identity.id = id("weyland_consortium_builder_of_nations").unwrap();
    let inner = install(&mut g, "bandwidth");
    let outer = install(&mut g, "ice_wall");
    g.piece_mut(outer).unwrap().advancement = 1;
    let grip = g.runner.hand.len();
    start(&mut g);
    encounter_ice(&mut g, inner).unwrap();
    g.settle().unwrap();
    g.trash(outer).unwrap();
    g.settle().unwrap();
    for mut branch in [restore(&g), g] {
        branch.apply(Continue).unwrap();
        branch.apply(Continue).unwrap();
        assert_eq!(branch.runner.hand.len(), grip);
        assert_eq!(active(&branch).unwrap().phase, Window::Displaced);
        pass(&mut branch, Window::Movement);
        assert_eq!(branch.runner.hand.len(), grip - 1);
        assert_eq!(active(&branch).unwrap().passed, 0);
    }
}

#[test]
fn a_reinstalled_warden_supplies_a_new_row_when_the_outer_encounter_resumes() {
    let mut g = table();
    let inner = install(&mut g, "bandwidth");
    let outer = install(&mut g, "eli_1_0");
    let warden = install(&mut g, "warden_fatuma");
    start(&mut g);
    let original = active(&g).unwrap();
    assert_eq!(original.ice, Some(outer));
    assert!(original.subs[0].granted && !original.subs[1].granted);
    let granted = original.row_id(0).unwrap();
    let printed = original.row_id(1).unwrap();
    for row in &mut current(&mut g).unwrap().subs[..2] {
        row.broken = true;
    }
    encounter_ice(&mut g, inner).unwrap();
    g.settle().unwrap();
    g.trash(warden).unwrap();
    g.settle().unwrap();
    // Isolate the interval where the supplier returns before the outer
    // layout can refresh. The printed row never left the encounter.
    for mut branch in [restore(&g), g] {
        let mut card = branch.take(warden).unwrap();
        branch.rotate(&mut card);
        card.rezzed = true;
        branch.server_mut("hq").unwrap().root.push(card);
        let mut branch = restore(&branch);
        assert_eq!(active(&branch).unwrap().ice, Some(inner));
        branch.apply(Continue).unwrap();
        branch.apply(Continue).unwrap();
        let r = active(&branch).unwrap();
        assert_eq!((r.ice, r.passed), (Some(outer), 0));
        assert!(r.subs[0].granted && !r.subs[0].broken);
        assert_ne!(r.row_id(0), Some(granted));
        assert_eq!(r.row_id(1), Some(printed));
        assert!(r.subs[1].broken);
    }
}

#[test]
fn event_horizons_equal_tolls_keep_distinct_declines_under_a_borrowed_ice() {
    for (i, penalty) in [(0, Penalty::TrashProgram), (1, Penalty::EndRun)] {
        let (g, ice, breaker) = borrowed("event_horizon", i);
        let mut g = restore(&g);
        let price = Encounter(Choice::Pay(3));
        assert!(g.actions().contains(&price));
        let firing = g.cascades().next().unwrap();
        assert_eq!(firing.ice.uid, ice);
        assert!(firing.rows.iter().any(|r| r.instruction
            == Template::Printed(id("event_horizon").unwrap(), i as u16)
            && r.status == Status::Resolving));
        g.apply(Encounter(Choice::Resolve(penalty))).unwrap();
        if i == 0 {
            assert_eq!(g.actions(), [Action::Select(breaker)]);
            g.apply(Action::Select(breaker)).unwrap();
            assert_eq!(g.runner.discard.last().unwrap().uid, breaker);
            assert!(g.run.is_some());
        } else {
            assert!(g.run.is_none() || active(&g).unwrap().phase == Window::RunEnd);
            assert_eq!(g.rig[0].uid, breaker);
        }
    }
}

#[test]
fn tyr_keeps_the_mandatory_target_and_pays_once_under_the_firing_ice() {
    let (g, ice, breaker) = borrowed("tyr", 1);
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Action::Select(breaker)]);
    assert!(g.apply(Action::Answer(false)).is_err());
    let credits = g.corp.credits;
    g.apply(Action::Select(breaker)).unwrap();
    assert_eq!(g.runner.discard.last().unwrap().uid, breaker);
    assert_eq!(g.corp.credits, credits + 3);
    assert_eq!(g.cascades().next().unwrap().ice.uid, ice);
}

#[test]
fn discounted_ice_keeps_the_printed_rez_choice_and_both_price_adjustments() {
    use crate::{AdditionalRez, ModifierChange};
    let mut g = table();
    let ice = install(&mut g, "biawak");
    g.piece_mut(ice).unwrap().rezzed = false;
    let grant = install(&mut g, "mycoweb");
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = id("offworld_office").unwrap();
    agenda.faceup = true;
    let agenda_id = agenda.uid;
    g.corp.scored.push(agenda);
    g.corp.points = 2;
    g.corp.credits = 2;
    start(&mut g);
    fire(&mut g, 1);
    let mut poor = restore(&g);
    poor.apply(Action::Select(ice)).unwrap();
    let mut poor = restore(&poor);
    assert_eq!(poor.actions(), [Action::Select(agenda_id)]);
    assert!(
        !crate::view::view(&poor, Runner, &[])
            .to_string()
            .contains("biawak")
    );
    poor.begin_recording();
    poor.apply(Action::Select(agenda_id)).unwrap();
    assert_eq!((poor.corp.credits, poor.corp.points), (0, 0));
    assert!(poor.piece(ice).unwrap().rezzed);
    let changes = &poor.activity().modifiers;
    let receipt = changes
        .iter()
        .find_map(|change| match change {
            ModifierChange::AdditionalRez {
                receipt,
                base: 14,
                paid: 2,
                cost: AdditionalRez::ForfeitDiscount { amount: -10, .. },
            } => Some(*receipt),
            _ => None,
        })
        .unwrap();
    assert!(
        changes
            .iter()
            .any(|change| matches!(change, ModifierChange::Price {
        receipt: r, source: Some(s), base: 14, paid: 2, amount: -2,
    } if *r == receipt && s.uid == grant))
    );

    let mut rich = restore(&g);
    rich.corp.credits = 12;
    rich.apply(Action::Select(ice)).unwrap();
    let mut rich = restore(&rich);
    assert!(rich.actions().contains(&Action::Select(agenda_id)));
    rich.apply(Action::Answer(false)).unwrap();
    assert_eq!((rich.corp.credits, rich.corp.points), (0, 2));
    assert!(rich.piece(ice).unwrap().rezzed);
}

#[test]
fn discounted_ice_requires_the_printed_additional_payment() {
    let mut g = table();
    let ice = install(&mut g, "bloop");
    g.piece_mut(ice).unwrap().rezzed = false;
    let payment = install(&mut g, "pulse");
    install(&mut g, "mycoweb");
    start(&mut g);
    let price = g.discounted_rez_cost(g.piece(ice).unwrap(), 2).unwrap();
    let before = g.corp.credits;
    fire(&mut g, 1);
    g.apply(Action::Select(ice)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Action::Select(payment)]);
    assert_eq!(g.corp.credits, before);
    g.apply(Action::Select(payment)).unwrap();
    assert_eq!(g.corp.credits, before - price);
    assert!(g.piece(ice).unwrap().rezzed);
    assert!(!g.piece(payment).unwrap().rezzed);
}

#[test]
fn discounted_ice_only_offers_payable_targets_but_old_prompts_can_decline() {
    let mut g = table();
    let cost = install(&mut g, "biawak");
    g.piece_mut(cost).unwrap().rezzed = false;
    let cheap = install(&mut g, "eli_1_0");
    g.piece_mut(cheap).unwrap().rezzed = false;
    install(&mut g, "mycoweb");
    g.corp.credits = 1;
    start(&mut g);
    let mut none = g.clone();
    none.corp.credits = 0;
    fire(&mut g, 1);
    assert_eq!(g.actions(), [Action::Select(cheap), Action::Answer(false)]);
    // Older saves could already be waiting for a choice with no payable ice.
    g.corp.credits = 0;
    let mut old = restore(&g);
    assert_eq!(old.actions(), [Action::Answer(false)]);
    old.apply(Action::Answer(false)).unwrap();
    fire(&mut none, 1);
    assert!(none.prompt.is_none());
    assert_eq!(old.actions(), none.actions());
    assert!(!old.piece(cheap).unwrap().rezzed && !old.piece(cost).unwrap().rezzed);
}

#[test]
fn mycoweb_and_the_inner_tyr_settle_inside_out_without_replaying_the_payment() {
    let mut g = table();
    let tyr = install(&mut g, "tyr");
    let outer = install(&mut g, "mycoweb");
    let breaker = install(&mut g, "cleaver");
    start(&mut g);
    fire(&mut g, 2);
    g.apply(Action::Select(tyr)).unwrap();
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    let order = |g: &Game| g.cascades().map(|c| (c.ice.uid, c.seq)).collect::<Vec<_>>();
    let open = order(&g);
    assert_eq!(open.iter().map(|x| x.0).collect::<Vec<_>>(), [outer, tyr]);
    assert!(open[0].1 < open[1].1);
    let mut g = restore(&g);
    let credits = g.corp.credits;
    g.apply(Action::Select(breaker)).unwrap();
    assert_eq!(g.corp.credits, credits + 3);
    assert_eq!(order(&g), [open[1], open[0]]);
    assert!(
        g.cascades()
            .all(|c| c.complete && c.rows.iter().any(|r| r.status == Status::Fired))
    );
}

#[test]
fn saisentan_bonus_damage_survives_prevention_without_granting_a_third_hit() {
    let mut g = table();
    install(&mut g, "saisentan");
    install(&mut g, "prana_condenser");
    g.runner.hand.truncate(4);
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    let choose = Action::CorpChoice(crate::corp_extra::orders::Choice::Type(crate::Kind::Event));
    for _ in 0..10 {
        if g.actions().contains(&choose) {
            break;
        }
        g.apply(Continue).unwrap();
    }
    g.apply(choose).unwrap();
    pass(&mut g, Window::EncounterIce);
    fire(&mut g, 0);
    let mut once = restore(&g);
    once.apply(Action::Answer(false)).unwrap();
    assert_eq!(once.runner.hand.len(), 3);
    for prevent in [false, true] {
        let mut twice = restore(&once);
        twice.apply(Action::Answer(prevent)).unwrap();
        assert_eq!(twice.runner.hand.len(), if prevent { 3 } else { 2 });
        assert!(twice.prevention.is_none());
    }
}

#[test]
fn flywheel_credit_gains_are_final_even_before_the_draw_is_answered() {
    let mut g = table();
    install(&mut g, "flywheel");
    let before = g.corp.credits;
    start(&mut g);
    pass(&mut g, Window::Fire);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.corp.credits, before + 2);
    let mut g = restore(&g);
    assert_eq!(
        g.cascades()
            .next()
            .unwrap()
            .rows
            .iter()
            .map(|r| r.status)
            .collect::<Vec<_>>(),
        [Status::Fired, Status::Resolving]
    );
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.corp.credits, before + 2);
    assert!(g.cascades().next().unwrap().complete);
}

#[test]
fn suspended_compound_instructions_are_owned_by_exactly_one_firing_row() {
    for (name, index) in [
        ("tyr", 1),
        ("tributary", 0),
        ("empiricist", 1),
        ("karuna", 0),
        ("diviner", 0),
        ("saisentan", 0),
        ("vicsek", 0),
        ("knowledge_seeker", 1),
        ("stick_and_poke", 0),
    ] {
        let (g, owner, _) = borrowed(name, index);
        let mut restored = restore(&g);
        assert_eq!(restored.actions(), g.actions(), "{name}");
        let expected = if name == "stick_and_poke" {
            Template::Granted(id(name).unwrap())
        } else {
            Template::Printed(id(name).unwrap(), index as u16)
        };
        let firing: Vec<_> = restored
            .cascades()
            .flat_map(|c| {
                c.rows
                    .iter()
                    .filter(|r| r.status == Status::Resolving)
                    .map(move |r| (c.ice.uid, r.instruction))
            })
            .collect();
        assert_eq!(firing, [(owner, expected)], "{name}");
        if name == "tributary" {
            let decline = restored
                .actions()
                .into_iter()
                .find(|a| matches!(a, Action::Answer(false)))
                .unwrap();
            restored.apply(decline).unwrap();
            let next = restore(&restored);
            assert!(
                next.actions()
                    .contains(&Action::Select(next.corp.hand[0].uid))
            );
        }
    }
}

#[test]
fn a_private_firing_keeps_its_payment_without_publishing_a_cascade() {
    let mut g = table();
    g.corp.hand[0].id = id("tyr").unwrap();
    let owner = g.corp.hand[0].uid;
    let target = install(&mut g, "cleaver");
    install(&mut g, "palisade");
    start(&mut g);
    encounter::fire_row(&mut g, owner, 1, true).unwrap();
    // Direct firing bypasses the action pipeline. Run the row's queued
    // instructions up to the first actual decision, just as apply does.
    g.settle().unwrap();
    assert_eq!(g.actions(), [Action::Select(target)]);
    assert!(g.cascades().next().is_none());
    let mut g = restore(&g);
    assert!(g.cascades().next().is_none());
    let credits = g.corp.credits;
    g.apply(Action::Select(target)).unwrap();
    assert_eq!(g.corp.credits, credits + 3);
    assert_eq!(g.runner.discard.last().unwrap().uid, target);
}
