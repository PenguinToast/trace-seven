use super::*;
use trace7_live::manual::view::view;
use trace7_rules::Side::Corp;

#[test]
fn spend_excess_savings_on_a_funded_central_when_the_stack_is_empty() {
    let wall = json!({"id":"hadrians_wall","rezzed":true});
    let mut p = access_position(json!({
        "clicks":1,
        "runner":{"credits":30},
        "corp":{"deck":["project_atlas"]},
        "rig":["corroder"],
        "servers":[{"id":"rd","ice":[wall,wall]}]
    }));
    p.game.turn = 12;
    p.game.runner.deck.clear();
    p.opponent = List::from([
        (id("project_atlas").unwrap(), 1),
        (id("hedge_fund").unwrap(), 8),
        (id("hadrians_wall").unwrap(), 2),
    ]);
    assert_eq!(p.step().server.as_deref(), Some("rd"));
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 16);
    assert_eq!(p.game.runner.points, 2);
}

#[test]
fn spend_idle_clicks_on_a_bioroid_instead_of_banking_more_surplus() {
    let mut deck = vec![
        "project_atlas",
        "priority_requisition",
        "priority_requisition",
    ];
    deck.extend(["hedge_fund"; 20]);
    let mut p = access_position(json!({
        "clicks":4, "runner":{"credits":28,"hand":[],"deck":["corroder"]},
        "corp":{"hand":[],"deck":deck},
        "servers":[{"id":"rd","ice":[{"id":"bran_1_0","rezzed":true}]}]
    }));
    p.game.runner.points = 5;
    p.opponent = List::from([
        (id("project_atlas").unwrap(), 1),
        (id("priority_requisition").unwrap(), 2),
        (id("hedge_fund").unwrap(), 20),
        (id("bran_1_0").unwrap(), 1),
    ]);
    let price = |p: &Pilot| {
        let v = p.observe();
        Seat::new(&v, &p.memory, p.context()).break_click_price(28, 3)
    };
    assert_eq!(price(&p), 3.);
    p.game.runner.deck.clear();
    assert!(price(&p) < 1.);
    assert_eq!(p.step().server.as_deref(), Some("rd"));
    settle(&mut p);
    assert_eq!(p.game.runner.points, 7);
}

#[test]
fn collect_a_run_events_end_income_instead_of_taking_the_same_basic_access() {
    let mut p = access_position(json!({
        "clicks":2,
        "runner":{"credits":11,"hand":["raindrops_cut_stone","tread_lightly","tread_lightly",
                                       "surfer","surfer"]},
        "corp":{"credits":5,"hand":["hedge_fund"]}
    }));
    p.opponent.insert(id("hedge_fund").unwrap(), 8);
    p.opponent.insert(id("project_atlas").unwrap(), 1);
    assert_eq!(p.step().id, Some(id("raindrops_cut_stone").unwrap()));
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 13);
    assert_eq!(p.game.runner.clicks, 1);
}

#[test]
fn the_first_breach_bonus_survives_a_failed_attack_and_expires_without_bot_memory() {
    let mut p = access_position(json!({
        "corp":{"hand":vec!["hedge_fund";5]},
        "rig":["docklands_pass","hq_interface"]
    }));
    let bonus = |p: &Pilot| {
        let v = p.observe();
        Seat::new(&v, &p.memory, p.context()).breach_bonus("hq", true)
    };
    assert_eq!(bonus(&p), 2);
    let v = p.observe();
    let run = v
        .offers
        .iter()
        .position(|a| a.kind == "run" && a.server.as_deref() == Some("hq"))
        .unwrap();
    p.memory = memory_after(&v, &p.memory, p.context(), run).unwrap();
    p.apply(Action::Run("hq".into()));
    reach_exit(&mut p);
    p.choose(|a| a.kind == "jack-out");
    settle(&mut p);
    assert_eq!(p.memory.runs.visits("hq"), 1);
    assert_eq!(bonus(&p), 2);
    p.apply(Action::Run("hq".into()));
    settle(&mut p);
    p.memory = Default::default();
    assert_eq!(bonus(&p), 1);
}

fn reach_exit(p: &mut Pilot) {
    for _ in 0..12 {
        if p.game.side == Runner && p.observe().offers.iter().any(|a| a.kind == "jack-out") {
            return;
        }
        p.pass();
    }
    panic!("Expected the movement decision");
}

