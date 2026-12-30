//! Last chance to prevent a Corp score, using only the Runner's public read.
use super::*;

const CORP: &str = "haas_bioroid_engineering_the_future";
const REMOTE: &str = "remote1";

// denyScore:9
#[test]
fn the_final_click_only_gives_up_a_multiaccess_for_a_funded_win() {
    let mut p = access_position(json!({
        "clicks":1,
        "corp":{"identity":CORP,"hand":["hedge_fund"]},
        "runner":{"credits":9,"hand":vec!["surfer";4]},
        "rig":["r_d_interface"],
        "servers":[{"id":REMOTE,"root":["project_vitruvius"]}]
    }));
    p.game.corp.points = 4;
    p.opponent =
        serde_json::from_value(json!({"project_vitruvius":3,"pad_campaign":3,"hedge_fund":2}))
            .unwrap();
    for (cash, goal) in [(2, "rd"), (3, REMOTE)] {
        p.game.corp.credits = cash;
        let mut v = p.observe();
        v.offers
            .retain(|o| matches!(o.kind, OfferKind::Credit | OfferKind::Run | OfferKind::Draw));
        let s = Seat::new(&v, &p.memory, p.context());
        let site = s.server(REMOTE);
        assert!(site.root[0].print().is_none());
        let f = s.remote_forecast(site).unwrap();
        assert!(s.known_steal_cost(site).is_none());
        let attack = crate::runner::contest::Attack {
            value: 0,
            budget: s.credits,
            grip: 4,
            tax: 0,
            entry: routes::Entry {
                cash: s.credits,
                clicks: 0,
                event: None,
                setup: Default::default(),
                pending_install: false,
            },
        };
        assert_eq!(s.denied_wins(site, attack, &f).unwrap() > 0., cash == 3);
        let pick = crate::decide(&v, &p.memory, p.context()).unwrap();
        assert_eq!(
            v.offers[pick.index].server.as_deref(),
            Some(goal),
            "cash={cash}, {:?}",
            v.offers
                .iter()
                .map(|o| (o.kind, &o.server, s.menu_score(o)))
                .collect::<Vec<_>>()
        );
    }
}

// denyScore:32
#[test]
fn diversion_only_delays_an_agenda_when_the_shared_bank_cannot_refill() {
    let action = drain::Drain::from_source(Some(id("diversion_of_funds").unwrap())).unwrap();
    for refill in [false, true] {
        let mut servers = vec![json!({"id":REMOTE,"root":["project_vitruvius"]})];
        if refill {
            servers.push(json!({"id":"remote2","root":[{"id":"adonis_campaign","rezzed":true,"counters":{"credit":12}}]}));
        }
        let mut p = access_position(json!({"corp":{"identity":CORP},"servers":servers}));
        p.opponent =
            serde_json::from_value(json!({"project_vitruvius":3,"adonis_campaign":1})).unwrap();
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        assert_eq!(s.delayed_score(5, 3), None);
        assert_eq!(
            s.delayed_score(4, 2).map(|(site, _)| site),
            (!refill).then_some(REMOTE)
        );
        let value = |bank| {
            action.quoted(2).value(
                &s,
                s.server("hq"),
                race::Wallet {
                    corp: bank,
                    cash: 30,
                    clicks: 1,
                    grip: 4,
                    ..s.balances()
                },
                0,
            )
        };
        if !refill {
            assert!(value(4) > value(5));
        }
    }
}

// denyScore:47
#[test]
fn score_denial_can_draw_a_solution_only_if_it_can_also_install_and_run() {
    let mut p = access_position(json!({
        "clicks":3,
        "corp":{"identity":CORP,"credits":3},
        "runner":{"credits":8,"hand":vec!["surfer";5],"deck":["corroder","gordian_blade","gordian_blade"]},
        "servers":[{"id":REMOTE,"ice":["enigma"],"root":["project_vitruvius"]}]
    }));
    p.game.corp.points = 4;
    p.game.runner.deck.truncate(3);
    p.own = serde_json::from_value(json!({"surfer":5,"corroder":1,"gordian_blade":2})).unwrap();
    p.opponent =
        serde_json::from_value(json!({"project_vitruvius":3,"enigma":2,"pad_campaign":1})).unwrap();
    for clicks in [2, 3] {
        p.game.runner.clicks = clicks;
        let v = p.observe();
        let dig = Seat::new(&v, &p.memory, p.context()).winning_dig();
        if clicks == 2 {
            assert!(dig.is_none());
            continue;
        }
        let d = dig.as_ref().unwrap();
        assert_eq!(d.server, REMOTE);
        assert_eq!(
            crate::decide(&v, &p.memory, p.context()).unwrap().index,
            d.action
        );
        assert_eq!(v.offers[d.action].kind, "draw");
        assert!((d.probability - 2. / 3.).abs() < 1e-9);
        let mut names = d.outs.iter().map(|p| p.name()).collect::<Vec<_>>();
        names.sort_unstable();
        assert_eq!(names, ["gordian_blade"]);
        p.game.runner.deck.reverse();
        let reverse = p.observe();
        assert_eq!(
            Seat::new(&reverse, &p.memory, p.context()).winning_dig(),
            dig
        );
    }
}

#[test]
fn install_the_sacrifice_before_returning_to_a_known_agenda() {
    let mut p = access_position(json!({
        "corp":{"credits":0},
        "runner":{"credits":2,"hand":["datasucker"]},
        "servers":[{"id":REMOTE,"ice":[{"id":"ice_wall","rezzed":false}],
                    "root":[{"id":"sds_drone_deployment","counters":{"advancement":1}}]}]
    }));
    p.opponent =
        serde_json::from_value(json!({"sds_drone_deployment":1,"ice_wall":1,"hedge_fund":8}))
            .unwrap();
    p.apply(Action::Run(REMOTE.into()));
    settle(&mut p);
    assert_eq!(p.game.runner.points, 0);
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    assert!(s.run(REMOTE, 0) <= 0);
    assert_ne!(p.pick().server.as_deref(), Some(REMOTE));
    assert_eq!(p.step().id, id("datasucker").ok());
    settle(&mut p);
    assert_eq!(p.step().server.as_deref(), Some(REMOTE));
    settle(&mut p);
    assert!(p.game.runner.points > 0);
    assert!(p.game.rig.is_empty());
}
