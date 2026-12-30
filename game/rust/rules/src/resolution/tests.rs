use super::*;
use crate::{
    Action, Event,
    test_support::{install, restore, table},
};

fn ask_tag(g: &mut Game) {
    g.runner.tags = 2;
    let source = g.runner.identity.uid;
    g.ask(
        Runner,
        Runner,
        source,
        crate::Effect::ChooseTags(trace7_cards::selection::TagOffer::Remove(1)),
    )
    .unwrap();
}

#[test]
fn a_funded_prevention_finishes_before_returning_the_original_tag_choice_once() {
    use trace7_cards::behavior::Damage;
    for record in [false, true] {
        let mut g = table();
        if record {
            g.begin_recording();
        }
        ask_tag(&mut g);
        let source = g.prompt.unwrap().source;
        let offer = g.actions();
        install(&mut g, "net_shield");
        let recurring = install(&mut g, "mantle");
        g.piece_mut(recurring).unwrap().credits = 1;
        g.manual_funding[Runner as usize] = true;
        let grip = g.runner.hand.len();
        // Isolate the timing of an interrupt over an unanswered instruction.
        g.damage(1, Damage::Net).unwrap();
        assert_eq!(g.answer_owner(), Some(Answer::Prevention));
        assert!(g.ordinary_prompt().is_none());
        let mut g = restore(&g);
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(g.answer_owner(), Some(Answer::Funding));
        assert_eq!(g.actions(), [Action::Funding(1), Action::Funding(0)]);
        let mut g = restore(&g);
        for amount in [0, 1] {
            let mut paid = restore(&g);
            paid.apply(Action::Funding(amount)).unwrap();
            assert!(paid.incoming_damage().is_none());
            assert_eq!(paid.ordinary_prompt().unwrap().source, source);
            assert_eq!(paid.actions(), offer);
            assert_eq!(paid.runner.tags, 2);
            assert_eq!(paid.runner.hand.len(), grip);
            assert_eq!(paid.runner.credits, 11 + amount);
            assert_eq!(paid.piece(recurring).unwrap().credits, 1 - amount);
            let mut paid = restore(&paid);
            paid.apply(Action::Runner(runner::Choice::Amount(1)))
                .unwrap();
            assert_eq!((paid.phase, paid.side), (Phase::Action, Runner));
            assert_eq!(paid.runner.tags, 1);
            assert!(!paid.waiting_for_answer());
            assert_eq!(restore(&paid).runner.credits, 11 + amount);
        }
        assert!(g.apply(Action::Runner(runner::Choice::Amount(1))).is_err());
    }
}

#[test]
fn an_observer_during_prevention_cannot_take_or_replace_the_callers_question() {
    use crate::runner::{Choice::Mode, Mode::Load};
    let mut g = table();
    let bank = install(&mut g, "net_mercur");
    g.piece_mut(bank).unwrap().credits = 1;
    install(&mut g, "net_shield");
    g.apply(Action::Run("hq".into())).unwrap();
    let window = g.run.as_ref().unwrap().phase;
    let seat = g.side;
    ask_tag(&mut g);
    let original = g.actions();
    g.manual_funding[Runner as usize] = true;
    g.damage(1, trace7_cards::behavior::Damage::Net).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Funding(1)).unwrap();
    assert_eq!(g.piece(bank).unwrap().credits, 0);
    assert_eq!(g.incoming_damage().unwrap().remaining, 1);
    assert_eq!(g.answer_owner(), Some(Answer::Runner));
    assert!(g.ordinary_prompt().is_none());
    assert!(
        g.ask(Runner, Runner, bank, crate::Effect::OptionalRandomHqAccess)
            .is_err()
    );
    let mut g = restore(&g);
    g.apply(Action::Runner(Mode(Load))).unwrap();
    assert_eq!(g.piece(bank).unwrap().credits, 1);
    assert!(g.incoming_damage().is_none());
    assert_eq!(g.actions(), original);
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Amount(1))).unwrap();
    assert_eq!(g.runner.tags, 1);
    assert_eq!((g.run.as_ref().unwrap().phase, g.side), (window, seat));
}

