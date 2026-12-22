use super::{planning, quote};

#[test]
fn printed_quota_excludes_granted_rows_but_grip_tax_counts_them() {
    // Two printed subroutines, one broken printed row, one grant, one
    // already-fired grant. The run allows two printed breaks in total.
    let mut limits = [f64::INFINITY, 2., 3., 2., 4., 0., 1., 1., 3., 0., 4.];
    quote::limits(&mut limits).unwrap();
    assert_eq!(limits[..2], [1., 2.]);
    let mut offer = [limits[0], limits[1], 2., 2., 1., 1., 3., 0., 4.];
    quote::offer(&mut offer).unwrap();
    assert_eq!(offer[0], 1., "the quote needs the extra printed limit");
    assert_eq!(offer[4..], [2., 2., 0., 1., 0.]);
    let mut choice = [
        2., -1., 2., 0., 0., 1., 1., 3., 2., 0., 1., 3., 0., 1., 0., 1.,
    ];
    let mut grant = choice;
    grant[15] = 3.;
    quote::select(&mut choice).unwrap();
    quote::select(&mut grant).unwrap();
    assert_eq!((choice[0], grant[0]), (0., 1.));
    let mut low_hand = [f64::INFINITY, 2., 3., 2., 3., 0., 1., 1., 3., 0., 4.];
    quote::limits(&mut low_hand).unwrap();
    assert_eq!(low_hand[..2], [1., 1.]);
}

#[test]
fn automatic_selection_never_substitutes_a_new_row_after_a_reaction() {
    let mut changed = [f64::INFINITY, f64::INFINITY, 3., 1., 1., 0., 0., -1.];
    quote::available(&mut changed).unwrap();
    assert_eq!(changed[0], 0.);
    let mut optional = [f64::INFINITY, 0., 1., 0., 0., 0., 3., 1.];
    let mut exact = optional;
    exact[4] = 1.;
    quote::resolve(&mut optional).unwrap();
    quote::resolve(&mut exact).unwrap();
    assert_eq!(optional[0], 1., "offer Done after a partial batch");
    assert_eq!(exact[0], 2., "take the last required row");
}

#[test]
fn counter_price_and_tax_rechecked_for_the_last_partial_batch() {
    // A two-counter boost covers a gap of five. Two break charges
    // cover three rows, with a one-credit fee per activation.
    let mut plan = [
        5.,
        3.,
        f64::INFINITY,
        2.,
        0.,
        0.,
        2.,
        1.,
        1.,
        1.,
        2.,
        3.,
        2.,
        0.,
        0.,
    ];
    planning::plan(&mut plan).unwrap();
    assert_eq!(plan[2..7], [0., 0., 2., 2., 2.]);
    let mut cost = [3., 2., 0., 1., 0., 1.];
    quote::cost(&mut cost).unwrap();
    assert_eq!(cost[..3], [2., 0., 2.]);
    for (price, tax, expected) in [(1., 0., 1.), (2., 0., 0.), (1., 1., 0.), (-1., -1., 1.)] {
        let mut terms = [2., 1., 1., price, 2., tax, 1.];
        planning::activate(&mut terms).unwrap();
        assert_eq!(terms[0], expected);
    }
}