#[test]
fn let_the_stop_fire_if_passing_a_broken_barrier_would_flatline() {
    for grip in [0, 1] {
        let mut p = access_position(json!({
            "runner":{"credits":9,"hand":vec!["sure_gamble";grip]},
            "rig":["corroder"],
            "servers":[{"id":"remote1","ice":[{"id":"kakugo","rezzed":true}],"root":["project_vitruvius"]}]
        }));
        p.game.runner.points = p.game.goal - 2;
        p.game.server_mut("remote1").unwrap().root[0].faceup = true;
        p.opponent = List::from([
            (id("kakugo").unwrap(), 1),
            (id("project_vitruvius").unwrap(), 1),
        ]);
        // Commit to the approach to exercise the live encounter even
        // when the launch planner would first pay for a draw.
        p.apply(Action::Run("remote1".into()));
        settle(&mut p);
        assert_eq!(p.game.winner, (grip == 1).then_some(Runner));
        if grip == 0 {
            assert_eq!(p.game.runner.credits, 9);
        }
    }
}

#[test]
fn jack_out_before_known_lethal_pass_damage_on_the_inner_barrier() {
    let mut p = access_position(json!({
        "runner":{"credits":9,"hand":[]},"rig":["corroder"],
        "servers":[{"id":"rd","ice":[{"id":"kakugo","rezzed":true},{"id":"ice_wall","rezzed":false}]}]
    }));
    p.apply(Action::Run("rd".into()));
    reach_exit(&mut p);
    assert_eq!(p.step().kind, "jack-out");
    settle(&mut p);
    assert!(p.game.winner.is_none());
}

#[test]
fn reassess_a_second_paid_rez_after_the_outer_hit() {
    for (cash, copies, exit) in [(9, 2, true), (0, 2, false), (9, 1, false)] {
        let mut p = access_position(json!({
            "runner":{"credits":5,"hand":["sure_gamble","sure_gamble"]},
            "corp":{"credits":cash,"hand":["hedge_fund"]},
            "servers":[{"id":"rd","ice":[
                {"id":"ice_wall","rezzed":false},
                {"id":"anemone","rezzed":true}
            ]}]
        }));
        p.opponent = List::from([
            (id("anemone").unwrap(), copies),
            (id("ice_wall").unwrap(), 1),
            (id("hedge_fund").unwrap(), 9),
        ]);
        p.apply(Action::Run("rd".into()));
        reach_exit(&mut p);
        let v = p.observe();
        let knowledge = p.memory.observed(&v);
        let s = Seat::new(&v, &knowledge, p.context());
        assert!(s.server("rd").ice[0].print().is_none());
        assert_eq!(s.withdraw_before_rez(s.server("rd"), 1), exit);
        if exit {
            assert_eq!(p.step().kind, "jack-out");
        }
    }
}

#[test]
fn bank_between_attacks_when_the_first_breach_is_already_funded() {
    let mut p = access_position(json!({
        "clicks":3,
        "corp":{"hand":vec!["hedge_fund";5]},
        "runner":{"credits":3, "hand":vec!["sure_gamble";5]},
        "rig":["pennyshaver", "unity"],
        "servers":[{"id":"hq","ice":["whitespace"]},{"id":"rd","ice":["palisade"]}]
    }));
    p.opponent = serde_json::from_value(json!({
        "offworld_office":3,"hedge_fund":10,"whitespace":1,"palisade":1
    }))
    .unwrap();
    p.game.runner.points = 5;
    p.game.corp.points = 5;
    assert_eq!(p.step().server.as_deref(), Some("hq"));
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 1);
    assert!(p.memory.runs.following(trace7_rules::cards::Central::Hq));
    p.memory = serde_json::from_slice(&serde_json::to_vec(&p.memory).unwrap()).unwrap();
    assert_eq!(p.step().id, id("pennyshaver").ok());
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 3);
    assert_eq!(p.step().server.as_deref(), Some("hq"));
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 1);
    assert_eq!(
        p.game
            .this_turn
            .breached
            .iter()
            .filter(|s| s.as_str() == "hq")
            .count(),
        2
    );
}

