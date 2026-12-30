//! Native first-action search and information boundaries from expert.test.ts.
use super::*;
use crate::{
    decks::preset_deck,
    expert::proposals,
    priors::fixture::first_action,
    worlds::tests::{observe, pile},
};
use trace7_catalog::{
    Side::{Corp, Runner},
    id,
};
use trace7_heist::opponent::{Division, Faction, Opponent, Plan};
use trace7_rules::{Game, Phase};

fn spar(seed: &str, seat: Side, advanced: bool, pair: usize) -> (Game, Memory, [List; 2]) {
    let prefix = if advanced { "adv" } else { "spar" };
    let family = if advanced { "advanced" } else { "faction" };
    let decks = ["hb", ["anarch", "criminal", "shaper"][pair]]
        .map(|suffix| preset_deck(&format!("{prefix}-{suffix}")));
    let lists = pile(&decks);
    let g = Game::new(&format!("{seed}/{family}/{pair}"), decks).unwrap();
    let mut point = DecisionPoint::new(g);
    let mut memories: [Memory; 2] = Default::default();
    for _ in 0..150 {
        point = crate::refine::next(point).unwrap();
        let g = point.game();
        if g.side == seat && g.active == seat && g.phase == Phase::Action {
            return (
                point.into_game(),
                std::mem::take(&mut memories[seat as usize]),
                lists,
            );
        }
        let v = point.observation().unwrap();
        let m = &mut memories[v.side as usize];
        let d = decide(&v, m, context(Some(&lists[v.side as usize]))).unwrap();
        *m = d.memory;
        point = point.play(d.index).unwrap();
    }
    panic!("No action phase")
}

#[test]
fn registration_order_does_not_change_a_proposed_deal_on_either_seat() {
    for side in [Corp, Runner] {
        let (g, m, lists) = spar("count-order", side, false, 0);
        let v = observe(&g);
        let own = &lists[side as usize];
        let reversed = own.iter().rev().map(|(&k, &v)| (k, v)).collect();
        let sample = |list| proposals(&v, &m, list, &Briefing::default(), 3);
        let worlds = sample(own);
        assert_eq!(worlds.len(), 3);
        assert_eq!(worlds, sample(&reversed));
        assert!(worlds.iter().all(|w| w.branch(&v).is_some()));
    }
}

#[test]
fn support_bound_is_strict_and_failed_branches_never_count_as_losses() {
    for side in [Corp, Runner] {
        let (g, _, _) = spar("search-bound", side, false, 1);
        let v = observe(&g);
        let config = Config {
            support: 5. / 6.,
            ..Config::default()
        };
        let run = |explain, misses| {
            compare(&v, &[0, 1], Config { explain, ..config }, |i| {
                Some(vec![0.4, if i < misses { 0.3 } else { 0.8 }])
            })
        };
        for explain in [false, true] {
            let exactly = run(explain, 1);
            assert_eq!(
                (exactly.selected, exactly.valid, exactly.branches),
                (1, 6, 12)
            );
            if explain {
                assert_eq!(exactly.choices[1].better, 5);
            }
        }
        let fast = run(false, 2);
        let full = run(true, 2);
        assert_eq!((fast.selected, full.selected), (0, 0));
        assert!(fast.branches < full.branches);
        let insufficient = compare(&v, &[0, 1], config, |i| (i >= 2).then(|| vec![0.1, 0.9]));
        assert!(insufficient.skipped);
        assert_eq!(
            (
                insufficient.incomplete,
                insufficient.valid,
                insufficient.selected
            ),
            (2, 4, 0)
        );
    }
}

