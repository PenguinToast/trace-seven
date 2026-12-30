//! Replay the public decision inputs in tests/ai/missionPolicy.test.ts.
//! Synthetic offers are limited to deliberately narrowed menus (e.g. one
//! prompted choice at a cache). Rules fixtures supply normal click actions.
use super::{pilot::Pilot, *};
use serde_json::{Value, json};
use trace7_rules::observation::{OfferKind, PickPurpose};
use trace7_rules::{
    Side::{Corp, Runner},
    id,
    mission::{MissionView, Progress},
    observation::{HeistIce as Ice, HeistJob as Job, HeistPlan as Plan, Raid, Run},
};

fn board(side: Role, mut fields: Value) -> Observation {
    let mut base = json!({
        "side":side,"clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8]}
    });
    for (name, v) in fields.as_object_mut().unwrap() {
        if let Some(seat) = v.as_object_mut() {
            base[name].as_object_mut().unwrap().append(seat);
        } else {
            base[name] = v.take();
        }
    }
    let mut p = Pilot::open(base);
    p.game.turn = 1;
    p.game.serial = 2;
    p.game.goal = 6;
    p.game.phase = trace7_rules::Phase::Action;
    p.observe()
}
fn pick(v: &Observation) -> &Offer {
    pick_with(v, &Memory::default())
}
fn pick_with<'a>(v: &'a Observation, m: &Memory) -> &'a Offer {
    let ctx = Context {
        level: ARCHITECT,
        practice: true,
        ..Default::default()
    };
    let a = decide(v, m, ctx).unwrap();
    &v.offers[a.index]
}
fn job(job: Job, progress: u8, targets: &[&str]) -> Raid {
    Raid {
        job,
        edition: 0,
        progress,
        targets: targets.iter().map(|&s| s.into()).collect(),
        pushing: false,
        contract: None,
        system_target: None,
        project: None,
        plan: None,
        ice: None,
        boons: vec![],
        systems: Default::default(),
        express_server: None,
        repeat_targets: vec![],
        probe_installed: false,
    }
}
fn mission(progress: Progress, targets: &[&str]) -> Option<MissionView> {
    Some(MissionView {
        progress,
        targets: targets.iter().map(|&s| s.into()).collect(),
    })
}
fn offer(kind: &'static str) -> Offer {
    Offer {
        kind: OfferKind::from_key(kind).unwrap(),
        ..Default::default()
    }
}
fn modes(options: &[&str]) -> Vec<Offer> {
    options
        .iter()
        .map(|s| Offer {
            mode: Some((*s).to_owned()),
            ..offer("choice")
        })
        .collect()
}
fn remembered(v: &Observation, site: &str, n: u8) -> Memory {
    serde_json::from_value(json!({"runs":{"turn":v.turn,"visits":{(site):n},"reached":[site]}}))
        .unwrap()
}
fn card(name: &str) -> Seen {
    Seen {
        id: Some(id(name).unwrap()),
        uid: name.into(),
        ..Default::default()
    }
}

