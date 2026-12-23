use super::*;
use crate::worlds::{
    tests::{observe, opening},
    worlds,
};
use trace7_ai::Memory;
use trace7_rules::{
    Action, Kind, Phase,
    Side::{Corp, Runner},
};

#[test]
fn conditioning_both_seats_excludes_remembered_cards_and_validates_top_order() {
    for side in [Corp, Runner] {
        let (mut g, lists) = opening(side);
        let mut v = observe(&g);
        let mut e = Evidence::observe(&v, &Memory::default(), &lists[0]);
        let known = g.player(side.other()).hand[0].id;
        e.held = vec![known];
        e.rd = vec![Some(g.corp.deck[0].id)];
        e.stack = vec![g.runner.deck[0].id];
        let mut ages = Ages::default();
        let recent = Recent::new(side);
        let description = |v: &Observation, ages: &mut Ages| {
            describe(v, lists.each_ref(), &e, ages, &recent).unwrap()
        };
        let d = description(&v, &mut ages);
        assert_eq!(d.state[0], side as i32);
        assert!(d.board.iter().all(|row| row.len() == 32));
        assert!(
            d.board
                .iter()
                .any(|row| row[1] == 28 && row[0] == number(e.stack[0]))
        );
        assert!(d.slots.iter().all(|row| row.len() == 16 && row[0] < 4));
        for (list, zone) in lists.iter().zip(1..=2) {
            let counts: BTreeMap<_, _> = d
                .board
                .iter()
                .filter(|b| b[1] == zone)
                .map(|b| (b[0], b[4]))
                .collect();
            assert_eq!(
                counts,
                list.iter()
                    .map(|(&p, &n)| (number(p), i32::from(n)))
                    .collect()
            );
        }
        let hand = d.slots.iter().filter(|b| b[0] == HAND).collect::<Vec<_>>();
        assert_eq!(hand.len(), g.player(side.other()).hand.len() - 1);
        assert!(hand.iter().all(|slot| *slot == hand[0]));
        let y = d.truth(&g).unwrap();
        let slice = |ids: &[i32]| {
            ids.iter()
                .zip(&d.slots)
                .filter_map(|(&p, s)| (s[0] == HAND).then_some(p))
                .collect::<Vec<_>>()
        };
        let mut expected = g.player(side.other()).hand[1..]
            .iter()
            .map(|p| number(p.id))
            .collect::<Vec<_>>();
        expected.sort_unstable();
        assert_eq!(slice(&y), expected);
        let samples = worlds(&v, lists.each_ref(), &e, 4, 0).unwrap();
        assert!(!samples.is_empty());
        for w in samples {
            let mut ids = w.deal.hands[side.other() as usize]
                .iter()
                .copied()
                .map(number)
                .collect::<Vec<_>>();
            ids.remove(ids.iter().position(|p| *p == number(known)).unwrap());
            ids.sort_unstable();
            assert_eq!(slice(&d.hypothesis(&w).unwrap()), ids);
        }
        g.player_mut(side.other()).hand.reverse();
        assert_eq!(d.truth(&g).unwrap(), y);
        v.corp.visible_hand.clear();
        let other = if side == Corp {
            &mut v.runner
        } else {
            &mut v.corp
        };
        other.visible_hand.push(trace7_rules::observation::Card {
            id: Some(known),
            uid: "revealed".into(),
            ..Default::default()
        });
        assert_eq!(description(&v, &mut ages).truth(&g).unwrap(), y);
        let different = g
            .corp
            .deck
            .iter()
            .position(|p| p.id != g.corp.deck[0].id)
            .unwrap();
        g.corp.deck.swap(0, different);
        assert_eq!(d.truth(&g), None);
    }
}

fn install(g: &mut Game, kind: Kind, site: &str, recent: &mut Recent) -> PrintId {
    let i = g
        .corp
        .deck
        .iter()
        .position(|p| p.id.card().kind == kind)
        .unwrap();
    let card = g.corp.deck.remove(i);
    let uid = card.uid;
    let id = card.id;
    g.corp.hand.push(card);
    g.phase = Phase::Action;
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid:p,server:Some(s),..} if *p==uid&&s==site))
        .unwrap_or_else(|| panic!("Missing {site} install: {:?}", g.actions()));
    g.begin_recording();
    g.apply(action).unwrap();
    recent.record(g.activity());
    g.phase = Phase::Action;
    g.side = Runner;
    g.active = Runner;
    id
}

