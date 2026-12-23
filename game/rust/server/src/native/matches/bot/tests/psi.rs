//! Private policy samples are independent of the opponent's sealed bid,
//! random card order, the transport sequence and optional timing stops.
use super::{
    super::{sample, sample_for},
    ManualMatch,
    Role::{Corp, Runner},
    id,
};
use crate::native::matches::Timing;
use serde_json::json;
use trace7_ai::{Context, List, Memory};
use trace7_live::manual::{Action, Binding, Phase};

fn setup(hq: bool, manual: bool) -> (ManualMatch, Timing, String) {
    let mut root = vec![json!({"id":"adrian_seis","rezzed":true})];
    if !hq {
        root.push(json!("bellona"));
    }
    let opening=ManualMatch::from_puzzle(&json!({
        "id":"sealed","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":7,"deck":vec!["sure_gamble";8]},
        "servers":[{"id":if hq {"hq"}else{"remote1"},"root":root}]
    })).unwrap();
    let mut g = opening.trusted_game().clone();
    let site = g.servers.iter_mut().find(|s| !s.root.is_empty()).unwrap();
    if !hq {
        site.root[1].faceup = true;
        g.runner.points = g.goal - 3;
    }
    let source = site.root[0].clone();
    let uid = g.handle(&source);
    g.bad_pub = u8::from(hq);
    let mut game = ManualMatch::opened(g);
    let mut t = Timing::smart();
    if manual {
        for side in [Corp, Runner] {
            t.update(side, "windows").unwrap();
        }
    }
    t.configure(&mut game);
    t.settle(&mut game).unwrap();
    (game, t, uid)
}

fn apply(game: &mut ManualMatch, t: &mut Timing, a: Action) {
    let seat = game.trusted_game().side;
    let i = game
        .menu(seat)
        .iter()
        .position(|x| *x == a)
        .unwrap_or_else(|| panic!("{a:?} missing in {:?}", game.menu(seat)));
    game.apply(seat, game.revision(), i).unwrap();
    t.settle(game).unwrap();
}

fn next(game: &mut ManualMatch, t: &mut Timing, funding: &mut u8) -> f64 {
    for _ in 0..24 {
        let g = game.trusted_game();
        let v = game.observation(g.side).unwrap();
        if v.psi.is_some() || g.phase == Phase::Action {
            return sample("same-deal", &v, g.decision_number()).unwrap();
        }
        let action = if game.menu(g.side).contains(&Action::Funding(1)) {
            *funding += 1;
            Action::Funding(1)
        } else {
            Action::Continue
        };
        apply(game, t, action);
    }
    panic!("expected a sealed bid or an action")
}

#[test]
fn a_hidden_bid_and_transcript_cannot_change_the_other_seats_private_sample_or_game_rng() {
    let project = |first| {
        let (mut game, mut t, _) = setup(false, false);
        next(&mut game, &mut t, &mut 0);
        apply(&mut game, &mut t, Action::Run("remote1".into()));
        next(&mut game, &mut t, &mut 0);
        apply(&mut game, &mut t, Action::Bid(first));
        let roll = next(&mut game, &mut t, &mut 0);
        let g = game.trusted_game();
        let n = g.decision_number();
        let v = game.observation(Runner).unwrap();
        assert!(v.psi.is_some());
        let opp = List::from([(id("adrian_seis").unwrap(), 1), (id("bellona").unwrap(), 1)]);
        let pick = |r| {
            let d = trace7_ai::decide(
                &v,
                &Memory::default(),
                Context {
                    level: 2,
                    practice: true,
                    opponent: Some(&opp),
                    roll: Some(r),
                    ..Default::default()
                },
            )
            .unwrap();
            v.offers[d.index].amount.unwrap()
        };
        let amount = pick(roll);
        assert_eq!(pick(roll), amount);
        let mut bids = std::collections::BTreeSet::new();
        for i in 0..40 {
            bids.insert(pick(
                sample_for("same-deal", &v, n, &i.to_string()).unwrap(),
            ));
        }
        assert_eq!(bids.len(), 3);
        game.begin_revision(19);
        assert_eq!(
            sample("same-deal", &game.observation(Runner).unwrap(), n),
            Some(roll)
        );
        (roll, amount, game.trusted_game().clone().random(100000))
    };
    assert_eq!(project(0), project(2));
    assert_eq!(
        project(1).2,
        setup(false, false).0.trusted_game().clone().random(100000)
    );
}

fn restore(game: &ManualMatch) -> ManualMatch {
    let binding = Binding {
        key: &[42; 32],
        id: "sealed",
        seed: "puzzle/sealed",
        formats: ["puzzle"; 2],
        step: 1,
    };
    let (bytes, _) = binding.save_step(game, &(), None).unwrap();
    let frame = binding.open_step(&bytes, None).unwrap();
    let (restored, ()): (_, ()) = binding.resume_step(&frame).unwrap();
    restored
}

#[test]
fn two_runs_keep_distinct_action_and_contest_ordinals_across_timing_and_restart() {
    let turn = |manual: bool| {
        let (mut game, mut t, uid) = setup(true, manual);
        let mut bids = vec![];
        let mut actions = vec![];
        let mut funding = 0;
        for action in [
            Action::Run("hq".into()),
            Action::Credit,
            Action::Run("hq".into()),
        ] {
            actions.push(next(&mut game, &mut t, &mut funding).to_bits());
            assert_eq!(game.trusted_game().side, Runner);
            let run = matches!(action, Action::Run(_));
            apply(&mut game, &mut t, action);
            if !run {
                continue;
            }
            for side in [Corp, Runner] {
                let r = next(&mut game, &mut t, &mut funding);
                assert_eq!(side, game.trusted_game().side);
                assert_eq!(game.observation(side).unwrap().psi.unwrap().uid, uid);
                assert_eq!(
                    game.trusted_game().decision_number() as usize,
                    bids.len() / 2
                );
                bids.push(r.to_bits());
                if manual {
                    for _ in 0..2 {
                        t.update(side, "hold").unwrap();
                        t.reconfigure(&mut game, side, "hold").unwrap();
                    }
                    game = restore(&game);
                    assert_eq!(next(&mut game, &mut t, &mut funding), r);
                }
                apply(&mut game, &mut t, Action::Bid(1));
            }
        }
        actions.push(next(&mut game, &mut t, &mut funding).to_bits());
        assert_eq!(funding, if manual { 2 } else { 0 });
        for vals in [&actions, &bids] {
            assert_eq!(
                vals.iter().collect::<std::collections::BTreeSet<_>>().len(),
                4
            );
        }
        let g = game.trusted_game();
        (actions, bids, [g.corp.credits, g.runner.credits])
    };
    assert_eq!(turn(true), turn(false));
}
