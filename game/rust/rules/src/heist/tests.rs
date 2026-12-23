use super::*;
use crate::{
    Action, Server, id,
    test_support::{restore, table},
};
use Side::{Corp, Runner as Solver};
use serde_json::json;
use trace7_heist::{
    Ice, Route,
    loadout::{Loadout, Runner},
    opponent::{Opponent, Plan, Profile},
    setup::Guards,
};

pub(super) fn starter_kit(signature: PrintId, kit_count: u8) -> Loadout {
    Loadout {
        runner: Runner::Criminal,
        signature,
        loot: vec![],
        kit_count: Some(kit_count),
        guests: vec![],
        suppliers: vec![],
        lender: None,
        lead: None,
        sideboard: None,
        gear: None,
    }
}

fn raid(job: Job) -> Game {
    let mut g = table();
    g.goal = 7;
    let signature = id("docklands_pass").unwrap();
    let mut route = Route::deal(1, None, signature, None, Job::Warehouse).unwrap();
    route.job = job;
    let kit = starter_kit(signature, 1);
    if job == Job::Evidence {
        route.attempt = 7;
        route.sites.iter_mut().find(|s| s.job == job).unwrap().audit = true;
        let mut agenda = g.corp.deck.pop().unwrap();
        agenda.id = id("offworld_office").unwrap();
        g.servers.push(Server {
            id: "remote1".into(),
            ice: vec![],
            root: vec![agenda],
        });
    }
    let attempt = Attempt::new(route, kit, Opponent::choose("raid", None, &[]), 2).unwrap();
    g.heist = Some(Raid::new(
        attempt,
        Some(Intel {
            profile: Profile {
                plan: Plan::Rush,
                ice: Ice::Barrier,
            },
            guards: Guards {
                hq: Some(id("palisade").unwrap()),
                rd: None,
                archives: None,
            },
            known: vec![Central::Hq],
        }),
    ));
    if job == Job::Evidence {
        g.begin_raid().unwrap();
    }
    g
}

fn breach(g: &mut Game, server: &str) {
    g.begin_raid_breach(server).unwrap();
    g.complete_raid_breach();
}

#[test]
fn only_current_breaches_count_and_only_runner_receives_the_report() {
    let mut g = raid(Job::Evidence);
    let initial = json!(g.heist_view(true));
    assert_eq!(initial["scouts"], json!({"hq":"palisade"}));
    assert_eq!(initial["projectAdvancement"], 2);
    assert_eq!(initial["progress"], 0);
    assert_eq!(initial["targets"], json!(["hq", "rd", "remote1"]));
    breach(&mut g, "rd");
    breach(&mut g, "rd");
    let g = restore(&g);
    let own = json!(g.heist_view(true));
    let public = json!(g.heist_view(false));
    assert_eq!(own["progress"], 1);
    assert_eq!(own["targets"], json!(["hq", "remote1"]));
    assert_eq!(own["scouts"], json!({"hq":"palisade","rd":null}));
    assert_eq!(public["scouted"], json!(["rd"]));
    for field in ["scouts", "plan", "ice"] {
        assert!(public.get(field).is_none());
    }
    assert_eq!(public["intel"], json!([]));
    assert_eq!(g.goal_for(Corp), 4);
    assert_eq!(g.goal_for(Solver), 7);
}

#[test]
fn audit_tracks_a_facedown_trash_but_not_a_return_through_hq() {
    let mut g = raid(Job::Evidence);
    let uid = g.server("remote1").unwrap().root[0].uid;
    g.trash_installed(None, uid).unwrap();
    assert_eq!(g.heist_view(false).unwrap().project, Some(Status::Archives));
    let mut copy = g.take(uid).unwrap();
    g.rotate(&mut copy);
    copy.advancement = 3;
    g.server_mut("remote1").unwrap().root.push(copy);
    g.observe_raid();
    let g = restore(&g);
    let view = g.heist_view(true).unwrap();
    assert_eq!(view.project, Some(Status::Unknown));
    assert!(view.project_advancement.is_none());
    assert_eq!(view.targets, ["hq", "rd"]);
}

#[test]
fn audit_reward_survives_reload_and_a_winning_steal_defaults_to_publish() {
    let mut g = raid(Job::Evidence);
    let uid = g.server("remote1").unwrap().root[0].uid;
    breach(&mut g, "hq");
    g.begin_raid_breach("rd").unwrap();
    let mut instant = restore(&g);
    instant.runner.points = 5;
    instant.award(uid, Solver).unwrap();
    assert_eq!(instant.winner, Some(Solver));
    assert_eq!(
        instant.heist_view(true).unwrap().payload,
        Some(Payload::Publish)
    );
    g.award(uid, Solver).unwrap();
    g.complete_raid_breach();
    g.settle().unwrap();
    let mut g = restore(&g);
    assert_eq!(g.side, Solver);
    assert_eq!(
        g.actions(),
        [
            Action::RaidPayout(Payload::Sell),
            Action::RaidPayout(Payload::Publish)
        ]
    );
    g.apply(Action::RaidPayout(Payload::Sell)).unwrap();
    assert_eq!(g.winner, Some(Solver));
    assert_eq!(g.reason.as_deref(), Some("bonusSecured"));
    assert_eq!(g.heist.unwrap().attempt().payload, Some(Payload::Sell));
}

#[test]
fn ordered_visits_relay_timeout_and_run_end_losses() {
    let mut g = raid(Job::Warehouse);
    breach(&mut g, "hq");
    breach(&mut g, "archives");
    assert_eq!(g.heist_view(false).unwrap().targets, ["hq"]);
    breach(&mut g, "hq");
    assert_eq!(g.winner, None);
    g.win(Corp, "flatline");
    g.raid_exit();
    assert_eq!(g.winner, Some(Corp));

    let mut g = raid(Job::Relay);
    assert_eq!(g.goal_for(Corp), 7);
    breach(&mut g, "rd");
    g.end_raid_turn().unwrap();
    breach(&mut g, "hq");
    assert_eq!(g.heist_view(false).unwrap().progress, 1);
    g.turn = 3;
    g.end_raid_turn().unwrap();
    assert_eq!(g.winner, Some(Corp));
    assert_eq!(g.reason.as_deref(), Some("lockdown"));
}
