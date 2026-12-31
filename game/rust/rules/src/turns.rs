use super::*;
use crate::{priority::PaidWindow, resolution::Answer};
use Side::{Corp, Runner};

mod decision;
#[cfg(feature = "test-fixtures")]
pub use decision::Snapshot as DecisionSnapshot;
pub use decision::{DecisionMode, DecisionPoint, Selection as DecisionSelection};

pub(crate) enum Batch {
    Single,
    ImplicitPass,
    KeepPass,
    Review(Option<(Uid, Uid)>),
    ReverseGroups,
    Picks(Vec<Uid>),
    EventNames(Vec<PrintId>),
    Discards(Vec<Uid>),
    Install(Vec<Uid>),
    DeclineArchives(run::Declines),
    Break(run::Batch),
    Funding(Vec<(String, i16)>),
    Order(triggers::Schedule),
}

impl Batch {
    fn automatic(action: &Action) -> Self {
        if *action == Action::Continue {
            Self::ImplicitPass
        } else {
            Self::Single
        }
    }
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Mulligan => "mulligan",
            Self::Start => PaidWindow::Start.key(),
            Self::Response => PaidWindow::Response.key(),
            Self::Action => "action",
            Self::End => PaidWindow::End.key(),
            Self::Discard | Self::RaidPayout => "choice",
            Self::Run => "run",
            Self::Finished => "finished",
            Self::Replace | Self::Runner | Self::Choice => "choice",
        }
    }
    fn paid_window(self) -> Option<PaidWindow> {
        match self {
            Self::Start => Some(PaidWindow::Start),
            Self::Response => Some(PaidWindow::Response),
            Self::End => Some(PaidWindow::End),
            _ => None,
        }
    }
}

