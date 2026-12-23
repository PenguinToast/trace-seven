use super::*;
use crate::manual::tests::starter;
use serde_json::{Value, json};
use trace7_rules::{Phase, id};

#[test]
fn a_discounted_rez_proves_that_an_install_kept_every_layer() {
    use trace7_rules::{
        Effect, Server,
        Side::Corp,
        cards::{CorpEffect, Orders, Origin},
    };
    let mut game = starter("discounted-install");
    game.set_manual_funding([false; 2]);
    let g = &mut game.game;
    g.phase = Phase::Response;
    g.active = Corp;
    g.side = Corp;
    g.corp.credits = 10;
    let mut grid = g.corp.hand.pop().unwrap();
    grid.id = id("tucana").unwrap();
    grid.faceup = true;
    grid.rezzed = true;
    let source = grid.uid;
    let mut remote = Server::new("remote1".into());
    remote.root.push(grid);
    let mut layer = g.corp.hand.pop().unwrap();
    layer.id = id("palisade").unwrap();
    remote.ice.push(layer);
    g.servers.push(remote);
    g.corp.deck[0].id = id("colossus").unwrap();
    let incoming = g.corp.deck[0].uid;
    g.ask(
        Corp,
        Corp,
        source,
        Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(Origin::Deck))),
    )
    .unwrap();
    game.menu = g.apply_and_offer(Action::Select(incoming)).unwrap();
    game.revision = g.generation;
    let index = game
        .menu
        .iter()
        .position(|a| matches!(a, Action::Install { server: Some(site), .. } if site == "remote1"))
        .unwrap();
    game.begin_recording();
    let apply = |start: &ManualMatch| {
        let mut review = start.clone();
        review.apply(Corp, start.revision(), index).unwrap();
        assert_eq!(review.game.phase, Phase::Replace);
        let mut kept = start.clone();
        kept.apply_install(Corp, start.revision(), index, &[])
            .unwrap();
        vec![review, kept]
    };
    let played = json!({"actor":"corp", "kind":"install", "server":"remote1"});
    for amount in [-4, -3] {
        let rows = json!([{"side":"corp","reason":"paid","kind":"credits","amount":amount}]);
        let ledger = Debit::read(Some(&rows)).unwrap();
        let paths = recorded_paths(&game, &played, false, &ledger, apply(&game), apply).unwrap();
        if amount == -4 {
            assert_eq!(paths.len(), 1);
            let g = paths[0].trusted_game();
            assert!(g.piece(incoming).unwrap().rezzed);
            assert_eq!(g.corp.credits, 6);
            assert_eq!(g.server("remote1").unwrap().ice.len(), 2);
            assert!(install_charge(g, 4, &ledger));
            assert!(!install_charge(g, 3, &ledger));
            assert!(!install_charge(g, 4, &[]));
        } else {
            assert!(paths.is_empty());
        }
    }
}

