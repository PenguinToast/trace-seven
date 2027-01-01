//! Native scenarios from tests/ai/neuralView.test.ts.
use super::*;
use trace7_rules::observation::PickPurpose;
use trace7_rules::{
    Action, Deck, Game, Phase, Server,
    Side::{Corp, Runner},
    id,
};

fn fixture(side: Side) -> Game {
    let deck = |identity, p| Deck {
        identity: id(identity).unwrap(),
        format: "standard".into(),
        copies: vec![id(p).unwrap(); 25],
    };
    let mut g = Game::new(
        "neural-view",
        [
            deck("the_syndicate_profit_over_principle", "hedge_fund"),
            deck("the_catalyst_convention_breaker", "sure_gamble"),
        ],
    )
    .unwrap();
    g.phase = Phase::Action;
    g.active = side;
    g.side = side;
    g.turn = 2;
    g.serial = 4;
    g.player_mut(side).credits = 10;
    g.player_mut(side).clicks = 3;
    for (i, name) in ["offworld_office", "urtica_cipher"].iter().enumerate() {
        let mut p = g.corp.deck.pop().unwrap();
        p.id = id(name).unwrap();
        let mut server = Server::new(format!("remote{}", i + 1));
        server.root.push(p);
        g.servers.push(server);
    }
    g
}

fn view(g: &Game) -> Observation {
    g.observe(g.side, &g.actions()).unwrap()
}

#[test]
fn a_known_facedown_breaker_occupies_a_slot_without_covering_a_sentry() {
    let mut g = fixture(Runner);
    let mimic = id("mimic").unwrap();
    let mut ice = g.corp.deck.pop().unwrap();
    ice.id = id("architect").unwrap();
    ice.rezzed = true;
    g.server_mut("hq").unwrap().ice.push(ice);
    let mut copy = g.runner.deck.pop().unwrap();
    copy.id = mimic;
    copy.faceup = false;
    copy.installed = g.serial;
    g.rig.push(copy);
    for side in [Runner, Corp] {
        g.side = side;
        let v = view(&g);
        let encoded = encode(&v, &Context::default()).unwrap();
        let row = encoded.board.iter().find(|r| r[1] == 13).unwrap();
        assert_eq!(row[0], print((side == Runner).then_some(mimic)));
        assert_eq!(row[6], 1);
        assert_eq!(row[19] & 2, 2);
        let model = crate::expert::models::features(&v);
        assert_eq!(model[20], 1. / 9.);
        assert_eq!(model[24], 0.);
        assert_eq!(model[42], 1. / 3.);
    }

    g.side = Runner;
    let mut second = g.runner.deck.pop().unwrap();
    second.id = mimic;
    second.faceup = true;
    second.installed = g.serial;
    g.rig.push(second);
    let mut v = view(&g);
    for suppressed in [false, true] {
        v.rig[1].suppressed = suppressed;
        let encoded = encode(&v, &Context::default()).unwrap();
        let copies: Vec<_> = encoded.board.iter().filter(|r| r[1] == 13).collect();
        assert_eq!(copies.len(), 2);
        assert!(copies.iter().all(|r| r[0] == print(Some(mimic))));
        assert_eq!(copies[1][6], 0);
        assert_eq!(copies[1][19], if suppressed { 3 } else { 1 });
        let model = crate::expert::models::features(&v);
        assert_eq!(model[24], if suppressed { 0. } else { 1. });
        assert_eq!(model[42], if suppressed { 1. / 3. } else { 0. });
    }
    let mut host = g.runner.deck.pop().unwrap();
    host.id = id("dinosaurus").unwrap();
    host.faceup = true;
    g.rig[1].host = Some(host.uid);
    g.rig.push(host);
    let hosted = view(&g);
    let encoded = encode(&hosted, &Context::default()).unwrap();
    let child = encoded.board.iter().find(|r| r[1] == 17).unwrap();
    assert_eq!(
        (child[0], child[26], child[19] & 2),
        (print(Some(mimic)), 1, 0)
    );
    assert_eq!(crate::expert::models::features(&hosted)[24], 1.);
}

#[test]
fn remembered_roots_require_the_same_public_handles_and_hide_swaps_and_deck_order() {
    let mut g = fixture(Runner);
    let v = view(&g);
    let baseline = encode(&v, &Context::default()).unwrap();
    let roots = |b: &Encoded| {
        b.board
            .iter()
            .filter(|r| r[1] == 16)
            .map(|r| r[0])
            .collect::<Vec<_>>()
    };
    assert_eq!(roots(&baseline), [0, 0]);
    let mut ctx = Context::default();
    ctx.roots.insert(
        v.servers[3].root[0].uid.clone(),
        id("offworld_office").unwrap(),
    );
    let seen = encode(&v, &ctx).unwrap();
    assert_eq!(
        roots(&seen),
        [print(Some(id("offworld_office").unwrap())), 0]
    );
    let [mut a, mut b] = [3, 4].map(|i| g.servers[i].root.pop().unwrap());
    g.rotate(&mut a);
    g.rotate(&mut b);
    g.servers[3].root.push(b);
    g.servers[4].root.push(a);
    g.corp.hand.reverse();
    g.corp.deck.reverse();
    g.runner.deck.reverse();
    assert_eq!(encode(&view(&g), &ctx).unwrap(), baseline);
    assert!(g.observe(Corp, &g.actions()).is_err());
    assert!(encode(&g.observe(Runner, &[]).unwrap(), &ctx).is_err());
}

