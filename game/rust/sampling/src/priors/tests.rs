use super::{fixture::first_action, *};
use trace7_catalog::{Side::Runner, id};
use trace7_heist::opponent::{Division, Faction, Plan};
use trace7_rules::observation::Card;

pub(super) const FACTIONS: [(&str, Faction); 4] = [
    ("jinteki", Faction::Jinteki),
    ("weyland", Faction::Weyland),
    ("nbn", Faction::Nbn),
    ("hb", Faction::Hb),
];

#[test]
fn a_division_identity_and_both_reports_determine_one_public_registration() {
    for (name, faction) in FACTIONS {
        for division in faction.divisions() {
            let seed = format!("simulation-test/{name}/1");
            let (g, memory, decks) =
                first_action(Runner, &seed, faction, Some(division), 1, "jeitinho");
            let v = g.observe(Runner, &g.actions()).unwrap();
            assert_eq!(v.corp.identity, Some(division.identity()));
            let raid = v.heist.as_ref().unwrap();
            let profile = trace7_heist::opponent::Opponent {
                corp: faction,
                division,
            }
            .profile(&seed);
            assert_eq!(raid.plan, Some(profile.plan));
            let pools = hypotheses_with_ice(&v, None, &[], Some(profile.ice));
            assert_eq!(pools.len(), 1, "{division:?} {raid:?}");
            let deck = decks[Side::Corp as usize]
                .iter()
                .filter(|(id, _)| id.card().set != "heist")
                .map(|(&id, &n)| (id, n))
                .collect::<List>();
            assert_eq!(pools[0], deck);
            let world = proposals(
                &v,
                &memory,
                &decks[Runner as usize],
                &Briefing {
                    ice: Some(profile.ice),
                    ..Default::default()
                },
                1,
            )
            .pop()
            .unwrap();
            let public = world
                .registration(Side::Corp)
                .iter()
                .filter(|(id, _)| id.card().set != "heist")
                .map(|(&id, &n)| (id, n))
                .collect::<List>();
            assert_eq!(public, deck);
        }
    }
}

#[test]
fn only_a_public_disclosure_resolves_the_commanders_ambiguous_division() {
    let (g, _, _) = first_action(
        Runner,
        "simulation-test/nbn/4",
        Faction::Nbn,
        Some(Division::Epiphany),
        4,
        "jeitinho",
    );
    let mut v = g.observe(Runner, &g.actions()).unwrap();
    assert_eq!(v.heist.as_ref().unwrap().plan, Some(Plan::Broadcast));
    let federal = id("federal_fundraising").unwrap();
    let quest = id("daily_quest").unwrap();
    let profile = trace7_heist::opponent::Opponent {
        corp: Faction::Nbn,
        division: Division::Epiphany,
    }
    .profile("simulation-test/nbn/4");
    let hypotheses_before = hypotheses_with_ice(&v, None, &[], Some(profile.ice));
    assert_eq!(hypotheses_before.len(), 2);
    assert!(
        hypotheses_before
            .iter()
            .any(|list| list.contains_key(&federal))
    );
    assert!(
        hypotheses_before
            .iter()
            .any(|list| list.contains_key(&quest))
    );
    v.corp.visible_hand.push(Card {
        id: Some(quest),
        ..Default::default()
    });
    let hypotheses_after = hypotheses_with_ice(&v, None, &[], Some(profile.ice));
    assert_eq!(hypotheses_after.len(), 1);
    assert!(!hypotheses_after[0].contains_key(&federal));
}

use crate::{
    expert::{Briefing, proposals},
    worlds::{Branch, World},
};
use trace7_ai::{Context, Memory, decide};
use trace7_rules::{Game, Kind, Phase, Server};

fn view(g: &Game) -> Observation {
    g.observe(Runner, &g.actions()).unwrap()
}

fn sample(v: &Observation, m: &Memory, lists: &[List; 2]) -> World {
    proposals(v, m, &lists[Runner as usize], &Briefing::default(), 1)
        .pop()
        .expect("one public world")
}

fn branch(g: &Game, m: &Memory, lists: &[List; 2]) -> Branch {
    let v = view(g);
    sample(&v, m, lists).branch(&v).expect("a playable branch")
}

#[test]
fn bangun_separates_physical_faceup_agendas_from_plausible_remembered_roots() {
    let (mut g, m, lists) = first_action(
        Runner,
        "simulation-test/weyland/1",
        Faction::Weyland,
        Some(Division::Bangun),
        1,
        "jeitinho",
    );
    let mut expected = Vec::new();
    for faceup in [true, false] {
        let index = g
            .corp
            .deck
            .iter()
            .position(|p| p.id.card().kind == Kind::Agenda)
            .unwrap();
        let mut p = g.corp.deck.remove(index);
        p.faceup = faceup;
        p.runner_seen = !faceup;
        let id = format!(
            "remote{}",
            1 + g
                .servers
                .iter()
                .filter(|s| s.id.starts_with("remote"))
                .count()
        );
        expected.push((id.clone(), p.id, faceup));
        g.servers.push(Server {
            id,
            root: vec![p],
            ice: vec![],
        });
    }
    let a = branch(&g, &m, &lists);
    for (server, print, shown) in expected {
        let copy = &a.game.server(&server).unwrap().root[0];
        assert_eq!(copy.id, print);
        assert_eq!(copy.faceup, shown);
        let projected = &a.view.servers.iter().find(|s| s.id == server).unwrap().root[0];
        assert_eq!(projected.id, shown.then_some(print));
        assert_eq!(projected.seen_id, (!shown).then_some(print));
    }
}

