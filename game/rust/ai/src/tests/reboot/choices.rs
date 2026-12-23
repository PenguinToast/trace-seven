//! tests/ai/rebootChoices.test.ts
use super::*;
use crate::tests::pilot::deck;
use serde_json::Value;
use trace7_rules::{
    Action, Game, Kind,
    Side::{self, Corp},
};

fn setup(side: Side, card: &str) -> Value {
    let mut v = json!({
      "side":side, "clicks": if side==Corp {3}else{4},
      "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8]},
      "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8]},
      "servers":[]
    });
    if let Ok(print) = id(card) {
        let printed = print.card();
        if printed.kind == Kind::Agenda {
            v["servers"] = json!([{"id":"remote1","root":[{"id":card,"counters":{"advancement":printed.advancement.unwrap()}}]}])
        } else {
            v[if printed.side == Corp {
                "corp"
            } else {
                "runner"
            }]["hand"] = json!([card]);
        }
    }
    v
}

fn open(v: Value) -> Pilot {
    let mut p = Pilot::open(v);
    if p.game.active == Corp
        && p.game
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .any(|card| card.id.card().kind == Kind::Agenda)
    {
        for _ in 0..8 {
            if p.game
                .actions()
                .iter()
                .any(|a| matches!(a, Action::Score(_)))
            {
                return p;
            }
            p.pass();
        }
    }
    p.until_action();
    p
}

fn settle(p: &mut Pilot, answer: Side) {
    for _ in 0..120 {
        if p.game.winner.is_some() || p.game.phase == Phase::Action && p.game.run.is_none() {
            return;
        }
        let actions = p.game.actions();
        if actions.contains(&Action::Continue) {
            p.pass();
            continue;
        }
        let v = p.observe();
        let mut ctx = p.context();
        if v.side != answer {
            ctx.own = None;
            ctx.opponent = None;
        }
        let m = Memory::default();
        let seat = if v.side == answer { &p.memory } else { &m };
        let d = decide(&v, seat, ctx).unwrap();
        if v.side == answer {
            p.memory = d.memory
        }
        p.apply(actions[d.index].clone());
    }
    panic!("did not settle {:?}", p.game.phase)
}

#[test]
fn freely_remove_all_bad_publicity_within_each_printed_limit() {
    for (name, limit) in [
        ("clone_retirement", 1),
        ("veterans_program", 2),
        ("reboot_veterans_program", 3),
        ("witness_tampering", 2),
        ("restoring_face", 2),
    ] {
        for total in [1, 4] {
            let mut v = setup(Corp, name);
            if name == "restoring_face" {
                v["servers"] =
                    json!([{"id":"hq","root":[{"id":"akitaro_watanabe","rezzed":true}]}]);
            }
            let mut p = open(v);
            p.game.bad_pub = total;
            p.choose(|a| a.kind == "score" || a.kind == "play");
            settle(&mut p, Corp);
            assert_eq!(
                p.game.bad_pub,
                total.saturating_sub(limit),
                "{name}, {total}"
            );
        }
    }
}

#[test]
fn declare_server_damage_before_dealing_then_host_income_and_run_events() {
    let mut corp = deck("starter-corp");
    corp.copies
        .extend([id("reboot_project_genesis").unwrap(); 2]);
    let mut p = Pilot::new(Game::new("secret", [corp, deck("starter-runner")]).unwrap());
    assert_eq!(p.step().id, id("reboot_phlegethon").ok());
    let mut runner = deck("starter-runner");
    runner.identity = id("reboot_mako_shuusei_black_sheep").unwrap();
    runner.format = "history:reboot-new_normal:".into();
    let mut p = Pilot::new(Game::new("mako", [deck("starter-corp"), runner]).unwrap());
    for _ in 0..5 {
        p.step();
    }
    for name in ["reboot_market_disruption", "reboot_bad_seed"] {
        assert!(
            p.game.hosted.iter().any(|card| card.id.name() == name),
            "{:?}",
            p.game
                .hosted
                .iter()
                .map(|c| c.id.name())
                .collect::<Vec<_>>()
        );
    }
    assert!(
        p.game
            .hosted
            .iter()
            .any(|card| card.id.card().has_subtype("run"))
    );
}

