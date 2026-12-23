//! A public question can be answered while passing priority. The answer
//! belongs to one physical source. Resolve it through the ordinary prompt
//! only after both players pass and the full set of offers still agrees.
use crate::terms::same_offers;
use crate::{Action, Event, Game, Phase, Result, Side::Corp, Uid, corp_extra, definition};
use serde::{Deserialize, Serialize};
use trace7_cards::{CorpEffect, Effect};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub source: Uid,
    // Existing orders store their typed effect. A card-owned yes/no prompt
    // is identified by source and TurnStarted, as in Effect::Resolve.
    pub effect: Option<CorpEffect>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Answer {
    pub question: Question,
    pub selection: Action,
    options: Vec<Action>,
    pub interrupted: bool,
    pub intervened: Option<Uid>,
}

impl Question {
    pub fn options(self, g: &Game, out: &mut Vec<Action>) {
        if let Some(effect) = self.effect {
            corp_extra::options(g, self.source, effect, out);
        } else {
            g.card_options(self.source, Event::TurnStarted, out);
        }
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
        self.legal_start_question()
    }

    /// Determined entirely by the game state. Preview timing may hide
    /// this shortcut, but it cannot change the eventual trigger or answer.
    pub(crate) fn legal_start_question(&self) -> Option<Question> {
        if self.side != self.active || self.start_answer.is_some() {
            return None;
        }
        if self.phase == Phase::End {
            // Only a single guaranteed public question may be answered now.
            // The queued reply stays private until all priority passes finish.
            let p = &self.corp.identity;
            if self.active != Corp
                || !self.matches_trigger(p, Event::DiscardEnded)
                || !self.trigger_available(p.uid, Event::DiscardEnded)
            {
                return None;
            }
            let mut triggers = definition(p.id)?
                .triggers
                .iter()
                .filter(|t| t.on == Event::DiscardEnded);
            let effect = triggers.next()?.public_question()?;
            return triggers.next().is_none().then_some(Question {
                source: p.uid,
                effect: Some(effect),
            });
        }
        if self.phase != Phase::Start {
            return None;
        }
        let p = if self.active == Corp {
            let mut sources = self.corp_start_sources();
            let source = sources.next()?;
            if sources.next().is_some() {
                return None;
            }
            source
        } else {
            let mut sources =
                crate::runner::active(self).filter(|p| self.matches_trigger(p, Event::TurnStarted));
            let source = sources.next()?;
            if sources.next().is_some() {
                return None;
            }
            source
        };
        if !self.trigger_available(p.uid, Event::TurnStarted) {
            return None;
        }
        let mut triggers = definition(p.id)?
            .triggers
            .iter()
            .filter(|t| t.on == Event::TurnStarted);
        let effect = triggers.next()?.public_question();
        // Multiple instructions may change the offer before it resolves.
        if triggers.next().is_some()
            || (effect.is_none() && !self.public_question(p.uid, Event::TurnStarted))
        {
            return None;
        }
        Some(Question {
            source: p.uid,
            effect,
        })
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
        self.disclose();
        let event = if self.phase == Phase::End {
            Event::DiscardEnded
        } else {
            Event::TurnStarted
        };
        self.settle()?;
        if self.side == self.active
            && self.prompt.is_some_and(|prompt| {
                prompt.source == answer.question.source
                    && prompt.event == Some(event)
                    && prompt.effect
                        == answer
                            .question
                            .effect
                            .map_or(Effect::Resolve(event), Effect::Corp)
            })
            && same_offers(&answer.options, self.actions())
        {
            self.respond(answer.selection)?;
        }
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
    fn a_public_draw_offer_waits_for_priority_and_survives_a_checkpoint() {
        let mut g = table();
        let uid = install(&mut g, "csr_campaign");
        g.manual_windows = [false, true];
        g.begin_turn(Corp).unwrap();
        assert_eq!(g.start_question().unwrap().source, uid);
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
}