#[test]
fn seal_values_even_a_repeated_empty_archives_breach() {
    let mut v = board(Runner, json!({}));
    let m = remembered(&v, "archives", 2);
    v.mission = mission(Progress::Seal(2, 2), &["archives"]);
    assert_eq!(pick_with(&v, &m).server.as_deref(), Some("archives"));
    v.mission = None;
    assert_ne!(pick_with(&v, &m).server.as_deref(), Some("archives"));
}
#[test]
fn receipt_installs_the_answer_to_the_known_final_ice() {
    let mut v = board(
        Runner,
        json!({"runner":{"hand":["cleaver"]},
        "servers":[{"id":"archives","ice":[{"id":"palisade","rezzed":true}]}]}),
    );
    v.mission = mission(Progress::Receipt([1]), &["archives"]);
    assert_eq!(pick(&v).card.as_ref(), Some(&v.hand[0].uid));
}
#[test]
fn license_clears_the_tag_then_ends_the_turn_immediately() {
    let mut v = board(Runner, json!({"runner":{"tags":1}}));
    v.mission = mission(Progress::License(2, 1, 1), &[]);
    v.runner.points = 2;
    assert_eq!(pick(&v).kind, "remove-tag");
    v.runner.tags = 0;
    v.mission = mission(Progress::License(2, 1, 0), &[]);
    v.offers.push(offer("end-turn"));
    assert_eq!(pick(&v).kind, "end-turn");
}
#[test]
fn defend_an_empty_vault_instead_of_an_ordinary_central() {
    let mut v = board(Corp, json!({"corp":{"hand":["palisade"]}}));
    v.mission = mission(Progress::Vault(1, 0), &["hq"]);
    assert_eq!(pick(&v).server.as_deref(), Some("hq"));
    v.mission = None;
    assert_ne!(pick(&v).server.as_deref(), Some("hq"));
}
#[test]
fn seal_preserves_the_budget_for_the_inner_stop() {
    let mut v = board(
        Corp,
        json!({"corp":{"credits":6},
        "servers":[{"id":"archives","ice":[{"id":"palisade","rezzed":false},{"id":"bran_1_0","rezzed":false}]}]}),
    );
    v.mission = mission(Progress::Seal(2, 2), &["archives"]);
    for (position, expected) in [(2, "continue"), (1, "rez")] {
        let ice = &v.servers.iter().find(|s| s.id == "archives").unwrap().ice[position - 1];
        let mut seen = card(ice.id.unwrap().name());
        seen.uid = ice.uid.clone();
        v.run = Some(Run {
            position,
            server: "archives".into(),
            phase: "approach-ice",
            ice: Some(seen),
            ..Default::default()
        });
        v.offers = vec![
            Offer {
                card: Some(ice.uid.clone()),
                id: ice.id,
                credit_cost: i64::from(ice.id.unwrap().card().cost.unwrap()),
                ..offer("rez")
            },
            offer("continue"),
        ];
        assert_eq!(pick(&v).kind, expected);
    }
}
#[test]
fn the_ballots_agenda_uses_a_new_scoring_server() {
    let mut v = board(
        Corp,
        json!({"corp":{"hand":["project_yagi_uda"]},
        "servers":[{"id":"remote1","ice":["palisade"]},{"id":"remote2","ice":["palisade"]}]}),
    );
    v.mission = mission(Progress::Ballots([1]), &["remote2"]);
    let action = pick(&v);
    assert_eq!(action.id, Some(id("project_yagi_uda").unwrap()));
    assert_ne!(action.server.as_deref(), Some("remote1"));
}
#[test]
fn pinhole_reaches_the_last_known_trashable_root_through_a_different_server() {
    let mut v = board(
        Runner,
        json!({"runner":{"hand":["pinhole_threading"]},
        "servers":[{"id":"remote1","ice":[{"id":"palisade","rezzed":true}],"root":[{"id":"nico_campaign","rezzed":true}]}]}),
    );
    v.mission = mission(Progress::Envelopes([2]), &["remote1"]);
    assert_eq!(pick(&v).card.as_ref(), Some(&v.hand[0].uid));
}

