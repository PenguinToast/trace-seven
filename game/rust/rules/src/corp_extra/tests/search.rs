//! A search commits only its chosen copies. A reveal, a transfer and a
//! shuffle are distinct events, even when they finish in one decision.
use super::*;
use crate::{Location, Occurrence, view::view};

fn step(g: &mut Game, action: Action) {
    let choices = g.actions();
    assert!(
        choices.contains(&action),
        "missing {action:?} in {choices:?}"
    );
    let mut cold = restore(g);
    for game in [&mut *g, &mut cold] {
        game.begin_recording();
        game.apply(action.clone()).unwrap();
    }
    assert_eq!(cold.actions(), g.actions());
    assert_eq!(cold.activity(), g.activity());
    for seat in [Corp, crate::Side::Runner] {
        let menu = if g.side == seat { g.actions() } else { vec![] };
        assert_eq!(view(&cold, seat, &menu), view(g, seat, &menu));
    }
}

fn launch(g: &mut Game, name: &str) {
    let id = id(name).unwrap();
    g.corp.hand[0].id = id;
    let uid = g.corp.hand[0].uid;
    let cost = g.operation_cost(id);
    step(g, Action::Play { uid, cost });
}

fn copies_in_archives(g: &mut Game, count: usize) -> Vec<Uid> {
    (0..count)
        .map(|_| {
            let mut p = g.corp.deck.pop().unwrap();
            p.id = id("ice_wall").unwrap();
            p.faceup = true;
            let uid = p.uid;
            g.corp.discard.push(p);
            uid
        })
        .collect()
}

fn required_pick(g: &mut Game, uid: Uid) {
    assert!(!g.actions().contains(&Action::Answer(false)));
    assert!(restore(g).apply(Action::Answer(false)).is_err());
    step(g, Action::Select(uid));
}

#[test]
fn mandatory_archives_shuffle_cannot_end_early_with_copies_left() {
    for count in 0..=3 {
        let mut g = corp();
        let copies = copies_in_archives(&mut g, count);
        let source = install(&mut g, "reboot_acheron");
        g.trigger(source, crate::Event::Rezzed).unwrap();
        g.settle().unwrap();
        for &uid in copies.iter().rev().take(2) {
            required_pick(&mut g, uid);
            assert!(!g.actions().contains(&Action::Select(uid)));
        }
        assert_eq!(g.corp.discard.len(), count.saturating_sub(2));
        if count == 3 {
            assert_eq!(g.corp.discard[0].uid, copies[0]);
        }
        assert!(
            copies
                .iter()
                .rev()
                .take(2)
                .all(|&uid| g.corp.deck.iter().any(|p| p.uid == uid))
        );
        assert!(g.prompt.is_none());
    }
}

#[test]
fn mandatory_flip_recycles_only_chosen_copies_then_places_the_endpoints() {
    for count in 0..=5 {
        let mut g = corp();
        let copies = copies_in_archives(&mut g, count);
        let uid = agenda(&mut g, "reboot_uncanny_compulsion");
        g.phase = Phase::Response;
        step(&mut g, Action::Score(uid));
        let flipped: Vec<_> = copies.iter().rev().take(4).copied().collect();
        for &uid in &flipped {
            required_pick(&mut g, uid);
        }
        assert_eq!(g.staged_archives, flipped);
        for &uid in flipped.iter().take(2) {
            assert_eq!(
                g.actions(),
                flipped
                    .iter()
                    .filter(|u| !g.selected.contains(u))
                    .copied()
                    .map(Action::Select)
                    .collect::<Vec<_>>(),
            );
            required_pick(&mut g, uid);
        }
        if let Some(&top) = flipped.get(2) {
            required_pick(&mut g, top);
            assert_eq!(g.corp.deck[0].uid, top);
        }
        if let Some(&bottom) = flipped.get(3) {
            assert_eq!(g.corp.deck.last().unwrap().uid, bottom);
        }
        assert!(g.prompt.is_none());
        assert!(g.staged_archives.is_empty());
        assert_eq!(g.corp.discard.len(), count.saturating_sub(4));
        if count == 5 {
            assert_eq!(g.corp.discard[0].uid, copies[0]);
            assert!(g.corp.discard[0].faceup);
        }
    }
}

fn install_ice(g: &mut Game, target: Uid, site: &str) {
    let install = g.actions().into_iter().find(|a| {
        matches!(a, Action::Install { uid, server: Some(s), .. } if *uid == target && s == site)
    });
    step(g, install.unwrap());
    assert!(g.server(site).unwrap().ice.iter().any(|p| p.uid == target));
}

