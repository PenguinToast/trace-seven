//! A public question can be answered while passing priority. The answer
//! belongs to one physical source. Resolve it through the ordinary prompt
//! only after both players pass and the full set of offers still agrees.
use crate::runner::Pending;
use crate::terms::same_offers;
use crate::{Action, Event, Game, Phase, Result, Side::Corp, Uid, corp_extra, definition};
use serde::{Deserialize, Serialize};
use trace7_cards::{Effect, RunnerEffect, TurnQuestion, selection::RunnerPile};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub source: Uid,
    pub event: Event,
    /// The declaration and effective print distinguish the same Yes/No or
    /// server menu reused by a different instruction after a rules change.
    pub key: TurnQuestion,
    print: crate::PrintId,
    advancement: i16,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Answer {
    pub question: Question,
    pub selection: Action,
    options: Vec<Action>,
    pub interrupted: bool,
    pub changed: bool,
    pub intervened: Option<Uid>,
}

impl Question {
    pub(crate) fn for_card(g: &Game, p: &crate::Piece, event: Event) -> Option<Self> {
        let print = g.ability_print(p);
        let mut triggers = definition(print)?.triggers.iter().filter(|t| t.on == event);
        let trigger = triggers.next()?;
        if triggers.next().is_some() {
            return None;
        }
        let key = trigger.preview_key()?;
        if let Some(guard) = trigger.preview_guard()
            && !guard(&g.card_context(p, event))
        {
            return None;
        }
        Some(Self {
            source: p.uid,
            event,
            key,
            print,
            advancement: g.advancement(p),
        })
    }

    /// A final paid action and its preview share one action menu. The
    /// actual trigger, after the action phase ends, is a separate choice.
    pub fn preview_phase(self) -> &'static str {
        match self.event {
            Event::RunnerActionPhaseEnded => Phase::Action.name(),
            _ => Phase::Choice.name(),
        }
    }

    pub(crate) fn enabled(self, g: &Game) -> bool {
        let Some(p) = g.piece(self.source) else {
            return false;
        };
        g.matches_trigger(p, self.event) && g.trigger_available(self.source, self.event)
    }

    /// The real effect may ask directly or allocate a runner continuation.
    /// Project the same typed value before consent. Only declared questions
    /// are eligible, so previewing never executes an effect or exposes a draw.
    pub fn instruction(self) -> Effect {
        match self.key {
            TurnQuestion::Reward => Effect::Runner(RunnerEffect::Reward),
            TurnQuestion::Instruction(Effect::Runner(RunnerEffect::TakeHeld)) => {
                Effect::RunnerPile(RunnerPile::RetrieveHosted(self.source))
            }
            TurnQuestion::Instruction(effect) => effect,
            _ => Effect::Resolve(self.event),
        }
    }

    pub fn runner_pending(self) -> Option<Pending> {
        let source = self.source;
        let Effect::Runner(effect) = self.instruction() else {
            return None;
        };
        Some(match effect {
            RunnerEffect::BoardTarget => Pending::BoardTarget { source, paid: None },
            RunnerEffect::TradeRig => Pending::TradeRig { source },
            RunnerEffect::Reward => Pending::Reward { source },
            RunnerEffect::TrashInstalled => Pending::TrashInstalled { source },
            RunnerEffect::OptionalRun(target) => Pending::OptionalRun { source, target },
            _ => return None,
        })
    }

    fn matches_runner(self, g: &Game) -> bool {
        match (self.runner_pending(), &g.runner_pending) {
            (
                Some(Pending::BoardTarget { source, paid: None }),
                Some(Pending::BoardTarget {
                    source: actual,
                    paid: None,
                }),
            )
            | (Some(Pending::TradeRig { source }), Some(Pending::TradeRig { source: actual }))
            | (Some(Pending::Reward { source }), Some(Pending::Reward { source: actual }))
            | (
                Some(Pending::TrashInstalled { source }),
                Some(Pending::TrashInstalled { source: actual }),
            ) => source == *actual,
            (
                Some(Pending::OptionalRun { source, target }),
                Some(Pending::OptionalRun {
                    source: actual,
                    target: destination,
                }),
            ) => source == *actual && target == *destination,
            _ => false,
        }
    }

    pub fn options(self, g: &Game, out: &mut Vec<Action>) {
        // Some optional costs can be paid with no useful target. Their
        // card-owned policy may hide the spend but cannot invalidate it.
        let optional_spend = definition(self.print)
            .and_then(|d| d.reaction(self.event))
            .is_some_and(|r| r.decline_when_unavailable);
        if !self.enabled(g) && !optional_spend {
            out.push(Action::Answer(false));
        } else if let Some(pending) = self.runner_pending() {
            crate::runner::pending_options(g, &pending, out);
        } else {
            match self.instruction() {
                Effect::Corp(effect) => corp_extra::options(g, self.source, effect, out),
                Effect::OptionalDraw(_) | Effect::CompanionUpkeep => {
                    out.extend([Action::Answer(true), Action::Answer(false)])
                }
                Effect::RunnerPile(rule) => {
                    crate::effects::pile::options(g, self.source, rule, out)
                }
                Effect::Resolve(event) => g.card_options(self.source, event, out),
                _ => (),
            }
        }
    }

    fn current(self, g: &Game) -> bool {
        g.piece(self.source)
            .and_then(|p| Self::for_card(g, p, self.event))
            == Some(self)
    }

    pub fn queue(self, g: &Game, selection: &Action) -> Option<Box<Answer>> {
        let mut options = Vec::new();
        self.options(g, &mut options);
        options.contains(selection).then(|| {
            Box::new(Answer {
                question: self,
                selection: selection.clone(),
                options,
                interrupted: false,
                changed: false,
                intervened: None,
            })
        })
    }
}