#[test]
fn cache_risk_needs_earned_ice_intel_a_matching_breaker_and_time_to_recover() {
    let mut v = board(
        Runner,
        json!({"corp":{"identity":"jinteki_restoring_humanity"},
        "runner":{"hand":vec!["sure_gamble";3]},"rig":["unity"],
        "servers":[{"id":"remote1","root":["urtica_cipher"],"ice":[{"id":"n_pot","rezzed":false}]}]}),
    );
    v.turn = 2;
    v.phase = "choice";
    v.heist = Some(job(Job::Lab, 2, &[]));
    v.offers = modes(&["push", "extract"]);
    let mode = |v: &Observation| pick(v).mode.clone().unwrap();
    assert_eq!(mode(&v), "extract");
    v.heist.as_mut().unwrap().ice = Some(Ice::Barrier);
    assert_eq!(mode(&v), "extract");
    v.heist.as_mut().unwrap().ice = Some(Ice::CodeGate);
    assert_eq!(mode(&v), "push");
    v.turn = 4;
    assert_eq!(mode(&v), "extract");
}
#[test]
fn blackout_refills_the_grip_if_two_removals_are_unaffordable() {
    let mut v = board(
        Runner,
        json!({"clicks":2,"corp":{"identity":"nbn_reality_plus"},
        "runner":{"hand":vec!["sure_gamble";2],"tags":2,"credits":2}}),
    );
    v.heist = Some(Raid {
        plan: Some(Plan::Blackout),
        ..job(Job::Lab, 1, &[])
    });
    assert_eq!(pick(&v).kind, "draw");
    v.runner.credits = 4;
    assert_eq!(pick(&v).kind, "remove-tag");
}
#[test]
fn the_first_dreamnet_draw_covers_access_damage_but_not_ice_on_the_way_in() {
    let f = |defended: bool| {
        let mut v = board(
            Runner,
            json!({"corp":{"identity":"jinteki_restoring_humanity"},
            "runner":{"hand":["sure_gamble"]},"rig":["dreamnet",{"id":"airbladex_jsrf_ed","counters":{"power":1}}],
            "servers":[{"id":"remote1","ice":if defended{json!([{"id":"karuna","rezzed":true}])}else{json!([])},
                        "root":[{"id":"urtica_cipher","counters":{"advancement":1}}]}]}),
        );
        v.heist = Some(Raid {
            plan: Some(Plan::Damage),
            ..job(Job::Hq, 0, &[])
        });
        v.offers
            .retain(|a| a.kind == "draw" || a.server.as_deref() == Some("remote1"));
        v
    };
    let v = f(false);
    assert_eq!(pick(&v).server.as_deref(), Some("remote1"));
    assert_eq!(pick_with(&v, &remembered(&v, "hq", 1)).kind, "draw");
    assert_eq!(pick(&f(true)).kind, "draw");
}
#[test]
fn a_damage_plan_needs_grip_outside_runs_even_with_airbladex() {
    let mut v = board(
        Runner,
        json!({"clicks":1,"corp":{"identity":"jinteki_restoring_humanity"},
        "runner":{"hand":["sure_gamble"]},"rig":["airbladex_jsrf_ed"]}),
    );
    v.heist = Some(Raid {
        plan: Some(Plan::Damage),
        ..job(Job::Hq, 0, &[])
    });
    assert_eq!(pick(&v).kind, "draw");
    let mut empty = board(
        Runner,
        json!({"clicks":1,"corp":{"identity":"jinteki_restoring_humanity"},
        "runner":{"hand":["sure_gamble","ashen_epilogue"],"deck":[],"discard":vec!["sure_gamble";12]},"rig":["airbladex_jsrf_ed"]}),
    );
    empty.heist = v.heist;
    assert_eq!(pick(&empty).card.as_ref(), Some(&empty.hand[1].uid));
}
#[test]
fn headquarters_trash_interest_depends_on_remaining_value_free_trash_and_sabotage() {
    let mut v = board(
        Runner,
        json!({"corp":{"identity":"jinteki_restoring_humanity","credits":2},
        "runner":{"identity":"zahya_sadeghi_versatile_smuggler","hand":vec!["cleaver";5],"credits":2},
        "rig":[{"id":"azimat","counters":{"credit":2}}],
        "servers":[{"id":"remote1","root":[{"id":"nico_campaign","rezzed":true,"counters":{"credit":9}}]}]}),
    );
    v.heist = Some(job(Job::Hq, 0, &[]));
    v.offers.retain(|a| a.kind == "run");
    let root = v.servers.iter().position(|s| s.id == "remote1").unwrap();
    let target = |v: &Observation| pick(v).server.clone().unwrap();
    assert_eq!(target(&v), "remote1");
    v.servers[root].root[0].counters.credit = 3;
    assert_eq!(target(&v), "rd");
    v.servers[root].root[0].counters.credit = 9;
    v.rig[0].counters.credit = 0;
    v.runner.credits = 3;
    assert_eq!(target(&v), "rd");
    v.rig.push(card("cacophony"));
    assert_eq!(target(&v), "remote1");
}

#[test]
fn warehouse_redraw_and_tutor_follow_the_required_lane_over_an_optional_sentry() {
    for (corp, matching, other) in [
        ("weyland_consortium_built_to_last", "makler", "sang_kancil"),
        ("haas_bioroid_precision_design", "sang_kancil", "makler"),
    ] {
        let mut v = board(
            Runner,
            json!({"corp":{"identity":corp},
            "runner":{"identity":"zahya_sadeghi_versatile_smuggler","hand":["docklands_pass","tailgate",matching,"verbal_plasticity","side_hustle"]},
            "servers":[{"id":"remote1","root":["regolith_mining_license"],"ice":[{"id":"drafter","rezzed":true}]},{"id":"hq","ice":[{"id":"palisade","rezzed":false}]}]}),
        );
        v.heist = Some(Raid {
            edition: 15,
            ..job(Job::Warehouse, 0, &["archives"])
        });
        v.phase = "mulligan";
        v.offers = vec![offer("keep"), offer("mulligan")];
        assert_eq!(pick(&v).kind, "keep", "{corp} should keep {matching}");
        v.hand[2] = card(other);
        assert_eq!(pick(&v).kind, "mulligan");
        v.phase = "choice";
        v.heist = Some(Raid {
            edition: 15,
            ..job(Job::Warehouse, 1, &["hq"])
        });
        v.focus = Some(card("mutual_favor"));
        v.offers = ["carmen", matching, other]
            .map(|p| Offer {
                id: Some(id(p).unwrap()),
                ..offer("choice")
            })
            .into();
        assert_eq!(pick(&v).id, Some(id(matching).unwrap()));
    }
}

