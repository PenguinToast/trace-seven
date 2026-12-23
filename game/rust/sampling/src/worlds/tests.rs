use super::*;
mod pool;
use crate::decks::{Pool, matchups};
use serde_json::{Value, json};
use trace7_rules::{
    Action, Deck, Phase,
    Side::{Corp, Runner},
    id,
    puzzle::Position,
};

pub(crate) fn pile(decks: &[Deck; 2]) -> [List; 2] {
    decks.each_ref().map(|d| {
        let mut counts = List::new();
        for &p in &d.copies {
            *counts.entry(p).or_default() += 1;
        }
        counts
    })
}

pub(crate) fn observe(g: &Game) -> Observation {
    g.observe(g.side, &g.actions()).unwrap()
}

pub(crate) fn opening(side: Side) -> (Game, [List; 2]) {
    let decks = matchups(Pool::Starter, 0)[0].map(|l| l.deck());
    let lists = pile(&decks);
    let mut g = Game::new("open-list-search", decks).unwrap();
    let mut memory = [Memory::default(), Memory::default()];
    for _ in 0..60 {
        if g.can_combine() {
            g.combine().unwrap();
        }
        if g.side == side && g.phase == Phase::Action {
            return (g, lists);
        }
        let view = observe(&g);
        let m = &mut memory[g.side as usize];
        let next = trace7_ai::decide(
            &view,
            m,
            trace7_ai::Context {
                level: 2,
                ..Default::default()
            },
        )
        .unwrap();
        *m = next.memory;
        g.apply(g.actions()[next.index].clone()).unwrap();
    }
    panic!("Missing opening action window");
}

fn position(side: Side, hand: Value, servers: Value, rig: Value) -> (Game, [List; 2]) {
    let p:Position=serde_json::from_value(json!({
        "id":"world","side":side,"clicks":3,"target":{"kind":"points"},"servers":servers,"rig":rig,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":9,"hand":hand,"deck":["hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":6,"hand":["sure_gamble"],"deck":["overclock"]}
    })).unwrap();
    let lists = pile(&p.decks().unwrap());
    let mut game = p.open().unwrap();
    game.objective = None;
    (game, lists)
}

fn play(g: &mut Game, kind: &str, id: Option<&str>, server: Option<&str>) {
    for _ in 0..32 {
        if g.can_combine() {
            g.combine().unwrap();
        }
        let v = observe(g);
        if let Some(i) = v.offers.iter().position(|a| {
            a.kind == kind
                && id.is_none_or(|id| a.id.is_some_and(|p| p.name() == id))
                && server.is_none_or(|s| a.server.as_deref() == Some(s))
        }) {
            g.apply(g.actions()[i].clone()).unwrap();
            return;
        }
        pass(g);
    }
    panic!("Missing {kind} {id:?}");
}

fn pass(g: &mut Game) {
    let menu = g.actions();
    let action = menu
        .iter()
        .find(|a| **a == Action::Continue)
        .or_else(|| (menu.len() == 1).then(|| &menu[0]))
        .unwrap_or_else(|| panic!("{:?} {:?} {menu:?}", g.phase, g.side));
    g.apply(action.clone()).unwrap();
}

fn sample(g: &mut Game, lists: &[List; 2]) -> (Observation, Vec<World>, Branch) {
    for _ in 0..32 {
        if g.can_combine() {
            g.combine().unwrap();
        }
        if g.phase == Phase::Action && !g.is_finished() {
            let v = observe(g);
            let e = Evidence::observe(&v, &Memory::default(), &lists[0]);
            let draws = worlds(&v, lists.each_ref(), &e, 4, 0).unwrap();
            assert_eq!(draws.len(), 4);
            let b = draws[0]
                .branch(&v)
                .unwrap_or_else(|| panic!("incompatible window {:?} {:?}", v.phase, g.actions()));
            return (v, draws, b);
        }
        pass(g);
    }
    panic!("No sampleable window");
}

// neuralWorlds:48
#[test]
fn restricted_double_install_stays_locked_then_both_advanced_assets_can_be_hidden() {
    let (mut g, lists) = position(
        Corp,
        json!(["mitosis", "nico_campaign", "spin_doctor"]),
        json!([]),
        json!([]),
    );
    play(&mut g, "play", Some("mitosis"), None);
    for id in ["nico_campaign", "spin_doctor"] {
        play(&mut g, "select", Some(id), None);
    }
    let (_, _, b) = sample(&mut g, &lists);
    let targets: Vec<_> = b
        .view
        .servers
        .iter()
        .flat_map(|s| &s.root)
        .map(|f| Some(&f.uid))
        .collect();
    assert_eq!(targets.len(), 2);
    assert_eq!(
        b.view
            .restrictions
            .iter()
            .map(|r| r.target.as_ref())
            .collect::<Vec<_>>(),
        targets
    );
    assert!(!b.view.offers.iter().any(|a| a.kind == "rez"));
    play(&mut g, "credit", None, None);
    play(&mut g, "end-turn", None, None);
    let (v, draws, _) = sample(&mut g, &lists);
    assert_eq!(v.side, Runner);
    assert!(
        v.servers
            .iter()
            .flat_map(|s| &s.root)
            .all(|f| f.id.is_none() && f.counters.advancement == 2)
    );
    for w in draws {
        let mut ids = w
            .deal
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .map(|i| i.name())
            .collect::<Vec<_>>();
        ids.sort();
        assert_eq!(ids, ["nico_campaign", "spin_doctor"]);
    }
}

