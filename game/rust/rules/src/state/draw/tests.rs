use super::*;
use crate::{
    Action, Phase, id,
    test_support::{install, restore, table},
};

fn corp_turn() -> Game {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g
}

fn archive(g: &mut Game, print: &str) -> Uid {
    let mut card = g.corp.deck.pop().unwrap();
    let uid = card.uid;
    card.id = id(print).unwrap();
    g.corp.discard.push(card);
    uid
}

fn act(g: &mut Game, action: Action, reopen: bool, record: bool) {
    if reopen {
        *g = restore(g);
    }
    if record {
        g.begin_recording();
    }
    assert!(
        g.actions().contains(&action),
        "{action:?} not in {:?}",
        g.actions()
    );
    g.apply(action).unwrap();
    if !record {
        assert!(g.activity().is_empty());
    }
}

#[test]
fn paid_and_mandatory_draw_observers_follow_the_swap_once() {
    for reopen in [false, true] {
        for record in [false, true] {
            for observer in ["bug", "corporate_defector"] {
                for accept in [false, true] {
                    let mut g = corp_turn();
                    install(&mut g, "raman_rai");
                    let source = install(&mut g, observer);
                    let drawn = g.corp.deck[0].uid;
                    let other = archive(&mut g, "beanstalk_royalties");
                    g.runner.credits = 2;
                    act(&mut g, Action::Draw, reopen, record);
                    assert_eq!(g.side, Corp);
                    assert_eq!(g.corp.clicks, 2);
                    assert!(g.actions().contains(&Action::Answer(false)));
                    act(&mut g, Action::Select(other), reopen, record);
                    assert_eq!(g.corp.clicks, 1);
                    assert!(g.corp.hand.iter().any(|p| p.uid == other));
                    assert!(g.corp.discard.iter().any(|p| p.uid == drawn && !p.faceup));
                    if observer == "bug" {
                        assert_eq!(g.side, Runner);
                        assert_eq!(g.prompt.unwrap().source, source);
                        act(&mut g, Action::Answer(accept), reopen, record);
                        assert_eq!(g.runner.credits, if accept { 0 } else { 2 });
                        let expected: Vec<_> = accept
                            .then(|| id("beanstalk_royalties").unwrap())
                            .into_iter()
                            .collect();
                        assert_eq!(g.revealed, expected);
                    } else {
                        assert_eq!(g.runner.credits, 2);
                        // The swap reveals both cards, then the Runner's own
                        // instruction reveals the new member independently.
                        assert_eq!(
                            g.revealed,
                            [
                                id("hedge_fund").unwrap(),
                                id("beanstalk_royalties").unwrap(),
                                id("beanstalk_royalties").unwrap(),
                            ]
                        );
                    }
                    assert_eq!(g.side, Corp);
                    assert!(g.prompt.is_none());
                    assert_eq!(g.corp.clicks, 1);
                    assert!(restore(&g).prompt.is_none());
                }
            }
        }
    }
}

#[test]
fn shared_draw_forms_one_order_per_player_with_the_active_player_first() {
    for active in [Corp, Runner] {
        for record in [false, true] {
            let mut g = corp_turn();
            g.side = active;
            g.active = active;
            g.corp.identity.id = id("palana_foods_sustainable_growth").unwrap();
            let palana = g.corp.identity.uid;
            let before = g.corp.credits;
            let raman = install(&mut g, "raman_rai");
            let find = install(&mut g, "find_the_truth");
            let bug = install(&mut g, "bug");
            let other = archive(&mut g, "beanstalk_royalties");
            if record {
                g.begin_recording();
            }
            g.draw_together(1).unwrap();
            g.settle().unwrap();
            for seat in [active, active.other()] {
                assert_eq!(g.side, seat);
                let actions = g.actions();
                assert_eq!(actions.len(), 2, "{active:?} {seat:?} {actions:?}");
                let choices: Vec<_> = actions
                    .iter()
                    .map(|a| g.ordered_source(a).unwrap())
                    .collect();
                let expected = if seat == Corp {
                    [palana, raman]
                } else {
                    [find, bug]
                };
                for source in expected {
                    assert!(choices.contains(&source), "{choices:?}");
                }
                let choose = actions
                    .iter()
                    .find(|a| g.ordered_source(a) == Some(expected[0]))
                    .unwrap();
                act(&mut g, choose.clone(), true, record);
                if seat == Corp {
                    assert_eq!(g.corp.credits, before + 1);
                    assert_eq!(g.prompt.unwrap().source, raman);
                    act(&mut g, Action::Select(other), true, record);
                } else {
                    assert_eq!(g.prompt.unwrap().source, bug);
                    act(&mut g, Action::Answer(true), true, record);
                    let seen = if active == Corp {
                        "beanstalk_royalties"
                    } else {
                        "hedge_fund"
                    };
                    assert_eq!(g.revealed, [id(seen).unwrap()]);
                }
            }
            assert_eq!(g.side, active);
            assert_eq!(g.phase, Phase::Action);
            assert_eq!(g.corp.credits, before + 1);
            assert_eq!(g.corp.clicks, 2);
            assert_eq!(g.runner.credits, 10);
        }
    }
}

