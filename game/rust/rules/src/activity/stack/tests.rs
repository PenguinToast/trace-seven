use super::{Cause, Occurrence, Receipt};
use crate::{
    Action, Game, JournalEntry,
    Side::Corp,
    corp_extra::orders::Choice::Amount,
    id, run, runner,
    test_support::{install, restore, table},
};

#[track_caller]
fn only(g: &Game, matches: impl Fn(&JournalEntry) -> bool) -> &JournalEntry {
    let mut events = g.activity().events.iter().filter(|e| matches(e));
    let event = events.next().expect("missing causal event");
    assert!(events.next().is_none(), "duplicate causal event: {event:?}");
    event
}

#[track_caller]
fn corp_click(g: &Game) -> &JournalEntry {
    only(g, |e| {
        matches!(
            e.fact,
            Occurrence::Clicks {
                side: Corp,
                amount: -1,
                spent: true
            }
        )
    })
}

fn run_until(g: &mut Game, phase: run::Window) {
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..32 {
        if g.run.as_ref().is_some_and(|r| r.phase == phase) {
            return;
        }
        g.apply(Action::Continue).unwrap();
    }
    panic!("Did not reach {phase:?}");
}

#[test]
fn the_grant_survives_search_shuffle_and_a_resumed_variable_price() {
    let mut g = table();
    g.runner.hand[0].id = id("planned_assault").unwrap();
    g.runner.deck[0].id = id("bribery").unwrap();
    let grant = g.runner.hand[0].uid;
    let selected = g.runner.deck[0].uid;
    g.begin_recording();
    let play = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Play { uid, .. } if *uid == grant))
        .unwrap();
    g.apply(play).unwrap();
    let announcement = only(
        &g,
        |e| matches!(e.fact, Occurrence::Played { card, .. } if card.uid == grant),
    );
    let (parent, origin) = (announcement.id, announcement.origin);
    g.begin_recording();
    g.apply(Action::Runner(runner::Choice::Reveal(selected)))
        .unwrap();
    assert!(
        g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, Occurrence::Shuffled { .. }))
    );
    let mut g = restore(&g);
    assert!(g.pending_receipts().any(|r| r == Receipt::Event(parent)));
    g.begin_recording();
    g.apply(Action::CorpChoice(Amount(2))).unwrap();
    let child = only(
        &g,
        |e| matches!(e.fact, Occurrence::Played { card, grant: Some(by), .. } if card.uid == selected && by == origin),
    );
    assert_ne!(child.origin.invocation, origin.invocation);
    assert_eq!(child.parent, Some(parent));
    let debit = only(&g, |e| {
        e.origin == child.origin
            && matches!(
                e.fact, Occurrence::Credits(t) if t.delta == -2 && t.is_payment()
            )
    });
    assert_eq!(debit.parent, Some(parent));
}

#[test]
fn an_archives_grant_without_a_payment_still_opens_a_separate_play() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g.corp.credits = 0;
    g.runner.credits = 5;
    let grant = install(&mut g, "bryan_stinson");
    let mut operation = g.corp.hand.pop().unwrap();
    operation.faceup = true;
    let selected = operation.uid;
    g.corp.discard.push(operation);
    g.begin_recording();
    g.apply(Action::Ability {
        uid: grant,
        index: 0,
    })
    .unwrap();
    let click = corp_click(&g);
    let (parent, origin) = (click.id, click.origin);
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Select(selected)).unwrap();
    let play = only(
        &g,
        |e| matches!(e.fact, Occurrence::Played { card, grant: Some(by), click_cost: 0, .. } if card.uid == selected && by == origin),
    );
    assert!(matches!(play.origin.cause, Cause::Play(p) if p.uid == selected));
    assert_eq!(play.parent, Some(parent));
    assert_ne!(play.origin.invocation, origin.invocation);
    assert!(g.activity().events.iter().any(|e| e.origin == play.origin
        && e.parent == Some(play.id)
        && matches!(e.fact, Occurrence::Credits(t) if t.delta == 9)));
}

