//! A draw earns a window. Its cards can be moved before their owner's
//! other reactions, and a swap transfers the draw to the incoming card.
//! The journal is optional and never determines membership (CR 8.4).
use super::{Game, Piece, ReactionGroup, Result, Uid};
use crate::{
    Effect, Event, EventRef, Location, Occurrence, Side,
    Side::{Corp, Runner},
    Source, cards, definition, runner,
    triggers::CorpInstruction,
};
use serde::{Deserialize, Serialize};
use std::ops::Range;

#[cfg(test)]
mod tests;

/// Cards occupy the hand buffer during reactions. A draw issues an exact
/// contiguous block of fresh handles. Every later entrance gets a new
/// handle. A substitution joins this set only until that copy departs.
/// Preserve both old field names in the flat checkpoint.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct DrawBatch {
    #[serde(
        default,
        rename = "draw_batch",
        skip_serializing_if = "Option::is_none"
    )]
    issued: Option<Range<u64>>,
    #[serde(
        default,
        rename = "draw_replacements",
        skip_serializing_if = "Vec::is_empty"
    )]
    substitutions: Vec<Uid>,
}

impl DrawBatch {
    pub(crate) fn issued(first: u64, count: usize) -> Self {
        Self {
            issued: Some(first..first.saturating_add(count as u64)),
            substitutions: Vec::new(),
        }
    }

    pub(crate) fn contains(&self, card: &Piece) -> bool {
        self.issued.as_ref().is_some_and(|span| {
            span.contains(&card.handle) || self.substitutions.contains(&card.uid)
        })
    }

    fn change(&mut self, old: Source, new: Option<Uid>) {
        if let Some(slot) = self.substitutions.iter().position(|uid| *uid == old.uid) {
            if let Some(uid) = new {
                self.substitutions[slot] = uid;
            } else {
                self.substitutions.remove(slot);
            }
        } else if let Some(uid) = new
            && self
                .issued
                .as_ref()
                .is_some_and(|span| span.contains(&old.handle))
        {
            self.substitutions.push(uid);
        }
    }
}

/// Per-card triggers follow one member of the draw. A batch trigger such
/// as Daily Business Show has no individual subject to transfer.
pub(crate) fn subject_owner(event: Event) -> Option<Side> {
    match event {
        Event::CorpCardDrawn | Event::BasicCorpCardDrawn => Some(Corp),
        Event::RunnerCardDrawn => Some(Runner),
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum Request {
    One(Side),
    BasicCorp,
    ThenBottom(Uid),
    Together,
}

impl Request {
    fn first(self, active: Side) -> Side {
        match self {
            Self::One(seat) => seat,
            Self::BasicCorp => Corp,
            Self::ThenBottom(_) => Runner,
            Self::Together => active,
        }
    }

    fn bottom(self) -> Option<Uid> {
        match self {
            Self::ThenBottom(uid) => Some(uid),
            _ => None,
        }
    }
}

/// This slice exists only between issuing the two draws and collecting
/// their observers. Nothing can move until collection is complete.
/// Only fresh handles and explicit subjects cross a reaction boundary.
struct Dealt {
    seat: Side,
    first: u64,
    slots: Range<usize>,
    parent: Option<EventRef>,
}

impl Dealt {
    fn cards<'a>(&self, g: &'a Game) -> &'a [Piece] {
        &g.player(self.seat).hand[self.slots.clone()]
    }
}

impl Game {
    pub fn draw(&mut self, seat: Side, count: usize) -> Result<()> {
        self.prepare_draw(Request::One(seat), count)
    }

    pub(crate) fn draw_together(&mut self, count: usize) -> Result<()> {
        self.prepare_draw(Request::Together, count)
    }

    pub(crate) fn draw_then_bottom(&mut self, source: Uid, count: usize) -> Result<()> {
        self.prepare_draw(Request::ThenBottom(source), count)
    }

    pub(crate) fn basic_corp_draw(&mut self) -> Result<()> {
        self.commit_draw(Request::BasicCorp, 1)
    }

    pub(crate) fn finish_filtered_draw(&mut self, count: usize, shared: bool) -> Result<()> {
        let request = if shared {
            Request::Together
        } else {
            self.runner_state
                .bottom_after_draw
                .take()
                .map_or(Request::One(Runner), Request::ThenBottom)
        };
        self.commit_draw(request, count)
    }

