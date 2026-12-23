//! A private by-title selection can lose its discriminator when both
//! the selected copy and its alternative acquire new handles.
//! Require an actual transposition of otherwise anonymous deck copies.
//! Compare the whole resulting state, menu and journal under that one
//! renaming. No handles, actions or persisted game states are rewritten.
use super::ManualMatch;
use std::cmp::Ordering;
use trace7_archive::{Node, Position, Viewer};
use trace7_rules::{
    Action, Effect, Game, Location, Occurrence, Phase, Piece, Side, Source, Uid, cards::CorpEffect,
    runner::Choice,
};
mod rd;

/// Offline compacted games have no engine image. Return both original
/// pieces so the caller can check their history, too. This proves a pair
/// of adjacent, anonymous copies moved to a fresh hand and stack-bottom
/// address under two equivalent legal answers. It never selects a move.
#[cfg(feature = "replay-audit")]
pub fn bottomed_draw<'a>(
    parent: &'a ManualMatch,
    print: &str,
    left: &ManualMatch,
    right: &ManualMatch,
) -> Option<[&'a Piece; 2]> {
    use Side::Runner;
    if left.revision() != right.revision()
        || question(&parent.game)? != "card-to-bottom-of-stack"
        || parent.game.runner_pending.is_some()
        || parent.game.funding.is_some()
        || parent.game.replacement.is_some()
        || parent.game.prevention.is_some()
    {
        return None;
    }
    let pair = Swap::prove(std::iter::once(parent), Runner, print, left, right)?;
    let [(i, _), (j, _)] = pair.original;
    let old = &parent.game.runner.deck;
    if left.game.runner.deck.last()?.uid != old[j].uid
        || right.game.runner.deck.last()?.uid != old[i].uid
    {
        return None;
    }
    // The full journal matches under the transposition. Also require the
    // transposed grip card itself to be drawn after the private placement.
    let mut facts = left.game.activity().events.iter().map(|e| &e.fact);
    facts.find(|fact| {
        matches!(
            fact,
            Occurrence::DeckOrder {
                side: Runner,
                actor: Runner,
                bottom: true,
                public: None
            }
        )
    })?;
    facts.find(|fact| {
        matches!(fact, Occurrence::Draw { side: Runner, cards }
        if cards.iter().any(|p| p.uid == old[i].uid))
    })?;
    Some([&old[i], &old[j]])
}

/// Called only on successors which independently verified against `to`.
/// A stable representative is useful for encoding the imported state, but
/// does not identify which of two indistinguishable originals was selected.
pub fn hidden_order<'a>(
    prefix: impl Iterator<Item = &'a ManualMatch>,
    from: &Position,
    to: &Position,
    left: &ManualMatch,
    right: &ManualMatch,
) -> Option<Ordering> {
    if from.revision() != to.parent() || left.revision() != right.revision() {
        return None;
    }
    let before = from.engine()?;
    let question = before
        .get("resolution")?
        .get("choice")?
        .get("choose")?
        .as_str()?;
    let (side, viewer) = match question {
        "arrange-rd" => {
            let action = to.visible_move(Viewer::Runner).ok()?;
            return rd::compare(prefix, before, to.engine()?, &action, left, right);
        }
        "search-deck" | "non-agenda-to-reveal" => (Side::Corp, Viewer::Corp),
        "icebreaker-from-stack" | "card-to-bottom-of-stack" => (Side::Runner, Viewer::Runner),
        _ => return None,
    };
    let action = to.visible_move(viewer).ok()?;
    let [target] = action["targets"].as_array()?.as_slice() else {
        return None;
    };
    if action["kind"] != "select"
        || action["actor"] != side.name()
        || target.as_object()?.len() != 1
    {
        return None;
    }
    let pair = Swap::prove(prefix, side, target["id"].as_str()?, left, right)?;
    if pair.question != question {
        return None;
    }
    pair.retired(side, before, to.engine()?)
}

/// The archive can encode a handle in a property name or in a compact
/// compound reference as well as a standalone $piece link.
fn mentions(n: &Node, key: &str) -> usize {
    if let Some(entries) = n.as_object() {
        entries
            .iter()
            .map(|(k, v)| usize::from(k.contains(key)) + mentions(v, key))
            .sum()
    } else if let Some(items) = n.as_array() {
        items.iter().map(|v| mentions(v, key)).sum()
    } else {
        usize::from(n.as_str().is_some_and(|s| s.contains(key)))
    }
}

struct Swap {
    original: [(usize, String); 2],
    order: Ordering,
    question: &'static str,
}