#[test]
fn declined_search_never_burns_money_in_an_empty_pool_and_six_is_too_expensive() {
    for credits in [0, 8] {
        let mut v = setup(Corp, "reboot_rate_hike");
        v["runner"]["credits"] = json!(credits);
        if credits > 0 {
            v["corp"]["credits"] = json!(8);
        }
        let mut p = open(v);
        let n = p.game.corp.deck.len();
        p.choose(|a| a.kind == "play");
        if credits == 0 {
            let v = p.observe();
            let chosen = decide(&v, &p.memory, p.context()).unwrap();
            assert_eq!(v.offers[chosen.index].amount, Some(v.corp.credits + 1));
        }
        if credits > 0 {
            p.choose(|a| a.amount == Some(6));
        }
        settle(&mut p, if credits > 0 { Corp } else { Runner });
        if credits == 0 {
            assert_eq!(p.game.corp.deck.len(), n)
        } else {
            assert_eq!(p.game.runner.credits, 2)
        }
    }
}

#[test]
fn keep_the_last_breaker_but_trade_a_duplicate_for_a_card_of_access() {
    for n in [1, 2] {
        let mut v = setup(Runner, "");
        let mut rig = vec!["reboot_furnace"];
        rig.extend(vec!["corroder"; n]);
        v["rig"] = json!(rig);
        let mut p = open(v);
        let first = p
            .game
            .rig
            .iter()
            .find(|p| p.id.name() == "corroder")
            .unwrap()
            .uid;
        p.apply(Action::Run("rd".into()));
        settle(&mut p, Runner);
        if n == 1 {
            assert!(p.game.rig.iter().any(|c| c.uid == first));
        }
        assert_eq!(
            p.game
                .rig
                .iter()
                .filter(|p| p.id.name() == "corroder")
                .count(),
            1,
            "{n}"
        );
    }
}

#[test]
fn mark_the_ice_that_the_installed_breaker_would_pay_to_mark() {
    let mut v = setup(Runner, "reboot_bad_seed");
    v["rig"] = json!(["reboot_moha"]);
    v["servers"] = json!([{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]},{"id":"rd","ice":[{"id":"enigma","rezzed":true}]}]);
    let mut p = open(v);
    p.choose(|a| a.kind == "play");
    settle(&mut p, Runner);
    let gate = p
        .game
        .servers
        .iter()
        .flat_map(|s| &s.ice)
        .find(|p| p.id.name() == "enigma")
        .unwrap();
    assert_eq!(gate.virus, 1);
}

