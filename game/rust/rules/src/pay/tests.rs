use super::*;
use crate::{
    Event,
    Side::Corp,
    run, runner,
    test_support::{install as put, restore, table},
    view,
};

fn loaded(g: &mut Game, card: &str, n: i16) -> Uid {
    let uid = put(g, card);
    g.piece_mut(uid).unwrap().credits = n;
    uid
}

#[test]
fn run_event_and_publicity_remain_distinct_through_a_saved_payment() {
    let mut g = table();
    g.bad_pub = 2;
    let card = &mut g.runner.hand[0];
    card.id = crate::id("overclock").unwrap();
    let event = card.uid;
    g.apply(Action::Play {
        uid: event,
        cost: 1,
    })
    .unwrap();
    g.apply(Action::Runner(runner::Choice::Run("hq".into())))
        .unwrap();
    let sources = accounts(&g, Purpose::Ordinary)
        .map(|a| (a.source, a.total))
        .collect::<Vec<_>>();
    assert_eq!(
        sources,
        [
            (Source::Run, 2),
            (Source::Card(event), 5),
            (Source::Pool, 11)
        ]
    );
    let mut g = restore(&g);
    debit(&mut g, 4).unwrap();
    assert_eq!(g.runner.credits, 11);
    assert_eq!(g.run.as_ref().unwrap().credits, 0);
    assert_eq!(g.piece(event).unwrap().credits, 3);
    let board = view::view(&g, Corp, &g.actions());
    assert_eq!(board["run"]["credits"], 3);
    assert_eq!(board["runner"]["other"][0]["counters"]["credit"], 3);
    run::finish(&mut g).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.discard[0].credits, 0);
    assert_eq!(ordinary(&g), 11);
}

#[test]
fn stealth_and_trash_costs_keep_their_restrictions() {
    let mut g = table();
    g.runner.credits = 1;
    let program = put(&mut g, "cleaver");
    let hardware = put(&mut g, "endurance");
    let taka = loaded(&mut g, "trickster_taka", 3);
    let mantle = loaded(&mut g, "mantle", 1);
    let toolkit = loaded(&mut g, "penumbral_toolkit", 2);
    let azimat = loaded(&mut g, "azimat", 2);
    assert_eq!(stealth(&g, program), 1);
    assert_eq!(trash(&g), 3);
    g.bad_pub = 1;
    g.apply(Action::Run("hq".into())).unwrap();
    assert_eq!(stealth(&g, program), 6);
    assert_eq!(stealth(&g, hardware), 3);
    assert_eq!(ability(&g, program), 8);
    assert_eq!(trash(&g), 6);
    assert_eq!(ordinary(&g), 4);
    assert!(stealth_pay(&mut g, hardware, 4).is_err());
    assert_eq!(g.piece(mantle).unwrap().credits, 1);
    trash_pay(&mut g, 3).unwrap();
    assert_eq!(g.piece(azimat).unwrap().credits, 0);
    assert_eq!(g.run.as_ref().unwrap().credits, 0);
    stealth_pay(&mut g, hardware, 3).unwrap();
    assert_eq!(g.piece(taka).unwrap().credits, 3);
    assert_eq!(g.piece(mantle).unwrap().credits, 0);
    assert!(g.runner.discard.iter().any(|p| p.uid == toolkit));
    assert_eq!(g.runner.credits, 1);
}

#[test]
fn only_the_resolving_run_event_can_supply_a_trash_budget() {
    let mut g = table();
    g.runner.credits = 0;
    let azimat = loaded(&mut g, "azimat", 2);
    let mut event = g.runner.deck.pop().unwrap();
    let uid = event.uid;
    event.id = crate::id("bahia_bands").unwrap();
    event.credits = 4;
    event.faceup = true;
    g.runner.resolving.push(event);
    g.apply(Action::Run("hq".into())).unwrap();
    assert_eq!(trash(&g), 2);
    g.run.as_mut().unwrap().source = Some(uid);
    assert_eq!(trash(&g), 6);
    assert_eq!(ordinary(&g), 0);
    assert_eq!(ability(&g, azimat), 0);
    trash_pay(&mut g, 4).unwrap();
    assert_eq!(g.piece(azimat).unwrap().credits, 2);
    assert_eq!(g.runner.resolving[0].credits, 0);
}

