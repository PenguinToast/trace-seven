//! Exercise complete run decisions with an authenticated resume between
//! commands. Each frame holds only the events at that step.
use super::*;
use trace7_rules::runner::Choice as RunnerChoice;

const BOTH: [&str; 2] = ["corp", "runner"];
const ALL: [&str; 4] = ["corp", "runner", "public", "omni"];

fn position(servers: Value, rig: Value) -> Value {
    json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":["hedge_fund","hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":["sure_gamble"],"hand":["sure_gamble","sure_gamble","sure_gamble"]},
        "servers":servers,"rig":rig
    })
}

fn events(t: &Table, viewer: &str, field: &str) -> Vec<Value> {
    t.frames
        .iter()
        .flat_map(|f| {
            let v = f.view(viewer);
            v["events"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|e| e.get(field))
                .cloned()
                .collect::<Vec<_>>()
        })
        .collect()
}
fn play(t: &mut Table, mut select: impl FnMut(&Table, &[Action]) -> Option<Action>) {
    for _ in 0..80 {
        let g = t.game.trusted_game();
        if g.run.is_none() && g.phase_name() == "action" || g.winner.is_some() {
            return;
        }
        let menu = t.game.menu(g.side);
        let a = select(t, menu)
            .or_else(|| {
                [
                    Action::Continue,
                    Action::Encounter(RunChoice::Leave),
                    Action::Answer(false),
                    Action::Bid(0),
                ]
                .into_iter()
                .find(|a| menu.contains(a))
            })
            .or_else(|| menu.first().cloned())
            .unwrap_or_else(|| panic!("No response at {}", g.phase_name()));
        t.apply(a);
    }
    panic!("run stalled");
}

