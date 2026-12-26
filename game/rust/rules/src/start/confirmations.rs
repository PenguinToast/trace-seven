//! Early priority consent is private and bound to one instruction, even
//! when another instruction from the same physical card also offers Yes.
use super::*;
use crate::{
    Action::{Answer, Continue},
    Side::Runner,
    corp::temporary::{DelayedDerez, DerezTarget},
    id,
    test_support::{install, restore, table},
    view::view,
};

fn yes(print: &str) -> (Game, Uid) {
    let mut g = table();
    let uid = install(&mut g, print);
    g.piece_mut(uid).unwrap().advancement = 2;
    g.manual_windows = [false, true];
    g.begin_turn(Corp).unwrap();
    g.apply(Answer(true)).unwrap();
    assert_eq!(g.window(), Some("start-window"));
    assert_eq!(g.queued_start(), Some((uid, &Answer(true))));
    (g, uid)
}

// turnWindowChoices:124
#[test]
fn a_stale_question_on_the_same_copy_never_reuses_the_yes_answer() {
    let (mut g, uid) = yes("clearinghouse");
    g.start_answer.as_mut().unwrap().question.key = TurnQuestion::Draw(1);
    g.apply(Continue).unwrap();
    let mut g = restore(&g);
    let mine = &view(&g, Corp, &g.actions())["earlyChoice"];
    assert_eq!(mine["state"], "interrupted");
    assert_eq!(mine["changed"], true);
    assert!(view(&g, Runner, &[])["earlyChoice"].is_null());
    g.apply(Answer(false)).unwrap();
    assert!(g.installed().any(|p| p.uid == uid));
}

// turnWindowChoices:144
#[test]
fn a_start_draw_survives_repeated_restore_but_a_changed_key_reopens_it() {
    let (g, source) = yes("csr_campaign");
    let mut promoted = restore(&g);
    let answer = &promoted.start_answer.as_ref().unwrap().question;
    assert_eq!(answer.event, Event::TurnStarted);
    assert_eq!(answer.key, TurnQuestion::Draw(1));
    let mut valid = restore(&promoted);
    valid.apply(Continue).unwrap();
    assert_eq!(valid.corp.hand.len(), g.corp.hand.len() + 2);
    promoted.start_answer.as_mut().unwrap().question.key = TurnQuestion::Draw(2);
    let mut stale = restore(&promoted);
    stale.apply(Continue).unwrap();
    assert_eq!(stale.prompt.unwrap().source, source);
    assert_eq!(stale.corp.hand.len(), g.corp.hand.len());
}

#[test]
fn a_conditional_draw_uses_the_same_question_and_terms_before_and_after_priority() {
    let mut g = table();
    g.phase = Phase::End;
    g.runner.identity.id = id("lat_ethical_freelancer").unwrap();
    g.manual_windows = [true, false];
    let before = g.runner.hand.len();
    let mut after = g.clone();
    after.apply(Continue).unwrap();
    after.apply(Continue).unwrap();
    let mut after = restore(&after);
    for (position, early) in [(&g, true), (&after, false)] {
        let actions = position.actions();
        let rendered = view(position, Runner, &actions);
        assert_eq!(rendered["promptMessage"]["key"], "Draw a card?");
        let observed = position.observe(Runner, &actions).unwrap();
        for yes in [true, false] {
            let i = actions.iter().position(|a| *a == Answer(yes)).unwrap();
            let offer = &observed.offers[i];
            assert_eq!(offer.early_answer, early);
            assert_eq!(offer.question, Some(TurnQuestion::EqualHandsDraw(1)));
            assert_eq!(
                offer.interaction,
                Some(crate::observation::Interaction::OptionalDraw(1))
            );
            assert_eq!(offer.pick_purpose, None);
            assert!(rendered["actions"][i]["pickPurpose"].is_null());
        }
    }
    g.apply(Answer(true)).unwrap();
    assert_eq!(g.runner.hand.len(), before);
    let mut queued = restore(&g);
    queued.apply(Continue).unwrap();
    after.apply(Answer(true)).unwrap();
    assert_eq!(queued.runner.hand.len(), before + 1);
    assert_eq!(after.runner.hand.len(), queued.runner.hand.len());
    assert_eq!(queued.active, Corp);
}

// turnWindowChoices:170
#[test]
fn a_conditional_credit_offer_can_be_declined_before_the_credit_pools_match() {
    let mut g = table();
    g.phase = Phase::End;
    install(&mut g, "supercorridor");
    g.manual_windows = [true, false];
    g.runner.credits = g.corp.credits + 1;
    let actions = g.actions();
    let preview = view(&g, Runner, &actions);
    assert_eq!(
        preview["promptMessage"]["key"],
        "Gain 2 credits if your credit pools match?"
    );
    assert!(actions.contains(&Answer(false)));
    assert!(!actions.contains(&Answer(true)));
    g.runner.credits = g.corp.credits;
    assert!(g.actions().contains(&Answer(true)));
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    let mut g = restore(&g);
    assert_eq!(
        view(&g, Runner, &g.actions())["promptMessage"]["key"],
        "Gain 2 credits?"
    );
    let credits = g.runner.credits;
    g.apply(Answer(true)).unwrap();
    assert_eq!(g.runner.credits, credits + 2);
}

