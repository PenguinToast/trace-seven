//! Test the selected amount independently of the offers. In particular, a
//! changed bill can be affordable and still be the wrong instruction.
use super::super::super::played_move;
use super::*;

const NORMAL: &str = "the_syndicate_profit_over_principle";

fn runner(identity: &str, surcharge: bool) -> ManualMatch {
    let mut puzzle = json!({
        "id":"cost","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":identity,"credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"tags":1}
    });
    if surcharge {
        puzzle["servers"] = json!([{"id":"hq","root":[{"id":"ruhr_valley","rezzed":true}]}]);
    }
    reach(ManualMatch::from_puzzle(&puzzle).unwrap(), |a| {
        *a == Action::RemoveTag
    })
}

#[test]
fn an_explicit_free_run_is_not_a_wildcard_and_a_demo_uses_the_actual_price() {
    let positions = [
        (runner(NORMAL, false), 0, 1),
        (runner("earth_station_sea_headquarters", false), 1, 1),
        (runner(NORMAL, true), 0, 2),
    ];
    let legacy = json!({"actor":"runner","kind":"run","server":"hq"});
    for (base, credits, clicks) in &positions {
        let wire =
            json!({"actor":"runner","kind":"run","server":"hq","credits":credits,"clicks":clicks});
        assert_eq!(
            record(base, |a| matches!(a, Action::Run(server) if server == "hq")),
            wire
        );
        let exact = read(wire.clone());
        for (other, c, k) in &positions {
            assert_eq!(exact.selection(other).is_ok(), (credits, clicks) == (c, k));
        }
        for command in [&legacy, &wire] {
            let mut m = restore(base);
            let choice = read(command.clone()).selection(&m).unwrap();
            assert_eq!(choice.action(), &Action::Run("hq".into()));
            let fact = played_move(&m, &m.view(Runner).unwrap(), command, &choice).unwrap();
            assert_eq!(fact, wire);
            choice.apply(&mut m, Runner).unwrap();
            let after = restore(&m);
            let r = &after.trusted_game().runner;
            assert_eq!((r.credits, r.clicks), (5 - credits, 4 - clicks));
        }
    }
}

#[test]
fn an_event_destination_does_not_accept_a_later_toll() {
    use trace7_live::manual::RunnerChoice;
    let route = Action::Runner(RunnerChoice::Run("hq".into()));
    let accept = Action::Runner(RunnerChoice::Confirm(true));
    let decline = Action::Runner(RunnerChoice::Confirm(false));
    let position = |click_tax: bool| {
        let mut puzzle = json!({
            "id":"run","side":"runner","target":{"kind":"points"},"clicks":4,
            "corp":{"identity":"earth_station_sea_headquarters","credits":5,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["dirty_laundry"]}
        });
        if click_tax {
            puzzle["servers"] = json!([{"id":"hq","root":[{"id":"ruhr_valley","rezzed":true}]}]);
        }
        let play = |a: &Action| matches!(a, Action::Play { .. });
        let mut game = reach(ManualMatch::from_puzzle(&puzzle).unwrap(), play);
        let i = game.menu(Runner).iter().position(play).unwrap();
        game.apply(Runner, game.revision(), i).unwrap();
        reach(game, |a| *a == route)
    };
    let basic = position(false);
    let taxed = position(true);
    let pick = read(record(&basic, |a| *a == route));
    assert_eq!((pick.credits, pick.clicks), (None, None));
    let confirm = |base| {
        let mut m = restore(base);
        pick.selection(&m).unwrap().apply(&mut m, Runner).unwrap();
        let runner = &m.trusted_game().runner;
        assert_eq!((runner.credits, runner.clicks), (3, 3));
        reach(m, |a| *a == accept)
    };
    let plain = confirm(&basic);
    let toll = confirm(&taxed);
    let step = read(record(&toll, |a| *a == accept));
    assert_eq!((step.credits, step.clicks), (Some(1), Some(1)));
    assert!(step.selection(&plain).is_err());
    let no = read(record(&toll, |a| *a == decline));
    for (command, paid) in [(step, true), (no, false)] {
        let mut m = restore(&toll);
        command
            .selection(&m)
            .unwrap()
            .apply(&mut m, Runner)
            .unwrap();
        let reopened = restore(&m);
        let g = reopened.trusted_game();
        assert_eq!(g.run.is_some(), paid);
        assert_eq!(
            (g.runner.credits, g.runner.clicks),
            if paid { (2, 2) } else { (3, 3) }
        );
    }
}

#[test]
fn tag_removal_binds_the_current_surcharge_without_changing_the_replay_command() {
    let ordinary = runner(NORMAL, false);
    let sync = runner("sync_everything_everywhere", false);
    let legacy = json!({"actor":"runner","kind":"remove-tag"});
    for (base, other, cost) in [(&ordinary, &sync, 2), (&sync, &ordinary, 3)] {
        let wire = json!({"actor":"runner","kind":"remove-tag","credits":cost});
        assert_eq!(record(base, |a| *a == Action::RemoveTag), wire);
        assert!(read(wire.clone()).selection(other).is_err());
        assert!(read(legacy.clone()).selection(other).is_ok());
        let mut m = restore(base);
        let choice = read(wire.clone()).selection(&m).unwrap();
        let fact = played_move(&m, &m.view(Runner).unwrap(), &wire, &choice).unwrap();
        assert_eq!(fact, legacy);
        choice.apply(&mut m, Runner).unwrap();
        let after = restore(&m);
        let r = &after.trusted_game().runner;
        assert_eq!((r.tags, r.clicks, r.credits), (0, 3, 5 - cost));
    }
}