#[test]
fn automatic_trash_names_live_cards_excluding_agendas_and_exhausted_prints() {
    let mut v = setup(Runner, "reboot_neutralizing_agent");
    v["corp"]["discard"] = json!(["scorched_earth"]);
    let mut p = open(v);
    p.opponent = List::from([
        (id("scorched_earth").unwrap(), 1),
        (id("hedge_fund").unwrap(), 2),
        (id("project_atlas").unwrap(), 3),
    ]);
    let uid = p.game.runner.hand[0].uid;
    p.choose(|a| a.kind == "play");
    settle(&mut p, Runner);
    assert!(
        p.game
            .named_cards
            .contains(&(uid, id("hedge_fund").unwrap())),
        "{:?}",
        p.game
            .named_cards
            .iter()
            .map(|(_, id)| id.name())
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_marking_toll_requires_an_extra_click_but_a_flatline_takes_priority() {
    let mut v = setup(Runner, "reboot_armed_intimidation");
    v["runner"]["hand"] = json!(["sure_gamble", "sure_gamble"]);
    v["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"rd","ice":[{"id":"reboot_talent_scout","rezzed":true}]}));
    let mut p = open(v);
    p.opponent = List::from([(id("scorched_earth").unwrap(), 2)]);
    p.game.runner.clicks = 2;
    p.apply(Action::Run("rd".into()));
    settle(&mut p, Runner);
    assert_eq!(p.game.runner.tags, 0);
    p.game.side = Corp;
    p.game.active = Corp;
    p.game.phase = Phase::Response;
    p.choose(|a| a.kind == "score");
    settle(&mut p, Runner);
    assert_eq!(p.game.runner.tags, 3);
}

#[test]
fn grant_the_maximum_free_power_to_friendly_equipment() {
    let mut v = setup(Corp, "reboot_helium_3_deposit");
    v["rig"] = json!([{"id":"plascrete_carapace","counters":{"power":4}}]);
    v["servers"].as_array_mut().unwrap().push(
        json!({"id":"rd","ice":[{"id":"reboot_almenara","rezzed":true,"counters":{"power":1}}]}),
    );
    let mut p = open(v);
    p.choose(|a| a.kind == "score");
    settle(&mut p, Corp);
    assert_eq!(
        p.game
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .next()
            .unwrap()
            .power,
        5
    );
    assert_eq!(p.game.rig[0].power, 4);
}

#[test]
fn paired_tutor_joins_the_fast_advance_operation_to_the_new_agenda() {
    let mut v = setup(Corp, "reboot_the_future_is_now");
    v["corp"]["deck"]
        .as_array_mut()
        .unwrap()
        .extend([json!("project_vitruvius"), json!("biotic_labor")]);
    v["corp"]["credits"] = json!(13);
    let mut p = open(v);
    p.choose(|a| a.kind == "score");
    settle(&mut p, Corp);
    let mut h = p
        .game
        .corp
        .hand
        .iter()
        .map(|p| p.id.name())
        .collect::<Vec<_>>();
    h.sort_unstable();
    assert_eq!(h, ["biotic_labor", "project_vitruvius"]);
    assert!(p.game.selected.is_empty());
    assert!(p.observe().offers.iter().all(|o| !matches!(
        o.interaction,
        Some(trace7_rules::observation::Interaction::Search { .. })
    )));
}

#[test]
fn damage_is_split_across_groups_and_the_runner_avoids_lethal_damage() {
    use trace7_rules::observation::Interaction;
    let mut p = open(setup(Corp, "reboot_psychomagnetic_pulse"));
    p.choose(|a| a.kind == "score");
    let mask = |a: &Offer| match a.interaction {
        Some(Interaction::EffectsGroup(n)) => n,
        _ => panic!("missing split"),
    };
    assert!(matches!(mask(&p.pick()) & 6, 2 | 4));
    p.choose(|a| mask(a) == 7);
    let v = p.observe();
    assert_eq!(v.side, Runner);
    let answer = decide(&v, &Memory::default(), p.context()).unwrap();
    assert_eq!(mask(&v.offers[answer.index]), 8);
    p.apply(p.game.actions()[answer.index].clone());
    settle(&mut p, Runner);
    assert_eq!(p.game.winner, None);
}

#[test]
fn marked_server_tax_uses_the_same_budget_in_forecast_and_at_run_start() {
    let mut p = open(setup(Corp, "reboot_project_oskoreia"));
    p.choose(|a| a.kind == "score");
    p.choose(|a| a.mode.as_deref() == Some("rd") || a.server.as_deref() == Some("rd"));
    settle(&mut p, Corp);
    for credits in [0, 5] {
        p.game.phase = Phase::Action;
        p.game.active = Runner;
        p.game.side = Runner;
        p.game.runner.credits = credits;
        p.game.runner.clicks = 3;
        let v = p.observe();
        let loss = Seat::new(&v, &p.memory, p.context()).server_tolls("rd", credits.into(), 2);
        assert_eq!(loss.clicks, i64::from(credits > 0));
        p.apply(Action::Run("rd".into()));
        settle(&mut p, Runner);
        assert_eq!(i64::from(2 - p.game.runner.clicks), loss.clicks);
        assert_eq!(i64::from(credits - p.game.runner.credits), loss.credits);
    }
}
