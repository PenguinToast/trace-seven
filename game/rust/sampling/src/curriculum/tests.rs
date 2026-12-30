use super::*;
use Mode::Smart;
use Pool::{Standard, Varied};
use Stage::*;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use trace7_live::manual::view::view;
use trace7_rules::{
    Piece,
    Side::{Corp, Runner},
};

mod lessons;

fn ids(cards: &[Piece]) -> Vec<PrintId> {
    cards.iter().map(|p| p.id).collect()
}

fn project(g: &Game, seat: Side) -> Value {
    let menu = if g.side == seat {
        g.legal_actions()
    } else {
        vec![]
    };
    view(g, seat, &menu)
}

fn quantities(cards: impl IntoIterator<Item = PrintId>) -> BTreeMap<PrintId, usize> {
    let mut counts = BTreeMap::new();
    for p in cards {
        *counts.entry(p).or_default() += 1;
    }
    counts
}

fn inventory(sample: &Sample) {
    let g = &sample.game;
    assert!(g.objective.is_none() && g.mission.is_none() && g.heist.is_none());
    let mut uids = HashSet::new();
    let mut all = Vec::new();
    for p in g
        .servers
        .iter()
        .flat_map(|s| s.ice.iter().chain(&s.root))
        .chain(&g.rig)
        .chain([&g.corp, &g.runner].into_iter().flat_map(|p| {
            p.hand
                .iter()
                .chain(&p.deck)
                .chain(&p.scored)
                .chain(&p.discard)
                .chain(&p.removed)
        }))
    {
        assert!(uids.insert(p.uid));
        all.push(p.id);
    }
    for d in sample.pair {
        assert!(d.legal(), "{}", d.name);
        assert_eq!(g.goal_for(d.side()), 7);
        assert_eq!(g.player(d.side()).identity.id, d.identity);
        let mut actual: Vec<_> = all
            .iter()
            .copied()
            .filter(|id| id.card().side == d.side())
            .collect();
        let expected: BTreeMap<_, _> = d.entries().map(|(id, n)| (id, usize::from(n))).collect();
        assert_eq!(quantities(actual.iter().copied()), expected);
        actual.sort_unstable_by_key(|p| p.name());
        assert_eq!(actual, d.deck().copies);
    }
}

#[test]
fn opening_handicap_changes_only_the_public_score_and_preserves_both_deals() {
    for pool in [Pool::Starter, Varied, Standard] {
        let pair = matchups(pool, 0)[0];
        let make = || Game::new("opening-lead", pair.map(List::deck)).unwrap();
        let (mut plain, mut lead) = (make(), make());
        let goal = lead.goal;
        assert!(opening_handicap(&mut lead, goal).is_err());
        opening_handicap(&mut lead, 5).unwrap();
        assert!(opening_handicap(&mut lead, 1).is_err());
        for steps in 0..=2 {
            for side in [Corp, Runner] {
                let a = project(&plain, side);
                let b = project(&lead, side);
                assert_eq!(
                    b["corp"]["points"],
                    a["corp"]["points"].as_i64().unwrap() + 5
                );
                assert_eq!(b["corp"]["goal"], a["corp"]["goal"]);
                assert_eq!(b["runner"]["points"], a["runner"]["points"]);
                assert_eq!(a[side.name()]["hand"], b[side.name()]["hand"]);
                let (p, q) = (plain.player(side), lead.player(side));
                assert_eq!(ids(&q.deck), ids(&p.deck));
                for player in [p, q] {
                    assert_eq!(
                        quantities(player.deck.iter().chain(&player.hand).map(|p| p.id)),
                        quantities(pair[side as usize].deck().copies)
                    );
                }
            }
            assert_eq!(plain.random_index, lead.random_index);
            if steps == 2 {
                break;
            }
            for g in [&mut plain, &mut lead] {
                assert!(g.legal_actions().contains(&Action::Keep));
                g.apply(Action::Keep).unwrap();
            }
        }
        assert!(opening_handicap(&mut plain, 1).is_err());
    }
}