#[test]
fn restore_the_original_ability_source_order_including_a_zero_answer() {
    let mut game = starter("saved-ability-order");
    game.set_manual_funding([false, true]);
    let g = &mut game.game;
    g.phase = Phase::Response;
    g.side = Side::Runner;
    g.active = Side::Runner;
    g.runner.clicks = 4;
    g.runner.credits = 5;
    let [first, second, code] = ["mantle", "mantle", "self_modifying_code"].map(|name| {
        let mut p = g.runner.deck.pop().unwrap();
        p.id = id(name).unwrap();
        p.faceup = true;
        p.credits = i16::from(name == "mantle");
        let copy = (p.uid, g.handle(&p));
        g.rig.push(p);
        copy
    });
    g.runner.deck[0].id = id("cleaver").unwrap();
    game.menu = g.actions();
    let offered = game
        .menu
        .iter()
        .position(|a| matches!(a, Action::Ability { uid, .. } if *uid == code.0))
        .unwrap();
    game.begin_recording();
    game.apply(Side::Runner, game.revision(), offered).unwrap();
    let played = json!({"kind":"ability","actor":"runner","credits":2,
        "source":{"id":"self_modifying_code","uid":code.1}});
    assert!(bill_for(&game.game, &played, &[]));
    let saved: Node = serde_json::from_value(json!({
        "schema":2,"root":{},"pieces":{(first.1.clone()):{},(second.1.clone()):{},(code.1.clone()):{}},
        "resolution":{"choice":{"choose":"funding-source"},
            "selection":{"payment":{"purpose":"ability","side":"runner","amount":2,
                "target":{"$piece":code.1}},
                "assigned":[],"remaining":[{"$piece":second.1},{"$piece":first.1},"pool"]}}
    }))
    .unwrap();
    let expected = Resolution::load(&saved).unwrap();
    assert!(!same_question(&game.game, &expected));
    question::align(&mut game, &expected);
    assert!(same_question(&game.game, &expected));
    let [a, b, pool] = [Source::Card(first.0), Source::Card(second.0), Source::Pool];
    for invalid in [[a, a, pool], [pool, a, b], [b, pool, a]] {
        assert!(game.game.restore_funding_order(&invalid).is_err());
        assert!(same_question(&game.game, &expected));
    }
    let split = json!({"kind":"pay","actor":"runner","account":"card",
    "source":{"id":"mantle","uid":second.1},"credits":0,"remaining":[
      {"account":"card","source":{"id":"mantle","uid":first.1},"credits":1},
      {"account":"pool","credits":1}
    ]});
    let apply = |m: &ManualMatch, p: &Value| {
        super::super::bundles::payment(m, p)
            .into_iter()
            .collect::<Vec<_>>()
    };
    let mut reordered = split.clone();
    reordered["remaining"].as_array_mut().unwrap().swap(0, 1);
    assert!(apply(&game, &reordered).is_empty());
    let mut partial = split.clone();
    partial.as_object_mut().unwrap().remove("remaining");
    let mut interrupted = apply(&game, &partial).pop().unwrap();
    assert!(
        interrupted
            .game
            .restore_funding_order(&[a, b, pool])
            .is_err()
    );
    assert_eq!(interrupted.game.funding.as_ref().unwrap().assigned, [0]);
    let mut final_payment = split["remaining"][0].clone();
    final_payment["kind"] = json!("pay");
    final_payment["actor"] = json!("runner");
    final_payment["remaining"] = json!([split["remaining"][1]]);
    for paid in [apply(&game, &split), apply(&interrupted, &final_payment)] {
        assert_eq!(paid.len(), 1);
        let g = paid[0].trusted_game();
        assert_eq!(g.runner.credits, 4);
        assert_eq!(g.piece(first.0).unwrap().credits, 0);
        assert_eq!(g.piece(second.0).unwrap().credits, 1);
        assert!(g.funding.is_none());
    }
}

#[test]
fn event_payout_cannot_hide_the_original_payment_or_reorder_its_accounts() {
    let mut game = starter("event-debits");
    game.set_manual_funding([false, true]);
    let g = &mut game.game;
    g.phase = Phase::Action;
    g.active = Side::Runner;
    g.side = Side::Runner;
    g.runner.clicks = 4;
    g.runner.credits = 6;
    let mut p = g.runner.deck.pop().unwrap();
    p.id = id("mystic_maemi").unwrap();
    p.faceup = true;
    p.credits = 2;
    let bank = (p.uid, g.handle(&p));
    g.rig.push(p);
    g.runner.hand[0].id = id("sure_gamble").unwrap();
    let uid = g.runner.hand[0].uid;
    let played = json!({"kind":"play","actor":"runner","credits":5,"card":{
        "id":"sure_gamble","uid":g.uid(uid)
    }});
    game.menu = g.actions();
    game.begin_recording();
    let i = game
        .menu
        .iter()
        .position(|a| *a == Action::Play { uid, cost: 5 })
        .unwrap();
    game.apply(Side::Runner, game.revision(), i).unwrap();
    let saved: Node = serde_json::from_value(json!({
        "schema":2,"root":{},"pieces":{},
        "resolution":{"choice":{"choose":"action"}}
    }))
    .unwrap();
    let mut rows = json!([
        {"side":"runner","reason":"paid","kind":"storedCredits","amount":-1,"bankUid":bank.1},
        {"side":"runner","reason":"paid","kind":"credits","amount":-4},
        {"side":"runner","kind":"credits","amount":9}
    ]);
    let evidence = PaymentEvidence {
        paid: Debit::read(Some(&rows)).unwrap(),
        pieces: &Pieces::load(&saved).unwrap(),
        resolution: &Resolution::load(&saved).unwrap(),
        pool: 11,
        run: None,
    };
    let paths = resolve(vec![game], &played, &evidence, [false; 2]).unwrap();
    assert_eq!(paths.len(), 1);
    let g = paths[0].trusted_game();
    assert_eq!(g.runner.credits, 11);
    assert_eq!(g.piece(bank.0).unwrap().credits, 1);
    assert!(Debit::agrees(&evidence.paid, g, true));
    rows.as_array_mut().unwrap().swap(0, 1);
    assert!(!Debit::agrees(&Debit::read(Some(&rows)).unwrap(), g, true));
    rows.as_array_mut().unwrap().swap(0, 1);
    rows[0]["bankUid"] = json!("different-copy");
    assert!(!Debit::agrees(&Debit::read(Some(&rows)).unwrap(), g, true));
}