#[test]
fn the_holo_man_only_commits_the_four_credits_when_selecting_the_target() {
    let m = ManualMatch::from_puzzle(&json!({
        "id":"charge","side":"corp","target":{"kind":"points"},"clicks":3,
        "corp":{"identity":NORMAL,"credits":7,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","root":[{"id":"the_holo_man","rezzed":true},"project_atlas"]}]
    }))
    .unwrap();
    let server = m.trusted_game().server("remote1").unwrap();
    let source = server.root[0].uid;
    let target = server.root[1].uid;
    let activation = |a: &Action| matches!(a,Action::Ability { uid, .. } if *uid == source);
    let mut m = reach(m, activation);
    let menu = Menu::new(&m, Corp).unwrap();
    let i = menu.actions().iter().position(activation).unwrap();
    let command = menu.record(i).unwrap();
    assert_eq!(command.clicks, Some(1));
    assert!(command.credits.is_none());
    let action = command.selection(&m).unwrap();
    let fact = played_move(&m, &m.view(Corp).unwrap(), &json!(command), &action).unwrap();
    assert_eq!(fact["clicks"], 1);
    assert!(fact.get("credits").is_none());
    action.apply(&mut m, Corp).unwrap();
    let mut m = restore(&m);
    assert_eq!(
        (m.trusted_game().corp.clicks, m.trusted_game().corp.credits),
        (2, 7)
    );
    let menu = Menu::new(&m, Corp).unwrap();
    let i = menu
        .actions()
        .iter()
        .position(|a| *a == Action::Select(target))
        .unwrap();
    let mut choice = menu.record(i).unwrap();
    assert_eq!(choice.credits, Some(4));
    choice.credits = Some(3);
    assert!(choice.selection(&m).is_err());
    choice.credits = Some(4);
    let action = choice.selection(&m).unwrap();
    let fact = played_move(&m, &m.view(Corp).unwrap(), &json!(choice), &action).unwrap();
    assert_eq!(fact["kind"], "select");
    assert!(fact.get("credits").is_none());
    action.apply(&mut m, Corp).unwrap();
    let m = restore(&m);
    let g = m.trusted_game();
    assert_eq!((g.corp.clicks, g.corp.credits), (2, 3));
    assert_eq!(g.piece(target).unwrap().advancement, 3);
}

fn copied(print: &str) -> ManualMatch {
    let game = ManualMatch::from_puzzle(&json!({
        "id":"copy","side":"corp","target":{"kind":"points"},"clicks":3,
        "corp":{"identity":NORMAL,"credits":8,"hand":["media_blitz"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
                  "scored":["government_contracts","reboot_government_contracts"]}
    }))
    .unwrap();
    let target = game
        .trusted_game()
        .runner
        .scored
        .iter()
        .find(|p| p.id.name() == print)
        .unwrap()
        .uid;
    let source = game.trusted_game().corp.hand[0].uid;
    let mut m = reach(game, |a| matches!(a, Action::Play { .. }));
    for action in [
        Action::Play {
            uid: source,
            cost: 2,
        },
        Action::Select(target),
    ] {
        let i = m.menu(Corp).iter().position(|a| *a == action).unwrap();
        m.apply(Corp, m.revision(), i).unwrap();
    }
    reach(
        m,
        |a| matches!(a, Action::Ability { uid, .. } if *uid == source),
    )
}

#[test]
fn a_single_media_blitz_offer_keeps_the_effective_print_across_reopen() {
    let first = copied("government_contracts");
    let second = copied("reboot_government_contracts");
    for (base, changed, credits) in [(&first, &second, 10), (&second, &first, 11)] {
        let menu = Menu::new(base, Corp).unwrap();
        let i = menu
            .seat
            .offers
            .iter()
            .position(|o| o.copied_ability.is_some())
            .unwrap();
        let step = menu.record(i).unwrap();
        assert!(step.variant.is_some());
        let mut legacy = read(json!(step));
        legacy.variant = None;
        assert!(legacy.selection(changed).is_ok());
        assert!(step.selection(&restore(changed)).is_err());
        let wire = json!(step);
        assert_eq!(wire["clicks"], 2);
        let mut m = restore(base);
        let choice = read(wire.clone()).selection(&m).unwrap();
        let fact = played_move(&m, &m.view(Corp).unwrap(), &wire, &choice).unwrap();
        assert_eq!(fact["source"], json!({"id":"media_blitz"}));
        assert_eq!(fact["clicks"], 2);
        assert!(fact.get("variant").is_none());
        choice.apply(&mut m, Corp).unwrap();
        let after = restore(&m);
        assert!(step.selection(&after).is_err());
        let player = &after.trusted_game().corp;
        assert_eq!((player.clicks, player.credits), (0, credits));
    }
}
