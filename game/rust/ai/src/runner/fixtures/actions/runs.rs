use super::*;
use trace7_live::manual::view::view;
use trace7_rules::Side::Corp;

#[test]
fn pump_the_killer_and_spend_a_round_without_trashing_it() {
    let mut p = pilot(
        "nrdb99237",
        json!({
            "runner":{"credits":2,"hand":vec!["sure_gamble";5]},
            "rig":[{"id":"revolver","counters":{"power":6}}],
            "servers":[{"id":"remote1","ice":["ballista"],"root":[
                {"id":"offworld_office","counters":{"advancement":2}}]}]
        }),
    );
    let site = p.game.server("remote1").unwrap();
    assert!(site.ice[0].rezzed);
    let uid = site.root[0].uid;
    let breaker = p.game.rig[0].uid;
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert!(p.game.rig.iter().any(|c| c.uid == breaker && c.power == 5));
    assert!(p.game.runner.scored.iter().any(|c| c.uid == uid));
}

#[test]
fn a_hosted_virus_can_open_a_route_without_a_matching_breaker() {
    let mut p = pilot(
        "nrdb92519",
        json!({
            "runner":{"hand":vec!["sure_gamble";5]},
            "servers":[{"id":"remote1","ice":[{"id":"palisade","hosted":[
                {"id":"botulus","counters":{"virus":1}}]}],
                "root":[{"id":"offworld_office","counters":{"advancement":2}}]}]
        }),
    );
    let site = p.game.server("remote1").unwrap();
    assert!(site.ice[0].rezzed);
    let uid = site.root[0].uid;
    let virus = &p.game.rig[0];
    assert_eq!(virus.host, Some(site.ice[0].uid));
    let tool = virus.uid;
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.piece(tool).unwrap().virus, 0);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == uid));
}

#[test]
fn take_a_profitable_tag_and_spend_both_counters_for_extra_hq_cards() {
    let mut p = pilot(
        "nrdb98898",
        json!({
            "corp":{"hand":vec!["hedge_fund";4]},
            "runner":{"credits":1,"hand":["friend_of_a_friend","friend_of_a_friend",
                "friend_of_a_friend","transfer_of_wealth"]},
            "rig":["manuel_lattes_de_moura",{"id":"the_twinning","counters":{"power":2}}]
        }),
    );
    let bank = p.game.rig[1].uid;
    let event = p.game.handle(&p.game.runner.hand[3]);
    assert_eq!(p.step().card, Some(event));
    let mut accesses = 0;
    for _ in 0..100 {
        if p.game.phase == Phase::Action {
            break;
        }
        if p.game.side == Runner {
            if p.observe().phase == "access" {
                accesses += 1;
            }
            p.step();
        } else {
            p.pass();
        }
    }
    assert_eq!(p.game.phase, Phase::Action);
    assert_eq!(p.game.piece(bank).unwrap().power, 0);
    assert_eq!(p.game.runner.tags, 1);
    assert_eq!(accesses, 4);
}

#[test]
fn send_a_revealed_agenda_to_archives_then_follow_it_there() {
    let mut p = pilot(
        "snowmelt",
        json!({
            "corp":{"deck":["hedge_fund","offworld_office"]},
            "runner":{"hand":vec!["stargate";4]},
            "rig":["stargate"]
        }),
    );
    let prize = p.game.corp.deck[1].uid;
    let gate = p.game.handle(&p.game.rig[0]);
    assert_eq!(p.step().card, Some(gate));
    settle(&mut p);
    assert!(p.game.corp.discard.iter().any(|c| c.uid == prize));
    assert_eq!(p.step().server.as_deref(), Some("archives"));
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == prize));
}

#[test]
fn finish_the_three_centrals_then_steal_from_the_set_aside_cards() {
    let mut p = pilot(
        "spar-shaper",
        json!({
            "corp":{"deck":["hedge_fund","offworld_office"],"hand":["hedge_fund"]},
            "runner":{"credits":2,"hand":vec!["deep_dive";3]}
        }),
    );
    p.own = List::from([(id("deep_dive").unwrap(), 3)]);
    let prize = p.game.corp.deck[1].uid;
    for n in 1..=3 {
        let attempt = p.step();
        assert_eq!(attempt.kind, "run");
        if n == 3 {
            assert_eq!(attempt.server.as_deref(), Some("archives"));
        }
        settle(&mut p);
        assert_eq!(p.observe().central_runs.len(), n);
    }
    let menu = p.game.actions();
    assert_eq!(
        view(&p.game, Runner, &menu)["centralRuns"],
        json!(["hq", "rd", "archives"])
    );
    assert!(view(&p.game, Corp, &menu).get("centralRuns").is_none());
    assert_eq!(p.step().id, Some(id("deep_dive").unwrap()));
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == prize));
}

