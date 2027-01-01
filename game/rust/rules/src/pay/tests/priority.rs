//! Suggested funding respects spend restrictions, deferred triggers and
//! one-shot rewards. Explicit allocations still use the same payment plan.
use super::*;
use serde_json::{Value, json};

fn attack(g: &mut Game, extra: i16) {
    g.apply(Action::Run("hq".into())).unwrap();
    g.run.as_mut().unwrap().credits = extra;
}
fn funds(g: &Game) -> Value {
    let display = view::view(g, Runner, &g.actions());
    assert!(display["funding"].is_object(), "{:?}", g.actions());
    display["funding"].clone()
}
fn credit(g: &Game, source: Uid) -> i16 {
    g.piece(source).unwrap().credits
}
fn power(g: &Game, source: Uid) -> i16 {
    g.piece(source).unwrap().power
}

#[test]
fn narrower_balances_win_without_reordering_or_reassigning_the_quote() {
    let mut g = table();
    loaded(&mut g, "prepaid_voicepad", 1);
    loaded(&mut g, "public_terminal", 1);
    let event = accounts(&g, Purpose::PlayRunEvent).collect::<Vec<_>>();
    assert_eq!(
        suggest(&g, Purpose::PlayRunEvent, &event, &[], 1).0,
        [0, 1, 0]
    );
    assert_eq!(
        suggest(
            &g,
            Purpose::PlayEvent,
            &accounts(&g, Purpose::PlayEvent).collect::<Vec<_>>(),
            &[],
            1
        )
        .0,
        [1, 0]
    );

    let mut g = table();
    let mantle = loaded(&mut g, "mantle", 1);
    let cloak = loaded(&mut g, "cloak", 1);
    let lockpick = loaded(&mut g, "lockpick", 1);
    let decoder = put(&mut g, "unity");
    attack(&mut g, 0);
    let purpose = Purpose::Stealth(decoder);
    let offer = accounts(&g, purpose).collect::<Vec<_>>();
    assert_eq!(suggest(&g, purpose, &offer, &[], 2).0, [0, 1, 1]);
    assert_eq!(suggest(&g, purpose, &offer, &[1], 1).0, [0, 1]);
    stealth_pay(&mut g, decoder, 1).unwrap();
    assert_eq!(
        [credit(&g, mantle), credit(&g, cloak), credit(&g, lockpick)],
        [1, 1, 0]
    );
}

#[test]
fn a_hosted_only_balance_wins_unless_spending_it_costs_the_program() {
    for (host, expected) in [("omni_drive", [0, 1, 0]), ("flame_out", [1, 0, 0])] {
        let mut g = table();
        loaded(&mut g, "multithreader", 2);
        let source = loaded(&mut g, host, 2);
        let program = put(&mut g, "unity");
        g.piece_mut(program).unwrap().host = Some(source);
        let purpose = Purpose::Ability(program);
        let offer = accounts(&g, purpose).collect::<Vec<_>>();
        assert_eq!(suggest(&g, purpose, &offer, &[], 1).0, expected, "{host}");
    }
}

#[test]
fn a_rez_response_waits_for_a_split_before_trashing_its_source() {
    let mut g = table();
    let contact = put(&mut g, "councilman");
    let target = put(&mut g, "pad_campaign");
    let initiator = loaded(&mut g, "debbie_downtown_moreira", 3);
    let central = loaded(&mut g, "cezve", 2);
    attack(&mut g, 0);
    g.run.as_mut().unwrap().source = Some(initiator);
    g.ask(Runner, Runner, contact, Effect::OfferDerezLock(target))
        .unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.funding.as_ref().unwrap().suggested(&g), [0, 2, 0]);
    assert!(g.piece(target).unwrap().rezzed);
    assert!(g.rig.iter().any(|p| p.uid == contact));
    let mut g = restore(&g);
    g.apply(Action::Funding(2)).unwrap();
    assert!(!g.piece(target).unwrap().rezzed);
    assert!(g.runner.discard.iter().any(|p| p.uid == contact));
    assert_eq!([credit(&g, initiator), credit(&g, central)], [1, 2]);
}

