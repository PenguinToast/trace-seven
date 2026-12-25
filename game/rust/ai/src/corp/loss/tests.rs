use super::*;
use crate::corp::tests::office::{Office, pool};
use trace7_rules::{
    Phase,
    Side::{Corp, Runner},
    cards::Response,
    id,
    observation::HqChange,
    resource,
};

fn table(hand: &[&str], deck: usize) -> Office {
    let mut t = Office::standard();
    t.game.corp.credits = 6;
    t.game.corp.deck.truncate(deck);
    while t.game.corp.deck.len() < deck {
        t.top("hedge_fund");
    }
    for name in hand {
        t.add(name);
    }
    t.game.active = Runner;
    t.game.side = Runner;
    t.game.phase = Phase::Action;
    t
}

fn sabotage(t: &mut Office, count: u8) {
    let source = t.game.runner.identity.uid;
    resource::resolve_effect(&mut t.game, source, Response::Sabotage(count)).unwrap();
    assert_eq!(t.game.side, Corp);
    assert!(t.game.observe(Runner, &t.game.actions()).is_err());
}

fn from_rd(a: &Offer) -> bool {
    matches!(
        a.interaction,
        Some(Interaction::Sabotage(Sabotage::FinishFromRd { .. }))
    )
}

#[test]
fn keep_income_protection_and_cover_in_live_hands() {
    for (hand, deck, credits, amount) in [
        (
            &[
                "anemone",
                "government_subsidy",
                "seamless_launch",
                "bran_1_0",
            ][..],
            43,
            6,
            2,
        ),
        (
            &[
                "spin_doctor",
                "anemone",
                "project_ingatan",
                "architect_deployment_test",
            ][..],
            27,
            0,
            2,
        ),
        (&["nanomanagement"][..], 20, 0, 1),
    ] {
        for level in 0..=ARCHITECT {
            let mut t = table(hand, deck);
            t.game.corp.credits = credits;
            t.level = level;
            sabotage(&mut t, amount);
            assert!(from_rd(&t.step()), "{hand:?} at {level}");
            assert_eq!(t.game.corp.hand.len(), hand.len());
            assert_eq!(t.game.corp.deck.len(), deck - usize::from(amount));
        }
    }
}

#[test]
fn replacing_an_hq_breach_does_not_leave_a_lone_agenda_for_the_next_run() {
    let mut t = table(
        &[
            "architect_deployment_test",
            "palisade",
            "nanomanagement",
            "afshar",
        ],
        22,
    );
    t.game.corp.points = 4;
    t.game.runner.points = 1;
    t.game.runner.clicks = 2;
    t.add("chastushka");
    t.choose(|a| a.kind == "play" && a.id == id("chastushka").ok());
    t.settle();
    assert!(t.game.run.is_none());
    assert_eq!(t.game.runner.clicks, 1);
    assert_eq!(t.game.corp.discard.len(), 4);
    assert_eq!(t.game.corp.hand.len(), 4);
}

#[test]
fn duplicate_discount_expires_after_one_pick_even_through_restore() {
    let mut t = table(
        &["palisade", "palisade", "seamless_launch", "hedge_fund"],
        10,
    );
    sabotage(&mut t, 2);
    let pick = t.step();
    assert_eq!(pick.id, id("palisade").ok());
    assert_eq!(t.game.corp.hand.len(), 4);
    let formats = t.game.formats.clone();
    t.game = serde_json::from_slice(&serde_json::to_vec(&t.game).unwrap()).unwrap();
    t.game
        .bind("puzzle/pilot", formats.each_ref().map(String::as_str))
        .unwrap();
    t.memory = serde_json::from_slice(&serde_json::to_vec(&t.memory).unwrap()).unwrap();
    // A moved selection must not trash its surviving same-title copy.
    let mut stale = t.game.clone();
    let slot = stale
        .corp
        .hand
        .iter()
        .position(|p| Some(stale.handle(p)) == pick.card)
        .unwrap();
    let card = stale.corp.hand.remove(slot);
    stale.corp.deck.push(card);
    assert!(stale.actions().is_empty());
    let mut v = t.observe();
    v.offers.reverse();
    let mut guard = LoopGuard::default();
    let hq = v.offers.iter().position(|a| !from_rd(a)).unwrap();
    for _ in 0..4 {
        assert_eq!(
            guard.choose(&v, hq),
            hq,
            "R&D is a payment, never a safe pass"
        );
    }
    let selected = decide(&v, &t.memory, t.context()).unwrap().index;
    assert!(from_rd(&v.offers[selected]));
    let finish = t.step();
    assert_eq!(
        finish.interaction,
        Some(Interaction::Sabotage(Sabotage::FinishFromRd {
            terms: Losses {
                hq: 1,
                remaining: 1
            },
            picked: vec![pick.card.unwrap()],
        }))
    );
    assert_eq!(t.game.corp.hand.len(), 3);
    assert_eq!(t.game.corp.deck.len(), 9);
    assert_eq!(t.game.corp.discard.len(), 2);
}

