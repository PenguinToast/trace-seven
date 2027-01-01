//! Every submitted action crosses an authenticated save/load boundary. Check
//! the private continuation too, before the next action sees the position.
use super::*;
use trace7_rules::{pay::Source, runner};

fn answer(t: &mut Table, valid: impl Fn(&Action) -> bool) {
    until(t, |_, menu| menu.iter().any(&valid));
    let next = t
        .game
        .menu(t.game.trusted_game().side)
        .iter()
        .find(|a| valid(a))
        .unwrap()
        .clone();
    play(t, next);
}

fn check_private(t: &Table) {
    let at = scope(&t.game);
    let (raw, _) = at.save_step(&t.game, &(), None).unwrap();
    let frame = at.open_step(&raw, None).unwrap();
    let (next, ()) = at.resume_step::<()>(&frame).unwrap();
    let seat = next.trusted_game().side;
    assert_eq!(next.menu(seat), t.game.menu(seat));
    let before = board::view(&t.game, seat);
    let after = board::view(&next, seat);
    assert_eq!(before["actions"], after["actions"]);
    for key in ["funding", "priorAccess"] {
        assert!(
            board::view(&next, Corp).get(key).is_none(),
            "{key} visible to Corp"
        );
    }
    // The pending operation may retain the agreed price, account identities
    // and assignments. Advice and localizations are regenerated on read.
    let stored = serde_json::to_string(&next.trusted_game().funding).unwrap();
    for field in [
        "summaryMessage",
        "automaticHint",
        "reasonMessage",
        "accounts",
        "available",
        "owed",
    ] {
        assert!(!stored.contains(&format!("\"{field}\"")));
    }
}

#[test]
fn the_second_private_access_retains_the_selected_copy_and_only_the_assigned_run_credit() {
    let deck = |identity: &str, card: &str| Deck {
        identity: id(identity).unwrap(),
        format: "starter".into(),
        copies: vec![id(card).unwrap(); 20],
    };
    let mut g = Game::new(
        "resources",
        [
            deck("the_syndicate_profit_over_principle", "nico_campaign"),
            deck("the_catalyst_convention_breaker", "azimat"),
        ],
    )
    .unwrap();
    g.bad_pub = 1;
    // Earn the second access in play and keep the original pool available
    // for the trash decision. Setup grants expire when the first turn opens.
    let interface = id("r_d_interface").unwrap();
    g.runner.hand[0].id = interface;
    g.runner.credits += interface.card().cost.unwrap();
    let interface_uid = g.runner.hand[0].uid;
    let mut t = Table::new(ManualMatch::opened(g));
    for _ in 0..2 {
        play(&mut t, Action::Keep);
    }
    answer(
        &mut t,
        |a| matches!(a,Action::Install{server:Some(s),..} if s=="new"),
    );
    for _ in 0..2 {
        answer(&mut t, |a| *a == Action::Credit);
    }
    answer(&mut t, |a| *a == Action::EndTurn);
    answer(
        &mut t,
        |a| matches!(a, Action::Install { uid, server: None, .. } if *uid != interface_uid),
    );
    answer(
        &mut t,
        |a| matches!(a, Action::Install { uid, server: None, .. } if *uid == interface_uid),
    );
    let pool = t.game.trusted_game().runner.credits;
    t.game.set_manual_funding([false, true]);
    answer(&mut t, |a| *a == Action::Run("rd".into()));
    until(&mut t, |_, m| {
        m.contains(&Action::Encounter(RunChoice::Leave))
    });
    let declined = t
        .game
        .trusted_game()
        .run
        .as_ref()
        .unwrap()
        .breach
        .access
        .unwrap();
    play(&mut t, Action::Encounter(RunChoice::Leave));
    check_private(&t);
    let g = t.game.trusted_game();
    let run = g.run.as_ref().unwrap();
    let trashed = run.breach.access.unwrap();
    assert_ne!(declined, trashed);
    let v = board::view(&t.game, Runner);
    assert_eq!(
        v["priorAccess"]["summaryMessage"]["key"], "Left in R&D",
        "{}",
        v["priorAccess"]
    );
    assert_eq!(v["accessing"]["index"], 2);
    assert_eq!(v["accessing"]["total"], 2);
    assert!(
        t.game
            .menu(Runner)
            .contains(&Action::Encounter(RunChoice::Trash(2)))
    );
    play(&mut t, Action::Encounter(RunChoice::Trash(2)));
    check_private(&t);
    let g = t.game.trusted_game();
    let pending = g.funding.as_ref().unwrap();
    assert_eq!(pending.kind(), trace7_rules::pay::FundingKind::Trash);
    assert_eq!(pending.owed(), 2);
    assert!(pending.assigned.iter().all(|&n| n == 0));
    assert_eq!(g.run.as_ref().unwrap().breach.access, Some(trashed));
    // Funding hides the access summary, but must retain the outer
    // continuation and the first card's outcome in the authoritative run.
    let prior = g
        .run
        .as_ref()
        .unwrap()
        .breach
        .prior_access
        .as_ref()
        .unwrap();
    assert_eq!(prior.id.name(), "nico_campaign");
    assert_eq!(prior.index, 1);
    assert!(matches!(
        prior.result,
        trace7_rules::run::AccessResult::Left(_)
    ));
    play(&mut t, Action::Funding(1));
    check_private(&t);
    let g = t.game.trusted_game();
    let pending = g.funding.as_ref().unwrap();
    assert_eq!(pending.sources[0].source, Source::Run);
    assert_eq!(pending.assigned.iter().sum::<i16>(), 1);
    assert_eq!(pending.assigned[0], 1);
    assert_eq!(pending.owed(), 1);
    assert_eq!(
        board::view(&t.game, Runner)["funding"]["sources"][0]["assigned"],
        1
    );
    assert_eq!(g.run.as_ref().unwrap().credits, 1);
    assert_eq!(g.rig[0].credits, 2);
    play(&mut t, Action::Funding(1));
    until(&mut t, |g, _| g.run.is_none());
    let g = t.game.trusted_game();
    assert!(g.funding.is_none());
    assert_eq!(g.rig[0].credits, 1);
    assert_eq!(g.runner.credits, pool);
    assert_eq!(g.corp.deck[0].uid, declined);
    assert!(!g.corp.deck.iter().any(|p| p.uid == trashed));
    assert_eq!(
        g.corp
            .discard
            .iter()
            .map(|p| (p.uid, p.id.name()))
            .collect::<Vec<_>>(),
        [(trashed, "nico_campaign")]
    );
}