fn pass_to_steal(g: &mut Game) {
    use trace7_rules::run::Choice;
    for _ in 0..32 {
        let menu = g.actions();
        if menu.contains(&Action::Encounter(Choice::Steal)) {
            return;
        }
        let central = Action::Encounter(Choice::Central);
        g.apply(if menu.contains(&central) {
            central
        } else {
            Action::Continue
        })
        .unwrap();
    }
    panic!("Expected a steal decision");
}

#[test]
fn compacted_steal_uses_the_proved_pool_charge_before_awarding_the_game() {
    use trace7_rules::run::Choice;
    let mut game = starter("completed-steal");
    let g = &mut game.game;
    g.phase = Phase::Action;
    g.active = Side::Runner;
    g.side = Side::Runner;
    g.goal = 3;
    g.runner.clicks = 4;
    g.runner.credits = 11;
    let mut bank = g.runner.deck.pop().unwrap();
    bank.id = id("penumbral_toolkit").unwrap();
    bank.faceup = true;
    bank.credits = 4;
    let copy = bank.uid;
    g.rig.push(bank);
    g.corp.hand.truncate(1);
    g.corp.hand[0].id = id("bellona").unwrap();
    let played = json!({"kind":"steal", "actor":"runner", "credits":5,
        "card":{"id":"bellona","uid":g.handle(&g.corp.hand[0])}});
    g.apply(Action::Run("hq".into())).unwrap();
    pass_to_steal(g);
    g.manual_funding[Side::Runner as usize] = true;
    g.begin_recording();
    g.apply(Action::Encounter(Choice::Steal)).unwrap();
    assert!(g.funding.is_some());
    assert!(g.winner.is_none());
    game.menu = g.actions();
    let resolve = |amount| {
        let rows = json!([{"side":"runner","kind":"credits","reason":"paid","amount":amount}]);
        let paid = Debit::read(Some(&rows)).unwrap();
        resolve_bills(
            vec![game.clone()],
            &played,
            &paid,
            Boundary::Recorded {
                awaiting_payment: false,
            },
            [false; 2],
        )
        .unwrap()
    };
    assert!(resolve(-4).is_empty());
    assert!(resolve(-6).is_empty());
    let paths = resolve(-5);
    assert_eq!(paths.len(), 1);
    let g = paths[0].trusted_game();
    assert_eq!(g.runner.credits, 6);
    assert_eq!(g.piece(copy).unwrap().credits, 4);
    assert_eq!(g.winner, Some(Side::Runner));
}

#[test]
fn run_and_steal_fees_are_bound_to_the_actual_charging_copies() {
    use trace7_rules::{Occurrence, PaymentReason, run::Choice};
    let mut game = starter("fee-sources");
    let g = &mut game.game;
    g.phase = Phase::Action;
    g.active = Side::Runner;
    g.side = Side::Runner;
    g.manual_funding[Side::Runner as usize] = true;
    g.runner.credits = 30;
    g.runner.clicks = 4;
    let mut bank = g.runner.deck.pop().unwrap();
    bank.id = id("net_mercur").unwrap();
    bank.faceup = true;
    bank.credits = 2;
    let bank = {
        let key = g.handle(&bank);
        g.rig.push(bank);
        key
    };
    g.corp.hand.truncate(1);
    g.corp.hand[0].id = id("bellona").unwrap();
    let agenda = g.handle(&g.corp.hand[0]);
    let [run, steal] = ["reboot_kampala_city_grid", "red_herrings"].map(|name| {
        let mut p = g.corp.deck.pop().unwrap();
        p.id = id(name).unwrap();
        p.rezzed = true;
        p.faceup = true;
        let copy = (p.uid, g.handle(&p));
        g.server_mut("hq").unwrap().root.push(p);
        copy
    });
    let check = |g: &Game, purpose: &str, amount: i16, fees: &[&str]| {
        let fees = fees.iter().map(|s| json!({"$piece":s})).collect::<Vec<_>>();
        let saved:Node = serde_json::from_value(json!({
            "schema":2,"root":{},"pieces":{
                (bank.clone()):{},(run.1.clone()):{},(steal.1.clone()):{},(agenda.clone()):{}
            },
            "resolution":{"choice":{"choose":"funding-source"},
                "selection":{"payment":{"purpose":purpose,"side":"runner","amount":amount,"fees":fees},
                    "assigned":[],"remaining":[{"$piece":bank},"pool"]}}
        })).unwrap();
        question::check(g, &Resolution::load(&saved).unwrap())
    };
    g.apply(Action::Run("hq".into())).unwrap();
    assert_eq!(check(g, "run", 4, &[&run.1]), Ok(()));
    assert_eq!(check(g, "run", 4, &[&steal.1]), Err("funding-fees"));
    g.apply(Action::Funding(0)).unwrap();
    pass_to_steal(g);
    g.apply(Action::Encounter(Choice::Steal)).unwrap();
    assert_eq!(check(g, "steal", 10, &[&agenda, &steal.1]), Ok(()));
    assert_eq!(
        check(g, "steal", 10, &[&agenda, &agenda]),
        Err("funding-fees")
    );
    g.begin_recording();
    g.apply(Action::Funding(0)).unwrap();
    let entries = &g.activity().events;
    let debit = entries
        .iter()
        .find(|e| {
            matches!(&e.fact, Occurrence::Credits(t)
        if matches!(t.purpose, Some(PaymentReason::Steal {..})) && t.delta == -10)
        })
        .unwrap();
    assert!(entries.iter().any(|e| e.parent == Some(debit.id)
        && matches!(&e.fact,Occurrence::StealFees{printed:true,sources}
            if sources.len() == 1 && sources[0].uid == steal.0)));
}

