//! Rezzes that must happen before the next irreversible decision. These
//! compare only offers already available in the active Corp window.
use super::*;
use trace7_rules::{
    Side::Corp,
    cards::{
        CorpEffect, Event, Orders, effects,
        orders::{AgendaSource, Rule},
    },
};

fn relocates(id: PrintId) -> bool {
    effects(id, Event::TurnEnded).any(|fx| {
        matches!(
            fx,
            Effect::Corp(CorpEffect::Orders(Orders::Move { optional: true }))
        )
    })
}
fn tutor(id: PrintId) -> bool {
    effects(id, Event::ScoredFromServer)
        .any(|fx| matches!(fx, Effect::Corp(CorpEffect::OptionalSearchNonAgenda)))
}
fn protects_prize(s: &Server) -> bool {
    s.root
        .iter()
        .any(|p| p.id.is_some_and(|id| id.card().kind == Kind::Agenda))
}
impl Seat<'_> {
    pub(super) fn before_score_rez(&self, score: &Offer) -> Option<usize> {
        self.view
            .servers
            .iter()
            .find(|s| s.root.iter().any(|p| Some(&p.uid) == score.card.as_ref()))
            .and_then(|s| {
                self.view.offers.iter().position(|a| {
                    a.kind == "rez"
                        && a.id.is_some_and(tutor)
                        && s.root.iter().any(|p| Some(&p.uid) == a.card.as_ref())
                        && self.score_search(score.id, cost(a)).is_some()
                })
            })
            .or_else(|| self.magistrate_before_score(score))
            .or_else(|| self.install_before_score(score))
            .or_else(|| self.save_counter())
    }

    pub(super) fn scoring_window(&self) -> Option<usize> {
        if self.view.active != Corp || self.level != ARCHITECT || self.view.run.is_some() {
            return None;
        }
        if self.view.phase == "end-window" {
            return self.view.offers.iter().position(|a| {
                a.kind == "rez"
                    && a.id.is_some_and(relocates)
                    && self.view.servers.iter().any(|s| {
                        protects_prize(s) && !s.root.iter().any(|p| Some(&p.uid) == a.card.as_ref())
                    })
            });
        }
        let score = self.view.offers.iter().find(|a| a.kind == "score")?;
        self.before_score_rez(score)
    }

    pub(super) fn tactical_answer(&self, a: &Offer) -> Option<i64> {
        if self.level != ARCHITECT {
            return None;
        }
        let focus = self.view.focus.as_ref()?;
        let id = focus.id?;
        // Filtering at turn start also trashes cards. Preserve a facedown
        // agenda for a score that requires an untouched Archives this turn.
        if let Some(yes) = a.answer
            && definition(id)?
                .ai
                .iter()
                .any(|h| matches!(h, Hint::OptionalStartFilter { .. }))
            && self.view.corp.discard.iter().any(|p| {
                p.facedown_in_archives && p.id.is_some_and(|id| id.card().kind == Kind::Agenda)
            })
            && self
                .view
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .filter_map(|p| p.id)
                .flat_map(|id| effects(id, Event::Scored))
                .any(|e| {
                    matches!(
                        e,
                        Effect::Corp(CorpEffect::Orders(Orders::AddAgenda(
                            AgendaSource::FacedownArchives { unchanged: true }
                        )))
                    )
                })
        {
            return Some(if yes { 0 } else { 150 });
        }
        if effects(id, Event::Scored)
            .any(|e| matches!(e, Effect::Corp(CorpEffect::OptionalRecover)))
        {
            if let Some(yes) = a.answer {
                return Some(if yes { 130 } else { 0 });
            }
            if !self
                .hand
                .iter()
                .filter_map(|p| p.id)
                .any(|id| id.card().kind == Kind::Ice)
                && a.id.is_some_and(|id| id.card().kind == Kind::Ice)
            {
                return Some(189);
            }
        }
        if tutor(id) {
            if let Some(yes) = a.answer {
                return Some(if yes { 177 } else { 0 });
            }
            if let Some(goal) = self.score_search(None, 0) {
                return Some(if a.id == Some(goal) { 177 } else { 0 });
            }
        }
        if relocates(id) {
            let mut answers = self
                .view
                .servers
                .iter()
                .filter(|s| protects_prize(s) && !s.root.iter().any(|p| p.uid == focus.uid));
            if let Some(yes) = a.answer {
                return Some(if yes == answers.next().is_some() {
                    130
                } else {
                    0
                });
            }
            let dest = a.mode.as_ref().or(a.server.as_ref())?;
            return Some(if answers.any(|s| &s.id == dest) {
                148
            } else {
                0
            });
        }
        if matches!(definition(id)?.order_rule, Some(Rule::TrashFromHq { .. }))
            && self.view.runner.clicks == 0
            && self
                .view
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .filter(|p| !p.suppressed)
                .filter_map(|p| p.id)
                .flat_map(|id| effects(id, Event::Scored))
                .any(|e| {
                    matches!(
                        e,
                        Effect::Corp(CorpEffect::Orders(Orders::AddAgenda(
                            AgendaSource::FacedownArchives { .. }
                        )))
                    )
                })
            && self
                .hand
                .iter()
                .filter_map(|p| printed(p))
                .any(|c| c.kind == Kind::Agenda && c.points.unwrap_or(0) > 0)
        {
            if let Some(yes) = a.answer {
                return Some(if yes { 180 } else { 0 });
            }
            return Some(175 + i64::from(a.id?.card().points.unwrap_or(0)));
        }
        if matches!(definition(id)?.order_rule, Some(Rule::TrashFromHq { .. })) {
            if a.mode.as_deref() == Some("decline") || a.answer == Some(false) {
                return Some(7);
            }
            if self.hand.iter().any(|p| a.card.as_ref() == Some(&p.uid)) {
                return Some(160 - self.hq_preservation(a.id?));
            }
        }
        None
    }
}

impl Seat<'_> {
    pub(super) fn rd_redirect(&self, a: &Offer) -> bool {
        use trace7_rules::cards::Central;
        rules(a).is_some_and(|d| {
            d.modifiers.iter().any(|m| {
                matches!(
                    m,
                    Modifier::BreachInstead {
                        from: Central::Archives,
                        to: Central::Rd,
                        ..
                    }
                )
            })
        }) && self
            .remaining_corp_deck()
            .is_some_and(|deck| deck.keys().any(|id| id.card().kind == Kind::Agenda))
    }
}
