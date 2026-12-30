use super::*;

fn caprice(income: bool, vault: &str, hand: Option<&str>) -> Pilot {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":1,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":3,"deck":vec!["sure_gamble";8],"hand":hand.into_iter().collect::<Vec<_>>()},
        "rig":if income { vec!["desperado"] } else { vec![] },
        "servers":[{"id":"remote1","root":[{"id":"caprice_nisei","rezzed":true},{"id":vault,"faceup":true}]}]
    }));
    p.game.runner.points = p.game.goal - 2;
    p.until_action();
    p
}

fn play_run(
    p: &mut Pilot,
    mut bid: impl FnMut(&Observation) -> i16,
    mut access: impl FnMut(&Observation) -> &'static str,
) {
    for _ in 0..60 {
        if p.game.winner.is_some()
            || (p.game.phase == trace7_rules::Phase::Action && p.game.run.is_none())
        {
            return;
        }
        let v = p.observe();
        let legal = p.game.actions();
        let choice = if let Some(psi) = &v.psi {
            if psi.limit == 1 {
                // A capped contest is still a valid, complete recorded board.
                let mut position = p.game.clone();
                position.generation = 0;
                let board = trace7_live::manual::ManualMatch::opened(position)
                    .view(v.side)
                    .unwrap();
                let wire = serde_json::to_vec(&board).unwrap();
                let saved: serde_json::Value = serde_json::from_slice(&wire).unwrap();
                assert_eq!(saved, board);
                let actions = saved["actions"].as_array().unwrap();
                assert_eq!(actions.len(), v.offers.len());
                assert_eq!(saved["psiBid"]["uid"], psi.uid);
                for (action, offer) in actions.iter().zip(&v.offers) {
                    assert_eq!(action["mode"].as_i64(), offer.amount);
                }
            }
            Action::Bid(bid(&v))
        } else if v.phase == "access" {
            let response = access(&v);
            legal[v
                .offers
                .iter()
                .position(|a| a.access.map(AccessKind::key) == Some(response))
                .unwrap_or_else(|| panic!("{response:?} missing in {legal:?}"))]
            .clone()
        } else if legal.contains(&Action::Continue) {
            Action::Continue
        } else {
            let index = v
                .offers
                .iter()
                .position(|a| a.server.as_deref() == Some("hq"))
                .unwrap_or_default();
            legal[index].clone()
        };
        p.apply(choice);
    }
    panic!("unsettled run: {:?}", p.game.actions())
}

#[test]
fn caprice_prices_success_income_for_the_steal_but_never_for_the_bid() {
    for (payout, bid, override_bid) in [
        (true, 0, false),
        (true, 1, false),
        (true, 2, false),
        (true, 0, true),
        (false, 0, false),
    ] {
        let mut p = caprice(payout, "napd_contract", None);
        p.game.runner.clicks = 1;
        p.apply(Action::Run("remote1".into()));
        let mut checked = false;
        play_run(
            &mut p,
            |v| {
                if v.side == Runner {
                    return bid;
                }
                checked = true;
                assert_eq!(v.psi.as_ref().unwrap().available[1], 3);
                let list = List::from([(id("desperado").unwrap(), 1)]);
                let n = select(v, &Memory::default(), ARCHITECT, Some(&list), true, 0.);
                assert_eq!(n, i64::from(payout));
                if override_bid { 0 } else { n as i16 }
            },
            |v| {
                if v.offers.iter().any(|a| a.access == Some(AccessKind::Steal)) {
                    "steal"
                } else {
                    "leave"
                }
            },
        );
        assert!(checked);
        assert_eq!(p.game.winner == Some(Runner), override_bid);
    }
}

#[test]
fn an_aircheck_run_cannot_spend_success_income_from_the_locked_pool() {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"weyland_consortium_building_a_better_world","credits":1,"hand":["bellona"],"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"noise_hacker_extraordinaire","credits":30,"hand":["aircheck"],"deck":vec!["sure_gamble";8]},
        "rig":["desperado"], "servers":[{"id":"hq","root":[{"id":"caprice_nisei","rezzed":true}]}]
    }));
    p.game.runner.points = p.game.goal - 3;
    p.until_action();
    p.choose(|a| a.kind == "play" && a.id == id("aircheck").ok());
    let (mut checked, mut accessed) = (false, false);
    play_run(
        &mut p,
        |v| {
            if v.side == Corp {
                checked = true;
                assert_eq!(v.psi.as_ref().unwrap().available[1], 4);
                let list =
                    List::from([(id("desperado").unwrap(), 1), (id("aircheck").unwrap(), 1)]);
                assert_eq!(
                    select(v, &Memory::default(), ARCHITECT, Some(&list), true, 0.),
                    0
                );
            }
            0
        },
        |v| {
            if v.accessing.as_ref().and_then(Visible::print) == id("bellona").ok() {
                accessed = true;
                assert!(!v.offers.iter().any(|a| a.access == Some(AccessKind::Steal)));
            }
            "leave"
        },
    );
    assert!(accessed && checked);
}

#[test]
fn a_current_caps_both_legal_menus_and_the_adversary_model() {
    let mut p = caprice(false, "project_atlas", Some("government_investigations"));
    p.game.runner.credits = 30;
    p.game.corp.credits = 30;
    p.game
        .servers
        .iter_mut()
        .flat_map(|s| &mut s.root)
        .find(|c| c.id.name() == "project_atlas")
        .unwrap()
        .faceup = true;
    p.choose(|a| a.kind == "play" && a.id == id("government_investigations").ok());
    p.until_action();
    p.apply(Action::Run("remote1".into()));
    let mut rounds = 0;
    play_run(
        &mut p,
        |v| {
            assert_eq!(v.psi.as_ref().unwrap().limit, 1);
            let modes = v
                .offers
                .iter()
                .map(|a| a.amount.unwrap())
                .collect::<Vec<_>>();
            assert_eq!(modes, [0, 1]);
            let list = if v.side == Corp {
                List::from([(id("government_investigations").unwrap(), 1)])
            } else {
                List::from([
                    (id("project_atlas").unwrap(), 1),
                    (id("caprice_nisei").unwrap(), 1),
                ])
            };
            let picks = [0.25, 0.75]
                .map(|roll| select(v, &Memory::default(), ARCHITECT, Some(&list), true, roll));
            assert_eq!(picks, [0, 1]);
            rounds += 1;
            rounds - 1
        },
        |_| "leave",
    );
    assert_eq!(rounds, 2);
}
