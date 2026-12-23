//! Optional installations, searches and card selections in hardware.test.ts.
//! Retain the journal for checks on shuffles, knowledge and set-aside order.
use super::*;
use crate::Kind as CardKind;

fn shuffled(events: &[Occurrence]) -> bool {
    events.iter().any(|e| {
        matches!(
            e,
            Occurrence::Shuffled {
                side: Side::Runner,
                ..
            }
        )
    })
}

// hardware:rabbit_hole,replicator
#[test]
fn searches_shuffle_even_when_a_found_copy_is_declined() {
    for (search, found) in [(false, false), (true, true), (true, false)] {
        let mut plan = vec![Play("rabbit_hole"), Answer(search)];
        if search {
            plan.push(Take(found));
        }
        let (b, events) = record(
            "rabbit_hole",
            json!({"rig":[],"hand":["rabbit_hole"],"stack":["rabbit_hole","corroder","clone_chip","daily_casts","diesel","sure_gamble","easy_mark","mimic"]}),
            &plan,
        );
        assert_eq!(shuffled(&events), search);
        assert_eq!(b.game.rig.len(), 1 + usize::from(found));
        assert_eq!(b.game.runner.credits, if found { 26 } else { 28 });
        plan[0] = Play("clone_chip");
        let (b, events) = record("replicator", json!({"hand":["clone_chip"]}), &plan);
        assert_eq!(shuffled(&events), search);
        assert_eq!(
            b.game
                .runner
                .hand
                .iter()
                .map(|p| p.id.name())
                .collect::<Vec<_>>(),
            if found { vec!["clone_chip"] } else { vec![] }
        );
    }
}

// hardware:reboot_p3tri
#[test]
fn optional_virus_discount_can_spend_the_existing_counter_before_placing_another() {
    for spend in [true, false] {
        let b = scenario(
            "reboot_p3tri",
            json!({"rig":[{"id":"datasucker","counters":{"virus":1}},"imp"],"hand":["reboot_p3tri"]}),
            &[
                Play("reboot_p3tri"),
                Take(spend),
                Use("reboot_p3tri"),
                Card("datasucker"),
            ],
        );
        assert_eq!(
            installed(&b, "datasucker").unwrap().virus,
            if spend { 1 } else { 2 }
        );
    }
}

// hardware:clone_chip,simulchip
#[test]
fn a_heap_install_pays_the_chip_and_the_second_chip_also_requires_a_sacrifice() {
    for chip in ["clone_chip", "simulchip"] {
        let b = scenario(
            chip,
            json!({"rig":[chip,"mimic"],"heap":["corroder"]}),
            &[Use(chip), Card("corroder")],
        );
        assert!(installed(&b, chip).is_none());
        assert_eq!(b.game.rig.len(), if chip == "clone_chip" { 2 } else { 1 });
    }
}

// hardware:gachapon
#[test]
fn declining_the_install_leaves_the_same_number_of_cards_in_the_stack() {
    for take in [true, false] {
        let b = scenario("gachapon", json!({}), &[Use("gachapon"), Take(take)]);
        assert_eq!(b.game.runner.deck.len(), DECK.len() - 3);
        assert_eq!(b.game.rig.len(), usize::from(take));
    }
}

// hardware:detente uses hosted agendas
#[test]
fn returning_two_hosted_agendas_offers_exactly_one_random_hq_access() {
    for yes in [true, false] {
        let b = scenario(
            "detente",
            json!({"hq":["hostile_takeover"],"held":["hostile_takeover","hostile_takeover","hostile_takeover"]}),
            &[Use("detente"), Answer(yes)],
        );
        assert_eq!(b.game.runner.points, i16::from(yes));
        assert_eq!(b.game.corp.hand.len(), 3 - usize::from(yes));
        assert_eq!(
            b.game
                .hosted
                .iter()
                .filter(|p| p.host == Some(b.game.rig[0].uid))
                .count(),
            1
        );
        assert_eq!(b.game.runner.clicks, 3);
    }
}

