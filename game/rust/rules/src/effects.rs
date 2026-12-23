//! Typed instructions and resumable choices. Store the remaining work, not
//! a Rust return address, a function pointer, or the order of a registry.
use super::*;
use Side::{Corp, Runner};
mod grip;
pub(crate) mod inspect;
pub(crate) mod order;
mod picks;
pub(crate) mod pile;
pub(crate) mod prediction;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Task {
    OpenFirstTurn,
    BeginDiscard,
    ResolveInterface(Box<crate::run::interface::Payment>),
    CloseAccess(Uid),
    ShuffleHeld(Vec<Piece>),
    ChooseHeldInstall {
        source: Uid,
        discount: i16,
        cards: Vec<Piece>,
    },
    StartHeldInstall(Piece),
    DiscardUninstalled(Vec<Uid>),
    ProtectRig(Box<runner::protect::Batch>),
    EncounterAbility(Uid),
    RemoveArchiveCopies(Uid),
    ResumeScore {
        agenda: Uid,
        origin: Option<String>,
        first: bool,
        waited: bool,
    },
    /// Cards revealed from the stack but held outside the grip while
    /// trash reactions finish. A draw or shuffle cannot find them.
    ToGripAfterTrash {
        source: Uid,
        credits: i16,
        cards: Vec<Piece>,
    },
    RunnerPlayed(Uid),
    Expose(Uid),
    DerezReaction(Uid),
    DrawForMoved(Vec<(Uid, bool)>),
    PayTrade {
        source: Uid,
        index: usize,
    },
    Prevent(Box<prevention::Pending>),
    TraceBids {
        source: Uid,
        bid: cards::trace::Bid,
    },
    Scheduled(crate::triggers::Schedule),
    EndActionPhase(Side),
    FinishPlay {
        owner: Side,
        source: Uid,
        #[serde(default, skip_serializing_if = "crate::is_default")]
        remove_after: bool,
    },
    RunnerTriggers(Vec<runner::Trigger>),
    Triggers {
        event: Event,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subject: Option<Uid>,
        sources: Vec<Uid>,
        /// Only present when the visible order choices omit deferred sources.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        offered: Option<Box<[Uid]>>,
        /// A score window combines the intrinsic effect and observers.
        /// Preserve which rule matched before any sibling changes the board.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        observers: Vec<(Uid, Event)>,
    },
    BreakExcept {
        source: Uid,
        ice: Uid,
        except: usize,
    },
    PowerTrashAccess {
        source: Uid,
        target: Uid,
    },
    AbilityBalance {
        source: Uid,
        cost: i16,
    },
    BoostAfterPayment {
        source: Uid,
        amount: i16,
    },
    BoostAndBreak {
        source: Uid,
        from: Uid,
        ice: Option<Uid>,
        amount: i16,
    },
    RunnerAfter(runner::After),
    InstallFromTrash {
        source: Uid,
        candidates: Vec<Uid>,
        discount: i16,
    },
    DiscountedInstall {
        source: Uid,
        amount: i16,
    },
    PayPrintedSteal(Uid),
    DerezEnd,
    CompleteSteal(Uid),
    CompleteScore(Uid),
    AdvanceInstalled {
        uid: Uid,
        counters: i16,
    },
    /// Payment has settled. Keep the actual price through additional cost reactions.
    RevealPaid {
        source: Uid,
        paid: i16,
    },
    CompleteRez {
        source: Uid,
        cost: i16,
    },
    CheckJackOut,
    PayJackOut,
    ReportBreak {
        source: Uid,
        activations: usize,
        broken: u8,
        printed: u8,
    },
    ApproachCorp(Uid),
    CompleteJackOut,
    BeginBreach,
    ResumeArchive(Uid),
    OrderAfterTrash {
        source: Uid,
        remaining: Vec<Uid>,
    },
    FinishBreach,
    MandatoryDraw,
    OpeningDeck(Side),
    OpeningHand(Side),
    EndTurn,
    CheckMission,
    CorpAction,
    Apply {
        owner: Side,
        source: Uid,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subject: Option<Uid>,
        #[serde(skip_serializing_if = "Option::is_none")]
        event: Option<Event>,
        effect: Effect,
    },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Prompt {
    pub owner: Side,
    pub source: Uid,
    pub effect: Effect,
    /// The event that opened this question. An ordinary activation can
    /// have the very same instruction as a trigger on the same card.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<Event>,
    pub(crate) resume: Phase,
    priority: Side,
}

impl Prompt {
    /// A single public, mandatory target may skip review in Smart timing.
    /// Hidden choices, trash costs and optional targets retain their menus.
    pub(super) fn forced_target(&self, g: &Game) -> bool {
        if matches!(
            self.effect,
            Effect::RunnerPile(cards::selection::RunnerPile::TrashAsCost(_))
        ) {
            return !g.selected.is_empty();
        }
        if matches!(
            self.effect,
            Effect::Predict(cards::selection::Prediction::Expose(_))
        ) {
            return true;
        }
        if matches!(
            self.effect,
            Effect::OnPass {
                offer: cards::selection::Passing::FollowCopy,
                ..
            }
        ) {
            return true;
        }
        if self.effect == Effect::Aside(cards::selection::Aside::Pick) && !g.aside_second() {
            return true;
        }
        if matches!(
            self.effect,
            Effect::DiscardExcessGrip
                | Effect::StackFromGrip(_)
                | Effect::ReplaceBreach(
                    cards::selection::Instead::RestoreAndTrash(_)
                        | cards::selection::Instead::OrderHand
                )
        ) {
            return true;
        }
        if matches!(self.effect, Effect::RezPayment(_)) {
            return matches!(
                g.rez_cost(self.source),
                Some(cards::rez::Cost::DerezIce { .. })
            );
        }
        use cards::{CorpEffect, Orders, Selection};
        if let Effect::Corp(CorpEffect::Forfeit { .. }) = self.effect {
            // Review a loss, including a sole option, until the player
            // has begun to order a group and the last target is forced.
            return !g.selected.is_empty();
        }
        if let Effect::Corp(CorpEffect::SelectCards(Selection::Installed { .. })) = self.effect {
            return crate::corp_extra::selection::target(g, self.source)
                .is_some_and(|target| target.purpose != "trash");
        }
        matches!(
            self.effect,
            Effect::AdvancePrevious(_)
                | Effect::Corp(CorpEffect::SelectCards(
                    Selection::ChooseTransferDestination
                        | Selection::TrashProgramToExit
                        | Selection::ChooseFiringIce
                        | Selection::BottomUsedBreaker
                        | Selection::SwapWithRd {
                            chosen: Some(_),
                            ..
                        }
                        | Selection::ReturnInstalled
                        | Selection::BoostIce { .. }
                        | Selection::ExchangeIce(_)
                ))
                | Effect::Inspect(
                    cards::selection::Inspection::PlacePaid(_)
                        | cards::selection::Inspection::AdvanceThenName { .. }
                )
                | Effect::RehostTrojan
                | Effect::ChooseHost(_)
                | Effect::RunnerPile(
                    cards::selection::RunnerPile::RecoverOne
                        | cards::selection::RunnerPile::Recycle(_)
                        | cards::selection::RunnerPile::Expose
                        | cards::selection::RunnerPile::ExposeRoot
                        | cards::selection::RunnerPile::PredictExposure { .. }
                        | cards::selection::RunnerPile::DerezIce
                        | cards::selection::RunnerPile::AddPrimarySubtypes
                )
                | Effect::ToGrip(cards::selection::ToGrip::Installed {
                    optional: false,
                    ..
                })
                | Effect::Corp(
                    CorpEffect::Orders(
                        Orders::Recover(_)
                            | Orders::DisableProgram
                            | Orders::KeepHidden
                            | Orders::InstallFrom(_)
                            | Orders::Place(_)
                            | Orders::PlaceAnywhere(_)
                            | Orders::PlaceIndividually(_)
                            | Orders::MoveAllAdvancements
                            | Orders::PlaceOn { .. }
                            | Orders::Distribute(_)
                            | Orders::AdvanceLocal
                    ) | CorpEffect::SelectCards(
                        Selection::AdvanceRoot
                            | Selection::AdvanceProtectingIce
                            | Selection::ReturnTop
                    ) | CorpEffect::ToHq(cards::orders::Search::Recover)
                        | CorpEffect::ReturnToGrip(_)
                        | CorpEffect::ShuffleFromHand(_)
                        | CorpEffect::Batch(
                            cards::orders::Batch::RecycleArchives(_)
                                | cards::orders::Batch::RecoverFacedown(_)
                                | cards::orders::Batch::DerezIceForCost(_)
                        )
                        | CorpEffect::RepeatScore { optional: false }
                )
        )
    }
}

impl Game {
    /// A played event or operation stays public through every nested
    /// decision, including the entire run it initiates. It is not yet a
    /// valid target for a search or install from the discard pile.
    pub(crate) fn play_card(&mut self, card: Piece) -> Result<()> {
        self.resolve_play(card, None)
    }

    pub(crate) fn resolve_play(
        &mut self,
        card: Piece,
        archive: Option<cards::orders::ArchivePlay>,
    ) -> Result<()> {
        self.play_with_costs(card, archive, false)
    }