#[test]
fn an_exit_only_plans_a_payable_attack_after_the_jack_out_settles() {
    use trace7_rules::cards::Central;
    for earned in [false, true] {
        let mut p = access_position(json!({
            "clicks":2,
            "corp":{"hand":["offworld_office","offworld_office"]},
            "runner":{"credits":0},
            "rig":if earned {vec!["au_revoir","cleaver"]} else {vec!["cleaver"]},
            "servers":[{"id":"hq","ice":["palisade"]},{"id":"rd","ice":["whitespace"]}]
        }));
        p.opponent = serde_json::from_value(json!({
            "offworld_office":2,"hedge_fund":8,"whitespace":1,"palisade":1
        }))
        .unwrap();
        p.game.runner.points = 5;
        p.apply(Action::Run("archives".into()));
        reach_exit(&mut p);
        let v = p.observe();
        let jack = v.offers.iter().position(|a| a.kind == "jack-out").unwrap();
        let next = memory_after(&v, &p.memory, p.context(), jack).unwrap();
        assert_eq!(next.runs.following(Central::Hq), earned);
        p.memory = serde_json::from_slice(&serde_json::to_vec(&next).unwrap()).unwrap();
        p.choose(|a| a.kind == "jack-out");
        settle(&mut p);
        assert_eq!(p.game.runner.credits, i16::from(earned));
        if earned {
            assert_eq!(p.step().server.as_deref(), Some("hq"));
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
        }
    }
}

#[test]
fn a_partial_damage_break_keeps_the_inner_stop_funded_without_risking_a_flatline() {
    for grip in [1, 4] {
        let mut p = access_position(json!({
            "clicks":3,
            "corp":{"hand":["offworld_office","offworld_office"]},
            "runner":{"credits":4,"hand":vec!["sure_gamble";grip]},
            "rig":["cleaver","carmen","docklands_pass"],
            "servers":[{"id":"hq","ice":["palisade","karuna"]}]
        }));
        p.opponent = serde_json::from_value(json!({
            "offworld_office":2,"hedge_fund":8,"karuna":1,"palisade":1
        }))
        .unwrap();
        p.game.runner.points = 5;
        p.apply(Action::Run("hq".into()));
        settle(&mut p);
        if grip == 1 {
            assert!(p.game.winner.is_none());
            assert_eq!(p.game.runner.hand.len(), 1);
            assert!(p.game.this_turn.breached.is_empty());
        } else {
            assert_eq!(p.game.winner, Some(Runner));
            assert_eq!(p.game.runner.credits, 0);
            assert_eq!(p.game.runner.hand.len(), 2);
        }
    }
}

fn tag_list() -> List {
    serde_json::from_value(json!({
        "breaking_news":3,"project_beale":3,"global_food_initiative":2,
        "astroscript_pilot_program":1,"quantum_predictive_model":1,
        "jackson_howard":3,"sansan_city_grid":1,"resistor":3,"data_raven":3,
        "turnpike":2,"enigma":2,"wraparound":2,"tollbooth":1,
        "hedge_fund":3,"sweeps_week":3,"boom":2,"hard_hitting_news":2,
        "24_7_news_cycle":2,"exchange_of_information":1,"closed_accounts":1,
        "best_defense":1,"echo_chamber":2
    }))
    .unwrap()
}

#[test]
fn a_first_run_event_refund_is_worth_buying_before_the_next_hq_attack() {
    let mut p = pilot(
        "adv-criminal",
        json!({
            "clicks":3,
            "corp":{"identity":"sync_everything_everywhere","credits":9,"hand":vec!["hedge_fund";3]},
            "runner":{"identity":"mercury_chrome_libertador","credits":8,
                "discard":["carpe_diem"],
                "hand":["expert_schedule_analyzer","swift","jailbreak","transfer_of_wealth"]},
            "servers":[{"id":"hq","ice":[{"id":"wraparound","rezzed":false}]},
                {"id":"rd","ice":[{"id":"tollbooth","rezzed":false}]}]
        }),
    );
    p.opponent = tag_list();
    p.game.runner_state.this_turn.played_run = Some(p.game.serial);
    p.memory.runs.prior_success(p.game.turn);
    assert_eq!(p.step().id, Some(id("swift").unwrap()));
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 6);
    assert_eq!(p.pick().id, Some(id("transfer_of_wealth").unwrap()));
}

