use super::*;

#[test]
fn paid_copy_search_installs_only_the_selected_print_and_can_repeat() {
    let mut g = table();
    let rabbit = id("rabbit_hole").unwrap();
    g.runner.deck[0].id = rabbit;
    g.runner.deck[1].id = id("unity").unwrap();
    let target = g.runner.deck[0].uid;
    let unrelated = g.runner.deck[1].uid;
    play(&mut g, "rabbit_hole");
    let cash = g.runner.credits;
    let clicks = g.runner.clicks;
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Confirm(true))).unwrap();
    let mut g = restore(&g);
    assert!(
        !g.actions()
            .contains(&Action::Runner(Choice::Pick(unrelated)))
    );
    g.apply(Action::Runner(Choice::Pick(target))).unwrap();
    assert_eq!(g.runner.clicks, clicks);
    assert_eq!(g.runner.credits, cash - rabbit.card().cost.unwrap());
    assert_eq!(g.rig.iter().filter(|p| p.id == rabbit).count(), 2);
    g.apply(Action::Runner(Choice::Confirm(false))).unwrap();
    assert!(g.runner_pending.is_none());
}

#[test]
fn first_install_can_move_multiple_physical_copies_without_a_trash_trigger() {
    let mut g = table();
    install(&mut g, "paige_piper");
    let print = id("unity").unwrap();
    for p in &mut g.runner.deck[..2] {
        p.id = print;
    }
    let size = g.runner.deck.len();
    play(&mut g, "unity");
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Amount(2))).unwrap();
    assert_eq!(g.runner.deck.len(), size - 2);
    assert_eq!(g.runner.discard.iter().filter(|p| p.id == print).count(), 2);
    advance(&mut g);
    play(&mut g, "rabbit_hole");
    assert_eq!(
        g.actions(),
        [
            Action::Runner(Choice::Confirm(true)),
            Action::Runner(Choice::Confirm(false))
        ]
    );
    g.apply(Action::Runner(Choice::Confirm(false))).unwrap();
    assert!(g.runner_pending.is_none());
}

#[test]
fn a_search_attaches_only_to_the_installed_breaker_and_follows_it_out_of_play() {
    let mut g = table();
    let target = g.runner.deck[0].uid;
    g.runner.deck[0].id = id("creeper").unwrap();
    g.runner.deck[1].id = id("corroder").unwrap();
    let source = play(&mut g, "reboot_cloudburst");
    let pick = Action::Runner(Choice::Pick(target));
    assert_eq!(g.actions(), [pick.clone(), Action::Runner(Choice::Pass)]);
    let mut g = restore(&g);
    g.apply(pick).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.piece(source).unwrap().host, Some(target));
    assert_eq!(crate::run::strength(&g, target), Some(3));
    g.return_to_hand(target).unwrap();
    g.settle().unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == source));
}

#[test]
fn a_searched_run_waives_additional_costs_and_preserves_the_remaining_clicks() {
    let mut g = table();
    g.runner.deck[0].id = id("dirty_laundry").unwrap();
    let target = g.runner.deck[0].uid;
    g.runner.deck[1].id = id("sure_gamble").unwrap();
    g.begin_recording();
    let parent = play(&mut g, "planned_assault");
    let mut g = restore(&g);
    g.begin_recording();
    let pick = Action::Runner(Choice::Reveal(target));
    assert_eq!(g.actions(), [pick.clone(), Action::Runner(Choice::Pass)]);
    let credits = g.runner.credits;
    let clicks = g.runner.clicks;
    g.apply(pick).unwrap();
    let grant = g
        .activity()
        .events
        .iter()
        .find_map(|entry| match entry.fact {
            crate::Occurrence::Played {
                card,
                from: crate::Location::Other,
                grant,
                ..
            } if card.uid == target => grant,
            _ => None,
        })
        .expect("searched event should retain the action that granted it");
    assert!(matches!(grant.cause, crate::Cause::Play(card) if card.uid == parent));
    assert!(g.activity().events.iter().any(|entry| {
        matches!(entry.fact, crate::Occurrence::Shuffled { .. }) && entry.origin == grant
    }));
    let mut g = restore(&g);
    assert_eq!(g.runner.clicks, clicks);
    assert_eq!(g.runner.credits, credits - 2);
    g.apply(Action::Runner(Choice::Run("archives".into())))
        .unwrap();
    for _ in 0..32 {
        if g.run.is_none() {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.runner.credits, credits + 3);
    assert_eq!(
        g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [target, parent]
    );
}

#[test]
fn a_variable_run_grant_shuffles_before_the_price_and_commits_the_chosen_copy_once() {
    use crate::corp_extra::orders::Choice::Amount;
    let mut g = table();
    let hardware = install(&mut g, "patchwork");
    let print = id("bribery").unwrap();
    g.runner.deck[0].id = print;
    g.runner.deck[1].id = print;
    let selected = g.runner.deck[1].uid;
    let other = g.runner.deck[0].uid;
    g.begin_recording();
    let source = play(&mut g, "planned_assault");
    // Decline for the initiating event. The search target ignores additional
    // costs, so the unused hardware must not interrupt its price choice.
    g.apply(Action::Runner(Choice::Pass)).unwrap();
    let credits = g.runner.credits;
    g.begin_recording();
    g.apply(Action::Runner(Choice::Reveal(selected))).unwrap();
    assert!(g.runner.deck.iter().any(|p| p.uid == other));
    assert!(g.runner.resolving.iter().any(|p| p.uid == selected));
    assert_eq!(g.runner.credits, credits);
    let grant = g
        .activity()
        .events
        .iter()
        .find(|entry| matches!(entry.fact, crate::Occurrence::Shuffled { .. }))
        .unwrap()
        .origin;
    assert!(matches!(grant.cause, crate::Cause::Play(card) if card.uid == source));
    let shuffled = g.random_index;
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::CorpChoice(Amount(2))).unwrap();
    assert_eq!(g.random_index, shuffled);
    assert_eq!(g.runner.credits, credits - 2);
    assert_ne!(g.piece(hardware).unwrap().used, Some(g.serial));
    let count = g
        .activity()
        .events
        .iter()
        .filter(|entry| {
            matches!(
                entry.fact,
                crate::Occurrence::Played {
                    card,
                    grant: Some(parent),
                    from: crate::Location::Other,
                    ..
                } if card.uid == selected && parent == grant
            )
        })
        .count();
    assert_eq!(count, 1);
}

#[test]
fn a_top_install_trashes_only_the_unselected_original_cards_and_does_not_shuffle() {
    let mut g = table();
    g.runner.deck[1].id = id("corroder").unwrap();
    let program = g.runner.deck[1].uid;
    let count = g.runner.deck.len();
    let event = play(&mut g, "frantic_coding");
    let menu = g.actions();
    let pick = Action::Runner(Choice::Pick(program));
    assert_eq!(menu, [pick.clone(), Action::Runner(Choice::Pass)]);
    let mut declined = restore(&g);
    declined.apply(Action::Runner(Choice::Pass)).unwrap();
    assert_eq!(declined.runner.discard.len(), count + 1);
    g.apply(pick).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == program));
    assert_eq!(g.runner.discard.len(), count);
    assert_eq!(g.runner.discard.last().unwrap().uid, event);
    assert_eq!(g.runner_state.install_discount(), 0);
}