// The archive's decision must correspond to the same typed selection.
// Never use a hand/deck transposition to repair other command families.
fn question(g: &Game) -> Option<&'static str> {
    use trace7_rules::{cards::selection::RunnerPile, runner::Pending};
    if g.side == Side::Runner
        && g.phase == Phase::Runner
        && matches!(g.runner_pending, Some(Pending::Search { .. }))
    {
        return Some("icebreaker-from-stack");
    }
    if g.phase != Phase::Choice {
        return None;
    }
    match (g.side, g.prompt?.effect) {
        (Side::Corp, Effect::Corp(CorpEffect::ToHq(search))) if !search.from_archives() => {
            Some("search-deck")
        }
        (Side::Corp, Effect::Corp(CorpEffect::RevealNonAgenda)) => Some("non-agenda-to-reveal"),
        (
            Side::Runner,
            Effect::RunnerPile(RunnerPile::Look(_))
            | Effect::BottomBeforeDraw(_)
            | Effect::BottomBeforeSharedDraw(_),
        ) => Some("card-to-bottom-of-stack"),
        _ => None,
    }
}

/// Require exactly one changed physical label in the pile. The comparison
/// of the full game below checks every other field, including the handle.
fn changed(a: &[Piece], b: &[Piece]) -> Option<usize> {
    let mut slots = a
        .iter()
        .zip(b)
        .enumerate()
        .filter(|(_, (x, y))| x.uid != y.uid);
    let (index, _) = slots.next()?;
    (a.len() == b.len() && slots.next().is_none()).then_some(index)
}

fn untouched(g: &Game, side: Side, uid: Uid, print: &str) -> Option<usize> {
    let (index, card) = g
        .player(side)
        .deck
        .iter()
        .enumerate()
        .find(|(_, p)| p.uid == uid)?;
    if card.id.name() != print
        || card.created
        || card.faceup
        || card.rezzed
        || card.runner_seen
        || card.host.is_some()
        || g.selected.contains(&uid)
        || g.prompt.is_some_and(|p| p.source == uid)
        || g.run.as_ref().is_some_and(|r| {
            r.access == Some(uid)
                || r.focus == Some(uid)
                || r.installing == Some(uid)
                || r.access_only.contains(&uid)
                || r.breach_choices.contains(&uid)
        })
        || g.activity().events.iter().any(|e| match &e.fact {
            Occurrence::Accessed { card, .. } | Occurrence::ToHand { card, .. } => card.uid == uid,
            Occurrence::Draw { cards, .. } => cards.iter().any(|p| p.uid == uid),
            _ => false,
        })
    {
        return None;
    }
    Some(index)
}

fn anonymous_pair<'a>(
    prefix: impl Iterator<Item = &'a ManualMatch>,
    side: Side,
    x: Uid,
    y: Uid,
    print: &str,
) -> Option<(&'a ManualMatch, usize, usize)> {
    let mut parent = None;
    for step in prefix {
        let g = &step.game;
        let i = untouched(g, side, x, print)?;
        let j = untouched(g, side, y, print)?;
        let pile = &g.player(side).deck;
        let mut recast = pile[i].clone();
        recast.uid = pile[j].uid;
        recast.handle = pile[j].handle;
        if recast != pile[j] {
            return None;
        }
        parent = Some((step, i, j));
    }
    parent
}

fn same_position(aligned: &ManualMatch, right: &ManualMatch) -> bool {
    let (mut one, mut two) = (Vec::new(), Vec::new());
    aligned.write_position(&mut one);
    right.write_position(&mut two);
    one == two
}

impl Swap {
    fn retired(&self, side: Side, before: &Node, after: &Node) -> Option<Ordering> {
        let row = before
            .get("root")?
            .get(side.name())?
            .get("deck")?
            .as_array()?;
        let pieces = before.get("pieces")?;
        let [(_, a), (_, b)] = &self.original;
        // Compare the entire historical piece rows, including unknown marks
        // the current rules may not consume. Addresses are the keys, never
        // fields to discard from those rows.
        if a == b || pieces.get(a)?.to_json() != pieces.get(b)?.to_json() {
            return None;
        }
        for (index, key) in &self.original {
            // The exact key may occur only in its deck slot and as the key
            // of that live row. Reject a snapshot, held target, run mark,
            // delayed instruction or any other independent reference.
            if row.get(*index)?.as_str()? != key.as_str()
                || pieces.get(key)?.get("zone")?.as_str()? != "deck"
                || mentions(before, key) != 2
                || mentions(after, key) != 0
            {
                return None;
            }
        }
        Some(self.order)
    }