    /// Keep the count even while no limiter is active. Rezzing a card
    /// between draws does not reset a per-turn allowance.
    pub(crate) fn runner_draw_limit(&self) -> usize {
        if self.runner_state.turn_effects.draw_blocked {
            return 0;
        }
        if self.active != Side::Runner {
            return usize::MAX;
        }
        self.corp_sources()
            .filter_map(|p| definition(p.id))
            .flat_map(|d| d.modifiers)
            .filter_map(|m| match *m {
                cards::Modifier::RunnerDrawLimit(cap) => Some(usize::from(
                    u16::from(cap).saturating_sub(self.runner_state.this_turn.drawn),
                )),
                _ => None,
            })
            .min()
            .unwrap_or(usize::MAX)
    }

    pub(crate) fn first_draw_filter(&self) -> Option<Uid> {
        runner::active(self)
            .find(|p| {
                definition(p.id)
                    .is_some_and(|d| d.modifiers.contains(&cards::Modifier::FilterFirstDraw))
            })
            .map(|p| p.uid)
    }

    fn prepare_draw(&mut self, request: Request, count: usize) -> Result<()> {
        let shared = matches!(request, Request::Together);
        if !shared && request.first(self.active) == Corp {
            return self.commit_draw(request, count);
        }
        if self.runner_draw_limit() == 0 {
            return if shared {
                self.draw(Side::Corp, count)
            } else {
                Ok(())
            };
        }
        if self.serial > 0
            && count > 0
            && self.runner_state.this_turn.draw_turn.replace(self.serial) != Some(self.serial)
            && !self.runner.deck.is_empty()
            && let Some(source) = self.first_draw_filter()
        {
            let n = u16::try_from(count).map_err(|_| "Draw limit")?;
            let effect = if shared {
                Effect::BottomBeforeSharedDraw(n)
            } else {
                Effect::BottomBeforeDraw(n)
            };
            let seen = self.runner.deck.iter().take(count + 1).map(|p| p.id);
            self.looks[Runner as usize].extend(seen.clone().map(|id| (Runner, id)));
            if self.activity.is_some() {
                self.record_interruption(
                    source,
                    crate::Occurrence::Look {
                        side: Runner,
                        deck: Runner,
                        ids: seen.collect(),
                        public_count: false,
                        revealed: false,
                    },
                );
                if self
                    .queue
                    .origin()
                    .is_some_and(|o| o.cause == crate::Cause::Rule(crate::Rule::Action))
                {
                    self.record_occurrence(crate::Occurrence::BottomDrawPending { side: Runner });
                }
            }
            // Only an interrupting filter needs to save the after-draw
            // instruction. A different draw cannot claim this continuation.
            self.runner_state.bottom_after_draw = request.bottom();
            return self.ask(Runner, Runner, source, effect);
        }
        self.commit_draw(request, count)
    }

    fn first_draw_bonus(&self, count: usize) -> usize {
        if self.serial == 0 || count == 0 || self.this_turn.drew_corp {
            return 0;
        }
        self.corp_sources()
            .filter(|p| {
                definition(p.id)
                    .is_some_and(|d| d.modifiers.contains(&cards::Modifier::ExtraFirstCorpDraw))
            })
            .count()
    }

    /// Preflight both draws before either moves a card (CR 8.4.4).
    /// Issue handles in active-player order. Match all observers against
    /// the completed draw, then queue the two seats exactly once.
    fn commit_draw(&mut self, request: Request, count: usize) -> Result<()> {
        let shared = matches!(request, Request::Together);
        let first = request.first(self.active);
        let extra = if shared || first == Corp {
            self.first_draw_bonus(count)
        } else {
            0
        };
        let required = count.saturating_add(extra);
        if (first == Corp || shared) && self.corp.deck.len() < required {
            self.exhausted(required);
            return Ok(());
        }
        let mut issue = |seat| self.issue_draw(seat, if seat == Corp { required } else { count });
        let initial = issue(first);
        let other = shared.then(|| issue(first.other()));
        let mut group = ReactionGroup::default();
        for draw in std::iter::once(initial).chain(other) {
            if draw.slots.is_empty() || self.serial == 0 {
                continue;
            }
            self.during_event(draw.parent, |g| {
                g.capture_draw(draw, request, extra > 0, &mut group)
            })?;
        }
        group.queue(
            self,
            if first == Corp {
                Event::CorpCardDrawn
            } else {
                Event::RunnerCardDrawn
            },
        )
    }

