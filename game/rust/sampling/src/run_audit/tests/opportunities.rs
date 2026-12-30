//! A legal opportunity belongs to the first actionable menu of a turn.
//! A later run, access, skip or score updates the row independently.
use super::*;

fn defended() -> Value {
    json!({"id":"remote1","ice":["palisade"],"root":[{"id":"offworld_office","counters":{"advancement":4}}]})
}

fn table(servers: Value) -> Pair {
    pair(
        Runner,
        4,
        servers,
        json!(["pinhole_threading", "overclock"]),
        json!(["hedge_fund", "sprint", "hedge_fund"]),
    )
}

fn credit(p: &mut Pair, count: usize) {
    for _ in 0..count {
        p.step(|a| a.kind == "credit");
        p.settle();
    }
}

fn end_turn(p: &mut Pair) {
    p.step(|a| a.kind == "end-turn");
    p.settle();
}

#[test]
fn a_skipped_advanced_remote_stays_eligible_until_the_following_turn_ends() {
    let mut p = table(json!([defended()]));
    credit(&mut p, 4);
    let row = &p.audit.summary().opportunities[0];
    assert_eq!((row.first.kind.key(), row.first.id), ("credit", None));
    assert_eq!(row.next_corp, None);
    assert_eq!(
        row.sites,
        [OpportunitySite {
            server: "remote1".into(),
            ice: 1,
            rezzed: 1,
            advancement: 4,
            attempts: 0,
            accesses: 0,
            steals: 0,
            stolen_points: 0,
        }]
    );
    end_turn(&mut p);
    p.step(|a| a.kind == "score");
    assert_eq!(
        p.audit.summary().opportunities[0].next_corp,
        Some(FollowingTurn {
            scores: 1,
            points: 2,
            servers: vec![Some("remote1".into())],
            complete: false,
        })
    );
    credit(&mut p, 3);
    end_turn(&mut p);
    credit(&mut p, 1);
    let [first, second] = &p.audit.summary().opportunities[..] else {
        panic!()
    };
    assert!(first.next_corp.as_ref().unwrap().complete);
    assert!(second.sites.is_empty() && second.next_corp.is_none());
}

#[test]
fn earning_enough_to_run_later_cannot_change_the_opening_denominator() {
    let mut first = defended();
    first["root"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"reduced_service","rezzed":true,"counters":{"power":4}}));
    let mut p = table(json!([
        first,
        {"id":"remote2","root":[{"id":"offworld_office","counters":{"advancement":4}}]},
        {"id":"remote3","ice":["palisade"],"root":["offworld_office"]},
    ]));
    assert!(
        !p.game
            .actions()
            .contains(&trace7_rules::Action::Run("remote1".into()))
    );
    credit(&mut p, 2);
    p.step(|a| a.kind == "run" && a.server.as_deref() == Some("remote1"));
    assert_eq!(p.runs().len(), 1);
    assert!(p.audit.summary().opportunities[0].sites.is_empty());
}

#[test]
fn retries_and_later_event_runs_count_against_separate_addresses() {
    let mut p = table(json!([
        defended(),
        {"id":"remote2","root":[{"id":"offworld_office","counters":{"advancement":4}}],"ice":[{"id":"tithe","rezzed":false}]},
    ]));
    p.run("remote1");
    p.run("remote1");
    p.event("overclock", "remote2");
    let [row] = &p.audit.summary().opportunities[..] else {
        panic!()
    };
    assert_eq!(row.first.server.as_deref(), Some("remote1"));
    assert_eq!(
        row.sites
            .iter()
            .map(|s| (
                s.server.as_str(),
                s.rezzed,
                s.attempts,
                s.accesses,
                s.steals,
                s.stolen_points
            ))
            .collect::<Vec<_>>(),
        [("remote1", 1, 2, 0, 0, 0), ("remote2", 0, 1, 1, 1, 2)]
    );
}

#[test]
fn pinhole_can_access_a_remote_without_attacking_or_stealing_from_it() {
    let mut p = table(json!([defended()]));
    p.event("pinhole_threading", "hq");
    let row = &p.audit.summary().opportunities[0];
    assert_eq!(p.runs()[0].server, "hq");
    assert_eq!(row.first.id, Some(id("pinhole_threading").unwrap()));
    let site = &row.sites[0];
    assert_eq!((site.attempts, site.accesses, site.steals), (0, 1, 0));
}

#[test]
fn an_absent_following_turn_is_distinct_from_a_complete_scoreless_turn() {
    let mut p = table(
        json!([{"id":"remote1","root":[{"id":"urtica_cipher","counters":{"advancement":4}}],"ice":[{"id":"palisade","rezzed":false}]}]),
    );
    p.run("remote1");
    assert!(p.runs()[0].flatline);
    assert_eq!(p.audit.summary().opportunities[0].next_corp, None);
    let mut first = defended();
    first["root"][0]["counters"]["advancement"] = 1.into();
    let mut p = table(json!([first]));
    for clicks in [4, 3] {
        credit(&mut p, clicks);
        end_turn(&mut p);
    }
    assert_eq!(
        p.audit.summary().opportunities[0].next_corp,
        Some(FollowingTurn {
            complete: true,
            ..FollowingTurn::default()
        })
    );
}