    fn prove<'a>(
        prefix: impl Iterator<Item = &'a ManualMatch>,
        side: Side,
        print: &str,
        left: &ManualMatch,
        right: &ManualMatch,
    ) -> Option<Self> {
        let a = left.game.player(side);
        let b = right.game.player(side);
        let d = changed(&a.deck, &b.deck)?;
        let h = changed(&a.hand, &b.hand)?;
        let x = a.hand[h].uid;
        let y = b.hand[h].uid;
        if a.deck[d].uid != y
            || b.deck[d].uid != x
            || a.hand[h].id.name() != print
            || a.deck[d].id != a.hand[h].id
        {
            return None;
        }
        let (step, i, j) = anonymous_pair(prefix, side, x, y, print)?;
        let prior = &step.game;
        let question = question(prior)?;
        let pile = &prior.player(side).deck;
        if prior.side != side
            || i.abs_diff(j) != 1
            || a.hand[h].handle < prior.next_handle()
            || a.deck[d].handle < prior.next_handle()
            || a.hand[h].handle == a.deck[d].handle
        {
            return None;
        }
        let offers = |uid| {
            step.menu(side).contains(&Action::Select(uid))
                || step
                    .menu(side)
                    .contains(&Action::Runner(Choice::Reveal(uid)))
        };
        if !offers(x) || !offers(y) {
            return None;
        }

        let mut aligned = left.clone();
        let player = aligned.game.player_mut(side);
        player.hand[h].uid = y;
        player.deck[d].uid = x;
        if !same_position(&aligned, right)
            || left.game.actions() != left.menu
            || aligned.game.actions() != right.menu
            || !same_activity(
                &left.game,
                &right.game,
                side,
                Source::from(&a.hand[h]),
                Source::from(&b.hand[h]),
            )
        {
            return None;
        }
        Some(Self {
            original: [(i, prior.handle(&pile[i])), (j, prior.handle(&pile[j]))],
            question,
            order: x.cmp(&y),
        })
    }
}