#[test]
fn an_interrupted_extra_cost_shares_the_play_invocation_and_preserves_its_discount() {
    let mut g = table();
    let discount = install(&mut g, "ghosttongue");
    let target = install(&mut g, "telework_contract");
    g.runner.hand[0].id = id("isolation").unwrap();
    let source = crate::Source::from(&g.runner.hand[0]);
    let credits = g.runner.credits;
    g.begin_recording();
    g.apply(Action::Play {
        uid: source.uid,
        cost: 1,
    })
    .unwrap();
    assert_eq!(g.runner.credits, credits - 1);
    let debit = only(
        &g,
        |e| matches!(e.fact, Occurrence::Credits(t) if t.is_payment()),
    );
    let invocation = debit.origin.invocation;
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, Occurrence::Played { .. }))
    );
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Select(target)).unwrap();
    let cost = only(
        &g,
        |e| matches!(e.fact, Occurrence::Trash { card, .. } if card.uid == target),
    );
    assert_eq!(cost.origin.cause, Cause::PrintOnly(source));
    assert_eq!(cost.origin.invocation, invocation);
    let play = only(
        &g,
        |e| matches!(e.fact, Occurrence::Played { card, click_cost: 1, .. } if card == source),
    );
    assert_eq!(play.origin.cause, Cause::Play(source));
    assert_eq!(play.origin.invocation, invocation);
    assert_eq!(g.runner.credits, credits - 1 + 7);
    assert!(g.activity().modifiers.iter().any(|m| matches!(m,
        crate::ModifierChange::Price { receipt, source: Some(from), base: 2, paid: 1, amount: -1 }
            if *receipt == play.id && from.uid == discount
    )));
}

#[test]
fn the_tag_cost_of_a_variable_operation_does_not_start_a_second_invocation() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g.runner.tags = 1;
    g.corp.hand[0].id = id("ip_enforcement").unwrap();
    let source = crate::Source::from(&g.corp.hand[0]);
    g.begin_recording();
    let play = g
        .actions()
        .into_iter()
        .find(|a| {
            matches!(
                a, Action::Play { uid, .. } if *uid == source.uid
            )
        })
        .unwrap();
    g.apply(play).unwrap();
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::CorpChoice(Amount(1))).unwrap();
    let tag = only(&g, |e| matches!(e.fact, Occurrence::Tags { delta: -1, .. }));
    let played = only(
        &g,
        |e| matches!(e.fact, Occurrence::Played { card, .. } if card == source),
    );
    assert_eq!(tag.origin.cause, Cause::PrintOnly(source));
    assert_eq!(played.origin.cause, Cause::Play(source));
    assert_eq!(tag.origin.invocation, played.origin.invocation);
    assert!(tag.id < played.id);
    assert_ne!(tag.parent, Some(played.id));
}

#[test]
fn a_copied_firing_belongs_to_the_selected_ice_and_the_authorizing_row() {
    let mut g = table();
    let target = install(&mut g, "enigma");
    let source = install(&mut g, "wormhole");
    g.begin_recording();
    run_until(
        &mut g,
        run::Window::CopyIce(trace7_cards::ice::CopyScope::Other),
    );
    let first = only(&g, |e| {
        matches!(e.origin.cause, Cause::Subroutine(card) if card.uid == source)
            && matches!(e.fact, Occurrence::Fired { copied: false, .. })
    });
    let (parent, invocation) = (first.id, first.origin.invocation);
    g.apply(Action::Select(target)).unwrap();
    let mut g = restore(&g);
    assert!(g.pending_receipts().any(|r| r == Receipt::Event(parent)));
    g.begin_recording();
    g.apply(Action::Encounter(run::Choice::Sub(0))).unwrap();
    let copied = only(&g, |e| {
        matches!(e.origin.cause, Cause::Subroutine(card) if card.uid == target)
            && matches!(e.fact, Occurrence::Fired { copied: true, .. })
    });
    assert_eq!(copied.parent, Some(parent));
    assert_ne!(copied.origin.invocation, invocation);
}

