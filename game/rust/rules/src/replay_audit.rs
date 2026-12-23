//! Offline experiments on compacted recordings whose shuffle seed was erased.
//! Check recorded random outcomes against the rules' eligible choices. This
//! cannot establish the original entropy stream or authorize a live import.
use crate::{Game, Piece, PrintId, Result, Side, Uid};
use std::{cell::RefCell, sync::Arc};

pub mod chance;

/// Some TS paid windows displayed an early question with its benefit
/// disabled. Identify that occurrence without adding a playable option or
/// invoking any effect. Never infer it through another pending instruction.
pub fn dormant_start(g: &Game) -> Option<&Piece> {
    use crate::{Event, Phase, definition};

    if g.phase != Phase::Start
        || g.side != Side::Corp
        || g.active != g.side
        || g.queued_start().is_some()
        || g.funding.is_some()
        || g.prevention.is_some()
    {
        return None;
    }
    let mut sources = g.corp_start_sources();
    let p = sources.next()?;
    let event = Event::TurnStarted;
    if sources.next().is_some() || g.trigger_available(p.uid, event) {
        return None;
    }
    let mut triggers = definition(g.ability_print(p))?
        .triggers
        .iter()
        .filter(|t| t.on == event);
    triggers.next()?.preview_key()?;
    triggers.next().is_none().then_some(p)
}

struct Orders {
    observed: [Vec<PrintId>; 2],
    pub(super) chance: chance::Selection,
    id: Arc<()>,
}

/// A staged pick and a confirmed group can share the same playback move.
/// Only the game continuing that particular path owns the evidence it used.
/// Neither a discarded attempt nor a menu probe can consume its sibling's
/// order. Cloning *after* a shuffle preserves its consumption.
#[derive(Clone, Debug, Default)]
pub(super) struct Cursor {
    scope: Option<Arc<()>>,
    used: [bool; 2],
    extracted: [Option<Uid>; 2],
    failure: Option<&'static str>,
}

thread_local! {
    static ACTIVE: RefCell<Option<Orders>> = const { RefCell::new(None) };
}

struct Restore(Option<Orders>);

impl Drop for Restore {
    fn drop(&mut self) {
        ACTIVE.set(self.0.take());
    }
}

/// Run one synchronous transition on this thread, including candidate clones.
/// Orders are top-first for Corp and Runner. An opening or mulligan may use
/// the resulting hand followed by its deck. Call [`verify`] for each candidate
/// before leaving the scope and independently check all resulting piles.
#[must_use]
pub fn scoped<T>(
    observed: [Vec<PrintId>; 2],
    chance: chance::Selection,
    candidate: impl FnOnce() -> T,
) -> T {
    let _restore = Restore(ACTIVE.replace(Some(Orders {
        observed,
        chance,
        id: Arc::new(()),
    })));
    candidate()
}

/// Report which sides used a recorded order in this transition. Multiple
/// shuffles on one path need intermediate evidence that a single observation
/// cannot give, even when a short pile consumed no random words.
pub fn verify(game: &Game) -> Result<[bool; 2]> {
    let cursor = &game.shuffle_audit;
    ACTIVE.with_borrow(|active| {
        if active
            .as_ref()
            .is_some_and(|orders| cursor.in_scope(orders))
        {
            cursor.failure.map_or(Ok(cursor.used), Err)
        } else {
            Ok([false; 2])
        }
    })
}

/// The engine may move a selected copy back on top immediately after
/// extracting it. A final pile alone cannot establish which copy moved.
pub fn extracted(game: &Game, side: Side) -> Option<Uid> {
    let i = side as usize;
    if verify(game).ok()?[i] {
        game.shuffle_audit.extracted[i]
    } else {
        None
    }
}

impl Cursor {
    fn in_scope(&self, orders: &Orders) -> bool {
        self.scope
            .as_ref()
            .is_some_and(|id| Arc::ptr_eq(id, &orders.id))
    }