    fn play_with_costs(
        &mut self,
        mut card: Piece,
        archive: Option<cards::orders::ArchivePlay>,
        waive_additional: bool,
    ) -> Result<()> {
        let owner = card.id.card().side;
        let source = card.uid;
        let rule = definition(card.id).ok_or("Missing play instructions")?;
        let transaction = owner == Corp && card.id.card().has_subtype("transaction");
        if owner == Corp && card.id.card().has_subtype("double") {
            self.played_double = Some(self.serial);
        }
        let unblank =
            card.id.card().has_subtype("current") && self.identity_suppressor(Corp).is_some();
        if card.id.card().has_subtype("current") {
            self.announce_current(owner, source, archive.is_some())?;
        }
        card.faceup = true;
        let played = Source::from(&card);
        self.player_mut(owner).resolving.push(card);
        self.record_occurrence(Occurrence::Played(played));
        if owner == Runner {
            runner::after_first_event(self, source);
        }
        self.queue.push(Task::FinishPlay {
            owner,
            source,
            remove_after: archive.is_some() || rule.remove_after_play,
        });
        if let Some(terms) = archive {
            self.effects(owner, source, &[Effect::GainClicks(terms.refund)])?;
        }
        self.effects(owner, source, rule.play)?;
        self.trigger(source, Event::Played)?;
        if owner == Corp {
            self.foreign_corp_card(played.print)?;
        }
        if transaction {
            self.trigger_on(
                self.corp.identity.uid,
                Event::TransactionPlayed,
                Some(source),
            )?;
        }
        if owner == Corp
            && !std::mem::replace(&mut self.operation_played, true)
            && self.matches_trigger(&self.corp.identity, Event::FirstOperation)
        {
            self.trigger(self.corp.identity.uid, Event::FirstOperation)?;
        }
        if owner == Runner {
            if waive_additional || rule.pay_extra.is_empty() {
                runner::played(self, source)?;
            } else {
                self.queue.push(Task::RunnerPlayed(source));
            }
        }
        if unblank && let Some(limit) = self.restored_limit() {
            self.effects(Corp, self.corp.identity.uid, &[Effect::KeepRemotes(limit)])?;
        }
        // Last queued, first resolved. Reactions to a cost can suspend the
        // play, and fatal damage cancels it before any benefits are granted.
        if waive_additional {
            Ok(())
        } else {
            self.effects(owner, source, rule.pay_extra)
        }
    }

    pub fn effects(&mut self, owner: Side, source: Uid, effects: &[Effect]) -> Result<()> {
        self.enqueue(owner, source, None, effects);
        Ok(())
    }
    pub(crate) fn enqueue(
        &mut self,
        owner: Side,
        source: Uid,
        event: Option<Event>,
        effects: &[Effect],
    ) {
        let card = self
            .activity
            .as_ref()
            .and_then(|_| self.piece(source))
            .map(Source::from);
        self.queue.extend_card(
            card,
            false,
            effects.iter().rev().map(|&effect| Task::Apply {
                owner,
                source,
                subject: None,
                event,
                effect,
            }),
        );
    }
    /// A charge and a printed placement both check the card after adding
    /// counters. A single placement opens at most one reaction window.
    pub(crate) fn add_power(&mut self, uid: Uid, amount: i16) -> Result<()> {
        if amount < 0 {
            return Err("Invalid power placement");
        }
        let card = self.piece_mut(uid).ok_or("Missing power target")?;
        card.power = card
            .power
            .checked_add(amount)
            .ok_or("Power counter limit")?;
        let (source, remaining) = (Source::from(&*card), card.power);
        self.record_counter(source, CounterKind::Power, amount, remaining);
        if amount > 0
            && self
                .piece(uid)
                .is_some_and(|p| self.matches_trigger(p, Event::PowerAdded))
        {
            self.trigger(uid, Event::PowerAdded)?;
        }
        Ok(())
    }

    pub fn trigger(&mut self, source: Uid, event: Event) -> Result<()> {
        self.trigger_on(source, event, None)
    }

    /// Capture the physical subject before any sibling ability moves it.
    /// Every instruction in the trigger resolves in declaration order.
    pub(crate) fn trigger_on(
        &mut self,
        source: Uid,
        event: Event,
        subject: Option<Uid>,
    ) -> Result<()> {
        if self.suppressed(source) {
            return Ok(());
        }
        let id = self.piece(source).ok_or("Missing trigger source")?.id;
        let print = subject.and_then(|uid| self.piece(uid)).map(|p| p.id);
        let card = self
            .activity
            .as_ref()
            .and_then(|_| self.piece(source))
            .map(Source::from);
        self.queue.extend_card(
            card,
            event != Event::Emptied,
            cards::effects_on(id, event, subject, print)
                .rev()
                .map(|effect| Task::Apply {
                    owner: id.card().side,
                    source,
                    subject,
                    event: Some(event),
                    effect,
                }),
        );
        Ok(())
    }
    /// One removal is one reaction, irrespective of the number of tags.
    pub(crate) fn remove_tags_by(&mut self, owner: Side, n: u8) -> Result<()> {
        let removed = n.min(self.runner.tags);
        self.runner.tags -= removed;
        if removed > 0 {
            self.record_occurrence(Occurrence::Tags {
                by: owner,
                delta: -i16::from(removed),
            });
        }
        if removed > 0 && !std::mem::replace(&mut self.removed_tag, true) {
            self.trigger(self.corp.identity.uid, Event::FirstTagRemoved)?;
        }
        if removed > 0 && owner == Runner {
            self.tag_escaped(Event::RunnerRemovedTag)?;
        }
        Ok(())
    }

    fn tag_protection(&self) -> (bool, bool) {
        let Some(r) = self.run.as_ref().filter(|r| r.phase != run::Window::RunEnd) else {
            return (false, false);
        };
        let first = !r.tag_attempted
            && runner::bonuses(self).any(|m| m == cards::Modifier::PreventFirstTagEachRun);
        let all = r.source.is_some_and(|uid| {
            self.rig.iter().any(|p| {
                p.uid == uid
                    && p.faceup
                    && definition(p.id).is_some_and(|d| {
                        d.modifiers.contains(&cards::Modifier::PreventTagsOnOwnRun)
                    })
            })
        });
        (first, all)
    }

    pub fn cannot_pay_tag(&self) -> bool {
        let (first, all) = self.tag_protection();
        first || all
    }

    pub fn tag(&mut self, n: u8) -> Result<()> {
        if n == 0 {
            return Ok(());
        }
        let (first, all) = self.tag_protection();
        if first {
            self.run.as_mut().ok_or("Missing run")?.tag_attempted = true;
        }
        let shield = self
            .runner_state
            .tag_shield
            .take()
            .filter(|&(turn, _)| self.serial.saturating_sub(turn) <= 1)
            .map_or(0, |(_, count)| count);
        let remaining = if all {
            0
        } else {
            n.saturating_sub(shield).saturating_sub(u8::from(first))
        };
        if remaining > 0 && runner::active(self).any(|p| self.matches_trigger(p, Event::BeforeTag))
        {
            self.runner_state.tag_windows.push((n, remaining));
            self.effects(Runner, self.runner.identity.uid, &[Effect::FinishTags])?;
            return runner::notify(self, Event::BeforeTag);
        }
        self.finish_tags(n, remaining)
    }

    // Avoiding a batch of tags and voluntarily removing one or more tags
    // count toward the same once-per-turn opportunity.
    fn tag_escaped(&mut self, event: Event) -> Result<()> {
        let first = self.runner_state.tag_escape.replace(self.serial) != Some(self.serial);
        let events = [Some(event), first.then_some(Event::FirstTagEscape)];
        if self.active == Corp {
            runner::observe(self, &events)?;
        }
        self.trigger_rezzed_roots(event)?;
        if self.active == Runner {
            runner::observe(self, &events)?;
        }
        Ok(())
    }

    fn finish_tags(&mut self, n: u8, remaining: u8) -> Result<()> {
        if remaining > 0 {
            self.unpreventable_tag(remaining)?;
        }
        if remaining < n {
            self.tag_escaped(Event::TagAvoided)?;
        }
        Ok(())
    }