#[test]
fn a_paid_derez_quotes_the_ice_before_resolving_the_target() {
    let mut g = table();
    g.manual_funding[Runner as usize] = true;
    let switch = put(&mut g, "rubicon_switch");
    let mantle = loaded(&mut g, "mantle", 1);
    let ice = put(&mut g, "ice_wall");
    g.runner_state.this_turn.rezzed_ice.record(ice);
    g.apply(Action::Ability {
        uid: switch,
        index: 0,
    })
    .unwrap();
    g.apply(Action::Runner(runner::Choice::Pick(ice))).unwrap();
    assert!(g.piece(ice).unwrap().rezzed);
    assert_eq!(g.funding.as_ref().unwrap().cost, 1);
    let mut g = restore(&g);
    g.apply(Action::Funding(0)).unwrap();
    assert!(!g.piece(ice).unwrap().rezzed);
    assert_eq!(credit(&g, mantle), 1);
}

#[test]
fn a_runner_amount_for_a_corp_effect_reserves_the_split_before_shuffling() {
    let mut g = table();
    let root = put(&mut g, "alexa_belsky");
    let initiator = loaded(&mut g, "debbie_downtown_moreira", 3);
    let central = loaded(&mut g, "cezve", 2);
    attack(&mut g, 0);
    g.run.as_mut().unwrap().source = Some(initiator);
    let hand = g.corp.hand.len();
    let pool = g.runner.credits;
    crate::corp_extra::orders::choose_amount(&mut g, root).unwrap();
    g.apply(Action::CorpChoice(
        crate::corp_extra::orders::Choice::Amount(2),
    ))
    .unwrap();
    assert_eq!(g.funding.as_ref().unwrap().suggested(&g), [0, 2, 0]);
    assert_eq!(g.corp.hand.len(), hand);
    let mut g = restore(&g);
    g.apply(Action::Funding(2)).unwrap();
    assert_eq!(g.corp.hand.len(), 1);
    assert_eq!([credit(&g, initiator), credit(&g, central)], [1, 2]);
    assert_eq!(g.runner.credits, pool);
}

#[test]
fn local_advancement_credits_precede_general_build_credits() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    let root = loaded(&mut g, "the_root", 3);
    let simone = loaded(&mut g, "simone_diego", 2);
    let ice = put(&mut g, "pharos");
    g.apply(Action::Advance(ice)).unwrap();
    assert_eq!([credit(&g, root), credit(&g, simone)], [3, 1]);
}

fn install(g: &mut Game, name: &str) -> Uid {
    g.phase = crate::Phase::Action;
    g.side = Runner;
    let p = &mut g.runner.hand[0];
    p.id = crate::id(name).unwrap();
    let uid = p.uid;
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Install{uid:u,..} if *u==uid))
        .unwrap_or_else(|| panic!("{name}: {:?}", g.actions()));
    g.apply(action).unwrap();
    uid
}
fn verify_install(g: &Game, split: [i16; 2]) {
    let f = funds(g);
    let sources = f["sources"].as_array().unwrap();
    assert!(
        sources
            .iter()
            .all(|s| s.get("rewards").is_none() && s.get("forfeitsReward").is_none())
    );
    assert_eq!(g.funding.as_ref().unwrap().suggested(g), split);
}