// CR 8.4.3b. The cards returned and kept may each be the replacement.
// Only the one left in the draw can still be revealed by Bug.
#[test]
fn daily_business_show_returns_either_remaining_draw_after_raman_swaps_one() {
    for return_swap in [false, true] {
        for reopen in [false, true] {
            let mut g = corp_turn();
            let raman = install(&mut g, "raman_rai");
            install(&mut g, "daily_business_show");
            let bug = install(&mut g, "bug");
            g.corp.deck[0].id = id("wraparound").unwrap();
            g.corp.deck[1].id = id("enigma").unwrap();
            let first = g.corp.deck[0].uid;
            let second = g.corp.deck[1].uid;
            let other = archive(&mut g, "tollbooth");
            g.draw(Corp, 1).unwrap();
            g.settle().unwrap();
            let order = g
                .actions()
                .into_iter()
                .find(|a| {
                    g.ordered_source(a) == Some(raman)
                        && g.ordered_draw_subject(a) == Some(id("enigma").unwrap())
                })
                .unwrap();
            assert!(g.ordered_draw_card(Runner, &order).is_none());
            act(&mut g, order, reopen, true);
            act(&mut g, Action::Select(other), reopen, true);
            assert_eq!(g.corp.clicks, 2);
            assert!(g.corp.discard.iter().any(|p| p.uid == second));
            let menu = g.actions();
            assert_eq!(menu.len(), 2, "{menu:?}");
            for uid in [first, other] {
                assert!(menu.contains(&Action::Select(uid)), "{menu:?}");
            }
            let (bottom, kept) = if return_swap {
                (other, "wraparound")
            } else {
                (first, "tollbooth")
            };
            act(&mut g, Action::Select(bottom), reopen, true);
            assert_eq!(g.corp.deck.last().unwrap().uid, bottom);
            assert_eq!(g.prompt.unwrap().source, bug);
            act(&mut g, Action::Answer(true), reopen, true);
            assert_eq!(g.revealed, [id(kept).unwrap()]);
            assert_eq!(g.runner.credits, 10);
            assert_eq!(g.side, Corp);
            assert!(g.prompt.is_none());
        }
    }
}

#[test]
fn a_replacement_leaving_and_returning_cannot_rejoin_a_pending_draw() {
    let mut g = corp_turn();
    install(&mut g, "daily_business_show");
    install(&mut g, "bug");
    let raman = install(&mut g, "raman_rai");
    let original = g.corp.deck[0].uid;
    let sibling = g.corp.deck[1].uid;
    let other = archive(&mut g, "beanstalk_royalties");
    g.draw(Corp, 1).unwrap();
    // Simulate the replacement and a second instruction before the
    // remaining observers dispatch. The same physical card re-enters HQ.
    g.swap_drawn(raman, original, other).unwrap();
    let mut g = restore(&g);
    assert!(g.this_turn.draw_batch.contains(g.piece(other).unwrap()));
    let moved = g.take(other).unwrap();
    g.give_to_hand(moved, Location::Discard);
    assert!(!g.this_turn.draw_batch.contains(g.piece(other).unwrap()));
    g.settle().unwrap();
    assert_eq!(g.actions(), [Action::Select(sibling)]);
    act(&mut g, Action::Select(sibling), true, true);
    assert_eq!(g.corp.deck.last().unwrap().uid, sibling);
    assert_eq!(g.runner.credits, 12);
    assert!(g.prompt.is_none());
}

#[test]
fn drawing_then_returning_uses_only_the_final_batch_after_filtering() {
    for filtered in [false, true] {
        let mut g = table();
        let source = install(&mut g, "mr_li");
        if filtered {
            install(&mut g, "the_class_act");
        }
        let top = g.runner.deck[0].uid;
        let other = g.runner.deck[1].uid;
        let next = g.runner.deck[2].uid;
        let held = g.runner.hand[0].uid;
        g.draw_then_bottom(source, 2).unwrap();
        g.settle().unwrap();
        if filtered {
            act(&mut g, Action::Select(top), true, true);
        }
        let menu = g.actions();
        let targets = if filtered {
            [other, next]
        } else {
            [top, other]
        };
        assert_eq!(menu.len(), 2, "{menu:?}");
        for uid in targets {
            assert!(menu.contains(&Action::Select(uid)));
        }
        assert!(!menu.contains(&Action::Select(held)));
        act(&mut g, Action::Select(other), true, true);
        assert_eq!(g.runner.deck.last().unwrap().uid, other);
        assert!(g.runner_state.bottom_after_draw.is_none());
        assert!(g.prompt.is_none());
    }
}
