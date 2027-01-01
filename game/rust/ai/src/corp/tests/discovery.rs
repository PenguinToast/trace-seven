//! Mixed scoring lines are compared before any action is committed and
//! checked again against the actual score and remaining credits.
use super::office::*;
use trace7_rules::id;

#[test]
fn a_replacement_from_rd_can_reinforce_an_existing_remote_without_a_second_install_fee() {
    use trace7_rules::{
        Side::Corp,
        cards::{CorpEffect, Effect, orders::Build},
    };
    let mut t = Office::standard();
    t.identity("ob_superheavy_logistics_extract_export_excel");
    t.own = pool(&[
        ("regolith_mining_license", 2),
        ("wage_workers", 2),
        ("flyswatter", 1),
        ("flywheel", 1),
        ("kessleroid", 1),
        ("whitespace", 1),
        ("slash_and_burn_agriculture", 2),
    ]);
    t.game.goal = 7;
    t.game.turn = 4;
    t.game.corp.points = 2;
    t.game.corp.credits = 7;
    t.game.runner.credits = 7;
    t.live("event_horizon", "hq");
    let inner = t.put("envelopment", "new");
    for print in [
        "slash_and_burn_agriculture",
        "measured_response",
        "flagship",
        "mavirus",
        "slash_and_burn_agriculture",
    ] {
        t.add(print);
    }
    for print in [
        "flywheel",
        "kessleroid",
        "regolith_mining_license",
        "wage_workers",
        "whitespace",
    ] {
        t.top(print);
    }
    let outer = t.top("flyswatter");
    let source = t.game.corp.identity.uid;
    t.game
        .ask(
            Corp,
            Corp,
            source,
            Effect::Corp(CorpEffect::Build(Build::Search(2))),
        )
        .unwrap();
    assert_eq!(t.step().id, id("flyswatter").ok());
    assert_eq!(t.step().server.as_deref(), Some("remote1"));
    assert_eq!(t.game.phase, trace7_rules::Phase::Replace);
    t.apply(trace7_rules::Action::Answer(false));
    assert_eq!(t.site(inner), t.site(outer));
    assert_eq!(t.game.corp.credits, 7);
}

#[test]
fn consecutive_installs_reserve_the_scoring_remote_and_reprice_the_next_layer() {
    let mut t = Office::standard();
    t.identity("nbn_reality_plus");
    t.game.goal = 7;
    t.game.turn = 6;
    t.game.corp.points = 6;
    t.game.corp.credits = 2;
    t.game.corp.clicks = 2;
    t.game.runner.credits = 0;
    t.game.runner.tags = 4;
    t.live("ping", "new");
    t.rig("shibboleth");
    t.rig("shibboleth");
    for print in [
        "spin_doctor",
        "f2p",
        "starlit_knight",
        "game_over",
        "behold",
        "kingmaking",
    ] {
        t.add(print);
    }
    t.top("moon_pool");
    t.top("petty_cash");
    t.add("top_down_solutions");
    t.choose(|a| a.id == id("top_down_solutions").ok());
    assert_eq!(t.step().id, id("moon_pool").ok());
    assert_eq!(t.step().server.as_deref(), Some("new"));
    assert_eq!(t.step().id, id("starlit_knight").ok());
    assert_eq!(t.step().server.as_deref(), Some("rd"));
    assert_eq!(t.game.corp.credits, 0);
}

#[test]
fn a_repeated_placement_counts_once_in_the_budget_and_preserves_the_agenda_target() {
    let mut t = Office::standard();
    t.identity("nbn_reality_plus");
    t.game.goal = 7;
    t.game.corp.points = 3;
    t.game.corp.credits = 3;
    t.game.runner.tags = 1;
    t.live("ping", "new");
    let agenda = t.put("kingmaking", "remote1");
    t.game.piece_mut(agenda).unwrap().advancement = 1;
    t.add("shipment_from_vladisibirsk");
    t.add("top_down_solutions");
    assert_ne!(t.pick().id, id("shipment_from_vladisibirsk").ok());
    t.game.runner.tags = 2;
    let tool = t.act();
    assert_eq!(tool.id, id("shipment_from_vladisibirsk").ok());
    assert_eq!(t.piece(agenda).advancement, 5);
    assert_eq!((t.game.corp.credits, t.game.corp.clicks), (2, 2));
    let score = t.pick();
    assert_eq!(score.kind, "score");
    assert_eq!(score.card, t.handle(agenda));
}

#[test]
fn stage_the_cheaper_equal_priority_agenda_before_the_tag_asset() {
    let mut t = Office::standard();
    t.identity("nbn_reality_plus");
    t.game.goal = 7;
    t.game.turn = 3;
    t.game.corp.points = 1;
    t.game.corp.credits = 3;
    t.game.runner.credits = 1;
    t.game.runner.tags = 1;
    t.live("ping", "new");
    t.rig("cezve");
    t.rig("shibboleth");
    for print in [
        "kingmaking",
        "behold",
        "oppo_research",
        "kingmaking",
        "oracle_thinktank",
        "kingmaking",
        "nihilo_agent",
        "freedom_of_information",
    ] {
        t.add(print);
    }
    let mut earlier = t.observe();
    earlier.turn -= 1;
    t.memory = t.memory.observed(&earlier);
    let first = t.act();
    assert_eq!(first.id, id("freedom_of_information").ok());
    assert_eq!(first.server.as_deref(), Some("remote1"));
    let follow = t.pick();
    assert_eq!(follow.id, id("nihilo_agent").ok());
    assert_eq!(follow.server.as_deref(), Some("new"));
}

fn table(cash: i16, agenda: &str) -> Office {
    let mut t = Office::standard();
    t.identity("jinteki_replicating_perfection");
    t.game.turn = 3;
    t.game.goal = 7;
    t.game.corp.credits = cash;
    t.add(agenda);
    t.add("biotic_labor");
    t
}

