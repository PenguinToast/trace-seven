//! Follow the Runner's actual orders from the paid abilities, breach
//! replacements, and run selectors in tests/ai/creditDenial.test.ts.
use super::*;
use trace7_rules::Side::Corp;

fn position(setup: Value, list: &[(&str, u16)]) -> Pilot {
    let mut p = access_position(setup);
    p.opponent = list.iter().map(|&(s, n)| (id(s).unwrap(), n)).collect();
    p
}

fn price(p: &Pilot, card: &str) -> i64 {
    let v = p.observe();
    let seat = crate::Seat::new(&v, &p.memory, p.context());
    let offer = v
        .offers
        .iter()
        .find(|a| a.kind == "play" && a.id == Some(id(card).unwrap()))
        .unwrap();
    seat.menu_score(offer)
}
fn transfer_forecast(p: &Pilot, card: &str) -> alternatives::Arrival {
    let v = p.observe();
    let memory = p.memory.observed(&v);
    let seat = Seat::new(&v, &memory, p.context());
    let event = v
        .offers
        .iter()
        .find(|a| a.kind == "play" && a.id == id(card).ok())
        .unwrap();
    let mut arrival = None;
    seat.quote_offer(
        event,
        "hq",
        0,
        crate::runner::Launch::Now,
        Some(&mut arrival),
    );
    arrival.unwrap()
}

fn play(p: &mut Pilot, card: &str) {
    p.choose(|a| a.kind == "play" && a.id == Some(id(card).unwrap()));
    settle(p);
}

#[test]
fn saving_the_fourth_credit_exposes_the_pool_only_after_a_success() {
    let p = position(
        json!({"runner":{"credits":5}, "corp":{"hand":["hedge_fund"]}}),
        &[("economic_warfare", 3), ("hedge_fund", 1)],
    );
    let mut v = p.observe();
    v.runner.clicks = 0;
    let prices = |v: &Observation| {
        let seat = Seat::new(v, &p.memory, p.context());
        [seat.cash_price(5, 1), seat.cash_price(4, 1)]
    };
    let safe = prices(&v);
    v.runner.successful_run = true;
    let exposed = prices(&v);
    assert_eq!(safe[0], exposed[0]);
    assert!(safe[1] > exposed[1]);
}

#[test]
fn replace_an_empty_archives_visit_with_a_discounted_heap_install() {
    let mut p = position(
        json!({
            "clicks":2,"runner":{"credits":8,"hand":["privileged_access","mimic","mimic"],"discard":["daily_casts"]}
        }),
        &[("hedge_fund", 8)],
    );
    assert!(price(&p, "privileged_access") > 400);
    assert_eq!(p.step().id, id("privileged_access").ok());
    settle(&mut p);
    assert!(
        p.game
            .rig
            .iter()
            .any(|p| Some(p.id) == id("daily_casts").ok())
    );
    assert_eq!(p.game.runner.tags, 1);
}

#[test]
fn privileged_access_prices_a_program_only_at_threat_three() {
    let p = position(
        json!({
            "clicks":2,
            "runner":{"credits":8,"hand":["privileged_access","mimic","mimic"],"discard":["cleaver"]},
            "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]
        }),
        &[("hedge_fund", 8)],
    );
    let source = id("privileged_access").unwrap();
    let mut v = p.observe();
    for (runner, corp, useful) in [(2, 2, false), (3, 2, true), (2, 3, true)] {
        v.runner.points = runner;
        v.corp.points = corp;
        let seat = Seat::new(&v, &p.memory, p.context());
        let bid = seat.tagged_recovery(source, 8, 1, 3).unwrap();
        assert_eq!(bid > 0, useful, "{runner} / {corp}: {bid}");
    }
}

