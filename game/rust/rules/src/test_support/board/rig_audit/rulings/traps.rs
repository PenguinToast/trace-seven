//! Gateway regressions from tests/engine/engine.test.ts. The board reopens
//! before each legal choice and compares both seats after resolving it.
use super::*;
use crate::test_support::board::ice_rows;
use run::Window;

// Engine:444
#[test]
fn manual_funding_reserves_each_share_until_the_last_choice() {
    let mut b = fixture(Runner);
    let toolkit = put(&mut b, "penumbral_toolkit");
    b.game.manual_funding[Runner as usize] = true;
    run::begin(&mut b.game, "rd", 0, None, trace7_cards::Run::ANY).unwrap();
    b.game.run.as_mut().unwrap().credits = 5;
    let balances = |b: &Board| {
        (
            b.game.runner.credits,
            piece(b, toolkit).credits,
            b.game.run.as_ref().unwrap().credits,
        )
    };
    let (bank, held, _) = balances(&b);
    pay::mandatory(&mut b.game, 5).unwrap();
    for amount in [1, 2] {
        assert!(b.game.funding.is_some());
        assert_eq!(balances(&b), (bank, held, 5));
        exact(&mut b, Action::Funding(amount));
    }
    assert!(b.game.funding.is_none());
    assert_eq!(balances(&b), (bank - 2, held - 2, 4));
    assert!(pay::mandatory(&mut b.game, 100).is_err());
    assert_eq!(balances(&b), (bank - 2, held - 2, 4));
}

// Engine:467
#[test]
fn both_clicks_load_the_same_smartware() {
    ruling!([498], "repeated Smartware actions build up credits");
    let mut b = fixture(Runner);
    let source = put(&mut b, "smartware_distributor");
    b.game.runner.clicks = 2;
    for stored in [3, 6] {
        ability(&mut b, source);
        assert_eq!(piece(&b, source).credits, stored);
    }
}