#[test]
fn take_the_refunded_multiaccess_before_drawing_and_do_not_rebate_the_destination_twice() {
    let mut p = pilot(
        "adv-criminal",
        json!({
            "corp":{"identity":"sync_everything_everywhere","credits":6,"hand":vec!["hedge_fund";5]},
            "runner":{"identity":"mercury_chrome_libertador","credits":6,
                "discard":["carpe_diem","transfer_of_wealth"],
                "hand":["expert_schedule_analyzer","jailbreak","switchblade"]},
            "rig":["swift"],
            "servers":[{"id":"hq","ice":["wraparound"]},
                {"id":"rd","ice":[{"id":"tollbooth","rezzed":false},{"id":"enigma","rezzed":false}]}]
        }),
    );
    p.opponent = tag_list();
    p.game.turn = 2;
    p.game.serial = 4;
    // A refunded click cannot pay to get through both hidden layers.
    // Removing the Corp's ability to rez the more expensive stops
    // makes attacking before its next income a live alternative.
    assert_ne!(p.pick().id, id("jailbreak").ok());
    p.game.corp.credits = 2;
    let v = p.observe();
    let (decision, scores) = crate::ranked(&v, &p.memory, p.context()).unwrap();
    let event = id("jailbreak").unwrap();
    assert_eq!(v.offers[decision.index].id, Some(event), "{scores:?}");
    assert_eq!(p.step().id, Some(event));
    assert_eq!(p.game.runner.clicks, 4);
    assert_eq!(p.memory.runs.event_refund(&p.observe(), Some(event)), 0);
    assert_eq!(p.pick().mode.as_deref(), Some("rd"));
}

#[test]
fn contest_the_exposed_campaign_before_collecting_another_payout() {
    let mut p = pilot(
        "starter-runner",
        json!({
            "corp":{"credits":22,"hand":vec!["hedge_fund";5],"deck":vec!["palisade";8],
                "scored":["offworld_office"],
                "discard":["nico_campaign","government_subsidy","seamless_launch","government_subsidy"]},
            "runner":{"credits":13,"deck":["unity"],
                "scored":["offworld_office","superconducting_hub"],
                "hand":["carmen","verbal_plasticity","carmen","smartware_distributor","telework_contract"],
                "discard":["vrcation","mayfly","mayfly","jailbreak","creative_commission",
                    "tread_lightly","vrcation","tread_lightly","overclock","sure_gamble","creative_commission","jailbreak"]},
            "rig":[{"id":"pennyshaver","counters":{"credit":1}},"cleaver","unity",
                {"id":"telework_contract","counters":{"credit":6}}],
            "servers":[{"id":"hq","ice":["palisade"]},{"id":"rd","ice":["bran_1_0"]},
                {"id":"remote2","root":[{"id":"urtica_cipher","rezzed":false}]},
                {"id":"remote3","ice":[{"id":"karuna","rezzed":false}],
                    "root":[{"id":"manegarm_skunkworks","rezzed":true}]},
                {"id":"remote4","root":[{"id":"nico_campaign","rezzed":true,"counters":{"credit":6}}]}]
        }),
    );
    p.game.turn = 8;
    p.game.serial = 16;
    p.opponent = registered("starter-corp");
    let campaign = p.game.server("remote4").unwrap().root[0].uid;
    let picked = p.step();
    assert_eq!(picked.server.as_deref(), Some("remote4"), "{picked:?}");
    settle(&mut p);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|piece| piece.uid == campaign)
    );
    assert_eq!(p.game.runner.credits, 11);
    assert_eq!(p.step().id, Some(id("telework_contract").unwrap()));
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 14);
    assert_eq!(p.game.runner.clicks, 2);
    let opening = p.pick();
    assert_eq!(opening.server.as_deref(), Some("hq"), "{opening:?}");
}

