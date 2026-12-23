//! The reference setups deal the objective and any intel directly into
//! a small board. Only the registered Runner list is given to the policy.
use super::*;
use trace7_heist::{
    Ice,
    opponent::Profile,
    setup::{Central, Guards, Intel},
};

pub(in crate::runner::fixtures::actions) fn prep(
    job: Job,
    n: u64,
    setup: Value,
    ice: Option<Ice>,
) -> Pilot {
    let mut p = pilot("spar-criminal", setup);
    let signature = id("docklands_pass").unwrap();
    let entry = match job {
        Job::Lab | Job::Sluice if n == 1 => Job::Warehouse,
        Job::Evidence | Job::Warehouse if n == 2 => Job::Vault,
        _ => job,
    };
    let mut route = Route::deal(n, None, signature, None, entry).unwrap();
    route.job = job;
    let intel = ice.map(|ice| Intel {
        profile: Profile {
            plan: Plan::Paywall,
            ice,
        },
        guards: Guards {
            hq: None,
            rd: None,
            archives: None,
        },
        known: vec![Central::Rd],
    });
    let mut attempt = criminal(route, signature, 1);
    if job == Job::Lab && n == 1 {
        attempt.route.stage = 2;
    }
    p.game.heist = Some(Raid::new(attempt, intel));
    p
}

#[test]
fn fund_a_blocked_run_or_remove_the_steal_tax_before_a_central_sequence() {
    for tax in [false, true] {
        let servers = if tax {
            json!([{"id":"remote1","root":[{"id":"magistrate_revontulet","rezzed":true}]}])
        } else {
            json!([{"id":"rd","ice":["maskirovka"]}])
        };
        let p = headquarters(
            json!({
                "corp":{"identity":"nbn_reality_plus","hand":["hedge_fund"]},
                "runner":{"credits":4,"hand":["sure_gamble","sure_gamble","deep_dive"]},
                "rig":["jeitinho"],"servers":servers
            }),
            &[],
            None,
        );
        assert_eq!(p.game.rig[0].id.name(), "jeitinho");
        if tax {
            assert!(p.game.server("remote1").unwrap().root[0].rezzed);
            assert_eq!(p.pick().server.as_deref(), Some("remote1"));
        } else {
            assert!(p.game.server("rd").unwrap().ice[0].rezzed);
            assert_eq!(p.pick().kind, "credit");
        }
    }
}

#[test]
fn save_the_cost_of_a_fracter_when_the_rig_already_covers_the_lab() {
    let mut p = prep(
        Job::Lab,
        1,
        json!({
            "clicks":3,
            "corp":{"identity":"jinteki_restoring_humanity","credits":9},
            "runner":{"identity":"zahya_sadeghi_versatile_smuggler","credits":11,
                "hand":["makler","tailgate","swift","docklands_pass"]},
            "rig":["carmen","sang_kancil"],
            "servers":[{"id":"rd","ice":[{"id":"n_pot","rezzed":false}]}]
        }),
        None,
    );
    assert!(!p.game.server("rd").unwrap().ice[0].rezzed);
    assert_eq!(p.game.rig.len(), 2);
    if p.pick().kind == "credit" {
        p.step();
        settle(&mut p);
    }
    assert_eq!(p.pick().server.as_deref(), Some("rd"));
    assert!(p.game.runner.credits >= 11);
}

#[test]
fn earn_credits_then_tutor_from_the_objective_and_unrevealed_guard() {
    for job in [Job::Lab, Job::Warehouse] {
        let mut p = prep(
            job,
            2,
            json!({
                "corp":{"identity":"jinteki_restoring_humanity"},
                "runner":{"identity":"zahya_sadeghi_versatile_smuggler","credits":7,
                    "hand":["mutual_favor","sure_gamble","docklands_pass"],"deck":["makler","sang_kancil"]},
                "rig":["carmen"],
                "servers":[{"id":"rd","ice":[{"id":"n_pot","rezzed":false}]},
                    {"id":"hq","ice":[{"id":"palisade","rezzed":false}]}]
            }),
            None,
        );
        for lane in ["hq", "rd"] {
            assert!(!p.game.server(lane).unwrap().ice[0].rezzed);
        }
        let gamble = p.game.handle(&p.game.runner.hand[1]);
        let tutor = p.game.handle(&p.game.runner.hand[0]);
        let wall = p.game.runner.deck[0].uid;
        let gate = p.game.runner.deck[1].uid;
        assert_eq!(p.step().card, Some(gamble), "{job:?}");
        settle(&mut p);
        if job == Job::Warehouse {
            assert_eq!(p.step().server.as_deref(), Some("archives"));
            settle(&mut p);
        }
        assert_eq!(p.step().card, Some(tutor), "{job:?}");
        settle(&mut p);
        if job == Job::Warehouse {
            assert!(p.game.rig.iter().any(|p| p.uid == wall));
        } else {
            let found = p
                .game
                .runner
                .hand
                .iter()
                .find(|p| p.uid == gate)
                .expect("the decoder was tutored");
            assert_eq!(p.pick().card, Some(p.game.handle(found)));
        }
    }
}

