use super::*;
use trace7_live::manual::RunnerChoice;

fn mine(assigned: &str) -> ManualMatch {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"fixed","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","hand":["palisade"],
                "deck":["hedge_fund"],"credits":1},
        "runner":{"identity":"the_catalyst_convention_breaker","hand":["diwan"],"credits":5},
        "servers":[{"id":"rd","ice":[{"id":"minelayer","rezzed":true}]}]
    }))
    .unwrap();
    let install = |a: &Action| matches!(a, Action::Install { server: None, .. });
    game = reach(game, install);
    let i = game.menu(Runner).iter().position(install).unwrap();
    game.apply(Runner, game.revision(), i).unwrap();
    let assignment = Action::Runner(RunnerChoice::Assign(Some(assigned.into())));
    game = reach(game, |a| *a == assignment);
    let i = game
        .menu(Runner)
        .iter()
        .position(|a| *a == assignment)
        .unwrap();
    game.apply(Runner, game.revision(), i).unwrap();
    restore(&reach(game, |a| matches!(a, Action::Select(_))))
}

#[test]
fn a_fixed_pick_binds_the_destination_and_surviving_tax() {
    let free = mine("hq");
    let taxed = mine("rd");
    for (base, changed, price) in [(&free, &taxed, 0), (&taxed, &free, 1)] {
        let menu = Menu::new(base, Corp).unwrap();
        let pick = |a: &Action| matches!(a, Action::Select(_));
        let i = menu.actions().iter().position(pick).unwrap();
        let wire = record(base, pick);
        assert_eq!(wire["credits"], price);
        assert_eq!(wire["server"], "rd");
        assert!(wire["variant"].is_string());
        let exact = read(wire.clone());
        assert!(exact.selection(changed).is_err());
        let mut m = restore(base);
        let choice = exact.selection(&m).unwrap();
        let replay =
            super::super::super::played_move(&m, &m.view(Corp).unwrap(), &wire, &choice).unwrap();
        assert_eq!(replay["kind"], "install");
        assert_eq!(replay["credits"], price);
        assert_eq!(replay["server"], "rd");
        assert!(replay.get("variant").is_none());
        choice.apply(&mut m, Corp).unwrap();
        // The charge waits for the replacement decision.
        assert_eq!(m.trusted_game().corp.credits, 1);
        let mut m = restore(&m);
        let keep = m
            .menu(Corp)
            .iter()
            .position(|a| *a == Action::Answer(false))
            .unwrap();
        m.apply(Corp, m.revision(), keep).unwrap();
        assert_eq!(m.trusted_game().corp.credits, 1 - price);
        assert_eq!(m.trusted_game().server("rd").unwrap().ice.len(), 2);
        let reviewed = review(base, i, json!([]));
        assert!(reviewed.selection(changed).is_err());
        let mut m = restore(base);
        reviewed.selection(&m).unwrap().apply(&mut m, Corp).unwrap();
        assert_eq!(m.trusted_game().corp.credits, 1 - price);
        assert_eq!(m.trusted_game().server("rd").unwrap().ice.len(), 2);

        let mut legacy = exact;
        legacy.credits = Some(0);
        legacy.variant = None;
        assert!(legacy.selection(base).is_ok());
        let mut m = restore(base);
        m.set_manual_funding([true; 2]);
        let consent = reviewed.selection(&m).unwrap();
        m.set_manual_funding([false; 2]);
        assert_eq!(consent.apply(&mut m, Corp).is_ok(), price == 0);
        assert_eq!(m.trusted_game().corp.credits, 1);
    }
}

