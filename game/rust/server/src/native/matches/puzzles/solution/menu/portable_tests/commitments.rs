//! Test the selected amount independently of the offers. In particular, a
//! changed bill can be affordable and still be the wrong instruction.
use super::super::super::played_move;
use super::*;

const NORMAL: &str = "the_syndicate_profit_over_principle";

#[test]
fn retry_accepts_the_last_encounter_once_and_declining_never_binds_a_bypass() {
    use trace7_live::manual::RunnerChoice;
    let accept = |a: &Action| *a == Action::Answer(true);
    let decline = |a: &Action| *a == Action::Answer(false);
    let paused = |ice: &str| {
        let mut m = ManualMatch::from_puzzle(&json!({
            "id":"retry","side":"runner","target":{"kind":"points"},"clicks":4,
            "corp":{"identity":NORMAL,"credits":5,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":8,
                      "hand":["always_have_a_backup_plan"]},
            "servers":[{"id":"hq","ice":[{"id":ice,"rezzed":true}]}]
        }))
        .unwrap();
        for step in [false, true] {
            let pick = |a: &Action| {
                if step {
                    matches!(a, Action::Runner(RunnerChoice::Run(server)) if server == "hq")
                } else {
                    matches!(a, Action::Play { .. })
                }
            };
            m = reach(m, pick);
            let i = m.menu(Runner).iter().position(pick).unwrap();
            m.apply(Runner, m.revision(), i).unwrap();
        }
        reach(m, accept)
    };
    let a = paused("ice_wall");
    let b = paused("wall_of_static");
    let written = record(&a, accept);
    let menu = Menu::new(&a, Runner).unwrap();
    let index = menu.actions().iter().position(accept).unwrap();
    let mut legacy = read(written.clone());
    legacy.variant = Some(menu.instruction_v1(&legacy, index, 0).unwrap());
    assert!(legacy.selection(&b).is_ok());
    let yes = read(written.clone());
    assert!(yes.variant.is_some());
    assert_ne!(yes.variant, legacy.variant);
    let wire = written;
    let no = read(record(&a, decline));
    assert!(yes.selection(&b).is_err(), "{wire}");
    let mut game = restore(&a);
    let before = game.trusted_game();
    let ice = before.server("hq").unwrap().ice[0].uid;
    let balance = before.runner.credits;
    let choice = yes.selection(&game).unwrap();
    let public = played_move(&game, &game.view(Runner).unwrap(), &wire, &choice).unwrap();
    assert!(public.get("variant").is_none());
    choice.apply(&mut game, Runner).unwrap();
    let resumed = restore(&game);
    let g = resumed.trusted_game();
    assert_eq!((g.runner.credits, g.runner.clicks), (balance, 3));
    let run = g.run.as_ref().unwrap();
    assert_eq!(run.retry_ice, Some(ice));
    assert!(yes.selection(&resumed).is_err());
    let mut stopped = restore(&b);
    no.selection(&stopped)
        .unwrap()
        .apply(&mut stopped, Runner)
        .unwrap();
    assert!(stopped.trusted_game().run.is_none());
}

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
fn local_advancement_records_and_pays_the_full_price_before_targeting() {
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
    assert_eq!(command.credits, Some(4));
    let mut stale = read(json!(command));
    stale.credits = Some(3);
    assert!(stale.selection(&m).is_err());
    let action = command.selection(&m).unwrap();
    let fact = played_move(&m, &m.view(Corp).unwrap(), &json!(command), &action).unwrap();
    assert_eq!(fact["clicks"], 1);
    assert_eq!(fact["credits"], 4);
    action.apply(&mut m, Corp).unwrap();
    let mut m = restore(&m);
    assert_eq!(
        (m.trusted_game().corp.clicks, m.trusted_game().corp.credits),
        (2, 3)
    );
    let menu = Menu::new(&m, Corp).unwrap();
    let i = menu
        .actions()
        .iter()
        .position(|a| *a == Action::Select(target))
        .unwrap();
    let mut choice = menu.record(i).unwrap();
    assert!(choice.credits.is_none());
    choice.credits = Some(3);
    assert!(choice.selection(&m).is_err());
    choice.credits = None;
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

#[test]
fn the_same_cash_out_price_cannot_authorize_more_damage() {
    let position = |id: &str, power: u8, credits: u8| {
        let game = ManualMatch::from_puzzle(&json!({
            "id":id,"side":"corp","target":{"kind":"points"},"clicks":3,
            "corp":{"identity":NORMAL,"credits":credits,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
                      "hand":["sure_gamble","diesel","dirty_laundry"]},
            "servers":[{"id":"remote1","root":[{"id":"prana_condenser","rezzed":true,
                                                "counters":{"power":power}}]}]
        }))
        .unwrap();
        reach(game, |a| matches!(a, Action::Ability { .. }))
    };
    let one = position("cash", 1, 10);
    let two = position("cash", 2, 10);
    let mut after = restore(&position("changed", 1, 5));
    let menu = Menu::new(&one, Corp).unwrap();
    let i = menu
        .actions()
        .iter()
        .position(|a| matches!(a, Action::Ability { .. }))
        .unwrap();
    let step = menu.record(i).unwrap();
    assert_eq!(step.clicks, Some(2));
    assert!(step.variant.is_some());
    assert!(step.selection(&restore(&two)).is_err());
    let mut older = read(json!(step));
    older.variant = Some(
        menu.instruction_v1(&step, i, menu.seat.offers[i].counters_spent)
            .unwrap(),
    );
    assert!(older.selection(&two).is_ok());
    older.variant = None;
    assert!(older.selection(&two).is_ok());
    let wire = json!(step);
    let choice = read(wire.clone()).selection(&after).unwrap();
    let movement = played_move(&after, &after.view(Corp).unwrap(), &wire, &choice).unwrap();
    assert!(movement.get("variant").is_none());
    choice.apply(&mut after, Corp).unwrap();
    let after = restore(&after);
    let g = after.trusted_game();
    assert_eq!((g.corp.clicks, g.corp.credits), (1, 5));
    assert_eq!(g.corp.discard[0].id.name(), "prana_condenser");
    assert_eq!((g.runner.hand.len(), g.runner.discard.len()), (2, 1));
}

#[test]
fn the_same_install_estimate_and_charge_are_distinct_even_at_zero() {
    use trace7_live::manual::RunnerChoice;
    let offered = |a: &Action| matches!(a, Action::Install { server: None, .. });
    let position = |review: bool, free: bool| {
        let mut rig = Vec::new();
        if free {
            rig.push("dzmz_optimizer");
        }
        if review {
            rig.push("unity");
        }
        let game = ManualMatch::from_puzzle(&json!({
            "id":"placement","side":"runner","target":{"kind":"points"},"clicks":3,
            "corp":{"identity":NORMAL,"deck":["hedge_fund"],"credits":5},
            "runner":{"identity":"the_catalyst_convention_breaker","hand":["mayfly"],"credits":5},
            "rig":rig
        }))
        .unwrap();
        reach(game, offered)
    };
    for price in [0i16, 1] {
        let fixed = position(false, price == 0);
        let pending = position(true, price == 0);
        for (game, changed, fee) in [(&fixed, &pending, Some(price)), (&pending, &fixed, None)] {
            let menu = Menu::new(game, Runner).unwrap();
            let i = menu.actions().iter().position(offered).unwrap();
            let step = menu.record(i).unwrap();
            assert!(step.variant.is_some());
            assert_eq!(step.credits, fee);
            assert!(step.selection(&restore(changed)).is_err());
            let mut old = read(json!(step));
            old.credits = Some(price);
            old.variant = None;
            assert!(old.selection(game).is_ok());
            assert!(old.selection(changed).is_ok());
            old.credits = Some(1 - price);
            assert!(old.selection(game).is_err());
            let mut m = restore(game);
            let mut wire = json!(step);
            if fee.is_none() {
                wire["bundle"] = json!({"reviewPrograms":true});
            }
            let choice = read(wire.clone()).selection(&m).unwrap();
            let movement = played_move(&m, &m.view(Runner).unwrap(), &wire, &choice).unwrap();
            assert_eq!(movement["credits"], json!(fee));
            choice.apply(&mut m, Runner).unwrap();
            if fee.is_none() {
                m = restore(&m);
                assert_eq!(m.trusted_game().runner.credits, 5);
                let keep = read(record(&m, |a| *a == Action::Runner(RunnerChoice::Keep)));
                assert_eq!(keep.credits, Some(price));
                keep.selection(&m).unwrap().apply(&mut m, Runner).unwrap();
            }
            let after = restore(&m);
            let g = after.trusted_game();
            assert_eq!(g.runner.credits, 5 - price);
            assert_eq!(g.rig.last().unwrap().id.name(), "mayfly");
        }
    }
}

#[test]
fn a_prevention_loss_is_part_of_the_branch_even_without_a_click_price() {
    let pending = |clicks| {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"loss","side":"runner","clicks":clicks,"target":{"kind":"points"},
            "corp":{"identity":NORMAL,"credits":9,"hand":["hedge_fund"],"deck":["hedge_fund","hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":8,
                "hand":["s_dobrado","sure_gamble"],"deck":["overclock"]},
            "servers":[{"id":"remote1","root":["mr_hendrik"]}]
        })).unwrap();
        for _ in 0..48 {
            let side = game.trusted_game().side;
            let actions = game.menu(side);
            if side == Runner && actions.contains(&Action::Answer(true)) {
                return game;
            }
            let index = [
                Action::Run("remote1".into()),
                Action::Continue,
                Action::Answer(true),
            ]
            .iter()
            .find_map(|pick| actions.iter().position(|a| a == pick))
            .or_else(|| (actions.len() == 1).then_some(0))
            .unwrap_or_else(|| panic!("{actions:?}"));
            game.apply(side, game.revision(), index).unwrap();
        }
        panic!("No prevention offer")
    };
    let game = pending(4);
    let fewer = pending(3);
    let menu = Menu::new(&game, Runner).unwrap();
    let index = menu
        .actions()
        .iter()
        .position(|a| *a == Action::Answer(true))
        .unwrap();
    let corrected = menu.record(index).unwrap();
    assert_eq!(corrected.clicks, None);
    let mut chosen = read(json!(corrected));
    chosen.clicks = Some(3);
    menu.bind_subject(&mut chosen, index).unwrap();
    assert_ne!(corrected.variant, chosen.variant);
    assert!(corrected.variant.is_some());
    for step in [&chosen, &corrected] {
        let mut saved = restore(&game);
        let g = saved.trusted_game();
        assert_eq!((g.runner.clicks, g.runner.core, g.corp.credits), (3, 0, 7));
        assert_eq!(g.selected_price(&Action::Answer(true)).1, None);
        assert!(
            step.selection(&fewer).is_err(),
            "same price, different loss"
        );
        let mut wrong = read(json!(step));
        wrong.clicks = Some(2);
        assert!(wrong.selection(&saved).is_err());
        step.selection(&saved)
            .unwrap()
            .apply(&mut saved, Runner)
            .unwrap();
        let after = restore(&saved);
        let g = after.trusted_game();
        assert_eq!((g.runner.clicks, g.runner.core, g.corp.credits), (0, 0, 7));
        assert!(step.selection(&after).is_err());
    }
    let decline = read(record(&game, |a| *a == Action::Answer(false)));
    let mut saved = restore(&game);
    decline
        .selection(&saved)
        .unwrap()
        .apply(&mut saved, Runner)
        .unwrap();
    let g = saved.trusted_game();
    assert_eq!((g.runner.clicks, g.runner.core, g.corp.credits), (3, 1, 7));
}

