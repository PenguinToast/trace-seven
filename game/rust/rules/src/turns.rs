use super::*;
use Side::{Corp, Runner};

pub(crate) enum Batch {
    Single,
    Picks(Vec<Uid>),
    Break(run::Batch),
    Order(triggers::Schedule),
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Mulligan => "mulligan",
            Self::Start => "start-window",
            Self::Response => "response",
            Self::Action => "action",
            Self::End => "end-window",
            Self::Discard | Self::RaidPayout => "choice",
            Self::Run => "run",
            Self::Finished => "finished",
            Self::Replace | Self::Runner | Self::Choice => "choice",
        }
    }
    pub fn window(self) -> Option<&'static str> {
        matches!(self, Self::Start | Self::Response | Self::End).then(|| self.name())
    }
}

impl Game {
    pub fn phase_name(&self) -> &'static str {
        if self.funding.is_some() && self.winner.is_none() {
            return "choice";
        }
        if self.phase == Phase::Run
            && let Some(r) = &self.run
        {
            return r.phase.decision();
        }
        if self.phase == Phase::Choice
            && self.prompt.is_some_and(|p| {
                p.effect == trace7_cards::Effect::Aside(trace7_cards::selection::Aside::Access)
            })
        {
            return "access";
        }
        self.phase.name()
    }

    pub fn window(&self) -> Option<&'static str> {
        if self.funding.is_some() {
            return None;
        }
        if self.phase == Phase::Run {
            return self.run.as_ref()?.phase.paid();
        }
        if self.combined {
            return Some("response");
        }
        self.phase.window()
    }
    pub fn combined(&self) -> bool {
        self.combined
    }

    pub(crate) fn paid(&self, side: Side, out: &mut Vec<Action>) {
        match side {
            Corp => self.corp_paid(out),
            Runner => runner::paid(self, out),
        }
    }

    pub fn can_combine(&self) -> bool {
        if self.phase != Phase::Response || self.side != self.active {
            return false;
        }
        if self.passed {
            return true;
        }
        let mut other = Vec::new();
        self.paid(self.side.other(), &mut other);
        other.push(Action::Continue);
        !priority::smart_stop(self, self.side.other(), "response", &other)
    }

    /// Only after confirming the responder has passed or preauthorized
    /// passing. A paid play reopens priority instead of spending the click.
    pub fn combine(&mut self) -> Result<()> {
        if !self.can_combine() {
            return Err("Unresolved priority window");
        }
        self.phase = Phase::Action;
        self.passed = false;
        self.combined = true;
        Ok(())
    }

    pub fn actions(&self) -> Vec<Action> {
        if let Some(pending) = &self.funding
            && self.winner.is_none()
        {
            return pending.actions();
        }
        if let Some(pending) = &self.prevention {
            return pending.actions(self);
        }
        let mut out = Vec::new();
        match self.phase {
            Phase::Finished => {}
            Phase::RaidPayout => {
                use trace7_heist::Payload::*;
                out.extend([Action::RaidPayout(Sell), Action::RaidPayout(Publish)]);
            }
            Phase::Mulligan => out.extend([Action::Keep, Action::Mulligan]),
            Phase::Start | Phase::Response | Phase::End => {
                if let Some(question) = self.start_question() {
                    question.options(self, &mut out);
                }
                self.paid(self.side, &mut out);
                out.push(Action::Continue);
            }
            Phase::Choice => self.prompt_options(&mut out),
            Phase::Replace => self.replace_options(&mut out),
            Phase::Runner => runner::options(self, &mut out),
            Phase::Run => run::actions(self, &mut out),
            Phase::Discard => {
                out.extend(
                    self.player(self.side)
                        .hand
                        .iter()
                        .filter(|p| !self.selected.contains(&p.uid))
                        .map(|p| Action::Discard(p.uid)),
                );
            }
            Phase::Action => {
                let p = self.player(self.side);
                if p.clicks > 0 {
                    out.push(Action::Credit);
                    if !p.deck.is_empty() && (self.side == Corp || !self.runner_state.draw_blocked)
                    {
                        out.push(Action::Draw);
                    }
                    match self.side {
                        Corp => self.corp_options(&mut out),
                        Runner => runner::options(self, &mut out),
                    }
                }
                if p.clicks == 0 {
                    out.push(Action::EndTurn);
                }
                if self.different_action {
                    out.retain(|action| self.unused_action(action));
                } else if self.combined {
                    self.paid(self.side, &mut out);
                }
            }
        }
        out
    }

    /// A rejected operation cannot partially pay a cost or consume entropy.
    pub fn apply(&mut self, action: Action) -> Result<()> {
        self.apply_and_offer(action).map(drop)
    }

    /// Deliver the exact menu that passed the progression check. This
    /// avoids a second enumeration of board targets and nameable prints.
    pub fn apply_and_offer(&mut self, action: Action) -> Result<Vec<Action>> {
        self.perform(action, Batch::Single)
    }

    pub fn apply_break(
        &mut self,
        action: Action,
        ice: &str,
        rows: Vec<usize>,
    ) -> Result<Vec<Action>> {
        let batch = run::Batch::new(self, &action, ice, rows)?;
        self.perform(action, Batch::Break(batch))
    }

    pub(crate) fn perform(&mut self, action: Action, batch: Batch) -> Result<Vec<Action>> {
        if self.winner.is_some() || self.chance.is_none() || !self.actions().contains(&action) {
            return Err("Invalid or stale action");
        }
        let mut next = self.clone();
        next.revealed.clear();
        next.corp_look.clear();
        next.runner_look.clear();
        match batch {
            Batch::Single => next.advance(action)?,
            Batch::Picks(picks) => {
                next.selected.extend(picks);
                next.advance(action)?;
            }
            Batch::Break(breaks) => {
                next.advance(action)?;
                breaks.finish(&mut next)?;
            }
            Batch::Order(order) => {
                next.schedule(order)?;
                next.advance(action)?;
            }
        }
        let offer = next.resolve_forced()?;
        next.observe_raid();
        next.generation = next.generation.checked_add(1).ok_or("Decision limit")?;
        if next.winner.is_none() && offer.is_empty() {
            return Err("Unresolved decision");
        }
        *self = next;
        Ok(offer)
    }

    /// A sole mandatory target with no cost or loss can resolve inside
    /// its parent move. Manual windows retain every explicit selection.
    /// Unknown effects, private reveals and optional decisions always stop.
    fn resolve_forced(&mut self) -> Result<Vec<Action>> {
        for _ in 0..128 {
            if self.funding.is_none() {
                self.settle()?;
            }
            let menu = self.actions();
            let forced = match menu.as_slice() {
                [Action::Runner(runner::Choice::Pick(uid) | runner::Choice::Host(uid))] => {
                    runner::forced(self, *uid)
                }
                [Action::Runner(runner::Choice::Resource(runner::resource::Choice::Card(_)))] => {
                    matches!(self.runner_pending.as_ref(), Some(runner::Pending::Resource(p))
                        if matches!(p.question, runner::resource::Question::Recover { top:true }))
                }
                [Action::Select(_)] if self.phase == Phase::Run => {
                    self.run.as_ref().is_some_and(|r| {
                        matches!(
                            r.phase,
                            run::Window::Pick(
                                trace7_cards::ice::Pick::RemoveHeap
                                    | trace7_cards::ice::Pick::Advance
                            )
                        )
                    })
                }
                [Action::Select(_)] => self.prompt.is_some_and(|p| p.forced_target(self)),
                [
                    Action::Install {
                        uid,
                        server: Some(server),
                        cost: 0,
                    },
                ] if self.phase == Phase::Choice => self.uncontested_destination(*uid, server),
                _ => false,
            };
            if !forced || self.manual_windows[self.side as usize] {
                return Ok(menu);
            }
            self.advance(menu.into_iter().next().ok_or("Missing forced choice")?)?;
        }
        Err("Too many forced selections")
    }

    pub(crate) fn advance(&mut self, action: Action) -> Result<()> {
        if let Action::Funding(amount) = action {
            return pay::resume(self, amount);
        }
        if self.phase != Phase::Run && pay::reserve(self, &action) {
            return Ok(());
        }
        if self.prevention.is_some() {
            return self.answer_prevention(action);
        }
        if self.phase == Phase::Choice {
            return self.respond(action);
        }
        if self.phase == Phase::Run {
            return run::apply(self, action);
        }
        if self.phase == Phase::Replace {
            return self.replace(action);
        }
        if self.phase == Phase::Runner {
            return runner::resolve(self, &action);
        }
        if matches!(self.phase, Phase::Start | Phase::End) && action != Action::Continue {
            if let Some(question) = self.start_question()
                && let Some(answer) = question.queue(self, &action)
            {
                self.start_answer = Some(answer);
                return self.pass();
            }
            self.interrupt_start(&action);
        }
        let seat = self.side;
        let paid_runner = seat == Runner
            && matches!(action,Action::Ability{uid,index} if runner::is_paid(self,uid,index));
        let paid_corp = seat == Corp
            && matches!(action,Action::Ability{uid,index} if corp_extra::is_paid(self,uid,index));
        if self.combined
            && (paid_runner
                || paid_corp
                || matches!(
                    action,
                    Action::Rez { .. } | Action::Score(_) | Action::Encounter(_)
                ))
        {
            self.phase = Phase::Response;
        }
        if seat == Corp && (self.combined || self.phase == Phase::Action) && !paid_corp {
            self.record_corp_action(&action);
        }
        self.combined = false;
        if action != Action::Continue {
            self.passed = false;
        }
        match action {
            Action::RaidPayout(payout) => self.choose_payout(payout)?,
            Action::Keep | Action::Mulligan => {
                if action == Action::Mulligan {
                    self.deal(seat)?;
                }
                if seat == Corp {
                    self.side = Runner;
                } else if self.is_prep_raid() {
                    // The opening choice already belongs to the first Runner turn.
                    self.start_turn_windows(Runner)?;
                } else {
                    // Both identities apply their setup instructions once,
                    // after both seats have finished their opening choices.
                    for side in [Corp, Runner] {
                        let setup = crate::bonus::printed(&self.player(side).identity);
                        if setup.starting_credits != 0 {
                            self.gain(side, setup.starting_credits)?;
                        }
                        self.bad_pub = self
                            .bad_pub
                            .checked_add(setup.starting_bad_pub)
                            .ok_or("Bad publicity limit")?;
                    }
                    self.begin_turn(Corp)?;
                }
            }
            Action::Continue => self.pass()?,
            Action::EndTurn => {
                self.player_mut(seat).clicks = 0;
                let event = if seat == Corp {
                    Event::CorpActionPhaseEnded
                } else {
                    Event::RunnerActionPhaseEnded
                };
                if self.matches_trigger(&self.corp.identity, event) {
                    self.trigger(self.corp.identity.uid, event)?;
                }
                self.discard_step()?;
                if seat == Corp {
                    self.scored_reactions(Event::ScoredActionPhaseEnded, true)?;
                }
            }
            Action::Discard(uid) => {
                self.selected.push(uid);
                self.discard_step()?;
            }
            Action::Credit | Action::Draw => {
                self.spend(seat, 1)?;
                // Suspend any draw selection at the following response window.
                self.after_action()?;
                if seat == Corp {
                    runner::notify(self, Event::CorpBasicCreditOrDraw)?;
                }
                if action == Action::Credit {
                    self.gain(seat, 1)?;
                    if seat == Runner {
                        self.trigger_rezzed_roots(Event::RunnerCreditAction)?;
                    }
                } else {
                    let n = if seat == Runner {
                        runner::basic_draw(self)?
                    } else {
                        1
                    };
                    self.draw(seat, n)?;
                    if seat == Corp
                        && self.winner.is_none()
                        && runner::bonuses(self).any(|m| m == cards::Modifier::RevealBasicCorpDraw)
                        && let Some(p) = self.corp.hand.last()
                    {
                        self.revealed.push(p.id);
                    }
                }
            }
            Action::Run(server) => {
                self.spend(Runner, 1)?;
                run::start(self, &server, None, cards::Run::ANY)?;
            }
            Action::Encounter(_) => run::apply(self, action)?,
            _ if seat == Runner => runner::resolve(self, &action)?,
            _ => self.corp_apply(action)?,
        }
        Ok(())
    }
    pub fn after_action(&mut self) -> Result<()> {
        if self.winner.is_none() {
            self.phase = Phase::Response;
            self.passed = false;
            self.combined = false;
            self.side = self.active;
        }
        Ok(())
    }
    pub(crate) fn begin_turn(&mut self, seat: Side) -> Result<()> {
        self.serial += 1;
        self.start_turn_windows(seat)
    }
    fn start_turn_windows(&mut self, seat: Side) -> Result<()> {
        self.scored_points = 0;
        self.scored_this_turn = false;
        self.central_extra_access = 0;
        self.received_tag = false;
        self.acted = false;
        self.traced = false;
        self.scoring_blocked = false;
        self.advance_blocked = false;
        self.skip_discard = false;
        self.runner_state.draw_blocked = false;
        if seat == Corp {
            self.runner_state.hand_penalty = 0;
        }
        if let Some(history) = &mut self.repeats {
            history.clear();
        }
        self.operation_played = false;
        self.different_action = false;
        self.installed_hq = false;
        self.installed_roots.clear();
        self.removed_tag = false;
        self.agenda_op_credit = false;
        self.installed_ice = false;
        self.added_archives = false;
        self.active = seat;
        self.side = seat;
        self.phase = Phase::Start;
        self.start_interrupted = false;
        self.start_answer = None;
        self.passed = false;
        if seat == Corp {
            self.turn += 1;
            self.successful_last_turn = !self.successful.is_empty();
            std::mem::swap(&mut self.successful_servers_last_turn, &mut self.successful);
            self.blocked_breaks.clear();
            self.ran_last_turn = !self.ran.is_empty();
            self.stolen_last_turn = self.stolen_this_turn;
            self.last_stolen_points = self.stolen_points;
            self.interference_last_turn = self.stolen_this_turn || self.trashed_corp_this_turn;
        }
        self.successful.clear();
        self.ran.clear();
        self.runner_state.damage_hits = 0;
        self.runner_state.damage_attempts = 0;
        self.runner_state.ice_rezzed = false;
        self.runner_state.assignments.clear();
        self.runner_state.event_played = false;
        self.runner_state.mark_success = false;
        self.runner_state.installed_virus = false;
        self.runner_state.mark_run_ended = false;
        self.runner_state.installed_spend = false;
        self.runner_state.event_trashed = false;
        self.runner_state.trashed_installed = false;
        self.runner_state.trashed_program = false;
        self.breached.clear();
        self.archives_revealed.clear();
        self.stolen_this_turn = false;
        self.purged = false;
        self.stolen_points = 0;
        self.trashed_corp_this_turn = false;
        let base = if seat == Corp {
            self.corp_clicks()
                + self
                    .runner_bonuses()
                    .map(|b| b.opposing_clicks)
                    .sum::<i16>()
        } else {
            4 + self.runner_bonuses().map(|b| b.clicks).sum::<i16>()
        };
        let clicks = base + std::mem::take(&mut self.next_clicks);
        self.player_mut(seat).clicks = u8::try_from(clicks.max(0)).map_err(|_| "Click limit")?;
        Ok(())
    }
    fn pass(&mut self) -> Result<()> {
        if !self.passed {
            self.passed = true;
            self.side = self.side.other();
            return Ok(());
        }
        self.passed = false;
        self.side = self.active;
        match self.phase {
            Phase::Start => {
                self.after_action()?;
                if self.active == Corp {
                    self.queue.push(effects::Task::MandatoryDraw);
                    runner::notify(self, Event::OpponentTurnStarted)?;
                    self.corp_start_triggers()?;
                } else {
                    self.queue_corp_observers();
                    runner::start(self)?;
                }
                self.resolve_start_answer()?;
            }
            Phase::Response => self.phase = Phase::Action,
            Phase::End => {
                // Finish all end-of-turn decisions before resetting the
                // active side or expiring this turn's flags.
                self.queue.push(effects::Task::EndTurn);
                runner::turn_end(self)?;
                if self.active == Runner {
                    self.secret_server = None;
                    self.trigger(self.corp.identity.uid, Event::RunnerTurnEnded)?;
                }
                if self.active == Corp {
                    let scored: Vec<_> = self
                        .corp
                        .scored
                        .iter()
                        .filter(|p| p.agenda > 0)
                        .map(|p| p.uid)
                        .collect();
                    for uid in scored.into_iter().rev() {
                        self.trigger(uid, Event::DiscardEnded)?;
                    }
                    self.scored_reactions(Event::ScoredTurnEnded, false)?;
                    self.trigger_rezzed_roots(Event::TurnEnded)?;
                    if self.matches_trigger(&self.corp.identity, Event::DiscardEnded) {
                        self.trigger(self.corp.identity.uid, Event::DiscardEnded)?;
                    }
                    if self.corp.discard.iter().any(|p| !p.faceup) {
                        self.trigger(self.corp.identity.uid, Event::EndWithFacedownArchives)?;
                    }
                }
                self.resolve_start_answer()?;
            }
            _ => return Err("No paid window"),
        }
        Ok(())
    }
    pub fn hand_limit(&self, seat: Side) -> usize {
        if seat == Runner {
            return runner::hand_size(self);
        }
        (5 + self.corp_hand_sources().map(|(_, n)| n).sum::<i16>()).max(0) as usize
    }
    pub(crate) fn discard_step(&mut self) -> Result<()> {
        let side = self.active;
        if self.skip_discard {
            self.phase = Phase::End;
            return Ok(());
        }
        if side == Runner && runner::grip_limit(self) < 0 {
            self.win(Corp, "flatline");
            return Ok(());
        }
        if self.player(side).hand.len() > self.hand_limit(side) + self.selected.len() {
            self.phase = Phase::Discard;
            return Ok(());
        }
        for uid in std::mem::take(&mut self.selected) {
            let mut p = self.take(uid)?;
            p.faceup = side == Runner;
            if !p.faceup {
                self.rotate(&mut p);
            }
            self.discard_card(p);
        }
        self.phase = Phase::End;
        Ok(())
    }
}
