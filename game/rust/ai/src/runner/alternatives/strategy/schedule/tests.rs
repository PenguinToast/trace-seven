use super::*;
use crate::runner::fixtures::actions::access_position;
use serde_json::json;

#[test]
fn an_arrival_preserves_only_the_unspent_hosted_money_for_the_last_click() {
    let p = access_position(json!({
        "clicks":2,
        "runner":{"credits":0,"hand":["sure_gamble"]},
        "corp":{"hand":["hedge_fund"]},
        "rig":[{"id":"ghost_runner","counters":{"credit":3}}]
    }));
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let run = v
        .offers
        .iter()
        .find(|a| a.kind == "run" && a.server.as_deref() == Some("hq"))
        .unwrap();
    let mut visit = seat.forecast_arrival(run, None).unwrap().1.unwrap();
    assert_eq!(visit.temporary, 3);
    assert_eq!(visit.wallet.cash, 0);
    assert_eq!(visit.wallet.clicks, 1);

    // A single known R&D opportunity expires this turn. Isolate the
    // conditional HQ fee from deck sampling and future income.
    let contest = |name: &str, fee, chance| Contest {
        name: name.into(),
        width: 1,
        until: 1,
        concealed: false,
        rez: None,
        known_prize: false,
        wins_score: false,
        bands: vec![Band {
            spend: planning::Spend {
                credits: fee,
                ..Default::default()
            },
            rate: chance,
            exact: chance,
            now: 1.,
            later: 0.,
        }],
    };
    let forecast = |v: &Arrival, toll, fee, chance, settled: Option<&access::Breach>| {
        let model = Pressure {
            paths: vec![Path {
                tool: None,
                now: seat.run_funds(),
                lanes: vec![
                    None,
                    Some(Lane {
                        width: 1,
                        entry: 0,
                        passage: toll,
                        grant: 0,
                        actions: 1,
                        income: 0,
                        growth: Default::default(),
                        refresh: 0,
                        tagged: 0,
                        tolls: vec![([0; 3], [1.; 3])],
                    }),
                ],
            }],
            sites: vec![contest("hq", fee, chance), contest("rd", 0, 0.)],
            stack: 0,
            fresh: vec![true],
            reserve: 0,
            draw_cap: 0,
            first: (0, 0),
            renewed: (0, 0),
            before: 0.,
            rate: 1.,
        };
        model.reach(&seat, v.wallet, 0, Some((v, settled)), Aim::Pressure)
    };
    assert_eq!(forecast(&visit, 3, 0, 0., None), 1.);
    assert_eq!(forecast(&visit, 4, 0, 0., None), 0.);
    assert_eq!(forecast(&visit, 2, 2, 0.5, None), 0.5);
    assert_eq!(forecast(&visit, 1, 2, 0.5, None), 1.);
    // One extra expiring grant covers half the fee. A known theft
    // has already paid the fee and cannot be charged again.
    visit.temporary = 4;
    assert_eq!(forecast(&visit, 2, 2, 1., None), 1.);
    assert_eq!(forecast(&visit, 3, 2, 1., None), 0.);
    let mut paid = access::Breach::start(
        &seat,
        access::Funding {
            temporary: 2,
            ..Default::default()
        },
        1,
    );
    paid.claims = crate::runner::prize::Steals::one(&seat, false);
    assert_eq!(forecast(&visit, 2, 2, 1., Some(&paid)), 1.);
    assert_eq!(forecast(&visit, 3, 2, 1., Some(&paid)), 0.);
    visit.temporary = 1;
    assert_eq!(forecast(&visit, 2, 0, 0., None), 0.);
    assert_eq!(forecast(&visit, 1, 0, 0., None), 1.);
}

#[test]
fn leftover_bad_publicity_does_not_restore_a_spent_run_wide_stealth_credit() {
    for ghost in [1, 2] {
        let mut p = access_position(json!({
            "runner":{"hand":["apocalypse","sure_gamble"],"credits":3},
            "corp":{"hand":["hedge_fund"]},
            "rig":["refractor",{"id":"ghost_runner","counters":{"credit":ghost}},{"id":"cerberus_lady_h1","counters":{"power":2}}],
            "servers":(["rd","hq"].map(|site|json!({"id":site,"ice":[{"id":"tollbooth","rezzed":true}]})))
        }));
        // Five ordinary grants per visit leave one unspent after the
        // entry fee and ordinary break. Only Ghost Runner can pump.
        p.game.bad_pub = 5;
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        assert_eq!(
            seat.sweep_balance(0, None, false, false),
            (ghost == 2).then_some(0)
        );
        let run = v
            .offers
            .iter()
            .find(|a| a.kind == "run" && a.server.as_deref() == Some("hq"))
            .unwrap();
        let arrival = seat.forecast_arrival(run, None).unwrap().1.unwrap();
        assert_eq!((arrival.temporary, arrival.run_stealth), (ghost, ghost - 1));

        // Without expiring money the pool pays the toll and ordinary
        // break. A second Ghost Runner credit remains hosted, never cash.
        p.game.bad_pub = 0;
        p.game.runner.credits = 4;
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let run = v
            .offers
            .iter()
            .find(|a| a.kind == "run" && a.server.as_deref() == Some("hq"))
            .unwrap();
        let arrival = seat.forecast_arrival(run, None).unwrap().1.unwrap();
        assert_eq!(
            (arrival.wallet.cash, arrival.temporary, arrival.run_stealth),
            (0, ghost - 1, ghost - 1)
        );
    }
}