#[test]
fn a_selected_purchase_binds_its_exact_price_even_when_the_sale_is_free() {
    use trace7_live::manual::CorpChoice;
    let game = ManualMatch::from_puzzle(&json!({
        "id":"buy","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":NORMAL,"credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]},
        "servers":[{"id":"rd","root":["reduced_service"]}]
    }))
    .unwrap();
    let mut game = reach(game, |a| matches!(a, Action::Rez { .. }));
    let root = game.trusted_game().server("rd").unwrap().root[0].uid;
    let index = game
        .menu(Corp)
        .iter()
        .position(|a| matches!(a, Action::Rez { uid, .. } if *uid == root))
        .unwrap();
    game.apply(Corp, game.revision(), index).unwrap();
    let menu = Menu::new(&game, Corp).unwrap();
    let before = game.trusted_game().corp.credits;
    for n in [0, 3] {
        let pick = Action::CorpChoice(CorpChoice::Amount(n));
        let index = menu.actions().iter().position(|a| *a == pick).unwrap();
        assert_eq!(game.trusted_game().selected_price(&pick), (Some(n), None));
        let step = menu.record(index).unwrap();
        assert_eq!(step.credits, Some(n));
        let mut stale = Menu::new(&game, Corp).unwrap();
        stale.seat.offers[index].credit_cost = 9;
        stale.seat.offers[index].click_cost = 9;
        stale.seat.offers[index].amount = Some(9);
        assert_eq!(json!(stale.record(index).unwrap()), json!(step));
        let mut old = read(json!(step));
        old.credits = None;
        menu.bind_subject(&mut old, index).unwrap();
        assert_ne!(step.variant, old.variant);
        for quoted in [&old, &step] {
            let mut saved = restore(&game);
            let mut stale = read(json!(quoted));
            stale.credits = Some(n + 1);
            assert!(stale.selection(&saved).is_err());
            quoted
                .selection(&saved)
                .unwrap()
                .apply(&mut saved, Corp)
                .unwrap();
            let after = restore(&saved);
            let g = after.trusted_game();
            assert_eq!(g.corp.credits, before - n);
            assert_eq!(g.piece(root).unwrap().power, n);
        }
    }
}