#[test]
fn hosted_blanking_preserves_printed_subroutines_and_strength_in_either_seat() {
    for side in [Corp, Runner] {
        let (mut g, lists) = position(
            side,
            json!([]),
            json!([{"id":"remote1","ice":[{"id":"palisade","hosted":["hush"]}],"root":["offworld_office"]}]),
            json!([]),
        );
        let (v, _, b) = sample(&mut g, &lists);
        let ice = &v.servers.last().unwrap().ice[0];
        let synthetic = &b.view.servers.last().unwrap().ice[0];
        assert_eq!(ice.strength, Some(2));
        assert_eq!(synthetic.strength, ice.strength);
        assert!(synthetic.suppressed);
        assert_eq!(synthetic.hosted.len(), 1);
        assert_eq!(synthetic.hosted[0].id, Some(id("hush").unwrap()));
        assert_eq!(ice.subs.len(), 1);
        assert_eq!(synthetic.subs, ice.subs);
    }
}

#[test]
fn delayed_suppression_restores_without_paying_again_and_expires_before_income() {
    let (mut g, lists) = position(
        Runner,
        json!([]),
        json!([{"id":"hq","ice":[{"id":"klevetnik","rezzed":false}]}]),
        json!([{"id":"daily_casts","counters":{"credit":8}}]),
    );
    play(&mut g, "run", None, Some("hq"));
    play(&mut g, "rez", Some("klevetnik"), None);
    play(&mut g, "select", Some("daily_casts"), None);
    pass(&mut g);
    let (mut v, draws, b) = sample(&mut g, &lists);
    assert_eq!(b.view.runner.credits, 8);
    assert!(b.view.rig[0].suppressed);
    let r = &b.view.restrictions[0];
    assert_eq!(r.rule, simulation::Rule::BlankThroughCorp { next: true });
    assert_eq!(r.target.as_ref(), Some(&b.view.rig[0].uid));
    assert_eq!(r.print.name(), "klevetnik");
    v.restrictions.clear();
    assert!(draws[0].branch(&v).is_none());
    for _ in 0..2 {
        play(&mut g, "credit", None, None);
    }
    play(&mut g, "end-turn", None, None);
    let (_, _, mut b) = sample(&mut g, &lists);
    assert!(b.view.rig[0].suppressed);
    assert_eq!(
        b.view.restrictions[0].rule,
        simulation::Rule::BlankThroughCorp { next: false }
    );
    for _ in 0..3 {
        play(&mut b.game, "credit", None, None);
    }
    play(&mut b.game, "end-turn", None, None);
    let (v, _, _) = sample(&mut b.game, &lists);
    assert!(!v.rig[0].suppressed);
    assert_eq!(v.runner.credits, b.view.runner.credits + 2);
    assert_eq!(v.rig[0].counters.credit, 6);
}

#[test]
fn hold_route_budget_until_attack_or_final_click() {
    let (g, _) = opening(Runner);
    let mut v = observe(&g);
    let credit = v.offers.iter().find(|a| a.kind == "credit").unwrap();
    let run = v.offers.iter().find(|a| a.kind == "run").unwrap();
    assert!(wait_for_run(&v, credit));
    assert!(!wait_for_run(&v, run));
    assert!(!wait_for_run(
        &v,
        &Offer {
            kind: "ability",
            run_targets: vec!["rd".into()],
            ..Offer::default()
        }
    ));
    v.runner.clicks = 1;
    assert!(!wait_for_run(&v, credit));
    let (g, _) = opening(Corp);
    let v = observe(&g);
    assert!(!wait_for_run(
        &v,
        v.offers.iter().find(|a| a.kind == "credit").unwrap()
    ));
}