// creditDenial:9
#[test]
fn a_viper_trace_draws_down_the_credits_that_siphon_could_take() {
    for protected in [false, true] {
        let p = position(
            json!({
                "corp":{"identity":"weyland_consortium_building_a_better_world","credits":5},
                "runner":{"identity":"kate_mac_mccaffrey_digital_tinker","credits":12,"hand":["account_siphon","surfer","surfer","surfer"]},
                "rig":if protected {vec!["gordian_blade"]} else {vec![]},
                "servers":[{"id":"hq","ice":[{"id":"viper","rezzed":true}]}]
            }),
            &[("viper", 1), ("project_atlas", 3)],
        );
        let score = price(&p, "account_siphon");
        if protected {
            assert!(score > 0, "{score}");
        } else {
            assert!(score < 0, "{score}");
        }
    }
}

#[test]
fn attach_a_single_break_to_the_one_live_stop() {
    let mut p = position(
        json!({
            "clicks":2,"runner":{"credits":7,"hand":["slap_vandal","mimic","mimic"]},
            "servers":[{"id":"remote1","ice":["ice_wall"],"root":[{"id":"project_beale","counters":{"advancement":2}}]}]
        }),
        &[("ice_wall", 1), ("project_beale", 2)],
    );
    let target = p.game.server("remote1").unwrap().ice[0].uid;
    assert_eq!(p.step().id, id("slap_vandal").ok());
    settle(&mut p);
    assert!(p.game.rig.iter().any(|p| p.host == Some(target)));
    p.step();
    settle(&mut p);
    assert_eq!(p.game.runner.points, 2);
}

// creditDenial:27
#[test]
fn knight_makes_the_locked_central_reachable_then_stays_on_the_ice() {
    let mut p = position(
        json!({
            "runner":{"identity":"reina_roja_freedom_fighter"},
            "rig":["knight","corroder"],"servers":[
                {"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]},
                {"id":"rd","ice":[{"id":"tollbooth","rezzed":true}]}
            ]
        }),
        &[("tollbooth", 2), ("ice_wall", 2)],
    );
    let knight = p.game.rig[0].uid;
    let target = p.game.server("rd").unwrap().ice[0].uid;
    let handle = p.game.uid(knight);
    assert_eq!(p.step().card, Some(handle.clone()));
    settle(&mut p);
    assert_eq!(p.game.piece(knight).unwrap().host, Some(target));
    assert_ne!(p.pick().card, Some(handle));
}

// creditDenial:44
#[test]
fn rook_taxes_each_layer_of_the_deeper_server_while_xanadu_applies_everywhere() {
    let mut p = position(
        json!({
            "rig":["rook","xanadu"],"servers":[
                {"id":"hq","ice":[{"id":"ice_wall","rezzed":false}]},
                {"id":"rd","ice":[{"id":"enigma","rezzed":false},{"id":"ice_wall","rezzed":false}]}
            ]
        }),
        &[("ice_wall", 2), ("enigma", 1)],
    );
    let rook = p.game.rig[0].uid;
    p.choose(|a| a.kind == "ability" && a.id == Some(id("rook").unwrap()));
    settle(&mut p);
    let host = p.game.piece(rook).unwrap().host.unwrap();
    assert!(
        p.game
            .server("rd")
            .unwrap()
            .ice
            .iter()
            .any(|p| p.uid == host)
    );
    p.game.side = Corp;
    p.game.active = Corp;
    let v = p.observe();
    for (site, fee) in [("hq", 2), ("rd", 4)] {
        let wall = v
            .servers
            .iter()
            .find(|s| s.id == site)
            .unwrap()
            .ice
            .iter()
            .find(|p| p.id == Some(id("ice_wall").unwrap()))
            .unwrap();
        assert_eq!(wall.rez_cost, Some(fee), "{site}");
    }
}

#[test]
fn the_same_hq_transfer_can_buy_a_second_attack_only_if_the_rez_is_out_of_reach() {
    let event = "diversion_of_funds";
    let mut bids = Vec::new();
    for credits in [5, 6] {
        let mut p = position(
            json!({
                "clicks": 3,
                "corp":{"credits":credits,"hand":["hedge_fund"],"deck":["project_atlas","project_atlas","project_atlas","hedge_fund"]},
                "runner":{"credits":8,"hand":[event]},
                "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":false}]}]
            }),
            &[("ice_wall", 1), ("hedge_fund", 2), ("project_atlas", 3)],
        );
        p.game.corp.deck.truncate(4);
        p.own = serde_json::from_value(json!({"diversion_of_funds":1,"sure_gamble":8})).unwrap();
        let view = p.observe();
        p.memory.knowledge.observe(&view, ARCHITECT, true);
        p.memory.knowledge.remember_public(&[], &["hedge_fund"]);
        let s = Seat::new(&view, &p.memory, p.context());
        let i = view
            .offers
            .iter()
            .position(|a| a.id == id(event).ok())
            .unwrap();
        let visit = transfer_forecast(&p, event);
        assert_eq!((visit.wallet.corp, visit.wallet.clicks), (credits - 5, 1));
        bids.push(s.runner_forecast(i, 0., None, true));
        if credits == 5 {
            let first = p.step();
            assert_eq!(
                first.id,
                id(event).ok(),
                "{bids:?} {} {:?}",
                first.kind,
                first.server
            );
            settle(&mut p);
            assert_eq!(p.game.corp.credits, 0);
            assert_eq!(p.step().server.as_deref(), Some("rd"));
            settle(&mut p);
            assert_eq!(p.game.runner.points, 2);
        }
    }
    assert!(bids[0] > bids[1], "{bids:?}");
}