#[test]
fn tempus_keeps_its_signed_answer_and_restores_both_encodings_of_the_loss() {
    use crate::native::{
        KEY,
        matches::{Match, board::SignedMenu, test_seats},
    };
    KEY.get_or_init(|| [42; 32]);
    let table: Match = serde_json::from_value(json!({
        "id":"loss","title":"test","seed":"test","at":10,
        "revision":5,"branch":0,"head":5,"score":{},"seats":test_seats()
    }))
    .unwrap();
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"loss","side":"runner","clicks":3,"target":{"kind":"points"},
        "corp":{"identity":NORMAL,"credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "hand":["sure_gamble"],"deck":["overclock"]},
        "rig":["adjusted_chronotype"],"servers":[{"id":"remote1","root":["tempus"]}]
    }))
    .unwrap();
    let lose = Action::Answer(true);
    for _ in 0..48 {
        let side = game.trusted_game().side;
        let actions = game.menu(side);
        if side == Runner && actions.contains(&lose) {
            break;
        }
        let i = [
            Action::Run("remote1".into()),
            Action::Continue,
            Action::Bid(0),
        ]
        .iter()
        .find_map(|pick| actions.iter().position(|a| a == pick))
        .or_else(|| (actions.len() == 1).then_some(0))
        .unwrap_or_else(|| panic!("{actions:?}"));
        game.apply(side, game.revision(), i).unwrap();
    }
    let menu = Menu::new(&game, Runner).unwrap();
    let index = menu.actions().iter().position(|a| *a == lose).unwrap();
    let g = game.trusted_game();
    assert_eq!(g.runner.clicks, 2);
    assert_eq!(g.selected_price(&lose).1, None);
    assert_eq!(
        json!(g.signed_answer_branch(&lose).unwrap().contract(Runner)),
        json!([null, 0, 2, "Ordinary", null])
    );
    let key = SignedMenu::new(&table, &game, Runner).key(index);
    let saved = restore(&game);
    let i = SignedMenu::new(&table, &saved, Runner)
        .authorize(&key)
        .unwrap();
    assert_eq!(saved.menu(Runner)[i], lose);
    assert!(
        SignedMenu::new(&table, &saved, Corp)
            .authorize(&key)
            .is_err()
    );
    let mut damaged = restore(&saved);
    let decline = read(record(&saved, |a| *a == Action::Answer(false)));
    decline
        .selection(&damaged)
        .unwrap()
        .apply(&mut damaged, Runner)
        .unwrap();
    let r = &damaged.trusted_game().runner;
    assert_eq!((r.clicks, r.core), (2, 1));
    let recorded = menu.record(index).unwrap();
    assert_eq!(recorded.clicks, None);
    for clicks in [Some(2), None] {
        let mut command = read(json!(recorded));
        command.clicks = clicks;
        menu.bind_subject(&mut command, index).unwrap();
        let mut stale = read(json!(command));
        stale.clicks = if clicks.is_some() { None } else { Some(2) };
        assert!(stale.selection(&saved).is_err());
        let mut copy = restore(&saved);
        command
            .selection(&copy)
            .unwrap()
            .apply(&mut copy, Runner)
            .unwrap();
        let after = restore(&copy);
        let r = &after.trusted_game().runner;
        // Lose two, then Adjusted Chronotype refunds exactly one. A spend
        // leaves zero, even though the undiscounted totals look identical.
        assert_eq!((r.clicks, r.core), (1, 0));
        assert!(command.selection(&after).is_err());
    }
}

