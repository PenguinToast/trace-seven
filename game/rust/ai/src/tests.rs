use super::*;
use trace7_rules::Side as Role;

/// Exercise the same printed instructions that an unmodified, rezzed
/// layer supplies to both seats. Tests can then mark individual rows spent.
pub(crate) fn rezzed_ice(name: &str, uid: &str) -> Seen {
    let id = trace7_rules::id(name).unwrap();
    Seen {
        uid: uid.into(),
        id: Some(id),
        rezzed: true,
        subs: trace7_rules::observation::row::printed_rows(id, None),
        ..Default::default()
    }
}

pub(crate) fn position(side: Role, phase: &'static str) -> Observation {
    Observation {
        pool: trace7_rules::observation::PublicPool::current_solo(),
        restrictions: vec![],
        continuation: None,
        active_lockdown: None,
        side,
        phase,
        window: None,
        active: side,
        turn: 1,
        damage_attempts: 0,
        corp: Player {
            goal: 7,
            ..Default::default()
        },
        runner: Player {
            goal: 7,
            max_memory: 4,
            ..Default::default()
        },
        hand: vec![],
        rig: vec![],
        servers: vec![],
        offers: vec![],
        central_runs: vec![],
        focus: None,
        accessing: None,
        before_archive: None,
        run: None,
        trace: None,
        psi: None,
        suggested_funding: None,
        access_server: None,
        access_origin: None,
        access_index: 0,
        access_total: None,
        heist: None,
        mission: None,
        run_events: vec![],
        run_event_count: 0,
        corp_shuffles: 0,
        corp_draws: 0,
        hq_changes: Default::default(),
        stack: Default::default(),
        run_bottom_access: false,
        pending_run: None,
        pending_weakening: 0,
        reveals: vec![],
        ordering: false,
        psi_result: None,
    }
}

pub(crate) mod pilot;
mod selective_break;
mod timing;

#[test]
fn trashing_an_access_weighs_the_site_and_the_credits_still_needed_after_the_run() {
    let mut v = position(Role::Runner, "access");
    v.runner.credits = 2;
    v.runner.clicks = 3;
    v.offers = ["leave", "trash"]
        .into_iter()
        .map(|kind| Offer {
            kind: OfferKind::Choice,
            access: Some(trace7_rules::observation::AccessKind::from_key(kind).unwrap()),
            credit_cost: if kind == "trash" { 2 } else { 0 },
            ..Default::default()
        })
        .collect();
    let list = List::new();
    let pick = |v: &Observation, level| {
        decide(
            v,
            &Memory::default(),
            Context {
                level,
                practice: true,
                opponent: Some(&list),
                ..Default::default()
            },
        )
        .unwrap()
        .index
    };
    let trap = trace7_rules::id("urtica_cipher").unwrap();
    v.access_origin = Some(trace7_rules::observation::AccessOrigin::Hand);
    v.accessing = Some(Seen {
        id: Some(trap),
        ..Default::default()
    });
    // A central access can deny a future ambush, even at the last credit.
    assert_eq!(pick(&v, 1), 1);
    v.runner.credits = 9;
    v.access_origin = Some(trace7_rules::observation::AccessOrigin::Installed);
    v.focus = Some(Seen {
        uid: "root".into(),
        id: Some(trap),
        ..Default::default()
    });
    v.servers.push(Server {
        id: "remote1".into(),
        root: vec![Seen {
            uid: "root".into(),
            ..Default::default()
        }],
        ..Default::default()
    });
    assert_eq!(pick(&v, 1), 0);
    // Paying from the pool can strand the next steal. Dedicated run money
    // covers the same upgrade without touching that reserve.
    v.focus = None;
    v.access_origin = Some(trace7_rules::observation::AccessOrigin::Hand);
    v.runner.credits = 6;
    v.accessing.as_mut().unwrap().id = Some(trace7_rules::id("manegarm_skunkworks").unwrap());
    v.offers[1].credit_cost = 3;
    assert_eq!(pick(&v, 1), 1);
    assert_eq!(pick(&v, ARCHITECT), 0);
    v.offers[1].trash_pool_cost = Some(0);
    assert_eq!(pick(&v, ARCHITECT), 1);
}

mod heist;
mod mission;

mod draw_count;
mod economy;
mod reboot;