#[test]
fn installs_point_to_their_copy_and_destination_after_handle_and_menu_rotation() {
    let mut g = fixture(Corp);
    let ice = id("whitespace").unwrap();
    g.corp.hand[0].id = ice;
    let mut v = view(&g);
    let mut ctx = Context::default();
    ctx.lists[1].insert(id("cleaver").unwrap(), 2);
    ctx.lists[1].insert(id("diesel").unwrap(), 3);
    let mut original = encode(&v, &ctx).unwrap();
    let choices: Vec<_> = original
        .actions
        .iter()
        .filter(|a| a[0] == print(Some(ice)))
        .collect();
    assert_eq!(choices.len(), v.servers.len() + 1);
    let source = choices[0][2];
    assert_eq!(original.board[source as usize - 1][1], 5);
    assert!(choices.iter().all(|a| a[2] == source));
    assert_eq!(
        choices
            .iter()
            .map(|a| a[3])
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        choices.len()
    );
    let prior = std::mem::replace(&mut v.hand[0].uid, "reissued".to_owned());
    for a in &mut v.offers {
        if a.card.as_ref() == Some(&prior) {
            a.card = Some("reissued".into());
        }
    }
    v.offers.reverse();
    original.actions.reverse();
    ctx.lists[1] = ctx.lists[1].iter().rev().map(|(&k, &v)| (k, v)).collect();
    assert_eq!(encode(&v, &ctx).unwrap(), original);
    assert_ne!(
        encode(&v, &Context::default()).unwrap().board,
        original.board
    );
}

fn choose(g: &mut Game, accept: impl Fn(&Action) -> bool) {
    let legal = g.actions();
    let a = legal.iter().find(|a| accept(a)).unwrap_or_else(|| {
        panic!(
            "no matching action at {:?}: {:?}",
            g.phase,
            legal.get(..legal.len().min(5))
        )
    });
    g.apply(a.clone()).unwrap();
}

#[test]
fn name_actions_use_the_full_catalog_even_for_unregistered_prints() {
    let mut g = fixture(Corp);
    g.runner.points = 3;
    g.last_runner.successful.ensure_total(1);
    g.corp.hand[0].id = id("complete_image").unwrap();
    let source = g.corp.hand[0].uid;
    choose(&mut g, |a| matches!(a,Action::Play{uid,..} if *uid==source));
    for _ in 0..15 {
        let legal = g.actions();
        if legal.iter().any(|a| matches!(a, Action::Name(_))) {
            let v = g.observe(Corp, &legal).unwrap();
            let mut ctx = Context::default();
            ctx.lists[1].insert(id("sure_gamble").unwrap(), 3);
            let encoded = encode(&v, &ctx).unwrap();
            let catalog: Vec<_> = trace7_catalog::prints().collect();
            let mut outside = false;
            for (a, row) in legal.iter().zip(&encoded.actions) {
                if let Action::Name(print) = a {
                    assert_eq!(catalog[row[0] as usize - 1], *print);
                    outside |= !ctx.lists[1].contains_key(print);
                }
            }
            assert!(outside);
            return;
        }
        choose(&mut g, |a| matches!(a, Action::Continue));
    }
    panic!("no naming prompt")
}

#[test]
fn a_mark_retains_the_selected_copy_and_server_after_the_decision() {
    let mark = |i: usize| {
        let mut g = fixture(Runner);
        g.runner.hand[0].id = id("boomerang").unwrap();
        g.runner.points = 5;
        let source = g.runner.hand[0].uid;
        let targets = [3, 4].map(|i| {
            let mut ice = g.corp.deck.pop().unwrap();
            ice.id = id("tocsin").unwrap();
            ice.rezzed = true;
            let target = g.handle(&ice);
            g.servers[i].ice.push(ice);
            target
        });
        choose(
            &mut g,
            |a| matches!(a,Action::Install{uid,..} if *uid==source),
        );
        for _ in 0..12 {
            let v = view(&g);
            if let Some(pick) = v.offers.iter().position(|a| {
                a.pick_purpose == Some(PickPurpose::MarkIce) && a.card.as_ref() == Some(&targets[i])
            }) {
                let previous = encode(&v, &Context::default()).unwrap().actions[pick];
                g.apply(g.actions()[pick].clone()).unwrap();
                for _ in 0..8 {
                    let v = view(&g);
                    if let Some(run) = v.offers.iter().position(|a| {
                        a.kind == "run" && a.server.as_deref() == Some(&g.servers[i + 3].id)
                    }) {
                        let encoded = encode(
                            &v,
                            &Context {
                                previous: Some(previous),
                                ..Default::default()
                            },
                        )
                        .unwrap();
                        let fact = |zone| *encoded.board.iter().find(|r| r[1] == zone).unwrap();
                        let choice = fact(23);
                        let target = encoded.board[choice[20] as usize - 1];
                        assert_eq!(target[1], 15);
                        assert_eq!(target[21], choice[21]);
                        assert_eq!(choice[21], encoded.actions[run][3]);
                        assert_eq!(choice[2], fact(22)[4]);
                        return (choice, previous);
                    }
                    choose(&mut g, |a| matches!(a, Action::Continue));
                }
            }
            choose(&mut g, |a| matches!(a, Action::Continue));
        }
        panic!("no mark target")
    };
    let left = mark(0);
    let right = mark(1);
    assert_ne!(left.0, right.0);
    assert_ne!(left.1, right.1);
}
