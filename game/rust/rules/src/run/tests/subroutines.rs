use super::*;
use trace7_cards::Subroutine;

#[test]
fn damage_follow_up_uses_only_the_first_card_lost_to_that_hit() {
    let mut g = table();
    let uid = install(&mut g, "diviner");
    let Subroutine::Damage(hit) = live_subroutines(&g, g.piece(uid).unwrap())
        .next()
        .unwrap()
        .instruction
    else {
        panic!("Expected a damage subroutine")
    };
    let mut report = trace7_cards::behavior::DamageReport::default();
    assert!(!hit.ends_run(&report));
    report
        .trashed
        .extend([id("jailbreak").unwrap(), id("sure_gamble").unwrap()]);
    assert!(!hit.ends_run(&report));
    report.trashed.reverse();
    assert!(hit.ends_run(&report));
}

#[test]
fn optional_install_uses_its_printed_zones_after_recovery() {
    for (ice, archives, prompt) in [
        ("scatter_field", false, "Install a card"),
        ("ansel_1_0", true, "Install from HQ or Archives?"),
    ] {
        let mut g = table();
        install(&mut g, ice);
        let mut card = g.corp.hand.pop().unwrap();
        card.id = id("nico_campaign").unwrap();
        let discard = card.uid;
        g.corp.discard.push(card);
        g.corp.hand[0].id = id("tithe").unwrap();
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::Install);
        let g = restore(&g);
        let menu = g.actions();
        assert_eq!(g.side, Corp);
        assert!(menu.contains(&Action::Select(g.corp.hand[0].uid)));
        assert_eq!(menu.contains(&Action::Select(discard)), archives);
        assert!(menu.contains(&Encounter(Choice::Decline)));
        assert_eq!(crate::view::view(&g, Corp, &menu)["prompt"], prompt);
        assert!(
            crate::view::view(&g, Runner, &menu)["actions"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn installed_trash_filters_programs_and_preserves_the_pending_payout() {
    for (ice, programs_only, gain) in [("bumi_1_0", true, 0), ("tyr", false, 3)] {
        let mut g = table();
        install(&mut g, ice);
        let program = install(&mut g, "cleaver");
        let hardware = install(&mut g, "pennyshaver");
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::SelectTrash);
        let mut g = restore(&g);
        let menu = g.actions();
        assert!(menu.contains(&Action::Select(program)));
        assert_eq!(menu.contains(&Action::Select(hardware)), !programs_only);
        let before = g.corp.credits;
        g.apply(Action::Select(if programs_only {
            program
        } else {
            hardware
        }))
        .unwrap();
        assert_eq!(g.corp.credits, before + gain);
    }
}
