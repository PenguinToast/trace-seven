//! Spending during an approach can expose another lane or give the
//! Runner an extra turn. Compare the surviving plans before paying.
use super::*;

impl Seat<'_> {
    /// Compare two *funded* lines. An unaffordable wall in another
    /// remote must not veto every purchase on this board. Check each
    /// staged agenda independently since the Runner chooses where to go.
    fn reserve_loss(&self, after: i64, protecting: Option<&Server>) -> ReserveLoss {
        let mut loss = ReserveLoss::default();
        if after >= self.credits {
            return loss;
        }
        let before_turn = !self.view.active.is_corp() || self.view.window == Some("start-window");
        let clicks = if before_turn { 3 } else { self.clicks };
        let mut income = None;
        for room in &self.view.servers {
            if protecting.is_some_and(|lane| lane.id == room.id) {
                continue;
            }
            let Some(target) = room.root.iter().find(|p| agenda(*p)) else {
                continue;
            };
            let advance = left(target);
            // Spare clicks can earn credits before a normal advance.
            // During the action phase the existing payouts have settled.
            if advance > 0 && advance <= clicks {
                let available = if before_turn {
                    *income.get_or_insert_with(|| self.start_income())
                } else {
                    0
                };
                let budget = 2 * advance - clicks - available;
                if self.credits >= budget && after < budget {
                    loss.score = true;
                    loss.finish |= near_win(
                        &self.view.corp,
                        i64::from(printed(target).and_then(|p| p.points).unwrap_or_default()),
                    );
                }
            }
            let guard = self.guard(room, self.credits);
            if guard.paid > after {
                // Without an authorized list, keep the full currently
                // payable route. We cannot price the Runner's next tool.
                if self.opponent.is_none() {
                    loss.defense = true;
                    continue;
                }
                let next = self.guard(room, after);
                loss.defense |=
                    !next.stop && (guard.stop || next.tax < guard.tax || next.toll < guard.toll);
            }
        }
        loss
    }

    /// `after` includes a new asset's immediate payout. A later payout
    /// cannot defend an agenda on this turn.
    pub(in crate::corp) fn breaks_reserve(&self, after: i64, protecting: Option<&Server>) -> bool {
        let loss = self.reserve_loss(after, protecting);
        loss.defense || loss.score
    }

    pub(super) fn loses_score(&self, after: i64) -> bool {
        self.reserve_loss(after, None).score
    }

    /// A last-click contest away from the scoring room can give the Runner
    /// another turn by spending the last credit for a winning advance.
    pub(crate) fn spends_winning_score(&self, after: i64) -> bool {
        let v = self.view;
        if self.level != ARCHITECT
            || !self.corp()
            || v.active.is_corp()
            || v.runner.clicks > 0
            || v.corp.deck == 0
        {
            return false;
        }
        let attacked = v
            .access_server
            .as_deref()
            .or_else(|| v.run.as_ref().map(|r| r.server.as_str()))
            .map(|site| self.server(site));
        self.reserve_loss(after, attacked).finish
    }

    /// Risk the reserve for another server only if denying a breach now
    /// matters more than the protection or scoring tempo it would buy.
    pub(super) fn reserve_score(&self, site: &Server, after: i64, stops: bool) -> bool {
        let loss = self.reserve_loss(after, Some(site));
        if !loss.defense && !loss.score {
            return false;
        }
        let Some(run) = self.view.run.as_ref() else {
            return false;
        };
        let r = &self.view.runner;
        let diverted = run.source.and_then(definition).is_some_and(|d| {
            d.run_notes.redirect.is_some()
                || d.run_notes.instead.is_some()
                || d.modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::BreachInstead { .. }))
        });
        let risk = if diverted || run.no_access || run.no_steal {
            None
        } else {
            self.purchasable_breach(site)
        };
        if loss.defense
            && !(stops && risk.is_some_and(|(hit, win)| hit > 0. && (r.clicks == 0 || win >= 1.)))
        {
            return true;
        }
        let c = &self.view.corp;
        loss.score
            && (loss.finish || r.clicks == 0 || c.deck <= 2 * (c.goal - c.points))
            && risk.is_some_and(|(_, win)| win < 0.1)
    }
}

#[derive(Default)]
struct ReserveLoss {
    defense: bool,
    score: bool,
    finish: bool,
}

impl Seat<'_> {
    /// A working economy asset can give up a defended root when a
    /// second active copy continues to produce its turn-start payout.
    pub(in crate::corp) fn redundant_income(&self, asset: &Seen) -> bool {
        use trace7_rules::cards::{CorpEffect, Orders};
        self.opponent.is_some()
            && asset.hosted.is_empty()
            && asset.id.is_some_and(|id| {
                effects(id, Event::TurnStarted).any(|e| {
                    matches!(
                        e,
                        Effect::Corp(CorpEffect::Orders(Orders::Predict(1..))) | Effect::Gain(1..)
                    )
                })
            })
            && self
                .view
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .any(|p| p.uid != asset.uid && p.id == asset.id && p.rezzed && !p.suppressed)
    }
}