// paymentPriority:11
#[test]
fn preserve_stealth_then_ask_before_choosing_between_run_and_ability_credits() {
    let mut g = table();
    let penrose = put(&mut g, "penrose");
    let toolkit = loaded(&mut g, "penumbral_toolkit", 4);
    let mantle = loaded(&mut g, "mantle", 1);
    let cezve = loaded(&mut g, "cezve", 2);
    put(&mut g, "whitespace");
    attack(&mut g, 1);
    while g.window() != Some("encounter-ice") {
        g.apply(Action::Continue).unwrap();
    }
    let pool = g.runner.credits;
    ability_balance(&mut g, penrose, 4).unwrap();
    assert!(g.funding.is_some());
    while let Some(p) = &g.funding {
        let n = p.suggested(&g)[0];
        g.apply(Action::Funding(n)).unwrap();
    }
    assert_eq!(
        [
            g.run.as_ref().unwrap().credits,
            credit(&g, cezve),
            g.runner.credits
        ],
        [0, 0, pool - 1]
    );
    assert_eq!([credit(&g, mantle), credit(&g, toolkit)], [1, 4]);
    let pump = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Encounter(Choice::Pump{uid,..}) if *uid==penrose))
        .unwrap_or_else(|| panic!("{:?}", g.actions()));
    g.apply(pump).unwrap();
    assert_eq!(g.funding.as_ref().unwrap().suggested(&g), [0, 1]);
    g.apply(Action::Funding(0)).unwrap();
    assert!(g.funding.is_none());
    assert_eq!(
        [credit(&g, mantle), credit(&g, toolkit), g.runner.credits],
        [0, 4, pool - 1]
    );
    for seat in [Corp, Runner] {
        let board = view::view(&g, seat, &[]);
        let banks: Vec<_> = board["rig"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["stealthCredit"] == true)
            .map(|p| (p["id"].as_str().unwrap(), p["recurringCredit"] == true))
            .collect();
        assert_eq!(banks, [("penumbral_toolkit", false), ("mantle", true)]);
    }
}

#[test]
fn redirect_forecast_uses_the_same_source_and_restrictions_as_payment() {
    let mut g = table();
    let baker = put(&mut g, "baker");
    loaded(&mut g, "lockpick", 1);
    let mantle = loaded(&mut g, "mantle", 0);
    let forecast = |g: &Game| {
        let board = g.observe(Runner, &g.actions()).unwrap();
        let source = board.rig.iter().find(|p| p.uid == g.uid(baker)).unwrap();
        let funding = source.redirect_funding;
        (funding.now, funding.after_refresh)
    };
    // Lockpick can fund a decoder, not this program. Mantle refills next turn.
    assert_eq!(forecast(&g), (false, true));
    g.piece_mut(mantle).unwrap().credits = 1;
    g.runner_state.muted.push((mantle, g.serial));
    assert_eq!(forecast(&g), (false, false));
    let board = view::view(&g, Corp, &[]);
    assert!(
        board["rig"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == "mantle"
                && p["stealthCredit"] == true
                && p["recurringCredit"] == true)
    );
    g.runner_state.muted.clear();
    g.piece_mut(mantle).unwrap().faceup = false;
    assert_eq!(forecast(&g), (false, false));
    g.piece_mut(mantle).unwrap().faceup = true;
    assert_eq!(forecast(&g), (true, true));
    assert_eq!(stealth(&g, baker), 1);
}

// paymentPriority:32
#[test]
fn without_a_stealth_cost_touchstone_pays_first() {
    let mut g = table();
    let stone = loaded(&mut g, "touchstone", 7);
    let target = put(&mut g, "lobisomem");
    g.runner.credits = 9;
    attack(&mut g, 0);
    for amount in [5, 2] {
        ability_balance(&mut g, target, amount).unwrap();
        assert!(g.funding.is_none());
    }
    assert_eq!([credit(&g, stone), g.runner.credits], [0, 9]);
}

// paymentPriority:42
#[test]
fn the_runner_can_trade_a_run_credit_for_stealth_until_the_split_is_forced() {
    let mut g = table();
    let stone = loaded(&mut g, "touchstone", 2);
    let target = put(&mut g, "penrose");
    g.runner.credits = 0;
    attack(&mut g, 1);
    ability_balance(&mut g, target, 1).unwrap();
    assert_eq!(g.funding.as_ref().unwrap().suggested(&g), [1, 0]);
    g.apply(Action::Funding(0)).unwrap();
    assert_eq!([g.run.as_ref().unwrap().credits, credit(&g, stone)], [1, 1]);
    ability_balance(&mut g, target, 2).unwrap();
    assert!(g.funding.is_none());
    assert_eq!([g.run.as_ref().unwrap().credits, credit(&g, stone)], [0, 0]);
}

