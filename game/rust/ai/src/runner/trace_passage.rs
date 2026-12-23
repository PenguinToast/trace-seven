//! A sequence of trace subroutines uses one defending bank. The Runner
//! pays for each contest separately, including income from earlier rows.
use super::*;
use trace7_rules::cards::{CorpEffect, ice::Subroutine};

#[derive(Clone, Copy)]
pub(super) struct TraceBudget {
    bank: i64,
    pub(super) lost_clicks: i64,
    link: i64,
    accounts: i64,
    bonus: i64,
}

impl TraceBudget {
    pub(super) fn new(seat: &Seat<'_>, site: &Server) -> Option<Self> {
        let mut bonus = 0;
        for m in seat
            .view
            .corp
            .scored
            .iter()
            .filter(|p| !p.suppressed)
            .filter_map(rules)
            .flat_map(|d| d.modifiers)
        {
            match *m {
                Modifier::IgnoreFirstTraceLink => return None,
                Modifier::SubroutineTraceBonus(n) => bonus += i64::from(n),
                _ => (),
            }
        }
        for m in site
            .root
            .iter()
            .filter(|p| p.rezzed && !p.suppressed)
            .filter_map(rules)
            .flat_map(|d| d.modifiers)
        {
            if let Modifier::TraceStrengthHere(n) = *m {
                bonus += i64::from(n);
            }
        }
        Some(Self {
            lost_clicks: 0,
            bank: seat.view.corp.credits + seat.corp_trace_accounts(),
            link: seat.view.runner.link,
            accounts: seat.trace_accounts(),
            bonus,
        })
    }

    /// Recurring credits can boost a trace but cannot be taken from the pool.
    pub(super) fn pool(&self, credits: i64) -> i64 {
        self.bank.clamp(0, credits.max(0))
    }

    /// Price only fixed stopping traces on unchanged printed rows.
    /// Other consequences stay with the general encounter evaluator.
    pub(super) fn pay(&mut self, layer: &Seen) -> Option<i64> {
        self.pay_with_bid(layer, i64::MAX)
    }

    pub(super) fn pay_with_bid(&mut self, layer: &Seen, bid: i64) -> Option<i64> {
        if !layer.rezzed
            || layer.suppressed
            || layer
                .subs
                .iter()
                .any(|row| row.granted || row.broken || row.fired)
        {
            return None;
        }
        let subs = rules(layer)?.ice?.subs;
        if subs.len() != layer.subs.len() {
            return None;
        }
        let (last, earlier) = subs.split_last()?;
        let Subroutine::Trace(trace) = last else {
            return None;
        };
        if trace.ice_base.is_some()
            || trace.ice_success.is_some()
            || !trace.failure.is_empty()
            || trace.repeat_at.is_some()
            || !trace
                .success
                .iter()
                .any(|e| matches!(e, Effect::Corp(CorpEffect::EndRun)))
        {
            return None;
        }
        let mut income = 0;
        let mut lost_clicks = 0;
        for prior in earlier {
            let Subroutine::Trace(gain) = prior else {
                return None;
            };
            if !gain.failure.is_empty() {
                return None;
            }
            for fx in gain.success {
                match fx {
                    Effect::Gain(amount) => income += i64::from(*amount),
                    Effect::LoseClicks(trace7_rules::Side::Runner, n) => {
                        lost_clicks += i64::from(*n)
                    }
                    _ => return None,
                }
            }
        }
        self.bank += income;
        self.lost_clicks += lost_clicks;
        let bid = bid.clamp(0, self.bank);
        let price = (i64::from(trace.base) + self.bonus + bid - self.link).max(0);
        let hosted = price.min(self.accounts);
        self.bank -= bid;
        self.accounts -= hosted;
        Some(price - hosted)
    }
}

impl Seat<'_> {
    pub(super) fn trace_crossing(&self, site: &Server) -> Option<i64> {
        if site.ice.is_empty() || site_tolls(site).next().is_some() {
            return None;
        }
        let mut traces = TraceBudget::new(self, site)?;
        site.ice
            .iter()
            .rev()
            .try_fold(0, |total, layer| Some(total + traces.pay(layer)?))
    }
}
