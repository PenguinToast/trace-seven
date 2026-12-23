//! The frozen positions contain an active Heist site and installed systems,
//! not the preceding campaign. Reconstruct only that raid. Use the standard
//! test loadout for unused campaign fields and never redeal the frozen cards.
use super::{Game, Side, Value, id, json};
use trace7_heist::{
    Attempt, Job, Route, Site, System,
    loadout::{Loadout, Runner},
    opponent::{Division, Faction, Opponent},
};
use trace7_live::Checkpoint;
use trace7_rules::{Uid, cards::heist::design, heist::Raid};

pub(super) fn restore(g: &mut Game, match_info: &Value, saved: &Checkpoint<'_>) {
    let h = saved.root.get("heist").unwrap().to_json();
    assert_eq!(h["job"], match_info["job"]);
    let job = serde_json::from_value::<Job>(h["job"].clone()).unwrap();
    assert!(matches!(job, Job::Warehouse | Job::Evidence | Job::Hq));
    let sites = h
        .get("site")
        .map(|s| {
            let site = serde_json::from_value::<Site>(s.clone()).unwrap();
            assert_eq!(site.job, job);
            site
        })
        .into_iter()
        .collect();
    let route = Route {
        attempt: 1,
        sites,
        first: job,
        job,
        stage: u8::from(job == Job::Hq) * 3,
    };
    let loadout = Loadout {
        runner: Runner::Criminal,
        signature: id("swift").unwrap(),
        kit_count: None,
        loot: vec![],
        suppliers: vec![],
        guests: vec![],
        lead: None,
        lender: None,
        gear: None,
        sideboard: None,
    };
    let mut attempt = Attempt::new(
        route,
        loadout,
        Opponent {
            corp: Faction::Jinteki,
            division: Division::Jinteki,
        },
        2,
    )
    .unwrap();
    attempt.bonus = h["bonus"].as_bool().unwrap();
    if let Some(reports) = h["reports"].get("scouts") {
        attempt.scouts = serde_json::from_value(reports.clone()).unwrap();
    }
    let setup = match_info
        .get("intel")
        .map(|data| serde_json::from_value(data.clone()).unwrap());
    let mut raid = json!(Raid::new(attempt, setup));
    raid["progress"] = h["progress"].clone();
    raid["lab_turn"] = h["lastLabTurn"].clone();
    raid["archives_hit"] = h["archivesHit"].clone();
    if let Some(scouted) = h.get("scouted") {
        raid["scouted"] = scouted.clone()
    }
    if let Some(seen) = h.get("intel") {
        raid["seen"] = seen.clone()
    }
    let uid = |handle: &Value| {
        let key = handle.as_str().unwrap();
        saved
            .runtime
            .pieces
            .iter()
            .position(|p| p.uid == key)
            .expect("installed system") as Uid
    };
    if let Some(project) = h.get("project") {
        raid["target"] = json!({"uid":uid(project),"status":h["projectStatus"]});
    }
    if let Some(effects) = h.get("effects") {
        for (name, side) in [("corp", Side::Corp), ("runner", Side::Runner)] {
            let keys: Vec<System> =
                serde_json::from_value(effects["acquired"][name].clone()).unwrap();
            let systems = keys
                .into_iter()
                .map(|key| {
                    let print = design(key).print(side);
                    if let Some(handle) = effects["pieces"].get(print.name()) {
                        assert_eq!(g.piece(uid(handle)).unwrap().id, print);
                    }
                    print
                })
                .collect::<Vec<_>>();
            raid["systems"]["owned"][side as usize] = json!(systems);
        }
    }
    g.heist = Some(serde_json::from_value(raid).unwrap());
    let info = g.heist_view(true).unwrap();
    assert_eq!(info.job, job);
    assert_eq!(json!(info.progress), h["progress"]);
}