    pub(super) fn reorder(&mut self, seat: Side, deck: &mut [Piece], taking: Option<Uid>) {
        ACTIVE.with_borrow(|active| {
            let Some(orders) = active else { return };
            if !self.in_scope(orders) {
                *self = Self {
                    scope: Some(orders.id.clone()),
                    ..Self::default()
                };
            }
            if self.failure.is_some() {
                return;
            }
            let i = seat as usize;
            if self.used[i] {
                self.failure = Some("multiple shuffles");
            } else if !reconcile(&orders.observed[i], deck, taking) {
                self.failure = Some("shuffle inventory");
            } else {
                self.used[i] = true;
                self.extracted[i] = taking;
            }
        });
    }
}

fn reconcile(observed: &[PrintId], deck: &mut [Piece], taking: Option<Uid>) -> bool {
    let Some(uid) = taking else {
        return permute(observed, deck);
    };
    // A search can shuffle the full pile and immediately extract one
    // physical copy. The observation contains the remaining permutation.
    // Keep that UID in its real RNG slot until the engine extracts it,
    // even when another copy shares its print.
    let Some(index) = deck.iter().position(|p| p.uid == uid) else {
        return false;
    };
    let remaining = deck.len() - 1;
    deck[index..].rotate_left(1);
    let valid = permute(observed, &mut deck[..remaining]);
    deck[index..].rotate_right(1);
    valid
}