impl Game {
    pub fn set_start_smart(&mut self, smart: [bool; 2]) {
        self.start_smart = Some(smart);
    }

    pub fn smart_start(&self) -> bool {
        self.start_smart.map_or_else(
            || self.automation().smart(self.side),
            |seats| seats[self.side as usize],
        )
    }

    pub fn start_question(&self) -> Option<Question> {
        let enabled = if self.phase == Phase::End {
            self.automation().smart(self.side)
        } else {
            self.smart_start()
        };
        if !enabled || self.kept_start() {
            return None;
        }
        let question = self.legal_start_question()?;
        if crate::effects::Prompt::forced_target_for(self, question.source, question.instruction())
        {
            // A single mandatory target resolves through the same ordinary
            // prompt. No extra priority stop is warranted to select it.
            let mut options = Vec::new();
            question.options(self, &mut options);
            if matches!(options.as_slice(), [Action::Select(_)]) {
                return None;
            }
        }
        Some(question)
    }

    /// Determined entirely by the game state. Preview timing may hide
    /// this shortcut, but it cannot change the eventual trigger or answer.
    pub(crate) fn legal_start_question(&self) -> Option<Question> {
        if self.side != self.active
            || self.queued_start().is_some()
            || self.funding.is_some()
            || self.prevention.is_some()
        {
            return None;
        }
        fn single<T>(mut sources: impl Iterator<Item = T>) -> Option<T> {
            let first = sources.next()?;
            sources.next().is_none().then_some(first)
        }
        let (p, event) = match (self.phase, self.active) {
            (Phase::Start, Corp) => {
                single(self.corp_start_sources().map(|p| (p, Event::TurnStarted)))?
            }
            (Phase::Start, _) => single(
                crate::runner::active(self)
                    .filter(|p| self.matches_trigger(p, Event::TurnStarted))
                    .map(|p| (p, Event::TurnStarted)),
            )?,
            (Phase::End, Corp) => {
                if !self.deferred_derezzes.is_empty() {
                    return None;
                }
                single(self.corp_end_sources())?
            }
            (Phase::End, _) => {
                let trigger = single(self.runner_end_triggers())?;
                (self.piece(trigger.source)?, trigger.event)
            }
            (Phase::Action, crate::Side::Runner)
                if self.runner.clicks == 0 && self.this_turn.distinct_action_from.is_none() =>
            {
                let event = Event::RunnerActionPhaseEnded;
                if self.matches_trigger(&self.corp.identity, event) {
                    return None;
                }
                single(
                    crate::runner::active(self)
                        .filter(|p| self.matches_trigger(p, event))
                        .map(|p| (p, event)),
                )?
            }
            _ => return None,
        };
        let q = Question::for_card(self, p, event)?;
        if event == Event::TurnStarted && !q.enabled(self) {
            return None;
        }
        Some(q)
    }

    pub fn queued_start(&self) -> Option<(Uid, &Action)> {
        let pending = self.start_answer.as_ref()?;
        (!pending.interrupted).then_some((pending.question.source, &pending.selection))
    }

