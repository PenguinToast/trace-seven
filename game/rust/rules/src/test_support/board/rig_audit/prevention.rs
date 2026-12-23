use super::*;
use Damage::{Core, Meat, Net};

// auditRigChoices:16
#[test]
fn taking_the_whole_hit_preserves_the_preventer_and_its_cost() {
    for (print, kind) in [
        ("bio_modeled_network", Net),
        ("biometric_spoofing", Core),
        ("caldera", Net),
        ("feedback_filter", Core),
        ("airbladex_jsrf_ed", Net),
        ("sacrificial_clone", Meat),
        ("crash_space", Meat),
        ("citadel_sanctuary", Meat),
        ("heartbeat", Net),
        ("jarogniew_mercs", Meat),
        ("monolith", Core),
        ("plascrete_carapace", Meat),
        ("ramujan_reliant_550_bmi", Net),
        ("no_one_home", Net),
    ] {
        let mut b = table();
        let source = rig(&mut b, print);
        let shield = rig(&mut b, "scrubber");
        let before = counters(&b, source);
        let credits = b.game.runner.credits;
        if print == "airbladex_jsrf_ed" {
            run::start(&mut b.game, "rd", None, trace7_cards::Run::ANY).unwrap();
        }
        for _ in 0..4 {
            hand(&mut b, "corroder");
        }
        b.game.damage(3, kind).unwrap();
        if print == "no_one_home" {
            settle(&mut b);
            assert!(b.game.actions().contains(&Action::Answer(true)));
        } else {
            assert_eq!(
                b.game.prevention.as_ref().and_then(|p| p.selected),
                Some(source),
                "{print}"
            );
        }
        decline(&mut b);
        assert_eq!(b.game.runner.hand.len(), 1, "{print}");
        assert_eq!(b.game.runner.core, if kind == Core { 3 } else { 0 });
        assert_eq!(b.game.runner.credits, credits);
        assert_eq!(counters(&b, source), before);
        assert!(installed(&b, source) && installed(&b, shield));
    }
}

// auditRigChoices:35
#[test]
fn partial_prevention_charges_for_the_points_chosen() {
    for (print, amount) in [
        ("crash_space", 1),
        ("crash_space", 2),
        ("jarogniew_mercs", 3),
        ("plascrete_carapace", 1),
    ] {
        let mut b = table();
        let source = rig(&mut b, print);
        let power = piece(&b, source).power;
        for _ in 0..4 {
            hand(&mut b, "sure_gamble");
        }
        b.game.damage(4, Meat).unwrap();
        exact(&mut b, Action::Prevent(amount));
        assert_eq!(b.game.runner.hand.len(), amount);
        if print == "crash_space" {
            assert!(has(&b.game.runner.discard, source));
        } else {
            assert_eq!(piece(&b, source).power, power - amount as i16);
        }
    }
}

// auditRigChoices:47
#[test]
fn declining_tag_prevention_keeps_the_cost_and_takes_both_tags() {
    for print in ["forger", "decoy", "new_angeles_city_hall", "no_one_home"] {
        let mut b = table();
        let source = rig(&mut b, print);
        b.game.tag(2).unwrap();
        settle(&mut b);
        if chooser(&b).is_some() {
            decline(&mut b);
        } else {
            b.choose(|a| a["mode"] == 0);
        }
        finish(&mut b);
        assert_eq!(
            (b.game.runner.tags, b.game.runner.credits),
            (2, 30),
            "{print}"
        );
        assert!(installed(&b, source));
    }
}

// auditRigChoices:59
#[test]
fn declining_a_trash_interrupt_preserves_both_sources_and_the_grip() {
    for print in ["sacrificial_construct", "dummy_box", "fall_guy"] {
        let mut b = table();
        let p = rig(&mut b, print);
        let name = if print == "fall_guy" {
            "underworld_contact"
        } else {
            "corroder"
        };
        let target = rig(&mut b, name);
        let matching = hand(&mut b, name);
        b.game.trash_by(Corp, target).unwrap();
        settle(&mut b);
        decline(&mut b);
        finish(&mut b);
        assert!(installed(&b, p));
        assert!(has(&b.game.runner.hand, matching));
        assert!(has(&b.game.runner.discard, target));
    }
}

// auditRigTargets:274
#[test]
fn monolith_discards_only_the_selected_program_to_prevent_core_damage() {
    let mut b = table();
    rig(&mut b, "monolith");
    let paid = hand(&mut b, "corroder");
    let kept = hand(&mut b, "gordian_blade");
    b.game.damage(1, Core).unwrap();
    exact(&mut b, Action::Answer(true));
    exact(&mut b, Action::Select(paid));
    assert_eq!(b.game.runner.core, 0);
    assert_eq!(
        b.game.runner.hand.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [kept]
    );
    assert!(has(&b.game.runner.discard, paid));
}

// auditRigAlternatives:117
#[test]
fn guru_prevents_lethal_net_damage_even_when_the_runner_declines_retention() {
    let mut b = table();
    let p = rig(&mut b, "guru_davinder");
    b.game.damage(5, Net).unwrap();
    decline(&mut b);
    assert!(b.game.winner.is_none());
    assert!(has(&b.game.runner.discard, p));
    assert_eq!(b.game.runner.credits, 30);
}

// auditRigAlternatives:199
#[test]
fn caldera_spends_nine_to_prevent_a_three_point_hit() {
    let mut b = table();
    let p = rig(&mut b, "caldera");
    b.game.damage(3, Net).unwrap();
    exact(&mut b, Action::Prevent(3));
    assert_eq!(b.game.runner.credits, 21);
    assert!(b.game.winner.is_none());
    assert!(installed(&b, p));
}

// auditRigAlternatives:207
#[test]
fn recon_drone_can_decline_or_prevent_one_point_from_the_accessed_junebug() {
    for amount in [0, 1] {
        let mut b = table();
        let drone = rig(&mut b, "recon_drone");
        let trap = super::super::roots::install(&mut b, "project_junebug", "new");
        edit(&mut b, trap).advancement = 1;
        for _ in 0..2 {
            hand(&mut b, "sure_gamble");
        }
        b.present();
        b.run("remote1");
        through(&mut b, |b| {
            b.game.side == Corp && b.game.actions().contains(&Action::Answer(true))
        });
        exact(&mut b, Action::Answer(true));
        exact(&mut b, Action::Prevent(amount));
        finish(&mut b);
        assert_eq!(b.game.runner.hand.len(), amount);
        assert_eq!(b.game.runner.credits, 30 - amount as i16);
        assert_eq!(has(&b.game.runner.discard, drone), amount == 1);
        assert_eq!(installed(&b, drone), amount == 0);
        assert!(installed(&b, trap));
    }
}