#[test]
fn early_upkeep_only_reserves_payment_after_both_passes() {
    let mut g = table();
    g.phase = Phase::End;
    g.manual_windows = [true, false];
    g.manual_funding[Runner as usize] = true;
    g.runner.credits = 1;
    let upkeep = install(&mut g, "fencer_fueno");
    g.piece_mut(upkeep).unwrap().credits = 3;
    let bank = install(&mut g, "net_mercur");
    g.piece_mut(bank).unwrap().credits = 1;
    let balances = |g: &Game| (g.runner.credits, g.piece(bank).unwrap().credits);

    let mut ordinary = g.clone();
    ordinary.apply(Continue).unwrap();
    ordinary.apply(Continue).unwrap();
    assert_eq!(ordinary.prompt.unwrap().source, upkeep);
    ordinary.apply(Answer(true)).unwrap();
    assert_eq!(ordinary.actions(), [Action::Funding(1), Action::Funding(0)]);

    for keep in [false, true] {
        let mut early = g.clone();
        early.apply(Answer(keep)).unwrap();
        assert_eq!(early.side, Corp);
        assert!(early.funding.is_none());
        assert_eq!(balances(&early), (1, 1));
        assert!(view(&early, Corp, &early.actions())["earlyChoice"].is_null());
        let mut early = restore(&early);
        early.apply(Continue).unwrap();
        assert!(early.answer_committed());
        assert_eq!(balances(&early), (1, 1));
        if !keep {
            assert!(early.funding.is_none());
            assert!(early.runner.discard.iter().any(|p| p.uid == upkeep));
            continue;
        }
        assert_eq!(early.actions(), ordinary.actions());
        assert_eq!(
            serde_json::to_vec(&early.payment_v1()).unwrap(),
            serde_json::to_vec(&ordinary.payment_v1()).unwrap()
        );
        assert!(view(&early, Corp, &[])["funding"].is_null());
        for spend in [0, 1] {
            let mut paid = restore(&early);
            paid.apply(Action::Funding(spend)).unwrap();
            assert_eq!(balances(&paid), (spend, 1 - spend));
            assert!(paid.rig.iter().any(|p| p.uid == upkeep));
            assert!(paid.funding.is_none());
            assert_eq!(paid.active, Corp);
        }
    }
}

#[test]
fn an_earlier_turn_end_draw_can_enable_the_equal_hand_offer() {
    let mut g = table();
    g.phase = Phase::End;
    g.runner.identity.id = id("lat_ethical_freelancer").unwrap();
    g.runner.hand.truncate(2);
    g.corp.hand.truncate(3);
    let first = install(&mut g, "safety_first");
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    g.apply(Action::Runner(crate::runner::Choice::Order(first)))
        .unwrap();
    assert_eq!(g.runner.hand.len(), g.corp.hand.len());
    let mut g = restore(&g);
    assert_eq!(g.prompt.unwrap().source, g.runner.identity.uid);
    g.apply(Answer(true)).unwrap();
    assert_eq!(g.runner.hand.len(), 4);
}

// turnWindowChoices:94
#[test]
fn declining_an_inactive_draw_leaves_no_consent_on_a_delayed_derez() {
    let mut g = table();
    g.runner.identity.id = id("lat_ethical_freelancer").unwrap();
    install(&mut g, "no_free_lunch");
    g.runner.tags = 1;
    g.runner.hand.truncate(3);
    for _ in 0..3 {
        install(&mut g, "palisade");
    }
    let mut lab = g.corp.deck.pop().unwrap();
    lab.id = id("lightning_laboratory").unwrap();
    lab.faceup = true;
    let source = crate::Source::from(&lab);
    g.corp.scored.push(lab);
    g.deferred_derezzes.push(DelayedDerez {
        source,
        target: DerezTarget::Ice {
            site: "hq".into(),
            count: 2,
        },
        scope: None,
    });
    g.manual_windows = [false; 2];
    g.phase = Phase::End;
    let options = g.actions();
    assert_eq!(
        view(&g, Runner, &options)["promptMessage"]["key"],
        "Draw a card?"
    );
    assert_eq!(
        options
            .iter()
            .filter(|a| g.early_answer(a))
            .collect::<Vec<_>>(),
        [&Answer(false)]
    );
    g.apply(Answer(false)).unwrap();
    assert!(g.queued_start().is_some());
    g.apply(Continue).unwrap();
    assert_eq!(
        view(&g, Corp, &g.actions())["focus"]["uid"],
        g.uid(source.uid)
    );
    assert!(view(&g, Runner, &[])["earlyChoice"].is_null());
}

// turnWindowChoices:294
#[test]
fn an_unmarked_callback_is_never_probed_for_a_turn_preview() {
    let hidden = trace7_cards::behavior::when(Event::TurnStarted, |_| {
        panic!("private callback cannot be invoked for a preview")
    });
    let delegated = trace7_cards::behavior::when(Event::TurnStarted, |ctx| {
        let delegate = crate::definition(id("clearinghouse").unwrap())
            .unwrap()
            .callback(Event::TurnStarted)
            .unwrap();
        if ctx.advancement == 0 {
            panic!("cannot probe even a wrapper around a public trigger");
        }
        delegate(ctx)
    });
    for trigger in [hidden, delegated] {
        assert!(trigger.preview_key().is_none());
    }
}