#[test]
fn commander_branches_are_independent_and_carry_exact_scores_and_turns() {
    for (name, faction) in FACTIONS {
        let (g, m, lists) = first_action(
            Runner,
            &format!("simulation-test/{name}/4"),
            faction,
            None,
            4,
            "jeitinho",
        );
        let v = view(&g);
        let world = sample(&v, &m, &lists);
        let mut a = world.branch(&v).expect("first branch");
        let b = world.branch(&v).expect("second branch");
        assert_eq!(a.view.corp.scored, v.corp.scored);
        assert_eq!(a.view.corp.points, v.corp.points);
        assert_eq!(a.view.corp.identity, v.corp.identity);
        assert_eq!(
            a.view.heist.as_ref().unwrap().systems,
            v.heist.as_ref().unwrap().systems
        );
        let credit = v.offers.iter().find(|o| o.kind == "credit").unwrap();
        let index = a.resolve(credit).unwrap();
        a.game.apply(a.game.actions()[index].clone()).unwrap();
        assert_eq!(i64::from(a.game.runner.credits), v.runner.credits + 1);
        assert_eq!(i64::from(b.game.runner.credits), v.runner.credits);
        let mut memories = [Memory::default(), m];
        for _ in 0..150 {
            let g = &mut a.game;
            if g.active != Runner || g.winner.is_some() {
                break;
            }
            if g.phase == Phase::Response && g.can_combine() {
                g.combine().unwrap();
            }
            let actions = g.actions();
            let observed = g.observe(g.side, &actions).unwrap();
            let memory = &mut memories[g.side as usize];
            let next = decide(
                &observed,
                memory,
                Context {
                    level: 2,
                    ..Default::default()
                },
            )
            .unwrap();
            *memory = next.memory;
            g.begin_recording();
            g.apply(actions[next.index].clone()).unwrap();
        }
        assert_eq!(a.game.active, Side::Corp);
        assert_eq!(a.game.turn, v.turn + 1);
        assert_eq!(a.game.winner, None);
        assert!(view(&g) == v);
        assert!(view(&b.game) == b.view);
    }
}

#[test]
fn a_hosted_program_and_runner_owned_scored_card_retain_origin_and_state() {
    let (mut g, m, lists) = first_action(
        Runner,
        "simulation-test/hb/1",
        Faction::Hb,
        None,
        1,
        "chisel",
    );
    let target = id("chisel").unwrap();
    let mut p = if let Some(i) = g.runner.hand.iter().position(|p| p.id == target) {
        g.runner.hand.remove(i)
    } else {
        let i = g.runner.deck.iter().position(|p| p.id == target).unwrap();
        g.runner.deck.remove(i)
    };
    let host = g.servers.iter().find(|s| !s.ice.is_empty()).expect("host");
    let site = host.id.clone();
    p.faceup = true;
    p.host = Some(host.ice[0].uid);
    p.virus = 2;
    let uid = p.uid;
    g.rig.push(p);
    let mut a = branch(&g, &m, &lists);
    let host = a.game.server(&site).unwrap().ice[0].uid;
    let copy = a.game.rig.iter_mut().find(|p| p.id == target).unwrap();
    assert_eq!(copy.host, Some(host));
    assert_eq!(copy.virus, 2);
    copy.virus += 1;
    assert_eq!(g.piece(uid).unwrap().virus, 2);

    let (mut g, m, lists) = first_action(
        Runner,
        "simulation-test/jinteki/1",
        Faction::Jinteki,
        None,
        1,
        "jeitinho",
    );
    let target = id("jeitinho").unwrap();
    let slot = g
        .runner
        .hand
        .iter()
        .position(|p| p.id == target)
        .expect("signature in grip");
    let mut p = g.runner.hand.remove(slot);
    p.faceup = true;
    p.score_value = Some(0);
    g.runner.scored.push(p);
    let b = branch(&g, &m, &lists);
    assert!(
        b.game
            .runner
            .scored
            .iter()
            .any(|p| p.id == target && p.id.card().side == Runner)
    );
    assert_eq!(b.game.runner.points, g.runner.points);
    assert_eq!(b.game.runner.deck.len(), g.runner.deck.len());
}

#[test]
fn public_registration_counts_opposing_attachments_without_learning_a_storage_print() {
    use crate::worlds::tests::{observe, scored_holdings};
    for seat in [Side::Corp, Runner] {
        let (game, lists) = scored_holdings(seat);
        let cards = PublicCards::observe(&observe(&game)).unwrap();
        let mut alternative = lists[seat.other() as usize].clone();
        assert!(cards.permits(&alternative));
        let held = if seat == Runner {
            "mca_informant"
        } else {
            "political_graffiti"
        };
        alternative.remove(&id(held).unwrap()).unwrap();
        *alternative
            .entry(
                id(if seat == Runner {
                    "hedge_fund"
                } else {
                    "sure_gamble"
                })
                .unwrap(),
            )
            .or_default() += 1;
        assert_eq!(cards.permits(&alternative), seat == Runner);
    }
}
