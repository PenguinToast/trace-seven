use super::{breach, choices};

#[test]
fn access_allowance_survives_a_replacement_until_a_card_is_actually_accessed() {
    // One earlier access is outside this breach. The first choice here
    // was replaced. Only the following completed access uses the allowance.
    let mut replacement = [1., 1., 1., 1., 0., 0., 1., 0.];
    let mut completed = [2., 1., 1., 1., 1., 0., 1., 0.];
    breach::advance(&mut replacement).unwrap();
    breach::advance(&mut completed).unwrap();
    assert_eq!(replacement[..2], [0., 0.]);
    assert_eq!(completed[..2], [1., 1.]);

    // Once consumed, only the limiting upgrade itself remains. Simulate
    // another root card and two anonymous central cards.
    let mut candidates = [
        2., 0., 1., 0., 0., 2., 0., 0., 1., 1., 0., 0., 0., 0., 0., 0., 0., 32., 0., 0., 0.,
    ];
    breach::candidates(&mut candidates).unwrap();
    assert_eq!(candidates[17..], [1., 0., 0., 0.]);
}

#[test]
fn penalty_preserves_each_possible_choice_without_exposing_pile_length() {
    // One root, two of five central cards, one skipped access. The order
    // should offer root vs central and promise two accesses in total.
    let mut order = [1., 5., 2., 1., 0., 0., 0., 0., 0., 0., 0., 0.];
    breach::order(&mut order).unwrap();
    assert_eq!(order[..4], [0., 2., 0., 1.]);
    let mut end = [0., 3., 1., 1., 2., 0., 0., 0., 0., 0., 0., 0.];
    breach::order(&mut end).unwrap();
    assert_eq!(end[..4], [2., 2., 1., 0.]);
}

#[test]
fn designated_hq_copy_never_overrides_a_corp_picker() {
    let mut marked = [1., 0., 0., 1., 1.];
    let mut private = [1., 1., 0., 1., 1.];
    let mut random = [1., 0., 0., 0., 0.];
    for case in [&mut marked, &mut private, &mut random] {
        breach::select(case).unwrap();
    }
    assert_eq!([marked[0], private[0], random[0]], [1., -2., -1.]);
}

#[test]
fn steal_reserves_cards_for_grip_and_damage_and_preserves_click_costs() {
    let mut costs = [1., 2., 3., 1., 5., 2., 1., 1., 2., 2., 0., 1., 0., 1.];
    let mut short_hand = costs;
    short_hand[4] -= 1.;
    let mut short_clicks = costs;
    short_clicks[5] -= 1.;
    choices::steal(&mut costs).unwrap();
    assert_eq!(costs[..6], [3., 0., 0., 1., 1., 1.]);
    for case in [&mut short_hand, &mut short_clicks] {
        choices::steal(case).unwrap();
        assert_eq!(case[4], 0.);
    }
}

#[test]
fn mandatory_tool_beats_basic_trash_and_replacements_do_not_fire_access_trash() {
    let mut options = [1., 1., 0., 1., 2., 3.];
    choices::mandatory(&mut options).unwrap();
    assert_eq!(options[2..], [0., 0., 0., 1.]);
    let mut tool = [3., 0., 0., 0., 1., 0., 0., 1.];
    choices::outcome(&mut tool).unwrap();
    assert_eq!(tool[0], 6., "hosted, no trash trigger");
}
