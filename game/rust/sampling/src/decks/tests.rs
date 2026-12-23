//! The validation target is the public card field, not the templates that
//! happened to be selected. In particular a renamed Swiss list still leaks.
use super::*;
use Pool::*;
use std::collections::{BTreeSet, HashMap};

fn signatures(pair: Pair) -> [Signature; 2] {
    pair.map(List::signature)
}

fn digest(pairs: &[Pair]) -> String {
    let mut hash = Sha256::new();
    for d in pairs.iter().flatten() {
        d.hash_registration(&mut hash);
    }
    format!("{:x}", hash.finalize())
}

fn held_out() -> HashSet<Signature> {
    LIBRARY
        .swiss
        .iter()
        .map(|t| List::from_template(t, "open").signature())
        .collect()
}

#[test]
fn each_training_round_covers_the_exact_legal_field_without_swiss_registrations() {
    let held = held_out();
    for pool in [Standard, Open, All, Varied] {
        let full = matches!(pool, All | Varied);
        let format = if pool == Standard { "standard" } else { "open" };
        let expected: BTreeSet<_> = prints()
            .filter(|p| {
                p.card().formats.iter().any(|s| s == format)
                    || (full && p.card().formats.is_empty() && p.card().set == "system_gateway")
            })
            .collect();
        for round in 0..if pool == Varied { VARIED_PASSES } else { 2 } {
            let mut seen = BTreeSet::new();
            let schedule = matchups(pool, round);
            for [corp, runner] in &schedule {
                assert_eq!([corp.side(), runner.side()], [Side::Corp, Side::Runner]);
                assert_eq!(corp.format, runner.format);
                if fixed_list(&corp.format) {
                    assert!(full)
                } else {
                    assert_eq!(corp.format, format);
                }
                for d in [corp, runner] {
                    assert!(d.legal(), "{}", d.name);
                    assert!(!held.contains(&d.signature()), "{}", d.name);
                    seen.insert(d.identity);
                    seen.extend(d.entries().map(|(p, _)| p));
                }
            }
            assert_eq!(
                seen.symmetric_difference(&expected).collect::<Vec<_>>(),
                Vec::<&PrintId>::new(),
                "{pool:?} {round}"
            );
            eprintln!("{pool:?} {round} {} {}", schedule.len(), digest(&schedule));
        }
    }
}

#[test]
fn every_open_print_has_three_distinct_contexts_and_the_next_pass_rotates() {
    let mut seen = HashSet::new();
    let mut count = HashMap::new();
    let first = matchups(Varied, 0);
    for round in 0..VARIED_PASSES {
        let schedule = matchups(Varied, round);
        assert_eq!(schedule.len(), first.len());
        for d in schedule.into_iter().flatten() {
            if fixed_list(&d.format) || !seen.insert(d.signature()) {
                continue;
            }
            for p in std::iter::once(d.identity).chain(d.entries().map(|(p, _)| p)) {
                *count.entry(p).or_insert(0) += 1;
            }
        }
    }
    for p in prints().filter(|p| p.card().formats.iter().any(|s| s == "open")) {
        assert!(
            count.get(&p).copied().unwrap_or_default() >= 3,
            "{}",
            p.name()
        );
    }
    let original: HashSet<_> = first.into_iter().map(signatures).collect();
    for pair in matchups(Varied, VARIED_PASSES) {
        if !fixed_list(&pair[0].format) {
            assert!(!original.contains(&signatures(pair)));
        }
    }
}

#[test]
fn teaching_lists_only_play_their_fixed_partner() {
    let expected = ["starter", "boosted"]
        .map(|f| ["corp", "runner"].map(|s| List::from_template(preset(&format!("{f}-{s}")), f)));
    for pool in [Starter, All] {
        let pairs: Vec<_> = matchups(pool, 0)
            .into_iter()
            .filter(|pair| pool == Starter || fixed_list(&pair[0].format))
            .map(|pair| pair.map(Clone::clone))
            .collect();
        assert_eq!(pairs, expected);
    }
}

#[test]
fn swiss_visits_every_held_out_pair_once_before_repeating() {
    let held = held_out();
    let swiss = &LIBRARY.swiss;
    let corp = swiss
        .iter()
        .filter(|d| id(&d.identity).unwrap().card().side == Side::Corp)
        .count();
    let runner = swiss.len() - corp;
    let rounds = corp.min(runner);
    let format = if swiss
        .iter()
        .all(|t| List::from_template(t, "standard").legal())
    {
        "standard"
    } else {
        "open"
    };
    for d in matchups(Swiss, 0).into_iter().flatten() {
        assert_eq!(d.format, format);
        assert!(d.legal(), "{}", d.name);
    }
    let mut pairs = HashSet::new();
    for round in 0..rounds {
        let schedule = matchups(Swiss, round);
        assert_eq!(schedule.len(), corp.max(runner));
        assert_eq!(
            schedule
                .iter()
                .flatten()
                .map(|d| d.signature())
                .collect::<HashSet<_>>(),
            held
        );
        pairs.extend(schedule.into_iter().map(signatures));
    }
    assert_eq!(pairs.len(), corp * runner);
    assert_eq!(matchups(Swiss, rounds), matchups(Swiss, 0));
}

