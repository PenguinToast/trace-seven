//! Independent answers at the boundaries between a run, an intervening
//! access, a new breach and a return to an already active access.
use super::*;
use trace7_cards::{Access, Central};

fn leave(g: &mut Game, server: &str, index: usize, count: usize, reopen: bool) -> Uid {
    pass(g, Window::Access);
    let card = g.accessed_card().unwrap();
    assert_eq!(g.access_position(card), (server, index, Some(count)));
    assert_eq!(g.actions(), [Encounter(Choice::Leave)]);
    if reopen {
        *g = restore(g);
        assert_eq!(g.accessed_card(), Some(card));
    }
    g.apply(Encounter(Choice::Leave)).unwrap();
    card
}

#[test]
fn central_grants_follow_the_chosen_server_and_never_reprice_an_open_breach() {
    for recording in [false, true] {
        for reopen in [false, true] {
            let mut g = table();
            if recording {
                g.begin_recording();
            }
            g.apply(Action::Run("archives".into())).unwrap();
            let attack = RunOwner::current(&g);
            additional_breach(&mut g, "rd").unwrap();
            g.settle().unwrap();
            pass(&mut g, Window::Access);
            let first = g.corp.deck[0].uid;
            let second = g.corp.deck[1].uid;
            assert_eq!(g.accessed_card(), Some(first));
            let caller = RunOwner::current(&g);
            // A paid ability during an access can affect subsequent
            // breaches, including a sibling, without extending this one.
            let child = current(&mut g).unwrap();
            child.grant_each_breach("rd", 1).unwrap();
            child.grant_each_breach("hq", 1).unwrap();
            assert!(child.active.owned().is_none());
            if reopen {
                g = restore(&g);
            }
            assert!(active(&g).unwrap().active.owned().is_none());
            // Another server, even within this access, has a fresh cursor.
            additional_breach(&mut g, "hq").unwrap();
            g.settle().unwrap();
            let a = leave(&mut g, "hq", 1, 2, reopen);
            let b = leave(&mut g, "hq", 2, 2, reopen);
            assert_ne!(a, b);
            assert_eq!(RunOwner::current(&g), caller);
            assert_eq!(leave(&mut g, "rd", 1, 1, reopen), first);
            assert_eq!(RunOwner::current(&g), attack);
            // Standalone work and a direct card access are both controls.
            breach_server(&mut g, Central::Rd, true).unwrap();
            g.settle().unwrap();
            assert_eq!(leave(&mut g, "rd", 1, 1, reopen), first);
            assert_eq!(RunOwner::current(&g), attack);
            let direct = g.corp.hand[0].uid;
            instructions::access_in_hand(&mut g, direct).unwrap();
            g.settle().unwrap();
            assert_eq!(g.accessed_card(), Some(direct));
            g.apply(Encounter(Choice::Leave)).unwrap();
            assert_eq!(RunOwner::current(&g), attack);
            for _ in 0..2 {
                additional_breach(&mut g, "rd").unwrap();
                g.settle().unwrap();
                assert_eq!(leave(&mut g, "rd", 1, 2, reopen), first);
                assert_eq!(leave(&mut g, "rd", 2, 2, reopen), second);
                assert_eq!(RunOwner::current(&g), attack);
            }
            assert_eq!(active(&g).unwrap().run_effects().actual_accesses, 8);
            assert_eq!(active(&g).unwrap().run_effects().rd_accessed, 5);
            for _ in 0..16 {
                if g.phase == Phase::Action {
                    break;
                }
                g.apply(Continue).unwrap();
            }
            g.apply(Action::Run("rd".into())).unwrap();
            assert_eq!(leave(&mut g, "rd", 1, 1, reopen), first);
        }
    }
}

#[test]
fn same_site_breaches_inherit_the_selector_but_start_with_all_hq_cards() {
    for reopen in [false, true] {
        let mut g = table();
        let source = install(&mut g, "dedicated_neural_net");
        g.apply(Action::Run("rd".into())).unwrap();
        let owner = RunOwner::current(&g);
        let effects = current(&mut g).unwrap().run_effects_mut();
        effects.hq_selector = Some(source);
        let first = g.corp.hand[0].uid;
        let second = g.corp.hand[1].uid;
        for _ in 0..2 {
            additional_breach(&mut g, "hq").unwrap();
            g.settle().unwrap();
            for _ in 0..8 {
                if g.actions().contains(&Action::Select(first)) {
                    break;
                }
                g.apply(Continue).unwrap();
            }
            if reopen {
                g = restore(&g);
            }
            assert_eq!(g.side, Corp);
            assert!(g.actions().contains(&Action::Select(first)));
            assert!(g.actions().contains(&Action::Select(second)));
            g.apply(Action::Select(second)).unwrap();
            assert_eq!(leave(&mut g, "hq", 1, 1, reopen), second);
            assert_eq!(RunOwner::current(&g), owner);
        }
    }
}

#[test]
fn success_is_required_even_when_the_amount_is_measured_at_breach() {
    for access in [
        Access::Extra(2),
        Access::UnusedMemory(4),
        Access::Virus,
        Access::Bottom,
    ] {
        for successful in [false, true] {
            let mut g = table();
            let source = install(&mut g, "conduit");
            g.piece_mut(source).unwrap().virus = 2;
            g.apply(Action::Run("rd".into())).unwrap();
            let r = current(&mut g).unwrap();
            r.spec.target = trace7_cards::Target::Rd;
            r.source = Some(source);
            r.spec.extra_access = access;
            r.run_effects_mut().prevent_success = !successful;
            let top = g.corp.deck[0].uid;
            let bottom = g.corp.deck.last().unwrap().uid;
            // Shiro's earlier breach has no success yet.
            additional_breach(&mut g, "rd").unwrap();
            g.settle().unwrap();
            assert_eq!(leave(&mut g, "rd", 1, 1, true), top);
            pass(&mut g, Window::Access);
            let mut g = restore(&g);
            let expected = if !successful {
                1
            } else {
                match access {
                    Access::UnusedMemory(_) => 4,
                    Access::Bottom => 1,
                    _ => 3,
                }
            };
            let first = if successful && access == Access::Bottom {
                bottom
            } else {
                top
            };
            assert_eq!(g.accessed_card(), Some(first), "{access:?}/{successful}");
            let view = g.observe(Runner, &g.actions()).unwrap();
            assert_eq!(
                view.run_bottom_access,
                successful && access == Access::Bottom
            );
            assert_eq!(
                g.access_position(first),
                ("rd", 1, Some(expected)),
                "{access:?}/{successful}"
            );
            for n in 1..=expected {
                leave(&mut g, "rd", n, expected, true);
            }
        }
    }
}