#[test]
fn a_previously_automatic_install_spends_only_the_proved_companion_credit() {
    let mut game = starter("recorded-install-source");
    game.set_priority([false, true], false, false);
    let g = &mut game.game;
    g.side = Side::Runner;
    g.active = Side::Runner;
    g.phase = Phase::Action;
    g.runner.clicks = 4;
    g.runner.credits = 7;
    let mut bank = g.runner.deck.pop().unwrap();
    bank.id = id("paladin_poemu").unwrap();
    bank.faceup = true;
    bank.credits = 1;
    let uid = bank.uid;
    let key = g.handle(&bank);
    g.rig.push(bank);
    g.runner.hand[0].id = id("keiko").unwrap();
    let incoming = g.runner.hand[0].uid;
    let played = json!({"kind":"install","actor":"runner","credits":3,
        "card":{"id":"keiko","uid":g.uid(incoming)}});
    game.menu = g.actions();
    let index = game
        .menu
        .iter()
        .position(|a| matches!(a,Action::Install { uid,.. } if *uid==incoming))
        .unwrap();
    game.apply(Side::Runner, game.revision(), index).unwrap();
    assert_eq!(game.game.funding.as_ref().unwrap().cost, 3);
    let saved: Node = serde_json::from_value(json!({
        "schema":2,"root":{},"pieces":{(key):{
            "owner":"runner","id":"paladin_poemu","zone":"installed","installed":1,
            "faceup":true,"rezzed":false,"marks":{},"counters":{}
        }},"resolution":{"choice":{"choose":"paid-ability"}}
    }))
    .unwrap();
    let evidence = PaymentEvidence {
        paid: Vec::new(),
        pieces: &Pieces::load(&saved).unwrap(),
        resolution: &Resolution::load(&saved).unwrap(),
        pool: 5,
        run: None,
    };
    assert_eq!(evidence.split(&game.game), Some(1));
    let mut paths = resolve(vec![game.clone()], &played, &evidence, [false; 2]).unwrap();
    assert_eq!(paths.len(), 1);
    let done = paths.pop().unwrap();
    assert_eq!(done.game.runner.credits, 5);
    assert_eq!(done.game.runner.clicks, 3);
    assert_eq!(done.game.piece(uid).unwrap().credits, 0);
    assert!(done.game.rig.iter().any(|p| p.uid == incoming));
    assert_eq!(game.game.piece(uid).unwrap().credits, 1);
    assert!(game.game.funding.is_some());
}