#[test]
fn a_shared_deal_scores_each_opening_as_in_an_independent_rollout() {
    for (side, seed, pair) in [(Runner, "search-bound", 2), (Corp, "search-bound-50", 1)] {
        let (g, saved, lists) = spar(seed, side, false, pair);
        let v = observe(&g);
        let own = &lists[side as usize];
        let (base, scores) = ranked(&v, &saved, context(Some(own))).unwrap();
        let options = candidates(&v, base.index, &scores, 2);
        assert_eq!(options.len(), 2);
        let mut reversed = v.clone();
        reversed.offers.reverse();
        let (other, ranks) = ranked(&reversed, &saved, context(Some(own))).unwrap();
        let reversed_options = candidates(&reversed, other.index, &ranks, 2);
        assert_eq!(
            options.iter().map(|&i| &v.offers[i]).collect::<Vec<_>>(),
            reversed_options
                .iter()
                .map(|&i| &reversed.offers[i])
                .collect::<Vec<_>>(),
        );
        let mut briefing = Briefing::default();
        if side == Corp {
            briefing.gear = priors::visible_gear(&v);
        }
        let worlds = proposals(&v, &saved, own, &briefing, 1);
        let memory = saved.observed(&v);
        let score = |picks: &[usize]| trials(&v, &memory, &worlds[0], picks).unwrap();
        let shared = score(&options);
        assert!(shared.iter().all(|v| v.is_finite()));
        for (&option, value) in options.iter().zip(shared) {
            assert_eq!(score(&[option]), [value]);
        }
    }
}

#[test]
fn pruning_agrees_with_full_rollouts_in_choice_and_committed_memory() {
    for (side, seed, pair, support) in [
        (Runner, "search-bound", 2, 0.6),
        (Corp, "search-bound-50", 1, 5. / 6.),
    ] {
        let (g, m, lists) = spar(seed, side, false, pair);
        let v = observe(&g);
        let run = |explain| {
            Pilot::new(
                side,
                Config {
                    support,
                    width: 2,
                    explain,
                    ..Config::default()
                },
                Briefing::default(),
            )
            .choose(&v, &m, Some(&lists[side as usize]))
            .unwrap()
        };
        let (fast, short) = run(false);
        let (full, long) = run(true);
        assert_eq!(fast.index, full.index);
        assert_eq!(fast.memory, full.memory);
        let own = &lists[side as usize];
        assert_eq!(
            fast.memory,
            memory_after(&v, &m, context(Some(own)), fast.index).unwrap()
        );
        assert_eq!(long.valid, 6, "{side:?} {long:?}");
        assert!(short.branches <= long.branches);
        assert_eq!(long.choices.len(), 2);
        if side == Runner {
            assert_eq!(long.choices[0].id, Some(id("conduit").unwrap()));
            // The shortlisted fresh central depends on the opening policy.
            // The bound must still reject the run early and keep the install.
            assert!(matches!(
                long.choices[1].server.as_deref(),
                Some("rd" | "hq")
            ));
            assert_eq!(long.selected, 0, "{long:?}");
            assert!(short.branches < long.branches, "{short:?} vs {long:?}");
        } else {
            // Recount support using one fresh branch per operation. The
            // exact five-vote boundary is covered above with fixed scores.
            assert_eq!(long.choices[0].id, Some(id("hansei_review").unwrap()));
            assert_eq!(
                long.choices[1].id,
                Some(id("predictive_planogram").unwrap())
            );
            assert_eq!((short.selected, long.selected), (1, 1));
            assert_eq!(
                v.offers[fast.index].id,
                Some(id("predictive_planogram").unwrap())
            );
            let first = decide(&v, &m, context(Some(own))).unwrap().index;
            assert_eq!(v.offers[first].id, Some(id("hansei_review").unwrap()));
            let briefing = Briefing {
                gear: priors::visible_gear(&v),
                ..Briefing::default()
            };
            let worlds = proposals(&v, &m, own, &briefing, 6);
            assert_eq!(worlds.len(), 6);
            let observed = m.observed(&v);
            let mut votes = 0;
            for world in worlds {
                let score = |pick| trials(&v, &observed, &world, &[pick]).unwrap()[0];
                let (review, planogram) = (score(first), score(fast.index));
                assert!(review.is_finite() && planogram.is_finite());
                votes += u32::from(planogram > review + 0.002);
            }
            assert!(votes >= 5);
            assert_eq!(long.choices[1].better, votes);
        }
    }
}