#[test]
fn relay_intel_changes_the_first_breach_and_the_tutored_breaker() {
    for ice in [Ice::Barrier, Ice::Sentry] {
        let (first, second, other, tool) = if ice == Ice::Barrier {
            ("hq", "rd", "n_pot", "sang_kancil")
        } else {
            ("rd", "hq", "f2p", "carmen")
        };
        let mut p = prep(
            Job::Relay,
            6,
            json!({
                "corp":{"identity":"nbn_reality_plus"},
                "runner":{"identity":"zahya_sadeghi_versatile_smuggler","credits":7,
                    "hand":["mutual_favor","sure_gamble","docklands_pass"],"deck":["carmen","sang_kancil"]},
                "rig":["makler"],
                "servers":[{"id":first,"ice":[{"id":"gold_farmer","rezzed":false}]},
                    {"id":second,"ice":[{"id":other,"rezzed":false}]}]
            }),
            Some(ice),
        );
        for lane in [first, second] {
            assert!(!p.game.server(lane).unwrap().ice[0].rezzed);
        }
        for expected in ["sure_gamble", first, "mutual_favor", second] {
            let choice = p.step();
            assert_eq!(
                choice.id.map(|p| p.name()).or(choice.server.as_deref()),
                Some(expected),
                "{ice:?}"
            );
            settle(&mut p);
        }
        assert!(p.game.rig.iter().any(|p| p.id.name() == tool));
        assert_eq!(p.game.heist_view(true).unwrap().progress, 2);
    }
}

#[test]
fn evidence_scout_and_trash_count_toward_different_goals() {
    let mut p = prep(
        Job::Evidence,
        2,
        json!({
            "corp":{"identity":"nbn_reality_plus"},
            "runner":{"credits":3},
            "servers":[{"id":"remote1","root":["offworld_office"]},
                {"id":"remote2","root":["daily_quest"]}]
        }),
        None,
    );
    let asset = p.game.server("remote2").unwrap().root[0].uid;
    p.apply(Action::Run("remote1".into()));
    settle(&mut p);
    assert_eq!(p.game.heist_view(true).unwrap().progress, 1);
    let scout = p.step().server.unwrap();
    assert!(matches!(scout.as_str(), "hq" | "rd"));
    settle(&mut p);
    assert!(
        p.game
            .heist_view(true)
            .unwrap()
            .scouted
            .unwrap()
            .iter()
            .any(|s| s.name() == scout)
    );
    p.apply(Action::Run("remote2".into()));
    settle(&mut p);
    assert!(p.game.corp.discard.iter().any(|c| c.uid == asset));
    assert_eq!(p.game.heist_view(true).unwrap().progress, 2);
}

#[test]
fn clear_two_tags_or_refill_the_grip_and_keep_the_event_for_a_single_tag() {
    for tags in 0..=2 {
        let mut p = headquarters(
            json!({
                "clicks":2,
                "corp":{"identity":"nbn_reality_plus"},
                "runner":{"identity":"zahya_sadeghi_versatile_smuggler","credits":4,"tags":tags,"hand":["lie_low"]}
            }),
            &[],
            None,
        );
        let event = p.game.handle(&p.game.runner.hand[0]);
        let first = p.step();
        if tags == 1 {
            assert_eq!(first.kind, "remove-tag");
        } else {
            assert_eq!(first.card, Some(event), "tags {tags}");
        }
        settle(&mut p);
        assert_eq!(p.game.runner.tags, 0);
        assert_eq!(p.game.runner.hand.len(), [4, 1, 0][tags]);
        assert_eq!(p.game.runner.credits, if tags == 1 { 2 } else { 3 });
    }
}

#[test]
fn reserve_a_counter_when_the_next_run_can_charge_the_account() {
    let mut p = headquarters(
        json!({
            "corp":{"identity":"jinteki_restoring_humanity","deck":["offworld_office"]},
            "runner":{"identity":"captain_padma_isbister_intrepid_explorer","hand":vec!["cleaver";5]},
            "rig":[{"id":"coalescence","counters":{"power":2}},"cleaver"],
            "servers":[{"id":"rd","ice":["palisade"]}]
        }),
        &[],
        None,
    );
    p.own = registered("spar-shaper");
    let bank = p.game.rig[0].uid;
    let payday = p.game.handle(&p.game.rig[0]);
    let agenda = p.game.corp.deck[0].uid;
    assert!(p.game.server("rd").unwrap().ice[0].rezzed);
    // The reference pilot sees paid abilities and clicks together.
    p.game.phase = Phase::Response;
    p.game.combine().unwrap();
    assert_eq!(p.step().card, Some(payday));
    settle(&mut p);
    assert_eq!(p.game.piece(bank).unwrap().power, 1);
    p.game.runner.credits = 0;
    assert_eq!(p.step().server.as_deref(), Some("rd"));
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|p| p.uid == agenda));
    assert_eq!(p.game.piece(bank).unwrap().power, 1);
}