fn opened_break() -> (ManualMatch, Value, String, trace7_rules::Uid) {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"saved-split","side":"runner","clicks":3,
        "target":{"kind":"steal","card":"offworld_office"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
            "hand":["hedge_fund"],"deck":["offworld_office"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":4,
            "hand":["sure_gamble"],"deck":["creative_commission"]},
        "rig":["sang_kancil",{"id":"penumbral_toolkit","counters":{"credit":4}}],
        "servers":[{"id":"rd","root":[],"ice":[{"id":"scatter_field","rezzed":true}]}]
    }))
    .unwrap();
    game.set_manual_funding([false, true]);
    for _ in 0..24 {
        let g = game.trusted_game();
        if g.side == Side::Runner && g.phase_name() == "encounter-ice" {
            break;
        }
        let menu = game.menu(g.side);
        let i = menu
            .iter()
            .position(|a| matches!(a, Action::Run(s) if s == "rd"))
            .or_else(|| menu.iter().position(|a| *a == Action::Continue))
            .unwrap();
        game.apply(g.side, game.revision(), i).unwrap();
    }
    game.begin_recording();
    let g = game.trusted_game();
    let breaker = g.rig.iter().find(|p| p.id.name() == "sang_kancil").unwrap();
    let bank = g
        .rig
        .iter()
        .find(|p| p.id.name() == "penumbral_toolkit")
        .unwrap();
    let tool = g.handle(bank);
    let ice = &g.server("rd").unwrap().ice[0];
    let played = json!({"actor":"runner","kind":"break","credits":5,"clicks":0,
        "subroutines":[0,1],"breaker":{"id":"sang_kancil","uid":g.handle(breaker)},
        "ice":{"id":"scatter_field","uid":g.handle(ice)}});
    let bank_uid = bank.uid;
    let action = game
        .menu(Side::Runner)
        .iter()
        .position(|a| {
            g.action_terms(a)
                .full_break
                .is_some_and(|q| q.source == breaker.uid)
        })
        .unwrap();
    game.apply(Side::Runner, game.revision(), action).unwrap();
    assert_eq!(game.game.funding.as_ref().unwrap().cost, 3);
    (game, played, tool, bank_uid)
}

#[test]
fn recorded_printed_activation_still_charges_when_the_shortcut_is_free() {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"recorded-printed","side":"runner","clicks":3,
        "target":{"kind":"steal","card":"offworld_office"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
            "hand":["hedge_fund"],"deck":["offworld_office"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":4,
            "hand":["sure_gamble"],"deck":["creative_commission"]},
        "rig":["euler"],
        "servers":[{"id":"rd","root":[],"ice":[{"id":"whitespace","rezzed":true}]}]
    }))
    .unwrap();
    game.game.rig[0].installed = game.game.serial;
    for _ in 0..24 {
        let g = game.trusted_game();
        if g.side == Side::Runner && g.phase_name() == "encounter-ice" {
            break;
        }
        let menu = game.menu(g.side);
        let i = menu
            .iter()
            .position(|a| matches!(a, Action::Run(s) if s == "rd"))
            .or_else(|| menu.iter().position(|a| *a == Action::Continue))
            .unwrap();
        game.apply(g.side, game.revision(), i).unwrap();
    }
    game.begin_recording();
    let g = game.trusted_game();
    let breaker = &g.rig[0];
    let ice = &g.server("rd").unwrap().ice[0];
    let mut command = json!({"actor":"runner","kind":"break","credits":2,"clicks":0,
        "subroutines":[0,1],"breaker":{"id":"euler","uid":g.handle(breaker)},
        "ice":{"id":"whitespace","uid":g.handle(ice)}});
    let proof = |played: &Value, charge| {
        let paid = Debit::read(Some(
            &json!([{"side":"runner","kind":"credits","reason":"paid","amount":charge}]),
        ))
        .unwrap();
        recorded_paths(&game, played, false, &paid, vec![], |_| vec![]).unwrap()
    };
    assert!(proof(&command, -1).is_empty());
    let results = proof(&command, -2);
    assert_eq!(results.len(), 1);
    let after = results[0].trusted_game();
    assert_eq!(after.runner.credits, g.runner.credits - 2);
    assert!(
        after
            .run
            .as_ref()
            .unwrap()
            .subs
            .iter()
            .all(|s| s.broken && s.by == Some(breaker.uid))
    );
    command["subroutines"] = json!([0, 0]);
    assert!(proof(&command, -2).is_empty());
}

#[test]
fn compacted_breaks_bind_the_old_bank_before_removal_and_require_every_debit() {
    let (opened, played, current, bank) = opened_break();
    let apply = |rows: &Value| {
        let mut paid = Debit::read(Some(rows)).unwrap();
        for debit in &mut paid {
            debit.bind(&|old| (old == "original-bank").then(|| current.clone()))?;
        }
        resolve_bills(
            vec![opened.clone()],
            &played,
            &paid,
            Boundary::Recorded {
                awaiting_payment: false,
            },
            [false; 2],
        )
    };
    let mut rows = json!([
        {"side":"runner","reason":"paid","kind":"storedCredits","amount":-3,"bankUid":"original-bank"},
        {"side":"runner","reason":"paid","kind":"credits","amount":-1},
        {"side":"runner","reason":"paid","kind":"storedCredits","amount":-1,"bankUid":"original-bank"}
    ]);
    let paths = apply(&rows).unwrap();
    assert_eq!(paths.len(), 1);
    let g = paths[0].trusted_game();
    assert_eq!(g.runner.credits, 3);
    assert!(!g.rig.iter().any(|p| p.uid == bank));
    assert!(g.funding.is_none());
    assert_eq!(g.manual_funding, [false; 2]);
    let mut extra = rows.clone();
    extra.as_array_mut().unwrap().push(rows[1].clone());
    assert!(apply(&extra).unwrap().is_empty());
    rows[2]["bankUid"] = json!("expired");
    assert!(apply(&rows).is_err());
    rows[2].as_object_mut().unwrap().remove("bankUid");
    assert!(apply(&rows).is_err());
}