fn family(d: &List) -> BTreeSet<PrintId> {
    d.entries()
        .map(|(p, _)| p)
        .filter(|p| match d.side() {
            Side::Corp => p.card().kind == Kind::Agenda,
            Side::Runner => p.card().has_subtype("icebreaker"),
        })
        .collect()
}

#[test]
fn held_out_packages_are_unseen_and_separate_between_fields() {
    let previous = [All, Standard, Varied, Swiss].into_iter().flat_map(|pool| {
        (0..if pool == Varied { VARIED_PASSES } else { 1 })
            .flat_map(move |i| matchups(pool, i))
            .flatten()
            .map(move |d| (if fixed_list(&d.format) { Starter } else { pool }, d))
    });
    let mut known = HashSet::new();
    let mut signatures = HashSet::new();
    let index = |d: &'static List| {
        let mut copies = vec![0u8; trace7_catalog::count()];
        for (p, n) in d.entries() {
            copies[p.index()] = n;
        }
        (d, d.deck().copies.len(), copies)
    };
    let mut history = Vec::new();
    // A preset shared across varied passes is one observation, as are the
    // two appearances of each lesson. Lists issued in separate training
    // fields remain distinct even when their contents happen to agree.
    for (source, d) in previous {
        if signatures.insert((source, d.signature())) {
            known.insert(family(d));
            history.push(index(d));
        }
    }
    let mut comparisons = 0;
    let mut roles = HashMap::new();
    let mut packages = HashMap::new();
    for (pool, expected) in [
        (
            Dev,
            "718fff9c295c949d26a22b37a40d6c1d3e4d17213c143b9930c51c6027dbb2e9",
        ),
        (
            Confirm,
            "6b1eabd3b2dad8d21c11038a46deb15f323309dd0daed80debe1001f806c56f4",
        ),
    ] {
        let pairs = matchups(pool, 0);
        let decks = pairs.iter().flatten();
        assert_eq!(
            decks
                .clone()
                .map(|d| d.signature())
                .collect::<HashSet<_>>()
                .len(),
            48
        );
        assert_eq!(
            decks
                .clone()
                .map(|d| &d.identity.card().faction)
                .collect::<HashSet<_>>()
                .len(),
            7
        );
        for d in decks {
            assert_eq!(d.format, "standard");
            assert!(d.legal(), "{}", d.name);
            assert_eq!(*roles.entry(d.identity).or_insert(pool), pool);
            let group = family(d);
            assert!(!group.is_empty() && !known.contains(&group), "{}", d.name);
            let label = d.name.rsplit_once('-').unwrap().0;
            assert_eq!(*packages.entry(group).or_insert(label), label);
            let size = d.deck().copies.len();
            for (other, n, copies) in &history {
                if d.side() != other.side()
                    || other
                        .name
                        .rsplit_once('-')
                        .is_some_and(|(name, _)| name == label)
                {
                    continue;
                }
                comparisons += 1;
                let common: usize = d
                    .entries()
                    .map(|(p, m)| usize::from(m.min(copies[p.index()])))
                    .sum();
                assert!(
                    4 * common <= 3 * size.min(*n),
                    "{} vs {}",
                    d.name,
                    other.name
                );
            }
            history.push(index(d));
        }
        // These two schedules are fixed evaluation corpora. Changing their
        // order would invalidate comparison with prior policy runs.
        assert_eq!(digest(&pairs), expected);
    }
    assert_eq!(comparisons, 100_704);
    assert_eq!(packages.len(), 48);
    assert_eq!(packages.values().collect::<HashSet<_>>().len(), 48);
}

#[test]
fn every_family_pair_in_144_deals_and_every_full_pair_in_576() {
    for pool in [Dev, Confirm] {
        let schedule: Vec<_> = (0..24).flat_map(|i| matchups(pool, i)).collect();
        assert_eq!(schedule.len(), 576);
        assert_eq!(
            schedule
                .iter()
                .take(144)
                .map(|pair| pair.map(family))
                .collect::<HashSet<_>>()
                .len(),
            144
        );
        assert_eq!(
            schedule
                .into_iter()
                .map(signatures)
                .collect::<HashSet<_>>()
                .len(),
            576
        );
        assert_eq!(matchups(pool, 24), matchups(pool, 0));
    }
}
