use super::*;
use trace7_rules::{
    Effect,
    Side::Corp,
    cards::{CorpEffect, orders::Build},
    id,
};

fn history(game: trace7_rules::Game) -> PathState {
    PathState {
        forks: Vec::new(),
        game: ManualMatch::opened(game),
        bindings: Default::default(),
        preview: Default::default(),
        evidence: Default::default(),
    }
}

#[test]
fn repeated_trigger_is_narrowed_by_a_later_legal_install_in_either_order() {
    let mut initial = bindings::duplicate_deal();
    initial.corp.identity.id = id("ob_superheavy_logistics_extract_export_excel").unwrap();
    initial.corp.deck[0].id = id("ice_wall").unwrap();
    initial.corp.deck[1].id = id("enigma").unwrap();
    let source = initial.corp.identity.uid;
    let selected = initial.corp.deck[0].uid;
    // Two triggers on one physical copy, both offering the same yes/no
    // question. The later choice, not the actor or next prompt, separates them.
    for prices in [[1, 3], [3, 1]] {
        let mut f = Frontier::default();
        f.paths.push(history(initial.clone()));
        f.follow(1, |_| {
            Ok(prices
                .into_iter()
                .map(|price| {
                    let mut game = initial.clone();
                    game.ask(
                        Corp,
                        Corp,
                        source,
                        Effect::Corp(CorpEffect::Build(Build::OfferSearch(price))),
                    )
                    .unwrap();
                    history(game)
                })
                .collect())
        })
        .unwrap();
        f.follow(3, |mut p| {
            let index = p
                .game
                .menu(Corp)
                .iter()
                .position(|a| *a == Action::Answer(true))
                .ok_or("answer")?;
            p.game.apply(Corp, 0, index)?;
            Ok(vec![p])
        })
        .unwrap();
        assert_eq!(f.paths.len(), 2);
        f.follow(4, |p| {
            if !p.game.menu(Corp).contains(&Action::Select(selected)) {
                return Err("offer");
            }
            Ok(vec![p])
        })
        .unwrap();
        let mut summary = json!({});
        f.finish(None, &mut summary).unwrap();
        assert_eq!(summary["firstSplit"], 1);
        assert_eq!(summary["firstNarrowing"], 4);
        assert_eq!(summary["compatiblePaths"], 1);
        assert_eq!(summary["reconstruction"], "one-survivor");
        assert_eq!(summary["survivingSiblings"]["1"], 1);
    }
}

#[test]
fn a_three_copy_order_can_match_the_whole_history_without_proving_a_physical_permutation() {
    let initial = bindings::duplicate_deal();
    let mut f = Frontier::default();
    f.paths.push(history(initial.clone()));
    f.follow(1, |_| {
        let mut paths = vec![];
        for first in 0..3 {
            for second in 0..3 {
                if first == second {
                    continue;
                }
                let mut game = initial.clone();
                game.ask(
                    Corp,
                    Corp,
                    game.corp.identity.uid,
                    Effect::OrderRd {
                        side: Corp,
                        count: 3,
                    },
                )
                .unwrap();
                let mut path = history(game);
                let group = [first, second, 3 - first - second].map(|i| initial.corp.deck[i].uid);
                path.game.apply_picks(Corp, 0, group.to_vec()).unwrap();
                let game = path.game.trusted_game();
                assert!(game.selected.is_empty());
                assert!(
                    game.corp
                        .deck
                        .iter()
                        .map(|p| p.id)
                        .eq(initial.corp.deck.iter().map(|p| p.id))
                );
                paths.push(path);
            }
        }
        Ok(paths)
    })
    .unwrap();
    let mut summary = json!({});
    f.finish(None, &mut summary).unwrap();
    assert_eq!(summary["compatiblePaths"], 6);
    assert_eq!(summary["reconstruction"], "plausible");
    assert_eq!(summary["survivingSiblings"]["1"], 6);
    assert!(summary.get("firstNarrowing").is_none());
}

#[test]
fn a_later_order_or_a_search_limit_cannot_prove_an_unrelated_earlier_pick() {
    let g = bindings::duplicate_deal();
    let mut f = Frontier::default();
    f.paths.push(history(g.clone()));
    f.follow(2, |_| Ok(vec![history(g.clone()), history(g.clone())]))
        .unwrap();
    f.follow(4, |path| {
        if path.game.trusted_game().side == Corp {
            Ok(vec![history(g.clone()), history(g.clone())])
        } else {
            Err("actor")
        }
    })
    .unwrap();
    let mut summary = json!({});
    f.finish(None, &mut summary).unwrap();
    assert_eq!(summary["survivingSiblings"], json!({"2":2,"4":2}));
    assert_eq!(summary["compatiblePaths"], 4);

    let mut bounded = Frontier::default();
    bounded.paths.push(history(g.clone()));
    assert_eq!(
        bounded.follow(2, |_| {
            Ok((0..=MAX_HISTORIES).map(|_| history(g.clone())).collect())
        }),
        Err("history budget")
    );
}

#[test]
fn a_plausible_history_keeps_all_evidence_from_one_surviving_path() {
    let g = bindings::duplicate_deal();
    for reverse in [false, true] {
        let mut f = Frontier::default();
        f.paths.push(history(g.clone()));
        f.follow(1, |_| {
            let mut a = history(g.clone());
            a.evidence.searches = 1;
            a.evidence.callback = true;
            let mut b = history(g.clone());
            b.evidence.draws = 2;
            b.evidence.replacement = true;
            Ok(if reverse { vec![b, a] } else { vec![a, b] })
        })
        .unwrap();
        let mut summary = json!({});
        f.finish(None, &mut summary).unwrap();
        assert_eq!(summary["reconstruction"], "plausible");
        assert_eq!(summary["witnessSearches"], 1);
        assert_eq!(summary["tsCallbackBreakPrice"], true);
        assert!(summary.get("witnessDraws").is_none());
        assert!(summary.get("tsPreRemovalInstallPrice").is_none());
    }
}

#[test]
fn repeated_searches_can_prove_one_whole_path_without_counting_all_permutations() {
    let game = bindings::duplicate_deal();
    // 2^8 histories would exceed the simultaneous limit. The last
    // selection must be backtracked to match the ensuing decision.
    let mut summary = json!({});
    let mut rejected = false;
    Frontier::prove(10, None, &mut summary, |f, index| {
        if index == 0 {
            f.paths.push(history(game.clone()));
            return Ok(());
        }
        f.follow(index as i32, |path| {
            if index == 9 {
                if path.evidence.searches == 0 {
                    rejected = true;
                    return Err("offer");
                }
                return Ok(vec![path]);
            }
            let mut other = history(game.clone());
            other.evidence.searches = path.evidence.searches + 1;
            Ok(vec![path, other])
        })
    })
    .unwrap();
    assert!(rejected);
    assert_eq!(summary["reconstruction"], "witness-only");
    assert_eq!(summary["witnessSearches"], 1);
    assert!(summary.get("compatiblePaths").is_none());
    let mut failed = json!({});
    assert!(
        Frontier::prove(2, None, &mut failed, |f, i| {
            if i > 0 {
                return Err("offer");
            }
            f.paths
                .extend([history(game.clone()), history(game.clone())]);
            Ok(())
        })
        .is_err()
    );
    assert!(failed.get("reconstruction").is_none());
}