#[test]
fn recovery_rejects_a_second_unrelated_answer_even_if_a_menu_is_available() {
    let mut invalid = table();
    ask_tag(&mut invalid);
    invalid.runner_pending = Some(runner::Pending::Search {
        source: invalid.runner.identity.uid,
    });
    assert!(!invalid.actions().is_empty());
    assert!(invalid.bind("production-rules", ["starter"; 2]).is_err());
    let mut wrong_phase = table();
    ask_tag(&mut wrong_phase);
    wrong_phase.phase = Phase::Action;
    assert!(
        wrong_phase
            .bind("production-rules", ["starter"; 2])
            .is_err()
    );
    let mut wrong_seat = table();
    install(&mut wrong_seat, "net_shield");
    wrong_seat
        .damage(1, trace7_cards::behavior::Damage::Net)
        .unwrap();
    wrong_seat.side = Corp;
    assert!(wrong_seat.bind("production-rules", ["starter"; 2]).is_err());
}

// A payment interruption on the Corp turn can be nested under an
// unrelated, otherwise indistinguishable OutsideSpent instruction.
fn attacked() -> (Game, crate::Uid, crate::Uid) {
    let mut g = table();
    let grid = install(&mut g, "shackleton_grid");
    let mercur = install(&mut g, "net_mercur");
    g.apply(Action::Run("hq".into())).unwrap();
    g.active = Corp;
    (g, grid, mercur)
}

#[test]
fn manual_funding_cannot_be_followed_by_a_synchronous_second_debit() {
    // A mandatory credit debit can request a split. If declared before a
    // second component, it must stop there and leave that component unpaid.
    let mut g = table();
    let source = install(&mut g, "net_shield");
    let account = install(&mut g, "mantle");
    g.piece_mut(account).unwrap().credits = 1;
    g.manual_funding[Runner as usize] = true;
    let clicks = g.runner.clicks;
    let pool = g.runner.credits;
    let result = cost::debit(|g| crate::pay::ability_balance(g, source, 1))
        .and(cost::debit(|g| g.spend(Runner, 1)))
        .settle(&mut g);
    assert_eq!(result, Err("Unfinished cost component"));
    assert_eq!(g.answer_owner(), Some(Answer::Funding));
    assert_eq!(g.runner.clicks, clicks);
    assert_eq!(g.runner.credits, pool);
    assert_eq!(g.piece(account).unwrap().credits, 1);
}

#[test]
fn an_outer_spend_cannot_claim_a_childs_reaction() {
    let (mut g, grid, mercur) = attacked();
    g.queue_outside_spend(None, Vec::new()).unwrap();
    let earned =
        runner::Trigger::new(&g, g.piece(mercur).unwrap(), Event::FirstStealthSpend, None).unwrap();
    let caller = cost::debit(|g| runner::queue_observers(g, vec![earned]))
        .and(cost::debit(|g| g.spend(Runner, 1)))
        .pay(&mut g)
        .unwrap();
    assert!(caller.owns_group(&g));
    for mut branch in [restore(&g), g] {
        branch.settle().unwrap();
        assert_eq!(branch.side, Runner);
        assert!(branch.runner_pending.is_some());
        assert!(branch.prompt.is_none());
        assert!(
            matches!(branch.queue.last(), Some(Task::Triggers{event:Event::OutsideSpent, remaining, ..}) if remaining[0].source == grid)
        );
    }
}

#[test]
fn trash_and_spend_observers_share_the_window_before_a_paid_search() {
    let mut g = table();
    let mut operation = g.corp.deck.pop().unwrap();
    operation.id = crate::id("death_and_taxes").unwrap();
    let taxes = operation.uid;
    g.corp.resolving.push(operation);
    g.announce_current(Corp, taxes, false).unwrap();
    let grid = install(&mut g, "shackleton_grid");
    let code = install(&mut g, "self_modifying_code");
    g.runner.deck[0].id = crate::id("mantle").unwrap();
    let found = g.runner.deck[0].uid;
    let search = Action::Runner(runner::Choice::Pick(found));
    let pool = g.corp.credits;
    g.bad_pub = 2;
    // Pay the search with run credits and leave the install price in the pool.
    g.runner.credits = g.runner.deck[0].id.card().cost.unwrap();
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(Action::Ability {
        uid: code,
        index: 0,
    })
    .unwrap();
    assert_eq!(g.runner.discard[0].uid, code);
    assert_eq!(g.run.as_ref().unwrap().credits, 0);
    for order in [[grid, taxes], [taxes, grid]] {
        let mut branch = restore(&g);
        branch.apply(Action::Select(order[0])).unwrap();
        for source in order {
            assert_eq!(branch.side, Corp);
            assert_eq!(branch.prompt.unwrap().source, source);
            branch = restore(&branch);
            branch.apply(Action::Answer(source == taxes)).unwrap();
        }
        assert_eq!(branch.corp.credits, pool + 1);
        branch.apply(search.clone()).unwrap();
        assert!(branch.rig.iter().any(|p| p.uid == found));
        assert_eq!(branch.runner.credits, 0);
    }
}