// runLimits:123
#[test]
fn first_approach_is_hidden_until_rez_then_spent_during_both_psi_bids() {
    let mut t = Table::position(position(
        json!([{"id":"hq","root":["letheia_nisei"]}]),
        json!([]),
    ));
    let limits = |t: &Table| {
        ALL.map(|viewer| {
            let v = t.frames.last().unwrap().view(viewer);
            let hq = v["servers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == "hq")
                .unwrap();
            hq["root"][0]["runLimits"][0]["used"].as_bool()
        })
    };
    for n in 1..=2 {
        t.step(Action::Run("hq".into()));
        let mut bids = 0;
        let mut approach = false;
        play(&mut t, |t, a| {
            if a.contains(&Action::Encounter(RunChoice::JackOut)) {
                assert_eq!(limits(t), [(n == 2).then_some(false); 4]);
                approach = true;
            }
            if a.contains(&Action::Bid(0)) {
                bids += 1;
                assert_eq!(limits(t), [Some(true); 4]);
            }
            a.iter()
                .find(|a| {
                    matches!(a, Action::Rez { .. })
                        && t.game.trusted_game().window() == Some("approach-server")
                })
                .cloned()
        });
        assert!(approach);
        assert_eq!(bids, 2);
        assert_eq!(limits(&t), [None; 4]);
    }
    t.step(Action::Run("archives".into()));
    play(&mut t, |t, _| {
        assert_eq!(limits(t), [None; 4]);
        None
    });
}

// runTraversal:75
#[test]
fn a_root_stopping_the_run_owns_the_outcome_instead_of_the_passed_ice() {
    let mut t = Table::position(position(
        json!([{"id":"hq","ice":[{"id":"palisade","rezzed":false}],"root":[{"id":"manegarm_skunkworks","rezzed":true}]}]),
        json!([]),
    ));
    t.step(Action::Run("hq".into()));
    let g = t.game.trusted_game();
    let upgrade = g.uid(g.server("hq").unwrap().root[0].uid);
    play(&mut t, |_, _| None);
    for seat in BOTH {
        assert_eq!(
            events(&t, seat, "outcome"),
            [
                json!({"kind":"stop","server":"hq","iceAhead":0,"sourceId":"manegarm_skunkworks","sourceUid":upgrade})
            ]
        );
    }
}

// runTraversal:44
#[test]
fn a_bypass_opens_the_derez_decision_before_movement_and_advances_only_once() {
    for derez in [true, false] {
        let mut t = Table::position(position(
            json!([{"id":"hq","ice":[{"id":"palisade","rezzed":true}]}]),
            json!([{"id":"malandragem","counters":{"power":2}},"capybara"]),
        ));
        t.step(Action::Run("hq".into()));
        let g = t.game.trusted_game();
        let ice = g.uid(g.server("hq").unwrap().ice[0].uid);
        let mut stops = vec![];
        play(&mut t, |t, menu| {
            let jack = Action::Encounter(RunChoice::JackOut);
            let bypass = Action::Encounter(RunChoice::BypassPower);
            if menu.contains(&bypass) {
                return Some(bypass);
            }
            let reaction = menu.contains(&Action::Answer(true));
            if reaction || menu.contains(&jack) {
                let step = &t.last()[Runner as usize]["run"]["traversal"];
                assert_eq!(step, &t.last()[Corp as usize]["run"]["traversal"]);
                assert_eq!(
                    *step,
                    if reaction {
                        json!({"iceAhead":1,"reached":false})
                    } else {
                        json!({"iceAhead":0,"reached":false,"bypassed":ice})
                    }
                );
                stops.push(step["iceAhead"].as_u64().unwrap());
                return Some(if reaction {
                    Action::Answer(derez)
                } else {
                    jack
                });
            }
            None
        });
        assert_eq!(stops, [1, 0]);
        assert_eq!(
            t.game.trusted_game().server("hq").unwrap().ice[0].rezzed,
            !derez
        );
        for seat in BOTH {
            assert_eq!(events(&t, seat, "bypass").len(), 1);
            assert!(
                t.lines(seat)
                    .iter()
                    .any(|s| s == "Bypassed Palisade · Malandragem · 1 power counter")
            );
        }
    }
}

// installLocations:9
#[test]
fn a_hosted_archive_install_reveals_only_if_the_corp_chooses_after_resume() {
    for reveal in [false, true] {
        let mut def = position(
            json!([{"id":"remote1","root":[{"id":"full_immersion_recstudio","rezzed":true}]}]),
            json!([]),
        );
        def["side"] = "corp".into();
        def["corp"]["hand"] = json!(["friends_in_high_places"]);
        def["corp"]["discard"] = json!(["stoke_the_embers"]);
        let mut t = Table::position(def);
        let g = t.game.trusted_game();
        let agenda = g.corp.discard[0].uid;
        let host = g.server("remote1").unwrap().root[0].uid;
        t.choose(|a| matches!(a, Action::Play { .. }));
        t.step(Action::Select(agenda));
        let g = t.game.trusted_game();
        let credits = g.corp.credits;
        let option=t.game.menu(Corp).iter().find(|a|matches!(a,Action::Install{server:Some(site),..} if g.install_host(site).is_some_and(|(p,_)|p.uid==host))).unwrap().clone();
        t.apply(option);
        assert_eq!(
            t.game.trusted_game().piece(agenda).unwrap().host,
            Some(host)
        );
        assert!(
            !t.last()[Runner as usize]
                .to_string()
                .contains("stoke_the_embers")
        );
        t.step(Action::Answer(reveal));
        if reveal {
            t.step(Action::Select(agenda));
        }
        let g = t.game.trusted_game();
        assert_eq!(
            g.piece(agenda).unwrap().advancement,
            if reveal { 1 } else { 0 }
        );
        assert_eq!(g.corp.credits, credits + if reveal { 2 } else { 0 });
        assert_eq!(
            t.lines("runner")
                .iter()
                .any(|s| s.contains("Stoke the Embers")),
            reveal
        );
    }
}

// runTraversal:14
#[test]
fn a_prevented_end_the_run_is_a_later_jack_out_with_its_own_cause() {
    for prevent in [true, false] {
        let mut def = position(
            json!([{"id":"rd","ice":["whitespace",{"id":"palisade","rezzed":true}]}]),
            json!(["lucky_charm"]),
        );
        def["flags"] = json!({"success:hq":1});
        let mut t = Table::position(def);
        t.step(Action::Run("rd".into()));
        let g = t.game.trusted_game();
        let ice = g.uid(g.server("rd").unwrap().ice[1].uid);
        let mut offered = false;
        play(&mut t, |t, a| {
            if a.contains(&Action::Answer(true)) {
                offered = true;
                assert!(events(t, "runner", "outcome").is_empty());
                return Some(Action::Answer(prevent));
            }
            a.iter()
                .find(|a| **a == Action::Encounter(RunChoice::JackOut))
                .cloned()
        });
        assert!(offered);
        for seat in BOTH {
            let history: Vec<_> = t
                .frames
                .iter()
                .flat_map(|f| f.view(seat)["events"].as_array().unwrap().clone())
                .collect();
            let stop = history.iter().find(|e| e.get("outcome").is_some()).unwrap();
            let sub = history
                .iter()
                .find(|e| e["action"]["kind"] == "subroutine" && e["action"]["uid"] == ice)
                .unwrap();
            if prevent {
                assert_eq!(
                    stop["outcome"],
                    json!({"kind":"jack","server":"rd","iceAhead":1})
                );
                assert_eq!(stop["cause"], json!({"kind":"rule","rule":"jack-out"}));
                assert!(stop.get("action").is_none());
            } else {
                assert_eq!(
                    stop["outcome"],
                    json!({"kind":"ice","server":"rd","iceAhead":2,"sourceId":"palisade","sourceUid":ice})
                );
                assert_eq!(stop["action"], sub["action"]);
                assert_eq!(stop["cause"]["event"], sub["eventId"]);
            }
        }
    }
}

fn activate(t: &mut Table, print: &str) {
    let uid = t
        .game
        .trusted_game()
        .rig
        .iter()
        .find(|p| p.id.name() == print)
        .unwrap()
        .uid;
    t.choose(|a| matches!(a,Action::Ability{uid:source,..} if *source==uid));
}

// runTraversal:107
#[test]
fn an_initiation_cost_precedes_the_run_and_its_start_receipt() {
    let mut t = Table::position(position(
        json!([{"id":"rd","root":[{"id":"cold_site_server","rezzed":true,"counters":{"power":1}}]}]),
        json!(["conduit"]),
    ));
    let g = t.game.trusted_game();
    let id = g.uid(g.rig[0].uid);
    activate(&mut t, "conduit");
    t.step(Action::Runner(RunnerChoice::Confirm(false)));
    assert!(events(&t, "runner", "start").is_empty());
    activate(&mut t, "conduit");
    t.step(Action::Runner(RunnerChoice::Confirm(true)));
    play(&mut t, |_, _| None);
    for seat in BOTH {
        assert_eq!(
            events(&t, seat, "start"),
            [json!({"server":"rd","sourceUid":id,"sourceId":"conduit"})]
        );
    }
}

// runTraversal:121
#[test]
fn basic_runs_build_counters_only_the_paid_run_spends_as_extra_accesses() {
    let mut t = Table::position(position(json!([]), json!(["conduit"])));
    let top = t
        .game
        .trusted_game()
        .corp
        .deck
        .iter()
        .map(|p| p.uid)
        .collect::<Vec<_>>();
    let mut breaches = vec![];
    for n in 0..3 {
        if n == 2 {
            activate(&mut t, "conduit");
        } else {
            t.step(Action::Run("rd".into()));
        }
        let mut seen = vec![];
        let mut offered = false;
        play(&mut t, |t, a| {
            let g = t.game.trusted_game();
            if a.contains(&Action::Encounter(RunChoice::Leave)) {
                seen.push(g.run.as_ref().unwrap().breach.access.unwrap());
            }
            if a.contains(&Action::Answer(true)) {
                offered = true;
                assert_eq!(g.run.as_ref().unwrap().phase.name(), "run-end");
                return Some(Action::Answer(n < 2));
            }
            None
        });
        assert!(offered);
        breaches.push(seen);
        assert_eq!(t.game.trusted_game().rig[0].virus, (n + 1).min(2));
    }
    assert_eq!(breaches, [vec![top[0]], vec![top[0]], top]);
    assert_eq!(
        t.lines("runner")
            .iter()
            .filter(|s| s.contains("extra access"))
            .cloned()
            .collect::<Vec<_>>(),
        ["Runner gains 2 extra accesses · Conduit"]
    );
}

mod keyhole;
mod movement;
mod replace;
mod visibility;

mod links;
mod paid;
mod purge;