#[test]
fn relay_redraw_uses_the_second_guard_revealed_by_the_report() {
    // The reference fixture prepends cards. Makler is pinned, so only
    // Carmen can contribute a new lane among the three loose cards.
    let mut v = board(
        Runner,
        json!({"corp":{"identity":"weyland_consortium_built_to_last"},
        "runner":{"identity":"zahya_sadeghi_versatile_smuggler",
        "hand":["docklands_pass","makler","carmen","verbal_plasticity","side_hustle"]}}),
    );
    v.phase = "mulligan";
    v.offers = vec![offer("keep"), offer("mulligan")];
    for (ice, action) in [(Ice::Sentry, "keep"), (Ice::Barrier, "mulligan")] {
        v.heist = Some(Raid {
            edition: 15,
            ice: Some(ice),
            ..job(Job::Relay, 0, &["hq", "rd"])
        });
        assert_eq!(pick(&v).kind, action);
    }
}

#[test]
fn a_paywall_tag_can_wait_for_bellona_but_blackout_on_the_last_click_cannot() {
    let mut v = board(
        Runner,
        json!({"corp":{"identity":"nbn_reality_plus"},
        "runner":{"tags":1,"credits":4,"hand":vec!["unity";4]},
        "servers":[{"id":"remote1","root":["bellona"]}]}),
    );
    v.heist = Some(Raid {
        plan: Some(Plan::Paywall),
        ..job(Job::Hq, 0, &[])
    });
    let slot = &v.servers.iter().find(|s| s.id == "remote1").unwrap().root[0];
    let m=serde_json::from_value(json!({"knowledge":{"side":"runner","roots":{(slot.uid.clone()):"bellona"},"root_turn":v.turn}})).unwrap();
    assert_eq!(pick_with(&v, &m).kind, "credit");
    v.runner.credits = 5;
    assert_eq!(pick_with(&v, &m).server.as_deref(), Some("remote1"));
    v.heist.as_mut().unwrap().plan = Some(Plan::Blackout);
    v.runner.credits = 4;
    v.runner.clicks = 1;
    assert_eq!(pick_with(&v, &m).kind, "remove-tag");
}

#[test]
fn the_last_relay_click_protects_the_grip_unless_the_breach_wins_now() {
    let mut v = board(
        Runner,
        json!({"clicks":1,"corp":{"identity":"nbn_reality_plus"},
        "runner":{"tags":1,"credits":3,"hand":vec!["unity";3]}}),
    );
    v.heist = Some(job(Job::Relay, 0, &["hq", "rd"]));
    assert_eq!(pick(&v).kind, "remove-tag");
    v.heist = Some(job(Job::Relay, 1, &["rd"]));
    assert_eq!(pick(&v).server.as_deref(), Some("rd"));
}

#[test]
fn bankhar_declines_a_blind_hit_then_remembers_the_visible_barrier_for_one_turn() {
    let open = |rezzed| {
        board(
            Runner,
            json!({"corp":{"identity":"haas_bioroid_precision_design"},
        "runner":{"hand":["unity","unity"]},"rig":["tsakhia_bankhar_gantulga"],
        "servers":[{"id":"remote1","root":[{"id":"offworld_office","faceup":true}],"ice":[{"id":"palisade","rezzed":rezzed}]}]}),
        )
    };
    let mut m = Memory::default();
    let ctx = Context {
        level: ARCHITECT,
        practice: true,
        ..Default::default()
    };
    for (rezzed, want) in [(false, "decline"), (true, "remote1")] {
        let mut v = open(rezzed);
        v.phase = "choice";
        let mut focus = card("tsakhia_bankhar_gantulga");
        focus.uid = v.rig[0].uid.clone();
        v.focus = Some(focus);
        v.offers = modes(&["remote1", "decline"]);
        for a in &mut v.offers {
            a.pick_purpose = Some(PickPurpose::TargetServer);
        }
        let picked = decide(&v, &m, ctx).unwrap();
        assert_eq!(v.offers[picked.index].mode.as_deref(), Some(want));
        m = picked.memory;
    }
    assert_eq!(m.runs.bankhar.as_deref(), Some("remote1"));
    let mut v = open(true);
    let picked = decide(&v, &m, ctx).unwrap();
    assert_eq!(v.offers[picked.index].server.as_deref(), Some("remote1"));
    v.turn += 1;
    assert!(
        decide(&v, &picked.memory, ctx)
            .unwrap()
            .memory
            .runs
            .bankhar
            .is_none()
    );
}