// hardware:prognostic_q_loop triggers on a run
#[test]
fn a_run_look_preserves_order_and_never_discloses_the_prefix_to_the_corp() {
    for yes in [true, false] {
        let (b, events) = record("prognostic_q_loop", json!({}), &[Run("hq"), Answer(yes)]);
        assert_eq!(
            b.game
                .runner
                .deck
                .iter()
                .map(|p| p.id.name())
                .collect::<Vec<_>>(),
            DECK
        );
        let looks = |side: Side| {
            events
                .iter()
                .filter_map(|e| match e {
                    Occurrence::Look {
                        side: viewer,
                        deck: Side::Runner,
                        ids,
                        ..
                    } if *viewer == side => Some(ids.iter().map(|p| p.name()).collect::<Vec<_>>()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            looks(Side::Runner),
            if yes {
                vec![DECK[..2].to_vec()]
            } else {
                vec![]
            }
        );
        assert!(looks(Side::Corp).is_empty());
    }
}

// hardware:the_wizards_chest
#[test]
fn declaring_each_installable_type_stops_on_its_second_copy_and_shuffles_the_rest() {
    let stack = [
        "corroder",
        "clone_chip",
        "daily_casts",
        "mimic",
        "clone_chip",
        "daily_casts",
        "diesel",
    ];
    for (index, kind, count) in [
        (0, CardKind::Hardware, 5),
        (1, CardKind::Program, 4),
        (2, CardKind::Resource, 6),
    ] {
        for take in [true, false] {
            let (b, events) = record(
                "the_wizards_chest",
                json!({"stack":stack,"flags":{"success:hq":1,"success:archives":1,"success:rd":1}}),
                &[Use("the_wizards_chest"), Count(index), Take(take)],
            );
            assert_eq!(
                b.game
                    .rig
                    .iter()
                    .map(|p| p.id.card().kind)
                    .collect::<Vec<_>>(),
                if take { vec![kind] } else { vec![] }
            );
            assert_eq!(b.game.runner.credits, 30);
            let mut aside = Vec::new();
            let mut returned = false;
            for fact in &events {
                match fact {
                    Occurrence::SetAside { side, ids, batch } => {
                        assert!(!returned && !batch);
                        assert_eq!(*side, Side::Runner);
                        assert_eq!(ids.len(), 1);
                        aside.push(ids[0].name());
                    }
                    Occurrence::Shuffled {
                        side: Side::Runner, ..
                    } => {
                        assert_eq!(aside, stack[..count]);
                        returned = true;
                    }
                    _ => {}
                }
            }
            assert!(returned);
            assert_eq!(b.game.runner.deck.len(), stack.len() - usize::from(take));
        }
    }
}

// hardware:madani uses hosted programs
#[test]
fn a_held_program_can_move_to_the_rig() {
    let b = scenario(
        "madani",
        json!({"held":["corroder","mimic"]}),
        &[AbilityMode("install"), Card("corroder")],
    );
    assert!(installed(&b, "corroder").is_some());
}

#[test]
fn a_faceup_search_exposes_only_the_checked_prefix_and_keeps_duplicate_copies_distinct() {
    let mut b = open(
        "the_wizards_chest",
        json!({
            "stack":["corroder","clone_chip","corroder","diesel"],
            "flags":{"success:hq":1,"success:archives":1,"success:rd":1}
        }),
    );
    b.choose(|a| a["kind"] == "ability" && a["id"] == "the_wizards_chest");
    let index = b
        .game
        .actions()
        .iter()
        .position(|a| *a == crate::Action::Runner(runner::Choice::Amount(1)))
        .unwrap();
    b.choose_index(index, None);
    let mut b = b.reopen();
    let handles = b
        .game
        .runner
        .resolving
        .iter()
        .map(|p| b.game.handle(p))
        .collect::<Vec<_>>();
    assert_eq!(handles.len(), 3);
    assert_ne!(handles[0], handles[2]);
    for seat in [Side::Corp, Side::Runner] {
        let v = crate::view::view(&b.game, seat, &b.game.actions());
        let public = v["runner"]["other"].as_array().unwrap();
        assert_eq!(public.len(), 3);
        for (i, print) in ["corroder", "clone_chip", "corroder"]
            .into_iter()
            .enumerate()
        {
            assert_eq!(public[i]["id"], print);
            assert_eq!(public[i]["uid"], handles[i]);
            assert_eq!(public[i]["otherZone"], "aside");
        }
    }
    b.choose(|a| a["card"] == handles[2]);
    assert_eq!(
        b.game.handle(installed(&b, "corroder").unwrap()),
        handles[2]
    );
    assert_eq!(b.game.runner.deck.len(), 3);
}
