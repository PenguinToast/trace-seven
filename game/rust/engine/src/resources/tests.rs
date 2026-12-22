use super::{damage, prevention, status};

#[test]
fn paid_and_conditional_interrupts_differ_after_a_priority_pass() {
    // A pending conditional source, a reinstalled copy with new marks,
    // a paid source and a paid source already asked on this pass.
    let mut sources = [0., 0., 2., 0., 1., 5.];
    prevention::eligible(&mut sources).unwrap();
    assert_eq!(sources[2..], [1., 0., 1., 0.]);

    let mut pass = [3., 0., 1., 0.];
    prevention::priority(&mut pass).unwrap();
    assert_eq!(pass[..3], [3., 1., 0.]);
    let mut declined = [3., 3., 4., 1.];
    prevention::settle(&mut declined).unwrap();
    assert_eq!(declined, [0., 0., 4., 1.]);
    let mut increased = [3., 5., 4., 1.];
    prevention::settle(&mut increased).unwrap();
    assert_eq!(increased, [1., 0., 6., 0.]);
    let mut prevented = [5., 2., 6., 1.];
    prevention::settle(&mut prevented).unwrap();
    assert_eq!(prevented, [1., 3., 6., 0.]);
}

#[test]
fn unpreventable_meat_damage_applies_corp_bonus_but_costs_never_do() {
    let mut hit = [2., 2., 0., 0., 1., 1., 5., 0., 0., 1., 0., 0., 0.];
    let mut cost = hit;
    cost[2] = 1.;
    damage::announce(&mut hit).unwrap();
    damage::announce(&mut cost).unwrap();
    assert_eq!(hit[..7], [3., 6., 1., 0., 1., 0., 0.]);
    assert_eq!(cost[..7], [2., 6., 0., 0., 1., 0., 0.]);
    // A core damage cost consumes the first-core marker without
    // increasing the cost, even if the bonus is currently active.
    let mut core = [3., 1., 1., 1., 0., 0., 6., 0., 0., 0., 0., 1., 1.];
    damage::announce(&mut core).unwrap();
    assert_eq!(core[0], 1.);
    assert_eq!(core[5], 1.);
}

#[test]
fn chosen_damage_precedes_random_loss_and_preserves_order_of_the_remaining_grip() {
    // Corp selected slot 2. The next three sampled ranks are 2, 0
    // and 1 in successively smaller hands of four, three and two.
    let mut sample = [4., 2., 2., 0., 1., 0., 0., 0., 0., 0.];
    damage::sample(&mut sample).unwrap();
    assert_eq!(sample[1..5], [2., 3., 0., 4.]);
    let mut invalid = [2., 0., 1., 0., 0.];
    assert!(damage::sample(&mut invalid).is_err());

    let mut hit = [4., 3., 0., 0., 0., 1., 2., 3.];
    let mut protected = hit;
    protected[2] = 1.;
    damage::loss(&mut hit).unwrap();
    damage::loss(&mut protected).unwrap();
    assert_eq!(hit[..4], [4., 1., 0., 6.]);
    assert_eq!(protected[..4], [3., 0., 0., 5.]);
}

#[test]
fn tags_paid_as_cost_preserve_a_shield_and_partial_avoidance_still_tags() {
    let mut cost = [3., 1., 0., 4., 3., 2.];
    let mut offered = cost;
    offered[1] = 0.;
    status::tags(&mut cost).unwrap();
    status::tags(&mut offered).unwrap();
    assert_eq!(cost[..4], [1., 3., 0., 0.]);
    assert_eq!(offered[..4], [1., 1., 1., 1.]);
    let mut partial = [1., 3., 1., 1., 2., 0.];
    status::take_tags(&mut partial).unwrap();
    assert_eq!(partial[..5], [0., 1., 3., 2., 1.]);
    let mut avoided = [0., 3., 1., 1., 0., 0.];
    status::take_tags(&mut avoided).unwrap();
    assert_eq!(avoided[..5], [1., 0., 1., 1., 0.]);
}

#[test]
fn publicity_setup_and_prevention_do_not_trigger_a_second_window() {
    let mut setup = [1., 2., 0., 1., 0., 1., 0., 0.];
    let mut observed = setup;
    observed[3] = 0.;
    let mut prevented = [2., 2., 0., 0., 0., 1., 1., 0.];
    status::publicity(&mut setup).unwrap();
    status::publicity(&mut observed).unwrap();
    status::publicity(&mut prevented).unwrap();
    assert_eq!(setup[..4], [2., 2., 0., 0.]);
    assert_eq!(observed[..4], [0., 0., 1., 0.]);
    assert_eq!(prevented[..4], [0., 0., 0., 0.]);

    let mut transfer = [3., 3., 1., 0., 0., 0., 0., 2.];
    status::publicity(&mut transfer).unwrap();
    assert_eq!(transfer[..5], [-1., 0., 0., 0., 3.]);
}