#[test]
fn price_the_next_rd_access_after_a_steal_and_a_paid_remote_trash() {
    let mut p = pilot(
        "starter-runner",
        json!({
            "corp":{"credits":19, "hand":["seamless_launch","palisade","diviner","tithe","whitespace"],
                "deck":["superconducting_hub","send_a_message","send_a_message","palisade",
                        "offworld_office","urtica_cipher","regolith_mining_license"],
                "scored":["offworld_office"],
                "discard":["nico_campaign","government_subsidy","seamless_launch","government_subsidy",
                           "nico_campaign","hedge_fund","hedge_fund","hedge_fund"]},
            "runner":{"credits":17,"hand":["cleaver"], "scored":["offworld_office","superconducting_hub"]},
            "rig":[{"id":"pennyshaver","counters":{"credit":1}},"cleaver","unity","smartware_distributor",
                   {"id":"red_team","counters":{"credit":12}},"carmen"],
            "servers":[{"id":"hq","ice":["palisade","karuna","bran_1_0",{"id":"tithe","rezzed":false}]},
                       {"id":"rd","ice":["bran_1_0"]},{"id":"archives","ice":[{"id":"diviner","rezzed":false}]},
                       {"id":"remote2","root":[{"id":"urtica_cipher","rezzed":false}]},
                       {"id":"remote3","ice":[{"id":"karuna","rezzed":false},{"id":"whitespace","rezzed":false}],
                            "root":[{"id":"manegarm_skunkworks","rezzed":false}]},
                       {"id":"remote5","root":[{"id":"regolith_mining_license","rezzed":true,"counters":{"credit":12}}]}]
        }),
    );
    p.game.turn = 13;
    p.game.serial = 26;
    p.game.corp.deck.truncate(7);
    p.game.runner.deck.truncate(5);
    p.opponent = registered("starter-corp");
    // The two older unrezzed roots have survived multiple Corp turns.
    // Treating both as new installations would put too much of the
    // remaining agenda probability in those remotes.
    let mut earlier = p.observe();
    earlier.turn = 5;
    earlier.servers.retain(|s| s.id != "remote5");
    p.memory = p.memory.observed(&earlier);
    p.game.phase = Phase::Start;
    // With no hand evidence, four HQ guards suggest that part
    // of the remaining inventory is being protected there. Earlier
    // sightings of misses shift that mass back to the R&D route.
    let view = p.observe();
    assert!(
        Seat::new(&view, &p.memory, p.context())
            .start_visit_goal()
            .is_none()
    );
    p.memory
        .knowledge
        .remember_public(&[], &["seamless_launch", "palisade", "diviner", "tithe"]);
    let pass = p.step();
    assert_eq!(pass.kind, "continue");
    assert!(p.memory.runs.following(trace7_rules::cards::Central::Rd));
    settle(&mut p);
    let opening = p.step();
    assert_eq!(opening.server.as_deref(), Some("rd"), "{opening:?}");
    settle(&mut p);
    assert_eq!((p.game.runner.points, p.game.runner.credits), (4, 9));
    assert_eq!(p.step().id, id("pennyshaver").ok());
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 12);
    let detour = p.step();
    assert_eq!(detour.server.as_deref(), Some("remote5"), "{detour:?}");
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 9);
    p.memory = serde_json::from_slice(&serde_json::to_vec(&p.memory).unwrap()).unwrap();
    let last = p.step();
    assert_eq!(last.server.as_deref(), Some("rd"), "{last:?}");
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
}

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
fn finish_three_centrals_for_a_winning_point_without_accessing_an_agenda() {
    let mut p = pilot(
        "spar-shaper",
        json!({
            "corp":{"deck":["hedge_fund"],"hand":["hedge_fund"]},
            "runner":{"credits":5,"hand":["notoriety","sure_gamble"]}
        }),
    );
    p.own = List::from([(id("notoriety").unwrap(), 3)]);
    p.game.runner.points = p.game.goal - 1;
    for n in 1..=3 {
        assert_eq!(p.step().kind, "run");
        settle(&mut p);
        assert_eq!(p.observe().central_runs.len(), n);
    }
    assert_eq!(p.step().id, id("notoriety").ok());
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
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
            "corp":{"identity":"weyland_consortium_built_to_last","hand":["hedge_fund", "ice_wall"]},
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
    let marked = p.game.rig[0].uid;
    let tool = p.game.handle(&p.game.rig[0]);
    assert_eq!(p.memory.runs.marked(&tool), Some(wall.as_str()));
    p.game.runner.credits = 5;
    p.game.runner.clicks = 4;
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 3);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == uid));
    assert!(p.game.runner.deck.iter().any(|c| c.uid == marked));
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