    fn issue_draw(&mut self, seat: Side, count: usize) -> Dealt {
        let mut n = count.min(self.player(seat).deck.len());
        // Opening hands and mulligans precede the first turn. They cannot
        // consume an allowance that applies during a player's turn.
        if seat == Side::Runner && self.serial > 0 {
            n = n.min(self.runner_draw_limit());
        }
        let next = self.next_handle;
        self.next_handle += n as u64;
        // A draw advances a known stack prefix. Other deck mutations
        // invalidate it. Both end references before issuing new handles.
        for index in 0..n {
            let card = Source::from(&self.player(seat).deck[index]);
            self.left_pile(card, &Location::Deck);
        }
        if seat == Side::Runner && n > 0 {
            self.runner_state.stack.drew(n);
        }
        // Capture the actual draw after filters and draw limits, before
        // any reaction can draw another card or move one of this batch.
        let p = self.player_mut(seat);
        let mut draw = Dealt {
            seat,
            first: next,
            slots: p.hand.len()..p.hand.len() + n,
            parent: None,
        };
        for (i, mut piece) in p.deck.drain(..n).enumerate() {
            piece.handle = next + i as u64;
            p.hand.push(piece);
        }
        if n > 0 {
            self.disclose();
        }
        // An access reaction can draw the card being accessed out of R&D.
        // Close only that access, after its draw observers resolve. Cards
        // drawn from earlier positions must not consume another access.
        if seat == Side::Corp
            && let Some(uid) = self.accessed_card()
            && draw.cards(self).iter().any(|p| p.uid == uid)
        {
            self.defer_access_end(uid);
        }
        if n > 0 && self.activity.is_some() {
            let cards = draw.cards(self).iter().map(Source::from).collect();
            draw.parent = self.record_occurrence(Occurrence::Draw { side: seat, cards });
        }
        self.resolved_by(draw.parent);
        draw
    }

    /// A settled basic draw consumes the allowance even in an authored
    /// position. Earlier proposals, reward claims and limits are distinct.
    pub(crate) fn note_basic_runner_draw(&mut self, total: u8) {
        let turn = &mut self.runner_state.this_turn;
        turn.basic_draws = total;
        turn.drew = Some(self.serial);
    }

    /// Count actual cards only. Return whether this was the player's
    /// first nonempty draw this turn. Never replay income or movement
    /// when supplying just these facts in an authored position.
    pub(crate) fn note_draw(&mut self, seat: Side, count: usize) -> bool {
        debug_assert!(count > 0);
        match seat {
            Corp => !std::mem::replace(&mut self.this_turn.drew_corp, true),
            Runner => {
                let turn = &mut self.runner_state.this_turn;
                turn.drawn = turn
                    .drawn
                    .saturating_add(u16::try_from(count).unwrap_or(u16::MAX));
                turn.draw_turn = Some(self.serial);
                turn.first_draw_resolved.replace(self.serial) != Some(self.serial)
            }
        }
    }

