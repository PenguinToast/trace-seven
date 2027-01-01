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
    s.root_contents()
        .any(|p| p.id.is_some_and(|id| id.card().kind == Kind::Agenda))
}
impl Seat<'_> {
    pub(super) fn before_score_rez(&self, score: &Offer) -> Option<usize> {
        if near_win(&self.view.corp, i64::from(printed(score)?.points?)) {
            return None;
        }
        self.local_score_rez(score)
            .or_else(|| self.magistrate_before_score(score))
            .or_else(|| self.install_before_score(score))
            .or_else(|| self.save_counter())
    }

    /// A local score trigger must already be active as the agenda
    /// leaves the root. A search is valuable even without a lethal
    /// follow-up, but preserve a win already funded by the score.
    fn local_score_rez(&self, score: &Offer) -> Option<usize> {
        let s = self.view.servers.iter().find(|s| {
            s.root_contents()
                .any(|p| Some(&p.uid) == score.card.as_ref())
        })?;
        let mut fallback = None;
        for (index, a) in self.view.offers.iter().enumerate() {
            if a.kind != OfferKind::Rez
                || !legal(a)
                || !s.root_contents().any(|p| Some(&p.uid) == a.card.as_ref())
            {
                continue;
            }
            let Some(id) = a.id else { continue };
            let Some(d) = definition(id) else { continue };
            if !d.triggers.iter().any(|t| t.on == Event::ScoredFromServer)
                || id.card().unique
                    && self
                        .view
                        .servers
                        .iter()
                        .flat_map(Server::root_contents)
                        .any(|p| p.rezzed && p.id == Some(id))
            {
                continue;
            }
            let useful = if tutor(id) {
                if self.score_search(score.id, a.rez_pool_cost()).is_some() {
                    return Some(index);
                }
                self.view.corp.deck > 1
                    && self
                        .remaining_corp_deck()
                        .is_none_or(|list| list.keys().any(|p| p.card().kind != Kind::Agenda))
            } else if matches!(d.order_rule, Some(Rule::Install(i)) if matches!(i.filter, trace7_rules::cards::orders::Filter::Ice))
            {
                self.view.corp.deck > 1
                    && self
                        .remaining_corp_deck()
                        .is_none_or(|list| list.keys().any(|p| p.card().kind == Kind::Ice))
            } else {
                effects(id, Event::ScoredFromServer).any(|effect| {
                    matches!(
                        effect,
                        Effect::Damage(_, 1..) | Effect::Corp(CorpEffect::ChangePower(1..))
                    )
                })
            };
            if useful && !self.lethal_score(score) {
                fallback.get_or_insert(index);
            }
        }
        fallback
    }

    pub(super) fn scoring_window(&self) -> Option<usize> {
        if self.view.active != Corp || self.level != ARCHITECT || self.view.run.is_some() {
            return None;
        }
        if self.view.phase == "end-window" {
            return self.view.offers.iter().position(|a| {
                a.kind == OfferKind::Rez
                    && a.id.is_some_and(relocates)
                    && self.view.servers.iter().any(|s| {
                        protects_prize(s)
                            && !s.root_contents().any(|p| Some(&p.uid) == a.card.as_ref())
                    })
            });
        }
        let score = self
            .view
            .offers
            .iter()
            .find(|a| a.kind == OfferKind::Score)?;
        self.before_score_rez(score)
    }

    pub(super) fn tutor_value(&self, id: PrintId) -> Option<i64> {
        let copies = self.hq_copies(id);
        let d = definition(id)?;
        let tag_hit = |d: &Definition| d.tag_cost_damage().is_some_and(|n| n >= 3);
        if tag_hit(d) && (copies == 0 || self.view.runner.tags >= 2)
            || copies == 0
                && d.play_tag_offer().is_some()
                && self.hand.iter().filter_map(rules).any(tag_hit)
        {
            return Some(165);
        }
        // Use the same value as keeping the title in HQ.
        let value = self.hq_preservation(id);
        Some(if copies == 0 { value } else { value / 3 })
    }

    pub(super) fn lethal_rez_discard(&self, id: PrintId) -> bool {
        let Some(hit) = crate::encounter::hq_rez_hit(id) else {
            return false;
        };
        !self.hand.is_empty()
            && !self.flatline_blocked()
            && hit - self.net_prevention(hit, true) > self.view.runner.hand_size as i64
    }

    pub(super) fn tactical_answer(&self, a: &Offer) -> Option<i64> {
        if self.level != ARCHITECT {
            return None;
        }
        let focus = self.view.focus.as_ref()?;
        let id = focus.id?;
        // Even the last agenda in HQ can pay for a hit that ends the
        // game before access. Preserve it in the ordinary case below.
        if self.lethal_rez_discard(id)
            && (a.answer == Some(true) || self.hand.iter().any(|p| a.card.as_ref() == Some(&p.uid)))
        {
            return Some(200);
        }
        // Filtering at turn start also trashes cards. Preserve a facedown
        // agenda for a score that requires an untouched Archives this turn.
        if let Some(yes) = a.answer
            && definition(id)?.start_filter().is_some()
            && self.view.corp.discard.iter().any(|p| {
                p.facedown_in_archives && p.id.is_some_and(|id| id.card().kind == Kind::Agenda)
            })
            && self
                .view
                .servers
                .iter()
                .flat_map(Server::root_contents)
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
        }
        if tutor(id) {
            if let Some(yes) = a.answer {
                return Some(if yes { 177 } else { 0 });
            }
            if let Some(goal) = self.score_search(None, 0) {
                return Some(if a.id == Some(goal) { 177 } else { 0 });
            }
            if let Some(id) = a.id {
                return self.tutor_value(id);
            }
        }
        if relocates(id) {
            let mut answers =
                self.view.servers.iter().filter(|s| {
                    protects_prize(s) && !s.root_contents().any(|p| p.uid == focus.uid)
                });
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
                .flat_map(Server::root_contents)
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