#[test]
fn assigned_zero_survives_restore_and_cannot_be_replaced_by_later_split() {
    let mut g = table();
    let azimat = loaded(&mut g, "azimat", 2);
    let mantle = loaded(&mut g, "mantle", 1);
    let toolkit = loaded(&mut g, "penumbral_toolkit", 4);
    let uid = put(&mut g, "cleaver");
    g.bad_pub = 1;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("hq".into())).unwrap();
    let pump = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Encounter(Choice::Pump { .. })))
        .unwrap();
    g.apply(pump).unwrap();
    let v = view::view(&g, Runner, &g.actions());
    let accounts = v["funding"]["sources"].as_array().unwrap();
    assert_eq!(accounts.len(), 4);
    assert_eq!(accounts[1]["uid"], g.uid(mantle));
    assert_eq!(accounts[2]["uid"], g.uid(toolkit));
    assert_eq!(accounts[2]["trashOnEmpty"], true);
    let price = g.funding.as_ref().unwrap().cost;
    let parts = [
        ("pool".to_owned(), price),
        (g.uid(toolkit), 0),
        ("run".into(), 0),
        (g.uid(mantle), 0),
    ];
    let choices = g.funding.as_ref().unwrap().plan(&g, 0, &parts).unwrap();
    assert_eq!(choices, [0, 0, 0]);
    g.apply(Action::Funding(0)).unwrap();
    let mut g = restore(&g);
    let funding = g.funding.as_ref().unwrap();
    assert!(funding.plan(&g, 0, &parts).is_err());
    assert_eq!(funding.assigned, [0]);
    assert_eq!(
        view::view(&g, Runner, &g.actions())["funding"]["sources"][0]["assigned"],
        0
    );
    g.apply(Action::Funding(0)).unwrap();
    g.apply(Action::Funding(0)).unwrap();
    assert!(g.funding.is_none());
    assert_eq!(g.runner.credits, 12 - price);
    assert_eq!(g.run.as_ref().unwrap().credits, 1);
    assert_eq!(g.piece(mantle).unwrap().credits, 1);
    assert_eq!(g.piece(azimat).unwrap().credits, 2);
    assert_eq!(ability(&g, uid), 12 - price + 6);
}

#[test]
fn companion_split_spends_only_excess_before_recurring_credits() {
    let mut g = table();
    let taka = loaded(&mut g, "trickster_taka", 4);
    let mantle = loaded(&mut g, "mantle", 1);
    put(&mut g, "cleaver");
    g.apply(Action::Run("hq".into())).unwrap();
    let pump = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Encounter(Choice::Pump { .. })))
        .unwrap();
    for (credits, from_card) in [(4, 2), (3, 1), (2, 1)] {
        let mut game = g.clone();
        game.piece_mut(taka).unwrap().credits = credits;
        game.apply(pump.clone()).unwrap();
        if credits >= 3 {
            game = restore(&game);
            let view = view::view(&game, Runner, &game.actions());
            let sources = &view["funding"]["sources"];
            assert_eq!(sources[0]["suggested"], from_card);
            assert_eq!(sources[1]["suggested"], 2 - from_card);
            game.apply(Action::Funding(from_card)).unwrap();
            if from_card == 1 {
                game.apply(Action::Funding(1)).unwrap();
            }
        }
        assert!(game.funding.is_none());
        assert_eq!(game.piece(taka).unwrap().credits, credits - from_card);
        assert_eq!(game.piece(mantle).unwrap().credits, from_card - 1);
        assert_eq!(game.runner.credits, g.runner.credits);
    }
}