#[test]
fn force_enough_hq_losses_and_leave_the_mandatory_draw() {
    let mut t = table(&["hedge_fund", "palisade", "offworld_office"], 1);
    sabotage(&mut t, 2);
    assert!(!t.observe().offers.iter().any(from_rd));
    t.step();
    assert!(t.observe().offers.iter().any(from_rd));
    t.step();
    assert_eq!(t.game.corp.deck.len(), 1);
    assert_eq!(t.game.corp.hand.len(), 1);
    assert_eq!(t.game.corp.hand[0].id, id("offworld_office").unwrap());
}

#[test]
fn unknown_order_is_irrelevant_but_a_private_look_or_accounted_pool_changes_the_loss() {
    let mut t = table(&["hedge_fund", "offworld_office"], 9);
    t.top("architect_deployment_test");
    t.own = pool(&[
        ("hedge_fund", 10),
        ("offworld_office", 1),
        ("architect_deployment_test", 1),
    ]);
    t.game.runner.points = t.game.goal - 2;
    sabotage(&mut t, 1);
    let v = t.observe();
    assert!(from_rd(&t.pick()));
    t.game.corp.deck.swap(0, 1);
    assert!(v == t.observe());
    assert!(from_rd(&t.pick()));
    t.game.corp.deck.swap(0, 1);
    let mut v = t.observe();
    v.hq_changes.count = 1;
    v.hq_changes.recent.push((
        v.corp_draws,
        HqChange::RdLook {
            id: id("architect_deployment_test").unwrap(),
            index: 0,
            size: 10,
            shuffles: v.corp_shuffles,
        },
    ));
    let i = decide(&v, &t.memory, t.context()).unwrap().index;
    assert_eq!(v.offers[i].id, id("hedge_fund").ok());
}

#[test]
fn an_agenda_already_in_archives_does_not_make_further_steals_free() {
    // Neither agenda can win the game, even when stolen together. A
    // single Archives run can still score both, unlike a single HQ access.
    for (extra, from_deck) in [(0, true), (3, false)] {
        let mut t = table(&["palisade", "hedge_fund", "seamless_launch"], 0);
        let agenda = t.copy("offworld_office");
        t.game.corp.discard.push(agenda);
        for i in 0..6 {
            t.top(if i < extra {
                "architect_deployment_test"
            } else {
                "hedge_fund"
            });
        }
        t.own = pool(&[
            ("offworld_office", 1),
            ("palisade", 1),
            ("seamless_launch", 1),
            ("hedge_fund", 7 - extra),
            ("architect_deployment_test", extra),
        ]);
        sabotage(&mut t, 1);
        let picked = t.pick();
        assert_eq!(from_rd(&picked), from_deck);
        if !from_deck {
            assert_eq!(picked.id, id("palisade").ok());
        }
    }
}

#[test]
fn only_a_hand_loss_invalidates_prior_hq_sightings_even_in_headless_play() {
    for hand_loss in [false, true] {
        let mut t = table(&["palisade", "offworld_office"], 10);
        let before = t.observe().hq_changes;
        sabotage(&mut t, 1);
        let actions = t.game.actions();
        let choice = t
            .observe()
            .offers
            .iter()
            .position(|a| from_rd(a) != hand_loss)
            .unwrap();
        t.game.apply(actions[choice].clone()).unwrap();
        let after = t.observe();
        assert_eq!(after.side, Runner);
        assert_eq!(after.hq_changes.count, before.count + u64::from(hand_loss));
        if hand_loss {
            assert_eq!(
                after.hq_changes.recent.last().map(|v| v.1),
                Some(HqChange::Unknown)
            );
        }
        assert!(after.corp.discard.iter().all(|p| p.id.is_none()));
    }
}