#[test]
fn hidden_installations_and_deck_tops_have_the_same_addresses_across_targets_and_samples() {
    let (mut g, lists) = opening(Runner);
    let mut recent = Recent::new(Runner);
    let agenda = install(&mut g, Kind::Agenda, "new", &mut recent);
    let site = g.servers.last().unwrap().id.clone();
    let ice = install(&mut g, Kind::Ice, &site, &mut recent);
    let v = observe(&g);
    let mut ages = Ages::default();
    let e = Evidence::observe(&v, &Memory::default(), &lists[0]);
    let d = describe(&v, lists.each_ref(), &e, &mut ages, &recent).unwrap();
    let site = g.servers.iter().position(|s| s.id == site).unwrap();
    let at = |zone| {
        d.slots
            .iter()
            .position(|s| s[0] == zone && s[3] == site as i32 + 1)
            .unwrap()
    };
    let (i, a) = (at(ICE), at(ROOT));
    for slot in [i, a] {
        let s = d.slots[slot];
        assert_eq!(d.board[index(s[1]).unwrap()][0], 0);
        assert_eq!(d.board[index(s[2]).unwrap()][1], 14);
        assert_eq!(s[8], 1);
    }
    assert!(d.board.iter().any(|b| b[1] == 29 && b[4] == 2 && b[0] == 0));
    let real = d.truth(&g).unwrap();
    assert_eq!((real[i], real[a]), (number(ice), number(agenda)));
    assert_eq!(
        real[real.len() - 2..],
        [number(g.corp.deck[0].id), number(g.runner.deck[0].id)]
    );
    let samples = worlds(&v, lists.each_ref(), &e, 4, 0).unwrap();
    assert!(!samples.is_empty());
    let mut projections = vec![];
    for world in samples {
        let sampled = d.hypothesis(&world).unwrap();
        let s = &world.deal.servers[site];
        assert_eq!(
            (sampled[i], sampled[a]),
            (number(s.ice[0]), number(s.root[0]))
        );
        assert_eq!(
            sampled[sampled.len() - 2..],
            [
                number(world.deal.decks[0][0]),
                number(world.deal.decks[1][0])
            ]
        );
        projections.push(sampled);
    }
    g.corp.deck.reverse();
    g.runner.deck.reverse();
    g.corp.hand.reverse();
    let changed = observe(&g);
    assert_eq!(
        describe(&changed, lists.each_ref(), &e, &mut ages, &recent).unwrap(),
        d
    );
    assert_eq!(
        worlds(&changed, lists.each_ref(), &e, 4, 0)
            .unwrap()
            .iter()
            .map(|w| d.hypothesis(w).unwrap())
            .collect::<Vec<_>>(),
        projections
    );
    assert_ne!(d.truth(&g).unwrap(), real);
    g.servers[site].ice[0].runner_seen = true;
    let seen = observe(&g);
    let mut known = e;
    known
        .roots
        .insert(seen.servers[site].root[0].uid.clone(), agenda);
    assert!(
        !describe(&seen, lists.each_ref(), &known, &mut ages, &recent)
            .unwrap()
            .slots
            .iter()
            .any(|s| s[3] == site as i32 + 1)
    );
}

#[test]
fn installation_age_survives_repeated_decisions_and_resets_on_move_or_removal() {
    let (mut g, lists) = opening(Runner);
    let mut recent = Recent::new(Runner);
    install(&mut g, Kind::Ice, "hq", &mut recent);
    let mut v = observe(&g);
    let e = Evidence::observe(&v, &Memory::default(), &lists[0]);
    let mut ages = Ages::default();
    let age = |v: &Observation, ages: &mut Ages, site: i32| {
        describe(v, lists.each_ref(), &e, ages, &recent)
            .unwrap()
            .slots
            .iter()
            .find(|s| s[0] == ICE && s[3] == site && s[4] == 1)
            .unwrap()[5]
    };
    let card = v.servers[0].ice.pop().unwrap();
    v.servers[0].ice.insert(0, card);
    ages.update(&v);
    v.turn += 2;
    assert_eq!(age(&v, &mut ages, 1), 2);
    assert_eq!(age(&v, &mut ages, 1), 2);
    let card = v.servers[0].ice.remove(0);
    v.servers[1].ice.insert(0, card);
    assert_eq!(age(&v, &mut ages, 2), 0);
    let card = v.servers[1].ice.remove(0);
    ages.update(&v);
    v.turn += 1;
    v.servers[1].ice.insert(0, card);
    assert_eq!(age(&v, &mut ages, 2), 0);
}