#[test]
fn companion_upkeep_waits_for_runner_turn_end_then_tags_or_trashes() {
    let mut g = table();
    let taka = loaded(&mut g, "trickster_taka", 1);
    runner::notify(&mut g, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    let mut below = g.clone();
    runner::turn_end(&mut below).unwrap();
    below.settle().unwrap();
    assert!(below.prompt.is_none());
    runner::notify(&mut g, Event::Stolen).unwrap();
    g.settle().unwrap();
    assert_eq!(g.piece(taka).unwrap().credits, 3);
    g.active = Corp;
    runner::turn_end(&mut g).unwrap();
    g.settle().unwrap();
    assert!(g.prompt.is_none());
    g.active = Runner;
    runner::turn_end(&mut g).unwrap();
    g.settle().unwrap();
    assert!(
        view::view(&g, Runner, &g.actions())["prompt"]
            .as_str()
            .unwrap()
            .contains("tag")
    );
    let mut decline = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.runner.tags, 1);
    assert!(g.rig.iter().any(|p| p.uid == taka));
    assert_eq!(decline.runner.tags, 0);
    assert!(decline.runner.discard.iter().any(|p| p.uid == taka));
}

fn toll(pool: i16, manual: bool) -> Game {
    let mut g = table();
    run::configure(&mut g, [false; 2]);
    g.manual_funding[Runner as usize] = manual;
    g.runner.credits = pool;
    g.bad_pub = 3;
    put(&mut g, "manegarm_skunkworks");
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..32 {
        if run::early(&g).is_some() {
            g.apply(Action::Encounter(Choice::Pay(5))).unwrap();
            // The Corp gets its response before any payment or split.
            assert_eq!(g.side, Corp);
            assert!(g.funding.is_none());
            assert_eq!(g.runner.credits, pool);
            g.apply(Action::Continue).unwrap();
            return g;
        }
        g.apply(Action::Continue).unwrap();
    }
    panic!("Missing approach");
}

#[test]
fn saved_split_is_private_and_preserves_the_offered_cost_and_sources() {
    let mut g = restore(&toll(4, true));
    assert_eq!(
        g.actions(),
        [Action::Funding(3), Action::Funding(2), Action::Funding(1)]
    );
    assert_eq!(g.runner.credits, 4);
    assert_eq!(g.run.as_ref().unwrap().credits, 3);
    let pending = g.funding.as_ref().unwrap();
    let split = |run, pool| [("pool".to_string(), pool), ("run".to_string(), run)];
    assert!(pending.plan(&g, 1, &split(1, 4)).is_ok());
    assert!(pending.plan(&g, 1, &split(2, 3)).is_err());
    assert!(pending.plan(&g, 1, &split(1, 3)).is_err());
    assert!(pending.plan(&g, 0, &split(0, 5)).is_err());
    assert!(
        pending
            .plan(&g, 1, &[("hidden".into(), 1), ("pool".into(), 4)])
            .is_err()
    );
    let v = view::view(&g, Runner, &g.actions());
    assert_eq!(v["funding"]["sources"][0]["suggested"], 3);
    assert_eq!(v["funding"]["sources"][1]["suggested"], 2);
    assert_eq!(v["actions"][2]["mode"], 1);
    assert!(view::view(&g, Corp, &[])["funding"].is_null());
    assert!(g.apply(Action::Funding(0)).is_err());
    let mut stale = g.clone();
    stale.runner.credits += 1;
    assert!(stale.apply(Action::Funding(1)).is_err());
    assert_eq!(stale.runner.credits, 5);
    assert_eq!(stale.run.unwrap().credits, 3);
    g.apply(Action::Funding(1)).unwrap();
    assert!(g.funding.is_none());
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.run.as_ref().unwrap().credits, 2);
    assert!(g.apply(Action::Funding(1)).is_err());
}

#[test]
fn access_payment_waits_to_spend_the_click_until_the_split_is_confirmed() {
    let mut g = table();
    g.corp.identity.id = crate::id("thule_subsea_safety_below").unwrap();
    g.corp.deck[0].id = crate::id("ontological_dependence").unwrap();
    g.runner.credits = 3;
    g.bad_pub = 1;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("rd".into())).unwrap();
    let steal = Action::Encounter(Choice::Steal);
    for _ in 0..32 {
        if g.actions().contains(&steal) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.apply(steal).unwrap();
    let clicks = g.runner.clicks;
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.clicks, clicks);
    assert_eq!(g.runner.credits, 3);
    let mut g = restore(&g);
    g.apply(Action::Funding(0)).unwrap();
    assert_eq!(
        (g.runner.clicks, g.runner.credits, g.runner.core),
        (clicks - 1, 1, 0)
    );
}

