use super::*;

#[test]
fn a_heap_install_turns_over_the_same_copy_and_trashing_restores_the_front() {
    let mut game = table();
    let mut p = game.runner.deck.pop().unwrap();
    p.id = id("reboot_hype").unwrap();
    p.faceup = true;
    let uid = p.uid;
    game.runner.discard.push(p);
    game.begin_recording();
    install_heap_program(&mut game, uid).unwrap();
    game.settle().unwrap();
    assert!(game.activity().events.iter().any(|entry| matches!(
        entry.fact,
        crate::Occurrence::Flipped(card) if card.uid == uid && card.print.name() == "reboot_hope"
    )));
    let mut game = restore(&game);
    assert_eq!(game.piece(uid).unwrap().id, id("reboot_hope").unwrap());
    let wallet = game.runner.credits;
    game.trigger(uid, crate::Event::Stolen).unwrap();
    game.settle().unwrap();
    assert_eq!(game.runner.credits, wallet);
    let discarded = game.runner.discard.last().unwrap();
    assert_eq!(discarded.uid, uid);
    assert_eq!(discarded.id, id("reboot_hype").unwrap());
}

#[test]
fn an_ice_rez_switches_the_tax_to_a_discount_only_on_its_host() {
    let mut game = table();
    let host = install(&mut game, "ice_wall");
    let source = install(&mut game, "reboot_molotov");
    let breaker = install(&mut game, "corroder");
    assert!(bonuses(&game).any(|m| m == Modifier::IceRezTax(2)));
    ice_rezzed(&mut game, host, true).unwrap();
    game.settle().unwrap();
    let mut game = restore(&game);
    let card = game.piece(source).unwrap();
    assert_eq!(card.id, id("reboot_blaze").unwrap());
    assert_eq!(card.host, Some(host));
    assert_eq!(card.credits, 1);
    assert!(!bonuses(&game).any(|m| m == Modifier::IceRezTax(2)));
    assert_eq!(crate::pay::ability(&game, breaker), game.runner.credits);
    game.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..16 {
        if game
            .run
            .as_ref()
            .is_some_and(|r| r.phase == crate::run::Window::EncounterIce)
        {
            break;
        }
        game.apply(Action::Continue).unwrap();
    }
    assert_eq!(crate::pay::ability(&game, breaker), game.runner.credits + 1);
    assert_eq!(crate::pay::ability(&game, source), game.runner.credits);
    game.trash(host).unwrap();
    assert!(
        game.runner
            .discard
            .iter()
            .any(|p| p.uid == source && p.id == id("reboot_molotov").unwrap())
    );
}

#[test]
fn successful_event_installs_its_reverse_and_pays_only_for_icebreakers() {
    let mut game = table();
    game.corp.hand.clear();
    game.begin_recording();
    let uid = play(&mut game, "reboot_futureproofing");
    let after_play = game.runner.credits;
    assert!(
        !game
            .actions()
            .contains(&Action::Runner(Choice::Run("archives".into())))
    );
    game.apply(Action::Runner(Choice::Run("hq".into())))
        .unwrap();
    for _ in 0..32 {
        if game.run.is_none() {
            break;
        }
        game.apply(Action::Continue).unwrap();
    }
    let history = game.activity();
    let flipped = history
        .events
        .iter()
        .find(|entry| matches!(entry.fact, crate::Occurrence::Flipped(card) if card.uid == uid))
        .unwrap();
    let installed = history.events.iter().find(|entry| {
        matches!(entry.fact, crate::Occurrence::Installed { card, .. } if card.uid == uid)
    }).unwrap();
    assert_eq!(installed.parent, Some(flipped.id));
    assert_eq!(
        installed.origin.cause,
        crate::Cause::Rule(crate::Rule::Install)
    );
    let mut game = restore(&game);
    assert_eq!(game.this_turn.successful.servers(), ["hq"]);
    assert!(game.runner.resolving.is_empty());
    assert!(game.runner.discard.is_empty());
    assert!(game.rig.iter().any(|card| card.uid == uid));
    assert_eq!(game.piece(uid).unwrap().id, id("reboot_epiph4ny").unwrap());
    assert_eq!(game.runner.credits, after_play);
    assert_eq!(
        crate::pay::install(&game, id("corroder").unwrap()),
        after_play + 7
    );
    assert_eq!(crate::pay::install(&game, id("djinn").unwrap()), after_play);
    let mut spending = restore(&game);
    spending.runner.credits = 0;
    if spending.phase == crate::Phase::Response {
        advance(&mut spending);
    }
    assert_eq!(crate::pay::event(&spending, id("sure_gamble").unwrap()), 0);
    spending.runner.hand[0].id = id("corroder").unwrap();
    let breaker = &spending.runner.hand[0];
    assert!(!replacement_options(&spending, breaker, &[]).any(|p| p.uid == uid));
    let install = spending
        .actions()
        .into_iter()
        .find(|action| matches!(action, Action::Install { uid, .. } if *uid == breaker.uid))
        .unwrap();
    spending.apply(install).unwrap();
    assert_eq!(spending.piece(uid).unwrap().credits, 5);
    spending
        .trash_installed(Some(crate::Side::Runner), uid)
        .unwrap();
    let discarded = spending
        .runner
        .discard
        .iter()
        .find(|p| p.uid == uid)
        .unwrap();
    assert_eq!(discarded.id, id("reboot_futureproofing").unwrap());
    game.return_to_hand(uid).unwrap();
    assert_eq!(
        game.piece(uid).unwrap().id,
        id("reboot_futureproofing").unwrap()
    );
}