fn taxed_remote() -> Pilot {
    let mut p = pilot(
        "adv-criminal",
        json!({
            "corp":{"identity":"sync_everything_everywhere","credits":7,
                "hand":vec!["hedge_fund";5],"deck":vec!["enigma";25],"discard":["hedge_fund"]},
            "runner":{"identity":"mercury_chrome_libertador","credits":9,
                "deck":vec!["sure_gamble";27],
                "discard":["carpe_diem","transfer_of_wealth","jailbreak","cbi_raid"],
                "hand":["expert_schedule_analyzer","switchblade","carmen","backstitching","tread_lightly"]},
            "rig":["swift"],
            "servers":[{"id":"hq","ice":["wraparound"]},
                {"id":"rd","ice":[{"id":"tollbooth","rezzed":false},"enigma"]},
                {"id":"remote1","ice":[{"id":"turnpike","rezzed":false}],
                    "root":[{"id":"sansan_city_grid","rezzed":false}]}]
        }),
    );
    p.opponent = tag_list();
    p.game.turn = 4;
    p.game.serial = 8;
    p.game.goal = 7;
    p.game.corp.clicks = 0;
    p.roll = Some(0.83);
    p
}

#[test]
fn take_a_refunded_rez_tax_run_when_the_remote_is_already_funded() {
    let mut p = taxed_remote();
    assert_eq!(p.step().id, Some(id("tread_lightly").unwrap()));
    assert_eq!(p.game.runner.clicks, 4);
    assert_eq!(p.pick().mode.as_deref(), Some("remote1"));
}

#[test]
fn preserve_trash_money_when_a_single_trace_tag_is_cheaper_to_remove() {
    let mut p = taxed_remote();
    let ice = p.game.server("remote1").unwrap().ice[0].uid;
    p.choose(|a| a.id == Some(id("tread_lightly").unwrap()));
    p.choose(|a| a.mode.as_deref() == Some("remote1"));
    for _ in 0..20 {
        if p.observe().trace.is_some() {
            break;
        }
        if let Some(rez) = p
            .game
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Rez { uid, .. } if *uid == ice))
        {
            p.apply(rez);
        } else {
            p.pass();
        }
    }
    assert_eq!(p.game.side, Corp);
    p.apply(Action::Bid(0));
    assert_eq!(p.game.runner.credits, 7);
    assert_eq!(p.step().amount, Some(0));
    settle(&mut p);
    assert_eq!(p.game.runner.tags, 1);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|q| q.id == id("sansan_city_grid").unwrap())
    );
    assert_eq!(p.game.runner.credits, 2);
}

fn tagged_runner(cash: i16) -> Pilot {
    let mut p = pilot(
        "adv-criminal",
        json!({
            "corp":{"identity":"sync_everything_everywhere","credits":cash,
                "hand":vec!["hedge_fund";5],
                "discard":["hedge_fund","sansan_city_grid","hard_hitting_news"]},
            "runner":{"identity":"mercury_chrome_libertador","credits":2,"tags":3,
                "hand":["expert_schedule_analyzer","switchblade","carmen","backstitching"]},
            "rig":["swift"],
            "servers":[{"id":"hq","ice":["wraparound"]},
                {"id":"rd","ice":[{"id":"tollbooth","rezzed":false},"enigma"]},
                {"id":"remote1","ice":["turnpike",{"id":"resistor","rezzed":false}]}]
        }),
    );
    p.opponent = tag_list();
    p.game.turn = 6;
    p.game.serial = 12;
    p.game.goal = 7;
    p.game.corp.clicks = 0;
    p
}

#[test]
fn a_double_tag_finisher_needs_two_clicks_after_the_corp_funds_it() {
    // BOOM! costs four. One click for money still leaves two to play
    // the operation, but a second click for money makes it too late.
    let mut p = tagged_runner(2);
    assert_eq!(p.step().kind, "credit");
    settle(&mut p);
    assert_eq!(p.step().kind, "remove-tag");
    assert_eq!(p.game.runner.tags, 2);
    assert_eq!(p.game.runner.credits, 0);
    let p = tagged_runner(3);
    assert_eq!(p.pick().kind, "draw");
}

