use super::*;
use Side::{Corp, Runner};

pub(crate) enum Batch {
    Single,
    ImplicitPass,
    ReverseGroups,
    Picks(Vec<Uid>),
    Install(Vec<Uid>),
    DeclineArchives(run::Declines),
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
    /// A direct response races the active seat's click. It can only
    /// separate a combined offer, never an action-only menu after both
    /// passes. The active seat gets its ordinary first response priority.
    pub fn reopen_response(&mut self, responder: Side) -> Result<()> {
        if !self.combined
            || self.phase != Phase::Action
            || self.funding.is_some()
            || self.side != self.active
            || self.side == responder
            || self.winner.is_some()
            || self.run.is_some()
            || self.different_action
        {
            return Err("The paid window has closed");
        }
        self.combined = false;
        self.phase = Phase::Response;
        self.passed = false;
        Ok(())
    }

    /// Legal decisions at the current priority boundary. Excludes optional
    /// shortcuts such as pre-answering a question in a paid window.
    pub fn legal_actions(&self) -> Vec<Action> {
        self.enumerate(false)
    }

    /// Interactive offers include pre-authorized shortcuts. Resolution
    /// still requires the underlying legal transition and its full cost.
    pub fn actions(&self) -> Vec<Action> {
        self.enumerate(true)
    }

