//! Typed instructions and resumable choices. Store the remaining work, not
//! a Rust return address, a function pointer, or the order of a registry.
use super::*;
use Side::{Corp, Runner};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Task {
    Scheduled(crate::triggers::Schedule),
    FinishPlay {
        owner: Side,
        source: Uid,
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
    DiscountedInstall {
        source: Uid,
        amount: i16,
    },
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
    resume: Phase,
    priority: Side,
}

impl Prompt {
    /// A single public, mandatory target may skip review in Smart timing.
    /// Hidden choices, trash costs and optional targets retain their menus.
    pub(super) fn forced_target(&self) -> bool {
        use cards::{CorpEffect, Orders, Selection};
        matches!(
            self.effect,
            Effect::AdvancePrevious(_)
                | Effect::Corp(
                    CorpEffect::Orders(
                        Orders::Recover(_)
                            | Orders::Place(_)
                            | Orders::Distribute(_)
                            | Orders::AdvanceLocal
                    ) | CorpEffect::SelectCards(Selection::AdvanceRoot)
                )
        )
    }
}

impl Game {
    /// A played event or operation stays public through every nested
    /// decision, including the entire run it initiates. It is not yet a
    /// valid target for a search or install from the discard pile.
    pub(crate) fn play_card(&mut self, mut card: Piece) -> Result<()> {
        let owner = card.id.card().side;
        let source = card.uid;
        let rule = definition(card.id).ok_or("Missing play instructions")?;
        if owner == Corp && card.id.card().has_subtype("double") {
            self.played_double = Some(self.serial);
        }
        card.faceup = true;
        self.player_mut(owner).resolving.push(card);
        self.queue.push(Task::FinishPlay { owner, source });
        self.effects(owner, source, rule.play)?;
        self.trigger(source, Event::Played)?;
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
        self.queue.extend(
            cards::effects_on(id, event, subject)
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
    pub fn tag(&mut self, n: u8) -> Result<()> {
        self.runner.tags = self.runner.tags.checked_add(n).ok_or("Tag limit")?;
        if let Some(m) = &mut self.mission {
            m.tag(n);
            self.defer_mission();
        }
        if n > 0
            && let Some(run) = &mut self.run
        {
            run.passed_tag = false;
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
                || self.prompt.is_some()
                || self.runner_pending.is_some()
                || self.phase == Phase::Replace
            {
                return Ok(());
            }
            let running = matches!(self.queue.last(), Some(Task::FinishPlay {source,..})
                if self.run.as_ref().is_some_and(|r| r.source==Some(*source)));
            if !running && let Some(task) = self.queue.pop() {
                match task {
                    // The matching trigger list was exhausted or invalidated.
                    Task::Scheduled(_) => (),
                    Task::FinishPlay { owner, source } => {
                        let player = self.player_mut(owner);
                        if let Some(i) = player.resolving.iter().position(|p| p.uid == source) {
                            let card = player.resolving.remove(i);
                            player.discard.push(card);
                        }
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
                    Task::MandatoryDraw => self.draw(Corp, 1)?,
                    Task::CheckMission => self.resolve_mission(),
                    Task::CorpAction => self.trigger_rezzed_roots(Event::CorpAction)?,
                    Task::EndTurn => {
                        self.check_mission(Some(self.active));
                        self.check_puzzle_expiry();
                        if self.winner.is_none() {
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
            if runner::enforce_memory(self) {
                return Ok(());
            }
            if self.phase == Phase::Run && run::resume(self)? {
                continue;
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
    fn eligible_previous(&self) -> impl Iterator<Item = &Piece> {
        self.servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice))
            .chain(&self.rig)
            .filter(|p| p.installed != self.serial)
    }
    pub(crate) fn prompt_options(&self, out: &mut Vec<Action>) {
        let Some(prompt) = self.prompt else {
            return;
        };
        match prompt.effect {
            Effect::BottomBeforeDraw(n) => {
                let mut cards = self
                    .runner
                    .deck
                    .iter()
                    .take(usize::from(n) + 1)
                    .collect::<Vec<_>>();
                cards.sort_by_key(|p| p.id.name());
                out.extend(cards.into_iter().map(|p| Action::Select(p.uid)));
            }
            Effect::OptionalRezIce => {
                out.extend(
                    self.servers
                        .iter()
                        .flat_map(|s| &s.ice)
                        .filter(|p| !p.rezzed)
                        .map(|p| Action::Select(p.uid)),
                );
                out.push(Action::Answer(false));
            }
            Effect::AdvancePrevious(_) => {
                out.extend(self.eligible_previous().map(|p| Action::Select(p.uid)))
            }
            Effect::TrashProgramOrHardware => out.extend(
                self.rig
                    .iter()
                    .filter(|p| matches!(p.id.card().kind, Kind::Hardware | Kind::Program))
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
            Effect::Gain(n) => self.player_mut(owner).credits += n,
            Effect::GainClicks(n) => self.gain_clicks(owner, n)?,
            Effect::Draw(n) => self.draw(owner, n.into())?,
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
                p.credits -= taken;
                let empty = p.credits == 0;
                self.player_mut(owner).credits += taken;
                if empty && taken > 0 {
                    self.trigger(source, Event::Emptied)?;
                }
            }
            Effect::CompanionUpkeep => self.ask(Runner, Runner, source, effect)?,
            Effect::TrashSelf => self.trash(source)?,
            Effect::BottomBeforeDraw(_) | Effect::OptionalDraw(_) | Effect::OptionalVirus(_) => {
                self.ask(owner, owner, source, effect)?
            }
            Effect::OptionalRezIce => {
                if self.servers.iter().any(|s| s.ice.iter().any(|p| !p.rezzed)) {
                    self.ask(Corp, owner, source, effect)?;
                }
            }
            Effect::AdvancePrevious(_) => {
                if self.eligible_previous().next().is_some() {
                    self.ask(owner, owner, source, effect)?;
                }
            }
            Effect::TrashProgramOrHardware => {
                if self
                    .rig
                    .iter()
                    .any(|p| matches!(p.id.card().kind, Kind::Hardware | Kind::Program))
                {
                    self.ask(Corp, owner, source, effect)?;
                }
            }
            Effect::Damage(kind, n) => self.damage(n.into(), kind)?,
            Effect::GainOrDraw { chooser, .. } => self.ask(chooser, owner, source, effect)?,
            Effect::EndActionPhase => self.player_mut(owner).clicks = 0,
            Effect::Tag(n) => self.tag(n)?,
            Effect::BadPublicity(n) => {
                self.bad_pub = self.bad_pub.checked_add(n).ok_or("Bad publicity limit")?;
            }
            Effect::StartRun(spec) => runner::choose_run(self, source, spec)?,
            Effect::SearchIcebreaker => runner::search(self, source)?,
            Effect::EndUnlessPay { .. }
            | Effect::PayIfAbleOrEndRun(_)
            | Effect::EndUnlessTagged(_)
            | Effect::EndForCreditsAndTrash { .. } => run::effect(self, source, effect)?,
            Effect::AddVirus(n) => self.piece_mut(source).ok_or(missing)?.virus += i16::from(n),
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
            ..
        } = self.prompt.take().ok_or("No decision")?;
        let respondent = self.side;
        self.phase = resume;
        self.side = priority;
        match (effect, a) {
            (Effect::CompanionUpkeep, Action::Answer(yes)) => {
                if yes {
                    self.tag(1)?;
                } else {
                    self.trash(source)?;
                }
            }
            (Effect::BottomBeforeDraw(count), Action::Select(uid)) => {
                let mut card = self.take(uid)?;
                self.rotate(&mut card);
                self.runner.deck.push(card);
                self.draw_into_hand(Runner, count.into())?;
            }
            (Effect::OptionalDraw(n), Action::Answer(true)) => self.draw(owner, n.into())?,
            (Effect::OptionalVirus(n), Action::Answer(true)) => {
                self.instruction(owner, source, Effect::AddVirus(n))?
            }
            (Effect::OptionalRezIce, Action::Select(uid)) => self.rez(uid, 0)?,
            (Effect::AdvancePrevious(n), Action::Select(uid)) => {
                self.piece_mut(uid).ok_or("Missing target")?.advancement += i16::from(n)
            }
            (Effect::TrashProgramOrHardware, Action::Select(uid)) => self.trash_by(Corp, uid)?,
            (Effect::GainOrDraw { credits, cards, .. }, Action::Both(gain_first)) => {
                let mut pair = [Effect::Gain(credits), Effect::Draw(cards)];
                if !gain_first {
                    pair.reverse();
                }
                self.effects(owner, source, &pair)?;
            }
            (Effect::GainOrDraw { credits, cards, .. }, Action::Answer(gain)) => {
                if gain {
                    self.player_mut(owner).credits += credits;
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