// Engine:474
#[test]
fn unrezzed_traps_and_pharos_advance_and_each_access_is_one_damage_batch() {
    ruling!(
        [516, 517, 518, 544, 546],
        "unrezzed traps and Pharos advance, Urtica resolves a single damage batch"
    );
    let mut b = super::super::super::roots::table();
    let trap = install(&mut b, "urtica_cipher", "new");
    let house = install(&mut b, "clearinghouse", "new");
    let pharos = install(&mut b, "pharos", "rd");
    b.kind("keep");
    b.kind("keep");
    b.until_action();
    for source in [trap, house, pharos] {
        assert!(!piece(&b, source).rezzed);
        assert!(b.game.actions().contains(&Action::Advance(source)));
    }
    assert_eq!(b.game.runner.hand.len(), 5);
    for (counters, damage, left) in [(0, 2, 3), (1, 3, 0)] {
        edit(&mut b, trap).advancement = counters;
        b.game.begin_recording();
        run::access_root(&mut b.game, trap).unwrap();
        settle(&mut b);
        let hits = b
            .game
            .activity()
            .events
            .iter()
            .filter_map(|event| match &event.fact {
                Occurrence::Damage { amount, lost, .. } => Some((*amount, lost.len())),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(hits, [(damage, damage)]);
        complete(&mut b, &[]);
        assert_eq!(b.game.runner.hand.len(), left);
    }
}

// Engine:493
#[test]
fn diviner_uses_the_cost_of_the_lost_grip_card_even_with_odd_hq_size() {
    ruling!(
        [519, 521],
        "Diviner compares the cost of the card lost, not HQ"
    );
    let mut g = ice_rows::table();
    let ice = ice_rows::rez(&mut g, "diviner", "hq");
    let hq = ice_rows::add(&mut g, "hedge_fund");
    let free = trace7_catalog::prints()
        .find(|p| {
            let card = p.card();
            card.side == Runner && card.set == "system_gateway" && card.cost == Some(0)
        })
        .unwrap();
    ice_rows::encounter(&mut g, ice);
    for (print, stops) in [(free.name(), false), ("sure_gamble", true)] {
        let lost = ice_rows::add(&mut g, print);
        ice_rows::fire(&mut g, ice, 0);
        assert!(has(&g.runner.discard, lost));
        assert_eq!(g.corp.hand.len(), 1);
        assert!(has(&g.corp.hand, hq));
        assert_eq!(
            g.run.as_ref().is_none_or(|r| r.phase == Window::RunEnd),
            stops
        );
    }
}

// Engine:510
#[test]
fn spin_doctor_shuffles_every_rd_handle_even_without_a_target() {
    ruling!(
        [530, 531],
        "Spin Doctor can shuffle an empty Archives, changing every R&D handle"
    );
    let mut b = fixture(Corp);
    deck(&mut b, "hedge_fund", 8);
    let p = live(&mut b, "spin_doctor", "new");
    complete(&mut b, &[]);
    // A zero-click ability needs fresh paid priority after the rez.
    action(&mut b, Corp);
    assert!(b.game.corp.discard.is_empty());
    let handles = b
        .game
        .corp
        .deck
        .iter()
        .map(|q| b.game.handle(q))
        .collect::<Vec<_>>();
    assert!(!handles.is_empty());
    ability(&mut b, p);
    complete(&mut b, &[]);
    assert!(has(&b.game.corp.removed, p));
    assert_eq!(b.game.corp.deck.len(), handles.len());
    assert!(
        b.game
            .corp
            .deck
            .iter()
            .all(|q| !handles.contains(&b.game.handle(q)))
    );
}

// Engine:519
#[test]
fn amaze_only_persists_if_trashed_in_access_while_active() {
    ruling!(
        [538, 539],
        "only an active AMAZE trashed during access persists"
    );
    for mode in ["unrezzed", "other", "access"] {
        let mut b = fixture(Runner);
        let p = if mode == "unrezzed" {
            install(&mut b, "amaze_amusements", "rd")
        } else {
            live(&mut b, "amaze_amusements", "rd")
        };
        complete(&mut b, &[]);
        top(&mut b, "hostile_takeover");
        run::begin(&mut b.game, "rd", 0, None, trace7_cards::Run::ANY).unwrap();
        if mode == "other" {
            b.game.trash_by(Runner, p).unwrap();
        }
        settle(&mut b);
        complete(&mut b, &[Card(p), Access("trash"), Access("steal")]);
        assert!(has(&b.game.corp.discard, p), "{mode}");
        assert_eq!(b.game.runner.scored.len(), 1);
        assert_eq!(
            b.game.runner.tags,
            if mode == "access" { 2 } else { 0 },
            "{mode}"
        );
    }
}

// Engine:533
#[test]
fn ping_rezzed_during_movement_still_tags_the_attacker() {
    ruling!(
        [536],
        "Ping gives a tag if rezzed during a run even away from approach"
    );
    let mut b = fixture(Runner);
    let ping = install(&mut b, "ping", "rd");
    complete(&mut b, &[]);
    run::begin(&mut b.game, "rd", 0, None, trace7_cards::Run::ANY).unwrap();
    b.game.run.as_mut().unwrap().phase = Window::Movement;
    b.game.rez(ping, 0).unwrap();
    settle(&mut b);
    assert_eq!(b.game.runner.tags, 1);
}

// Engine:552
#[test]
fn a_resolving_hansei_review_cannot_discard_itself() {
    ruling!(
        [524],
        "resolving operations are unavailable when choosing from HQ"
    );
    let mut b = fixture(Corp);
    let target = hand(&mut b, "hedge_fund");
    hand(&mut b, "tithe");
    let review = launch(&mut b, "hansei_review");
    assert!(offered(&b, review).is_none());
    assert!(!b.offers().iter().any(|a| a["id"] == "hansei_review"));
    take(&mut b, target);
    complete(&mut b, &[]);
    assert!(has(&b.game.corp.discard, review));
    assert!(has(&b.game.corp.discard, target));
}

// Engine:561
#[test]
fn wildcat_strike_allows_the_corp_to_choose_draw_on_an_empty_stack() {
    ruling!(
        [453],
        "Wildcat Strike offers draw even when the stack is empty"
    );
    let mut b = fixture(Runner);
    let effect = launch(&mut b, "wildcat_strike");
    assert_eq!(b.game.side, Corp);
    assert!(b.game.runner.deck.is_empty());
    let before = b.game.runner.credits;
    exact(&mut b, Action::Answer(false));
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.credits, before);
    assert!(b.game.runner.hand.is_empty());
    assert!(has(&b.game.runner.discard, effect));
}