#[test]
fn declining_tag_avoidance_after_restore_keeps_each_firings_own_cause() {
    let mut g = table();
    let ice = install(&mut g, "starlit_knight");
    let decoy = install(&mut g, "decoy");
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    let mut previous = None;
    for index in 0..2 {
        for _ in 0..16 {
            if g.prompt.is_some() {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.prompt.as_ref().map(|p| p.source), Some(decoy));
        let fired = only(
            &g,
            |e| matches!(e.fact, Occurrence::Fired { index: row, .. } if row == index),
        );
        let (parent, origin) = (fired.id, fired.origin);
        assert!(matches!(origin.cause, Cause::Subroutine(card) if card.uid == ice));
        assert_ne!(previous, Some(origin.invocation));
        previous = Some(origin.invocation);

        g = restore(&g);
        assert!(g.pending_receipts().any(|r| r == Receipt::Event(parent)));
        g.begin_recording();
        g.apply(Action::Answer(false)).unwrap();
        let tag = only(&g, |e| matches!(e.fact, Occurrence::Tags { delta: 1, .. }));
        assert_eq!(tag.origin, origin);
        assert_eq!(tag.parent, Some(parent));
    }
    assert_eq!(g.runner.tags, 2);
}

#[test]
fn a_split_pump_keeps_its_payment_across_the_second_accounts_reaction_window() {
    let mut g = table();
    install(&mut g, "fairchild_3_0");
    let program = install(&mut g, "peacock");
    let bank = install(&mut g, "touchstone");
    g.piece_mut(bank).unwrap().credits = 1;
    let reward = install(&mut g, "the_twinning");
    install(&mut g, "the_back");
    run_until(&mut g, run::Window::EncounterIce);
    g.runner.credits = 0;
    g.run.as_mut().unwrap().credits = 1;
    g.begin_recording();
    g.apply(Action::Encounter(run::Choice::Pump {
        uid: program,
        cost: 2,
        amount: 3,
    }))
    .unwrap();
    let debit = only(
        &g,
        |e| matches!(e.fact, Occurrence::Credits(t) if t.pool == crate::Pool::Run && t.delta == -1),
    );
    let (parent, origin) = (debit.id, debit.origin);
    let mut g = restore(&g);
    assert!(g.pending_receipts().any(|r| r == Receipt::Event(parent)));
    g.begin_recording();
    g.apply(Action::Runner(runner::Choice::Order(reward)))
        .unwrap();
    let boost = only(
        &g,
        |e| matches!(e.fact, Occurrence::Boost { source, from, to, .. } if source.uid == program && to - from == 3),
    );
    assert_eq!(boost.parent, Some(parent));
    assert_eq!(boost.origin, origin);
    assert_eq!(g.piece(bank).unwrap().credits, 0);
    assert_eq!(g.run.as_ref().unwrap().credits, 0);
}

#[test]
fn the_public_identity_face_does_not_change_the_activation_of_a_click_payment() {
    let mut g = table();
    g.corp.identity.id = id("nebula_talent_management_making_stars").unwrap();
    g.corp.identity.face = 1;
    g.corp.clicks = 2;
    let uid = g.corp.identity.uid;
    g.begin_recording();
    g.start_card(uid);
    g.queue.click_target(uid);
    g.spend(Corp, 1).unwrap();
    let payment = corp_click(&g);
    assert_eq!(payment.origin.face, 1);
    let (parent, invocation) = (payment.id, payment.origin.invocation);
    let mut g = restore(&g);
    g.begin_recording();
    g.corp.identity.face = 0;
    g.gain(Corp, 1).unwrap();
    let income = only(
        &g,
        |e| matches!(e.fact, Occurrence::Credits(t) if t.delta == 1),
    );
    assert_eq!(income.origin.invocation, invocation);
    assert_eq!(income.origin.face, 0);
    assert_eq!(income.parent, Some(parent));
}

#[test]
fn expending_a_copy_keeps_the_click_anchor_and_only_attributes_the_print_after_trash() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    let target = install(&mut g, "valentao");
    install(&mut g, "enigma");
    for copy in &mut g.corp.hand[..2] {
        copy.id = id("tree_line").unwrap();
    }
    let source = crate::Source::from(&g.corp.hand[1]);
    g.begin_recording();
    let expend = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Ability { uid, .. } if *uid == source.uid))
        .unwrap();
    g.apply(expend).unwrap();
    let click = corp_click(&g);
    assert_eq!(click.origin.cause, Cause::Expend(source));
    assert!(click.origin.cause.print_only());
    assert!(g.corp.discard.iter().any(|p| p.uid == source.uid));
    let (parent, origin) = (click.id, click.origin);
    let mut g = restore(&g);
    assert!(g.pending_receipts().any(|r| r == Receipt::Event(parent)));
    g.begin_recording();
    g.apply(Action::Select(target)).unwrap();
    let advancement = only(
        &g,
        |e| matches!(e.fact, Occurrence::Counter { card, delta: 3, .. } if card.uid == target),
    );
    assert_eq!(advancement.parent, Some(parent));
    assert_eq!(advancement.origin, origin);
}
