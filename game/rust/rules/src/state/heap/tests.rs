use super::*;
use crate::test_support::{install, restore, table};

fn skorpios() -> Game {
    let mut g = table();
    g.corp.identity.id = id("skorpios_defense_systems_persuasive_power").unwrap();
    g
}

#[test]
fn citadel_replaces_one_destination_and_returns_once_to_the_suspended_hit() {
    for record in [false, true] {
        let mut g = skorpios();
        let source = install(&mut g, "citadel_sanctuary");
        let grip = g.runner.hand.iter().map(|p| p.uid).collect::<Vec<_>>();
        if record {
            g.begin_recording();
        }
        g.damage(3, Damage::Meat).unwrap();
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(g.side, Corp);
        assert_eq!(g.incoming_damage().unwrap().remaining, 3);
        let cards = [vec![source], grip.clone()].concat();
        let mut offers = cards
            .iter()
            .copied()
            .map(Action::Select)
            .collect::<Vec<_>>();
        offers.push(Action::Answer(false));
        assert_eq!(g.actions(), offers);
        let old = serde_json::to_value(&g).unwrap();
        assert_eq!(
            old["runner_state"]["heap_targets"]
                .as_array()
                .unwrap()
                .len(),
            cards.len()
        );
        for pending in [g.clone(), restore(&g)] {
            assert_eq!(pending.runner_state.staged_heap.len(), 1);
            let acting = pending.observe(Corp, &offers).unwrap();
            assert_eq!(acting.runner.hand_size, grip.len());
            assert!(acting.runner.visible_hand.is_empty());
            assert!(
                pending
                    .heap_replacement_target(grip[0])
                    .unwrap()
                    .card
                    .is_none()
            );
            for seat in [Corp, Runner] {
                let board = crate::visibility::Board { g: &pending, seat };
                assert_eq!(board.hand(Runner).count(), grip.len());
                assert!(
                    board
                        .hand(Runner)
                        .all(|slot| slot.is_some() == (seat == Runner))
                );
                assert!(board.discard(Runner).next().is_none());
                assert!(board.rig().any(|p| p.uid == source));
            }
            for removed in [None, Some(source), Some(grip[0])] {
                let mut end = pending.clone();
                if record {
                    end.begin_recording();
                }
                end.apply(removed.map_or(Action::Answer(false), Action::Select))
                    .unwrap();
                assert!(end.runner.hand.is_empty());
                assert!(!end.is_finished());
                assert!(end.incoming_damage().is_none());
                assert_eq!(
                    end.corp.identity.used == Some(end.serial),
                    removed.is_some()
                );
                if record {
                    let hits = end
                        .activity()
                        .events
                        .iter()
                        .filter_map(|e| match &e.fact {
                            Occurrence::DamagePrevented(r) => {
                                Some((r.card.uid, r.prevented, r.remaining))
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>();
                    assert_eq!(hits, [(source, 3, 0)]);
                }
                let mut end = restore(&end);
                end.settle().unwrap();
                assert!(end.prompt.is_none());
                for &uid in &cards {
                    assert_eq!(
                        end.runner.removed.iter().filter(|p| p.uid == uid).count(),
                        usize::from(removed == Some(uid))
                    );
                    assert_eq!(
                        end.runner.discard.iter().filter(|p| p.uid == uid).count(),
                        usize::from(removed != Some(uid))
                    );
                }
            }
        }
    }
}

#[test]
fn a_card_leaving_staging_cannot_rejoin_the_offer_from_its_next_zone() {
    let mut g = skorpios();
    let moved = g.runner.hand[0].uid;
    let remaining = g.runner.hand[1].uid;
    g.trash(moved).unwrap();
    g.trash(remaining).unwrap();
    // Isolate a departure before the replacement choice is announced.
    for back_in_heap in [true, false] {
        let mut g = g.clone();
        let returned = g.take(moved).unwrap();
        if back_in_heap {
            g.discard_card(returned);
        } else {
            g.give_to_hand(returned, Location::Discard);
        }
        g.settle().unwrap();
        let mut g = restore(&g);
        assert_eq!(
            g.actions(),
            [Action::Select(remaining), Action::Answer(false)]
        );
        assert!(g.heap_replacement_target(moved).is_none());
        g.apply(Action::Select(remaining)).unwrap();
        assert_eq!(
            g.runner.discard.iter().any(|p| p.uid == moved),
            back_in_heap
        );
        assert_eq!(g.runner.hand.iter().any(|p| p.uid == moved), !back_in_heap);
        assert_eq!(g.runner.removed.last().unwrap().uid, remaining);
    }
}

#[test]
fn skorpios_can_replace_an_installed_loss_before_the_uninstall_reaction() {
    for card in ["nanuq", "muertos_gang_member"] {
        let mut g = skorpios();
        let uid = install(&mut g, card);
        let wall = install(&mut g, "ice_wall");
        g.piece_mut(wall).unwrap().rezzed = false;
        g.trash(uid).unwrap();
        g.settle().unwrap();
        assert_eq!(g.side, Corp);
        assert_eq!(g.actions(), [Action::Select(uid), Action::Answer(false)]);
        for seat in [Corp, Runner] {
            let board = crate::visibility::Board { g: &g, seat };
            assert!(board.discard(Runner).next().is_none());
        }
        for replace in [true, false] {
            let mut next = restore(&g);
            next.apply(if replace {
                Action::Select(uid)
            } else {
                Action::Answer(false)
            })
            .unwrap();
            assert_eq!(next.corp.identity.used == Some(next.serial), replace);
            if card == "muertos_gang_member" {
                // It left play regardless of the chosen destination.
                assert!(next.actions().contains(&Action::Select(wall)));
                next.apply(Action::Answer(false)).unwrap();
            }
            let removed = replace || card == "nanuq";
            assert_eq!(
                next.runner.removed.iter().filter(|p| p.uid == uid).count(),
                usize::from(removed)
            );
            assert_eq!(next.runner.discard.iter().any(|p| p.uid == uid), !removed);
            assert_eq!(next.side, Runner);
        }
    }
}