fn plan(t: &Office) -> Option<(String, Vec<&'static str>)> {
    let view = t.observe();
    let seat = crate::Seat::new(&view, &t.memory, t.context());
    let line = seat.fast_score()?;
    let prints = line
        .sequence
        .iter()
        .filter_map(|&i| view.offers[i].id.map(|id| id.name()))
        .collect();
    Some((line.target.to_owned(), prints))
}

#[test]
fn distinct_click_operations_plus_either_valid_placement_finishes_from_hq() {
    for tool in ["shipment_from_tennin", "psychographics"] {
        let mut t = table(13, "the_future_perfect");
        t.add("nanomanagement");
        t.add(tool);
        if tool == "psychographics" {
            t.game.runner.tags = 2;
        }
        let (_, line) = plan(&t).unwrap();
        for print in ["biotic_labor", "nanomanagement", tool] {
            assert!(line.contains(&print), "{line:?}");
        }
        t.turn(3);
        assert_eq!(t.game.corp.scored[0].id, id("the_future_perfect").unwrap());
        assert_eq!(t.game.corp.credits, 0);
    }
}

#[test]
fn failed_conditions_or_resources_prevent_a_mixed_fast_score() {
    for block in ["lastRun", "cash", "clot", "copy", "timing"] {
        let mut t = table(if block == "cash" { 12 } else { 13 }, "the_future_perfect");
        t.add(if block == "timing" {
            "seamless_launch"
        } else {
            "shipment_from_tennin"
        });
        if block != "copy" {
            t.add("nanomanagement");
        }
        if block == "lastRun" {
            t.game.last_runner.successful.ensure_total(1);
        }
        if block == "clot" {
            t.rig("clot");
        }
        for _ in 0..16 {
            assert!(plan(&t).is_none(), "{block}");
            if t.game.corp.clicks == 0 {
                break;
            }
            t.act();
        }
        assert!(t.game.corp.scored.is_empty(), "{block}");
    }
}

#[test]
fn bank_then_recheck_a_mixed_acceleration_line_on_the_new_turn() {
    let mut t = table(9, "nisei_mk_ii");
    t.add("nanomanagement");
    t.turn(3);
    assert!(
        t.game
            .corp
            .hand
            .iter()
            .any(|p| p.id.name() == "nisei_mk_ii")
    );
    assert_eq!(t.game.corp.credits, 12);
    t.next_turn();
    t.turn(3);
    assert_eq!(t.game.corp.scored[0].id, id("nisei_mk_ii").unwrap());
}

#[test]
fn a_replacement_during_a_run_develops_a_rezzed_layer_even_with_no_rez_reserve() {
    use trace7_rules::{
        Action, Phase,
        Side::{Corp, Runner},
        cards::{CorpEffect, Effect, orders::Build},
    };
    let mut t = Office::standard();
    t.identity("ob_superheavy_logistics_extract_export_excel");
    t.game.corp.credits = 1;
    t.game.corp.clicks = 0;
    let ice = t.top("flyswatter");
    t.game.active = Runner;
    t.game.side = Runner;
    t.game.phase = Phase::Action;
    t.apply(Action::Run("rd".to_owned()));
    let source = t.game.corp.identity.uid;
    t.game
        .ask(
            Corp,
            Corp,
            source,
            Effect::Corp(CorpEffect::Build(Build::Search(2))),
        )
        .unwrap();
    assert!(t.observe().run.is_some());
    assert_eq!(t.step().id, id("flyswatter").ok());
    assert!(t.step().server.is_some());
    assert!(t.piece(ice).rezzed);
    assert_eq!(t.game.corp.credits, 1);
}

#[test]
fn a_counter_grant_funds_a_payment_before_moving_the_same_counters() {
    // Spending the last credit makes the transfer unaffordable. The income leaves
    // the counters on the guard so either recipient can use them.
    for recipient in ["project_atlas", "nisei_mk_ii"] {
        let mut t = Office::standard();
        let ice = t.live("ice_wall", "rd");
        let prize = t.put(recipient, "new");
        if recipient == "nisei_mk_ii" {
            t.game.piece_mut(prize).unwrap().advancement = 1;
        }
        let give = t.add("dedication_ceremony");
        let gain = t.add("commercialization");
        t.add("trick_of_light");
        t.game.corp.points = t.game.goal - 1;
        t.game.corp.clicks = 4;
        t.game.corp.credits = 1;
        assert!(plan(&t).is_some(), "{recipient}");
        assert_eq!(t.act().card, t.handle(give));
        assert_eq!(t.piece(ice).advancement, 3);
        assert_eq!(t.act().card, t.handle(gain));
        assert_eq!(t.piece(ice).advancement, 3);
        t.turn(2);
        assert!(t.scored(prize));
        assert_eq!(t.piece(ice).advancement, 1);
    }
}

#[test]
fn repeated_transfers_need_a_second_actual_balance() {
    let mut t = Office::standard();
    let a = t.live("ice_wall", "hq");
    let b = t.live("ice_wall", "rd");
    let prize = t.add("nisei_mk_ii");
    t.add("trick_of_light");
    t.add("trick_of_light");
    t.game.corp.points = t.game.goal - 2;
    t.game.corp.credits = 2;
    t.game.piece_mut(a).unwrap().advancement = 2;
    t.game.piece_mut(b).unwrap().advancement = 1;
    assert!(plan(&t).is_none());
    t.game.piece_mut(b).unwrap().advancement = 2;
    assert!(plan(&t).is_some());
    t.turn(3);
    assert!(t.scored(prize));
    assert_eq!((t.piece(a).advancement, t.piece(b).advancement), (0, 0));
}
