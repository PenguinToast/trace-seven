//! The cards reached by three central runs and Deep Dive overlap.
// Count a single sample from the visible deck composition.
use super::office::*;
use crate::{Memory, Seat};
use trace7_rules::{Kind, Side::Runner};

fn board() -> Office {
    let mut t = Office::listed(&[("deep_dive", 1), ("sure_gamble", 8)]);
    t.game.runner.points = t.game.goal_for(Runner) - 4;
    t.add("deep_dive");
    t.top("offworld_office");
    t.top("offworld_office");
    t
}
fn observe<T>(t: &Office, held: bool, known: &[&str], check: impl FnOnce(Seat<'_>) -> T) -> T {
    let v = t.observe();
    let mut own = pool(&[("hedge_fund", 8), ("offworld_office", 2)]);
    for p in v
        .hand
        .iter()
        .chain(v.servers.iter().flat_map(|s| s.root.iter().chain(&s.ice)))
    {
        *own.entry(p.id.unwrap()).or_default() += 1;
    }
    let mut m = Memory::default();
    m.knowledge
        .remember_public(known, if held { &["deep_dive"] } else { &[] });
    let mut ctx = t.context();
    ctx.own = Some(&own);
    check(Seat::new(&v, &m, ctx))
}
#[test]
fn all_three_centrals_unlock_the_event_but_do_not_waive_its_repeat_tax() {
    let mut t = board();
    t.opponent = pool(&[("deep_dive", 2), ("sure_gamble", 7)]);
    let mut earlier = t.copy("deep_dive");
    earlier.faceup = true;
    t.game.runner.discard.push(earlier);
    t.live("student_loans", "new");
    t.game.runner.credits = 3;
    let reaches = |t: &Office| observe(t, true, &[], |x| x.deep_dive().is_some());
    let id = trace7_rules::id("deep_dive").unwrap();
    assert!(t.observe().opening_event(id, None).is_none());
    let visits = trace7_rules::run::Visits::from(["hq", "rd", "archives"].map(str::to_owned));
    let pool_due = |t: &Office| {
        let event = t
            .observe()
            .projected_event(
                id,
                None,
                trace7_rules::play::EventWindow::AfterRuns(&visits),
            )
            .unwrap();
        assert_eq!(event.price, 4);
        event.debit.pool
    };
    assert_eq!(pool_due(&t), 4);
    assert!(!reaches(&t));
    t.rig("public_terminal");
    assert_eq!(pool_due(&t), 4);
    assert!(!reaches(&t));
    t.rig("prepaid_voicepad");
    assert_eq!(pool_due(&t), 3);
    assert!(reaches(&t));
}

#[test]
fn limit_the_eight_card_window_to_one_pick_without_a_fifth_click() {
    let mut t = board();
    let win = |t: &Office| observe(t, true, &[], |x| x.central_exposure("rd").1);
    assert_eq!(win(&t), 0.);
    t.rig("hannah_wheels_pilintra");
    let both = 28. / 45.;
    assert_eq!(win(&t), both);
    t.game.corp.deck.reverse();
    assert_eq!(observe(&t, true, &[], |x| x.central_exposure_risk()), both);
    assert!((observe(&t, false, &[], |x| x.central_exposure_risk()) - both / 9.).abs() < 1e-10);
    assert_eq!(
        observe(&t, true, &["offworld_office"], |x| x
            .central_exposure_risk()),
        7. / 9.
    );
    t.game.runner.credits = 1;
    observe(&t, true, &[], |x| {
        assert_eq!(x.central_exposure_risk(), 0.);
        assert!(x.deep_dive().unwrap().hit > 0.);
    });
}
#[test]
fn the_cheapest_stop_to_a_combined_hq_steal_and_dive_can_be_empty_archives() {
    let mut t = board();
    t.live("n_pot", "hq");
    t.live("n_pot", "rd");
    let ice = t.add("palisade");
    t.add("offworld_office");
    t.game.corp.credits = 3;
    t.game.corp.clicks = 1;
    observe(&t, true, &[], |x| {
        assert_eq!(x.central_exposure("rd").1, 0.);
        assert!(x.central_exposure_risk() > 0.4);
        let priority = |s: &str| {
            let a = x
                .view
                .offers
                .iter()
                .find(|a| a.card == t.handle(ice) && a.server.as_deref() == Some(s))
                .unwrap();
            let f = a.id.unwrap().card();
            assert_eq!(f.kind, Kind::Ice);
            x.ice_install(a, f, x.server(s))
        };
        assert!(priority("archives") > priority("hq").max(priority("rd")));
    });
    t.live("palisade", "archives");
    observe(&t, true, &[], |x| assert!(x.deep_dive().is_none()));
}