    pub(super) fn validate_start_answer(&self) -> Result<()> {
        let Some(answer) = &self.start_answer else {
            return Ok(());
        };
        // A paid intervention can suspend at a different prompt. The
        // interrupted answer is then only a private notice to the actor.
        if !answer.interrupted
            && (!matches!(self.phase, Phase::Start | Phase::End)
                || self.side == self.active
                || !self.passed
                || !answer.options.contains(&answer.selection)
                || self.piece(answer.question.source).is_none())
        {
            return Err("Invalid pending turn-start answer");
        }
        Ok(())
    }

    pub(super) fn interrupt_start(&mut self, action: &Action) {
        self.start_interrupted = true;
        if self.side == self.active {
            self.start_answer = None;
        } else if let Some(answer) = self.start_answer.as_mut() {
            answer.interrupted = true;
            if let Action::Ability { uid, .. } = action {
                answer.intervened = Some(*uid);
            }
        }
    }

    pub(super) fn resolve_start_answer(&mut self) -> Result<()> {
        let Some(answer) = self.start_answer.take() else {
            return Ok(());
        };
        if answer.interrupted {
            return Ok(());
        }
        let question = answer.question;
        let event = question.event;
        self.disclose();
        self.settle()?;
        let expected = question.instruction();
        let runner = self.phase == Phase::Runner && question.matches_runner(self);
        let same_source = self.side == self.active
            && (runner || self.prompt.is_some_and(|p| p.source == question.source));
        if same_source
            && (runner
                || self.prompt.is_some_and(|p| {
                    p.effect == expected
                        && (p.event == Some(event)
                            || matches!(
                                expected,
                                Effect::OptionalDraw(_)
                                    | Effect::RunnerPile(_)
                                    | Effect::CompanionUpkeep
                            ))
                }))
            && question.current(self)
            && same_offers(&answer.options, self.actions())
        {
            // The early reply only passed priority. Now that the real menu
            // matches, give it the same funding path as a direct answer.
            self.advance(answer.selection)?;
            self.queue.answer_committed = true;
        } else if same_source {
            let mut stale = answer;
            stale.changed = true;
            stale.interrupted = true;
            self.start_answer = Some(stale);
        }
        Ok(())
    }

    /// The Runner has already received final paid priority. End the action
    /// phase normally, then commit only to the exact question offered there.
    pub(super) fn end_with_answer(&mut self, answer: Box<Answer>) -> Result<()> {
        self.advance(Action::EndTurn)?;
        self.start_answer = Some(answer);
        self.resolve_start_answer()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Side::Runner,
        corp_extra::orders::Choice,
        test_support::{install, restore, table},
        view::view,
    };
    use Action::{Continue, CorpChoice};

    fn opening() -> (Game, Uid) {
        let mut g = table();
        let uid = install(&mut g, "the_holo_man");
        g.manual_windows = [false, true];
        g.begin_turn(Corp).unwrap();
        (g, uid)
    }

    #[test]
    fn zero_click_preview_keeps_the_action_address_until_the_trigger_opens() {
        let mut g = table();
        let uid = install(&mut g, "cacophony");
        g.piece_mut(uid).unwrap().power = 2;
        g.manual_windows = [false; 2];
        g.runner.clicks = 0;
        g.phase = Phase::Response;
        g.combine().unwrap();
        let menu = g.actions();
        let projected = view(&g, Runner, &menu);
        let observed = g.observe(Runner, &menu).unwrap();
        assert_eq!(projected["phase"], "action");
        assert_eq!(observed.phase, "action");
        assert_eq!(observed.window, Some("response"));
        assert_eq!(projected["earlyChoice"]["id"], "cacophony");
        assert!(observed.offers.iter().any(|o| o.early_answer));
        assert!(menu.contains(&Action::EndTurn));
        let mut resumed = restore(&g);
        resumed.apply(Action::EndTurn).unwrap();
        let menu = resumed.actions();
        let actual = resumed.observe(Runner, &menu).unwrap();
        assert_eq!(actual.phase, "choice");
        assert!(!actual.offers.iter().any(|o| o.early_answer));
        assert_eq!(view(&resumed, Runner, &menu)["phase"], "choice");
        assert_eq!(resumed.piece(uid).unwrap().power, 2);
    }