fn search(name: &str, find: bool) {
    let mut g = corp();
    g.runner.tags = 2;
    g.corp.credits = 30;
    let mut score = g.corp.deck.pop().unwrap();
    score.id = id("send_a_message").unwrap();
    score.faceup = true;
    g.corp.points = 3;
    g.corp.scored.push(score);
    let print = id(match name {
        "recruiting_trip" => "bernice_mai",
        "reboot_due_diligence" => "closed_accounts",
        "reboot_crunch_time" | "secure_and_protect" => "ice_wall",
        _ => "offworld_office",
    })
    .unwrap();
    let archives = find && name == "reboot_crunch_time";
    let other = g.corp.deck[0].uid;
    g.corp.deck[0].id = print;
    if name == "recruiting_trip" {
        g.corp.deck[1].id = id("keegan_lane").unwrap();
    } else if name == "localized_product_line" {
        g.corp.deck[1].id = print;
    }
    let mut card = g.corp.deck.pop().unwrap();
    card.id = print;
    let target = card.uid;
    if archives {
        g.corp.discard.push(card);
    } else {
        g.corp.deck.push(card);
    }
    let mut duplicate = g.corp.deck.remove(2);
    duplicate.id = id("ice_wall").unwrap();
    g.corp.discard.push(duplicate);
    let operation = g.corp.hand[0].uid;
    let hedge = g.corp.hand[1].uid;
    launch(&mut g, name);
    let before = g.corp.deck.len();
    if name == "recruiting_trip" {
        step(&mut g, Action::CorpChoice(orders::Choice::Amount(2)));
    }
    if name == "reboot_crunch_time" {
        step(&mut g, Action::Answer(!archives));
        assert_eq!(g.actions().contains(&Action::Select(other)), !find);
    }
    let multiple = find && name == "localized_product_line";
    if multiple {
        step(&mut g, Action::Select(other));
        assert!(g.actions().contains(&Action::Select(target)));
    }
    step(
        &mut g,
        if find {
            Action::Select(target)
        } else {
            Action::Answer(false)
        },
    );
    if find && matches!(name, "localized_product_line" | "recruiting_trip") {
        let progress = view(&g, Corp, &g.actions());
        assert_eq!(
            progress["pickProgress"]["picked"].as_array().unwrap().len(),
            1
        );
        assert!(g.revealed.is_empty());
        step(&mut g, Action::Answer(false));
    }
    if find && !matches!(name, "reboot_due_diligence" | "secure_and_protect") {
        let facts = &g.activity().events;
        let reveal = facts
            .iter()
            .find(|entry| {
                matches!(&entry.fact,
                    Occurrence::Reveal {ids, from: Some(from),..}
                        if ids == &vec![print; 1+usize::from(multiple)]
                        && matches!(from,Location::Discard) == archives
                )
            })
            .unwrap();
        let mut moved = Vec::new();
        for event in facts {
            if let Occurrence::ToHand { card, revealed, .. } = event.fact {
                moved.push(card.uid);
                assert_eq!(revealed, !multiple);
                if revealed {
                    assert_eq!(event.parent, Some(reveal.id));
                }
            }
        }
        assert_eq!(
            moved,
            if multiple {
                vec![other, target]
            } else {
                vec![target]
            }
        );
        if !archives {
            let shuffle = facts
                .iter()
                .position(|e| {
                    matches!(
                        e.fact,
                        Occurrence::Shuffled {
                            side: Corp,
                            batch: None
                        }
                    )
                })
                .unwrap();
            let transfer = facts
                .iter()
                .position(|e| matches!(e.fact, Occurrence::ToHand { .. }))
                .unwrap();
            assert_eq!(
                shuffle < transfer,
                matches!(name, "digital_rights_management" | "pivot")
            );
        }
    }
    if name == "digital_rights_management" {
        if find {
            assert!(g.actions().contains(&Action::Select(target)));
            step(&mut g, Action::Answer(false));
        } else {
            // HQ contains only operations. With no legal root to install,
            // the search decline also finishes the operation.
            assert!(g.prompt.is_none());
            assert_eq!(g.actions(), [Action::Continue]);
            assert!(g.apply(Action::Answer(false)).is_err());
        }
    }
    if name == "pivot" {
        step(
            &mut g,
            if find {
                Action::Select(hedge)
            } else {
                Action::Answer(false)
            },
        );
        assert_eq!(g.corp.discard.iter().any(|p| p.uid == hedge), find);
        assert_eq!(g.corp.hand.iter().any(|p| p.uid == hedge), !find);
    }
    if find && name == "secure_and_protect" {
        install_ice(&mut g, target, "archives");
    }
    assert!(g.corp.discard.iter().any(|p| p.uid == operation), "{name}");
    assert_eq!(g.corp.hand.iter().any(|p| p.uid == other), multiple);
    assert_eq!(g.corp.deck.iter().any(|p| p.uid == other), !multiple);
    assert_eq!(
        g.corp.deck.len(),
        before - usize::from(find && !archives) - usize::from(multiple)
    );
    if !find {
        assert!(g.corp.deck.iter().any(|p| p.uid == target));
    } else if name == "reboot_due_diligence" {
        assert!(g.corp.discard.iter().any(|p| p.uid == target));
        assert_eq!(g.runner.credits, 0);
    } else if name != "secure_and_protect" {
        assert!(g.corp.hand.iter().any(|p| p.uid == target));
    }
}

