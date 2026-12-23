//! An event in a Runner registration or in the heap is evidence about
//! future attacks, not an installed source of additional accesses.
use crate::{ARCHITECT, Context, List, Memory, Observation, Seat, Seen, tests::pilot::Pilot};
use trace7_rules::{Side::Corp, id};

fn report(v: &Observation, m: &mut Memory, listed: Option<&List>) -> (f64, f64, (f64, f64)) {
    m.knowledge.observe(v, ARCHITECT, listed.is_some());
    let own = List::from([
        (id("hedge_fund").unwrap(), 7),
        (id("offworld_office").unwrap(), 1),
    ]);
    let seat = Seat::new(
        v,
        m,
        Context {
            level: ARCHITECT,
            practice: true,
            own: Some(&own),
            opponent: listed,
            ..Default::default()
        },
    );
    for name in ["rd", "hq"] {
        assert_eq!(seat.installed_accesses(name), 1.);
    }
    let extra = |name: &str| m.knowledge.expected_extra_accesses(v, listed, name);
    (extra("rd"), extra("hq"), seat.rd_risk(1).unwrap())
}

fn card(print: &str, n: u8) -> Seen {
    Seen {
        uid: n.to_string(),
        id: Some(id(print).unwrap()),
        ..Default::default()
    }
}

#[test]
fn a_spent_copy_stops_contributing_to_the_announced_threat() {
    let mut v = Pilot::rig(Corp).observe();
    v.runner.identity = Some(id("rene_loup_arcemont_party_animal").unwrap());
    v.runner.active_identity = v.runner.identity;
    v.runner.hand_size = 2;
    let list = List::from([
        (id("finality").unwrap(), 1),
        (id("sure_gamble").unwrap(), 3),
    ]);
    let inspect = |v: &Observation| report(v, &mut Memory::default(), Some(&list));
    let (r, h, _) = inspect(&v);
    assert!((r - 0.6).abs() < 1e-9);
    assert_eq!(h, 0.);
    v.runner.discard.push(card("finality", 0));
    assert_eq!(inspect(&v).0, 0.);
}

#[test]
fn recurred_run_events_do_not_inflate_the_current_breach() {
    let mut v = Pilot::rig(Corp).observe();
    v.corp.identity = Some(id("nbn_reality_plus").unwrap());
    v.corp.active_identity = v.corp.identity;
    v.runner.identity = Some(id("zahya_sadeghi_versatile_smuggler").unwrap());
    v.runner.active_identity = v.runner.identity;
    v.runner.hand_size = 1;
    let mut m = Memory::default();
    v.runner.discard.push(card("trick_shot", 0));
    let (first, _, before) = report(&v, &mut m, None);
    assert!(first > 0. && first < 1., "{first}");
    assert_eq!(before.0, 1. / v.corp.deck as f64);
    v.runner.discard.clear();
    let (later, _, after) = report(&v, &mut m, None);
    assert!(later > first);
    assert_eq!(after, before);
    assert_eq!(report(&v, &mut Memory::default(), None).0, 0.);
    v.runner.discard = (0..3).map(|i| card("trick_shot", i)).collect();
    assert_eq!(report(&v, &mut m, None).0, 0.);
}