// paymentPriority:76
#[test]
fn an_avoidable_grid_warning_appears_only_while_rezzed_and_unused() {
    let mut g = table();
    let grid = put(&mut g, "shackleton_grid");
    g.piece_mut(grid).unwrap().rezzed = false;
    let toolkit = loaded(&mut g, "penumbral_toolkit", 4);
    let twin = put(&mut g, "the_twinning");
    g.runner.hand.truncate(4);
    attack(&mut g, 1);
    for rezzed in [false, true] {
        if rezzed {
            g.rez(grid, 0).unwrap();
            g.settle().unwrap();
        }
        mandatory(&mut g, 1).unwrap();
        let f = funds(&g);
        assert_eq!(f["warning"].as_str(), rezzed.then_some("shackleton_grid"));
        let sources = f["sources"].as_array().unwrap();
        let money = sources.iter().find(|s| s["uid"] == g.uid(toolkit)).unwrap();
        assert_eq!(money["rewards"], json!(["the_twinning"]));
        let suggestion = sources.iter().find(|s| s["suggested"] == 1).unwrap();
        assert_eq!(suggestion["kind"], if rezzed { "pool" } else { "run" });
        g.apply(Action::Funding(1)).unwrap();
        while g.actions().contains(&Action::Answer(true)) {
            g.apply(Action::Answer(true)).unwrap();
        }
    }
    assert_eq!(power(&g, twin), 1);
    assert!(g.runner.hand.is_empty());
    mandatory(&mut g, 1).unwrap();
    assert!(g.funding.is_none());
    assert_eq!(credit(&g, toolkit), 2);
}

// paymentPriority:100
#[test]
fn two_accounts_reward_different_abilities_but_the_same_twinning_once() {
    let mut g = table();
    let _taka = loaded(&mut g, "trickster_taka", 1);
    put(&mut g, "keiko");
    let back = put(&mut g, "the_back");
    loaded(&mut g, "touchstone", 1);
    let target = put(&mut g, "unity");
    let twin = put(&mut g, "the_twinning");
    let pool = g.runner.credits;
    attack(&mut g, 0);
    ability_balance(&mut g, target, 2).unwrap();
    let f = funds(&g);
    let sources = f["sources"].as_array().unwrap();
    assert_eq!(sources[0]["rewards"], json!(["keiko", "the_twinning"]));
    assert_eq!(sources[1]["rewards"], json!(["the_back", "the_twinning"]));
    assert!(sources[2].get("rewards").is_none());
    assert_eq!(g.funding.as_ref().unwrap().suggested(&g), [0, 0, 2]);
    for _ in 0..2 {
        g.apply(Action::Funding(1)).unwrap();
    }
    while g.actions().len() > 1 && !g.actions().contains(&Action::Continue) {
        g.apply(g.actions()[0].clone()).unwrap();
    }
    assert_eq!(g.runner.credits, pool + 1);
    assert_eq!(power(&g, back), 1);
    assert_eq!(power(&g, twin), 1);
}

// paymentPriority:123
#[test]
fn deciding_whether_to_spend_from_an_installed_source_before_installing_the_reward() {
    for amount in [0, 1] {
        let mut g = table();
        let poemu = loaded(&mut g, "paladin_poemu", 2);
        let twin = install(&mut g, "the_twinning");
        verify_install(&g, [2, 1]);
        g.apply(Action::Funding(amount)).unwrap();
        assert_eq!(credit(&g, poemu), 2 - amount);
        assert_eq!(power(&g, twin), 0);
        install(&mut g, "buzzsaw");
        assert!(g.funding.is_none());
        assert_eq!(power(&g, twin), 1 - amount);
    }
}

// paymentPriority:139
#[test]
fn a_spent_or_unavoidable_install_reward_needs_no_consent() {
    for spent in [false, true] {
        let mut g = table();
        let poemu = loaded(&mut g, "paladin_poemu", 2);
        g.runner_state.this_turn.installed_spend = spent;
        if !spent {
            g.runner.credits = 2;
        }
        install(&mut g, "the_twinning");
        assert!(g.funding.is_none());
        assert_eq!(credit(&g, poemu), 0);
    }
}

