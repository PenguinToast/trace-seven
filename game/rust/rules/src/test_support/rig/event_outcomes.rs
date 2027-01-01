//! End-to-end event outcomes from tests/engine/outcomesRunnerEvents.test.ts.
use super::runner_table::{Pick::*, Table};
use crate::Action;

#[test]
fn a_hardware_decoy_cannot_pay_for_the_program_or_resource_payout() {
    for (print, target) in [("spec_work", "cleaver"), ("sell_out", "daily_casts")] {
        let mut t = Table::new(print);
        let decoy = t.rig("touchstone");
        assert!(
            !t.b.game
                .actions()
                .iter()
                .any(|a| matches!(a,Action::Play{uid,..} if *uid == t.source))
        );
        let paid = t.rig(target);
        let before = t.b.game.runner.credits;
        t.event_with(&[], &[Card(paid)]);
        assert!(t.discarded(paid));
        assert!(t.in_rig(decoy));
        assert_eq!(t.b.game.runner.credits, before - 1 + 4);
        assert_eq!(t.copies().len(), 2);
    }
}

#[test]
fn lie_low_charges_each_mode_one_extra_click_and_keeps_unselected_tags() {
    // The script submits both basic play actions, so it starts with two
    // clicks more than the TS effect-only fixture.
    let mut t = Table::new("lie_low");
    t.b.game.runner.tags = 3;
    t.play_with(&[Mode("remove-tags"), Number(1)]);
    assert_eq!(t.b.game.runner.tags, 2);
    assert_eq!(t.b.game.runner.clicks, 4);
    let second = t.add("lie_low");
    t.play_card(second, &[Mode("draw")]);
    assert_eq!(t.b.game.runner.tags, 2);
    assert_eq!(t.copies().len(), 4);
    assert_eq!(t.b.game.runner.clicks, 2);
}

#[test]
fn ashen_epilogue_splits_the_ten_other_copies_between_removal_and_grip() {
    let mut t = Table::new("ashen_epilogue");
    let mut original: Vec<_> = t.b.game.runner.deck.iter().map(|p| p.uid).collect();
    original.push(t.add("cleaver"));
    original.push(t.heap_card("overclock"));
    t.play();
    let runner = &t.b.game.runner;
    assert!(t.removed_source());
    assert!(runner.deck.is_empty());
    assert!(runner.discard.is_empty());
    assert_eq!(
        runner
            .removed
            .iter()
            .filter(|p| original.contains(&p.uid))
            .count(),
        5
    );
    assert_eq!(runner.hand.len(), 5);
    for uid in original {
        assert_ne!(
            runner.hand.iter().any(|p| p.uid == uid),
            runner.removed.iter().any(|p| p.uid == uid)
        );
    }
}

#[test]
fn concerto_funds_an_hq_trash_from_zero_and_keeps_the_revealed_breaker() {
    let mut t = Table::new("concerto");
    let top = t.stack_top("cleaver");
    let asset = t.add("regolith_mining_license");
    t.b.game.runner.credits = 0;
    t.play_with(&[Site("hq"), Access("trash")]);
    assert_eq!(t.copies(), [top]);
    assert!(t.in_archives(asset));
    assert_eq!(t.b.game.runner.credits, 0);
}

#[test]
fn bahia_bands_installs_a_just_drawn_breaker_at_exactly_the_discounted_price() {
    let mut t = Table::new("bahia_bands");
    let top = t.stack_top("cleaver");
    t.b.game.runner.credits = t.piece().id.card().cost.unwrap() + 2;
    t.event_with(
        &[
            Site("hq"),
            Mode("draw-2-cards"),
            Mode("install-at-a-1-credit-discount"),
        ],
        &[Card(top)],
    );
    assert!(t.in_rig(top));
    assert_eq!(t.copies().len(), 1);
    assert_eq!(t.b.game.runner.credits, 0);
}

#[test]
fn tailgate_counts_both_unrezzed_ice_and_steals_three_distinct_hq_agendas() {
    let mut t = Table::new("tailgate");
    for _ in 0..2 {
        t.put("palisade", "hq", false);
    }
    t.b.game.goal = 7;
    let agendas = std::array::from_fn::<_, 4, _>(|_| t.add("offworld_office"));
    t.b.game.runner.credits = 1;
    t.play();
    let g = &t.b.game;
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.corp.hand.len(), 1);
    assert_eq!(g.runner.points, 6);
    for uid in agendas {
        assert_ne!(
            g.corp.hand[0].uid == uid,
            g.runner.scored.iter().any(|p| p.uid == uid)
        );
    }
}

#[test]
fn take_a_dive_needs_both_success_and_a_resolved_subroutine() {
    for ice in [Some("tithe"), Some("palisade"), None] {
        let mut t = Table::new("take_a_dive");
        if let Some(print) = ice {
            t.rez(print);
        }
        t.add("sure_gamble");
        t.play_with(&[Site("hq")]);
        assert_eq!(
            !t.b.game.this_turn.successful.servers().is_empty(),
            ice != Some("palisade")
        );
        assert_eq!(t.b.game.bad_pub, u8::from(ice == Some("tithe")));
        assert!(t.removed_source());
    }
}