fn privacy(mut g: Game, m: Memory, lists: [List; 2], briefing: Briefing) {
    let side = g.side;
    let own = &lists[side as usize];
    let run = |v: &Observation| {
        let worlds = proposals(v, &m, own, &briefing, 3);
        assert_eq!(worlds.len(), 3);
        for w in &worlds {
            assert!(
                w.branch(v).is_some(),
                "invalid branch for {:?} {:?}",
                side,
                v.heist
            );
        }
        let cfg = Config {
            explain: true,
            worlds: 2,
            width: 2,
            ..Config::default()
        };
        let mut pilot = Pilot::new(side, cfg, briefing.clone());
        let (decision, report) = pilot.choose(v, &m, Some(own)).unwrap();
        assert_eq!(report.valid, 2, "{side:?} {report:?}");
        assert_eq!(report.choices.len(), 2);
        let action = &v.offers[decision.index];
        let trace = &report.choices[report.selected];
        assert_eq!(
            (
                action.kind.key(),
                action.id,
                &action.server,
                action.ability_mode
            ),
            (trace.kind, trace.id, &trace.server, trace.mode)
        );
        assert!(
            Pilot::new(side.other(), cfg, Briefing::default())
                .choose(v, &m, Some(own))
                .is_err()
        );
        (
            worlds.iter().map(|w| &w.deal).cloned().collect::<Vec<_>>(),
            report,
            decision.index,
            models::features(v),
            models::behavior(v, None),
        )
    };
    let before = run(&observe(&g));
    let opponent = g.player_mut(side.other());
    let card = opponent.hand.first().unwrap().id;
    let i = opponent.deck.iter().position(|p| p.id != card).unwrap();
    std::mem::swap(&mut opponent.hand[0], &mut opponent.deck[i]);
    g.corp.deck.reverse();
    g.runner.deck.reverse();
    if side == Runner {
        let hidden = g
            .servers
            .iter_mut()
            .flat_map(|s| &mut s.root)
            .find(|p| !p.rezzed && !p.faceup)
            .expect("hidden installation");
        hidden.handle += 100_000;
    }
    assert_eq!(run(&observe(&g)), before);
    assert!(g.observe(side.other(), &g.actions()).is_err());
}

#[test]
fn corp_search_is_invariant_to_grip_and_deck_order_in_sparring_and_headquarters() {
    let (g, m, lists) = spar("hidden-hand", Corp, false, 0);
    privacy(g, m, lists, Briefing::default());
    let (g, m, lists) = first_action(Corp, "hidden-hand/2", Faction::Weyland, None, 4, "jeitinho");
    privacy(g, m, lists, Briefing::default());
}
#[test]
fn runner_search_ignores_private_hq_draw_order_and_hidden_root_identity_with_or_without_intel() {
    for (faction, division, seed) in [
        (Faction::Nbn, None, "simulation-test/nbn/1"),
        (Faction::Jinteki, Some(Division::Jinteki), "swap-read/0"),
    ] {
        let (g, m, lists) = first_action(Runner, seed, faction, division, 1, "jeitinho");
        let ice = division.map(|division| {
            Opponent {
                corp: faction,
                division,
            }
            .profile(seed)
            .ice
        });
        privacy(
            g,
            m,
            lists,
            Briefing {
                ice,
                ..Default::default()
            },
        );
    }
}