#[test]
fn a_current_turns_over_on_the_third_central_and_restores_the_front_after_a_steal() {
    let mut g = table();
    let uid = play(&mut g, "reboot_on_the_trail");
    let initial = g.runner.credits;
    g.piece_mut(uid).unwrap().credits = 2;
    g.corp.hand.clear();
    advance(&mut g);
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..32 {
        if g.run.is_none() {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    let flips = g
        .activity()
        .events
        .iter()
        .filter_map(|entry| match entry.fact {
            crate::Occurrence::Flipped(card) if card.uid == uid => {
                Some((entry.origin.cause, card.print))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(
        matches!(flips.as_slice(), [(crate::Cause::Card(source), print)]
        if source.uid == uid && source.print.name() == "reboot_on_the_trail"
           && print.name() == "reboot_moment_of_truth"),
        "{flips:?}"
    );
    let mut g = restore(&g);
    assert_eq!(
        g.current(Runner).unwrap().id,
        id("reboot_moment_of_truth").unwrap(),
        "balance {} pool {} successes {:?}",
        g.current(Runner).unwrap().credits,
        g.runner.credits,
        g.this_turn.successful.servers()
    );
    assert_eq!(g.runner.credits, initial + 3);
    notify(&mut g, crate::Event::Stolen).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.credits, initial + 10);
    assert!(g.current(Runner).is_none());
    assert_eq!(
        g.runner.discard.last().unwrap().id,
        id("reboot_on_the_trail").unwrap()
    );
}

#[test]
fn a_terminal_event_waits_for_all_four_runs_even_after_an_interrupted_run() {
    let mut g = table();
    g.corp.hand.clear();
    let source = play(&mut g, "reboot_by_popular_demand");
    for i in 0..4 {
        g = restore(&g);
        assert!(g.runner.resolving.iter().any(|p| p.uid == source));
        let pending = g.observe(Runner, &g.actions()).unwrap();
        assert_eq!(pending.pending_run, Some(trace7_cards::Run::ANY));
        assert!(g.observe(crate::Side::Corp, &g.actions()).is_err());
        g.apply(Action::Runner(Choice::Run("hq".into()))).unwrap();
        assert!(g.run.is_some());
        assert!(g.runner_pending.is_none());
        let live = g.observe(g.side, &g.actions()).unwrap();
        assert_eq!(live.run.unwrap().instruction, pending.pending_run);
        if i == 1 {
            crate::run::finish(&mut g).unwrap();
            g.settle().unwrap();
        }
        for _ in 0..32 {
            if g.run.is_none() {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert!(g.run.is_none());
    }
    assert_eq!(g.runner.discard.last().unwrap().uid, source);
    assert_eq!(g.runner.clicks, 0);
    assert_eq!(g.this_turn.successful.len(), 3);
}