// creditDenial:59
#[test]
fn draining_the_bank_reserves_a_clear_tag_click_and_a_follow_up() {
    for (cash, bad_pub, take) in [
        (4, 0, false),
        (7, 0, false),
        (14, 0, true),
        (7, 4, true),
        (4, 6, false),
    ] {
        let mut p = position(
            json!({
                "corp":{"credits":6,"hand":["hedge_fund"]},
                "runner":{"credits":cash,"hand":["vamp"]},
                "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":false}]}]
            }),
            &[("ice_wall", 1)],
        );
        p.game.bad_pub = bad_pub;
        let visit = transfer_forecast(&p, "vamp");
        let w = visit.wallet;
        assert_eq!(visit.access.is_none(), take);
        assert_eq!(
            (w.cash, w.corp, w.tags),
            if take {
                (cash - 6 + i64::from(bad_pub), 0, 1)
            } else {
                (cash, 6, 0)
            }
        );
        play(&mut p, "vamp");
        assert_eq!(
            (
                i64::from(p.game.runner.credits),
                i64::from(p.game.corp.credits),
                i64::from(p.game.runner.tags)
            ),
            (w.cash, w.corp, w.tags)
        );
        assert_eq!(p.game.this_turn.breached.is_empty(), take);
    }
}

#[test]
fn the_hq_trash_offer_leaves_a_click_and_never_pays_for_missing_cards() {
    for (size, trashed) in [(1, 0), (2, 2), (4, 2)] {
        let mut p = position(
            json!({
                "clicks":4,
                "corp":{"hand":vec!["hedge_fund";size]},
                "runner":{"hand":["wanton_destruction"]}
            }),
            &[("hedge_fund", 4)],
        );
        play(&mut p, "wanton_destruction");
        assert_eq!(p.game.corp.discard.len(), trashed);
        assert_eq!(usize::from(p.game.runner.clicks), 3 - trashed);
        assert_eq!(p.game.this_turn.breached.is_empty(), trashed > 0);
    }
}

// creditDenial:73
#[test]
fn an_agenda_steal_can_open_hq_for_the_following_siphon() {
    let mut p = position(
        json!({
            "runner":{"identity":"leela_patel_trained_pragmatist","hand":["account_siphon"]},
            "servers":[
                {"id":"hq","ice":[{"id":"ice_wall","rezzed":false}]},
                {"id":"rd","ice":[{"id":"wall_of_static","rezzed":false}]},
                {"id":"remote1","root":["project_atlas"]}
            ]
        }),
        &[("project_atlas", 1), ("ice_wall", 1)],
    );
    let target = p.game.server("hq").unwrap().ice[0].uid;
    p.apply(Action::Run("remote1".into()));
    settle(&mut p);
    assert!(p.game.corp.hand.iter().any(|c| c.uid == target));
}

