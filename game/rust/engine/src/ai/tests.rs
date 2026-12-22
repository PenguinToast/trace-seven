use super::{agenda, draws, ice, psi};

#[test]
fn pair_supersedes_single_and_known_copy_is_consumed_once() {
    let mut hand = [
        3., 2., -3., 2., 3., // three unknowns, two draws, two titles, three plans
        9., 1., 1., // B
        21., 2., 0., 1., // AB
        30., 3., 0., 0., 1., // AAB
        1., 1., 1., 0., // one A and one B in the pool, one A known
    ];
    draws::evaluate(&mut hand).unwrap();
    // Three equally likely physical hands: AB, A + blank, B + blank.
    assert_eq!(hand[1], 16.);
    assert_eq!(hand[2..5], [0., 1. / 3., 1. / 3.]);
}

#[test]
fn delayed_points_can_hit_but_do_not_complete_a_win() {
    let mut query = [4., 2., 3., 3., 0., 2., 1.];
    agenda::breach(&mut query).unwrap();
    assert_eq!(query[..2], [1., 1. / 6.]);
}

#[test]
fn deep_dive_picks_the_best_prizes_across_fixed_and_unknown_cards() {
    // One known two-pointer. Draw two more from [3, 1, blank, blank].
    let mut query = [4., 2., 5., 2., 1., 3., 2., 2.];
    agenda::dive(&mut query).unwrap();
    assert_eq!(query[..6], [1., 1., 1., 5. / 6., 0.5, 0.5]);
}

#[test]
fn hidden_ice_never_reuses_the_single_remaining_copy() {
    // The three ordered worlds AA, AB and BA have the same mass.
    let mut exact = [2., 3., 2., 2., 1., 0., 0., 0., 0., 0.];
    ice::assignments(&mut exact).unwrap();
    let third = 1. / 3.;
    assert_eq!(exact, [3., third, 0., 0., third, 0., 1., third, 1., 0.]);
    // The same pool overflows a two-world budget. The first quantiles
    // select A then B as the outer layer.
    let mut sampled = [2., 2., 2., 2., 1., 0., 0.];
    ice::assignments(&mut sampled).unwrap();
    assert_eq!(sampled, [2., 0.5, 0., 1., 0.5, 1., 0.]);
}

#[test]
fn sealed_bids_balance_asymmetric_stakes_and_three_way_ties() {
    let mut edge = [2., 2., 1., 0., 0., 3.];
    psi::mix(&mut edge).unwrap();
    assert_eq!(edge[..2], [0.75, 0.25]);
    let mut triangle = [3., 3., 1., 0., 0., 0., 1., 0., 0., 0., 1.];
    psi::mix(&mut triangle).unwrap();
    assert_eq!(triangle[..3], [1. / 3.; 3]);
}

#[test]
fn local_and_shared_virus_costs_cannot_spend_the_same_counter() {
    let mut query = [
        2., 4., 1., 1., 1., 1., // two layers, one tool backed by one virus counter
        2., // outer menu
        0., 0., 1., 0., 1., 1., // spend the local tool
        2., 0., 0., 0., 0., 0., // or pay two
        2., // inner menu
        0., 0., 1., 1., 0., 0., // spend a shared counter
        5., 0., 0., 0., 0., 0., // or pay five
    ];
    super::route::allocate(&mut query).unwrap();
    assert_eq!(query[0], 1.);
}

#[test]
fn equal_break_prices_preserve_grip_then_activations_then_menu_order() {
    let mut query = [
        1., 1., 1., 0., 3., // one layer, one card, three uses
        4., 2., 1., 0., 0., 0., 2., 0., 2., 0., 2., 2., 0., 1., 0., 1., 2., 0., 1., 0., 1.,
    ];
    super::route::allocate(&mut query).unwrap();
    assert_eq!(query[0], 2.);
}
