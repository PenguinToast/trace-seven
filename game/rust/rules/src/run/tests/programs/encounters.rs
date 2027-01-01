use super::*;

#[test]
fn trashing_the_grip_is_an_instruction_and_only_complete_pairs_increase_access() {
    use runner::Choice::{Amount, Run};
    for count in 0_usize..=5 {
        let mut g = table();
        let source = install(&mut g, "severnius_stim_implant");
        let starting = if count < 2 { count } else { 5 };
        g.runner.hand.truncate(starting);
        for c in &mut g.corp.deck[..3] {
            c.id = id("hostile_takeover").unwrap();
        }
        let next = g.corp.deck[1 + count / 2].uid;
        g.apply(Action::Ability {
            uid: source,
            index: 0,
        })
        .unwrap();
        if count >= 2 {
            g.apply(Action::Runner(Amount(count as i16))).unwrap();
        }
        if count > 0 {
            let targets = g.runner.hand.iter().take(count).map(|p| p.uid).collect();
            g.apply_picks(targets).unwrap();
        }
        let mut g = restore(&g);
        assert_eq!(g.runner.hand.len(), starting - count);
        assert_eq!(g.runner.discard.len(), count);
        assert_eq!(g.runner.clicks, 3);
        g.apply(Action::Runner(Run("rd".into()))).unwrap();
        // The chosen server owns the recurring bonus. No second bonus
        // remains on the run instruction when it succeeds.
        assert_eq!(
            active(&g).unwrap().central_bonuses(),
            [0, (count / 2) as u16]
        );
        assert_eq!(
            active(&g).unwrap().spec.extra_access,
            trace7_cards::Access::None
        );
        steal_from_rd(&mut g);
        assert_eq!(g.runner.scored.len(), 1 + count / 2);
        assert_eq!(g.corp.deck[0].uid, next);
    }
}

fn steal_from_rd(g: &mut Game) {
    for _ in 0..32 {
        if g.run.is_none() {
            return;
        }
        let steal = Encounter(Choice::Steal);
        g.apply(if g.actions().contains(&steal) {
            steal
        } else {
            Continue
        })
        .unwrap();
    }
    panic!("R&D run did not finish")
}

#[test]
fn severnius_uses_current_grip_rules_even_after_resuming_an_older_pool() {
    for n in 1..=2 {
        let mut g = table();
        let source = install(&mut g, "severnius_stim_implant");
        g.pool_version = 6;
        g.runner.hand.truncate(n);
        g.corp.deck[0].id = id("hostile_takeover").unwrap();
        g.corp.deck[1].id = id("project_atlas").unwrap();
        let mut g = restore(&g);
        let trigger = Action::Ability {
            uid: source,
            index: 0,
        };
        assert!(g.actions().contains(&trigger));
        g.apply(trigger).unwrap();
        if n == 2 {
            g.apply(Action::Runner(runner::Choice::Amount(2))).unwrap();
        }
        g.apply_picks(g.runner.hand.iter().map(|p| p.uid).collect())
            .unwrap();
        assert!(g.runner.hand.is_empty());
        assert_eq!(g.runner.discard.len(), n);
        let mut g = restore(&g);
        g.apply(Action::Runner(runner::Choice::Run("rd".into())))
            .unwrap();
        steal_from_rd(&mut g);
        assert!(!g.this_turn.successful.is_empty());
        assert_eq!(g.runner.scored.len(), n);
    }
}

