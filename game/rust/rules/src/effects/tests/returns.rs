use super::*;

#[test]
fn a_locked_heap_stays_untouched_while_the_grip_is_shuffled_and_redrawn() {
    for (name, removed) in [("levy_ar_lab_access", 0), ("ashen_epilogue", 5)] {
        let mut g = table();
        install(&mut g, "blacklist");
        let mut old = g.runner.deck.pop().unwrap();
        old.faceup = true;
        let prior = Source::from(&old);
        g.runner.discard.push(old);
        let play = printed(&mut g, name);
        let source = g.runner.hand[0].uid;
        let created = g.create_event(id("easy_mark").unwrap()).unwrap();

        let mut stack: Vec<_> = g.runner.hand[1..]
            .iter()
            .rev()
            .filter(|p| !p.created)
            .chain(&g.runner.deck)
            .map(|p| p.uid)
            .collect();
        g.chance.clone().unwrap().shuffle(&mut stack);
        g.begin_recording();
        g.apply(play).unwrap();

        assert_eq!(g.runner.discard.len(), 1);
        assert_eq!(Source::from(&g.runner.discard[0]), prior);
        assert!(g.runner.discard[0].faceup);
        assert_eq!(g.runner.hand.len(), 5);
        assert!(
            g.runner
                .hand
                .iter()
                .chain(&g.runner.deck)
                .map(|p| p.uid)
                .eq(stack.into_iter().skip(removed))
        );
        assert!(
            g.runner
                .removed
                .iter()
                .any(|p| p.uid == created && p.faceup)
        );
        let events = &g.activity().events;
        let cleanup = events
            .iter()
            .position(|e| {
                matches!(
                    e.fact,
                    Occurrence::Removed { card, from: Location::Hand, public: true, .. }
                        if card.uid == created
                )
            })
            .unwrap();
        let shuffle = events
            .iter()
            .position(|e| matches!(e.fact, Occurrence::Shuffled { side: Runner, .. }))
            .unwrap();
        assert!(cleanup < shuffle);
        for index in [cleanup, shuffle] {
            assert_eq!(events[index].origin.cause.source().unwrap().uid, source);
        }
    }
}

#[test]
fn a_created_copy_still_pays_the_random_grip_cost_without_rotating_the_stack() {
    let mut g = table();
    g.runner.hand.clear();
    let created = g.create_event(id("easy_mark").unwrap()).unwrap();
    let before: Vec<_> = g.runner.deck.iter().map(Source::from).collect();
    g.begin_recording();
    g.pay_grip_cost(1, vec![Source::from(&g.corp.identity)])
        .unwrap();
    assert!(g.runner.hand.is_empty());
    assert!(g.runner.deck.iter().map(Source::from).eq(before));
    assert!(
        g.runner
            .removed
            .iter()
            .any(|p| p.uid == created && p.faceup)
    );
    assert!(
        g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, Occurrence::GripCost { count: 1, .. }))
    );
}

#[test]
fn an_interrupted_grip_shuffle_removes_created_copies_and_recycles_real_ones() {
    let mut g = table();
    g.side = Corp;
    g.active = Corp;
    g.corp.credits = 12;
    g.corp.clicks = 3;
    let ice = install(&mut g, "ice_wall");
    let op = printed(&mut g, "touch_ups");
    let source = g.corp.hand[0].uid;
    let original = g.runner.hand[0].uid;
    let created = g.create_event(id("easy_mark").unwrap()).unwrap();
    g.begin_recording();
    g.apply(op).unwrap();
    if g.actions().contains(&Action::Select(ice)) {
        g.apply(Action::Select(ice)).unwrap();
    }
    g.apply(Action::CorpChoice(crate::corp_extra::orders::Choice::Type(
        Kind::Event,
    )))
    .unwrap();
    g.apply(Action::Select(created)).unwrap();
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Select(original)).unwrap();
    assert!(g.runner.deck.iter().any(|p| p.uid == original));
    assert!(!g.runner.deck.iter().any(|p| p.uid == created));
    assert!(
        g.runner
            .removed
            .iter()
            .any(|p| p.uid == created && p.faceup)
    );
    assert!(g.activity().events.iter().any(|e| matches!(
        e.fact, Occurrence::Removed { card, from: Location::Hand, .. }
            if card.uid == created && e.origin.cause.source().is_some_and(|p| p.uid == source)
    )));
}