impl Game {
    pub fn phase_name(&self) -> &'static str {
        if self.funding.is_some() && !self.is_finished() {
            return "choice";
        }
        if self.phase == Phase::Run
            && let Some(r) = &self.run
        {
            return r.phase.decision();
        }
        if self.aside_access_decision() {
            return "access";
        }
        self.phase.name()
    }

    fn aside_access_decision(&self) -> bool {
        self.phase == Phase::Choice
            && self.prompt.is_some_and(|p| {
                p.effect == trace7_cards::Effect::Aside(trace7_cards::selection::Aside::Access)
            })
    }

    /// The Runner is deciding whether to steal, trash or leave this card.
    /// A reaction or payment can keep the access open without offering it.
    pub fn access_decision(&self) -> bool {
        self.side == Runner
            && !self.answer_overlay()
            && (self.aside_access_decision()
                || self.phase == Phase::Run
                    && self
                        .run
                        .as_ref()
                        .is_some_and(|r| r.phase == run::Window::Access))
    }

    pub fn window(&self) -> Option<&'static str> {
        self.paid_window().map(PaidWindow::key)
    }

    pub fn action_decision(&self) -> bool {
        !self.answer_overlay() && self.phase == Phase::Action
    }

    pub fn movement_decision(&self) -> bool {
        !self.answer_overlay()
            && self.phase == Phase::Run
            && self.run.as_ref().is_some_and(|r| {
                matches!(
                    r.phase,
                    run::Window::Movement | run::Window::JackOut | run::Window::Inward
                )
            })
    }

    pub fn paid_window(&self) -> Option<PaidWindow> {
        if self.funding.is_some() {
            return None;
        }
        if self.phase == Phase::Run {
            return self.run.as_ref()?.phase.paid();
        }
        if self.combined {
            return Some(PaidWindow::Response);
        }
        self.phase.paid_window()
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
        self.can_combine_with(priority::Mode::Smart)
    }

    pub(crate) fn can_combine_with(&self, responder: priority::Mode) -> bool {
        if self.phase != Phase::Response || self.side != self.active || self.funding.is_some() {
            return false;
        }
        if self.passed || responder == priority::Mode::Pass {
            return true;
        }
        if responder != priority::Mode::Smart {
            return false;
        }
        let mut other = Vec::new();
        self.paid(self.side.other(), &mut other);
        other.push(Action::Continue);
        !priority::smart_stop(self, self.side.other(), PaidWindow::Response, &other)
    }

    /// Only after confirming the responder has passed or preauthorized
    /// passing. A paid play reopens priority instead of spending the click.
    pub fn combine(&mut self) -> Result<()> {
        self.combine_with(priority::Mode::Smart)
    }

    pub fn combine_with(&mut self, responder: priority::Mode) -> Result<()> {
        if !self.can_combine_with(responder) {
            return Err("Unresolved priority window");
        }
        if self.active == Runner && !self.passed && responder == priority::Mode::Smart {
            self.narrow_corp_response();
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
            || self.is_finished()
            || self.run.is_some()
            || self.distinct_action_from.is_some()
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
        let phase = match self.answer_owner() {
            Some(Answer::Funding) => return self.funding.as_ref().unwrap().actions(),
            Some(Answer::Prevention) => return self.prevention.as_ref().unwrap().actions(self),
            owner => owner.and_then(Answer::phase).unwrap_or(self.phase),
        };
        let mut out = Vec::new();
        match phase {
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
                out.extend(self.discard_candidates().map(|p| Action::Discard(p.uid)));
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
                    if shortcuts && let Some(question) = self.start_question() {
                        question.options(self, &mut out);
                    }
                }
                if self.distinct_action_from.is_some() {
                    out.retain(|action| self.repeated_action_source(action).is_none());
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
                if self.distinct_action_from.is_none() && self.combined {
                    self.paid(self.side, &mut out);
                }
            }
        }
        if shortcuts
            && matches!(phase, Phase::Runner | Phase::Choice)
            && self.side == Runner
            && self.automation().smart(Runner)
        {
            self.runner_declines(&mut out);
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
        let batch = Batch::automatic(&action);
        self.perform(action, batch)
    }

    /// Return the assignment that the Runner will see. The request still
    /// authenticates the original partition and the reversal independently.
    pub fn reversed_partition(&self, action: &Action) -> Option<Action> {
        use crate::corp_extra::orders::Choice::Partition;
        let Action::CorpChoice(Partition(mask)) = action else {
            return None;
        };
        let split = crate::corp_extra::partition(self, self.prompt?.source)?;
        Some(Action::CorpChoice(Partition(split.complement(*mask))))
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

    /// A complete allocation answers one bill, even if paying it opens
    /// another question for the same player and the same credit source.
    pub fn apply_funding(
        &mut self,
        action: Action,
        parts: Vec<(String, i16)>,
    ) -> Result<Vec<Action>> {
        self.perform(action, Batch::Funding(parts))
    }

    pub(crate) fn perform(&mut self, action: Action, batch: Batch) -> Result<Vec<Action>> {
        let mut next = self.candidate(&action, &batch)?;
        let offer = next.resolve_offered(action, batch)?;
        *self = next;
        Ok(offer)
    }

    pub(crate) fn candidate(&self, action: &Action, batch: &Batch) -> Result<Self> {
        if self.is_finished() || self.chance.is_none() {
            return Err("Invalid or stale action");
        }
        let mut next = self.clone();
        if let Batch::Picks(picks) = batch {
            // All copies were in the initial offer. Staging one can still
            // exclude a different copy of its title from the next menu.
            for (i, &uid) in picks.iter().enumerate() {
                if i > 0 && !next.actions().contains(&Action::Select(uid)) {
                    return Err("Invalid card selection");
                }
                next.selected.push(uid);
            }
        }
        if !next.actions().contains(action) {
            return Err("Invalid or stale action");
        }
        next.known_pick = self.announced_pick(action);
        Ok(next)
    }

    // Setup resolves in seat order. A Corp installation may suspend before
    // the Runner identity has done anything, including granting bad publicity.
    fn apply_starting_bonus(&mut self, side: Side) -> Result<()> {
        let identity = &self.player(side).identity;
        let setup = crate::bonus::printed(identity);
        if setup.starting_credits == 0 && setup.starting_bad_pub == 0 {
            return Ok(());
        }
        self.start_card(identity.uid);
        if setup.starting_credits != 0 {
            self.gain(side, setup.starting_credits)?;
        }
        if setup.starting_bad_pub != 0 {
            self.bad_pub = self
                .bad_pub
                .checked_add(setup.starting_bad_pub)
                .ok_or("Bad publicity limit")?;
            self.record_occurrence(Occurrence::BadPublicity(i16::from(setup.starting_bad_pub)));
        }
        Ok(())
    }

    pub(crate) fn open_first_turn(&mut self) -> Result<()> {
        self.apply_starting_bonus(Runner)?;
        self.prepare_starting_cards()?;
        self.begin_turn(Corp)
    }

    /// Both callers own the candidate exclusively. On error the entire
    /// candidate is dropped, including any partially consumed entropy.
    fn resolve_offered(&mut self, action: Action, batch: Batch) -> Result<Vec<Action>> {
        self.revealed.clear();
        self.looks.iter_mut().for_each(Vec::clear);
        let action = run::prepare_offer(self, action)?;
        match batch {
            Batch::Single | Batch::ImplicitPass | Batch::KeepPass => {
                if matches!(batch, Batch::KeepPass) {
                    if action != Action::Continue {
                        return Err("Invalid or stale input");
                    }
                    self.keep_turn_pass()?;
                }
                let explicit = !matches!(batch, Batch::ImplicitPass);
                if action == Action::Continue {
                    if explicit {
                        self.remember_corp_response();
                        self.remember_response();
                    } else if self.kept_start() {
                        // An explicitly remembered start pass covers this
                        // same offer after the mandatory draw. Other
                        // automatic passes give no such permission.
                        self.remember_response();
                    }
                }
                if explicit
                    && action == Action::Continue
                    && self.phase == Phase::Run
                    && self.paid_window().is_some()
                {
                    // Only the Corp's own pass can probe a queued Runner
                    // choice. An automatic pass inside the Runner's move
                    // exposes nothing new to its author. Hidden stops and
                    // skips are handled separately by the timing policy.
                    if self.side == Corp && self.passed && self.movement_queued(Runner) {
                        self.disclose();
                    }
                    priority::record_pass(self);
                }
                self.advance(action)?;
            }
            Batch::Review(target) => {
                if let Some(pair) = target {
                    self.runner_state.program_target = Some(pair);
                } else {
                    self.runner_state.review_programs = true;
                }
                self.advance(action)?;
            }
            Batch::DeclineArchives(declines) => self.apply_declines(declines)?,
            Batch::ReverseGroups => {
                self.advance(self.reversed_partition(&action).ok_or("Not a partition")?)?;
            }
            Batch::Install(order) => self.resolve_install_plan(action, order)?,
            Batch::Discards(ids) => self.commit_discards(action, ids)?,
            Batch::Picks(_) => self.advance(action)?,
            Batch::EventNames(suffix) => {
                // Follow the same creation and privacy path as individual
                // answers. Resolve the opening deal once, after the last one.
                self.advance(action)?;
                for id in suffix {
                    self.advance(Action::Name(id))?;
                }
            }
            Batch::Funding(parts) => {
                let Action::Funding(amount) = action else {
                    return Err("Invalid payment");
                };
                pay::resume(self, amount, Some(&parts))?;
            }
            Batch::Break(mut breaks) => {
                self.advance_with_break(action, Some(&mut breaks))?;
                breaks.finish(self)?;
            }
            Batch::Order(order) => {
                self.schedule(order)?;
                self.advance(action)?;
            }
        }
        let offer = self.resolve_forced()?;
        if !self.answer_overlay() && matches!(self.phase, Phase::Response | Phase::Action) {
            self.observed.finish_action();
        }
        self.known_pick = None;
        self.observe_settlement();
        self.generation = self.generation.checked_add(1).ok_or("Decision limit")?;
        if !self.is_finished() && offer.is_empty() {
            return Err("Unresolved decision");
        }
        Ok(offer)
    }

    /// A continuation may reach a second prompt in the same command.
    /// Refresh knowledge without opening another decision or journal.
    pub(crate) fn observe_settlement(&mut self) {
        if !self.revealed.is_empty() || self.looks.iter().any(|looks| !looks.is_empty()) {
            self.disclose();
        }
        self.observe_raid();
        self.observed.check_grip_size(self.runner.hand.len());
    }

    /// A sole mandatory target with no cost or loss can resolve inside
    /// its parent move. Manual windows retain every explicit selection.
    /// Unknown effects, private reveals and optional decisions always stop.
    pub(crate) fn resolve_forced(&mut self) -> Result<Vec<Action>> {
        for _ in 0..128 {
            self.settle()?;
            self.validate_answers()?;
            if self.funding.is_none() && matches!(self.phase, Phase::Action | Phase::Response) {
                self.first_action_open = false;
            }
            let menu = self.actions();
            if self.at_recovery_stop(&menu) {
                return Ok(menu);
            }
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
        self.settle()?;
        self.validate_answers()?;
        Ok(self.actions())
    }

    pub(crate) fn advance(&mut self, action: Action) -> Result<()> {
        self.advance_with_break(action, None)
    }

    pub(crate) fn advance_with_break(
        &mut self,
        action: Action,
        plan: Option<&mut run::Batch>,
    ) -> Result<()> {
        if let Action::Funding(amount) = action {
            return pay::resume(self, amount, None);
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
                Action::Ability { uid, index }
                    if self
                        .piece(*uid)
                        .and_then(|p| self.printed_ability(p, *index))
                        .is_some_and(|text| text.ability.is_expend()) =>
                {
                    self.start_source(*uid, Cause::Expend)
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
                | Action::Trash { .. }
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
        match self.answer_owner() {
            Some(Answer::Funding) => return Err("Unresolved allocation"),
            Some(Answer::Prevention) => return self.answer_prevention(action),
            Some(Answer::Prompt) => {
                if self.start_answer.as_ref().is_some_and(|a| a.changed) {
                    self.start_answer = None;
                }
                return self.respond(action);
            }
            Some(Answer::Replacement) => return self.replace(action),
            Some(Answer::Runner) => return runner::resolve(self, &action),
            Some(Answer::Entry | Answer::Break) => {
                return run::apply_with_break(self, action, plan);
            }
            Some(Answer::Raid) | None => {}
        }
        if self.phase == Phase::Run {
            return run::apply_with_break(self, action, plan);
        }
        if self.phase == Phase::Action
            && action != Action::EndTurn
            && let Some(answer) = self.start_question().and_then(|q| q.queue(self, &action))
        {
            return self.end_with_answer(answer);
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
        self.first_action_open = false;
        let paid_runner = seat == Runner
            && matches!(action,Action::Ability{uid,index} if runner::is_paid(self,uid,index));
        let paid_corp = seat == Corp
            && matches!(action,Action::Ability{uid,index} if corp_extra::is_paid(self,uid,index));
        // Preserve the origin before entering Response to resolve a paid
        // ability. A play in a split window resets both sides' passes. A
        // play from the combined action menu rechecks the inactive seat's
        // quote, just like spending a click from that same menu.
        let from_action = self.phase == Phase::Action;
        let split_response = self.phase == Phase::Response;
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
            self.runner_state.run_responses.clear();
        }
        if (self.combined || self.phase == Phase::Action) && !paid_corp && !paid_runner {
            if seat == Corp {
                self.operation_window = false;
            }
            self.record_click_action(&action)?;
        }
        self.combined = false;
        if action != Action::Continue {
            if seat == Corp || !from_action {
                self.corp_response_pass = None;
            }
            if seat == Corp && self.active == Corp && !split_response {
                self.before_corp_play();
            } else {
                self.response_pass = None;
            }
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
                    // A prep raid skips the Corp's first turn. Its mulligan
                    // occupies serial 1, then the Runner starts at serial 2
                    // in round 1 just as on a regular table.
                    self.begin_turn(Runner)?;
                } else {
                    self.apply_starting_bonus(Corp)?;
                    if self.matches_trigger(&self.corp.identity, crate::Event::Setup) {
                        self.queue.push(crate::effects::Task::OpenFirstTurn);
                        self.trigger(self.corp.identity.uid, crate::Event::Setup)?;
                    } else {
                        self.open_first_turn()?;
                    }
                }
            }
            Action::Continue => self.pass()?,
            Action::EndTurn => {
                self.player_mut(seat).clicks = 0;
                self.finish_action_phase()?;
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
                        self.trigger_rezzed_roots_on(
                            Event::RunnerCreditAction,
                            Some(self.runner.identity.uid),
                        )?;
                    }
                } else if seat == Runner {
                    let n = runner::basic_draw(self)?;
                    self.draw(seat, n)?;
                } else {
                    self.basic_corp_draw()?;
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
        if !self.is_finished() {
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
        self.corp_response_pass = None;
        if seat == Runner {
            self.response_pass = None;
        }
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
        self.first_action_open = false;
        self.traced = false;
        // The Corp's opening paid window still belongs to the restriction.
        // Keep these locks until the mandatory draw actually begins.
        self.score_locks
            .retain(|lock| lock.scope == crate::ScoreScope::ScoreAndRezUntilCorp);
        for lock in &mut self.score_locks {
            lock.declaration = None;
        }
        self.advance_blocked = false;
        self.skip_discard = false;
        self.runner_state.draw_blocked = false;
        self.runner_state.turn_strength.clear();
        self.runner_state.turn_pump.clear();
        self.runner_state.turn_grip.clear();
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
        self.repeat_spend.clear();
        if let Some(history) = &mut self.repeats {
            history.clear();
        }
        self.operation_played = false;
        self.play_rewards.clear();
        self.distinct_action_from = None;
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
        self.runner_state.run_responses.clear();
        self.runner_state.damage_attempts = 0;
        self.runner_state.tag_attempts = 0;
        self.runner_state.ice_rezzed = false;
        self.runner_state.assignments.clear();
        self.runner_state.painted.clear();
        self.runner_state.primary_types.clear();
        self.printed_ice_locks.clear();
        self.runner_state.no_rez.clear();
        self.runner_state.no_access.clear();
        self.runner_state.rez_observers.clear();
        self.runner_state.gained_virus.clear();
        self.runner_state.event_played = false;
        self.runner_state.played_run = None;
        // End-of-turn instructions can still inspect the previous mark.
        self.runner_state.mark = None;
        self.runner_state.mark_success = false;
        self.runner_state.subroutine_success = false;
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
            self.runner_clicks_per_turn()
        };
        let clicks = base + std::mem::take(&mut self.next_clicks);
        self.player_mut(seat).clicks = u8::try_from(clicks.max(0)).map_err(|_| "Click limit")?;
        Ok(())
    }
    fn runner_clicks_per_turn(&self) -> i16 {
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
    }

    /// All pending losses are one event. Preview only its incremental
    /// impact on the current public board, including the first refund.
    pub(crate) fn denied_runner_clicks(&self, count: u8) -> u8 {
        let limit = self
            .runner_clicks_per_turn()
            .saturating_add(self.next_clicks)
            .clamp(0, i16::from(u8::MAX)) as u8;
        let due = self.runner.start_loss;
        let lost = due.saturating_add(count).min(limit) - due.min(limit);
        if due > 0 || lost == 0 {
            return lost;
        }
        runner::bonuses(self).fold(lost, |n, m| match m {
            cards::Modifier::RefundLostClicks(k) => n.saturating_sub(k),
            _ => n,
        })
    }

    fn pass(&mut self) -> Result<()> {
        if !self.passed {
            self.passed = true;
            self.side = self.side.other();
            return Ok(());
        }
        self.passed = false;
        self.side = self.active;
        self.runner_state.damage_window = false;
        self.runner_state.run_responses.clear();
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
                // Turn-end instructions resolve active side first. Queue
                // the opponent underneath them so an interrupted order
                // cannot expose a later derez or identity effect early.
                if self.active == Corp {
                    runner::turn_end(self)?;
                }
                if self.active == Runner {
                    self.secret_server = None;
                }
                self.queue_corp_end();
                if self.active == Runner {
                    runner::turn_end(self)?;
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
        // A credit-based base can already reach the stat limit. Combine
        // increases and reductions before applying the same bound as Grip.
        let bonus: i32 = self.corp_hand_sources().map(|(_, n)| i32::from(n)).sum();
        crate::bounded_stat(5 + bonus).max(0) as usize
    }
    fn discard_candidates(&self) -> impl Iterator<Item = &Piece> {
        self.player(self.side)
            .hand
            .iter()
            .filter(|p| !self.selected.contains(&p.uid))
    }

    // Bind the signed first choice and all further handles against the same hand.
    // Provisional selections stay in hand until the complete ordered group commits.
    pub fn check_discards(&self, action: &Action, ids: &[String]) -> Result<Vec<Uid>> {
        const COUNT: &str = "Choose exactly the required number of cards to discard";
        const INVALID: &str = "Invalid discard selection";
        if ids.is_empty() || self.discard_count(action) != Some(ids.len()) {
            return Err(COUNT);
        }
        let eligible = self
            .discard_candidates()
            .map(|p| (self.handle(p), p.uid))
            .collect::<Vec<_>>();
        let mut slots = Vec::with_capacity(ids.len());
        for id in ids {
            let uid = eligible.iter().find(|(s, _)| s == id).ok_or(INVALID)?.1;
            if slots.contains(&uid)
                || (slots.is_empty() && matches!(action,Action::Discard(first) if *first != uid))
            {
                return Err(COUNT);
            }
            slots.push(uid);
        }
        Ok(slots)
    }

    pub fn apply_discards(&mut self, action: Action, ids: &[String]) -> Result<Vec<Action>> {
        let slots = self.check_discards(&action, ids)?;
        self.perform(action, Batch::Discards(slots))
    }

    fn commit_discards(&mut self, action: Action, mut ids: Vec<Uid>) -> Result<()> {
        let side = self.side;
        if action == Action::EndTurn {
            self.advance(action)?;
            self.resolve_forced()?;
        }
        // A phase-end interrupt must never consume a selection meant for the
        // old hand. perform() rolls back the whole decision on any mismatch.
        let last = Action::Discard(ids.pop().ok_or("Missing discard")?);
        if self.side != side
            || self.phase != Phase::Discard
            || self.discard_count(&last) != Some(ids.len() + 1)
            || !ids
                .iter()
                .all(|&uid| self.discard_candidates().any(|p| p.uid == uid))
            || !self.actions().contains(&last)
        {
            return Err("Invalid discard selection");
        }
        self.selected.extend(ids);
        self.advance(last)
    }

    /// Both a terminal operation and a voluntary end reach this boundary.
    /// The hand limit is evaluated after the entire reaction window, even
    /// when an action-end effect interrupts the transition with a question.
    pub(crate) fn finish_action_phase(&mut self) -> Result<()> {
        let event = self.action_end_event();
        self.queue.push(effects::Task::BeginDiscard);
        if self.matches_trigger(&self.corp.identity, event) {
            self.trigger(self.corp.identity.uid, event)?;
        }
        match self.active {
            Runner => runner::notify(self, event),
            Corp => {
                self.scored_reactions(Event::ScoredActionPhaseEnded, true)?;
                self.trigger_rezzed_roots(event)
            }
        }
    }

    pub(crate) fn discard_step(&mut self) -> Result<()> {
        self.start_interrupted = false;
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
