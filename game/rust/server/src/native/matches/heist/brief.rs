//! Runner-facing Heist contract. A persisted Attempt also contains internal
//! state, so only its public components are flattened into this response.
use serde::Serialize;
use serde_json::{Value, json};
use trace7_heist::{Attempt, EDITION, Response, Route, loadout::Loadout, opponent::Opponent};

#[derive(Serialize)]
struct Brief<'a> {
    #[serde(flatten)]
    route: &'a Route,
    #[serde(flatten)]
    opponent: Opponent,
    #[serde(flatten)]
    loadout: &'a Loadout,
    security: u8,
    edition: u8,
    rule: &'static str,
    caches: u8,
    intel: &'a [String],
}

pub(super) fn project(attempt: &Attempt, finished: bool) -> Value {
    let mut data = json!(Brief {
        route: &attempt.route,
        opponent: attempt.opponent,
        loadout: &attempt.loadout,
        security: attempt.security,
        edition: EDITION,
        rule: if attempt.route.attempt.is_multiple_of(2) {
            "subsidy"
        } else {
            "surveillance"
        },
        caches: attempt.caches,
        intel: &attempt.intel,
    });
    if finished || attempt.bonus {
        data["bonus"] = attempt.bonus.into();
    }
    if attempt.system_scored {
        data["systemScored"] = true.into();
    }
    if let Some(pay) = attempt.payload {
        data["payload"] = json!(pay);
    }
    if let Some(response) = attempt.response {
        data["response"] = match response {
            Response::First => 1.into(),
            Response::Late => "late".into(),
            Response::Triggered => 2.into(),
        };
    }
    if !attempt.scouts.is_empty() {
        data["scouts"] = json!(attempt.scouts);
        data["dossier"] = json!(attempt.dossier);
    }
    data
}

/// Only the final HQ result discloses the unscouted half of the profile.
/// Use the authenticated deal and actual division, leaving earned intel intact.
pub(super) fn reveal(
    m: &super::Match,
    attempt: &Attempt,
) -> Option<trace7_heist::opponent::Profile> {
    if m.winner.is_none()
        || attempt.route.job != trace7_heist::Job::Hq
        || attempt.route.sites.is_empty()
    {
        return None;
    }
    Some(attempt.opponent.profile(m.private_deal().ok()?))
}

#[test]
fn a_brief_reveals_only_the_scouted_guard_and_earned_profile() {
    use trace7_heist::setup::Central;
    let private = "hidden-corp-deal";
    let request = json!({"edition":EDITION,"job":"warehouse","attempt":1,
        "security":3,"signature":"docklands_pass"});
    let mut attempt = crate::native::account::heist::entry(&request, None, private).unwrap();
    let opening = project(&attempt, false);
    assert_eq!(opening["runner"], "criminal");
    assert_eq!(opening["job"], "warehouse");
    assert_eq!(opening["rule"], "surveillance");
    for field in [
        "scouts", "dossier", "response", "bonus", "plan", "ice", "guards",
    ] {
        assert!(opening.get(field).is_none());
    }
    let intel = attempt
        .briefing()
        .deal(private)
        .unwrap()
        .setup
        .heist_intel
        .unwrap();
    attempt.report(&intel, &[Central::Hq]);
    let report = project(&attempt, true);
    assert_eq!(report["dossier"], json!({"plan":intel.profile.plan}));
    assert_eq!(report["scouts"], json!({"hq": intel.guards.hq}));
    assert_eq!(report["response"], 1);
    assert_eq!(report["bonus"], false);
    assert!(!report.to_string().contains(private));
}

#[test]
fn the_final_result_reveals_the_division_profile_separately_from_scouting() {
    use super::{Match, Side, game_seed};
    use trace7_heist::{Job, setup::Central};
    let private = "private-division-deal";
    let request = json!({"edition":EDITION,"job":"warehouse","attempt":1,
        "security":1,"signature":"docklands_pass"});
    let mut a = crate::native::account::heist::entry(&request, None, private).unwrap();
    let intel = a
        .briefing()
        .deal(private)
        .unwrap()
        .setup
        .heist_intel
        .unwrap();
    a.report(&intel, &[Central::Hq]);
    let mut m: Match = serde_json::from_value(json!({
        "id":"finale","seed":game_seed(private,"finale"),"title":"Heist","revision":10,
        "branch":0,"at":1,"head":10,"score":{},"heistSeed":private,"winner":"runner",
        "seats":{"runner":{"owner":"player","name":"Player","account":true},
                 "corp":{"owner":"AI","name":"AI","account":false}}
    }))
    .unwrap();
    let brief = |m: &Match, a: &Attempt| {
        let mut result = json!({});
        m.project_heist(&mut result, a);
        result
    };
    assert!(brief(&m, &a).get("heistReveal").is_none());
    for _ in 0..2 {
        let next = a.route.next()[0].job;
        a = a.advance(false, Some(next), None).unwrap();
    }
    a = a.advance(false, None, None).unwrap();
    assert_eq!(a.route.job, Job::Hq);
    m.winner = None;
    let opening = brief(&m, &a);
    assert!(opening.get("heistReveal").is_none());
    assert_eq!(
        opening["heist"]["dossier"],
        json!({"plan":intel.profile.plan})
    );
    for winner in [Side::Corp, Side::Runner] {
        m.winner = Some(winner.into());
        let result = brief(&m, &a);
        assert_eq!(result["heistReveal"], json!(intel.profile));
        assert_eq!(result["heist"]["dossier"], opening["heist"]["dossier"]);
        assert!(!result.to_string().contains(private));
    }
    m.seed.clear();
    assert!(brief(&m, &a).get("heistReveal").is_none());
}