// paymentPriority:150
#[test]
fn another_installed_source_can_preserve_a_companion_reward() {
    let mut g = table();
    let poemu = loaded(&mut g, "paladin_poemu", 1);
    let art = loaded(&mut g, "urban_art_vernissage", 5);
    g.runner.credits = 0;
    install(&mut g, "keiko");
    verify_install(&g, [1, 2]);
    g.apply(Action::Funding(0)).unwrap();
    assert_eq!([credit(&g, poemu), credit(&g, art)], [1, 2]);
}

// paymentPriority:188
#[test]
fn open_market_recommends_sparing_the_last_credit_and_allows_emptying() {
    for empty in [false, true] {
        let mut g = table();
        let market = loaded(&mut g, "open_market", 5);
        let pool = g.runner.credits;
        install(&mut g, "red_team");
        assert_eq!(g.funding.as_ref().unwrap().suggested(&g), [4, 1]);
        assert_eq!(funds(&g)["sources"][0]["trashOnEmpty"], true);
        g.apply(Action::Funding(if empty { 5 } else { 4 })).unwrap();
        assert_eq!(g.rig.iter().any(|p| p.uid == market), !empty);
        assert_eq!(g.runner.discard.iter().any(|p| p.uid == market), empty);
        assert_eq!(g.runner.credits, if empty { pool } else { pool - 1 });
    }
}

// paymentPriority:203
#[test]
fn companion_upkeep_stays_optional_and_preserves_applicable_stealth() {
    for name in ["penrose", "unity"] {
        let mut g = table();
        let taka = loaded(&mut g, "trickster_taka", 3);
        let target = put(&mut g, name);
        attack(&mut g, 0);
        ability_balance(&mut g, target, 2).unwrap();
        assert_eq!(
            g.funding.as_ref().unwrap().suggested(&g),
            if name == "penrose" { [1, 1] } else { [2, 0] }
        );
        g.apply(Action::Funding(1)).unwrap();
        assert_eq!(credit(&g, taka), 2);
        g.run = None;
        g.phase = crate::Phase::Action;
        runner::turn_end(&mut g).unwrap();
        g.settle().unwrap();
        assert!(g.rig.iter().any(|p| p.uid == taka));
        assert_eq!(g.runner.tags, 0);
    }
}