#[test]
fn an_identity_pick_binds_the_server_even_at_equal_prices_and_keeps_hq_private() {
    let position = |site: &str| {
        let game = ManualMatch::from_puzzle(&json!({
            "id":"same-server","side":"corp","target":{"kind":"points"},"clicks":3,
            "corp":{"identity":"asa_group_security_through_vigilance","credits":3,
                "deck":["hedge_fund"],"hand":["pad_campaign","palisade"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
            "servers":[{"id":"remote1","ice":["ice_wall"]},{"id":"remote2","ice":["ping"]}]
        }))
        .unwrap();
        let first = game.trusted_game().corp.hand[0].uid;
        let install = |a: &Action| matches!(a, Action::Install {uid,server:Some(id),..} if *uid == first && id == site);
        let mut game = reach(game, install);
        let i = game.menu(Corp).iter().position(install).unwrap();
        game.apply(Corp, game.revision(), i).unwrap();
        restore(&reach(game, |a| matches!(a, Action::Select(_))))
    };
    let mut m = position("remote1");
    let wire = record(&m, |a| matches!(a, Action::Select(_)));
    assert_eq!(wire["server"], "remote1");
    assert_eq!(wire["credits"], 1);
    assert!(wire["variant"].is_string());
    assert!(m.menu(Runner).is_empty());
    assert!(!m.view(Runner).unwrap().to_string().contains("palisade"));
    let step = read(wire.clone());
    let other = position("remote2");
    assert!(step.selection(&other).is_err());
    let choice = step.selection(&m).unwrap();
    let replay =
        super::super::super::played_move(&m, &m.view(Corp).unwrap(), &wire, &choice).unwrap();
    assert_eq!(replay["server"], "remote1");
    assert_eq!(replay["credits"], 1);
    assert!(replay.get("variant").is_none());
    choice.apply(&mut m, Corp).unwrap();
    let mut m = restore(&m);
    let keep = m
        .menu(Corp)
        .iter()
        .position(|a| *a == Action::Answer(false))
        .unwrap();
    m.apply(Corp, m.revision(), keep).unwrap();
    assert_eq!(m.trusted_game().corp.credits, 2);
    assert_eq!(
        m.trusted_game().server("remote1").unwrap().ice[1].id.name(),
        "palisade"
    );
    assert!(!m.view(Runner).unwrap().to_string().contains("palisade"));
}

#[test]
fn a_pick_can_still_leave_both_destination_and_charge_undecided() {
    let game = ManualMatch::from_puzzle(&json!({
        "id":"deferred","side":"corp","target":{"kind":"points"},"clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":1,
            "deck":["hedge_fund"],"hand":["priority_construction","ice_wall","architect"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","ice":["palisade"]}]
    }))
    .unwrap();
    let source = game.trusted_game().corp.hand[0].uid;
    let play = |a: &Action| matches!(a, Action::Play { uid, .. } if *uid == source);
    let mut m = reach(game, play);
    let i = m.menu(Corp).iter().position(play).unwrap();
    m.apply(Corp, m.revision(), i).unwrap();
    let mut m = restore(&reach(m, |a| matches!(a, Action::Select(_))));
    let pick = record(&m, |a| matches!(a, Action::Select(_)));
    assert_eq!(pick["kind"], "install");
    assert!(pick.get("credits").is_none());
    assert!(pick.get("server").is_none());
    assert!(pick["variant"].is_string());
    let mut premature = read(pick.clone());
    premature.credits = Some(0);
    assert!(premature.selection(&m).is_err());
    let before = m.trusted_game().corp.credits;
    read(pick)
        .selection(&m)
        .unwrap()
        .apply(&mut m, Corp)
        .unwrap();
    assert_eq!(m.trusted_game().corp.credits, before);
    assert!(m.menu(Corp).iter().any(|a| matches!(
        a,
        Action::Install {
            server: Some(_),
            ..
        }
    )));
}

#[test]
fn a_power_answer_reopens_with_its_price_and_keeps_the_old_selector_readable() {
    let game = ManualMatch::from_puzzle(&json!({
        "id":"power","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"tags":1,
            "deck":["diesel","sure_gamble"]},
        "rig":[{"id":"amanuensis","counters":{"power":1}}]
    }))
    .unwrap();
    let mut game = reach(game, |a| *a == Action::RemoveTag);
    let i = game
        .menu(Runner)
        .iter()
        .position(|a| *a == Action::RemoveTag)
        .unwrap();
    game.apply(Runner, game.revision(), i).unwrap();
    let game = reach(game, |a| *a == Action::Answer(true));
    let mut menu = Menu::new(&game, Runner).unwrap();
    let yes = |a: &Action| *a == Action::Answer(true);
    let i = menu.actions().iter().position(yes).unwrap();
    assert_eq!(menu.seat.offers[i].counters_spent, 1);
    assert!(game.menu(Corp).is_empty());
    let paid = read(record(&game, yes));
    let no = read(record(&game, |a| *a == Action::Answer(false)));
    // Earlier recorders observed only the reward and defaulted to zero.
    let mut old = read(record(&game, yes));
    old.variant = Some(menu.instruction_v1(&old, i, 0).unwrap());
    assert_ne!(paid.variant, old.variant);
    menu.seat.offers[i].counters_spent = 2;
    assert!(menu.record(i).unwrap().selection(&game).is_err());
    let before = game.trusted_game().runner.hand.len();
    for (step, spend, draw) in [(paid, 1, 2), (old, 1, 2), (no, 0, 0)] {
        let mut m = restore(&game);
        step.selection(&m).unwrap().apply(&mut m, Runner).unwrap();
        let m = restore(&m);
        let g = m.trusted_game();
        assert_eq!(g.rig[0].power, 1 - spend);
        assert_eq!(g.runner.hand.len(), before + draw);
        assert_eq!((g.runner.tags, g.runner.credits), (0, 3));
        assert!(!m.menu(Runner).iter().any(yes));
    }
}

#[test]
fn an_exact_damage_answer_binds_only_the_selected_capped_amount() {
    let position = |tags| {
        let game = ManualMatch::from_puzzle(&json!({
            "id":"answer","side":"corp","target":{"kind":"points"},"clicks":3,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":9,
                "hand":["mindscaping"],"deck":["hedge_fund","hedge_fund","hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"tags":tags,
                "hand":["sure_gamble","diesel","cleaver","fermenter"],"deck":["sure_gamble"]}
        }))
        .unwrap();
        let play = |a: &Action| matches!(a, Action::Play { .. });
        let mut game = reach(game, play);
        let i = game.menu(Corp).iter().position(play).unwrap();
        game.apply(Corp, game.revision(), i).unwrap();
        reach(game, |a| *a == Action::Answer(false))
    };
    let one = position(1);
    let three = position(3);
    let more = position(4);
    let damage = |a: &Action| *a == Action::Answer(false);
    assert!(one.menu(Runner).is_empty());
    let wire = record(&three, damage);
    let menu = Menu::new(&three, Corp).unwrap();
    let i = menu.actions().iter().position(damage).unwrap();
    let mut legacy = read(wire.clone());
    legacy.variant = Some(menu.instruction_v1(&legacy, i, 0).unwrap());
    let mut exact = read(wire.clone());
    // Build a new-format recording even on the compatibility reader.
    exact.variant = Some(String::new());
    exact.variant = Some(menu.subject(&exact, i).unwrap());
    assert_ne!(exact.variant, legacy.variant);
    assert!(exact.selection(&one).is_err());
    assert!(exact.selection(&three).is_ok());
    assert!(exact.selection(&more).is_ok());
    assert_eq!(
        record(&one, |a| *a == Action::Answer(true)),
        record(&three, |a| *a == Action::Answer(true))
    );

    let mut authored = read(wire);
    authored.variant = None;
    for (step, start, lost) in [(&exact, &more, 3), (&legacy, &one, 1), (&authored, &one, 1)] {
        let mut game = restore(start);
        let selected = step.selection(&game).unwrap();
        let replay = super::super::super::played_move(
            &game,
            &game.view(Corp).unwrap(),
            &json!(step),
            &selected,
        )
        .unwrap();
        assert!(replay.get("variant").is_none());
        selected.apply(&mut game, Corp).unwrap();
        let done = restore(&game);
        assert_eq!(done.trusted_game().runner.hand.len(), 4 - lost);
        assert!(!done.menu(Corp).iter().any(damage));
    }
}