#[test]
fn an_emptied_bank_and_equal_final_balances_do_not_erase_which_activation_used_the_pool() {
    let (opened, played, tool, bank) = opened_break();
    let saved: Node = serde_json::from_value(json!({
        "schema":2,"root":{},"pieces":{},
        "resolution":{"choice":{"choose":"paid-ability"}}
    }))
    .unwrap();
    let resolve_rows = |rows: &Value| {
        let evidence = PaymentEvidence {
            paid: Debit::read(Some(rows)).unwrap(),
            pieces: &Pieces::load(&saved).unwrap(),
            resolution: &Resolution::load(&saved).unwrap(),
            pool: 3,
            run: Some(0),
        };
        resolve(vec![opened.clone()], &played, &evidence, [false; 2]).unwrap()
    };
    let mut rows = json!([
        {"side":"runner","reason":"paid","kind":"storedCredits","amount":-3,"bankUid":tool},
        {"side":"runner","reason":"paid","kind":"storedCredits","amount":-1,"bankUid":tool},
        {"side":"runner","reason":"paid","kind":"credits","amount":-1}
    ]);
    let first = resolve_rows(&rows);
    rows.as_array_mut().unwrap().swap(1, 2);
    let second = resolve_rows(&rows);
    for batch in [&first, &second] {
        assert_eq!(batch.len(), 1);
        let g = batch[0].trusted_game();
        assert_eq!(g.runner.credits, 3);
        assert!(!g.rig.iter().any(|p| p.uid == bank));
        assert!(g.funding.is_none());
    }
    assert_ne!(
        first[0].trusted_game().activity(),
        second[0].trusted_game().activity()
    );
    rows[2]["bankUid"] = json!("unrelated-copy");
    assert!(resolve_rows(&rows).is_empty());
    assert!(resolve_rows(&json!([])).len() > 1);
}