#[test]
fn trash_as_cost_is_reserved_until_the_selected_credits_are_paid() {
    let mut g = table();
    let ice = put(&mut g, "tithe");
    let crew = put(&mut g, "arruaceiras_crew");
    g.bad_pub = 2;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..32 {
        if g.run.as_ref().unwrap().phase == run::Window::EncounterIce {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.apply(Action::Ability {
        uid: crew,
        index: 0,
    })
    .unwrap();
    g.apply(Action::Ability {
        uid: crew,
        index: 1,
    })
    .unwrap();
    assert!(g.rig.iter().any(|p| p.uid == crew));
    assert_eq!(g.runner.credits, 12);
    let mut g = restore(&g);
    g.apply(Action::Funding(1)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == crew));
    assert!(g.corp.discard.iter().any(|p| p.uid == ice));
    assert_eq!(g.runner.credits, 11);
}

#[test]
fn automatic_and_forced_splits_spend_expiring_money_first() {
    for (pool, manual) in [(4, false), (2, true)] {
        let g = toll(pool, manual);
        assert!(g.funding.is_none());
        assert_eq!(g.runner.credits, pool - 2);
        assert_eq!(g.run.as_ref().unwrap().credits, 0);
    }
}

#[test]
fn missed_companion_reward_is_private_and_consumed_once_per_payment_or_install() {
    let mut g = table();
    let console = put(&mut g, "keiko");
    let companion = loaded(&mut g, "trickster_taka", 2);
    loaded(&mut g, "mantle", 2);
    put(&mut g, "cleaver");
    g.apply(Action::Run("hq".into())).unwrap();
    let pump = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Encounter(Choice::Pump { .. })))
        .unwrap();
    let initial = g.runner.credits;
    g.apply(pump).unwrap();
    let mut g = restore(&g);
    let view = view::view(&g, Runner, &g.actions());
    assert_eq!(view["funding"]["sources"][0]["rewards"][0], "keiko");
    assert!(view::view(&g, Corp, &g.actions())["funding"].is_null());
    g.apply(Action::Funding(2)).unwrap();
    assert_eq!(g.runner.credits, initial + 1);
    assert_eq!(g.piece(companion).unwrap().credits, 0);
    assert_eq!(g.piece(console).unwrap().used, Some(g.serial));
}

#[test]
fn a_success_only_companion_cannot_use_its_own_credits_for_upkeep() {
    let mut g = table();
    let uid = loaded(&mut g, "fencer_fueno", 3);
    g.runner.credits = 0;
    let mut end = g.clone();
    g.apply(Action::Run("hq".into())).unwrap();
    assert_eq!(ordinary(&g), 0);
    g.run.as_mut().unwrap().successful = true;
    let mut g = restore(&g);
    debit(&mut g, 2).unwrap();
    assert_eq!(g.piece(uid).unwrap().credits, 1);

    runner::turn_end(&mut end).unwrap();
    end.settle().unwrap();
    assert!(end.runner.discard.iter().any(|p| p.uid == uid));
    assert!(end.prompt.is_none());
}

#[test]
fn companion_accounts_observe_the_payment_purpose_and_forced_end_of_turn_cost() {
    let mut g = table();
    let maemi = loaded(&mut g, "mystic_maemi", 2);
    let poemu = loaded(&mut g, "paladin_poemu", 3);
    g.runner.credits = 0;
    assert_eq!(ordinary(&g), 0);
    assert_eq!(install(&g, crate::id("cleaver").unwrap()), 3);
    assert_eq!(install(&g, crate::id("professional_contacts").unwrap()), 0);
    assert_eq!(event(&g), 2);
    event_pay(&mut g, 1).unwrap();
    assert_eq!(g.piece(maemi).unwrap().credits, 1);

    runner::turn_end(&mut g).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Pick(maemi)))
        .unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == maemi));
    assert!(g.rig.iter().any(|p| p.uid == poemu));
}
