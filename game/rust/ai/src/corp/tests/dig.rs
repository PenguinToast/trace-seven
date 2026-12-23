//! Draw intent and its follow-through, from tests/ai/corpDig.test.ts.
use super::office::Office;
use crate::{Seat, tactics::dig::Dig};
use trace7_rules::{Side::Corp, id};

const TIP: &str = "anonymous_tip";
const WALL: &str = "ice_wall";
const FUND: &str = "hedge_fund";
const EARTH: &str = "scorched_earth";
const TARGET: &str = "high_profile_target";
const CLICKS: &str = "biotic_labor";

fn tip(deck: &[&str], other: &[&str], bank: i16, tags: u16) -> Office {
    let mut t = Office::new();
    t.game.corp.clicks = 3;
    t.game.corp.deck.clear();
    t.game.runner.tags = tags;
    t.game.corp.credits = bank;
    if tags != 0 {
        for _ in 0..6 {
            t.add("sure_gamble");
        }
    }
    for &print in deck {
        t.top(print);
    }
    t.add(TIP);
    for print in other {
        t.add(print);
    }
    for print in deck.iter().chain(other).copied().chain([TIP]) {
        *t.own.entry(id(print).unwrap()).or_default() += 1;
    }
    t
}

fn pick(t: &Office, prefix: &[&str]) -> Option<Dig> {
    let v = t.observe();
    let mut memory = t.memory.clone();
    memory.knowledge.remember_public(prefix, &[]);
    let s = Seat::new(&v, &memory, t.context());
    let dig = s.corp_dig()?;
    let a = &v.offers[dig.action];
    assert_eq!(a.id, id(TIP).ok(), "{a:?}");
    assert_eq!(dig.draws, 3);
    Some(dig)
}

fn sets(d: &Dig) -> Vec<Vec<&'static str>> {
    let mut sets: Vec<_> = d
        .sets
        .iter()
        .map(|set| {
            let mut ids: Vec<_> = set.iter().map(|p| p.name()).collect();
            ids.sort();
            ids
        })
        .collect();
    sets.sort();
    sets
}

fn win(t: &mut Office) {
    let clicks = t.game.corp.clicks;
    let first = t.act();
    assert_eq!(first.id, id(TIP).ok(), "{first:?}");
    assert_eq!(t.game.corp.clicks, clicks - 1);
    t.turn(clicks - 1);
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn count_distinct_lethal_draws_and_respect_the_known_rd_prefix() {
    let mut t = tip(&[FUND, FUND, FUND, EARTH, TARGET], &[WALL, EARTH], 30, 2);
    let first = pick(&t, &[]).unwrap();
    assert!((first.probability - 0.9).abs() < 1e-10);
    assert_eq!(first.outs, [id(TARGET).unwrap(), id(EARTH).unwrap()]);
    assert!(first.sets.is_empty());
    assert_eq!(pick(&t, &[FUND, FUND, FUND]), None);
    assert_eq!(pick(&t, &[FUND, TARGET]).unwrap().probability, 1.);
    win(&mut t);
}

#[test]
fn overlapping_pairs_count_the_triple_once_even_if_one_pair_needs_two_copies() {
    let mut t = tip(&[FUND, FUND, EARTH, EARTH, TARGET], &[WALL; 3], 6, 2);
    let first = pick(&t, &[]).unwrap();
    assert!(first.outs.is_empty());
    assert_eq!(sets(&first), [vec![TARGET, EARTH], vec![EARTH, EARTH]]);
    assert!((first.probability - 0.7).abs() < 1e-10);
    t.game.corp.deck.reverse();
    assert_eq!(pick(&t, &[]).unwrap(), first);
    t.game.corp.deck.reverse();
    assert!((pick(&t, &[EARTH, FUND]).unwrap().probability - 2. / 3.).abs() < 1e-10);
    assert_eq!(pick(&t, &[FUND, FUND]), None);
    t.game.runner.tags = 4;
    let mixed = pick(&t, &[]).unwrap();
    assert_eq!(mixed.outs, [id(TARGET).unwrap()]);
    assert!((mixed.probability - 0.8).abs() < 1e-10);
    t.game.runner.tags = 2;
    t.game.corp.credits = 5;
    assert_eq!(pick(&t, &[]).unwrap().probability, 0.5);
    win(&mut t);
}

#[test]
fn digging_for_two_hits_requires_a_funded_extra_click_source() {
    let mut t = tip(&[FUND, CLICKS, EARTH, EARTH], &[WALL; 3], 9, 1);
    t.game.corp.clicks = 2;
    assert_eq!(pick(&t, &[]), None);
    t.game.corp.credits = 10;
    t.game.corp.clicks = 1;
    assert_eq!(pick(&t, &[]), None);
    t.game.corp.clicks = 2;
    let first = pick(&t, &[]).unwrap();
    assert_eq!(first.probability, 0.25);
    assert_eq!(sets(&first), [vec![CLICKS, EARTH, EARTH]]);
    win(&mut t);
}

#[test]
fn draw_both_the_winning_agenda_and_its_accelerator() {
    let agenda = "clone_retirement";
    let mut t = tip(&[FUND, FUND, agenda, CLICKS], &[WALL; 3], 6, 0);
    t.game.corp.points = t.game.goal - 1;
    let first = pick(&t, &[]).unwrap();
    assert!(first.outs.is_empty());
    assert_eq!(first.probability, 0.5);
    assert_eq!(sets(&first), [vec![CLICKS, agenda]]);
    win(&mut t);
    assert_eq!(t.game.corp.scored[0].id, id(agenda).unwrap());
}