// creditDenial:83
#[test]
fn trashing_crescentus_after_a_full_break_derezzes_expensive_ice() {
    let mut p = position(
        json!({
            "runner":{"identity":"armand_geist_walker_tech_lord"},
            "rig":["gordian_blade","tech_trader","crescentus"],
            "servers":[{"id":"rd","ice":[{"id":"tollbooth","rezzed":true}]}]
        }),
        &[("tollbooth", 1), ("hedge_fund", 3)],
    );
    let device = p.game.rig[2].uid;
    p.apply(Action::Run("rd".into()));
    settle(&mut p);
    assert!(p.game.runner.discard.iter().any(|c| c.uid == device));
    assert!(!p.game.server("rd").unwrap().ice[0].rezzed);
}

// creditDenial:94
#[test]
fn a_breach_transfer_is_capped_by_the_live_bank_even_when_hq_is_empty() {
    let mut p = position(json!({"runner":{"hand":["diversion_of_funds"]}}), &[]);
    let [seven, five, three, zero] = [7, 5, 3, 0].map(|credits| {
        p.game.corp.credits = credits;
        price(&p, "diversion_of_funds")
    });
    assert_eq!(seven, five);
    assert!(five > three && three > zero, "{five}, {three}, {zero}");
    p.game.corp.credits = 3;
    play(&mut p, "diversion_of_funds");
    assert_eq!(p.game.corp.credits, 0);
}

// creditDenial:109
#[test]
fn a_known_payable_steal_and_a_breach_transfer_are_mutually_exclusive() {
    let mut p = position(
        json!({
            "corp":{"hand":["project_atlas"]},
            "runner":{"hand":["diversion_of_funds"]}
        }),
        &[("project_atlas", 1), ("hedge_fund", 8)],
    );
    let target = p.game.corp.hand[0].uid;
    // The prior reveal gave this seat the title. Its physical HQ slot
    // must stay hidden while the Runner considers the replacement.
    let mut revealed = p.observe();
    let print = id("project_atlas").unwrap();
    revealed
        .corp
        .visible_hand
        .push(trace7_rules::observation::Card {
            id: Some(print),
            ..Default::default()
        });
    p.memory.knowledge.observe(&revealed, p.level, true);
    assert_eq!(p.memory.knowledge.known_hq().collect::<Vec<_>>(), [print]);
    assert!(p.observe().corp.visible_hand.is_empty());
    let [empty, funded] = [0, 5].map(|credits| {
        p.game.corp.credits = credits;
        price(&p, "diversion_of_funds")
    });
    assert_eq!(empty, funded);
    play(&mut p, "diversion_of_funds");
    assert_eq!(p.game.corp.credits, 5);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == target));
}

// glacierPlan:205
#[test]
fn remove_a_live_access_restriction_then_return_for_the_agenda() {
    let mut p = position(
        json!({
            "runner":{"credits":3},"servers":[{"id":"remote1","root":["project_atlas",{"id":"ash_2x3zb9cy","rezzed":true}]}]
        }),
        &[("ash_2x3zb9cy", 1), ("project_atlas", 2)],
    );
    let cards = &p.game.server("remote1").unwrap().root;
    let target = cards[0].uid;
    let defense = cards[1].uid;
    p.apply(Action::Run("remote1".into()));
    settle(&mut p);
    assert!(
        p.game
            .server("remote1")
            .unwrap()
            .root
            .iter()
            .any(|p| p.uid == target)
    );
    assert!(p.game.corp.discard.iter().any(|c| c.uid == defense));
    p.apply(Action::Run("remote1".into()));
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == target));
}