    pub(crate) fn unpreventable_tag(&mut self, n: u8) -> Result<()> {
        let was_untagged = self.runner.tags == 0;
        self.runner.tags = self.runner.tags.checked_add(n).ok_or("Tag limit")?;
        if n > 0 {
            self.record_occurrence(Occurrence::Tags {
                by: Runner,
                delta: i16::from(n),
            });
            let events = [
                Some(Event::RunnerTagged),
                was_untagged.then_some(Event::TaggedFromZero),
            ];
            if self.active == Corp {
                runner::observe(self, &events)?;
            }
            self.trigger_rezzed_roots(Event::RunnerTagged)?;
            if self.active == Runner {
                runner::observe(self, &events)?;
            }
        }
        if let Some(m) = &mut self.mission {
            m.tag(n);
            self.defer_mission();
        }
        if n > 0
            && let Some(run) = &mut self.run
        {
            // A new tag changes the paid responses available before encounter.
            run.approach_pass = None;
            run.passed_tag = false;
            run.passed_removal = false;
        }
        if n != 0 && !std::mem::replace(&mut self.received_tag, true) {
            self.trigger(self.corp.identity.uid, Event::FirstTag)?;
        }
        Ok(())
    }
    pub(crate) fn settle(&mut self) -> Result<()> {
        for _ in 0..1024 {
            // An empty remote is destroyed before a triggered effect can
            // offer it as a target. Replacement trash and install are atomic.
            self.servers
                .retain(|s| !s.root.is_empty() || !s.ice.is_empty() || run::central(&s.id));
            if self.runner_point_tax.is_some() {
                self.refresh_runner_points()?;
                if self.has_winning_score(Runner) {
                    self.win(Runner, "points");
                }
            }
            if std::mem::take(&mut self.runner_state.recheck_corp_score)
                && self.has_winning_score(Corp)
            {
                self.win(Corp, "points");
            }
            if self.winner.is_some()
                || self.funding.is_some()
                || self.prevention.is_some()
                || self.prompt.is_some()
                || self.runner_pending.is_some()
                || matches!(self.phase, Phase::Replace | Phase::RaidPayout)
            {
                return Ok(());
            }
            if self.settle_heap()? {
                return Ok(());
            }
            let running = matches!(self.queue.last(), Some(Task::FinishPlay {source,..})
                if self.run.as_ref().is_some_and(|r| r.source==Some(*source)));
            let suspended = self
                .run
                .as_ref()
                .is_some_and(|r| r.waiting_on_access(self.queue.len()));
            if !running
                && !suspended
                && let Some(task) = self.queue.pop()
            {
                match task {
                    // The matching trigger list was exhausted or invalidated.
                    Task::Scheduled(_) => (),
                    Task::RunnerPlayed(source) => runner::played(self, source)?,
                    Task::Expose(uid) => self.expose(uid)?,
                    Task::DrawForMoved(cards) => {
                        let mut count = 0;
                        let mut double = false;
                        for (uid, bonus) in cards {
                            if !self.rig.iter().any(|p| p.uid == uid) {
                                count += 1;
                                double |= bonus;
                            }
                        }
                        self.draw(Runner, if double { count * 2 } else { count })?;
                    }
                    Task::DerezReaction(uid) => runner::derezzed(self, uid, true)?,
                    Task::PayTrade { source, index } => {
                        if self.rig.iter().any(|p| p.uid == source && p.faceup) {
                            runner::resolve_paid(self, source, index)?;
                        }
                    }
                    Task::ToGripAfterTrash {
                        source,
                        credits,
                        cards,
                    } => {
                        self.card_gain(source, Runner, credits)?;
                        for mut card in cards {
                            self.rotate(&mut card);
                            self.runner.hand.push(card);
                        }
                    }
                    Task::Prevent(pending) => self.continue_prevention(*pending)?,
                    Task::EndActionPhase(owner) => {
                        if owner == self.active && self.phase == Phase::Response {
                            self.player_mut(owner).clicks = 0;
                            self.discard_step()?;
                        }
                    }
                    Task::FinishPlay {
                        owner,
                        source,
                        remove_after,
                    } => {
                        let current = self.current(owner).is_some_and(|p| p.uid == source)
                            || self.lockdown().is_some_and(|p| p.uid == source);
                        let player = self.player_mut(owner);
                        let terminal = if !current
                            && let Some(i) = player.resolving.iter().position(|p| p.uid == source)
                        {
                            let mut card = player.resolving.remove(i);
                            card.credits = 0;
                            card.credit_spent = 0;
                            card.power = 0;
                            // Terminal ends the entire action phase after the
                            // operation and all of its choices have resolved.
                            let terminal = card.id.card().has_subtype("terminal");
                            if remove_after {
                                player.removed.push(card);
                            } else {
                                self.discard_card(card);
                            }
                            if owner == Corp && !remove_after {
                                runner::notify_on(self, Event::DiscardedOperation, Some(source))?;
                            }
                            // Completing an event trashes it from the resolving
                            // zone, distinct from a grip or stack trash.
                            if owner == Runner && !remove_after && !self.runner_state.event_trashed
                            {
                                self.runner_state.event_trashed = true;
                                runner::notify(self, Event::FirstEventTrashed)?;
                            }
                            terminal
                        } else {
                            // An operation may have moved itself during its effect.
                            self.piece(source)
                                .is_some_and(|p| p.id.card().has_subtype("terminal"))
                        };
                        // Announcement and completion are different windows. Finish the
                        // operation (including discard) before its completion reactions.
                        // A reaction may suspend before a terminal ends the phase.
                        if terminal {
                            self.queue.push(Task::EndActionPhase(owner));
                        }
                        if owner == Corp {
                            self.operation_window = true;
                            self.trigger_on(
                                self.corp.identity.uid,
                                Event::OperationOrExpend,
                                Some(source),
                            )?;
                        }
                    }
                    Task::ResumeScore {
                        agenda,
                        origin,
                        first,
                        waited,
                    } => {
                        let site =
                            origin.and_then(|id| self.servers.iter().position(|s| s.id == id));
                        runner::notify_on(self, Event::Scored, Some(agenda))?;
                        crate::corp_extra::score_reactions(self, agenda, site, first, waited)?;
                    }
                    Task::RemoveArchiveCopies(target) => {
                        if let Some(p) = self
                            .piece(target)
                            .filter(|p| self.installed().any(|q| q.uid == p.uid))
                        {
                            let print = p.id;
                            if !p.faceup && !p.rezzed {
                                self.reveal_by_corp(print);
                            }
                            let copies: Vec<_> = self
                                .corp
                                .discard
                                .iter()
                                .filter(|p| p.id == print)
                                .map(|p| p.uid)
                                .collect();
                            for uid in copies {
                                let p = self.take(uid)?;
                                self.corp.removed.push(p);
                            }
                        }
                    }
                    Task::EncounterAbility(ice) => {
                        if self
                            .run
                            .as_ref()
                            .is_some_and(|r| r.ice == Some(ice) && !r.encounter_prevented)
                            && self.piece(ice).is_some_and(|p| p.rezzed)
                        {
                            self.trigger(ice, Event::Encountered)?;
                        }
                    }
                    Task::InstallFromTrash {
                        source,
                        candidates,
                        discount,
                    } => {
                        runner::install_from_trash(self, source, candidates, discount)?;
                    }
                    Task::DiscountedInstall { source, amount } => {
                        runner::discount(self, source, amount)?
                    }
                    Task::CloseAccess(uid) => {
                        if self.accessed_card() == Some(uid) {
                            crate::run::finish_access(self, uid)?;
                        }
                    }
                    Task::PowerTrashAccess { source, target } => {
                        self.spend_power(source, 1)?;
                        crate::run::trash_after_payment(self, target)?;
                    }
                    Task::BreakExcept {
                        source,
                        ice,
                        except,
                    } => self.break_except(source, ice, except)?,
                    Task::AbilityBalance { source, cost } => {
                        crate::pay::ability_balance(self, source, cost)?
                    }
                    Task::BoostAndBreak {
                        source,
                        from,
                        ice,
                        amount,
                    } => self.combined_boost(source, from, ice, amount)?,
                    Task::BoostAfterPayment { source, amount } => {
                        crate::run::boost(self, source, amount)
                    }
                    Task::RunnerAfter(next) => runner::after(self, next)?,
                    Task::RunnerTriggers(pending) => runner::triggers(self, pending)?,
                    Task::Triggers {
                        event,
                        subject,
                        sources,
                        observers,
                        ..
                    } => self.order_triggers_on(event, subject, sources, observers)?,
                    Task::TraceBids { source, bid } => crate::trace::offer(self, source, bid)?,
                    Task::CompleteScore(uid) => self.award(uid, Corp)?,
                    Task::AdvanceInstalled { uid, counters } => {
                        if self.installed().any(|p| p.uid == uid) {
                            self.place_advancement(uid, counters)?;
                        }
                    }
                    Task::PayPrintedSteal(uid) => run::pay_printed(self, uid)?,
                    Task::DerezEnd => self.finish_delayed_derez()?,
                    Task::CompleteSteal(uid) => run::complete_steal(self, uid)?,
                    Task::CompleteRez { source, cost } => self.rez(source, cost)?,
                    Task::RevealPaid { source, paid } => self.complete_rez(source, paid)?,
                    Task::CheckJackOut => run::check_jack_out(self)?,
                    Task::PayJackOut => run::complete_jack_out(self)?,
                    Task::ReportBreak {
                        source,
                        activations,
                        broken,
                        printed,
                    } => run::report_break(self, source, activations, broken, printed)?,
                    Task::ApproachCorp(ice) => run::approach_corp(self, ice)?,
                    Task::CompleteJackOut => run::finish(self)?,
                    Task::BeginBreach => run::begin_breach(self)?,
                    Task::ResumeArchive(uid) => run::archive_host::resume(self, uid)?,
                    Task::OrderAfterTrash { source, remaining } => {
                        order::resume_stack(self, source, &remaining)?
                    }
                    Task::FinishBreach => run::finish(self)?,
                    Task::OpenFirstTurn => {
                        self.prepare_starting_cards()?;
                        self.begin_turn(Corp)?;
                    }
                    Task::OpeningDeck(seat) => self.open_stack(seat)?,
                    Task::OpeningHand(seat) => {
                        self.draw(seat, self.opening_size(seat) - self.kept_opening(seat))?
                    }
                    Task::MandatoryDraw => {
                        self.start_rule(Rule::MandatoryDraw);
                        self.trigger_rezzed_roots(Event::AfterMandatoryDraw)?;
                        self.draw(Corp, 1)?;
                    }
                    Task::CheckMission => self.resolve_mission(),
                    Task::CorpAction => {
                        self.trigger_rezzed_roots(Event::CorpAction)?;
                        if self.matches_trigger(&self.corp.identity, Event::CorpAction) {
                            self.trigger(self.corp.identity.uid, Event::CorpAction)?;
                        }
                    }
                    Task::ChooseHeldInstall {
                        source,
                        discount,
                        cards,
                    } => runner::holding::released(self, source, discount, cards)?,
                    Task::StartHeldInstall(card) => runner::holding::start_chosen(self, card)?,
                    Task::DiscardUninstalled(ids) => {
                        for uid in ids {
                            if self.hosted.iter().any(|p| p.uid == uid && p.host.is_none()) {
                                self.trash(uid)?;
                            }
                        }
                    }
                    Task::ShuffleHeld(mut cards) => {
                        self.runner.deck.append(&mut cards);
                        self.shuffle(Runner);
                    }
                    Task::ResolveInterface(payment) => payment.finish(self)?,
                    Task::BeginDiscard => self.discard_step()?,
                    Task::ProtectRig(batch) => batch.offer(self)?,
                    Task::EndTurn => {
                        self.check_mission(Some(self.active));
                        self.check_puzzle_expiry();
                        self.end_raid_turn()?;
                        if self.winner.is_none() && self.phase != Phase::RaidPayout {
                            let next = if self.active == Side::Runner
                                && self.heist.is_none()
                                && self.runner_state.extra_turns > 0
                            {
                                self.runner_state.extra_turns -= 1;
                                Side::Runner
                            } else {
                                self.active.other()
                            };
                            self.begin_turn(next)?;
                        }
                    }
                    Task::Apply {
                        subject: Some(target),
                        effect: Effect::AdvanceSubject(count),
                        ..
                    } => {
                        if self.installed().any(|p| p.uid == target) {
                            self.place_advancement(target, count.into())?;
                        }
                    }
                    Task::Apply {
                        source,
                        subject: Some(program),
                        effect: Effect::Runner(trace7_cards::RunnerEffect::MoveInstalled),
                        ..
                    } => runner::hosting::offer(self, source, program, true)?,
                    Task::Apply {
                        source,
                        subject: Some(target),
                        effect: Effect::OptionalVirus(count),
                        ..
                    } => {
                        if self.rig.iter().any(|p| p.uid == target) {
                            runner::interrupt(
                                self,
                                runner::Pending::Virus {
                                    source,
                                    target,
                                    count,
                                },
                            )?;
                        }
                    }
                    Task::Apply {
                        owner,
                        source,
                        effect,
                        event,
                        ..
                    } => {
                        self.instruction(owner, source, effect)?;
                        if let Some(prompt) = &mut self.prompt
                            && prompt.source == source
                            && prompt.event.is_none()
                        {
                            prompt.event = event;
                        }
                    }
                }
                continue;
            }
            if resource::full_break(self, None)? {
                continue;
            }
            if runner::enforce_hosts(self)? {
                continue;
            }
            if runner::enforce_memory(self) {
                return Ok(());
            }
            if self.phase == Phase::Run && run::resume(self)? {
                continue;
            }
            if self.heist.is_some()
                && self.active == Runner
                && self.run.is_none()
                && matches!(self.phase, Phase::Action | Phase::Response)
            {
                self.raid_exit();
            }
            return Ok(());
        }
        Err("Too many effects in one decision")
    }
    pub fn ask(&mut self, side: Side, owner: Side, source: Uid, effect: Effect) -> Result<()> {
        if self.prompt.is_some() {
            return Err("Decision already pending");
        }
        self.prompt = Some(Prompt {
            owner,
            source,
            effect,
            event: None,
            resume: self.phase,
            priority: self.side,
        });
        self.side = side;
        self.phase = Phase::Choice;
        Ok(())
    }
    pub(crate) fn pay_targets(&self, kind: Kind) -> impl Iterator<Item = &Piece> {
        self.rig
            .iter()
            .filter(move |p| p.faceup && p.id.card().kind == kind)
    }