#[test]
fn search_or_decline_keeps_physical_copies_and_only_commits_after_selection() {
    for name in [
        "digital_rights_management",
        "fast_track",
        "localized_product_line",
        "recruiting_trip",
        "pivot",
        "reboot_crunch_time",
        "reboot_due_diligence",
        "secure_and_protect",
    ] {
        for find in [false, true] {
            search(name, find);
        }
    }
}

#[test]
fn searched_ice_is_revealed_before_installing_on_the_chosen_central() {
    for site in ["rd", "hq"] {
        let mut g = corp();
        let uid = g.corp.deck[0].uid;
        g.corp.deck[0].id = id("ice_wall").unwrap();
        g.corp.credits = 30;
        launch(&mut g, "secure_and_protect");
        step(&mut g, Action::Select(uid));
        assert!(g.activity().events.iter().any(|e| matches!(
            e.fact,
            Occurrence::Reveal {
                from: Some(Location::Deck),
                ..
            }
        )));
        install_ice(&mut g, uid, site);
        assert_eq!(g.corp.credits, 29);
    }
}

#[test]
fn agenda_score_unlocks_exactly_the_printed_number_of_hidden_searches() {
    for (name, count) in [
        ("aggressive_negotiation", 1),
        ("reboot_aggressive_negotiation", 2),
    ] {
        let mut g = corp();
        let target = agenda(&mut g, "offworld_office");
        g.corp.hand[0].id = id(name).unwrap();
        let op = g.corp.hand[0].uid;
        assert!(
            !g.actions()
                .iter()
                .any(|a| matches!(a, Action::Play { uid, .. } if *uid == op))
        );
        g.phase = Phase::Response;
        step(&mut g, Action::Score(target));
        g.combine().unwrap();
        let expected: Vec<_> = g.corp.deck.iter().take(count).map(|p| p.uid).collect();
        launch(&mut g, name);
        for uid in &expected {
            step(&mut g, Action::Select(*uid));
        }
        for uid in expected {
            assert!(g.corp.hand.iter().any(|p| p.uid == uid));
        }
        assert!(
            !g.activity()
                .events
                .iter()
                .any(|e| matches!(e.fact, Occurrence::Reveal { .. }))
        );
    }
}

#[test]
fn archives_recovery_is_private_and_does_not_replace_an_identical_copy() {
    for name in ["corporate_hospitality", "distract_the_masses"] {
        let mut g = corp();
        let mut copy = || {
            let mut p = g.corp.deck.pop().unwrap();
            p.id = id("ice_wall").unwrap();
            let uid = p.uid;
            g.corp.discard.push(p);
            uid
        };
        let keep = copy();
        let target = copy();
        launch(&mut g, name);
        if name == "corporate_hospitality" {
            step(&mut g, Action::Select(target));
            assert!(g.corp.hand.iter().any(|p| p.uid == target));
            assert!(g.activity().events.iter().any(|e| matches!(
                e.fact,
                Occurrence::ToHand { card, from: Location::Discard, public:false, revealed:false }
                    if card.uid == target
            )));
        } else {
            step(&mut g, Action::Answer(false));
            step(&mut g, Action::Select(target));
            let state = view(&g, Corp, &g.actions());
            assert_eq!(state["pickProgress"]["picked"].as_array().unwrap().len(), 1);
            step(&mut g, Action::Answer(false));
            assert!(g.corp.deck.iter().any(|p| p.uid == target));
        }
        assert!(g.corp.discard.iter().any(|p| p.uid == keep));
    }
}