#[test]
fn revisit_a_known_threat_only_when_its_trash_cost_is_funded() {
    let mut p = heist::headquarters(
        json!({
            "corp":{"identity":"weyland_consortium_built_to_last"},
            "runner":{"hand":["carmen","unity"],"credits":2},
            "servers":[{"id":"remote1","root":[{"id":"clearinghouse","counters":{"advancement":3}}]}]
        }),
        &[],
        None,
    );
    p.own = registered("spar-shaper");
    let target = &p.game.server("remote1").unwrap().root[0];
    let uid = target.uid;
    let handle = p.game.handle(target);
    p.apply(Action::Run("remote1".into()));
    settle(&mut p);
    assert_eq!(
        p.memory.knowledge.known_root(&handle),
        Some(id("clearinghouse").unwrap())
    );
    let board = p.observe();
    let site = board.servers.iter().find(|s| s.id == "remote1").unwrap();
    assert_eq!(site.root[0].id, None);
    assert_eq!(p.step().kind, "credit");
    settle(&mut p);
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert!(p.game.corp.discard.iter().any(|c| c.uid == uid));
    p.game.turn += 1;
    p.step();
    assert_eq!(p.memory.knowledge.known_root(&handle), None);
}

#[test]
fn decline_the_extra_run_after_claiming_the_prize_when_only_ice_remains() {
    let mut p = heist::headquarters(
        json!({
            "corp":{"identity":"nbn_reality_plus"},
            "runner":{"hand":["unity","trick_shot"],"tags":1},
            "servers":[{"id":"remote1","ice":["doomscroll"]}]
        }),
        &[],
        None,
    );
    p.own = registered("spar-shaper");
    let wall = &p.game.server("remote1").unwrap().ice[0];
    assert!(wall.rezzed);
    let uid = wall.uid;
    p.choose(|a| a.id == Some(id("trick_shot").unwrap()));
    settle(&mut p);
    assert_eq!(p.game.winner, None);
    assert_eq!(p.game.runner.tags, 1);
    assert_eq!(p.game.runner.hand.len(), 1);
    assert_eq!(p.game.server("remote1").unwrap().ice[0].uid, uid);
}

#[test]
fn reserve_a_last_click_for_retaliation_after_a_successful_run() {
    let mut p = pilot(
        "spar-criminal",
        json!({
            "corp":{"identity":"weyland_consortium_built_to_last","hand":["hedge_fund"]},
            "runner":{"credits":4,"hand":vec!["unity";3]},
            "rig":["docklands_pass"]
        }),
    );
    p.apply(Action::Run("archives".into()));
    settle(&mut p);
    assert!(p.memory.runs.successful());
    p.game.runner.clicks = 1;
    p.game.runner.points = 4;
    assert_eq!(p.pick().kind, "draw");
    p.game.runner.credits = 7;
    assert_eq!(p.pick().kind, "credit");
    p.game.runner.points = 3;
    assert_eq!(p.pick().server.as_deref(), Some("hq"));
}

#[test]
fn an_installed_mark_covers_two_stops_but_leaves_cash_for_the_steal() {
    let mut p = pilot(
        "spar-criminal",
        json!({
            "runner":{"hand":["boomerang"]},
            "servers":[{"id":"remote1","ice":["tocsin"],"root":["offworld_office"]}]
        }),
    );
    let site = p.game.server_mut("remote1").unwrap();
    site.root[0].faceup = true;
    let uid = site.root[0].uid;
    assert!(site.ice[0].rezzed);
    let wall = p.game.handle(&p.game.server("remote1").unwrap().ice[0]);
    p.choose(|a| a.id == Some(id("boomerang").unwrap()));
    settle(&mut p);
    let tool = p.game.handle(&p.game.rig[0]);
    assert_eq!(p.memory.runs.marked(&tool), Some(wall.as_str()));
    p.game.runner.credits = 5;
    p.game.runner.clicks = 4;
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 3);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == uid));
}

#[test]
fn remove_a_charged_damage_source_before_the_multiaccess() {
    let mut p = pilot(
        "adv-shaper",
        json!({
            "corp":{"identity":"au_co_the_gold_standard_in_clones","deck":["fujii_asset_retrieval"]},
            "runner":{"hand":vec!["sure_gamble";4]},
            "rig":[{"id":"conduit","counters":{"virus":3}}],
            "servers":[{"id":"remote1","root":[{"id":"phat_gioan_baotixita","rezzed":true,"counters":{"power":2}}]}]
        }),
    );
    let prize = p.game.corp.deck[0].uid;
    let danger = &p.game.server("remote1").unwrap().root[0];
    assert!(danger.rezzed);
    let uid = danger.uid;
    p.step();
    settle(&mut p);
    assert!(p.game.corp.discard.iter().any(|c| c.uid == uid));
    p.step();
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == prize));
    assert_eq!(p.game.winner, None);
}
