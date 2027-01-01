//! The active interruption owns a single effect. Nested choices can
//! suspend it, even when the second effect has an identical cause.
use super::*;
use crate::view::view;

#[test]
fn a_nested_meat_hit_shields_an_older_net_hit_until_the_runner_returns() {
    let mut g = table();
    let guard = install(&mut g, "prana_condenser");
    let armor = install(&mut g, "plascrete_carapace");
    g.piece_mut(armor).unwrap().power = 2;
    let source = g.corp.identity.uid;
    let grip = g.runner.hand.len();
    let credits = g.corp.credits;
    g.damage_from(source, 2, Damage::Net).unwrap();
    assert_eq!(g.pending_net(), 2);
    g.damage_from(source, 1, Damage::Meat).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.incoming_damage().unwrap().kind, Damage::Meat);
    assert_eq!(g.pending_net(), 0);
    assert!(g.prevent_net(guard, 1).is_err());
    for seat in [Corp, Runner] {
        assert_eq!(view(&g, seat, &[])["incomingDamage"]["amount"], 1);
    }

    // At the payment checkpoint the inner hit is back on the stack,
    // already prevented. Its parent is still out of reach.
    g.answer_prevention(Action::Prevent(1)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.incoming_damage().unwrap().remaining, 0);
    assert_eq!(g.pending_net(), 0);
    assert!(g.prevent_net(guard, 1).is_err());
    g.settle().unwrap();
    assert_eq!(g.pending_net(), 2);
    assert_eq!(g.prompt.unwrap().source, guard);
    assert_eq!(g.piece(armor).unwrap().power, 1);
    for accept in [false, true] {
        let mut branch = restore(&g);
        branch.apply(Action::Answer(accept)).unwrap();
        assert_eq!(branch.corp.credits, credits + if accept { 3 } else { 0 });
        assert_eq!(branch.runner.hand.len(), grip - if accept { 1 } else { 2 });
        assert_eq!(branch.piece(guard).unwrap().power, i16::from(accept));
        assert!(branch.incoming_damage().is_none());
    }
}

#[test]
fn a_tag_offer_cannot_spend_a_suspended_net_hit() {
    let mut g = table();
    let guard = install(&mut g, "prana_condenser");
    let forger = install(&mut g, "forger");
    let source = g.corp.identity.uid;
    g.damage_from(source, 2, Damage::Net).unwrap();
    g.tag_from(source, 1).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    assert_eq!(g.prompt.unwrap().source, forger);
    assert_eq!(tags(&g), 1);
    assert_eq!(paired_damage(&g), 0);
    assert_eq!(g.pending_net(), 0);
    assert_eq!(g.incoming_damage().unwrap().remaining, 2);
    assert!(g.prevent_net(guard, 1).is_err());
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.runner.tags, 1);
    assert_eq!(tags(&g), 0);
    assert_eq!(g.pending_net(), 2);
    assert_eq!(g.prompt.unwrap().source, guard);
}

#[test]
fn a_net_hit_cannot_borrow_the_tag_or_damage_of_a_suspended_pair() {
    let mut g = table();
    let source = install(&mut g, "snare");
    let guard = install(&mut g, "prana_condenser");
    let forger = install(&mut g, "forger");
    let grip = g.runner.hand.len();
    g.tag_then_net(source, 1, 3).unwrap();
    // An earlier save keeps the paired tag window behind this callback.
    let frame = g
        .queue
        .iter_mut()
        .find(|t| matches!(t, Task::FinishTags { .. }))
        .unwrap();
    *frame = Task::Apply {
        owner: Runner,
        source,
        subject: None,
        event: None,
        sibling: None,
        effect: Effect::FinishTags,
    };
    g.damage_from(source, 1, Damage::Net).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    assert_eq!(g.prompt.unwrap().source, guard);
    assert_eq!(g.pending_net(), 1);
    assert_eq!((tags(&g), paired_damage(&g)), (0, 0));
    assert!(tag_window_mut(&mut g).is_none());
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.prompt.unwrap().source, forger);
    assert_eq!((tags(&g), paired_damage(&g)), (1, 3));
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.pending_net(), 3);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.runner.hand.len(), grip - 3);
    assert_eq!(g.piece(guard).unwrap().power, 1);
}

#[test]
fn canceling_an_inner_stop_does_not_uncover_its_parent_early() {
    let mut g = table();
    let outer = install(&mut g, "ice_wall");
    let inner = install(&mut g, "enigma");
    let shield = install(&mut g, "lucky_charm");
    g.this_turn.successful.push("hq".into());
    g.apply(Action::Run("hq".into())).unwrap();
    run::end_from_card(&mut g, outer).unwrap();
    for expanded in [false, true] {
        let mut g = g.clone();
        if expanded {
            // Old saves may already have expanded a single reaction.
            let Some(Task::RunnerTriggers(group)) = g.queue.pop() else {
                panic!("missing stop reaction");
            };
            runner::triggers(&mut g, group).unwrap();
        }
        run::end_from_card(&mut g, inner).unwrap();
        g.settle().unwrap();
        let mut g = restore(&g);
        assert_eq!(cause(&g, RemoveToContinue).unwrap().uid, inner);
        g.piece_mut(inner).unwrap().rezzed = false;
        assert!(cause(&g, RemoveToContinue).is_none());
        assert!(pending_stop(&g));
        g.piece_mut(inner).unwrap().rezzed = true;
        g.respond(Action::Answer(true)).unwrap();
        assert!(!pending_stop(&g));
        assert!(cause(&g, RemoveToContinue).is_none());
        assert!(prevent_stop(&mut g, shield).is_err());
        g.settle().unwrap();
        assert!(g.run.is_none(), "the outer stop still ends the run");
        assert_eq!(
            g.runner.removed.iter().filter(|p| p.uid == shield).count(),
            1
        );
    }
}

#[test]
fn an_older_stop_keeps_its_signed_choices_but_never_follows_a_second_visit() {
    let mut g = table();
    install(&mut g, "ice_wall");
    let shield = install(&mut g, "lucky_charm");
    g.this_turn.successful.push("hq".into());
    g.apply(Action::Run("hq".into())).unwrap();
    ready(&mut g, RemoveToContinue);
    let signed = |g: &Game| {
        serde_json::to_vec(&(g.decision_scope(), g.offer_terms(&Action::Answer(true)))).unwrap()
    };
    let mut old = serde_json::to_value(&g).unwrap();
    let stop = old["queue"]["pending"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find_map(|frame| frame["task"].get_mut("ForcedStop"))
        .unwrap();
    assert!(stop.as_object_mut().unwrap().remove("owner").is_some());
    let old = restore(&serde_json::from_value(old).unwrap());
    assert_eq!(signed(&g), signed(&old));
    for accept in [true, false] {
        let mut branch = restore(&old);
        branch.apply(Action::Answer(accept)).unwrap();
        assert_eq!(branch.run.is_some(), accept);
        assert_eq!(
            branch.runner.removed.iter().any(|p| p.uid == shield),
            accept
        );
    }

    let mut later = old;
    let owner = later.open_attack().unwrap();
    later.run.as_mut().unwrap().owner = owner;
    let mut later = restore(&later);
    assert_eq!(later.actions(), [Action::Answer(false)]);
    assert!(cause(&later, RemoveToContinue).is_none());
    assert!(prevent_stop(&mut later, shield).is_err());
    later.apply(Action::Answer(false)).unwrap();
    assert!(later.run.is_some());
    assert!(later.rig.iter().any(|p| p.uid == shield));
}