    fn enumerate(&self, shortcuts: bool) -> Vec<Action> {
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
                if shortcuts && let Some(question) = self.start_question() {
                    question.options(self, &mut out);
                }
                self.paid(self.side, &mut out);
                out.push(Action::Continue);
            }
            Phase::Choice => self.prompt_options(&mut out),
            Phase::Replace => self.replace_options(&mut out),
            Phase::Runner => runner::options(self, &mut out),
            Phase::Run if shortcuts => run::offers(self, &mut out),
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
                    if !p.deck.is_empty() && (self.side == Corp || self.runner_draw_limit() != 0) {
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
                }
                if self.side == Runner
                    && !self.acted
                    && runner::bonuses(self).any(|m| m == trace7_cards::Modifier::FirstActionRun)
                {
                    let starts_run = |a: &Action| {
                        matches!(a, Action::Run(_))
                            || matches!(a,Action::Play{uid,..} if
                        self.runner.hand.iter().any(|p|p.uid==*uid && p.id.card().has_subtype("run")))
                    };
                    if out.iter().any(starts_run) {
                        out.retain(starts_run);
                    }
                }
                if !self.different_action && self.combined {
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

    /// A skipped priority window did not offer the player a choice. Advance
    /// the same legal pass without recording consent for a later prompt.
    pub fn apply_automatic(&mut self, action: Action) -> Result<Vec<Action>> {
        if action == Action::Continue {
            self.perform(action, Batch::ImplicitPass)
        } else {
            self.apply_and_offer(action)
        }
    }

    /// Swap the two group labels on a legal partition, retaining the same
    /// signed action as the ordinary presentation of that partition.
    pub fn apply_reverse_groups(&mut self, action: Action) -> Result<Vec<Action>> {
        self.perform(action, Batch::ReverseGroups)
    }

    pub fn check_break_plan(&self, action: &Action, ice: &str, rows: Vec<usize>) -> Result<()> {
        run::Batch::new(self, action, ice, rows).map(drop)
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
        next.known_pick = self.announced_pick(&action);
        next.revealed.clear();
        next.looks.iter_mut().for_each(Vec::clear);
        let action = run::prepare_offer(&mut next, action)?;
        match batch {
            Batch::Single | Batch::ImplicitPass => {
                if matches!(batch, Batch::Single)
                    && action == Action::Continue
                    && next.phase == Phase::Run
                    && next.window().is_some()
                {
                    // Only the Corp's own pass can probe a queued Runner
                    // choice. An automatic pass inside the Runner's move
                    // exposes nothing new to its author. Hidden stops and
                    // skips are handled separately by the timing policy.
                    if next.side == Corp && next.passed && next.movement_queued(Runner) {
                        next.disclose();
                    }
                    priority::record_pass(&mut next);
                }
                next.advance(action)?;
            }
            Batch::DeclineArchives(declines) => next.apply_declines(declines)?,
            Batch::ReverseGroups => {
                use crate::corp_extra::orders::Choice::Partition;
                let Action::CorpChoice(Partition(mask)) = action else {
                    return Err("Not a partition");
                };
                let split = self
                    .prompt
                    .and_then(|p| crate::corp_extra::partition(self, p.source))
                    .ok_or("Missing split instructions")?;
                next.advance(Action::CorpChoice(Partition(split.complement(mask))))?;
            }
            Batch::Install(order) => next.resolve_install_plan(action, order)?,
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
        if next.funding.is_none()
            && next.prevention.is_none()
            && matches!(next.phase, Phase::Response | Phase::Action)
        {
            next.observed.finish_action();
        }
        next.known_pick = None;
        if !next.revealed.is_empty() || next.looks.iter().any(|looks| !looks.is_empty()) {
            next.disclose();
        }
        next.observe_raid();
        next.observed.check_grip_size(next.runner.hand.len());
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
    pub(crate) fn resolve_forced(&mut self) -> Result<Vec<Action>> {
        for _ in 0..128 {
            if self.funding.is_none() {
                self.settle()?;
            }
            let menu = self.actions();
            if self.automation().smart(self.side)
                && matches!(self.phase, Phase::Choice | Phase::Runner)
                && priority::take_reaction(self, &menu)?
            {
                continue;
            }
            let Some(index) = self.automation().selection(&menu) else {
                return Ok(menu);
            };
            let selected = menu.into_iter().nth(index).ok_or("Missing forced choice")?;
            if self.activity.is_some()
                && let Action::Select(uid) | Action::Runner(crate::runner::Choice::Pick(uid)) =
                    &selected
            {
                self.record_forced_target(*uid);
            }
            self.advance(selected)?;
        }
        // Exhausting the automation budget must never undo a legal move.
        // Large piles can require more than 128 individual access decisions.
        if self.funding.is_none() {
            self.settle()?;
        }
        Ok(self.actions())
    }

    pub(crate) fn advance(&mut self, action: Action) -> Result<()> {
        if let Action::Funding(amount) = action {
            return pay::resume(self, amount);
        }
        // An answer, allocation or interrupt resumes its saved scope. Start a
        // new invocation only for a new action, before paying any of its costs.
        if self.activity.is_some() && self.funding.is_none() {
            match &action {
                // Runner installations share the play command. Only a
                // played operation or event opens a play invocation.
                Action::Play { uid, .. }
                    if self.piece(*uid).is_some_and(|p| {
                        matches!(p.id.card().kind, Kind::Operation | Kind::Event)
                    }) =>
                {
                    self.start_source(*uid, Cause::Play)
                }
                Action::Ability { uid, .. }
                | Action::Play { uid, .. }
                | Action::Rez { uid, .. } => self.start_card(*uid),
                Action::Keep | Action::Mulligan => self.start_rule(Rule::Mulligan),
                Action::EndTurn => self.start_rule(Rule::Turn),
                // Host or destination choices belong to the suspended
                // operation, including any install discount or tax.
                Action::Install { .. } if self.phase == Phase::Action => {
                    self.start_rule(Rule::Install)
                }
                // Score ownership is decided while the agenda is installed.
                // Revealing a facedown agenda in the score area cannot turn
                // the earlier, anonymous decision into a card activation.
                Action::Score(uid) if self.piece(*uid).is_some_and(|p| p.faceup || p.rezzed) => {
                    self.start_card(*uid)
                }
                Action::Credit
                | Action::Draw
                | Action::Advance(_)
                | Action::Score(_)
                | Action::Trash(_)
                | Action::Purge => self.start_rule(Rule::Action),
                Action::RemoveTag => self.start_rule(Rule::RemoveTag {
                    price: self.remove_tag_price(),
                }),
                _ => (),
            }
            if self.phase == Phase::Action
                && let Action::Install { uid, .. } | Action::Ability { uid, .. } = &action
            {
                self.queue.click_target(*uid);
            }
        }
        if self.phase != Phase::Run && pay::reserve(self, &action)? {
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
        // Pending event prompts above resume their originating action. A
        // fresh action or priority choice closes first-click refunds.
        self.runner_state.action_income.clear();
        self.runner_state.first_action_open = false;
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
        if self.phase == Phase::Action && !matches!(action, Action::Continue | Action::EndTurn) {
            self.observed.begin_action();
        }
        if self.combined && self.phase == Phase::Action {
            self.runner_state.damage_window = false;
        }
        if seat == Corp && (self.combined || self.phase == Phase::Action) && !paid_corp {
            self.operation_window = false;
            self.record_corp_action(&action);
        }
        self.combined = false;
        if action != Action::Continue {
            self.response_pass = None;
            self.passed = false;
        }
        match action {
            Action::RaidPayout(payout) => self.choose_payout(payout)?,
            Action::Keep | Action::Mulligan => {
                if action == Action::Mulligan {
                    self.record_occurrence(crate::Occurrence::Mulligan(seat));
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
                        if setup.starting_credits != 0 || setup.starting_bad_pub != 0 {
                            self.start_card(self.player(side).identity.uid);
                        }
                        if setup.starting_credits != 0 {
                            self.gain(side, setup.starting_credits)?;
                        }
                        self.bad_pub = self
                            .bad_pub
                            .checked_add(setup.starting_bad_pub)
                            .ok_or("Bad publicity limit")?;
                        if setup.starting_bad_pub > 0 {
                            self.record_occurrence(Occurrence::BadPublicity(i16::from(
                                setup.starting_bad_pub,
                            )));
                        }
                    }
                    if self.matches_trigger(&self.corp.identity, crate::Event::Setup) {
                        self.queue.push(crate::effects::Task::OpenFirstTurn);
                        self.trigger(self.corp.identity.uid, crate::Event::Setup)?;
                    } else {
                        self.prepare_starting_cards()?;
                        self.begin_turn(Corp)?;
                    }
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
                if seat == Runner {
                    // End-of-actions effects can still draw or shift the hand
                    // limit, so compute discards after those responses.
                    self.queue.push(effects::Task::BeginDiscard);
                    runner::notify(self, event)?;
                } else {
                    self.discard_step()?;
                    self.scored_reactions(Event::ScoredActionPhaseEnded, true)?;
                    self.trigger_rezzed_roots(event)?;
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
                        self.reveal_by_corp(p.id);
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
        self.runner_state
            .temporary_blanks
            .retain(|(_, _, until, _)| *until >= self.serial);
        self.runner_state
            .muted
            .retain(|&(_, turn)| turn >= self.serial);
        if seat == Corp {
            self.expire_lockdown()?;
        }
        self.operation_window = false;
        self.start_turn_windows(seat)
    }
    fn start_turn_windows(&mut self, seat: Side) -> Result<()> {
        self.response_pass = None;
        if seat == Runner && self.active == Corp {
            self.runner_state.last_corp_score = self.scored_this_turn;
        }
        self.runner_state.click_losses = 0;
        self.scored_points = 0;
        self.scored_this_turn = false;
        self.scored_older_agenda = false;
        self.runner_state.memory_loss = None;
        self.central_extra_access = 0;
        self.received_tag = false;
        self.acted = false;
        self.traced = false;
        if seat == Corp {
            self.score_locks.clear();
        } else {
            self.score_locks
                .retain(|lock| lock.scope == crate::ScoreScope::ScoreAndRezUntilCorp);
            for lock in &mut self.score_locks {
                lock.declaration = None;
            }
        }
        self.advance_blocked = false;
        self.skip_discard = false;
        self.runner_state.draw_blocked = false;
        self.runner_state.turn_strength.clear();
        self.runner_state.turn_pump.clear();
        self.power_boosts.clear();
        self.runner_state.last_passed.clear();
        self.runner_state.next_boost = None;
        self.runner_state.boost_granted = false;
        self.runner_state.drawn = 0;
        self.runner_state.runs_blocked = false;
        self.runner_state.blocked_servers.clear();
        if seat == Runner {
            self.runner_state.expiring_installs.clear();
            self.runner_state.next_turn_hand_penalty = 0;
            self.runner_state.prevent_damage = false;
        }
        if seat == Corp {
            self.runner_state.hand_penalty = 0;
        }
        if let Some(history) = &mut self.repeats {
            history.clear();
        }
        self.operation_played = false;
        self.play_rewards.clear();
        self.different_action = false;
        self.installed_hq = false;
        self.installed_roots.clear();
        self.advanced_roots.clear();
        self.removed_tag = false;
        self.agenda_op_credit = false;
        self.corp_income = false;
        self.observed.new_turn();
        self.installed_ice = false;
        self.drew_corp = false;
        self.draw_batch = None;
        self.runner_state.basic_run = false;
        self.runner_state.encountered = false;
        self.runner_state.encounter_count = 0;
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
            self.trashed_corp_last_turn = self.trashed_corp_this_turn;
            self.last_stolen_points = self.stolen_points;
            self.interference_last_turn = self.stolen_this_turn || self.trashed_corp_this_turn;
        }
        self.start_rule(Rule::Turn);
        self.record_occurrence(Occurrence::Turn {
            side: seat,
            turn: self.turn,
        });
        self.successful.clear();
        self.ran.clear();
        self.runner_state.damage_hits = 0;
        self.runner_state.damage_points = 0;
        self.runner_state.damage_window = false;
        self.runner_state.damage_attempts = 0;
        self.runner_state.tag_attempts = 0;
        self.runner_state.ice_rezzed = false;
        self.runner_state.assignments.clear();
        self.runner_state.painted.clear();
        self.runner_state.primary_types.clear();
        self.printed_ice_locks.clear();
        self.runner_state.no_rez.clear();
        self.runner_state.no_access.clear();
        self.runner_state.access_from_heap.clear();
        self.runner_state.rez_observers.clear();
        self.runner_state.gained_virus.clear();
        self.runner_state.event_played = false;
        self.runner_state.played_run = None;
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
        self.stolen_outside_archives = false;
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
            let opposing = self
                .corp_sources()
                .filter_map(|p| crate::definition(p.id))
                .flat_map(|d| d.modifiers)
                .filter_map(|m| match m {
                    crate::cards::Modifier::RunnerClicks(n) => Some(*n),
                    _ => None,
                })
                .sum::<i16>();
            4 + opposing + self.runner_bonuses().map(|b| b.clicks).sum::<i16>()
        };
        let clicks = base + std::mem::take(&mut self.next_clicks);
        self.player_mut(seat).clicks = u8::try_from(clicks.max(0)).map_err(|_| "Click limit")?;
        Ok(())
    }
    fn pass(&mut self) -> Result<()> {
        self.remember_response();
        if !self.passed {
            self.passed = true;
            self.side = self.side.other();
            return Ok(());
        }
        self.passed = false;
        self.side = self.active;
        self.runner_state.damage_window = false;
        match self.phase {
            Phase::Start => {
                self.after_action()?;
                let side = self.active;
                let due = std::mem::take(&mut self.player_mut(side).start_loss);
                if due > 0 {
                    self.during_rule(Rule::Turn, |g| g.lose_clicks(side, due))?;
                }
                if self.active == Corp {
                    pay::corp::start(self);
                    self.queue.push(effects::Task::MandatoryDraw);
                    runner::notify(self, Event::OpponentTurnStarted)?;
                    self.corp_start_triggers()?;
                } else {
                    self.queue_corp_observers();
                    runner::start(self)?;
                }
                self.resolve_start_answer()?;
            }
            Phase::Response => {
                self.operation_window = false;
                self.phase = Phase::Action;
            }
            Phase::End => {
                // Finish all end-of-turn decisions before resetting the
                // active side or expiring this turn's flags.
                self.queue.push(effects::Task::EndTurn);
                self.queue_delayed_derezzes();
                runner::turn_end(self)?;
                let sources: Vec<_> = self
                    .servers
                    .iter()
                    .flat_map(|s| &s.ice)
                    .filter(|p| p.rezzed && self.matches_trigger(p, Event::TurnEnded))
                    .map(|p| p.uid)
                    .collect();
                for uid in sources {
                    self.trigger(uid, Event::TurnEnded)?;
                }
                if self.active == Runner {
                    self.secret_server = None;
                    self.trigger(self.corp.identity.uid, Event::RunnerTurnEnded)?;
                }
                if self.active == Corp {
                    let scored: Vec<_> = self
                        .corp
                        .scored
                        .iter()
                        .filter(|p| p.agenda > 0 && self.matches_trigger(p, Event::DiscardEnded))
                        .map(|p| p.uid)
                        .collect();
                    self.queue_triggers_on(Event::DiscardEnded, None, scored, Vec::new());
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
            self.fatal_hand_size(runner::grip_limit(self));
            return Ok(());
        }
        if self.player(side).hand.len() > self.hand_limit(side) + self.selected.len() {
            self.phase = Phase::Discard;
            return Ok(());
        }
        self.phase = Phase::End;
        self.discard_selected(side)
    }

    /// All cards leave the hand together. Reactions to discard run only
    /// after the last card has moved, including during a mid-run discard.
    pub(crate) fn discard_selected(&mut self, side: Side) -> Result<()> {
        let discarded = std::mem::take(&mut self.selected);
        if !discarded.is_empty() && self.phase == Phase::End {
            self.start_rule(Rule::Turn);
        }
        for &uid in &discarded {
            let mut p = self.take(uid)?;
            self.record_occurrence(Occurrence::DiscardedFromHand(crate::Source::from(&p)));
            p.faceup = side == Runner;
            if !p.faceup {
                self.rotate(&mut p);
            }
            self.discard_card(p);
        }
        // A card effect can force a discard during a run. Only the turn
        // discard step reports an additional aggregate announcement.
        if !discarded.is_empty() && self.phase == Phase::End {
            self.record_occurrence(Occurrence::Discard {
                side,
                count: discarded.len(),
            });
        }
        if side == Runner && !discarded.is_empty() {
            runner::install_from_discard(self, discarded)?;
        }
        Ok(())
    }
}

impl Game {
    /// The public action omits some rule values. Record a stable type name
    /// rather than depending on presentation order, captions or a wire key.
    pub fn playback_mode(&self, action: &Action) -> Option<String> {
        use crate::corp_extra::orders::Choice;
        self.prompt?;
        match action {
            Action::CorpChoice(Choice::Type(kind)) => Some(kind.name().to_owned()),
            Action::CorpChoice(Choice::Partition(mask) | Choice::ChooseGroup(mask)) => {
                Some(mask.to_string())
            }
            _ => None,
        }
    }
}