#[test]
fn a_breach_replacement_charges_for_all_tags_before_electing_fewer_individual_accesses() {
    let mut g = table();
    let source = install(&mut g, "counter_surveillance");
    let mut root = g.corp.hand.pop().unwrap();
    root.id = id("pad_campaign").unwrap();
    let uid = root.uid;
    g.server_mut("hq").unwrap().root.push(root);
    g.runner.tags = 3;
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == source));
    g.apply(Action::Runner(runner::Choice::Run("hq".into())))
        .unwrap();
    let amount = Action::Runner(runner::Choice::Amount(2));
    for _ in 0..20 {
        if g.actions().contains(&amount) {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert_eq!(g.runner.credits, 9);
    let mut g = restore(&g);
    g.apply(amount).unwrap();
    assert!(g.this_turn.breached.is_empty());
    let choices = g.actions();
    assert_eq!(
        choices,
        [Encounter(Choice::Root(uid)), Encounter(Choice::Central)]
    );
    assert!(action(&g, &choices[0])["id"].is_null());
    g.apply(Encounter(Choice::Central)).unwrap();
    g.apply(Encounter(Choice::Leave)).unwrap();
    let mut g = restore(&g);
    g.apply(Encounter(Choice::Root(uid))).unwrap();
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(g.run.is_none());
    assert!(g.this_turn.breached.is_empty());
    assert_eq!(g.runner.credits, 9);
}

#[test]
fn an_opposing_click_action_requires_tags_and_spends_the_activating_seats_credits() {
    let mut g = table();
    let source = install(&mut g, "rotary");
    let ability = Action::Ability {
        uid: source,
        index: 0,
    };
    assert!(!g.actions().contains(&ability));
    g.active = Side::Corp;
    g.side = Side::Corp;
    g.corp.clicks = 2;
    g.corp.credits = 2;
    assert!(!g.actions().contains(&ability));
    g.runner.tags = 1;
    g.apply(ability).unwrap();
    assert_eq!(g.corp.credits, 0);
    assert_eq!(g.corp.clicks, 1);
    assert!(g.runner.discard.iter().any(|p| p.uid == source));
}

#[test]
fn a_power_choice_trashes_its_source_and_tags_regardless_of_the_rechecked_strength() {
    for amount in [0, 2] {
        let mut g = table();
        let ice = install(&mut g, "enigma");
        let source = install(&mut g, "baklan_bochkin");
        g.piece_mut(source).unwrap().power = 1;
        encounter(&mut g, "hq");
        assert_eq!(g.piece(source).unwrap().power, 2);
        g.apply(Action::Ability {
            uid: source,
            index: 0,
        })
        .unwrap();
        let mut g = restore(&g);
        assert_eq!(g.actions().len(), 3);
        g.apply(Action::Runner(runner::Choice::Amount(amount)))
            .unwrap();
        assert_eq!(g.runner.tags, 1);
        assert_eq!(g.piece(ice).unwrap().rezzed, amount == 0);
        assert!(g.runner.discard.iter().any(|p| p.uid == source));
    }
}

#[test]
fn a_bypass_quote_collects_only_on_acceptance_and_waits_for_the_encounter() {
    for accept in [false, true] {
        let mut g = table();
        let ice = install(&mut g, "enigma");
        let source = install(&mut g, "charlatan");
        let before = g.runner.credits;
        g.apply(Action::Ability {
            uid: source,
            index: 0,
        })
        .unwrap();
        g.apply(Action::Runner(runner::Choice::Run("hq".into())))
            .unwrap();
        assert_eq!(g.runner.clicks, 2);
        pass(&mut g, Window::ApproachIce);
        let mut g = restore(&g);
        g.apply(Action::Answer(accept)).unwrap();
        assert_eq!(g.runner.credits, before - if accept { 2 } else { 0 });
        assert_eq!(active(&g).unwrap().bypassed, None);
        pass(
            &mut g,
            if accept {
                Window::Movement
            } else {
                Window::EncounterIce
            },
        );
        assert_eq!(active(&g).unwrap().bypassed, accept.then_some(ice));
    }
}

#[test]
fn damage_quantities_accumulate_but_do_not_keep_the_paid_window_open() {
    use trace7_cards::behavior::Damage;

    let mut g = table();
    let source = install(&mut g, "salvaged_vanadis_armory");
    let ability = Action::Ability {
        uid: source,
        index: 0,
    };
    assert!(!g.actions().contains(&ability));
    g.suffer_damage(1, Damage::Net).unwrap();
    g.after_action().unwrap();
    g.settle().unwrap();
    assert!(g.actions().contains(&ability));
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    assert!(!g.actions().contains(&ability));
    g.suffer_damage(2, Damage::Meat).unwrap();
    g.after_action().unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    let before = g.corp.deck.len();
    g.apply(ability).unwrap();
    assert_eq!(g.corp.deck.len(), before - 3);
    assert!(g.corp.discard.iter().all(|p| !p.faceup));
}