    fn eligible_previous(&self) -> impl Iterator<Item = &Piece> {
        self.servers
            .iter()
            .flat_map(|s| s.ice.iter().chain(&s.root))
            .chain(&self.rig)
            .filter(|p| p.installed != self.serial)
    }
    pub(crate) fn prompt_options(&self, out: &mut Vec<Action>) {
        let Some(prompt) = self.prompt else {
            return;
        };
        match prompt.effect {
            Effect::OfferRunSubtype(_) => {
                out.push(Action::Answer(false));
                out.extend(
                    (0..self.secondary_subtypes().len())
                        .map(|n| Action::Runner(runner::Choice::Amount(n as i16))),
                );
            }
            Effect::Predict(rule) => prediction::options(self, rule, out),
            Effect::OnPass { ice, offer } => run::at_pass::options(self, ice, offer, out),
            Effect::EncounterOffer => run::alternatives::options(self, prompt.source, out),
            Effect::DiscardExcessGrip | Effect::StackFromGrip(_) => out.extend(
                self.runner
                    .hand
                    .iter()
                    .filter(|p| !self.selected.contains(&p.uid))
                    .map(|p| Action::Select(p.uid)),
            ),
            Effect::RezPayment(cost) => self.rez_payments(prompt.source, cost, out),
            Effect::ToGrip(rule) => grip::options(self, rule, out),
            Effect::TrashProtectingIce(site) => {
                if let Some(server) = self.servers.get(site) {
                    out.extend(server.ice.iter().map(|p| Action::Select(p.uid)));
                }
            }
            Effect::RunnerPile(rule) => pile::options(self, rule, out),
            Effect::ChooseTags(rule) => {
                use cards::selection::TagOffer::*;
                let limit = match rule {
                    Remove(limit) | Amount(limit) => limit.min(self.runner.tags),
                    PayToRemove => self.removable_for_credits(prompt.source),
                    PayToAvoid(unit) => self.avoidable_for_credits(prompt.source, unit),
                };
                out.extend(
                    (0..=limit).map(|n| Action::Runner(runner::Choice::Amount(i16::from(n)))),
                );
            }
            Effect::Inspect(step) => inspect::options(self, step, out),
            Effect::KeepRemotes(_) => out.extend(self.remotes_to_keep().map(|(site, _)| {
                Action::CorpChoice(crate::corp_extra::orders::Choice::KeepRemote(
                    site.id.clone(),
                ))
            })),
            Effect::AdvanceForCredits { limit, .. } => out
                .extend((0..=limit).map(|n| Action::Runner(runner::Choice::Amount(i16::from(n))))),
            Effect::OfferOrderRd(_) => out.extend([Action::Answer(true), Action::Answer(false)]),
            Effect::ClaimAndTrash => {
                if let Some(p) = self.piece(prompt.source) {
                    out.extend((0..=p.credits).map(|n| Action::Runner(runner::Choice::Amount(n))));
                }
                out.push(Action::Answer(false));
            }
            Effect::PredictStack(_) => out.extend(
                pile::stack_predictions(self)
                    .iter()
                    .enumerate()
                    .map(|(i, _)| Action::Runner(runner::Choice::Amount(i as i16))),
            ),
            Effect::PredictExposure(_) => out.extend(
                pile::predictions(self)
                    .iter()
                    .enumerate()
                    .map(|(i, _)| Action::Runner(runner::Choice::Amount(i as i16))),
            ),
            Effect::ChooseReplacement => {
                if let Some(r) = &self.run {
                    out.extend(r.breach_choices.iter().copied().map(Action::Select));
                }
            }
            Effect::OfferReplacement(rule) => {
                run::replacement::installed::options(self, prompt.source, rule, out)
            }
            Effect::ReplaceBreach(rule) => run::replacement::options(self, rule, out),
            Effect::OrderRd { count, .. } => order::options(self, count, out),
            Effect::TrashThenOrderStack(n) | Effect::OrderStack(n) => {
                out.extend(
                    self.runner
                        .deck
                        .iter()
                        .take(usize::from(n))
                        .skip(self.selected.len())
                        .map(|p| Action::Select(p.uid)),
                );
            }
            Effect::Aside(step) => run::aside::options(self, step, out),
            Effect::RehostTrojan => out.extend(self.trojans().map(|p| Action::Select(p.uid))),
            Effect::ChooseHost(_) => out.extend(self.attacked_ice().map(|p| Action::Select(p.uid))),
            Effect::Psi(_) => {
                let max = crate::psi::limit(self).min(crate::psi::available(self, self.side));
                out.extend((0..=max).map(Action::Bid));
            }
            Effect::Trace(_) => {
                out.extend((0..=crate::trace::budget(self, self.side)).map(Action::Bid))
            }
            Effect::BottomBeforeDraw(n) | Effect::BottomBeforeSharedDraw(n) => {
                let mut cards = self
                    .runner
                    .deck
                    .iter()
                    .take(usize::from(n) + 1)
                    .collect::<Vec<_>>();
                cards.sort_by_key(|p| p.id.name());
                out.extend(cards.into_iter().map(|p| Action::Select(p.uid)));
            }
            Effect::RezFree => out.extend(self.free_rez_targets().map(Action::Select)),
            Effect::OptionalRezIce | Effect::SelectRezIce(_) => {
                out.extend(self.free_ice_targets().map(Action::Select));
                out.push(Action::Answer(false));
            }
            Effect::RequireRezIce(_) => {
                out.extend(self.free_ice_targets().map(Action::Select));
            }
            Effect::AdvancePrevious(_) => {
                out.extend(self.eligible_previous().map(|p| Action::Select(p.uid)))
            }
            Effect::TrashAsCost(kind) => {
                out.extend(self.pay_targets(kind).map(|p| Action::Select(p.uid)))
            }
            Effect::TrashProgramOrHardware => out.extend(
                self.installed_hardware_or_programs()
                    .map(|p| Action::Select(p.uid)),
            ),
            Effect::Order(_) => {
                out.extend(self.trigger_order().iter().copied().map(Action::Select))
            }
            Effect::Resolve(event) => self.card_options(prompt.source, event, out),
            Effect::GainOrDraw {
                both_if_tagged: true,
                ..
            } if self.is_tagged() => {
                out.extend([
                    Action::Answer(true),
                    Action::Answer(false),
                    Action::Both(true),
                    Action::Both(false),
                ]);
            }
            Effect::MoveAndTrashIce | Effect::MoveIceOutermost => {
                run::reroute::destinations(self, prompt.source, out)
            }
            Effect::Corp(effect) => corp_extra::options(self, prompt.source, effect, out),
            _ => out.extend([Action::Answer(true), Action::Answer(false)]),
        }
    }
    fn instruction(&mut self, owner: Side, source: Uid, effect: Effect) -> Result<()> {
        let missing = "Missing effect source";
        match effect {
            Effect::InstallReverse(reverse) => runner::install_reverse(self, source, reverse)?,
            Effect::TurnOver { reverse, attach_to } => {
                let host = attach_to.filter(|uid| self.ice_hosts().any(|p| p.uid == *uid));
                let Some(p) = self
                    .rig
                    .iter_mut()
                    .chain(self.servers.iter_mut().flat_map(|s| &mut s.ice))
                    .find(|p| p.uid == source)
                else {
                    return Ok(());
                };
                if let Some(uid) = host {
                    p.host = Some(uid);
                }
                p.id = reverse;
            }
            Effect::SetFace(face) => {
                self.piece_mut(source)
                    .ok_or("Missing double-sided card")?
                    .face = face
            }
            Effect::Gain(n) => self.card_gain(source, owner, n)?,
            Effect::RepayIncome(n) => {
                if let Some(i) = self
                    .runner_state
                    .action_income
                    .iter()
                    .position(|&uid| uid == source)
                {
                    self.runner_state.action_income.remove(i);
                    self.pay(owner, n.min(self.player(owner).credits))?;
                }
            }
            Effect::GainPrintedCost(uid) => {
                if let Some(cost) = self.piece(uid).and_then(|p| p.id.card().cost) {
                    self.card_gain(source, owner, cost)?;
                }
            }
            Effect::TrashExposedAsset(uid) => {
                if self.piece(uid).is_some_and(|p| {
                    p.runner_seen && matches!(p.id.card().kind, Kind::Asset | Kind::Upgrade)
                }) && self.installed().any(|p| p.uid == uid)
                {
                    self.trash_by(Runner, uid)?;
                }
            }
            Effect::RezOrTrash(cost) => self.ask(Corp, Corp, source, Effect::RezOrTrash(cost))?,
            Effect::KeepRemotes(_) => self.ask(Corp, Corp, source, effect)?,
            Effect::AdvanceForCredits { .. } => self.ask(Runner, owner, source, effect)?,
            Effect::GainFor(side, n) => self.card_gain(source, side, n)?,
            Effect::DrawFor(side, n) => self.draw(side, n.into())?,
            Effect::NetPerGrip => {
                self.damage_from(source, self.runner.hand.len(), cards::behavior::Damage::Net)?
            }
            Effect::RandomGripToBottomIfAble(count) => {
                if self.runner.hand.len() >= usize::from(count) {
                    self.return_random_grip(count)?;
                }
            }
            Effect::Breach { server, skip_root } => {
                run::breach_server(self, server.id(), skip_root)?
            }
            Effect::AdditionalBreach(server) => run::additional_breach(self, server.id())?,
            Effect::ScoreInstalled => {
                if self
                    .piece(source)
                    .is_some_and(|p| self.may_score_installed(p))
                {
                    self.award(source, Side::Corp)?;
                }
            }
            Effect::MarkUsed => {
                self.piece_mut(source).ok_or("Missing source")?.used = Some(self.serial);
            }
            Effect::GainPerTag => {
                self.card_gain(source, owner, i16::from(self.effective_tags()))?
            }
            Effect::RecoverSelf => {
                if self.player(owner).discard.iter().any(|p| p.uid == source)
                    && (owner == Corp || !self.heap_locked())
                {
                    let mut p = self.take(source)?;
                    if owner == Corp {
                        self.reveal_by_corp(p.id);
                    }
                    self.rotate(&mut p);
                    p.faceup = false;
                    self.player_mut(owner).hand.push(p);
                }
            }
            Effect::GainClicks(n) => self.gain_clicks(owner, n)?,
            Effect::Draw(n) => self.draw(owner, n.into())?,
            Effect::DrawPerAccess => {
                let n = self.run.as_ref().map_or(0, |run| run.index);
                self.draw(owner, n)?;
            }
            Effect::LookTop { pile, count } => {
                let deck = match pile {
                    Corp => &self.corp.deck,
                    Runner => &self.runner.deck,
                };
                self.looks[owner as usize]
                    .extend(deck.iter().take(count.into()).map(|p| (pile, p.id)));
            }
            Effect::DrawBottom => {
                if owner == Corp || self.runner_draw_limit() > 0 {
                    let deck = &mut self.player_mut(owner).deck;
                    if !deck.is_empty() {
                        deck.rotate_right(1);
                    }
                }
                self.draw(owner, 1)?;
            }
            Effect::DrawTogether(n) => self.draw_together(n.into())?,
            Effect::OfferRunSubtype(ice) => {
                if self.run.as_ref().is_some_and(|r| r.ice == Some(ice)) {
                    self.ask(owner, owner, source, Effect::OfferRunSubtype(ice))?;
                }
            }
            Effect::OfferBothDraw(first) => {
                let side = if first.is_none() {
                    self.active
                } else {
                    self.active.other()
                };
                self.ask(side, owner, source, Effect::OfferBothDraw(first))?;
            }
            Effect::ExtraCentralAccess(n) => {
                self.central_extra_access = self.central_extra_access.saturating_add(u16::from(n));
            }
            Effect::RevealStackSplit { count, trash, per } => {
                let count = self.runner.deck.len().min(usize::from(count));
                let start = self.runner.discard.len();
                let mut cards = Vec::with_capacity(count);
                for mut p in self.runner.deck.drain(..count) {
                    self.revealed.push(p.id);
                    if p.id.card().kind == trash {
                        p.faceup = true;
                        self.runner.discard.push(p);
                    } else {
                        cards.push(p);
                    }
                }
                let credits = per * (self.runner.discard.len() - start) as i16;
                self.queue.push(Task::ToGripAfterTrash {
                    source,
                    credits,
                    cards,
                });
                runner::trashed(self, start)?;
            }
            Effect::TrashStack(n) | Effect::TrashStackAndInstall { count: n, .. } => {
                let start = self.runner.discard.len();
                let count = self.runner.deck.len().min(usize::from(n));
                for mut card in self.runner.deck.drain(..count) {
                    card.faceup = true;
                    self.runner.discard.push(card);
                }
                if let Effect::TrashStackAndInstall { discount, .. } = effect {
                    let candidates = self.runner.discard[start..].iter().map(|p| p.uid).collect();
                    self.queue.push(Task::InstallFromTrash {
                        source,
                        candidates,
                        discount,
                    });
                }
                runner::trashed(self, start)?;
            }
            Effect::GainAgendaValue { agenda, side } => {
                if let Some(points) = self
                    .piece(agenda)
                    .and_then(|p| p.score_points(side, self.pool_version))
                {
                    self.card_gain(source, owner, points.max(0))?;
                }
            }
            Effect::TrashRandomHq { by, count } => self.trash_random_hq(by, count)?,
            Effect::TrashFromRd(count) => {
                for _ in 0..count {
                    let Some(uid) = self.corp.deck.first().map(|p| p.uid) else {
                        break;
                    };
                    self.trash_installed(Some(owner), uid)?;
                }
            }
            Effect::TrashTop | Effect::TrashTopRd => {
                let side = if effect == Effect::TrashTopRd {
                    Corp
                } else {
                    owner
                };
                if let Some(uid) = self.player(side).deck.first().map(|p| p.uid) {
                    self.trash_installed((owner == Corp).then_some(Corp), uid)?;
                }
            }
            Effect::Countdown => {
                let current = self.piece(source).ok_or(missing)?.power;
                if current > 0 {
                    self.spend_power(source, 1)?;
                }
                if current <= 1 {
                    self.trigger(source, Event::Emptied)?;
                }
            }
            Effect::OnPass { ice, offer } => run::at_pass::begin(self, source, ice, offer)?,
            Effect::Predict(rule) => prediction::begin(self, source, rule)?,
            Effect::OfferRevealDraw { target, price } => {
                if self.corp.hand.iter().any(|p| p.uid == target)
                    && crate::pay::ability(self, source) >= price
                {
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::RevealInGrip(target) => {
                if let Some(p) = self.runner.hand.iter().find(|p| p.uid == target) {
                    self.revealed.push(p.id);
                }
            }
            Effect::RevealInHq(target) => {
                if let Some(p) = self.corp.hand.iter().find(|p| p.uid == target) {
                    self.reveal_by_corp(p.id);
                }
            }
            Effect::SetTraceBase(value) => crate::trace::set_base(self, value)?,
            Effect::ShuffleDeck(side) => self.shuffle(side),
            Effect::ShuffleHandBack => self.shuffle_hand_back(owner),
            Effect::ShuffleHandAndDiscard => {
                let player = self.player_mut(owner);
                for p in &mut player.discard {
                    p.faceup = false;
                }
                player.hand.append(&mut player.discard);
                self.shuffle_hand_back(owner);
            }
            Effect::ToGrip(rule) => grip::begin(self, source, rule)?,
            Effect::TrashProtectingIce(site) => {
                if self.servers.get(site).is_some_and(|s| !s.ice.is_empty()) {
                    self.ask(Corp, owner, source, effect)?;
                }
            }
            Effect::HostOpening {
                count,
                shuffle_back,
            } => {
                let ids: Vec<_> = self
                    .runner
                    .deck
                    .iter()
                    .take(usize::from(count))
                    .map(|p| p.uid)
                    .collect();
                for uid in ids {
                    self.host_hidden(source, uid)?;
                }
                pile::begin(
                    self,
                    source,
                    cards::selection::RunnerPile::ShuffleHeld(shuffle_back),
                )?;
            }
            Effect::RunnerPile(rule) => pile::begin(self, source, rule)?,
            Effect::ChooseTags(rule) => {
                let available = match rule {
                    cards::selection::TagOffer::Amount(_) => self.runner.tags > 0,
                    cards::selection::TagOffer::PayToAvoid(unit) => {
                        self.avoidable_for_credits(source, unit) > 0
                    }
                    _ => true,
                };
                if available {
                    self.ask(Runner, owner, source, effect)?;
                }
            }
            Effect::OfferReplacement(_) | Effect::ChooseReplacement | Effect::ReplaceBreach(_) => {
                return Err("Missing breach replacement");
            }
            Effect::RevealAndTrashNamed(print) => inspect::trash_named(self, print)?,
            Effect::StrengthenBreakers(n) => {
                if let Some(run) = &mut self.run {
                    for p in self
                        .rig
                        .iter()
                        .filter(|p| p.faceup && p.id.card().has_subtype("icebreaker"))
                    {
                        run.breaks.strengthen_event(p.uid, n)?;
                    }
                }
            }
            Effect::TrashBrokenIce(uid) => {
                if self.run.as_ref().is_some_and(|r| r.ice == Some(uid))
                    && self.corp_targets().any(|p| p.uid == uid)
                {
                    self.trash_encountered_ice()?;
                }
            }
            Effect::PreventDamageUntilRunnerTurn => self.runner_state.prevent_damage = true,
            Effect::DerezNewIce => {
                let run = self.run.as_ref().ok_or("Missing run")?;
                let group = self
                    .corp_targets()
                    .filter(|p| p.rezzed && run.rezzed_ice.contains(&p.uid))
                    .map(|p| p.uid)
                    .collect();
                pile::derez(self, group)?;
            }
            Effect::TrashChosen(uid) => {
                if self.corp_targets().any(|p| p.uid == uid) {
                    self.trash_by(owner, uid)?;
                }
            }
            Effect::DerezTarget(uid) => {
                if self.piece(uid).is_some_and(|p| p.rezzed) {
                    self.derez_by(owner, uid)?;
                }
            }
            Effect::Inspect(step) => inspect::begin(self, source, step)?,
            Effect::OfferOrderRd(_) => self.ask(Corp, owner, source, effect)?,
            Effect::RevealRd(count) => self.reveal_rd(usize::from(count)),
            Effect::PredictExposure(_) => self.ask(Runner, owner, source, effect)?,
            Effect::OrderRd { side, count } => order::begin(self, source, side, count)?,
            Effect::TrashThenOrderStack(n) => order::inspect_stack(self, source, n)?,
            Effect::OrderStack(n) if owner == Runner => {
                let count = n.min(self.runner.deck.len() as u16);
                if count > 0 {
                    self.ask(Runner, Runner, source, Effect::OrderStack(count))?;
                }
            }
            Effect::OrderStack(_) => return Err("Missing inspected copies"),
            Effect::RevealAndTrashByCost(limit) => inspect::trash_up_to_cost(self, limit)?,
            Effect::EncounterCopy => run::encounter_copy(self, source)?,
            Effect::FirePrinted(row) => run::fire_printed(self, source, row)?,
            Effect::RevealMatchingStack(n) => {
                let deck = &mut self.runner.deck;
                if !deck.is_empty() {
                    deck.rotate_left(1);
                }
                let cards = &deck[..deck.len().min(n as usize)];
                self.revealed.extend(cards.iter().map(|p| p.id));
                let count = cards
                    .iter()
                    .map(|p| {
                        cards
                            .iter()
                            .filter(|q| q.id.card().kind == p.id.card().kind)
                            .count()
                    })
                    .max()
                    .unwrap_or(0);
                if let Some(run) = &mut self.run {
                    run.matching_stack = count as u8;
                }
            }
            Effect::Aside(step) => run::aside::advance(self, source, step)?,
            Effect::RevealToFundRun => pile::reveal_run(self, source)?,
            Effect::RevealHq => self.reveal_hq(),
            Effect::ContinueApproach => run::continue_approach(self)?,
            Effect::RevealRandomHq => {
                if !self.corp.hand.is_empty() {
                    let index = self.random(self.corp.hand.len());
                    self.reveal_by_corp(self.corp.hand[index].id);
                }
            }
            Effect::TurnStrength(target, amount) => {
                if self.installed().any(|p| p.uid == target) {
                    if amount > 0 {
                        self.note_boost(target);
                    }
                    self.runner_state.turn_strength.push((target, amount));
                }
            }
            Effect::ExtraAccessPerBrokenIce => {
                let run = self.run.as_ref().ok_or("Missing run")?;
                let site = self.server(&run.server).ok_or("Missing attacked server")?;
                let n = site
                    .ice
                    .iter()
                    .filter(|p| run.broken_ice.contains(&p.uid))
                    .count();
                if run.breach_server() == run.server {
                    run::extra_access(self, n)?;
                }
            }
            Effect::CollectHostedAgenda => self.collect_held_agenda(source)?,
            Effect::OfferAgendaHost { target } => {
                if self.can_host_accessed_agenda(source, target) {
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::OfferArchiveHost { target } | Effect::OfferArchiveRemoval { target, .. } => {
                if self.before_archives_access(target).any(|uid| uid == source) {
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::OfferBottomStack => {
                if let Some(top) = self.runner.deck.first() {
                    self.looks[Runner as usize].push((Runner, top.id));
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::OrderPerCopy => {
                let id = self.piece(source).ok_or("Missing order source")?.id;
                let count = self
                    .rig
                    .iter()
                    .filter(|p| p.faceup && p.id == id)
                    .count()
                    .min(self.runner.deck.len());
                self.looks[Runner as usize]
                    .extend(self.runner.deck.iter().take(count).map(|p| (Runner, p.id)));
                pile::begin(
                    self,
                    source,
                    cards::selection::RunnerPile::OrderPrefix {
                        count: count as u8,
                        bottom: false,
                    },
                )?;
            }
            Effect::RevealPrograms(n) => {
                let count = n.min(self.runner.deck.len().min(u8::MAX as usize) as u8);
                self.revealed
                    .extend(self.runner.deck.iter().take(count as usize).map(|p| p.id));
                pile::begin(
                    self,
                    source,
                    cards::selection::RunnerPile::TakeProgram(count),
                )?;
            }
            Effect::DrawThenBottom(n) => {
                if self.runner_draw_limit() > 0 {
                    self.runner_state.bottom_after_draw = Some(source);
                    self.draw(Runner, n as usize)?;
                }
            }
            Effect::ClaimAndTrash | Effect::PredictStack(_) => {
                self.ask(Runner, Runner, source, effect)?
            }
            Effect::OfferTopToGrip(top) => {
                if self.runner.deck.first().is_some_and(|p| p.uid == top) {
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::RehostTrojan => self.ask(Runner, owner, source, effect)?,
            Effect::CancelEncounterAbility => {
                self.run
                    .as_mut()
                    .ok_or("Missing encounter")?
                    .encounter_prevented = true;
            }
            Effect::InstallStackFacedown(count) => {
                for _ in 0..count {
                    let Some(p) = self.runner.deck.first() else {
                        break;
                    };
                    self.install_facedown(p.uid)?;
                }
            }
            Effect::PreventEncounter(power) => {
                if self.run.as_ref().is_some_and(|r| !r.encounter_prevented)
                    && self
                        .piece(source)
                        .is_some_and(|p| p.power >= i16::from(power))
                {
                    self.ask(Runner, owner, source, effect)?;
                }
            }
            Effect::ClickToBypass | Effect::FollowUpRun | Effect::ChooseHost(_) => {
                return Err("No run choice pending");
            }
            Effect::DrawPerPower => {
                let n = self.piece(source).ok_or(missing)?.power;
                if n > 0 {
                    self.draw(owner, n as usize)?;
                }
            }
            Effect::ReturnInstalled(uid) => {
                if self.rig.iter().any(|p| p.uid == uid) {
                    self.return_to_hand(uid)?;
                }
            }
            Effect::TrashHand => self.trash_hand(owner)?,
            Effect::LoseClick => self.lose_clicks(owner, 1)?,
            Effect::Load(n) => self.add_hosted_credits(source, n)?,
            Effect::Take(_) | Effect::TakeAll => {
                let p = self.piece_mut(source).ok_or(missing)?;
                let taken = if let Effect::Take(n) = effect {
                    n.min(p.credits)
                } else {
                    p.credits
                };
                let empty = p.credits == taken;
                self.collect_credits(owner, source, taken)?;
                // The last installment trashes the source even when
                // another instruction already removed all its credits.
                if empty {
                    self.trigger(source, Event::Emptied)?;
                }
            }
            Effect::ExtraAccessForHost { cost, .. } => {
                if self.can_spend_host(source, cost) {
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::CompanionUpkeep => self.ask(Runner, Runner, source, effect)?,
            Effect::TrashSelf => self.trash_by(owner, source)?,
            Effect::BottomBeforeDraw(_)
            | Effect::BottomBeforeSharedDraw(_)
            | Effect::OptionalDraw(_)
            | Effect::OptionalPower(_)
            | Effect::OptionalPurgeCredits
            | Effect::OptionalVirus(_) => self.ask(owner, owner, source, effect)?,
            Effect::RezFree => {
                let (first, second) = {
                    let mut eligible = self.free_rez_targets();
                    (eligible.next(), eligible.next())
                };
                if let Some(uid) = first {
                    if second.is_none() && !self.manual_windows[Corp as usize] {
                        self.rez(uid, 0)?;
                    } else {
                        self.ask(Corp, owner, source, effect)?;
                    }
                }
            }
            Effect::OptionalRezIce | Effect::SelectRezIce(_) | Effect::RequireRezIce(_) => {
                if self.free_ice_targets().next().is_some() {
                    self.ask(Corp, owner, source, effect)?;
                }
            }
            Effect::AdvancePrevious(_) => {
                if self.eligible_previous().next().is_some() {
                    self.ask(owner, owner, source, effect)?;
                }
            }
            Effect::TrashAsCost(kind) => {
                if self.pay_targets(kind).next().is_none() {
                    return Err("Missing additional cost");
                }
                self.ask(Runner, owner, source, effect)?;
            }
            Effect::TrashProgramOrHardware => {
                if self.installed_hardware_or_programs().next().is_some() {
                    self.ask(Corp, owner, source, effect)?;
                }
            }
            Effect::ClearAdvancementsForDamage(kind, n) => {
                let p = self.piece(source).ok_or(missing)?;
                // Virtual advancements count for the condition, not the removal.
                if self.advancement(p) > 0 {
                    let p = self.piece_mut(source).ok_or(missing)?;
                    if p.advancement > 0 {
                        p.advancement = 0;
                        p.advancement_spent = true;
                    }
                    self.damage_from(source, n.into(), kind)?;
                }
            }
            Effect::Damage(kind, n) => self.damage_from(source, n.into(), kind)?,
            Effect::UnpreventableDamage(kind, n) => {
                self.unpreventable_damage(source, n.into(), kind)?
            }
            Effect::EncounterOffer => run::alternatives::ask(self, source)?,
            Effect::DamageCost(kind, n) => self.damage_cost(n.into(), kind)?,
            Effect::CyberneticDamage(kind, n) => {
                if !self.rig.iter().any(|p| {
                    p.faceup
                        && definition(p.id).is_some_and(|d| {
                            d.modifiers.contains(&cards::Modifier::ProtectCybernetics)
                        })
                }) {
                    self.damage_from(source, n.into(), kind)?;
                }
            }
            Effect::GainOrDraw { chooser, .. } => self.ask(chooser, owner, source, effect)?,
            Effect::Tag(n) => self.tag(n)?,
            Effect::UnpreventableTag(n) => self.unpreventable_tag(n)?,
            Effect::ShieldNextTags(n) => {
                let current = self
                    .runner_state
                    .tag_shield
                    .filter(|&(turn, _)| turn == self.serial)
                    .map_or(0, |(_, count)| count);
                self.runner_state.tag_shield = Some((self.serial, current.saturating_add(n)));
            }
            Effect::AvoidTags(n) => {
                let (_, remaining) = self
                    .runner_state
                    .tag_windows
                    .last_mut()
                    .ok_or("No incoming tags")?;
                *remaining = remaining.checked_sub(n).ok_or("No tags to avoid")?;
            }
            Effect::FinishTags => {
                let (n, remaining) = self
                    .runner_state
                    .tag_windows
                    .pop()
                    .ok_or("No pending tags")?;
                self.finish_tags(n, remaining)?;
            }
            Effect::TrashSourceAsCost => self.trash_as_cost(source)?,
            Effect::DelayUntilTurnEnd => self.runner_state.delayed.push(source),
            Effect::Trace(bid) => crate::trace::begin(self, source, bid)?,
            Effect::EncounterIce(uid) => crate::run::encounter_ice(self, uid)?,
            Effect::Psi(bid) => crate::psi::offer(self, source, bid)?,
            Effect::RezPayment(_) => return Err("No pending rez"),
            Effect::TrashHosted => self.trash_hosted(source)?,
            Effect::DiscardExcessGrip => {
                if self.runner.hand.len() > self.hand_limit(Runner) {
                    self.ask(Runner, owner, source, effect)?;
                }
            }
            Effect::StackFromGrip(n) => {
                if n > 0 && !self.runner.hand.is_empty() {
                    self.ask(Runner, owner, source, effect)?;
                }
            }
            Effect::PreventRunnerDraw => self.runner_state.draw_blocked = true,
            Effect::PreventRuns => self.runner_state.runs_blocked = true,
            Effect::ExtraRunnerTurn => {
                self.runner_state.extra_turns = self
                    .runner_state
                    .extra_turns
                    .checked_add(1)
                    .ok_or("Too many extra turns")?;
            }
            Effect::DisablePrograms => {
                if let Some(run) = &mut self.run {
                    run.disabled_programs = true;
                }
            }
            Effect::PreventBreach => {
                if let Some(run) = &mut self.run {
                    run.prevent_breach = true;
                    run.breaks.no_access = true;
                }
            }
            Effect::RedirectOutside(site) => run::reroute::outside(self, site)?,
            Effect::OnceJackedOut => {
                if self
                    .run
                    .as_ref()
                    .is_some_and(|r| r.phase == run::Window::RunEnd)
                {
                    self.trigger(source, Event::AfterJackOut)?;
                }
            }
            Effect::OfferJackOut { named } => {
                if self.run.as_ref().is_some_and(|r| {
                    r.phase != run::Window::RunEnd
                        && r.can_afford_exit(self)
                        && (named || !r.no_jack_out)
                }) {
                    self.ask(Runner, owner, source, effect)?;
                }
            }
            Effect::InstallIce(origin) => run::install_ice(self, source, origin)?,
            Effect::MoveAndTrashIce | Effect::MoveIceOutermost => {
                run::reroute::offer_move(self, source, effect)?
            }
            Effect::DerezSelf => self.derez(source)?,
            Effect::GripRunCost(n) => {
                let run = self.run.as_mut().ok_or("Missing run")?;
                let (_, cost) = run.grip_fee.get_or_insert((source, 0));
                *cost = cost.checked_add(n).ok_or("Grip cost limit")?;
            }
            Effect::BreakerTax(n) => {
                if let Some(r) = &mut self.run {
                    r.breaker_tax = r.breaker_tax.saturating_add(n);
                }
            }
            Effect::ReduceGripUntilNextTurn(n) => {
                let penalty = &mut self.runner_state.next_turn_hand_penalty;
                *penalty = penalty
                    .checked_add(i16::from(n))
                    .ok_or("Grip penalty limit")?;
            }
            Effect::ReduceGripLimit(n) => {
                self.runner_state.hand_penalty = self
                    .runner_state
                    .hand_penalty
                    .checked_add(i16::from(n))
                    .ok_or("Grip penalty limit")?;
            }
            Effect::LoseClicks(side, n) => {
                self.lose_clicks(side, n)?;
            }
            Effect::BadPublicity(n) => {
                if n > 0 {
                    self.bad_pub = self.bad_pub.checked_add(n).ok_or("Bad publicity limit")?;
                    self.record_occurrence(Occurrence::BadPublicity(i16::from(n)));
                    runner::notify(self, Event::BadPublicity)?;
                    self.trigger(self.corp.identity.uid, Event::BadPublicity)?;
                    self.first_identity_trigger(Event::FirstBadPublicity, None)?;
                }
            }
            Effect::RemoveTags(count) => self.remove_tags_by(owner, count)?,
            Effect::RemoveBadPublicity(n) => {
                let n = n.min(self.bad_pub);
                self.bad_pub -= n;
                if n > 0 {
                    self.record_occurrence(Occurrence::BadPublicity(-i16::from(n)));
                }
            }
            Effect::AddRdTopToHq => {
                if !self.corp.deck.is_empty() {
                    let mut card = self.corp.deck.remove(0);
                    self.rotate(&mut card);
                    self.corp.hand.push(card);
                }
            }
            Effect::RecycleSelfFromArchives => {
                if self.corp.discard.iter().any(|p| p.uid == source) {
                    let mut piece = self.take(source)?;
                    piece.faceup = false;
                    self.corp.deck.push(piece);
                    self.shuffle(Corp);
                }
            }
            Effect::GainAndDraw { credits, cards } => {
                self.card_gain(source, owner, credits)?;
                self.draw(owner, usize::from(cards))?;
            }
            Effect::RevealRdTop => {
                if let Some(card) = self.corp.deck.first() {
                    self.reveal_by_corp(card.id);
                }
            }
            Effect::StartRun(spec) => runner::choose_run(self, source, spec)?,
            Effect::SearchIcebreaker => {
                runner::search_stack(self, runner::After::SearchBreaker(source))?
            }
            Effect::PayPerAdvancedIce(_)
            | Effect::EndUnlessPay { .. }
            | Effect::PayIfAbleOrEndRun(_)
            | Effect::LockAccess
            | Effect::AccessOnlySource
            | Effect::SkipAccessSource
            | Effect::StrengthenAttackedServer(_)
            | Effect::IcePick(_)
            | Effect::IceTrash(_)
            | Effect::SpendOr { .. }
            | Effect::PreventJackOut
            | Effect::PreventInstall
            | Effect::PreventRunSpending
            | Effect::LimitRunAccess(_)
            | Effect::ReduceBreach(_)
            | Effect::AtRunSuccess
            | Effect::OnNextEncounter { .. }
            | Effect::RunAssetTrashTax(_)
            | Effect::LoseClicksOrEnd(_)
            | Effect::PreventJackUntilEncounter
            | Effect::Bypass
            | Effect::ZeroEncounterStrength
            | Effect::BypassEncounter
            | Effect::PreventNextBreak
            | Effect::PayOr { .. }
            | Effect::EndUnlessTagged(_)
            | Effect::TakeTagOrEnd(_)
            | Effect::EndForCreditsAndTrash { .. } => run::effect(self, source, effect)?,
            Effect::AddVirus(n) => self.piece_mut(source).ok_or(missing)?.virus += i16::from(n),
            Effect::AddVirusToTarget { target, count } => {
                if let Some(card) = self.rig.iter_mut().find(|p| p.uid == target && p.faceup) {
                    card.virus += i16::from(count);
                }
            }
            Effect::AddAdvancement(n) => self.place_advancement(source, i16::from(n))?,
            Effect::AdvanceSubject(_) => return Err("Missing advancement subject"),
            Effect::Runner(e) => runner::effect(self, source, e)?,
            Effect::Order(_) => return Err("Missing trigger order"),
            Effect::Resolve(event) => self.resolve_card(owner, source, event, None)?,
            Effect::Corp(e) => corp_extra::apply(self, source, None, e)?,
        }
        Ok(())
    }

    pub(crate) fn respond(&mut self, a: Action) -> Result<()> {
        let Prompt {
            owner,
            source,
            effect,
            resume,
            priority,
            event,
        } = self.prompt.take().ok_or("No decision")?;
        let respondent = self.side;
        self.phase = resume;
        self.side = priority;
        match (effect, a) {
            (
                Effect::AdvanceForCredits { target, reward, .. },
                Action::Runner(runner::Choice::Amount(n)),
            ) => {
                self.runner_state.no_access.push(target);
                self.place_advancement(target, n)?;
                self.card_gain(source, Runner, n * reward)?;
            }
            (
                Effect::KeepRemotes(limit),
                Action::CorpChoice(crate::corp_extra::orders::Choice::KeepRemote(name)),
            ) => self.keep_remote(&name, limit)?,
            (Effect::RezOrTrash(cost), Action::Answer(true)) => self.begin_rez(source, cost)?,
            (Effect::RezOrTrash(_), Action::Answer(false)) => {
                self.trash_installed(Some(Corp), source)?
            }
            (Effect::OfferJackOut { .. }, Action::Answer(true)) => run::jack_out(self)?,
            (
                Effect::MoveAndTrashIce | Effect::MoveIceOutermost,
                Action::CorpChoice(corp_extra::orders::Choice::MoveTo(site)),
            ) => {
                run::reroute::move_ice(self, source, &site, effect == Effect::MoveAndTrashIce)?;
            }
            (Effect::EncounterOffer, Action::Encounter(run::Choice::Alternative(choice))) => {
                run::alternatives::apply(self, source, choice)?;
            }
            (Effect::DiscardExcessGrip, Action::Select(uid)) => {
                self.selected.push(uid);
                if self.selected.len()
                    < self
                        .runner
                        .hand
                        .len()
                        .saturating_sub(self.hand_limit(Runner))
                {
                    self.ask(Runner, owner, source, effect)?;
                    self.prompt.as_mut().ok_or("Missing discard")?.event = event;
                } else {
                    self.discard_selected(Runner)?;
                }
            }
            (Effect::StackFromGrip(count), Action::Select(uid)) => {
                self.selected.push(uid);
                if self.selected.len() < usize::from(count).min(self.runner.hand.len()) {
                    self.ask(Runner, owner, source, effect)?;
                    self.prompt.as_mut().ok_or("Missing order")?.event = event;
                } else {
                    for uid in std::mem::take(&mut self.selected).into_iter().rev() {
                        let card = self.take(uid)?;
                        self.runner.deck.insert(0, card);
                    }
                }
            }
            (Effect::RehostTrojan, Action::Select(uid)) => {
                self.spend_power(source, 1)?;
                self.ask(Runner, Runner, source, Effect::ChooseHost(uid))?;
            }
            (Effect::ChooseHost(trojan), Action::Select(uid)) => {
                self.piece_mut(trojan).ok_or("Missing trojan")?.host = Some(uid);
            }
            (Effect::OfferRunSubtype(_), Action::Answer(false)) => (),
            (Effect::OfferRunSubtype(ice), Action::Runner(runner::Choice::Amount(n))) => {
                let names = self.secondary_subtypes();
                let &name = names.get(n as usize).ok_or("Invalid subtype")?;
                let serial = self.serial;
                self.piece_mut(source).ok_or("Missing subtype source")?.used = Some(serial);
                let run = self.run.as_mut().ok_or("Missing encounter")?;
                if !run
                    .run_types
                    .iter()
                    .any(|(uid, ty)| *uid == ice && ty == name)
                {
                    run.run_types.push((ice, name.to_owned()));
                }
            }
            (Effect::OfferBothDraw(None), Action::Answer(yes)) => {
                self.ask(
                    self.active.other(),
                    owner,
                    source,
                    Effect::OfferBothDraw(Some(yes)),
                )?;
            }
            (Effect::OfferBothDraw(Some(first)), Action::Answer(second)) => match (first, second) {
                (true, true) => self.draw_together(1)?,
                (true, false) => self.draw(self.active, 1)?,
                (false, true) => self.draw(self.active.other(), 1)?,
                (false, false) => (),
            },
            (Effect::PreventEncounter(power), Action::Answer(yes)) => {
                if yes {
                    self.run
                        .as_mut()
                        .ok_or("Missing encounter")?
                        .encounter_prevented = true;
                    self.spend_power(source, power)?;
                    if self.piece(source).is_some_and(|p| p.power == 0) {
                        self.trash_by(Runner, source)?;
                    }
                }
            }
            (Effect::OfferAgendaHost { target }, Action::Answer(yes)) => {
                if yes {
                    self.host_accessed_agenda(source, target)?;
                }
            }
            (
                Effect::OfferArchiveHost { target } | Effect::OfferArchiveRemoval { target, .. },
                Action::Answer(yes),
            ) => {
                if yes {
                    self.replace_archive(source, target)?;
                }
            }
            (Effect::OfferBottomStack, Action::Answer(yes)) => {
                if yes && !self.runner.deck.is_empty() {
                    self.runner.deck.rotate_left(1);
                }
            }
            (Effect::ClaimAndTrash, Action::Runner(runner::Choice::Amount(n)))
                if self
                    .piece(source)
                    .is_some_and(|p| (0..=p.credits).contains(&n)) =>
            {
                self.effects(owner, source, &[Effect::Take(n), Effect::TrashSelf])?;
            }
            (Effect::ClaimAndTrash, Action::Answer(false)) => {}
            (Effect::PredictStack(gain), Action::Runner(runner::Choice::Amount(i))) => {
                let kind = *pile::stack_predictions(self)
                    .get(i as usize)
                    .ok_or("Invalid card type")?;
                if let Some(p) = self.runner.deck.first() {
                    self.revealed.push(p.id);
                    if p.id.card().kind == kind {
                        self.effects(Runner, source, &[Effect::Draw(1), Effect::Gain(gain)])?;
                    } else {
                        self.trash_by(Runner, p.uid)?;
                    }
                }
            }
            (Effect::OfferTopToGrip(top), Action::Answer(true)) => {
                if self.runner.deck.first().map(|p| p.uid) != Some(top) {
                    return Err("The top of the stack changed");
                }
                pile::reveal_top(self, top)?;
            }
            (Effect::OfferTopToGrip(_), Action::Answer(false)) => (),
            (Effect::ClickToBypass, Action::Answer(yes)) => self.answer_bypass(yes)?,
            (Effect::FollowUpRun, Action::Answer(yes)) => {
                if yes {
                    self.follow_up_run(source)?
                }
            }
            (Effect::RezPayment(cost), payment) => self.settle_rez(source, cost, payment)?,
            (Effect::ToGrip(rule), action) => grip::resolve(self, source, rule, action)?,
            (Effect::TrashProtectingIce(site), Action::Select(uid))
                if self
                    .servers
                    .get(site)
                    .is_some_and(|s| s.ice.iter().any(|p| p.uid == uid)) =>
            {
                self.trash_by(Corp, uid)?
            }
            (Effect::RunnerPile(rule), action) => pile::resolve(self, source, rule, action)?,
            (
                Effect::ChooseTags(cards::selection::TagOffer::PayToAvoid(unit)),
                Action::Runner(runner::Choice::Amount(n)),
            ) => {
                if n < 0 || n > i16::from(self.avoidable_for_credits(source, unit)) {
                    return Err("Invalid tag count");
                }
                if n > 0 {
                    self.effects(Runner, source, &[Effect::AvoidTags(n as u8)])?;
                    crate::pay::ability_pay(self, source, n * unit)?;
                }
            }
            (Effect::ChooseTags(rule), Action::Runner(runner::Choice::Amount(n))) => {
                if rule == cards::selection::TagOffer::PayToRemove {
                    if n < 0 || n > i16::from(self.runner.tags) {
                        return Err("Invalid tag count");
                    }
                    crate::pay::ability_pay(self, source, n)?;
                }
                self.remove_tags_by(Runner, n.try_into().map_err(|_| "Invalid tag count")?)?;
            }
            (Effect::Inspect(step), action) => inspect::resume(self, source, step, action)?,
            (Effect::OfferOrderRd(count), Action::Answer(yes)) => {
                if yes {
                    order::begin(self, source, Corp, count)?;
                }
            }
            (Effect::PredictExposure(reward), Action::Runner(runner::Choice::Amount(n))) => {
                let kind = *pile::predictions(self)
                    .get(n as usize)
                    .ok_or("Invalid card type")?;
                pile::begin(
                    self,
                    source,
                    cards::selection::RunnerPile::PredictExposure { kind, reward },
                )?;
            }
            (Effect::OfferRevealDraw { target, price }, Action::Answer(yes)) => {
                if yes && self.corp.hand.iter().any(|p| p.uid == target) {
                    self.effects(Runner, source, &[Effect::RevealInHq(target)])?;
                    crate::pay::ability_pay(self, source, price)?;
                }
            }
            (Effect::Predict(rule), action) => prediction::answer(self, source, rule, action)?,
            (Effect::OnPass { ice, offer }, action) => {
                run::at_pass::answer(self, source, ice, offer, action)?
            }
            (Effect::ChooseReplacement, Action::Select(uid)) => {
                run::replacement::installed::select(self, uid)?
            }
            (Effect::OfferReplacement(rule), action) => {
                run::replacement::installed::answer(self, source, rule, action)?
            }
            (Effect::ReplaceBreach(rule), action) => {
                run::replacement::resume(self, source, rule, action)?
            }
            (Effect::OrderRd { side, count }, Action::Select(uid)) => {
                order::select(self, source, side, count, uid)?
            }
            (Effect::TrashThenOrderStack(n), Action::Select(uid)) => {
                order::trash_stack(self, source, n, uid)?
            }
            (Effect::OrderStack(n), Action::Select(uid)) => {
                order::order_stack(self, source, owner, n, uid)?
            }
            (Effect::Aside(step), action) => run::aside::respond(self, source, step, action)?,
            (Effect::Psi(bid), Action::Bid(n)) => {
                crate::psi::commit(self, source, bid, respondent, n, event)?
            }
            (Effect::Trace(bid), Action::Bid(n)) => {
                crate::trace::commit(self, source, bid, respondent, n)?
            }
            (Effect::ExtraAccessForHost { cost, count }, Action::Answer(true)) => {
                self.spend_host(source, cost, count)?;
            }
            (Effect::CompanionUpkeep, Action::Answer(yes)) => {
                if yes {
                    self.tag(1)?;
                } else {
                    self.trash_by(owner, source)?;
                }
            }
            (
                draw @ (Effect::BottomBeforeDraw(count) | Effect::BottomBeforeSharedDraw(count)),
                Action::Select(uid),
            ) => {
                let mut card = self.take(uid)?;
                self.rotate(&mut card);
                self.runner.deck.push(card);
                if matches!(draw, Effect::BottomBeforeSharedDraw(_)) {
                    self.shared_draw_into_hand(count.into())?;
                } else {
                    self.draw_into_hand(Runner, count.into())?;
                }
            }
            (Effect::OptionalDraw(n), Action::Answer(true)) => self.draw(owner, n.into())?,
            (Effect::OptionalPower(n), Action::Answer(true)) => self.add_power(source, n)?,
            (Effect::OptionalPurgeCredits, Action::Answer(true)) => {
                self.card_gain(source, owner, self.runner_state.purged_counters)?;
                self.trash_by(owner, source)?;
            }
            (Effect::OptionalVirus(n), Action::Answer(true)) => {
                self.instruction(owner, source, Effect::AddVirus(n))?
            }
            (Effect::OptionalRezIce, Action::Select(uid)) => self.rez(uid, 0)?,
            (Effect::RezFree, Action::Select(uid)) if self.free_rez_targets().any(|u| u == uid) => {
                self.rez(uid, 0)?
            }
            (Effect::SelectRezIce(limit) | Effect::RequireRezIce(limit), action) => {
                self.select_rez_ice(owner, source, limit, effect, action)?;
            }
            (Effect::AdvancePrevious(n), Action::Select(uid)) => {
                self.place_advancement(uid, i16::from(n))?
            }
            (Effect::TrashProgramOrHardware, Action::Select(uid)) => self.trash_by(Corp, uid)?,
            (Effect::TrashAsCost(_), Action::Select(uid)) => self.trash_as_cost(uid)?,
            (Effect::GainOrDraw { credits, cards, .. }, Action::Both(gain_first)) => {
                let mut pair = [Effect::Gain(credits), Effect::Draw(cards)];
                if !gain_first {
                    pair.reverse();
                }
                self.effects(owner, source, &pair)?;
            }
            (Effect::GainOrDraw { credits, cards, .. }, Action::Answer(gain)) => {
                if gain {
                    self.card_gain(source, owner, credits)?;
                } else {
                    self.draw(owner, cards.into())?;
                }
            }
            (Effect::Order(event), Action::Select(uid)) if owner == respondent => {
                self.select_trigger(event, uid)?
            }
            (Effect::Order(_), _) => return Err("Invalid trigger order"),
            (Effect::Resolve(event), action) => {
                self.resolve_card(owner, source, event, Some((respondent, action)))?
            }
            (Effect::Corp(e), choice) => corp_extra::apply(self, source, Some(choice), e)?,
            (_, Action::Answer(false)) => {}
            _ => return Err("Invalid effect choice"),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