#[test]
fn proposals_reserve_shared_hand_and_partial_rd_and_stack_memory_without_private_order() {
    for side in [Corp, Runner] {
        let (mut g, lists) = opening(side);
        let mut v = observe(&g);
        let held = g.player(side.other()).hand[0].id;
        let mut memory = Memory::default().observed(&v);
        let rd = vec![Some(g.corp.deck[0].id), None, Some(g.corp.deck[2].id)];
        for index in [0, 2] {
            v.hq_changes.count += 1;
            v.hq_changes.recent.push((
                v.corp_draws,
                trace7_rules::observation::HqChange::RdLook {
                    index,
                    id: rd[index as usize].unwrap(),
                    size: g.corp.deck.len(),
                    shuffles: v.corp_shuffles,
                },
            ));
        }
        memory = memory.observed(&v);
        let mut e = Evidence::observe(&v, &memory, &lists[0]);
        assert_eq!(e.rd, rd);
        e.held = vec![held];
        let draw = |v: &Observation, e: &Evidence, n, offset| {
            worlds(v, lists.each_ref(), e, n, offset).unwrap()
        };
        let samples = draw(&v, &e, 5, 0);
        assert_eq!(samples.len(), 5);
        let mut stack = e.clone();
        stack.stack = g.runner.deck[..2].iter().map(|p| p.id).collect();
        let reserved = draw(&v, &stack, 5, 0);
        assert_eq!(reserved.len(), 5);
        for w in reserved {
            assert_eq!(&w.deal.decks[1][..2], stack.stack);
            assert_eq!(w.registration(Runner), &lists[1]);
        }
        let mut stale = stack.clone();
        stale.stack_stamp.1 += 1;
        assert!(draw(&v, &stale, 1, 0).is_empty());
        stale.stack_stamp.1 = stack.stack_stamp.1;
        stale.stack_stamp.2 -= 1;
        assert!(draw(&v, &stale, 1, 0).is_empty());
        stack.stack_stamp.0 = side.other();
        assert!(draw(&v, &stack, 5, 0).is_empty());
        assert_eq!(&samples[2..], draw(&v, &e, 3, 2));
        for w in &samples {
            assert_eq!(*w.registered, lists);
            for s in [Corp, Runner] {
                assert!(
                    w.registration(s)
                        .keys()
                        .eq(samples[0].registration(s).keys())
                );
            }
            assert!(w.deal.hands[side.other() as usize].contains(&held));
            for i in [0, 2] {
                assert_eq!(Some(w.deal.decks[0][i]), e.rd[i]);
            }
            let b = w.branch(&v).unwrap();
            assert!(v.offers.iter().all(|a| b.resolve(a).is_some()));
            assert_eq!(Some(b.game.corp.deck[2].id), e.rd[2]);
            assert_eq!(b.evidence.rd, e.rd);
            let next = memory
                .in_branch(&v, &b.view, &b.addresses)
                .unwrap()
                .observed(&b.view);
            assert_eq!(next.known_rd(), rd);
            assert_eq!(memory.known_rd(), rd);
            assert_eq!(w.registration(side.other()), &lists[side.other() as usize]);
        }
        g.corp.deck[3..].reverse();
        g.runner.deck.reverse();
        g.player_mut(side.other()).hand.reverse();
        v = observe(&g);
        assert_eq!(draw(&v, &e, 5, 0), samples);
        e.rd = vec![Some(id("sure_gamble").unwrap())];
        assert!(draw(&v, &e, 1, 0).is_empty());
    }
}

#[test]
fn exposed_defender_is_pinned_and_invalid_or_nonacting_windows_are_refused() {
    let (mut g, lists) = opening(Runner);
    let i = g
        .corp
        .deck
        .iter()
        .position(|p| p.id.card().kind == Kind::Ice)
        .unwrap();
    let mut ice = g.corp.deck.remove(i);
    ice.runner_seen = true;
    let id = ice.id;
    g.servers[0].ice.push(ice);
    let mut v = observe(&g);
    let f = v.servers[0].ice.last().unwrap();
    assert_eq!(f.seen_id, Some(id));
    assert_eq!(f.id, None);
    let evidence = Evidence::observe(&v, &Memory::default(), &lists[0]);
    let samples = worlds(&v, lists.each_ref(), &evidence, 6, 0).unwrap();
    assert!(!samples.is_empty());
    assert!(
        samples
            .iter()
            .all(|w| w.deal.servers[0].ice.last() == Some(&id))
    );
    v.offers.clear();
    assert!(samples[0].branch(&v).is_none());
    assert!(
        worlds(&v, lists.each_ref(), &evidence, 1, 0)
            .unwrap()
            .is_empty()
    );
    assert!(g.observe(Corp, &g.actions()).is_err());
}

#[test]
fn a_facedown_install_consumes_a_real_copy_but_only_its_owner_sees_the_print() {
    use trace7_rules::observation::Orientation::Facedown;
    for seat in [Corp, Runner] {
        let (mut g, lists) = position(
            seat,
            json!(["hedge_fund"]),
            json!([]),
            json!([{"id":"faust","faceup":false}]),
        );
        let (v, worlds, branch) = sample(&mut g, &lists);
        let visible = (seat == Runner).then(|| id("faust").unwrap());
        assert_eq!(v.rig[0].id, visible);
        assert_eq!(branch.view.rig[0].id, visible);
        assert_eq!(branch.view.rig[0].orientation, Some(Facedown));
        assert!(!branch.game.rig[0].faceup);
        for world in worlds {
            assert_eq!(world.deal.rig.len(), 1);
            let deal = &world.deal;
            assert_eq!(
                deal.rig
                    .iter()
                    .chain(&deal.decks[1])
                    .chain(&deal.hands[1])
                    .filter(|&&p| p == id("faust").unwrap())
                    .count(),
                1
            );
        }
    }
}