#[test]
fn paid_access_binds_the_actual_target_and_two_same_print_accounts() {
    let mut game = starter("trash-allocation");
    game.set_manual_funding([false, true]);
    let g = &mut game.game;
    g.phase = Phase::Action;
    g.active = Side::Runner;
    g.side = Side::Runner;
    g.runner.clicks = 4;
    g.runner.credits = 5;
    let banks = [0, 1].map(|_| {
        let mut p = g.runner.deck.pop().unwrap();
        p.id = id("scrubber").unwrap();
        p.credits = 2;
        p.faceup = true;
        let key = (p.uid, g.handle(&p));
        g.rig.push(p);
        key
    });
    let mut target = g.corp.deck.pop().unwrap();
    target.id = id("pad_campaign").unwrap();
    g.servers.push(trace7_rules::Server {
        id: "remote1".into(),
        root: vec![target],
        ice: Vec::new(),
    });
    g.apply(Action::Run("remote1".into())).unwrap();
    for _ in 0..32 {
        game.menu = g.actions();
        if game
            .menu
            .contains(&Action::Encounter(trace7_rules::run::Choice::Trash(4)))
        {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    game.begin_recording();
    let mut played = json!({"kind":"trash","actor":"runner","credits":4,
        "card":{"server":"remote1","zone":"root","position":1}});
    let [index]: [usize; 1] = super::super::single::candidates(&game, &played)
        .try_into()
        .unwrap();
    game.apply(Side::Runner, game.revision(), index).unwrap();
    assert!(bill_for(&game.game, &played, &[]));
    let saved: Node = serde_json::from_value(json!({
        "schema":2,"root":{},"pieces":{},
        "resolution":{"choice":{"choose":"action"}}
    }))
    .unwrap();
    let rows = json!([
        {"side":"runner","reason":"paid","kind":"storedCredits","amount":-1,"bankUid":banks[0].1},
        {"side":"runner","reason":"paid","kind":"storedCredits","amount":-2,"bankUid":banks[1].1},
        {"side":"runner","reason":"paid","kind":"credits","amount":-1}
    ]);
    let evidence = PaymentEvidence {
        paid: Debit::read(Some(&rows)).unwrap(),
        pieces: &Pieces::load(&saved).unwrap(),
        resolution: &Resolution::load(&saved).unwrap(),
        pool: 4,
        run: None,
    };
    let paths = resolve(vec![game.clone()], &played, &evidence, [false; 2]).unwrap();
    assert_eq!(paths.len(), 1);
    let g = paths[0].trusted_game();
    assert_eq!(g.runner.credits, 4);
    assert_eq!(g.piece(banks[0].0).unwrap().credits, 1);
    assert_eq!(g.piece(banks[1].0).unwrap().credits, 0);
    assert!(g.corp.discard.iter().any(|p| p.id.name() == "pad_campaign"));
    // Both copies pay before the pool. A changed rig traversal must not
    // change the first source's payment attribution, even if totals match.
    let mut reordered = rows;
    reordered.as_array_mut().unwrap().swap(0, 1);
    let mut evidence = evidence;
    evidence.paid = Debit::read(Some(&reordered)).unwrap();
    assert!(!Debit::agrees(&evidence.paid, g, true));
    let paths = resolve(vec![game.clone()], &played, &evidence, [false; 2]).unwrap();
    assert_eq!(paths.len(), 1);
    assert!(Debit::agrees(&evidence.paid, paths[0].trusted_game(), true));
    // A pool debit is terminal. Even a complete saved ledger must not
    // override the rules' fixed account positions.
    reordered.as_array_mut().unwrap().swap(0, 2);
    evidence.paid = Debit::read(Some(&reordered)).unwrap();
    assert!(
        resolve(vec![game.clone()], &played, &evidence, [false; 2])
            .unwrap()
            .is_empty()
    );
    reordered.as_array_mut().unwrap().swap(0, 2);
    evidence.paid = Debit::read(Some(&reordered)).unwrap();
    played["card"]["position"] = json!(2);
    assert!(
        resolve(vec![game], &played, &evidence, [false; 2])
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_planned_break_preserves_the_open_bill_after_its_pump_was_already_paid() {
    let (opened, played, tool, bank_uid) = opened_break();
    let g = opened.trusted_game();
    let mut pieces = json!({});
    for p in g.rig.iter().chain([&g.runner.identity]) {
        pieces[g.handle(p)] = json!({"id":p.id.name(),"owner":"runner",
            "zone":if p.uid == g.runner.identity.uid {"identity"} else {"installed"},
            "installed":1, "faceup":true, "rezzed":false,"marks":{},
            "counters":{"credit":p.credits}});
    }
    let saved: Node = serde_json::from_value(json!({
        "schema":2,"root":{},"pieces":pieces,
        "resolution":{"choice":{"choose":"funding-source"},
            "selection":{"payment":{"purpose":"ability","side":"runner","amount":1,
                "target":{"$piece":played["breaker"]["uid"]},"receipt":"included"},
                "assigned":[],"remaining":[{"$piece":tool},"pool"]}}
    }))
    .unwrap();
    let evidence = PaymentEvidence {
        paid: Vec::new(),
        pieces: &Pieces::load(&saved).unwrap(),
        resolution: &Resolution::load(&saved).unwrap(),
        pool: 1,
        run: Some(0),
    };
    let mut candidates = resolve(vec![opened.clone()], &played, &evidence, [false; 2]).unwrap();
    assert_eq!(candidates.len(), 1);
    let found = candidates.pop().unwrap();
    assert_eq!(found.game.funding.as_ref().unwrap().cost, 1);
    assert_eq!(found.game.runner.credits, 1);
    assert_eq!(found.game.piece(bank_uid).unwrap().credits, 4);
    assert_eq!(found.game.manual_funding, [false; 2]);
    // A compacted move lacks the private question. Its charge receipt
    // and the next command's kind identify the same stop after pumping.
    let rows = json!([{"side":"runner","reason":"paid","kind":"credits","amount":-3}]);
    let paid = Debit::read(Some(&rows)).unwrap();
    let compact = |awaiting_payment| {
        resolve_bills(
            vec![opened.clone()],
            &played,
            &paid,
            Boundary::Recorded { awaiting_payment },
            [false; 2],
        )
        .unwrap()
    };
    assert!(compact(false).is_empty());
    let paths = compact(true);
    assert_eq!(paths.len(), 1);
    let pending = paths[0].game.funding.as_ref().unwrap();
    assert_eq!(pending.cost, 1);
    assert!(pending.assigned.is_empty());
    assert_eq!(paths[0].game.runner.credits, 1);
    assert_eq!(paths[0].game.piece(bank_uid).unwrap().credits, 4);
    assert_eq!(paths[0].menu, found.menu);
    assert_eq!(paths[0].game.activity(), found.game.activity());
    assert!(checked_clicks(&found.game, evidence.resolution, &found.game.runner).is_ok());
    assert_eq!(
        checked_clicks(&opened.game, evidence.resolution, &opened.game.runner),
        Err("funding-ability")
    );
    assert!(
        found
            .game
            .run
            .as_ref()
            .unwrap()
            .subs
            .iter()
            .all(|s| !s.broken)
    );
    assert_eq!(opened.game.runner.credits, 4);
    let mut stale = played;
    stale["breaker"]["uid"] = json!(tool);
    assert!(
        resolve(vec![opened], &stale, &evidence, [false; 2])
            .unwrap()
            .is_empty()
    );
}

#[test]
fn direct_runner_reservations_match_a_prepaid_click_once_even_after_restore() {
    const SEED: &str = "held-grip-payment";
    for (card, purpose, zone, amount, after) in [
        ("the_twinning", "install", "installing", 3, 3),
        ("the_class_act", "install", "installing", 4, 3),
        ("lie_low", "play", "other", 1, 2),
    ] {
        let mut game = starter(SEED);
        game.set_manual_funding([false, true]);
        let g = &mut game.game;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.phase = Phase::Action;
        g.runner.clicks = 4;
        g.runner.credits = 7;
        let mut source = g.runner.deck.pop().unwrap();
        source.id = id("net_mercur").unwrap();
        source.faceup = true;
        source.credits = 1;
        let bank = g.handle(&source);
        g.rig.push(source);
        g.runner.hand[0].id = id(card).unwrap();
        let copy = g.runner.hand[0].uid;
        let target = g.uid(copy);
        game.menu = g.actions();
        let action = game
            .menu
            .iter()
            .position(|a| {
                matches!(a,
            Action::Play {uid,..} | Action::Install {uid,..} if *uid==copy)
            })
            .unwrap();
        game.apply(Side::Runner, 0, action).unwrap();
        game.set_manual_funding([false; 2]);
        let (staged_card, staged_zone) = staged(&game.game).unwrap();
        super::super::verify::check_staged_inventory(game.trusted_game(), zone);
        assert_eq!((staged_card.uid, staged_zone), (copy, zone));
        let check = |payment: &Value| {
            let data: Node = serde_json::from_value(payment.clone()).unwrap();
            let r = Resolution::load(&data).unwrap();
            checked_clicks(&game.game, &r, &game.game.runner)
        };
        let (owner, stage) = if purpose == "play" {
            ("play", "playing")
        } else {
            ("installation", "cost")
        };
        let image = json!({"schema":2,"root":{},"pieces":{(target.clone()):{}, (bank.clone()):{}},
            "resolution":{"choice":{"choose":"funding-source"},
            "active":[{"mechanic":owner,"progress":{"subject":{"$piece":target},(stage):"credits"}}],
            "selection":{
            "payment":{"purpose":purpose,"side":"runner","amount":amount,"target":{"$piece":target}},
            "assigned":[],"remaining":[{"$piece":bank},"pool"]
        }}});
        assert_eq!(check(&image), Ok(after));
        let mut stale = image.clone();
        stale["resolution"]["active"][0]["progress"][stage] = json!("payment");
        assert_eq!(check(&stale), Err("funding-owner"));
        let mut retarget = image.clone();
        retarget["resolution"]["selection"]["payment"]["target"]["$piece"] = json!(bank);
        assert_eq!(check(&retarget), Err("funding-commitment"));
        let mut repriced = image.clone();
        repriced["resolution"]["selection"]["payment"]["amount"] = json!(amount + 1);
        assert_eq!(check(&repriced), Err("funding-commitment"));
        let mut swapped = image;
        swapped["resolution"]["selection"]["remaining"][0]["$piece"] = json!(target);
        assert_eq!(check(&swapped), Err("funding-source"));

        // Comparing the private image must never actually spend a click,
        // move the card or settle the credit split in the pending game.
        assert_eq!(game.game.runner.clicks, 4);
        assert_eq!(game.game.runner.credits, 7);
        assert_eq!(game.game.runner.hand[0].uid, copy);
        #[cfg(feature = "checkpoint")]
        let mut game = {
            let binding = crate::manual::Binding {
                key: &[18; 32],
                id: SEED,
                seed: SEED,
                formats: ["starter"; 2],
                step: 1,
            };
            let (_, frame) = binding.save_step(&game, &(), None).unwrap();
            let (restored, ()) = binding.resume_step(&frame).unwrap();
            restored
        };
        let index = game
            .menu
            .iter()
            .position(|a| *a == Action::Funding(0))
            .unwrap();
        game.apply(Side::Runner, game.revision(), index).unwrap();
        assert_eq!(i64::from(game.game.runner.clicks), after);
        assert_eq!(game.game.runner.credits, 7 - amount);
        assert!(!game.game.runner.hand.iter().any(|p| p.uid == copy));
        assert!(game.game.funding.is_none());
    }
}
