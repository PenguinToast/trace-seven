//! Play through every possible defensive bid. The Runner should reserve
//! only those resources still required by a guaranteed winning response.
use super::*;

const FIRST: &str = "remote1";
const SECOND: &str = "remote2";
const ASH: &str = "ash_2x3zb9cy";

fn opening(target: &str, forced: bool) -> Pilot {
    let mut p = access_position(json!({
        "clicks":2,
        "corp":{"identity":"weyland_consortium_building_a_better_world","credits":4},
        "runner":{"identity":"noise_hacker_extraordinaire","credits":8,
            "scored":["project_vitruvius","project_vitruvius"]},
        "rig":if forced{vec!["corroder","neutralize_all_threats"]}else{vec!["corroder"]},
        "servers":[{"id":FIRST,"ice":[{"id":"bastion","rezzed":true}],
            "root":["project_atlas",{"id":ASH,"rezzed":true}]},
            {"id":SECOND,"ice":[{"id":"enigma","rezzed":false}],"root":[target]}]
    }));
    for site in [FIRST, SECOND] {
        p.game.server_mut(site).unwrap().root[0].runner_seen = true;
    }
    for name in [
        target,
        "project_atlas",
        ASH,
        "bastion",
        "enigma",
        "hedge_fund",
    ] {
        p.opponent
            .insert(id(name).unwrap(), if name == "hedge_fund" { 8 } else { 1 });
    }
    p
}
fn line(p: &Pilot) -> Option<(String, String)> {
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    seat.trace_detour()
        .map(|(i, second)| (v.offers[i].server.clone().unwrap(), second.to_owned()))
}
fn run(p: &mut Pilot, expected: &str, boost: i64) -> Vec<i64> {
    let a = p.step();
    assert_eq!(a.server.as_deref(), Some(expected), "{boost} {:?}", a.kind);
    let mut bids = vec![];
    for _ in 0..100 {
        if p.game.winner.is_some() || p.game.phase == Phase::Action {
            return bids;
        }
        let v = p.observe();
        if p.game.side == Runner {
            let act = p.step();
            if v.trace.is_some() {
                bids.push(act.amount.unwrap());
            }
        } else if v.trace.is_some() {
            p.choose(|a| a.amount == Some(boost));
        } else if v.offers.iter().any(|a| a.kind == "rez") {
            p.choose(|a| a.kind == "rez");
        } else if p.game.actions().contains(&Action::Continue) {
            p.pass();
        } else {
            p.apply(p.game.actions().remove(0));
        }
    }
    panic!("stuck run {expected}");
}
fn won(p: &Pilot, prize: &str) {
    assert_eq!(p.game.winner, Some(Runner));
    assert!(p.game.runner.scored.iter().any(|p| p.id.name() == prize));
}

// serverReplies:47
#[test]
fn tie_a_low_bid_or_save_the_steal_fee_for_the_undefended_remote() {
    for boost in 0..=4 {
        let mut p = opening("napd_contract", false);
        assert_eq!(line(&p), Some((FIRST.into(), SECOND.into())));
        let bids = run(&mut p, FIRST, boost);
        if boost < 2 {
            assert_eq!(bids, [4 + boost]);
            won(&p, "project_atlas");
        } else {
            assert_eq!(bids, [0]);
            assert!(
                p.game
                    .server(FIRST)
                    .unwrap()
                    .root
                    .iter()
                    .any(|p| p.id.name() == ASH)
            );
            run(&mut p, SECOND, boost);
            won(&p, "napd_contract");
        }
    }
}

// serverReplies:71
#[test]
fn a_mandatory_trash_destroys_the_second_winning_response() {
    assert_eq!(line(&opening("napd_contract", true)), None);
}

// serverReplies:76
#[test]
fn trash_the_guard_when_it_does_not_strand_the_second_steal() {
    let mut p = opening("corporate_war", false);
    run(&mut p, FIRST, 4);
    assert!(p.game.corp.discard.iter().any(|p| p.id.name() == ASH));
    run(&mut p, SECOND, 4);
    won(&p, "corporate_war");
}