#[test]
fn all_stages_conserve_two_legal_registrations_and_exclude_non_training_fields() {
    for pool in [Varied, Standard] {
        for i in 0..STAGES.len() * 3 {
            let sample = curriculum(&format!("inventory/{i}"), i, pool, Smart).unwrap();
            inventory(&sample);
            assert_eq!(sample.stage, STAGES[i % STAGES.len()]);
            assert!(
                !sample.game.is_finished() && sample.game.legal_actions().len() > 1,
                "{pool:?} {i} {:?}",
                sample.game.legal_actions()
            );
        }
    }
    for pool in [
        Pool::Swiss,
        Pool::Dev,
        Pool::Confirm,
        Pool::All,
        Pool::Starter,
    ] {
        assert!(matches!(
            curriculum("inventory", 0, pool, Smart),
            Err("Expected a training pool")
        ));
    }
}

fn pilot(stage: Stage) -> Sample {
    let i = STAGES.iter().position(|&s| s == stage).unwrap();
    curriculum(&format!("pilot/{i}"), i, Standard, Smart).unwrap()
}

#[test]
fn movement_offers_a_real_exit_in_both_combined_and_separate_windows() {
    let i = STAGES.iter().position(|&s| s == Defend).unwrap();
    for mode in [Smart, Mode::Always] {
        let mut g = curriculum(&format!("pilot/{i}"), i, Standard, mode)
            .unwrap()
            .game;
        let points = g.runner.points;
        let launch = first_run(&mut g, mode).unwrap();
        g.apply(launch).unwrap();
        let mut menu = settle(&mut g, mode).unwrap();
        // Pass the unrezzed guard. Manual play must still pass both movement
        // windows before choosing whether to proceed to the agenda.
        for _ in 0..16 {
            if g.continue_approaches() {
                break;
            }
            assert!(menu.contains(&Action::Continue));
            g.apply(Action::Continue).unwrap();
            menu = settle(&mut g, mode).unwrap();
        }
        assert!(g.continue_approaches());
        assert_eq!(run::combined_movement(&g), mode == Smart);
        assert!(menu.contains(&Action::Continue));
        let exit = Action::Encounter(Choice::JackOut);
        assert!(menu.contains(&exit));
        g.apply(exit).unwrap();
        if mode == Smart {
            assert_eq!(g.side, Corp);
            assert!(g.movement_queued(Runner));
            g.apply(Action::Continue).unwrap();
        }
        assert!(g.run.is_none());
        assert_eq!(g.runner.points, points);
        assert!(!g.is_finished());
    }
}

fn play(g: &mut Game, action: Action, timing: Mode) {
    assert!(
        g.legal_actions().contains(&action),
        "{action:?} absent at {} in {:?}",
        g.phase_name(),
        g.legal_actions()
    );
    g.apply(action).unwrap();
    settle(g, timing).unwrap();
}

fn act(g: &mut Game, filter: impl Fn(&Action) -> bool) {
    let action = g
        .legal_actions()
        .into_iter()
        .find(filter)
        .unwrap_or_else(|| panic!("{} {:?}", g.phase_name(), g.legal_actions()));
    play(g, action, Smart);
}

fn winner(g: &Game, seat: Side) {
    assert_eq!(g.winner, Some(seat));
    assert_eq!(g.reason.as_deref(), Some("points"));
}

#[test]
fn scoring_requires_the_remaining_credit_install_and_advancement_actions() {
    let score = |a: &Action| matches!(a, Action::Score(_));
    let advance = |a: &Action| matches!(a, Action::Advance(_));
    for stage in [Score, Advance, Economy, Build, Install] {
        let g = &mut pilot(stage).game;
        if stage == Economy {
            assert_eq!(g.corp.credits, 0);
            assert!(!g.legal_actions().iter().any(advance));
            play(g, Action::Credit, Smart);
        }
        if stage == Install {
            let action = g
                .legal_actions()
                .into_iter()
                .find(|a| {
                    matches!(a,Action::Install{uid,server:Some(s),..}
                if s=="new"&&g.piece(*uid).unwrap().id.card().advancement==Some(2))
                })
                .unwrap();
            play(g, action, Smart);
        }
        let advances = match stage {
            Score => 0,
            Build | Install => 2,
            _ => 1,
        };
        for _ in 0..advances {
            assert!(!g.legal_actions().iter().any(score));
            act(g, advance);
        }
        assert!(!g.is_finished());
        act(g, score);
        winner(g, Corp);
    }
}