#[test]
fn sabotage_saves_hq_only_if_the_milled_prize_can_be_recovered() {
    for (prior, live, deck, expected) in [
        (1, false, 6, true),
        (2, false, 6, false),
        (1, false, 2, false),
        (1, true, 2, true),
    ] {
        let mut t = table(&["palisade", "hedge_fund", "seamless_launch"], 0);
        if live {
            t.live("spin_doctor", "new");
        } else {
            t.put("spin_doctor", "new");
        }
        for _ in 0..prior {
            let agenda = t.copy("offworld_office");
            t.game.corp.discard.push(agenda);
        }
        for _ in 0..deck {
            t.top("architect_deployment_test");
        }
        t.own = pool(&[
            ("offworld_office", prior),
            ("palisade", 1),
            ("seamless_launch", 1),
            ("hedge_fund", 1),
            ("architect_deployment_test", deck),
            ("spin_doctor", 1),
        ]);
        // Even a rezzed asset's operational forecast is Corp-only.
        assert!(
            t.observe()
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .all(|p| p.archive_recovery.is_none())
        );
        sabotage(&mut t, 1);
        let v = t.observe();
        let seat = Seat::new(&v, &t.memory, t.context());
        assert_eq!(
            seat.recovery_slots(1),
            if !live && deck < 3 { 0 } else { 2 }
        );
        assert_eq!(seat.archive_loss(&[], 1) == 0, expected);
        if deck == 6 {
            assert_eq!(from_rd(&t.pick()), expected, "already in Archives {prior}");
        }
    }
}

#[test]
fn future_responses_share_one_rez_and_draw_budget() {
    let mut t = table(&["spin_doctor", "palisade"], 4);
    for name in [
        "jackson_howard",
        "spin_doctor",
        "spin_doctor",
        "jackson_howard",
    ] {
        t.put(name, "new");
    }
    t.game.corp.credits = 1;
    sabotage(&mut t, 1);
    let mut v = t.observe();
    // Both printed rez costs are zero. Test a surcharge on each
    // draw-free offer independently of the card applying the modifier.
    for source in v.servers.iter_mut().flat_map(|s| &mut s.root) {
        let offer = source.archive_recovery.as_mut().unwrap();
        if offer.draws == 0 {
            offer.rez = 1;
        }
    }
    let seat = Seat::new(&v, &t.memory, t.context());
    assert_eq!(seat.recovery_slots(0), 7);
    assert_eq!(seat.recovery_slots(1), 5);
    assert_eq!(seat.recovery_slots(3), 3);
    v.corp.credits = 0;
    let seat = Seat::new(&v, &t.memory, t.context());
    assert_eq!(seat.recovery_slots(1), 2);
    assert_eq!(seat.recovery_slots(3), 0);
}

#[test]
fn a_pending_loss_keeps_the_last_two_qualifying_attacks() {
    let mut t = table(
        &[
            "measured_response",
            "measured_response",
            "measured_response",
            "seamless_launch",
        ],
        1,
    );
    sabotage(&mut t, 2);
    t.settle();
    assert_eq!(t.game.corp.hand.len(), 2);
    assert!(
        t.game
            .corp
            .hand
            .iter()
            .all(|p| p.id.name() == "measured_response")
    );
}

#[test]
fn preserve_two_accelerators_only_when_both_buy_a_funded_score() {
    use trace7_rules::Action;
    for (name, staged, cash, needs_both) in [
        ("the_basalt_spire", true, 3, true),
        ("the_basalt_spire", true, 2, false),
        ("offworld_office", true, 3, false),
        ("offworld_office", false, 12, true),
    ] {
        let mut t = Office::standard();
        t.game.corp.credits = cash;
        let target = if staged {
            t.add("the_basalt_spire");
            t.put(name, "new")
        } else {
            t.add(name)
        };
        t.add("the_basalt_spire");
        t.add("the_basalt_spire");
        let spare = t.add("tree_line");
        let tool = if staged {
            "seamless_launch"
        } else {
            "biotic_labor"
        };
        let first = t.add(tool);
        let second = t.add(tool);
        t.game.corp.clicks = 0;
        t.apply(Action::EndTurn);
        t.settle();
        assert_eq!(
            t.in_hq(first) && t.in_hq(second),
            needs_both,
            "{name}, {cash}"
        );
        assert_eq!(t.in_hq(spare), !needs_both);
        if needs_both {
            t.game.runner.clicks = 0;
            t.apply(Action::EndTurn);
            t.settle();
            t.turn(3);
            assert!(t.scored(target));
        }
    }
}