// Evidence used to offer a push or a theft after the second report.
// Recover the completed objective and settle the outstanding end-of-turn
// effect. Current rules automatically bank the win, with no optional bonus.
pub(super) fn close(
    mut g: Game,
    seed: &str,
    record: &Value,
    fixture: &Value,
    case: &Value,
    before: Value,
    names: &[String],
) {
    use super::{
        Action, ManualMatch, Phase, instructions, knowledge, material, reload, same, snapshot,
    };
    let raid = g.heist_view(true).unwrap();
    assert!(matches!(raid.job, Job::Warehouse | Job::Evidence));
    assert_eq!(raid.progress, 2);
    assert!(!raid.bonus && !raid.pushing);
    assert_eq!(g.active, Side::Runner);
    assert_eq!(g.winner, None);
    let pending = if raid.job == Job::Evidence {
        vec![trace7_rules::effects::Task::EndTurn]
    } else {
        vec![]
    };
    g.phase = Phase::Response;
    g.side = Side::Runner;
    g.passed = true;
    let mut staged = instructions::pending(g, seed, pending);
    staged.manual_windows = [true; 2];
    staged.generation = 0;
    let game = ManualMatch::opened(staged);
    let key = format!("complete-{}", record["index"]);
    let (mut cold, parent) = reload(&game, seed, &key, 0, None);
    // A restored completed site must never be mistaken for an Audit
    // waiting for a payout, even before the closing pass is applied.
    let options = cold.menu(Side::Runner);
    assert!(!options.iter().any(|a| matches!(a, Action::RaidPayout(_))));
    assert_eq!(cold.trusted_game().heist_view(true).unwrap().payload, None);
    let i = options.iter().position(|a| *a == Action::Continue).unwrap();
    cold.apply(Side::Runner, cold.revision(), i).unwrap();
    let (settled, _) = reload(&cold, seed, &key, 1, Some(&parent));
    let end = settled.trusted_game();
    assert_eq!(end.winner, Some(Side::Runner));
    assert_eq!(end.reason.as_deref(), Some("jobComplete"));
    assert_eq!(end.phase, Phase::Finished);
    let raid = end.heist_view(true).unwrap();
    assert_eq!(raid.progress, 2);
    assert!(!raid.bonus && !raid.pushing);
    assert_eq!(raid.payload, None);
    let banked = end.heist.as_ref().unwrap().attempt();
    assert!(!banked.bonus && banked.payload.is_none());
    for seat in [Side::Corp, Side::Runner] {
        assert!(settled.menu(seat).is_empty());
    }

    let expected = &case["expected"]["answers"];
    assert_eq!(record["actions"].as_array().unwrap().len(), 2);
    for choice in 0usize..2 {
        let row = if let Some(paths) = record["paths"].as_array() {
            assert_eq!(paths[choice].as_array().unwrap().len(), 1);
            let row = &paths[choice][0];
            assert_eq!(row["token"], fixture["paths"][choice][0]);
            assert_eq!(row["receipt"], expected[choice][0]);
            row
        } else {
            let row = &record["answers"][choice];
            assert_eq!(row["receipt"], expected[choice.to_string()]);
            row
        };
        assert_eq!(row["pick"], choice);
        let mode = &record["actions"][choice]["mode"];
        assert_eq!(
            mode,
            if choice == 0 {
                "extract"
            } else if record["owner"] == "/extract" {
                "push"
            } else {
                "theft"
            }
        );
        if mode == "push" {
            assert_eq!(row["delta"], json!({}));
        } else {
            assert_eq!(row["delta"], json!({"winner":"runner"}));
        }
        let mut rejected = settled.clone();
        assert!(
            rejected
                .apply(Side::Runner, settled.revision(), choice)
                .is_err()
        );
        assert_eq!(rejected.revision(), settled.revision());
        let after = rejected.trusted_game();
        assert_eq!(after.winner, end.winner);
        assert_eq!(after.reason, end.reason);
        let attempt = after.heist.as_ref().unwrap().attempt();
        assert_eq!(attempt.bonus, banked.bonus);
        assert_eq!(attempt.payload, banked.payload);
        assert_eq!(attempt.caches, banked.caches);
        let aliases = snapshot::current_aliases(end, names);
        assert_eq!(knowledge::information(end, &aliases), row["information"]);
    }
    let mut current = before;
    current["winner"] = json!("runner");
    same(&current, &material(end), "completed objective");
}

#[test]
fn completed_objectives_close_without_reopening_the_retired_push_or_theft() {
    super::verify_group(include_str!("retired-payouts.json"), 3);
}