    #[test]
    fn a_public_draw_offer_waits_for_priority_and_survives_a_checkpoint() {
        let mut g = table();
        let uid = install(&mut g, "csr_campaign");
        g.manual_windows = [false, true];
        g.begin_turn(Corp).unwrap();
        assert_eq!(g.start_question().unwrap().source, uid);
        let menu = g.actions();
        let rendered = view(&g, Corp, &menu);
        let observed = g.observe(Corp, &menu).unwrap();
        assert_eq!(observed.phase, rendered["phase"]);
        assert_eq!(observed.window, Some("start-window"));
        assert_eq!(
            observed.focus.as_ref().unwrap().uid,
            rendered["focus"]["uid"]
        );
        let legal = g.observe(Corp, &g.legal_actions()).unwrap();
        assert_eq!(legal.phase, "start-window");
        assert!(legal.focus.is_none());
        for yes in [true, false] {
            let i = menu.iter().position(|a| *a == Action::Answer(yes)).unwrap();
            assert_eq!(rendered["actions"][i]["pickPurpose"], "draw");
            assert_eq!(
                observed.offers[i].pick_purpose,
                Some(crate::terms::PickPurpose::Draw)
            );
            assert_eq!(observed.offers[i].question, Some(TurnQuestion::Draw(1)));
        }
        let before = g.corp.hand.len();
        let mut declined = g.clone();
        g.apply(Action::Answer(true)).unwrap();
        declined.apply(Action::Answer(false)).unwrap();
        assert_eq!(g.corp.hand.len(), before);
        assert_eq!(
            view(&g, Runner, &g.actions()),
            view(&declined, Runner, &declined.actions())
        );
        let mut g = restore(&g);
        for (state, answer) in [(&g, "Yes"), (&declined, "No")] {
            assert_eq!(
                view(state, Corp, &[])["earlyChoice"]["answer"],
                serde_json::json!({"key":"@join", "args":{
                    "0":{"key":"Draw a card?"}, "1":{"key":answer}, "separator":" · "
                }})
            );
        }
        g.apply(Continue).unwrap();
        declined.apply(Continue).unwrap();
        assert_eq!(g.corp.hand.len(), before + 2);
        assert_eq!(declined.corp.hand.len(), before + 1);
        assert!(g.prompt.is_none());
    }

    #[test]
    fn ordering_income_before_a_damage_trigger_changes_the_outcome() {
        let mut g = table();
        let damage = install(&mut g, "bladderwort");
        let income = install(&mut g, "refuge_campaign");
        g.corp.credits = 3;
        g.begin_turn(Corp).unwrap();
        g.apply(Continue).unwrap();
        g.apply(Continue).unwrap();
        let before = g.runner.hand.len();
        let mut safe = g.clone();
        g.apply(Action::Select(damage)).unwrap();
        safe.apply(Action::Select(income)).unwrap();
        assert_eq!((g.corp.credits, safe.corp.credits), (6, 6));
        assert_eq!(g.runner.hand.len(), before - 1);
        assert_eq!(safe.runner.hand.len(), before);
    }

    #[test]
    fn queued_answer_is_private_and_resumes_before_the_mandatory_draw() {
        let (mut g, grid) = opening();
        let n = g.corp.hand.len();
        let mut declined = g.clone();
        declined.apply(Action::Answer(false)).unwrap();
        g.apply(CorpChoice(Choice::MoveTo("rd".into()))).unwrap();
        assert_eq!(
            view(&g, Runner, &g.actions()),
            view(&declined, Runner, &declined.actions())
        );
        assert_eq!(view(&g, Corp, &[])["earlyChoice"]["state"], "queued");
        assert_eq!(g.server("hq").unwrap().root[0].uid, grid);
        assert_eq!(g.corp.hand.len(), n);
        let mut g = restore(&g);
        g.apply(Continue).unwrap();
        assert_eq!(g.server("rd").unwrap().root[0].uid, grid);
        assert_eq!(g.corp.hand.len(), n + 1);
        assert!(g.prompt.is_none() && g.start_answer.is_none());
        declined.apply(Continue).unwrap();
        assert_eq!(declined.server("hq").unwrap().root[0].uid, grid);
    }