    fn capture_draw(
        &mut self,
        draw: Dealt,
        request: Request,
        extra: bool,
        group: &mut ReactionGroup,
    ) -> Result<()> {
        let Dealt {
            seat,
            first,
            parent,
            ..
        } = draw;
        let count = draw.slots.len();
        let first_draw = self.note_draw(seat, count);
        let event = match seat {
            Corp => {
                self.observed.corp_draws = self.observed.corp_draws.saturating_add(count as u64);
                if extra {
                    self.this_turn.draw_batch = DrawBatch::issued(first, count);
                    let event = Event::FirstCorpDraw;
                    group.corp.extend(
                        self.rezzed_root_observers(event)
                            .map(|p| CorpInstruction::new(p.uid, event).on_event(parent)),
                    );
                }
                if !first_draw
                    && let Some(current) = self.current(Runner)
                    && let Some(mut observer) =
                        runner::Trigger::new(self, current, Event::FurtherCorpDraw, None)
                {
                    observer.parent = parent;
                    group.runner.push(observer);
                }
                Event::CorpCardDrawn
            }
            Runner => {
                if let Some(source) = request.bottom() {
                    let pick = cards::selection::RunnerPile::BottomDrawn {
                        first,
                        count: count.try_into().map_err(|_| "Draw limit")?,
                    };
                    self.effects(Runner, source, &[Effect::RunnerPile(pick)])?;
                }
                if first_draw {
                    let event = Event::FirstRunnerDraw;
                    if self.matches_trigger(&self.corp.identity, event) {
                        self.corp.identity.used = Some(self.serial);
                        group.corp.push(
                            CorpInstruction::new(self.corp.identity.uid, event).on_event(parent),
                        );
                    }
                    group.corp.extend(
                        self.corp
                            .scored
                            .iter()
                            .filter(|p| self.matches_trigger(p, event))
                            .map(|p| CorpInstruction::new(p.uid, event).on_event(parent)),
                    );
                }
                Event::RunnerCardDrawn
            }
        };

        // Each matching installation earns its own instruction per card.
        // Costs and legal destinations remain live until resolution.
        let drawn = draw.cards(self);
        for root in self.rezzed_root_observers(event) {
            for card in drawn {
                if let Some(instruction) = self.instruction_on(root, event, card) {
                    group.corp.push(instruction.for_target(card.uid, parent));
                }
            }
        }
        let basic = matches!(request, Request::BasicCorp).then_some(Event::BasicCorpCardDrawn);
        for event in std::iter::once(event).chain(basic) {
            for source in runner::active(self).filter(|p| self.matches_trigger(p, event)) {
                for card in drawn {
                    if let Some(mut observer) =
                        runner::Trigger::new(self, source, event, Some(card.uid))
                    {
                        observer.parent = parent;
                        group.runner.push(observer);
                    }
                }
            }
        }
        Ok(())
    }

    /// CR 8.4.3. Only an explicit swap transfers a draw to another
    /// card. Reentry through an ordinary move never revives a draw.
    pub(super) fn leave_draw(&mut self, card: Source) {
        self.change_draw(card, None);
    }

    fn change_draw(&mut self, card: Source, new: Option<Uid>) {
        let owner = card.print.card().side;
        if owner == Corp {
            self.this_turn.draw_batch.change(card, new);
        }
        self.queue.change_draw(owner, card.uid, new);
    }

    pub(crate) fn draw_substitutes(&self, source: Uid, uid: Uid) -> impl Iterator<Item = Uid> {
        self.corp
            .hand
            .iter()
            .find(|p| p.uid == uid)
            .filter(|_| {
                self.corp.clicks > 0
                    && self
                        .piece(source)
                        .is_some_and(|p| self.matches_trigger(p, Event::CorpCardDrawn))
            })
            .into_iter()
            .flat_map(|drawn| {
                self.corp
                    .discard
                    .iter()
                    .filter(move |p| p.id.card().kind == drawn.id.card().kind)
                    .map(|p| p.uid)
            })
    }

    pub(crate) fn swap_drawn(&mut self, source: Uid, uid: Uid, other: Uid) -> Result<()> {
        if !self
            .draw_substitutes(source, uid)
            .any(|candidate| candidate == other)
        {
            return Err("Missing draw substitute");
        }
        self.lose_clicks(Corp, 1)?;
        let serial = self.serial;
        self.piece_mut(source).ok_or("Missing source")?.used = Some(serial);
        let card = self
            .corp
            .hand
            .iter()
            .find(|p| p.uid == uid)
            .ok_or("Missing draw")?;
        // Transfer while the old member still exists. Its ordinary
        // extraction then finds no pending references to retire.
        self.change_draw(card.into(), Some(other));
        let mut drawn = self.take(uid)?;
        let mut replacement = self.take(other)?;
        self.reveal_group(Corp, vec![drawn.id, replacement.id], None, false);
        self.rotate(&mut drawn);
        drawn.faceup = false;
        self.corp.discard.push(drawn);
        self.rotate(&mut replacement);
        replacement.faceup = false;
        self.corp.hand.push(replacement);
        Ok(())
    }
}