#[test]
fn preserve_draw_and_bypass_outs_over_reactive_tools_when_discarding() {
    let mut p = pilot(
        "adv-criminal",
        json!({
            "runner":{"tags":2,"credits":3,
                "hand":["expert_schedule_analyzer","switchblade","carmen","backstitching","lie_low","capybara","sure_gamble"]},
            "rig":["swift"],
            "servers":[{"id":"hq","ice":["wraparound"]},{"id":"rd","ice":["enigma"]},{"id":"remote1","ice":["turnpike"]}]
        }),
    );
    p.opponent = tag_list();
    p.game.phase = Phase::Discard;
    for expected in ["capybara", "expert_schedule_analyzer"] {
        assert_eq!(p.step().id, Some(id(expected).unwrap()));
    }
}

#[test]
fn an_unclearable_encounter_tag_requires_a_check_for_lethal_punishment() {
    for finish in [false, true] {
        let mut p = access_position(json!({
            "clicks":1,
            "runner":{"hand":["sure_gamble"],"credits":8},
            "corp":{"credits":9,"deck":["offworld_office"],"hand":["hedge_fund"]},
            "servers":[{"id":"rd","ice":[{"id":"data_raven","rezzed":true}]}]
        }));
        p.opponent = serde_json::from_value(json!({
            "offworld_office":3,"hedge_fund":3,"data_raven":3
        }))
        .unwrap();
        if finish {
            p.opponent.insert(id("scorched_earth").unwrap(), 1);
        }
        p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("rd"));
        for _ in 0..20 {
            if p.game.side == Runner
                && p.observe()
                    .offers
                    .iter()
                    .any(|a| matches!(a.toll, Some(trace7_rules::observation::Toll::Tags(_))))
            {
                break;
            }
            p.pass();
        }
        use trace7_rules::observation::Toll;
        assert_eq!(
            p.pick().toll,
            Some(if finish { Toll::EndRun } else { Toll::Tags(1) })
        );
    }
}

#[test]
fn keep_a_working_run_console_instead_of_paying_again_for_the_same_memory() {
    let p = access_position(json!({
        "runner":{"credits":3,"hand":["pennyshaver","tread_lightly","sure_gamble"]},
        "rig":["swift"]
    }));
    let v = p.observe();
    let a = v
        .offers
        .iter()
        .find(|a| a.kind == "play" && a.id == id("pennyshaver").ok())
        .unwrap();
    let seat = Seat::new(&v, &p.memory, p.context());
    assert!(seat.play(a) <= 0);
    assert_ne!(p.pick().id, id("pennyshaver").ok());
}

#[test]
fn choose_a_run_event_destination_with_the_grip_left_after_payment() {
    // Two remaining clicks cannot cover a lethal Byte at access. The
    // extra card or a short Corp treasury makes the same R&D safe.
    for (grip, corp, destination) in [(2, 4, "archives"), (3, 4, "rd"), (2, 3, "rd")] {
        let mut hand = vec!["sure_gamble"; grip];
        hand.push("clean_getaway");
        let mut p = access_position(json!({
            "clicks":3,
            "runner":{"credits":3,"hand":hand},
            "corp":{"credits":corp,"hand":[],"deck":["hedge_fund","project_atlas","byte"]}
        }));
        p.opponent = List::from([
            (id("byte").unwrap(), 1),
            (id("project_atlas").unwrap(), 1),
            (id("hedge_fund").unwrap(), 9),
        ]);
        p.choose(|a| a.kind == "play" && a.id == id("clean_getaway").ok());
        assert_eq!(p.game.runner.hand.len(), grip);
        assert_eq!(p.step().mode.as_deref(), Some(destination));
        settle(&mut p);
        assert_eq!(p.game.this_turn.successful.servers(), [destination]);
        assert_eq!((p.game.runner.credits, p.game.runner.clicks), (6, 2));
    }
}

