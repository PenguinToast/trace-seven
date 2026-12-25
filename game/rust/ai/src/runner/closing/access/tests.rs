//! tests/ai/accessObservations.test.ts
use super::*;
fn print(name: &str) -> PrintId {
    trace7_rules::id(name).unwrap()
}
fn ids() -> [PrintId; 3] {
    ["project_atlas", "snare", "hedge_fund"].map(print)
}
fn site(id: &str) -> Server {
    Server {
        id: id.into(),
        ..Default::default()
    }
}
fn names(r: &Row) -> Vec<PrintId> {
    r.cards.iter().map(|p| p.print).collect()
}
#[test]
fn random_without_replacement_preserves_known_rd_depths() {
    let [prize, risk, blank] = ids();
    let rows = Breach {
        rd: &[Some(blank), None, Some(blank)],
        unseen: vec![(prize, 1), (risk, 1)],
        ..Default::default()
    }
    .collect(
        &site("rd"),
        &Player {
            deck: 4,
            ..Default::default()
        },
        4,
    )
    .unwrap();
    assert_eq!(
        rows.iter()
            .map(|r| (r.probability, names(r)))
            .collect::<Vec<_>>(),
        vec![
            (0.5, vec![blank, prize, blank, risk]),
            (0.5, vec![blank, risk, blank, prize])
        ]
    );
}
#[test]
fn an_oversized_breach_can_still_find_the_prize_in_a_singleton_central() {
    use crate::tests::position;
    let [prize, _, blank] = ids();
    let list = List::from([(prize, 1), (blank, 1)]);
    let mut v = position(trace7_rules::Side::Runner, "action");
    v.corp.hand_size = 1;
    v.corp.deck = 1;
    v.servers = vec![site("rd"), site("hq")];
    let memory = Memory::default().observed(&v);
    let s = Seat::new(
        &v,
        &memory,
        Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&list),
            ..Default::default()
        },
    );
    for central in ["rd", "hq"] {
        let chance = |width| {
            s.access_samples(central, width)
                .unwrap()
                .into_iter()
                .filter(|row| names(row) == [prize])
                .map(|row| row.probability)
                .sum::<f64>()
        };
        assert_eq!(chance(1), 0.5);
        assert_eq!(chance(2), chance(1));
    }
}
#[test]
fn known_hq_card_remains_random_and_reveals_no_origin() {
    let [prize, risk, _] = ids();
    let rows = Breach {
        held: vec![(prize, 1)],
        unseen: vec![(prize, 1), (risk, 1)],
        ..Default::default()
    }
    .collect(
        &site("hq"),
        &Player {
            hand_size: 3,
            ..Default::default()
        },
        2,
    )
    .unwrap();
    let both: Vec<_> = rows.iter().filter(|r| names(r) == [prize, prize]).collect();
    assert_eq!(both.iter().map(|r| r.probability).sum::<f64>(), 1. / 3.);
    assert_eq!(both[0].cards, both[1].cards);
    assert_eq!(
        rows.iter()
            .filter(|r| r.cards[0].print == risk)
            .map(|r| r.probability)
            .sum::<f64>(),
        1. / 3.
    );
}
#[test]
fn reserve_the_last_possible_ice_and_condition_on_a_remote_score() {
    let [prize, _, blank] = ids();
    let ice = print("ice_wall");
    let remote = Server {
        id: "r1".into(),
        ice: vec![Seen::default()],
        root: vec![Seen::default()],
        ..Default::default()
    };
    let mut view = crate::tests::position(trace7_rules::Side::Runner, "action");
    view.servers = vec![remote];
    let memory = Memory::default().observed(&view);
    let seat = Seat::new(&view, &memory, Context::default());
    let reserve = Reserve::on(&seat, &view.servers[0]);
    let pile = Pile::Rd { seen: 0 };
    let placement = Some(0.75);
    let hit = |w| pile.central_hit(11, 2, w, placement);
    let rows = Breach {
        reserve,
        placement,
        unseen: vec![
            (prize, 2),
            (ice, 1),
            (print("urtica_cipher"), 1),
            (blank, 8),
        ],
        ..Default::default()
    }
    .collect(
        &site("rd"),
        &Player {
            deck: 10,
            ..Default::default()
        },
        3,
    )
    .unwrap();
    assert!(rows.iter().all(|r| !names(r).contains(&ice)));
    let p = rows
        .iter()
        .filter(|r| names(r).contains(&prize))
        .map(|r| r.probability)
        .sum::<f64>();
    assert!((p - hit(3)).abs() < EPS, "{p} {}", hit(3));
}
#[test]
fn exposure_resolves_the_advanced_agenda_or_damage_ambiguity() {
    let [prize, ..] = ids();
    let trap = print("project_junebug");
    let mut remote = site("r1");
    remote.root.push(Seen::default());
    remote.root[0].counters.advancement = 2;
    let read = |s: &Server| {
        Breach {
            prior: &[(prize, 0.75)],
            unseen: vec![(prize, 1), (trap, 1)],
            ..Default::default()
        }
        .collect(s, &Player::default(), 1)
        .unwrap()
    };
    assert_eq!(
        read(&remote)
            .iter()
            .map(|r| {
                let card = r.cards[0];
                let damage = definition(card.print).unwrap().access_damage(
                    AccessSite::Installed,
                    4,
                    card.advances,
                );
                (r.probability, damage)
            })
            .collect::<Vec<_>>(),
        vec![(0.75, 0), (0.25, 4)]
    );
    remote.root[0].seen_id = Some(trap);
    assert_eq!(
        read(&remote).iter().map(names).collect::<Vec<_>>(),
        vec![vec![trap]]
    );
}
#[test]
fn hidden_archives_are_multiset_replies_after_public_cards() {
    let [prize, _, blank] = ids();
    let shock = print("shock");
    let corp = Player {
        discard: (0..15)
            .map(|i| Seen {
                id: (i >= 3).then_some(blank),
                seen_id: (i == 2).then_some(blank),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let rows = Breach {
        unseen: vec![(prize, 1), (shock, 2)],
        ..Default::default()
    }
    .collect(&site("archives"), &corp, 15)
    .unwrap();
    assert!(
        rows.iter()
            .all(|r| r.probability == 1. && r.cards.len() == 15)
    );
    assert_eq!(
        rows.iter()
            .map(|r| names(r)[13..].to_vec())
            .collect::<Vec<_>>(),
        vec![vec![prize, shock], vec![shock, shock]]
    );
}
#[test]
fn missing_miss_and_oversized_hidden_breach_are_inconclusive() {
    let [prize, _, blank] = ids();
    let mut remote = site("r1");
    remote.root.push(Seen::default());
    let corp = Player {
        deck: 8,
        ..Default::default()
    };
    assert!(
        Breach {
            prior: &[(prize, 0.9)],
            unseen: vec![(prize, 1)],
            ..Default::default()
        }
        .collect(&remote, &corp, 1)
        .is_none()
    );
    assert!(
        Breach {
            unseen: vec![(blank, 8)],
            ..Default::default()
        }
        .collect(&site("rd"), &corp, 6)
        .is_none()
    );
}

#[test]
fn the_hq_read_never_duplicates_a_prize_or_changes_the_chance_of_a_known_miss() {
    let [prize, risk, blank] = ids();
    for odds in [0.5, 2.] {
        let rows = Breach {
            held: vec![(risk, 1)],
            unseen: vec![(prize, 1), (blank, 3)],
            pile_odds: Some(odds),
            ..Default::default()
        }
        .collect(
            &site("hq"),
            &Player {
                hand_size: 3,
                deck: 2,
                ..Default::default()
            },
            3,
        )
        .unwrap();
        let mut first = 0.;
        for row in &rows {
            let ids = names(row);
            assert_eq!(ids.iter().filter(|&&p| p == risk).count(), 1);
            assert!(ids.iter().filter(|&&p| p == prize).count() <= 1);
            if ids[0] == risk {
                first += row.probability;
            }
        }
        assert!((first - 1. / 3.).abs() < EPS);
    }
}