/// Only the newly assigned hand handle can carry the corresponding
/// private UID in a draw or a revealed transfer. Every cause, parent,
/// sequence number and disclosure remains part of the exact comparison.
fn same_activity(a: &Game, b: &Game, side: Side, old: Source, new: Source) -> bool {
    let mut journal = a.activity().clone();
    let mut moved = 0;
    let mut map = |card: &mut Source| {
        if *card == old {
            *card = new;
            moved += 1;
        }
    };
    for event in &mut journal.events {
        match &mut event.fact {
            Occurrence::Draw { side: owner, cards } if *owner == side => {
                cards.iter_mut().for_each(&mut map)
            }
            Occurrence::ToHand {
                card,
                from: Location::Deck,
                ..
            } => map(card),
            _ => {}
        }
    }
    moved == 1 && &journal == b.activity()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manual::{Phase, id, tests::starter};
    use Side::Runner;
    use serde_json::json;

    // Use the normal decision and the normal journal on both branches.
    fn branches(event: &str) -> (ManualMatch, ManualMatch, ManualMatch) {
        let mut parent = starter("retired-deck-handles");
        parent.begin_revision(1);
        let g = &mut parent.game;
        g.phase = Phase::Action;
        g.side = Runner;
        g.active = Runner;
        g.runner.clicks = 4;
        g.runner.credits = 5;
        let uid = g.runner.hand[0].uid;
        g.runner.hand[0].id = id(event).unwrap();
        g.runner.deck[0].id = id("carmen").unwrap();
        g.runner.deck[1].id = id("carmen").unwrap();
        let play = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Play {uid: u, ..} if *u == uid))
            .unwrap();
        parent.menu = g.apply_and_offer(play).unwrap();
        parent.revision = g.generation;
        let choose = |index: usize| {
            let mut next = parent.clone();
            let target = next.game.runner.deck[index].uid;
            let slot = next
                .menu
                .iter()
                .position(|a| {
                    matches!(a,
                        Action::Select(u) | Action::Runner(Choice::Reveal(u)) if *u == target
                    )
                })
                .unwrap();
            next.begin_revision(2);
            next.apply(Runner, next.revision, slot).unwrap();
            next
        };
        let (a, b) = (choose(0), choose(1));
        (parent, a, b)
    }

    #[test]
    #[cfg(feature = "replay-audit")]
    fn a_private_draw_requires_anonymous_unmarked_copies_and_the_exact_result() {
        let (parent, left, right) = branches("blueberry_diesel");
        let proven =
            |p: &ManualMatch, r: &ManualMatch| bottomed_draw(p, "carmen", &left, r).is_some();
        assert!(proven(&parent, &right));
        let mut changed = parent.clone();
        changed.game.runner.deck[0].runner_seen = true;
        assert!(!proven(&changed, &right));
        let mut changed = parent.clone();
        changed.game.runner.deck[1].power = 1;
        assert!(!proven(&changed, &right));
        let mut changed = right.clone();
        changed.game.runner.credits += 1;
        assert!(!proven(&parent, &changed));
        let (parent, left, right) = branches("mutual_favor");
        assert!(bottomed_draw(&parent, "carmen", &left, &right).is_none());
    }

    #[test]
    fn hidden_draw_and_search_are_canonical_only_if_both_old_addresses_retire() {
        for event in ["blueberry_diesel", "mutual_favor"] {
            let (parent, a, b) = branches(event);
            let order = |a: &ManualMatch, b: &ManualMatch| {
                Swap::prove([&parent].into_iter(), Runner, "carmen", a, b).map(|p| p.order)
            };
            let decision = order(&a, &b).expect(event);
            assert_ne!(decision, Ordering::Equal);
            assert_eq!(order(&b, &a), Some(decision.reverse()));
            let mut changed = b.clone();
            changed.game.runner.hand.last_mut().unwrap().handle += 1;
            assert!(order(&a, &changed).is_none());
            changed = b.clone();
            changed.game.begin_recording();
            assert!(order(&a, &changed).is_none());

            // The same final permutation is insufficient when either
            // original was previously in the grip anywhere on this branch.
            let mut known = parent.clone();
            let player = &mut known.game.runner;
            std::mem::swap(&mut player.deck[0], &mut player.hand[0]);
            assert!(Swap::prove([&known, &parent].into_iter(), Runner, "carmen", &a, &b).is_none());
        }
    }

    #[test]
    fn a_tutor_can_retire_the_selected_key_and_the_remaining_shuffled_key() {
        use trace7_rules::{Side::Corp, cards::orders::Search};
        for (effect, prompt) in [
            (CorpEffect::RevealNonAgenda, "non-agenda-to-reveal"),
            (CorpEffect::ToHq(Search::Reveal), "search-deck"),
        ] {
            let mut parent = starter("private-rd-search");
            parent.begin_revision(1);
            let g = &mut parent.game;
            g.phase = Phase::Action;
            g.side = Corp;
            g.active = Corp;
            g.corp.clicks = 3;
            let print = id("hedge_fund").unwrap();
            for card in &mut g.corp.deck[..2] {
                card.id = print;
            }
            g.ask(Corp, Corp, g.corp.identity.uid, Effect::Corp(effect))
                .unwrap();
            parent.menu = g.actions();
            let choose = |index: usize| {
                let mut next = parent.clone();
                let target = next.game.corp.deck[index].uid;
                let slot = next
                    .menu
                    .iter()
                    .position(|a| *a == Action::Select(target))
                    .unwrap();
                next.begin_revision(2);
                next.apply(Corp, next.revision, slot).unwrap();
                next
            };
            let (a, b) = (choose(0), choose(1));
            let proof = Swap::prove([&parent].into_iter(), Corp, print.name(), &a, &b).unwrap();
            assert_eq!(proof.question, prompt);
            let mut seen = parent.clone();
            seen.game.corp.deck[0].runner_seen = true;
            assert!(Swap::prove([&seen].into_iter(), Corp, print.name(), &a, &b).is_none());
        }
    }

    #[test]
    fn a_retained_reference_or_unrecognized_mark_distinguishes_equal_prints() {
        let pair = Swap {
            original: [(0, "first-copy".into()), (1, "second-copy".into())],
            order: Ordering::Less,
            question: "card-to-bottom-of-stack",
        };
        let mut engine = json!({
            "pieces": {
                "first-copy":{"zone":"deck", "id":"carmen"},
                "second-copy":{"zone":"deck","id":"carmen"}
            },
            "root":{"runner":{"deck":["first-copy","second-copy"]}}
        });
        let before: Node = serde_json::from_value(engine.clone()).unwrap();
        let after: Node = serde_json::from_value(json!({})).unwrap();
        assert_eq!(pair.retired(Runner, &before, &after), Some(Ordering::Less));
        let held: Node = serde_json::from_value(json!({"resume":{"$piece":"first-copy"}})).unwrap();
        assert!(pair.retired(Runner, &before, &held).is_none());
        engine["pieces"]["second-copy"]["marks"] = json!({"historic":true});
        let changed: Node = serde_json::from_value(engine).unwrap();
        assert!(pair.retired(Runner, &changed, &after).is_none());
    }
}
