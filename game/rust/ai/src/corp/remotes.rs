//! Price occupying an iced remote with an asset. A scoring room is worth
//! preserving once no advancement payoff remains in a low-asset list.
use super::*;

impl Seat<'_> {
    pub(super) fn expand_remotes(&self) -> bool {
        let Some(list) = self.own else { return false };
        let corp = &self.view.corp;
        let mut assets = 0;
        let mut ice = 0;
        let mut size = 0;
        let mut rewards = 0;
        let mut advances = false;
        for (&id, &copies) in list {
            let n = usize::from(copies);
            size += n;
            match id.card().kind {
                Kind::Ice => ice += n,
                Kind::Asset => assets += n,
                _ => {}
            }
            if let Some(d) = definition(id) {
                for h in d.ai {
                    match h {
                        Hint::ProtectedRemoteAdvancement => {
                            rewards += n;
                            advances |= corp
                                .discard
                                .iter()
                                .chain(&corp.other)
                                .filter(|p| p.id == Some(id))
                                .count()
                                < n;
                        }
                        Hint::ProtectedRemoteIncome => rewards += n,
                        _ => {}
                    }
                }
            }
        }
        if rewards < 2 || assets * 2 < ice {
            return false;
        }
        if advances || self.opponent.is_none() {
            return true;
        }
        if self.protected_rooms() >= 3 {
            return false;
        }
        (assets * 100 >= size * 28 && assets >= ice)
            || self.hand.iter().any(|p| {
                rules(p).is_some_and(|d| {
                    d.ai.iter()
                        .any(|h| matches!(h, Hint::ProtectedRemoteIncome))
                })
            })
            || (self.credits < 8 && !self.hand.iter().any(agenda))
    }
}

impl Seat<'_> {
    /// Return the first legal rez and its price, or zero when the
    /// installed source is already active. Opposing roots are never used.
    fn repeat_refund(
        &self,
        remaining: fn(trace7_rules::observation::RefundWindow) -> u8,
    ) -> Option<(Option<usize>, i64)> {
        self.view
            .servers
            .iter()
            .flat_map(|s| s.root_contents())
            .find_map(|p| {
                if p.suppressed {
                    return None;
                }
                let needed = remaining(p.refund?);
                if needed == 0 || i64::from(needed) > self.clicks {
                    return None;
                }
                if p.rezzed {
                    return Some((None, 0));
                }
                let rez = self.offer(OfferKind::Rez, p)?;
                Some((Some(rez), cost(&self.view.offers[rez])))
            })
    }
    /// Budget one click refund only when the trigger can actually be
    /// reached. Re-evaluate after every click and every rez.
    pub(super) fn repeated_advance(&self) -> Option<usize> {
        if !self.practice || self.credits <= self.clicks {
            return None;
        }
        let (rez, fee) = self.repeat_refund(|r| r.advance)?;
        self.view
            .servers
            .iter()
            .flat_map(|s| s.root_contents())
            .filter(|p| agenda(*p) && left(p) == self.clicks + 1 && left(p) + fee <= self.credits)
            .find_map(|p| self.offer(OfferKind::Advance, p).map(|i| rez.unwrap_or(i)))
    }

    pub(super) fn cash_out_after_install(&self) -> bool {
        if !self.practice || self.level == APPRENTICE {
            return false;
        }
        let cost = if self.clicks >= 2 {
            0
        } else if self.clicks == 1
            && self.opponent.is_some()
            && let Some((_, fee)) = self.repeat_refund(|r| r.install)
        {
            fee
        } else {
            return false;
        };
        self.hand
            .iter()
            .any(|p| rules(p).is_some_and(remote_income) && defense::fee(p) + cost <= self.credits)
    }
    /// Draw past the normal HQ cap only to assemble a funded score.
    /// A second draw is not useful after both parts are in hand.
    pub(super) fn remote_draw_room(&self, source: Option<PrintId>) -> i64 {
        if self.opponent.is_some()
            && self.credits >= 10
            && source.and_then(definition).is_some_and(remote_income)
            && self
                .own
                .is_some_and(|list| list.keys().any(|&id| definition(id).is_some_and(placement)))
            && (!self.hand.iter().any(agenda)
                || !self.hand.iter().any(|p| rules(p).is_some_and(placement)))
            && self.expand_remotes()
        {
            self.clicks + 1
        } else {
            0
        }
    }
    pub(super) fn protected_rooms(&self) -> usize {
        self.protected_roots(None, false)
    }

    /// Count the defended, occupied remotes left after removal. A fresh
    /// agenda can complete at most one otherwise empty protected room.
    pub(crate) fn protected_roots(&self, removed: Option<&Seen>, mut fill: bool) -> usize {
        self.view
            .servers
            .iter()
            .filter(|s| remote(s) && !s.ice.is_empty())
            .filter(|s| {
                s.root_contents()
                    .any(|p| removed.is_none_or(|r| r.uid != p.uid))
                    || std::mem::take(&mut fill)
            })
            .count()
    }

    /// Cash available if every optional mode takes credits. Use it to
    /// compare granted plays. An actual choice may draw instead, so do
    /// not schedule later payments against this upper bound.
    pub(super) fn remote_mode_income(&self, d: &Definition) -> Option<i64> {
        use trace7_rules::cards::orders::{Rule, modes::Count};
        let Rule::Modes(menu) = d.order_rule? else {
            return None;
        };
        if !matches!(menu.count, Count::RepeatPerDefendedRemote(_)) {
            return None;
        }
        Some(crate::income::mode_credits(menu)? * (1 + self.protected_rooms() as i64))
    }

    pub(super) fn collect_remote_income(&self) -> i64 {
        if self.protected_rooms() > 0 { 95 } else { 40 }
    }
}