    #[test]
    fn reordered_start_targets_keep_the_answer_but_a_changed_offer_reopens_it() {
        let (mut g, grid) = opening();
        let selection = CorpChoice(Choice::MoveTo("rd".into()));
        g.apply(selection.clone()).unwrap();
        // Simulate a saved prompt from a different display ordering.
        g.start_answer.as_mut().unwrap().options.reverse();
        let mut changed = restore(&g);
        let mut reordered = restore(&g);
        reordered.apply(Continue).unwrap();
        assert!(reordered.prompt.is_none());
        assert_eq!(reordered.server("rd").unwrap().root[0].uid, grid);

        // The chosen action still exists, but an unrelated destination
        // disappeared. Duplicating the chosen row must not hide the change.
        let answer = changed.start_answer.as_mut().unwrap();
        let other = answer
            .options
            .iter_mut()
            .find(|a| **a != selection)
            .unwrap();
        *other = selection.clone();
        changed.apply(Continue).unwrap();
        assert_eq!(changed.prompt.unwrap().source, grid);
        assert_eq!(changed.server("hq").unwrap().root[0].uid, grid);
        assert!(changed.actions().contains(&selection));
    }

    #[test]
    fn a_paid_intervention_cancels_the_intent_and_reopens_the_live_decision() {
        let (mut g, grid) = opening();
        let draw = install(&mut g, "stoneship_chart_room");
        g.apply(CorpChoice(Choice::MoveTo("rd".into()))).unwrap();
        g.apply(Action::Ability {
            uid: draw,
            index: 0,
        })
        .unwrap();
        assert!(g.queued_start().is_none());
        assert_eq!(view(&g, Corp, &[])["earlyChoice"]["state"], "interrupted");
        let mut g = restore(&g);
        g.apply(Continue).unwrap();
        g.apply(Continue).unwrap();
        assert_eq!(g.prompt.unwrap().source, grid);
        assert_eq!(g.server("hq").unwrap().root[0].uid, grid);
        g.apply(CorpChoice(Choice::MoveTo("archives".into())))
            .unwrap();
        assert_eq!(g.server("archives").unwrap().root[0].uid, grid);
    }

    #[test]
    fn previews_never_preempt_manual_priority_or_order_other_triggers() {
        let (mut g, _) = opening();
        g.set_start_smart([false, true]);
        assert_eq!(g.actions(), vec![Continue]);
        let pass = g.legal_actions();
        let question = g.legal_start_question();
        assert_eq!(pass, vec![Continue]);
        g.set_start_smart([true, true]);
        assert!(g.start_question().is_some());
        assert_eq!(g.start_question(), question);
        assert_eq!(g.legal_actions(), pass);
        let campaign = install(&mut g, "nico_campaign");
        g.piece_mut(campaign).unwrap().credits = 9;
        assert!(g.start_question().is_none());
    }

    #[test]
    fn an_install_turn_draw_and_upkeep_must_reach_the_same_order_after_restore() {
        for companion in ["fencer_fueno", "mystic_maemi"] {
            let mut g = table();
            g.phase = Phase::End;
            g.runner.clicks = 0;
            g.manual_windows = [false; 2];
            let upkeep = install(&mut g, companion);
            g.piece_mut(upkeep).unwrap().credits = 3;
            let draw = install(&mut g, "the_class_act");
            // The same pair on a later turn earns only the upkeep.
            assert_eq!(g.start_question().unwrap().source, upkeep);
            g.piece_mut(draw).unwrap().installed = g.serial;
            assert!(g.start_question().is_none());
            assert!(!g.actions().contains(&Action::Answer(true)));
            let mut g = restore(&g);
            assert!(g.start_question().is_none());
            g.apply(Continue).unwrap();
            g.apply(Continue).unwrap();
            let order = |source| Action::Runner(crate::runner::Choice::Order(source));
            let actions = g.actions();
            assert!(actions.contains(&order(draw)) && actions.contains(&order(upkeep)));
            let mut g = restore(&g);
            let grip = g.runner.hand.len();
            g.apply(order(upkeep)).unwrap();
            assert_eq!(g.prompt.unwrap().source, upkeep);
            assert_eq!(g.runner.hand.len(), grip);
        }
    }

    #[test]
    fn an_upgrade_sharing_the_campus_window_blocks_either_preanswer() {
        let mut g = table();
        g.active = Corp;
        g.side = Corp;
        g.phase = Phase::End;
        g.corp.identity.id = crate::id("melies_u_only_the_brightest").unwrap();
        let campus = g.legal_start_question().unwrap();
        assert_eq!(campus.source, g.corp.identity.uid);
        assert_eq!(campus.event, Event::TurnEnded);

        let upgrade = install(&mut g, "adrian_seis");
        assert!(g.legal_start_question().is_none());
        g.piece_mut(upgrade).unwrap().rezzed = false;
        assert_eq!(g.legal_start_question(), Some(campus));
    }
}

#[cfg(test)]
mod confirmations;
