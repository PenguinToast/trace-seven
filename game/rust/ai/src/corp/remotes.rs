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
        if self
            .view
            .servers
            .iter()
            .filter(|s| remote(s) && !s.ice.is_empty() && !s.root.is_empty())
            .take(3)
            .count()
            >= 3
        {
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
    fn repeat_refund(&self, taken: usize) -> Option<(Option<usize>, i64)> {
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .find_map(|p| {
                if p.suppressed {
                    return None;
                }
                let trigger = rules(p)?.ai.iter().find_map(|h| match h {
                    Hint::RepeatClick(n) => Some(usize::from(*n)),
                    _ => None,
                })?;
                if trigger <= taken || trigger > taken + self.clicks as usize {
                    return None;
                }
                if p.rezzed {
                    return Some((None, 0));
                }
                let rez = self.offer("rez", p)?;
                Some((Some(rez), cost(&self.view.offers[rez])))
            })
    }
    /// Budget one click refund only when the trigger can actually be
    /// reached. Re-evaluate after every click and every rez.
    pub(super) fn repeated_advance(&self) -> Option<usize> {
        if !self.practice || self.credits <= self.clicks {
            return None;
        }
        let (rez, fee) = self.repeat_refund(self.view.corp.advances_taken)?;
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| agenda(*p) && left(p) == self.clicks + 1 && left(p) + fee <= self.credits)
            .find_map(|p| self.offer("advance", p).map(|i| rez.unwrap_or(i)))
    }

    pub(super) fn cash_out_after_install(&self) -> bool {
        if !self.practice || self.level == APPRENTICE {
            return false;
        }
        let cost = if self.clicks >= 2 {
            0
        } else if self.clicks == 1
            && self.opponent.is_some()
            && self.view.corp.installs_taken > 0
            && let Some((_, fee)) = self.repeat_refund(self.view.corp.installs_taken)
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
        let payoff = |d: &Definition| {
            d.ai.iter()
                .any(|h| matches!(h, Hint::ProtectedRemoteAdvancement))
        };
        if self.opponent.is_some()
            && self.credits >= 10
            && source.and_then(definition).is_some_and(remote_income)
            && self
                .own
                .is_some_and(|list| list.keys().any(|&id| definition(id).is_some_and(payoff)))
            && (!self.hand.iter().any(agenda)
                || !self.hand.iter().any(|p| rules(p).is_some_and(payoff)))
            && self.expand_remotes()
        {
            self.clicks + 1
        } else {
            0
        }
    }
    pub(super) fn collect_remote_income(&self) -> i64 {
        if self
            .view
            .servers
            .iter()
            .any(|s| remote(s) && !s.root.is_empty() && !s.ice.is_empty())
        {
            95
        } else {
            40
        }
    }
}

pub(super) fn remote_income(d: &Definition) -> bool {
    d.ai.iter()
        .any(|h| matches!(h, Hint::ProtectedRemoteIncome))
}

use trace7_rules::cards::{CorpEffect, Event, Orders, Origin, effects};

fn placement(d: &Definition) -> bool {
    d.ai.iter()
        .any(|h| matches!(h, Hint::ProtectedRemoteAdvancement))
}

fn grants_install(id: PrintId) -> bool {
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
            .position(|a| a.kind == "rez" && a.id.is_some_and(grants_install))
    }

    /// A free install can supply the missing protected remote. The operation
    /// still pays the extra click on a double unless the discount is live.
    fn paired_install(&self, target: &Seen, op: &Seen, free_play: bool) -> bool {
        let rooms = || {
            self.view
                .servers
                .iter()
                .filter(|s| remote(s) && !s.ice.is_empty())
        };
        let vacant = rooms().any(|s| s.root.is_empty());
        let completed = rooms().filter(|s| !s.root.is_empty()).count() as i64 + i64::from(vacant);
        let discount = self.view.servers.iter().flat_map(|s| &s.root).any(|p| {
            !p.suppressed
                && p.rezzed
                && !p.used.first().copied().unwrap_or(false)
                && rules(p).is_some_and(|d| d.modifiers.contains(&Modifier::FirstDoubleDiscount))
        });
        let clicks = 1 + i64::from(!discount) - i64::from(free_play);
        vacant
            && left(target) <= completed
            && self.clicks >= clicks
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
        if a.pick_purpose == Some("install") {
            if let Some(room) = a
                .server
                .as_deref()
                .and_then(|s| v.servers.iter().find(|p| p.id == s))
                && agenda(focus)
                && self.hand.iter().any(|p| rules(p).is_some_and(placement))
            {
                return Some(
                    if remote(room) && !room.ice.is_empty() && room.root.is_empty() {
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
                if self.paired_install(target, op, grants_play) {
                    return Some(200);
                }
                if grants_play {
                    return Some(-25);
                }
            }
        }
        if a.kind == "select" && rules(a).is_some_and(placement) {
            if grants_play && v.servers.iter().flat_map(|s| &s.root).any(agenda) {
                return Some(185);
            }
            if v.corp.identity == Some(source)
                && self
                    .view
                    .servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .any(|p| p.rezzed && !p.suppressed && p.id.is_some_and(grants_install))
            {
                let op = v
                    .corp
                    .discard
                    .iter()
                    .find(|p| a.card.as_ref() == Some(&p.uid))?;
                let funded = self
                    .hand
                    .iter()
                    .any(|q| agenda(q) && self.paired_install(q, op, false));
                if funded {
                    return Some(210);
                }
            }
        }
        None
    }
}