#[test]
fn a_terminal_grandchild_cancels_only_the_remaining_operation_choices() {
    for grant in [
        None,
        Some("accelerated_diagnostics"),
        Some("consulting_visit"),
    ] {
        let mut g = corp();
        g.runner.tags = 1;
        g.corp.credits = 30;
        let parent = g.corp.hand[0].uid;
        let first = g.corp.hand[1].uid;
        let untouched = g.corp.hand[2].uid;
        g.corp.hand[1].id = id(grant.unwrap_or("ipo")).unwrap();
        let terminal = if grant.is_some() {
            g.corp.deck[0].id = id("ipo").unwrap();
            g.corp.deck[0].uid
        } else {
            first
        };
        let other_top = g.corp.deck[1].uid;
        launch(&mut g, "subcontract");
        step(&mut g, Action::Select(first));
        if grant.is_some() {
            step(&mut g, Action::Select(terminal));
        }
        assert_eq!(g.corp.clicks, 0, "{grant:?}");
        assert_eq!(g.phase, Phase::End, "{grant:?}");
        assert!(g.corp.hand.iter().any(|p| p.uid == untouched));
        assert!(g.corp.deck.iter().any(|p| p.uid == other_top));
        assert!(g.corp.resolving.is_empty() && g.queue.is_empty());
        let resolved: Vec<_> = g.corp.discard.iter().map(|p| p.uid).collect();
        if grant.is_some() {
            assert_eq!(resolved, [terminal, first, parent]);
        } else {
            assert_eq!(resolved, [terminal, parent]);
        }
    }
}

#[test]
fn nested_operation_uses_the_selected_hedge_fund_and_charges_its_cost_once() {
    for name in [
        "accelerated_diagnostics",
        "consulting_visit",
        "subcontract",
        "sudden_commandment",
    ] {
        let mut g = corp();
        g.runner.tags = 1;
        g.corp.credits = 30;
        let target = if name.starts_with('s') {
            g.corp.hand[1].uid
        } else {
            g.corp.deck[0].uid
        };
        launch(&mut g, name);
        let before = g.corp.credits;
        step(&mut g, Action::Select(target));
        assert_eq!(g.corp.credits, before + 4, "{name}");
        assert!(g.corp.discard.iter().any(|p| p.uid == target));
        if name == "consulting_visit" {
            let parent = id(name).unwrap();
            assert!(g.activity().events.iter().any(|e| matches!(
                e.fact,
                Occurrence::Played {
                    card,
                    from: Location::Other,
                    grant: Some(grant),
                    ..
                } if card.uid == target
                    && matches!(grant.cause, crate::Cause::Play(source) if source.print == parent)
                    && grant.invocation != e.origin.invocation
            )));
            assert!(g.activity().events.iter().any(|e| matches!(
                e.fact,
                Occurrence::Reveal {
                    from: Some(Location::Deck),
                    ..
                }
            )));
        }
    }
}

#[test]
fn short_rd_selection_returns_the_untrashed_copy_even_without_an_ordering_question() {
    let mut g = corp();
    let uid = agenda(&mut g, "bacterial_programming");
    while g.corp.deck.len() > 3 {
        let card = g.corp.deck.pop().unwrap();
        g.corp.discard.push(card);
    }
    let returned = g.corp.deck[0].uid;
    let original = g.corp.deck[0].handle;
    let taken = g.corp.deck[1].uid;
    let trashed = g.corp.deck[2].uid;
    g.phase = Phase::Response;
    step(&mut g, Action::Score(uid));
    step(&mut g, Action::Answer(true));
    step(&mut g, Action::Select(taken));
    step(&mut g, Action::Answer(false));
    assert!(g.corp.hand.iter().any(|p| p.uid == taken));
    step(&mut g, Action::Select(trashed));
    assert!(g.corp.deck.iter().any(|p| p.uid == trashed));
    step(&mut g, Action::Answer(false));
    assert!(g.prompt.is_none());
    assert_eq!(g.corp.deck.len(), 1);
    assert_eq!(g.corp.deck[0].uid, returned);
    assert_ne!(g.corp.deck[0].handle, original);
    assert!(g.corp.discard.iter().any(|p| p.uid == trashed));
}