#[test]
fn a_troll_trace_loses_the_click_before_returning_to_the_same_encounter() {
    for print in ["troll", "reboot_troll"] {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"toll","side":"runner","clicks":3,"target":{"kind":"points"},
            "corp":{"identity":NORMAL,"credits":5,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
                "hand":["sure_gamble"],"deck":["overclock"]},
            "rig":["adjusted_chronotype"],"servers":[{"id":"rd","ice":[{"id":print,"rezzed":true}]}]
        }))
        .unwrap();
        let lose = Action::Encounter(RunChoice::Spend(1));
        for _ in 0..32 {
            let side = game.trusted_game().side;
            let actions = game.menu(side);
            if actions.contains(&lose) {
                break;
            }
            let i = [Action::Run("rd".into()), Action::Continue, Action::Bid(0)]
                .iter()
                .find_map(|pick| actions.iter().position(|a| a == pick))
                .or_else(|| (actions.len() == 1).then_some(0))
                .unwrap_or_else(|| panic!("{print}: {actions:?}"));
            game.apply(side, game.revision(), i).unwrap();
        }
        let menu = Menu::new(&game, Runner).unwrap();
        let i = menu.actions().iter().position(|a| *a == lose).unwrap();
        let g = game.trusted_game();
        assert_eq!(g.runner.clicks, 2);
        assert_eq!(g.selected_price(&lose), (None, None));
        let recorded = menu.record(i).unwrap();
        assert_eq!(recorded.clicks, None);
        let ice = g.run.as_ref().unwrap().ice;
        for clicks in [Some(1), None] {
            let mut command = read(json!(recorded));
            command.clicks = clicks;
            menu.bind_subject(&mut command, i).unwrap();
            let mut copy = restore(&game);
            command
                .selection(&copy)
                .unwrap()
                .apply(&mut copy, Runner)
                .unwrap();
            let after = restore(&copy);
            let g = after.trusted_game();
            assert_eq!(g.runner.clicks, 2, "the loss is refunded exactly once");
            assert_eq!(g.run.as_ref().unwrap().ice, ice);
            assert!(!after.menu(Runner).contains(&lose));
        }
    }
}
