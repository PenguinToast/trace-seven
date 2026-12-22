use super::{Error, advice, allocation, quote};

#[test]
fn quote_hides_private_discounts_and_keeps_the_additional_fee() {
    // Three ordinary credits plus a two-credit public surcharge. Two
    // anonymous modifiers net to -6, clipped to -3 by the additional fee.
    let mut words = [3., 2., 0., 0., -9., 1., 2., 0., 3.];
    quote(&mut words).unwrap();
    assert_eq!(words, [2., 2., -3., 0., 0., 1., 2., 0., 0.]);
}

#[test]
fn plan_covers_every_open_copy_and_cannot_replace_a_zero_assignment() {
    let mut plan = [2., 3., 1., 0., 0., 1., -1., 0., 3., -1., 0., 2., 1., 1., 1.];
    allocation::plan(&mut plan).unwrap();
    assert_eq!([plan[4], plan[7], plan[10]], [-1., 1., 0.]);
    for index in [0., 2., 3., 1.5] {
        plan[13] = index;
        assert!(allocation::plan(&mut plan).is_err());
    }
}

#[test]
fn resumed_card_order_is_stable_and_a_reordered_pool_is_rejected() {
    let mut words = [
        3., 1., 2., 1., 0., 0., 0., 0., 0., 1., 0., 1., 0., 2., 0., 0., 0., 5., 1., 2., 0.,
    ];
    allocation::allocate(&mut words).unwrap();
    assert_eq!(
        [words[4], words[6], words[12], words[16], words[20]],
        [0., 3., 0., 1., 2.]
    );
    words.swap(15, 19);
    assert_eq!(allocation::allocate(&mut words), Err(Error::Source));
}

#[test]
fn earlier_stealth_spending_removes_only_the_reward_already_earned() {
    // Two reward columns. The first is earned by the earlier assignment,
    // the second is still available on the unspent Stealth source.
    let mut words = [
        1., 1., 9., 1., 0., 1., 0., 2., 0., 2., 1., 16., 0., 0., 1., 0., 3., 0., 16., 0., 0., 1.,
        1., 1., 0., 2., 0., 0., 0., 0.,
    ];
    advice::suggest(&mut words).unwrap();
    assert_eq!(
        [words[8], words[20], words[21], words[22], words[27]],
        [1., 0., 0., 1., 1.]
    );
}

#[test]
fn incoming_card_rewards_only_change_the_suggestion_in_timing_eight() {
    for (timing, first, ask) in [(7., 2., 0.), (8., 0., 1.), (9., 2., 1.)] {
        let mut words = [
            0., 3., timing, 0., 1., 0., 0., 0., 0., 2., 0., 64., 0., 0., 4., 0., 2., 0., 0.,
        ];
        advice::suggest(&mut words).unwrap();
        assert_eq!([words[8], words[13], words[18]], [ask, first, 3. - first]);
    }
}