fn permute(observed: &[PrintId], deck: &mut [Piece]) -> bool {
    // A search can set a card aside, shuffle, then move it to hand. The
    // final hand length need not match the hand size at the shuffle. Use
    // exactly one observed print per real copy and require the same multiset.
    let Some(prefix) = observed.len().checked_sub(deck.len()) else {
        return false;
    };
    // Plan all moves before changing any copy. Rotate equal prints in their
    // already shuffled order, since a print alone cannot identify a copy.
    let mut ids: Vec<_> = deck.iter().map(|p| p.id).collect();
    let mut moves = Vec::new();
    for (i, wanted) in observed[prefix..].iter().enumerate() {
        let Some(n) = ids[i..].iter().position(|p| p == wanted) else {
            return false;
        };
        if n != 0 {
            ids[i..=i + n].rotate_right(1);
            moves.push(i..=i + n);
        }
    }
    for range in moves {
        deck[range].rotate_right(1);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Deck, Game, Side::Corp, id};

    fn deal() -> Game {
        let deck = |identity, a, b| Deck {
            identity: id(identity).unwrap(),
            format: "starter".into(),
            copies: [a, b]
                .into_iter()
                .cycle()
                .take(8)
                .map(|name| id(name).unwrap())
                .collect(),
        };
        Game::new(
            "audit",
            [
                deck(
                    "the_syndicate_profit_over_principle",
                    "hedge_fund",
                    "ice_wall",
                ),
                deck(
                    "the_catalyst_convention_breaker",
                    "sure_gamble",
                    "easy_mark",
                ),
            ],
        )
        .unwrap()
    }

    fn orders(game: &Game) -> [Vec<PrintId>; 2] {
        [&game.corp, &game.runner].map(|p| p.hand.iter().chain(&p.deck).map(|p| p.id).collect())
    }

    #[test]
    fn recorded_permutations_apply_before_the_deal_and_cloned_mulligan() {
        let original = deal();
        let mut wanted = orders(&original);
        wanted[0].reverse();
        wanted[1].rotate_left(1);
        let game = scoped(wanted.clone(), chance::Selection::default(), || {
            let game = deal();
            assert_eq!(verify(&game), Ok([true, true]));
            game
        });
        assert_eq!(orders(&game), wanted);
        assert_eq!(game.random_index, original.random_index);
        wanted[0].rotate_left(1);
        let next = scoped(wanted.clone(), chance::Selection::default(), || {
            let mut clone = game.clone();
            clone.apply(Action::Mulligan).unwrap();
            assert_eq!(verify(&clone), Ok([true, false]));
            clone
        });
        assert_eq!(orders(&next), wanted);
        assert_eq!(orders(&deal()), orders(&original));
    }

    #[test]
    fn a_bad_multiset_or_second_shuffle_invalidates_the_observation() {
        let original = deal();
        let mut wrong = orders(&original);
        wrong[0].rotate_left(2);
        wrong[0][7] = id("ipo").unwrap();
        let game = scoped(wrong, chance::Selection::default(), || {
            let game = deal();
            assert_eq!(verify(&game), Err("shuffle inventory"));
            game
        });
        assert_eq!(game.corp.hand, original.corp.hand);
        assert_eq!(game.corp.deck, original.corp.deck);
        let status = scoped(orders(&original), chance::Selection::default(), || {
            let mut first = original.clone();
            first.shuffle(Corp);
            let mut second = first.clone();
            second.shuffle(Corp);
            assert_eq!(verify(&first), Ok([true, false]));
            verify(&second)
        });
        assert_eq!(status, Err("multiple shuffles"));
    }

    #[test]
    fn competing_searches_check_their_own_remainders_before_adding_to_hand() {
        let mut initial = deal();
        initial.corp.deck.append(&mut initial.corp.hand);
        let mut wanted = orders(&initial);
        wanted[0].sort_unstable();
        let search = |slot| {
            let mut game = initial.clone();
            let found = game.corp.deck.remove(slot);
            game.shuffle(Corp);
            game.corp.hand.push(found);
            game
        };
        let mut matches = initial
            .corp
            .deck
            .iter()
            .enumerate()
            .filter_map(|(slot, p)| (p.id == wanted[0][0]).then_some(slot));
        let first = matches.next().unwrap();
        let second = matches.next().unwrap();
        let wrong = initial
            .corp
            .deck
            .iter()
            .position(|p| p.id != wanted[0][0])
            .unwrap();
        let results = scoped(wanted.clone(), chance::Selection::default(), || {
            let discarded = search(wrong);
            let siblings = [search(first), search(second)];
            assert_eq!(verify(&discarded), Err("shuffle inventory"));
            assert_eq!(verify(&initial), Ok([false, false]));
            for game in &siblings {
                assert_eq!(verify(game), Ok([true, false]));
                assert_eq!(orders(game), wanted);
            }
            siblings
        });
        assert_ne!(results[0].corp.hand[0].uid, results[1].corp.hand[0].uid);
    }

    #[test]
    fn shuffling_before_extraction_preserves_the_chosen_copy_and_full_entropy_cost() {
        let mut initial = deal();
        initial.corp.deck.append(&mut initial.corp.hand);
        let mut native = initial.clone();
        native.shuffle(Corp);
        let selected = native.corp.deck[3].uid;
        let expected = native.take(selected).unwrap();
        let mut wanted = orders(&native);
        wanted[0].rotate_left(1);
        let mut replay = initial.clone();
        let found = scoped(wanted.clone(), chance::Selection::default(), || {
            let found = replay.shuffle_then_take(Corp, selected).unwrap();
            assert_eq!(verify(&replay), Ok([true, false]));
            assert_eq!(extracted(&replay, Corp), Some(selected));
            found
        });
        assert_eq!(extracted(&replay, Corp), None);
        assert_eq!(found, expected);
        assert_eq!(replay.random_index, native.random_index);
        assert_eq!(orders(&replay), wanted);
        assert!(replay.corp.deck.iter().any(|p| p.id == expected.id));

        // No alternate extraction can make up for a missing card, and
        // failure leaves the actual random permutation undisturbed.
        wanted[0][0] = id("ipo").unwrap();
        let audit = scoped(wanted, chance::Selection::default(), || {
            initial.shuffle_then_take(Corp, selected).unwrap();
            assert_eq!(extracted(&initial, Corp), None);
            verify(&initial)
        });
        assert_eq!(audit, Err("shuffle inventory"));
        assert_eq!(initial.corp.deck, native.corp.deck);
    }
}