// glacierPlan:218
#[test]
fn retain_the_three_credit_reserve_when_the_same_defense_is_uninstalled() {
    let mut p = position(
        json!({
            "runner":{"credits":3},"corp":{"hand":["ash_2x3zb9cy"]}
        }),
        &[("ash_2x3zb9cy", 1), ("project_atlas", 2)],
    );
    let guard = p.game.corp.hand[0].uid;
    p.apply(Action::Run("hq".into()));
    settle(&mut p);
    assert!(p.game.corp.hand.iter().any(|c| c.uid == guard));
    assert_eq!(p.game.runner.credits, 3);
}

#[test]
fn install_a_rez_tax_before_the_ice_is_active_and_keep_an_equivalent_host() {
    let mut p = position(
        json!({
            "runner":{"credits":9,"hand":["rook"]},
            "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":false},{"id":"enigma","rezzed":false}]}]
        }),
        &[("ice_wall", 1), ("enigma", 1)],
    );
    assert!(price(&p, "rook") > 70);
    play(&mut p, "rook");
    assert_eq!(p.step().id, id("rook").ok());
    settle(&mut p);
    assert_ne!(p.pick().id, id("rook").ok());
}

#[test]
fn take_a_shared_draw_while_it_can_refill_grip_or_exhaust_rd() {
    for print in ["fisk_investment_seminar", "reboot_fisk_investment_seminar"] {
        let mut p = position(json!({"runner":{"hand":[print,"sure_gamble"]}}), &[]);
        assert!(price(&p, print) > 120);
        p.game.runner.deck.clear();
        assert!(price(&p, print) < 50);
        p.game.corp.deck.truncate(2);
        assert_eq!(p.step().id, id(print).ok());
        settle(&mut p);
        assert_eq!(p.game.winner, Some(Runner));
    }
}

#[test]
fn a_transfer_can_fund_tagged_milling_but_must_not_expose_a_lethal_reply() {
    for (operation, allow) in [("hedge_fund", true), ("end_of_the_line", false)] {
        let p = position(
            json!({
                "clicks":1, "rig":["data_leak_reversal"],
                "corp":{"credits":15,"hand":[operation]},
                "runner":{"credits":5,"hand":["account_siphon","unity","unity","unity"]}
            }),
            &[(operation, 2), ("project_atlas", 3)],
        );
        let v = p.observe();
        let memory = p.memory.observed(&v);
        let seat = Seat::new(&v, &memory, p.context());
        let siphon = drain::Drain::from_source(id("account_siphon").ok()).unwrap();
        let value = siphon.value(
            &seat,
            seat.server("hq"),
            race::Wallet {
                corp: 15,
                cash: 5,
                clicks: 0,
                grip: 3,
                ..seat.balances()
            },
            0,
        );
        if allow {
            assert!(value >= 1000, "{value}");
        } else {
            assert_eq!(value, 0);
        }
    }
}

#[test]
fn a_successful_transfer_and_a_declined_transfer_have_different_replies() {
    for known in [false, true] {
        let mut p = position(
            json!({
                "clicks":2,
                "corp":{"credits":6,"hand":["project_atlas"]},
                "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["account_siphon","corroder","surfer","surfer"]}
            }),
            &[("project_atlas", 1), ("hedge_fund", 8)],
        );
        if known {
            let mut prior = p.observe();
            prior
                .corp
                .visible_hand
                .push(trace7_rules::observation::Card {
                    id: id("project_atlas").ok(),
                    ..Default::default()
                });
            p.memory.knowledge.observe(&prior, p.level, true);
        }
        let visit = transfer_forecast(&p, "account_siphon");
        let wallet = visit.wallet;
        assert_eq!(visit.access.is_some(), known);
        assert_eq!(
            (wallet.cash, wallet.corp, wallet.tags),
            if known { (5, 6, 0) } else { (15, 1, 2) }
        );
        play(&mut p, "account_siphon");
        assert_eq!(
            (
                i64::from(p.game.runner.credits),
                i64::from(p.game.corp.credits),
                i64::from(p.game.runner.tags)
            ),
            (wallet.cash, wallet.corp, wallet.tags)
        );
        assert_eq!(
            p.game
                .runner
                .scored
                .iter()
                .any(|c| Some(c.id) == id("project_atlas").ok()),
            known
        );
    }
}