pub(super) fn remote_income(d: &Definition) -> bool {
    d.ai.iter()
        .any(|h| matches!(h, Hint::ProtectedRemoteIncome))
}

use trace7_rules::cards::{CorpEffect, Event, Orders, Origin, effects};

pub(crate) fn placement(d: &Definition) -> bool {
    d.ai.iter()
        .any(|h| matches!(h, Hint::ProtectedRemoteAdvancement))
}

pub(crate) fn first_double_discount(p: &Seen, next_turn: bool) -> bool {
    !p.suppressed
        && (next_turn || p.used.first() != Some(&true))
        && rules(p).is_some_and(|d| d.modifiers.contains(&Modifier::FirstDoubleDiscount))
}

pub(crate) fn grants_install(id: PrintId) -> bool {
    effects(id, Event::AgendaScored).any(|e| {
        matches!(
            e,
            Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(
                Origin::HandOrArchives
            )))
        )
    })
}

fn refunds_click(id: PrintId) -> bool {
    effects(id, Event::Scored).any(|e| matches!(e, Effect::GainClicks(_)))
}

impl Seat<'_> {
    pub(super) fn remote_refund(&self, card: &Seen) -> i64 {
        i64::from(
            self.opponent.is_some()
                && card.id.is_some_and(refunds_click)
                && self.hand.iter().any(|p| p.uid != card.uid && agenda(p))
                && self.hand.iter().any(|p| rules(p).is_some_and(placement)),
        )
    }

    pub(super) fn install_before_score(&self, score: &Offer) -> Option<usize> {
        let points = i64::from(printed(score)?.points?);
        if near_win(&self.view.corp, points) {
            return None;
        }
        if !self.hand.iter().chain(&self.view.corp.discard).any(|p| {
            printed(p).is_some_and(|f| {
                matches!(
                    f.kind,
                    Kind::Ice | Kind::Asset | Kind::Upgrade | Kind::Agenda
                )
            })
        }) {
            return None;
        }
        self.view
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Rez && a.id.is_some_and(grants_install))
    }

    /// A free install can supply the missing protected remote. The operation
    /// still pays the extra click on a double unless the discount is live.
    fn paired_install(
        &self,
        target: &Seen,
        op: &Seen,
        free_play: bool,
        install_clicks: i64,
    ) -> bool {
        let rooms = || {
            self.view
                .servers
                .iter()
                .filter(|s| remote(s) && !s.ice.is_empty())
        };
        let vacant = rooms().any(|s| s.root_slots().is_empty());
        let completed = self.protected_rooms() as i64 + i64::from(vacant);
        let discount = self
            .view
            .servers
            .iter()
            .flat_map(|s| s.root_contents())
            .any(|p| p.rezzed && first_double_discount(p, false));
        let clicks = 1 + i64::from(!discount) - i64::from(free_play);
        vacant
            && left(target) <= completed
            && self.clicks >= clicks + install_clicks
            && self.credits >= defense::fee(op)
            && !self.blocks_same_turn_score(target)
    }

    pub(super) fn remote_choice(&self, a: &Offer) -> Option<i64> {
        self.opponent?;
        let v = self.view;
        let focus = v.focus.as_ref()?;
        let source = focus.id?;
        let install = grants_install(source);
        let grants_play =
            rules(focus).is_some_and(|d| d.ai.iter().any(|h| matches!(h, Hint::RemoteDevelopment)));
        if a.pick_purpose == Some(PickPurpose::Install) {
            if let Some(room) = a
                .server
                .as_deref()
                .and_then(|s| v.servers.iter().find(|p| p.id == s))
                && agenda(focus)
                && self.hand.iter().any(|p| rules(p).is_some_and(placement))
            {
                return Some(
                    if remote(room) && !room.ice.is_empty() && room.root_slots().is_empty() {
                        190
                    } else {
                        0
                    },
                );
            }
            if (install || grants_play) && agenda(a) {
                let target = self.hand.iter().find(|p| a.card.as_ref() == Some(&p.uid))?;
                let op = self
                    .hand
                    .iter()
                    .find(|p| rules(*p).is_some_and(placement))?;
                if self.paired_install(target, op, grants_play, 0) {
                    return Some(200);
                }
                if grants_play {
                    return Some(-25);
                }
            }
        }
        if a.kind == OfferKind::Select && rules(a).is_some_and(placement) {
            if grants_play && v.servers.iter().flat_map(|s| s.root_contents()).any(agenda) {
                return Some(185);
            }
            if v.corp.identity == Some(source)
                && !self.hand.iter().any(|p| p.id == a.id)
                && effects(source, Event::Scored)
                    .any(|e| matches!(e, Effect::Corp(CorpEffect::OptionalRecover)))
            {
                let free_install = self
                    .view
                    .servers
                    .iter()
                    .flat_map(|s| s.root_contents())
                    .any(|p| p.rezzed && !p.suppressed && p.id.is_some_and(grants_install));
                let op = v
                    .corp
                    .discard
                    .iter()
                    .find(|p| a.card.as_ref() == Some(&p.uid))?;
                let funded = self.hand.iter().any(|q| {
                    agenda(q) && self.paired_install(q, op, false, i64::from(!free_install))
                });
                if funded {
                    return Some(210);
                }
            }
        }
        None
    }
}
