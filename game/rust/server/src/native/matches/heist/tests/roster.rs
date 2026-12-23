use super::*;
use trace7_heist::{
    Route,
    opponent::{Division as D, Faction as F, Plan},
    setup::Central,
};

fn invitation(runner: &str, signature: &str) -> Value {
    let collection = json!({
        "edition":3,"attempts":4,"unlocked":["docklands_pass"],"clears":{},"perfect":[],
        "raids":{"criminal":4},
        "opposition":{"jinteki":1,"nbn":0,"weyland":0,"hb":1},
        "records":{"criminal/hb":1,"criminal/jinteki":1}
    });
    let signature = trace7_live::manual::id(signature).unwrap();
    let job = [
        Job::Warehouse,
        Job::Lab,
        Job::Relay,
        Job::Evidence,
        Job::Exchange,
        Job::Vault,
    ]
    .into_iter()
    .find_map(|j| Route::deal(5, None, signature, None, j).ok())
    .unwrap()
    .choices()[0]
        .job;
    json!({"edition":EDITION,"security":1,"attempt":5,"job":job,"collection":collection,"signature":signature,"runner":runner})
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn recruits_are_authorized_by_faction_and_only_the_division_plan_is_revealed_at_the_end() {
    testdb::isolated(roster).await;
}
async fn roster(mut db: Client) {
    let player = "planner";
    for (runner, signature, reason) in [
        ("mercury", "docklands_pass", "Recruit this Runner"),
        ("loup", "pan_weave", "this faction"),
        ("sable", "masterwork_v37", "this faction"),
    ] {
        reject(
            &mut db,
            player,
            &invitation(runner, signature),
            json!({}),
            reason,
        )
        .await;
    }
    let id = start(&mut db, player, invitation("sable", "pan_weave"))
        .await
        .unwrap();
    let mut s = Stage::read(&mut db, player, &id).await;
    let opening = s.brief();
    let h = s.attempt();
    let g = s.game.trusted_game();
    assert_eq!(opening["heist"]["runner"], "sable");
    assert_eq!(h.loadout.signature.name(), "pan_weave");
    assert_eq!(
        g.runner.identity.id.name(),
        "nyusha_sable_sintashta_symphonic_prodigy"
    );
    let expected = match (h.opponent.corp, h.opponent.division) {
        (F::Jinteki, D::Au) => "au_co_the_gold_standard_in_clones",
        (F::Jinteki, D::Untaian) => "pt_untaian_lifes_building_blocks",
        (F::Nbn, D::Epiphany) => "epiphany_analytica_nations_undivided",
        (F::Nbn, D::Synapse) => "synapse_global_faster_than_thought",
        (F::Weyland, D::Bangun) => "bangun_when_disaster_strikes",
        (F::Weyland, D::Zwicky) => "the_zwicky_group_invisible_hands",
        (F::Hb, D::Leo) => "leo_construction_labor_solutions",
        (F::Hb, D::Thule) => "thule_subsea_safety_below",
        _ => panic!("expected a recruited division, found {:?}", h.opponent),
    };
    assert_eq!(g.corp.identity.id.name(), expected);
    assert_eq!(opening["heist"]["division"], json!(h.opponent.division));
    assert!(opening["heist"].get("dossier").is_none());
    let mut finale = h.clone();
    while finale.route.job != Job::Hq {
        let next = finale.route.next().first().map(|s| s.job);
        finale = finale.advance(false, next, None).unwrap();
    }
    let seed = "division";
    let intel = h.briefing().deal(seed).unwrap().setup.heist_intel.unwrap();
    let expected = match h.opponent.corp {
        F::Hb => Plan::Assembly,
        F::Jinteki => Plan::Recall,
        F::Nbn => Plan::Broadcast,
        F::Weyland => Plan::Seizure,
    };
    assert_eq!(intel.profile.plan, expected);
    s.m.seed = game_seed(seed, &id);
    s.m.settings.insert("heistSeed".into(), seed.into());
    let mut brief = json!({});
    s.m.project_heist(&mut brief, &finale);
    assert!(brief.get("heistReveal").is_none());
    s.m.winner = Some(Side::Corp.into());
    s.m.project_heist(&mut brief, &finale);
    let mut scout = s.attempt().clone();
    scout.report(&intel, &[Central::Hq, Central::Rd]);
    assert_eq!(brief["heistReveal"], json!(scout.dossier));
}