#[test]
fn guards_bind_to_one_installation_and_replacements_start_with_no_remembered_age() {
    let seed = "vis-check";
    let faction = Faction::Weyland;
    let division = Division::Weyland;
    let (g, m, lists) = first_action(Runner, seed, faction, Some(division), 4, "jeitinho");
    let mut v = observe(&g);
    let hq = &v.servers.iter().find(|s| s.id == "hq").unwrap().ice[0];
    assert!(hq.id.is_none());
    let guard = g.server("hq").unwrap().ice[0].id;
    let briefing = Briefing {
        ice: Some(
            Opponent {
                corp: faction,
                division,
            }
            .profile(seed)
            .ice,
        ),
        guards: [(hq.uid.clone(), guard)].into_iter().collect(),
        ..Default::default()
    };
    let worlds = proposals(&v, &m, &lists[1], &briefing, 4);
    assert_eq!(worlds.len(), 4);
    for world in worlds {
        assert_eq!(
            world
                .deal
                .servers
                .iter()
                .find(|s| s.id == "hq")
                .unwrap()
                .ice[0],
            guard
        );
        let restored = world.branch(&v).unwrap();
        let slot = &restored
            .view
            .servers
            .iter()
            .find(|s| s.id == "hq")
            .unwrap()
            .ice[0];
        assert!(slot.id.is_none());
    }
    let remote = v.servers.iter().position(|s| s.id == "remote1").unwrap();
    v.servers[remote].root = vec![trace7_rules::observation::Card {
        uid: "first".into(),
        ..Default::default()
    }];
    let prev = models::History::snapshot(&v, None);
    v.turn += 1;
    let old = models::location(&v, &v.servers[remote], Some(&prev)).unwrap();
    v.servers[remote].root[0].uid = "replacement".into();
    let new = models::location(&v, &v.servers[remote], Some(&prev)).unwrap();
    assert_ne!(old, new);
    let next = models::History::snapshot(&v, Some(&prev));
    assert_eq!(next.since("replacement"), Some(v.turn));
    assert_eq!(next.since("first"), None);
    let (corp, _, _) = spar("other", Corp, false, 0);
    assert!(models::behavior(&observe(&corp), None).is_none());
}

#[test]
fn scored_negative_points_survive_sampling_and_both_seats_observe_the_same_score() {
    let (mut g, m, lists) = spar("nightmare-check", Corp, true, 0);
    let name = id("nightmare_archive").unwrap();
    let p = &mut g.corp;
    let mut piece = if let Some(i) = p.hand.iter().position(|p| p.id == name) {
        p.hand.remove(i)
    } else {
        p.deck
            .remove(p.deck.iter().position(|p| p.id == name).unwrap())
    };
    piece.score_value = Some(-1);
    piece.faceup = true;
    g.runner.scored.push(piece);
    g.runner.points = -1;
    let v = observe(&g);
    assert_eq!(v.runner.points, -1);
    let worlds = proposals(&v, &m, &lists[0], &Briefing::default(), 1);
    let mut branch = worlds[0].branch(&v).unwrap();
    assert_eq!(branch.view.runner.points, -1);
    branch.game.side = Runner;
    assert_eq!(observe(&branch.game).runner.points, -1);
    assert_eq!(branch.game.runner.scored[0].score_value, Some(-1));
}

#[test]
fn a_missing_registration_preserves_the_pilot_choice_and_next_memory() {
    let (g, m, _) = spar("unknown-identity", Runner, false, 2);
    let v = observe(&g);
    let expected = decide(&v, &m, context(None)).unwrap();
    let mut pilot = Pilot::new(Runner, Config::default(), Briefing::default());
    let (actual, report) = pilot.choose(&v, &m, None).unwrap();
    assert!(report.skipped);
    assert_eq!(expected.index, actual.index);
    assert_eq!(expected.memory, actual.memory);
}
#[test]
fn security_three_overwrite_uses_the_upgraded_registration_without_a_commander() {
    let rival = Opponent {
        corp: Faction::Hb,
        division: Division::Hb,
    };
    let seed = (0..100)
        .map(|i| format!("overwrite-hypothesis/{i}"))
        .find(|s| rival.profile(s).plan == Plan::Overwrite)
        .unwrap();
    let (g, _, _) = first_action(
        Runner,
        &seed,
        rival.corp,
        Some(rival.division),
        3,
        "jeitinho",
    );
    let v = observe(&g);
    assert_eq!(v.heist.as_ref().unwrap().plan, Some(Plan::Overwrite));
    let pools = priors::hypotheses(&v, Some(3), &[]);
    assert!(!pools.is_empty());
    for list in pools {
        assert!(list.contains_key(&id("nightmare_archive").unwrap()));
        assert!(!list.contains_key(&id("nico_campaign").unwrap()));
    }
}