#[test]
fn choose_the_income_run_using_the_defense_the_corp_can_buy() {
    for (corp, destination) in [(3, "archives"), (0, "rd")] {
        let mut p = access_position(json!({
            "clicks":2,
            "runner":{"credits":2,"hand":["dirty_laundry","sure_gamble","sure_gamble","sure_gamble"]},
            "corp":{"credits":corp,"hand":[],"deck":["hedge_fund","project_atlas","ice_wall","tollbooth"]},
            "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":false}]}]
        }));
        p.opponent = List::from([
            (id("ice_wall").unwrap(), 2),
            (id("tollbooth").unwrap(), 1),
            (id("project_atlas").unwrap(), 1),
            (id("hedge_fund").unwrap(), 9),
        ]);
        p.game.turn = 5;
        assert_eq!(p.step().id, id("dirty_laundry").ok());
        assert_eq!(p.step().mode.as_deref(), Some(destination));
        settle(&mut p);
        assert_eq!(p.game.runner.credits, 5);
        assert_eq!(p.step().id, id("sure_gamble").ok());
        settle(&mut p);
        assert_eq!(p.game.runner.credits, 9);
    }
}

#[test]
fn buy_a_remote_payout_only_with_a_run_that_can_collect_it() {
    let mut p = access_position(json!({
        "clicks":3,
        "runner":{"credits":2, "hand":["bank_job","sure_gamble","sure_gamble","sure_gamble"]},
        "corp":{"credits":0,"hand":[]},
        "servers":[{"id":"remote1","root":[{"id":"pad_campaign","rezzed":true}]}]
    }));
    let act = p.step();
    assert_eq!(act.id, id("bank_job").ok(), "{act:?}");
    settle(&mut p);
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 9);
    assert_eq!(p.step().id, id("sure_gamble").ok());
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 13);
}

#[test]
fn a_live_remote_prize_is_worth_more_than_an_optional_withdrawal() {
    let mut p = access_position(json!({
        "clicks":1, "runner":{"credits":4},"rig":[{"id":"bank_job","counters":{"credit":8}}],
        "corp":{"credits":0,"hand":[]},
        "servers":[{"id":"remote1","root":[{"id":"oaktown_renovation","rezzed":true,"counters":{"advancement":3}}]}]
    }));
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.runner.points, 2);
}

#[test]
fn restore_a_missing_breaker_through_archives_and_use_it_this_turn() {
    let mut p = access_position(json!({
        "clicks":2, "runner":{"credits":7,"hand":["retrieval_run","diesel","diesel","diesel"],"discard":["corroder"]},
        "corp":{"hand":[],"credits":1},
        "servers":[{"id":"remote1","ice":["ice_wall"],"root":[{"id":"oaktown_renovation","rezzed":true,"counters":{"advancement":3}}]}]
    }));
    assert_eq!(p.step().id, id("retrieval_run").ok());
    settle(&mut p);
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.runner.points, 2);
}

#[test]
fn a_turn_start_run_does_not_have_access_to_disabled_breakers() {
    use trace7_rules::{Event, Side::Runner, cards::Effect};
    let mut p = access_position(json!({
        "clicks":4,"runner":{"credits":9,"hand":["diesel","diesel","diesel"]},
        "corp":{"hand":["project_atlas"]},
        "rig":["jak_sinclair","corroder"],
        "servers":[{"id":"remote1","ice":["ice_wall"],"root":[{"id":"oaktown_renovation","rezzed":true,"counters":{"advancement":3}}]},
                   {"id":"rd","ice":["ice_wall"]}]
    }));
    p.game
        .ask(
            Runner,
            Runner,
            p.game.rig[0].uid,
            Effect::Resolve(Event::TurnStarted),
        )
        .unwrap();
    assert_eq!(p.step().answer, Some(true));
    assert_eq!(p.step().mode.as_deref(), Some("hq"));
    settle(&mut p);
    assert_eq!(p.game.runner.clicks, 4);
    assert_eq!(p.game.runner.points, 2);
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.runner.points, 4);
}

#[test]
fn a_stop_can_fund_a_transaction_and_reload_grip_without_a_breach() {
    let mut p = access_position(json!({
        "clicks":2,"runner":{"credits":3,"hand":["raindrops_cut_stone","sure_gamble","sure_gamble"],"deck":["diesel","diesel"]},
        "corp":{"credits":0,"hand":[]},
        "servers":[{"id":"rd","ice":["ice_wall"]}]
    }));
    assert_eq!(p.step().id, id("raindrops_cut_stone").ok());
    assert_eq!(p.step().mode.as_deref(), Some("rd"));
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 5);
    assert_eq!(p.game.runner.hand.len(), 3);
    assert_eq!(p.step().id, id("sure_gamble").ok());
}
