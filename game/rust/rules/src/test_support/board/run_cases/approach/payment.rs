use super::*;

// priority:251
#[test]
fn an_interrupt_returns_to_the_first_seat_even_after_they_decline() {
    use crate::prevention::After;
    use trace7_cards::behavior::Damage;
    for active in [Corp, Runner] {
        let mut g = smart();
        let shield = put(&mut g, "airbladex_jsrf_ed", "");
        g.piece_mut(shield).unwrap().power = 3;
        let condenser = rez(&mut g, "prana_condenser", "new");
        g.active = active;
        approach(&mut g, "rd");
        let grip = |g: &Game| g.runner.hand.iter().map(|p| p.uid).collect::<Vec<_>>();
        let before = grip(&g);
        g.offer_damage(None, 3, Damage::Net, After::Continue)
            .unwrap();
        g.settle().unwrap();
        for (i, side) in [active, active.other(), active].into_iter().enumerate() {
            assert_eq!(g.side, side, "{i} {:?}", g.actions());
            let choice = if side == Corp {
                Action::Answer(i > 0)
            } else {
                Action::Prevent(if i == 0 { 0 } else { 2 })
            };
            assert!(
                g.actions().contains(&choice),
                "{choice:?} {:?}",
                g.actions()
            );
            g.apply(choice).unwrap();
        }
        assert_eq!(grip(&g), before);
        assert_eq!(piece(&g, shield).power, 1);
        assert_eq!(piece(&g, condenser).power, 1);
    }
}

// priority:469
#[test]
fn repeated_reactive_damage_with_a_changing_balance_is_only_suppressed_by_smart() {
    for manual in [false, true] {
        let mut g = smart();
        g.manual_funding[Runner as usize] = true;
        g.manual_windows[Corp as usize] = manual;
        g.runner.credits = 2;
        rez(&mut g, "shackleton_grid", "rd");
        rez(&mut g, "pharos", "rd");
        put(&mut g, "cleaver", "");
        approach(&mut g, "rd");
        g.run.as_mut().unwrap().credits = 4;
        until(&mut g, Window::EncounterIce);
        let full = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Encounter(Choice::FullBreak { .. })))
            .unwrap_or_else(|| panic!("{:?}", g.actions()));
        g.apply(full).unwrap();
        for remaining in [2, 0] {
            assert_eq!(board(&g, Runner)["funding"]["warning"], "shackleton_grid");
            g.apply(Action::Funding(2)).unwrap();
            if !manual && remaining == 0 {
                break;
            }
            assert_eq!(g.side, Corp);
            assert!(
                board(&g, Corp)["promptMessage"]
                    .to_string()
                    .contains("meat damage")
            );
            assert_eq!(g.run.as_ref().unwrap().credits, remaining);
            g.apply(Action::Answer(false)).unwrap();
        }
        assert_eq!(g.runner.credits, 0);
        assert_eq!(
            g.run
                .as_ref()
                .unwrap()
                .subs
                .iter()
                .filter(|s| s.broken)
                .count(),
            3
        );
    }
}
