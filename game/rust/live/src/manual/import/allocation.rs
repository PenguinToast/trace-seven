//! Some TS images issue the selected card's private HQ handle first.
//! Recognize this only from the two authenticated checkpoints. Every
//! resulting pile still goes through the ordinary physical-copy verifier.
use super::{Checkpoint, ManualMatch, verify::unversioned};
use trace7_archive::{Node, Position};
use trace7_rules::{Action, Game, Phase, Side::Corp};

pub(super) fn apply(
    game: &mut ManualMatch,
    index: usize,
    parent: &Position,
    next: &Checkpoint<'_>,
) -> Result<(), &'static str> {
    let seat = game.trusted_game().side;
    let revision = game.revision();
    if let Some(Action::Select(uid)) = game.menu(seat).get(index)
        && staged(game.trusted_game(), *uid, parent, next).is_some()
    {
        let offer = game.point.fixture_mut();
        let action = offer.menu[index].clone();
        offer.menu = offer.game.apply_staged_allocation(action)?;
        Ok(())
    } else {
        if let Some(stop) = super::priority::recorded_trash(game, index, parent, next) {
            game.game.set_recovery_stop(Some(stop));
        }
        game.apply(seat, revision, index)
    }
}

fn staged(
    g: &Game,
    uid: trace7_rules::Uid,
    parent: &Position,
    next: &Checkpoint<'_>,
) -> Option<()> {
    let deck = &g.corp.deck;
    let piles = &next.corp.piles;
    let first = g.next_handle();
    if !unversioned(next.root)
        || g.side != Corp
        || g.phase != Phase::Choice
        || g.prompt?.owner != Corp
        || piles.deck.is_empty()
        || piles.deck.len() + 1 != deck.len()
        || piles.hand.len() != g.corp.hand.len() + 1
        || first.checked_add(deck.len() as u64)? != next.next_uid
    {
        return None;
    }
    let target = deck.iter().find(|p| p.uid == uid)?;
    let pieces = &next.runtime.pieces;
    let first_key = g.public_handle(first);
    let saved = pieces.piece(&first_key)?;
    if !std::ptr::eq(pieces.get(&first_key)?, *piles.hand.last()?)
        || saved.zone != "hand"
        || saved.id != target.id.name()
    {
        return None;
    }
    for (offset, &row) in piles.deck.iter().enumerate() {
        let key = g.public_handle(first + 1 + offset as u64);
        if !std::ptr::eq(pieces.get(&key)?, row) {
            return None;
        }
    }

    // A hand increase or a new run of handles alone is insufficient.
    // Confirm who asked the preceding question and which physical card
    // is offering the selection, independently of later reactions.
    let prior = Checkpoint::load(parent).ok()?;
    let source = g.piece(g.prompt?.source)?;
    let decision = &prior.runtime.resolution;
    let link = decision.resolve(decision.selection.get("p")?).ok()?;
    (unversioned(prior.root)
        && prior.next_uid == first
        && prior.phase.as_deref() == Some("choice")
        && prior.decision.as_deref() == Some("corp")
        && decision.choice.card == Some(source.id.name())
        && link.get("$piece").and_then(Node::as_str) == Some(g.handle(source).as_str()))
    .then_some(())
}