#[test]
fn losing_one_observer_inside_a_cost_keeps_the_other_seats_reaction_and_both_debits() {
    let (mut g, grid, mercur) = attacked();
    let program = install(&mut g, "houdini");
    let bank = install(&mut g, "penumbral_toolkit");
    g.piece_mut(bank).unwrap().credits = 1;
    g.runner.credits = 0;
    let clicks = g.runner.clicks;
    cost::debit(|g| crate::pay::stealth_pay(g, program, 1))
        .and(cost::debit(|g| g.spend(Runner, 1)))
        .settle(&mut g)
        .unwrap();

    // Isolate a loss at the checkpoint before releasing the collector.
    // Both cards have regained their text by the time either seat acts.
    for lost in [grid, mercur] {
        let mut branch = restore(&g);
        branch.runner_state.muted.push((lost, branch.serial));
        branch.retire_blanked_observers();
        branch.runner_state.muted.clear();
        for mut b in [restore(&branch), branch] {
            b.settle().unwrap();
            if lost == mercur {
                assert_eq!(b.side, Corp);
                assert_eq!(b.prompt.unwrap().source, grid);
                b.apply(Action::Answer(false)).unwrap();
            } else {
                assert_eq!(b.side, Runner);
                assert!(b.prompt.is_none());
                // The last Stealth credit also emptied the Toolkit. Both
                // Runner reactions survive the loss of the Corp observer.
                let order = |uid| Action::Runner(runner::Choice::Order(uid));
                assert_eq!(b.actions().len(), 2);
                assert!(b.actions().contains(&order(bank)));
                assert!(b.actions().contains(&order(mercur)));
                b.apply(order(mercur)).unwrap();
                assert_eq!(b.piece(bank).unwrap().credits, 0);
                assert_eq!(b.runner.clicks, clicks - 1);
                b = restore(&b);
                b.apply(Action::Runner(runner::Choice::Mode(runner::Mode::Load)))
                    .unwrap();
            }
            assert!(!b.waiting_for_answer());
            assert_eq!(b.piece(mercur).unwrap().credits, i16::from(lost == grid));
            assert!(b.runner.discard.iter().any(|p| p.uid == bank));
            assert_eq!(b.piece(bank).unwrap().credits, 0);
            assert_eq!(b.runner.clicks, clicks - 1);
        }
    }
}

#[test]
fn the_active_seat_finishes_all_spends_before_the_other_seat_acts() {
    for one_price in [false, true] {
        let (mut g, grid, mercur) = attacked();
        let program = install(&mut g, "houdini");
        let bank = install(&mut g, "penumbral_toolkit");
        g.piece_mut(bank).unwrap().credits = 2;
        g.runner.credits = 0;
        if one_price {
            cost::restricted(&mut g, program, 2, |_, _, _| Ok(())).unwrap();
        } else {
            cost::debit(|g| crate::pay::stealth_pay(g, program, 1))
                .and(cost::debit(|g| crate::pay::ability_pay(g, program, 1)))
                .settle(&mut g)
                .unwrap();
        }
        assert_eq!(g.piece(bank).unwrap().credits, i16::from(one_price));
        for mut branch in [restore(&g), g] {
            branch.settle().unwrap();
            assert_eq!(branch.piece(bank).unwrap().credits, 0);
            if !one_price {
                assert_eq!(branch.trigger_order(), [grid, grid]);
                let parts = branch.actions();
                assert_ne!(parts[0], parts[1]);
                branch = restore(&branch);
                branch.apply(parts[1].clone()).unwrap();
                let mut accept = restore(&branch);
                accept.apply(Action::Answer(true)).unwrap();
                assert_eq!(accept.runner.hand.len(), 1);
                assert_eq!(accept.side, Runner);
                assert!(accept.runner_pending.is_some());
            }
            for _ in 0..if one_price { 1 } else { 2 } {
                assert_eq!(branch.side, Corp);
                assert_eq!(branch.prompt.as_ref().unwrap().source, grid);
                assert!(branch.runner_pending.is_none());
                branch = restore(&branch);
                branch.apply(Action::Answer(false)).unwrap();
            }
            assert_eq!(branch.side, Runner);
            assert!(branch.runner_pending.is_some());
            assert_eq!(branch.piece(mercur).unwrap().credits, 0);
            assert!(
                !branch
                    .queue
                    .iter()
                    .any(|t| matches!(t, Task::CostObservers(_)))
            );
        }
    }
}