#[test]
fn console_replacement_with_a_suspended_memory_check_neither_reinstalls_nor_repays() {
    let mut t = placed(
        &["virtuoso", "cleaver", "unity", "carmen", "leech", "buzzsaw"],
        |g| {
            g.runner.hand[0].id = id("madani").unwrap();
        },
    );
    ready(&mut t, Runner);
    let g = t.game.trusted_game();
    assert_eq!(runner::memory(g), 5);
    let incoming = g
        .runner
        .hand
        .iter()
        .find(|p| p.id.name() == "madani")
        .unwrap()
        .uid;
    play(&mut t, Action::Credit);
    let before = t.game.trusted_game().runner.credits;
    answer(
        &mut t,
        |a| matches!(a,Action::Install{uid,..} if *uid==incoming),
    );
    let g = t.game.trusted_game();
    assert!(
        matches!(g.runner_pending, Some(Pending::OverMemory { .. })),
        "{:?}",
        t.game.menu(Runner)
    );
    let unity = g.rig.iter().find(|p| p.id.name() == "unity").unwrap().uid;
    let action = Action::Runner(runner::Choice::Trash(unity));
    assert!(
        t.game.menu(Runner).contains(&action),
        "{:?}",
        t.game.menu(Runner)
    );
    play(&mut t, action);
    let g = t.game.trusted_game();
    assert_eq!(g.runner.credits, before - 2);
    assert_eq!(runner::memory(g), 4);
    let mut discard = g
        .runner
        .discard
        .iter()
        .map(|p| p.id.name())
        .collect::<Vec<_>>();
    discard.sort_unstable();
    assert_eq!(discard, ["unity", "virtuoso"]);
    assert_eq!(
        g.rig
            .iter()
            .filter(|p| p.id.name() == "madani")
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        [incoming]
    );
}

#[test]
fn the_payout_after_a_cold_swap_and_a_second_install_still_owns_the_original_public_source() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"a_teia_ip_recovery","credits":20,"hand":["tatu_bola","tatu_bola","tatu_bola"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":20,"deck":["sure_gamble"]},
        "servers":[{"id":"remote1","ice":[{"id":"tatu_bola","rezzed":true}]}],"rig":["cleaver"]
    }));
    let g = t.game.trusted_game();
    let public = g.handle(&g.server("remote1").unwrap().ice[0]);
    let copy = g.server("remote1").unwrap().ice[0].uid;
    t.step(Action::Run("remote1".into()));
    t.choose(|a| matches!(a, Action::Encounter(RunChoice::FullBreak { .. })));
    let mut pending = vec![];
    for _ in 0..32 {
        let g = t.game.trusted_game();
        let menu = t.game.menu(g.side);
        if g.run.is_none() {
            break;
        }
        if let Some(prompt) = g.prompt {
            let source = g.piece(prompt.source).unwrap().id.name();
            if pending.last() != Some(&source) {
                pending.push(source);
            }
            let cold = crate::native::matches::selective::restore(&t.game);
            assert_eq!(cold.menu(Corp), menu);
            assert_eq!(cold.trusted_game().prompt.unwrap().source, prompt.source);
            let action = menu
                .iter()
                .find(|a| {
                    matches!(
                        a,
                        Action::Answer(true) | Action::Install { .. } | Action::Select(_)
                    )
                })
                .unwrap_or(&menu[0]);
            t.apply(action.clone());
        } else {
            let next = menu
                .iter()
                .find(|a| **a == Action::Continue)
                .unwrap_or_else(|| panic!("unresolved {menu:?}"));
            t.apply(next.clone());
        }
    }
    assert_eq!(pending, ["tatu_bola", "a_teia_ip_recovery"]);
    let g = t.game.trusted_game();
    assert!(g.run.is_none());
    assert!(g.corp.hand.iter().all(|p| g.handle(p) != public));
    assert!(g.corp.hand.iter().any(|p| p.uid == copy));
    for viewer in ["runner", "public"] {
        let mut payouts = 0;
        let in_hand = g.handle(g.corp.hand.iter().find(|p| p.uid == copy).unwrap());
        for frame in &t.frames {
            let v = frame.view(viewer);
            for r in v["resources"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|r| r["sourceId"] == "tatu_bola" && r["amount"] == 4)
            {
                payouts += 1;
                assert_eq!(r["sourceUid"], public);
                assert!(!r.to_string().contains(&in_hand));
                let event = super::super::ledger::owner(&v, r);
                assert_eq!(event["action"]["uid"], public);
                assert_eq!(event["action"], r["action"]);
            }
        }
        assert_eq!(payouts, 1, "expected a single public payout for {viewer}");
    }
}
