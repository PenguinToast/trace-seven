//! Typed instructions and resumable choices. Store the remaining work, not
//! a Rust return address, a function pointer, or the order of a registry.
use super::*;
use Side::{Corp, Runner};
mod grip;
mod picks;
mod pile;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Task {
    EncounterAbility(Uid),
    RunnerPlayed(Uid),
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
    FinishPlay {
        owner: Side,
        source: Uid,
        #[serde(default, skip_serializing_if = "crate::is_default")]
        remove_after: bool,
    },
    RunnerTriggers(Vec<runner::Trigger>),
    Triggers {
        event: Event,
        sources: Vec<Uid>,
        /// Only present when the visible order choices omit deferred sources.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        offered: Option<Box<[Uid]>>,
        /// A score window combines the intrinsic effect and observers.
        /// Preserve which rule matched before any sibling changes the board.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        observers: Vec<(Uid, Event)>,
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
    CompleteSteal(Uid),
    CompleteScore(Uid),
    AdvanceInstalled {
        uid: Uid,
        counters: i16,
    },
    CompleteRez {
        source: Uid,
        cost: i16,
    },
    CheckJackOut,
    ApproachCorp(Uid),
    CompleteJackOut,
    BeginBreach,
    FinishBreach,
    MandatoryDraw,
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
        if self.effect == Effect::Aside(cards::selection::Aside::Pick) && !g.aside_second() {
            return true;
        }
        if matches!(self.effect, Effect::StackFromGrip(_)) {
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
                | Effect::RehostTrojan
                | Effect::ChooseHost(_)
                | Effect::RunnerPile(cards::selection::RunnerPile::RecoverOne)
                | Effect::ToGrip(cards::selection::ToGrip::Installed {
                    optional: false,
                    ..
                })
                | Effect::Corp(
                    CorpEffect::Orders(
                        Orders::Recover(_)
                            | Orders::KeepHidden
                            | Orders::InstallFrom(_)
                            | Orders::Place(_)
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
        mut card: Piece,
        archive: Option<cards::orders::ArchivePlay>,
    ) -> Result<()> {
        let owner = card.id.card().side;
        let source = card.uid;
        let rule = definition(card.id).ok_or("Missing play instructions")?;
        if owner == Corp && card.id.card().has_subtype("double") {
            self.played_double = Some(self.serial);
        }
        card.faceup = true;
        self.player_mut(owner).resolving.push(card);
        self.record_occurrence(crate::Occurrence::Played(owner));
        self.queue.push(Task::FinishPlay {
            owner,
            source,
            remove_after: archive.is_some(),
        });
        if let Some(terms) = archive {
            self.effects(owner, source, &[Effect::GainClicks(terms.refund)])?;
        }
        self.effects(owner, source, rule.play)?;
        self.trigger(source, Event::Played)?;
        if owner == Corp
            && !std::mem::replace(&mut self.operation_played, true)
            && self.matches_trigger(&self.corp.identity, Event::FirstOperation)
        {
            self.trigger(self.corp.identity.uid, Event::FirstOperation)?;
        }
        if owner == Runner {
            if rule.pay_extra.is_empty() {
                runner::played(self, source)?;
            } else {
                self.queue.push(Task::RunnerPlayed(source));
            }
        }
        // Last queued, first resolved. Reactions to a cost can suspend the
        // play, and fatal damage cancels it before any benefits are granted.
        self.effects(owner, source, rule.pay_extra)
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
        self.queue
            .extend(effects.iter().rev().map(|&effect| Task::Apply {
                owner,
                source,
                subject: None,
                event,
                effect,
            }));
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
        self.queue.extend(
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
        if removed > 0 && !std::mem::replace(&mut self.removed_tag, true) {
            self.trigger(self.corp.identity.uid, Event::FirstTagRemoved)?;
        }
        if removed > 0 && owner == Runner {
            if self.active == Corp {
                runner::notify(self, Event::RunnerRemovedTag)?;
            }
            self.trigger_rezzed_roots(Event::RunnerRemovedTag)?;
            if self.active == Runner {
                runner::notify(self, Event::RunnerRemovedTag)?;
            }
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
        let remaining = if all { 0 } else { n - u8::from(first) };
        if remaining > 0 {
            self.unpreventable_tag(remaining)?;
        }
        if remaining < n {
            self.trigger_rezzed_roots(Event::TagAvoided)?;
        }
        Ok(())
    }

    pub(crate) fn unpreventable_tag(&mut self, n: u8) -> Result<()> {
        self.runner.tags = self.runner.tags.checked_add(n).ok_or("Tag limit")?;
        if n > 0 {
            self.trigger_rezzed_roots(Event::RunnerTagged)?;
        }
        if let Some(m) = &mut self.mission {
            m.tag(n);
            self.defer_mission();
        }
        if n > 0
            && let Some(run) = &mut self.run
        {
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
            if self.winner.is_some()
                || self.funding.is_some()
                || self.prevention.is_some()
                || self.prompt.is_some()
                || self.runner_pending.is_some()
                || matches!(self.phase, Phase::Replace | Phase::RaidPayout)
            {
                return Ok(());
            }
            let running = matches!(self.queue.last(), Some(Task::FinishPlay {source,..})
                if self.run.as_ref().is_some_and(|r| r.source==Some(*source)));
            if !running && let Some(task) = self.queue.pop() {
                match task {
                    // The matching trigger list was exhausted or invalidated.
                    Task::Scheduled(_) => (),
                    Task::RunnerPlayed(source) => runner::played(self, source)?,
                    Task::PayTrade { source, index } => {
                        if self.rig.iter().any(|p| p.uid == source && p.faceup) {
                            runner::resolve_paid(self, source, index)?;
                        }
                    }
                    Task::Prevent(pending) => self.continue_prevention(*pending)?,
                    Task::FinishPlay {
                        owner,
                        source,
                        remove_after,
                    } => {
                        let player = self.player_mut(owner);
                        if let Some(i) = player.resolving.iter().position(|p| p.uid == source) {
                            let mut card = player.resolving.remove(i);
                            card.credits = 0;
                            card.credit_spent = false;
                            card.power = 0;
                            // Terminal ends the entire action phase after the
                            // operation and all of its choices have resolved.
                            let terminal = card.id.card().has_subtype("terminal");
                            if remove_after {
                                player.removed.push(card);
                            } else {
                                self.discard_card(card);
                            }
                            // Completing an event trashes it from the resolving
                            // zone, distinct from a grip or stack trash.
                            if owner == Runner && !self.runner_state.event_trashed {
                                self.runner_state.event_trashed = true;
                                runner::notify(self, Event::FirstEventTrashed)?;
                            }
                            if terminal && owner == self.active && self.phase == Phase::Response {
                                self.player_mut(owner).clicks = 0;
                                self.discard_step()?;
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
                    Task::RunnerAfter(next) => runner::after(self, next)?,
                    Task::RunnerTriggers(pending) => runner::triggers(self, pending)?,
                    Task::Triggers {
                        event,
                        sources,
                        observers,
                        ..
                    } => self.order_triggers(event, sources, observers)?,
                    Task::TraceBids { source, bid } => crate::trace::offer(self, source, bid)?,
                    Task::CompleteScore(uid) => self.award(uid, Corp)?,
                    Task::AdvanceInstalled { uid, counters } => {
                        if self.installed().any(|p| p.uid == uid) {
                            self.piece_mut(uid)
                                .ok_or("Missing advancement target")?
                                .advancement += counters;
                        }
                    }
                    Task::PayPrintedSteal(uid) => run::pay_printed(self, uid)?,
                    Task::CompleteSteal(uid) => run::complete_steal(self, uid)?,
                    Task::CompleteRez { source, cost } => self.rez(source, cost)?,
                    Task::CheckJackOut => run::check_jack_out(self)?,
                    Task::ApproachCorp(ice) => run::approach_corp(self, ice)?,
                    Task::CompleteJackOut => run::finish(self)?,
                    Task::BeginBreach => run::begin_breach(self)?,
                    Task::FinishBreach => run::finish(self)?,
                    Task::MandatoryDraw => {
                        self.draw(Corp, 1)?;
                        if self.winner.is_none()
                            && let Some(activity) = &mut self.activity
                        {
                            activity.mandatory_draw = true;
                        }
                    }
                    Task::CheckMission => self.resolve_mission(),
                    Task::CorpAction => {
                        self.trigger_rezzed_roots(Event::CorpAction)?;
                        if self.matches_trigger(&self.corp.identity, Event::CorpAction) {
                            self.trigger(self.corp.identity.uid, Event::CorpAction)?;
                        }
                    }
                    Task::EndTurn => {
                        self.check_mission(Some(self.active));
                        self.check_puzzle_expiry();
                        self.end_raid_turn()?;
                        if self.winner.is_none() && self.phase != Phase::RaidPayout {
                            self.begin_turn(self.active.other())?;
                        }
                    }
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
            if resource::full_break(self)? {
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
            Effect::StackFromGrip(_) => out.extend(
                self.runner
                    .hand
                    .iter()
                    .filter(|p| !self.selected.contains(&p.uid))
                    .map(|p| Action::Select(p.uid)),
            ),
            Effect::RezPayment(cost) => self.rez_payments(prompt.source, cost, out),
            Effect::ToGrip(rule) => grip::options(self, rule, out),
            Effect::RunnerPile(rule) => pile::options(self, rule, out),
            Effect::Aside(step) => run::aside::options(self, step, out),
            Effect::RehostTrojan => out.extend(self.trojans().map(|p| Action::Select(p.uid))),
            Effect::ChooseHost(_) => out.extend(self.attacked_ice().map(|p| Action::Select(p.uid))),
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
            } if self.runner.tags > 0 => {
                out.extend([
                    Action::Answer(true),
                    Action::Answer(false),
                    Action::Both(true),
                    Action::Both(false),
                ]);
            }
            Effect::Corp(effect) => corp_extra::options(self, prompt.source, effect, out),
            _ => out.extend([Action::Answer(true), Action::Answer(false)]),
        }
    }
    fn instruction(&mut self, owner: Side, source: Uid, effect: Effect) -> Result<()> {
        let missing = "Missing effect source";
        match effect {
            Effect::SetFace(face) => {
                self.piece_mut(source)
                    .ok_or("Missing double-sided card")?
                    .face = face
            }
            Effect::Gain(n) => self.card_gain(source, owner, n)?,
            Effect::GainPerTag => self.card_gain(source, owner, i16::from(self.runner.tags))?,
            Effect::GainClicks(n) => self.gain_clicks(owner, n)?,
            Effect::Draw(n) => self.draw(owner, n.into())?,
            Effect::DrawTogether(n) => self.draw_together(n.into())?,
            Effect::ExtraCentralAccess(n) => {
                self.central_extra_access = self.central_extra_access.saturating_add(u16::from(n));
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
                if let Some(points) = self.piece(agenda).and_then(|p| p.score_points(side)) {
                    self.card_gain(source, owner, points.max(0))?;
                }
            }
            Effect::TrashTop | Effect::TrashTopRd => {
                let side = if effect == Effect::TrashTopRd {
                    Corp
                } else {
                    owner
                };
                if let Some(uid) = self.player(side).deck.first().map(|p| p.uid) {
                    self.trash_installed(None, uid)?;
                }
            }
            Effect::Countdown => {
                let card = self.piece_mut(source).ok_or(missing)?;
                card.power = (card.power - 1).max(0);
                if card.power == 0 {
                    self.trigger(source, Event::Emptied)?;
                }
            }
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
            Effect::RunnerPile(rule) => pile::begin(self, source, rule)?,
            Effect::Aside(step) => run::aside::advance(self, source, step)?,
            Effect::RevealToFundRun => pile::reveal_run(self, source)?,
            Effect::OfferTopToGrip(top) => {
                if self.runner.deck.first().is_some_and(|p| p.uid == top) {
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::RehostTrojan => self.ask(Runner, owner, source, effect)?,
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
            Effect::LoseClick => {
                self.player_mut(owner).clicks = self.player(owner).clicks.saturating_sub(1)
            }
            Effect::Load(n) => self.piece_mut(source).ok_or(missing)?.credits += n,
            Effect::Take(_) | Effect::TakeAll => {
                let p = self.piece_mut(source).ok_or(missing)?;
                let taken = if let Effect::Take(n) = effect {
                    n.min(p.credits)
                } else {
                    p.credits
                };
                p.spend_hosted_credits(taken)?;
                let empty = p.credits == 0;
                self.card_gain(source, owner, taken)?;
                // The last installment trashes the source even when
                // another instruction already removed all its credits.
                if empty {
                    self.trigger(source, Event::Emptied)?;
                }
            }
            Effect::CompanionUpkeep => self.ask(Runner, Runner, source, effect)?,
            Effect::TrashSelf => self.trash_by(owner, source)?,
            Effect::BottomBeforeDraw(_)
            | Effect::BottomBeforeSharedDraw(_)
            | Effect::OptionalDraw(_)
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
            Effect::OptionalRezIce | Effect::SelectRezIce(_) => {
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
            Effect::Damage(kind, n) => self.damage_from(source, n.into(), kind)?,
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
            Effect::Trace(bid) => crate::trace::begin(self, source, bid)?,
            Effect::RezPayment(_) => return Err("No pending rez"),
            Effect::TrashHosted => self.trash_hosted(source)?,
            Effect::StackFromGrip(n) => {
                if n > 0 && !self.runner.hand.is_empty() {
                    self.ask(Runner, owner, source, effect)?;
                }
            }
            Effect::PreventRunnerDraw => self.runner_state.draw_blocked = true,
            Effect::ReduceGripLimit(n) => {
                self.runner_state.hand_penalty = self
                    .runner_state
                    .hand_penalty
                    .checked_add(i16::from(n))
                    .ok_or("Grip penalty limit")?;
            }
            Effect::LoseClicks(side, n) => {
                self.player_mut(side).clicks = self.player(side).clicks.saturating_sub(n);
            }
            Effect::BadPublicity(n) => {
                self.bad_pub = self.bad_pub.checked_add(n).ok_or("Bad publicity limit")?;
            }
            Effect::RemoveTags(count) => self.remove_tags_by(owner, count)?,
            Effect::RemoveBadPublicity(n) => {
                self.bad_pub = self.bad_pub.checked_sub(n).ok_or("Missing bad publicity")?;
            }
            Effect::RevealRdTop => {
                if let Some(card) = self.corp.deck.first() {
                    self.revealed.push(card.id);
                }
            }
            Effect::StartRun(spec) => runner::choose_run(self, source, spec)?,
            Effect::SearchIcebreaker => runner::search(self, source)?,
            Effect::PayPerAdvancedIce(_)
            | Effect::EndUnlessPay { .. }
            | Effect::PayIfAbleOrEndRun(_)
            | Effect::LockAccess
            | Effect::AccessOnlySource
            | Effect::IcePick(_)
            | Effect::SpendOr { .. }
            | Effect::PreventJackOut
            | Effect::PreventRunSpending
            | Effect::LimitRunAccess(_)
            | Effect::PreventJackUntilEncounter
            | Effect::Bypass
            | Effect::PreventNextBreak
            | Effect::PayOr { .. }
            | Effect::EndUnlessTagged(_)
            | Effect::EndForCreditsAndTrash { .. } => run::effect(self, source, effect)?,
            Effect::AddVirus(n) => self.piece_mut(source).ok_or(missing)?.virus += i16::from(n),
            Effect::AddVirusToTarget { target, count } => {
                if let Some(card) = self.rig.iter_mut().find(|p| p.uid == target && p.faceup) {
                    card.virus += i16::from(count);
                }
            }
            Effect::AddAdvancement(n) => {
                self.piece_mut(source).ok_or(missing)?.advancement += i16::from(n)
            }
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
                self.piece_mut(source)
                    .ok_or("Missing event")?
                    .spend_power(1)?;
                self.ask(Runner, Runner, source, Effect::ChooseHost(uid))?;
            }
            (Effect::ChooseHost(trojan), Action::Select(uid)) => {
                self.piece_mut(trojan).ok_or("Missing trojan")?.host = Some(uid);
            }
            (Effect::PreventEncounter(power), Action::Answer(yes)) => {
                if yes {
                    self.run
                        .as_mut()
                        .ok_or("Missing encounter")?
                        .encounter_prevented = true;
                    let p = self.piece_mut(source).ok_or("Missing prevention source")?;
                    p.spend_power(power)?;
                    if p.power == 0 {
                        self.trash_by(Runner, source)?;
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
            (Effect::RunnerPile(rule), action) => pile::resolve(self, source, rule, action)?,
            (Effect::Aside(step), action) => run::aside::respond(self, source, step, action)?,
            (Effect::Trace(bid), Action::Bid(n)) => {
                crate::trace::commit(self, source, bid, respondent, n)?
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
            (Effect::OptionalVirus(n), Action::Answer(true)) => {
                self.instruction(owner, source, Effect::AddVirus(n))?
            }
            (Effect::OptionalRezIce, Action::Select(uid)) => self.rez(uid, 0)?,
            (Effect::RezFree, Action::Select(uid)) if self.free_rez_targets().any(|u| u == uid) => {
                self.rez(uid, 0)?
            }
            (Effect::SelectRezIce(limit), action) => {
                self.select_rez_ice(owner, source, limit, action)?
            }
            (Effect::AdvancePrevious(n), Action::Select(uid)) => {
                self.piece_mut(uid).ok_or("Missing target")?.advancement += i16::from(n)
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