fn finish_access(g: &mut Game) {
    for _ in 0..16 {
        if g.is_finished() {
            return;
        }
        act(g, |a| {
            matches!(a, Action::Continue | Action::Encounter(Choice::Steal))
        });
    }
    panic!("unsettled access");
}

#[test]
fn missing_the_last_advance_exposes_a_winning_steal_next_turn() {
    let g = &mut pilot(Advance).game;
    play(g, Action::Credit, Smart);
    play(g, Action::EndTurn, Smart);
    act(g, remote);
    finish_access(g);
    winner(g, Runner);
}

#[test]
fn rezzing_the_guard_changes_the_winner_on_the_same_deal() {
    for defend in [true, false] {
        let g = &mut pilot(Defend).game;
        act(g, remote);
        assert_eq!(g.side, Corp);
        if defend {
            act(g, |a| matches!(a, Action::Rez { .. }));
            for _ in 0..20 {
                if g.legal_actions()
                    .iter()
                    .any(|a| matches!(a, Action::Advance(_)))
                {
                    break;
                }
                act(g, |a| matches!(a, Action::Continue | Action::EndTurn));
            }
            act(g, |a| matches!(a, Action::Advance(_)));
            act(g, |a| matches!(a, Action::Score(_)));
            winner(g, Corp);
        } else {
            finish_access(g);
            winner(g, Runner);
        }
    }
}

// A reproducible diagnostic means the same intervention, not just two
// legal decks. Freeze the original seed schedule over the named training
// corpora. The digest covers inventories in placement order and resources,
// never rendered prompts, opaque card handles or engine-internal indices.
fn record_deal(hash: &mut Sha256, g: &Game) {
    let mut fields = vec![g.turn.to_string()];
    for p in [&g.corp, &g.runner] {
        fields.extend([p.identity.id.name().to_string(), p.credits.to_string()]);
        fields.extend(
            p.hand
                .iter()
                .chain(&p.deck)
                .chain(&p.discard)
                .chain(&p.scored)
                .map(|p| p.id.name().to_owned()),
        );
    }
    fields.extend(
        g.servers
            .iter()
            .flat_map(|s| s.ice.iter().chain(&s.root))
            .chain(&g.rig)
            .map(|p| p.id.name().to_owned()),
    );
    hash.update(fields.join("/"));
    hash.update(b"\n");
}

#[test]
fn seeded_inventory_and_diagnostic_deals_reproduce_the_reference_experiments() {
    for (pool, inventory, lessons) in [
        (
            Standard,
            "da33504ef61f769f5c3215cba3ba9aff8697992b7d39b24cc2e0e71322327acb",
            "767195da54c9d8bcf2c9c79a326753962e029279d7f07a5a6de7bab194cf2677",
        ),
        (
            Varied,
            "f7d7a3b46eeedf06011eb4a645a51ab3cb671efbd13eb914531559b032fa54b9",
            "1243941382f629dd7589770b83d610f08beda3aaa465f64f6d41be9eda90453e",
        ),
    ] {
        let mut a = Sha256::new();
        let mut b = Sha256::new();
        for i in 0..24 {
            let sample = curriculum(&format!("inventory/{i}"), i, pool, Smart).unwrap();
            record_deal(&mut a, &sample.game);
        }
        for i in 0..16 {
            let sample = breaker_lesson(
                &format!("lesson/{i}"),
                i,
                pool,
                Variant::Grip,
                Smart,
                false,
                None,
            )
            .unwrap();
            record_deal(&mut b, &sample.start.game);
        }
        assert_eq!(format!("{:x}", a.finalize()), inventory, "{pool:?}");
        assert_eq!(format!("{:x}", b.finalize()), lessons, "{pool:?}");
    }
}