#[test]
fn a_stopped_credit_attack_has_no_transfer_or_tag_for_either_seat() {
    for card in ["account_siphon", "transfer_of_wealth"] {
        let mut p = position(
            json!({
                "corp":{"credits":9,"hand":["hedge_fund"]},
                "runner":{"credits":12,"hand":[card,"surfer","surfer","surfer"]},
                "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":false}]}]
            }),
            &[("ice_wall", 3), ("project_atlas", 3), ("hedge_fund", 3)],
        );
        let visit = transfer_forecast(&p, card);
        let (chance, miss) = visit.stopped.unwrap();
        assert!(chance > 0.);
        let value = if card == "account_siphon" { 5 } else { 3 };
        assert_eq!(visit.wallet.corp + value, miss.corp);
        assert_eq!(visit.wallet.cash, miss.cash + 2 * value);
        assert!(visit.wallet.tags > 0);
        assert_eq!(miss.tags, 0);
        p.choose(|a| a.kind == "play" && a.id == id(card).ok());
        for _ in 0..80 {
            if p.game.phase == Phase::Action {
                break;
            }
            if p.game.side == Runner {
                p.step();
            } else if p.observe().offers.iter().any(|a| a.kind == "rez") {
                p.choose(|a| a.kind == "rez");
            } else {
                p.pass()
            }
        }
        assert_eq!(p.game.phase, Phase::Action);
        assert_eq!(i64::from(p.game.runner.credits), miss.cash);
        assert_eq!(p.game.runner.tags, 0);
        // The real rez costs the Corp one credit. No other credits vanish.
        assert_eq!(p.game.corp.credits, 8);
    }
}

#[test]
fn one_credit_after_the_drain_can_fund_a_lethal_tagged_reply() {
    // A Corp starting from one can take two credits and spend the
    // third click on the damage. From zero it cannot reach the price.
    for (bank, take) in [(5, true), (6, false)] {
        let mut p = position(
            json!({
                "clicks":1, "corp":{"credits":bank,"hand":["scorched_earth"]},
                "runner":{"credits":6,"hand":["account_siphon","surfer","surfer","surfer"]}
            }),
            &[("scorched_earth", 1), ("hedge_fund", 8)],
        );
        let visit = transfer_forecast(&p, "account_siphon");
        assert_eq!(visit.access.is_none(), take);
        play(&mut p, "account_siphon");
        assert_eq!(p.game.runner.tags > 0, take);
        assert_eq!(i64::from(p.game.corp.credits), visit.wallet.corp);
    }
}

#[test]
fn pay_only_enough_to_push_a_score_beyond_the_next_corp_turn() {
    for income in [false, true] {
        let mut servers = vec![
            json!({"id":"remote1","root":["project_vitruvius"],"ice":[{"id":"ice_wall","rezzed":true}]}),
        ];
        if income {
            servers.push(json!({"id":"remote2","root":[{"id":"adonis_campaign","rezzed":true,"counters":{"credit":12}}]}));
        }
        let mut p = position(
            json!({
                "clicks":1, "corp":{"credits":4,"hand":["hedge_fund"]},
                "runner":{"credits":3,"hand":["vamp","surfer","surfer"]},
                "servers":servers
            }),
            &[
                ("project_vitruvius", 3),
                ("ice_wall", 1),
                ("hedge_fund", 5),
                ("adonis_campaign", u16::from(income)),
            ],
        );
        p.game.corp.points = p.game.goal - 2;
        let visit = transfer_forecast(&p, "vamp");
        let w = visit.wallet;
        assert_eq!(visit.access.is_some(), income);
        assert_eq!(
            (w.corp, w.cash, w.tags),
            if income { (4, 3, 0) } else { (2, 1, 1) }
        );
        play(&mut p, "vamp");
        assert_eq!(
            (
                i64::from(p.game.corp.credits),
                i64::from(p.game.runner.credits),
                i64::from(p.game.runner.tags)
            ),
            (w.corp, w.cash, w.tags)
        );
    }
}