#[test]
fn only_a_stealth_run_event_can_fund_a_stealth_pump_after_restore() {
    for name in ["aircheck", "overclock"] {
        let mut g = table();
        g.bad_pub = 1;
        let ice = put(&mut g, "enigma");
        let breaker = put(&mut g, "penrose");
        let event = crate::id(name).unwrap();
        g.runner.hand[0].id = event;
        let source = g.runner.hand[0].uid;
        g.apply(Action::Play {
            uid: source,
            cost: event.card().cost.unwrap(),
        })
        .unwrap();
        g.apply(Action::Runner(runner::Choice::Run("hq".into())))
            .unwrap();
        for _ in 0..12 {
            if g.run.as_ref().unwrap().phase == run::Window::EncounterIce {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        let encounter = g.run.as_ref().unwrap();
        assert_eq!(encounter.phase, run::Window::EncounterIce);
        assert_eq!(encounter.ice, Some(ice));
        assert_eq!(encounter.credits, 1);
        let pump = Action::Encounter(Choice::Pump {
            uid: breaker,
            cost: 1,
            amount: 3,
        });
        let budget = if name == "overclock" { 6 } else { 5 };
        let menu = g.actions();
        for seat in [Corp, Runner] {
            let board = view::view(&g, seat, &[]);
            let bank = board["runner"]["other"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["id"] == name)
                .unwrap();
            assert_eq!(bank.get("stealthCredit").is_some(), name == "aircheck");
            assert!(bank.get("recurringCredit").is_none());
        }
        assert_eq!(
            g.observe(Runner, &menu).unwrap().run.unwrap().credits,
            budget
        );
        assert_eq!(view::view(&g, Runner, &menu)["run"]["credits"], budget);
        if name == "overclock" {
            assert!(ordinary(&g) >= 6);
            assert_eq!(stealth(&g, breaker), 0);
            assert!(!g.actions().contains(&pump));
            continue;
        }
        assert_eq!(stealth(&g, breaker), 4);
        assert!(g.actions().contains(&pump));
        let mantle = loaded(&mut g, "mantle", 1);
        let pool = g.runner.credits;
        let strength = run::strength(&g, breaker).unwrap();
        g.manual_funding[Runner as usize] = true;
        g.apply(pump).unwrap();
        let bill = g.funding.as_ref().unwrap();
        assert_eq!(bill.kind(), FundingKind::Stealth);
        assert_eq!(bill.sources.len(), 2);
        assert_eq!(bill.sources[0].source, Source::Card(source));
        assert_eq!(bill.sources[1].source, Source::Card(mantle));
        assert!(bill.sources.iter().all(|a| a.stealth));
        for from_event in [0, 1] {
            let mut next = restore(&g);
            next.apply(Action::Funding(from_event)).unwrap();
            assert_eq!(credit(&next, source), 4 - from_event);
            assert_eq!(credit(&next, mantle), from_event);
            assert_eq!(next.runner.credits, pool);
            assert_eq!(next.run.as_ref().unwrap().credits, 1);
            assert!(next.run.as_ref().unwrap().run_effects().spent_stealth);
            assert_eq!(next.runner_state.this_turn.installed_spend, from_event == 0);
            assert_eq!(run::strength(&next, breaker), Some(strength + 3));
        }
    }
}

// paymentPriority:62
#[test]
fn expiring_event_credits_pay_trash_first_but_do_not_explain_a_stealth_shortfall() {
    let mut g = table();
    let toolkit = loaded(&mut g, "penumbral_toolkit", 4);
    g.corp.hand.truncate(1);
    g.corp.hand[0].id = crate::id("regolith_mining_license").unwrap();
    let target = g.corp.hand[0].uid;
    let event = crate::id("aircheck").unwrap();
    g.runner.hand[0].id = event;
    let grip = view::view(&g, Runner, &[]);
    let handle = g.handle(&g.runner.hand[0]);
    let card = grip["runner"]["hand"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["uid"] == handle)
        .unwrap();
    assert_eq!(card["id"], "aircheck");
    assert!(card.get("stealthCredit").is_none());
    let pool = g.runner.credits;
    g.apply(Action::Play {
        uid: g.runner.hand[0].uid,
        cost: 1,
    })
    .unwrap();
    for position in [&g, &restore(&g)] {
        let runner = view::view(position, Runner, &position.actions());
        let focus = &runner["focus"];
        assert_eq!(focus["id"], "aircheck");
        assert_eq!(focus["otherZone"], "resolving");
        assert_eq!(focus["stealthCredit"], true);
        assert!(
            runner["runner"]["other"]
                .as_array()
                .unwrap()
                .contains(focus)
        );
        assert!(view::view(position, Corp, &[]).get("focus").is_none());
    }
    g.apply(Action::Runner(runner::Choice::Run("hq".into())))
        .unwrap();
    for _ in 0..24 {
        if g.accessed_card() == Some(target) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.accessed_card(), Some(target));
    let corp = view::view(&g, Corp, &[]);
    assert!(
        corp["runner"]["other"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == "aircheck" && p["stealthCredit"] == true)
    );
    assert_eq!(trash(&g), 8);
    let ordinary = shortfall(&g, Purpose::Trash, 9).unwrap();
    assert_eq!((ordinary.available, ordinary.pool_lock), (8, Some(event)));
    assert!(shortfall(&g, Purpose::Trash, 8).is_none());
    assert_eq!(
        shortfall(&g, Purpose::Stealth(toolkit), 9)
            .unwrap()
            .pool_lock,
        None
    );
    let trash = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Encounter(Choice::Trash(_))))
        .unwrap();
    g.apply(trash).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == target));
    assert_eq!(g.runner.credits, pool - 1);
    assert_eq!(credit(&g, toolkit), 4);
}
