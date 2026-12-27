//! A sequence of trace subroutines uses one defending bank. The Runner
//! pays for each contest separately, including income from earlier rows.
use super::*;
use trace7_rules::cards::{CorpEffect, ice::Subroutine};

/// These instructions change the destination or size of the breach, not
/// whether the run succeeds. Match printed rows by position, ignoring
/// grants. A replacement damage row no longer has the printed effect.
pub(super) enum BreachChange {
    OutsideArchives,
    Reduce { base: i64, count: i64 },
}

fn change(sub: &Subroutine) -> Option<BreachChange> {
    use trace7_rules::cards::ice::Outside;
    match sub {
        Subroutine::Resolve([Effect::RedirectOutside(Outside::OtherArchives)]) => {
            Some(BreachChange::OutsideArchives)
        }
        Subroutine::Trace(trace)
            if trace.ice_base.is_none()
                && trace.ice_success.is_none()
                && trace.on_success.is_none()
                && trace.failure.is_empty()
                && trace.repeat_at.is_none() =>
        {
            let [Effect::ReduceBreach(count)] = trace.success else {
                return None;
            };
            Some(BreachChange::Reduce {
                base: i64::from(trace.base),
                count: i64::from(*count),
            })
        }
        _ => None,
    }
}

pub(super) fn affects_breach(ice: &Seen) -> bool {
    rules(ice)
        .and_then(|d| d.ice)
        .is_some_and(|i| i.subs.iter().any(|s| change(s).is_some()))
}

pub(super) fn breach_change(ice: &Seen, site: &str) -> Option<(usize, BreachChange)> {
    if !ice.rezzed || ice.suppressed {
        return None;
    }
    let subs = rules(ice)?.ice?.subs;
    let rows = ice.subs.iter().enumerate().filter(|(_, row)| !row.granted);
    if rows.clone().count() != subs.len() {
        return None;
    }
    rows.zip(subs).find_map(|((index, row), sub)| {
        if !row.unresolved() || row.effect.damage.is_some() {
            return None;
        }
        let change = change(sub)?;
        if matches!(change, BreachChange::OutsideArchives) && site == "archives" {
            return None;
        }
        Some((index, change))
    })
}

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
        bonus += access_trace::local_bonus(site);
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

    /// Contest a fixed damage trace instead of buying its row with a
    /// click. No other live row may change the bank or stop the run.
    pub(super) fn pay_damage_trace(&mut self, layer: &Seen) -> Option<i64> {
        let subs = rules(layer)?.ice?.subs;
        let (row, earlier) = layer.subs.split_last()?;
        let Subroutine::Trace(trace) = subs.last()? else {
            return None;
        };
        if !layer.rezzed
            || layer.suppressed
            || subs.len() != layer.subs.len()
            || row.granted
            || !row.unresolved()
            || row.effect.damage.is_none()
            || earlier
                .iter()
                .any(|r| r.unresolved() && !r.effect.safe_to_fire)
            || trace.ice_base.is_some()
            || trace.ice_success.is_some()
            || !trace.failure.is_empty()
            || trace.repeat_at.is_some()
        {
            return None;
        }
        Some(self.contest(i64::from(trace.base), self.bank))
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
        Some(self.contest(i64::from(trace.base), bid))
    }

    fn contest(&mut self, base: i64, bid: i64) -> i64 {
        let bid = bid.clamp(0, self.bank);
        let price = (base + self.bonus + bid - self.link).max(0);
        let hosted = price.min(self.accounts);
        self.bank -= bid;
        self.accounts -= hosted;
        price - hosted
    }

    /// Only assume a reduction when even an unboosted trace wins. A
    /// successful defense spends trace accounts before ordinary credits.
    pub(super) fn defend_access(&mut self, base: i64, credits: &mut i64) -> bool {
        let mut trial = *self;
        let price = trial.contest(base, 0);
        if price > *credits {
            return false;
        }
        *self = trial;
        *credits -= price;
        true
    }
}

impl Seat<'_> {
    /// A break can itself change the destination. Keep the chosen route
    /// when the only alternative cost is letting the Corp cycle HQ. Check
    /// the live row as well as the print: grants don't trip the trigger,
    /// and a damage replacement is a different tradeoff.
    pub(crate) fn break_would_divert(&self, ice: &Seen) -> bool {
        use trace7_rules::cards::{Event, effects, ice::Outside};
        let [row] = ice.subs.as_slice() else {
            return false;
        };
        if self.level != ARCHITECT
            || self.corp()
            || !ice.rezzed
            || ice.suppressed
            || row.granted
            || !row.unresolved()
            || row.effect.damage.is_some()
        {
            return false;
        }
        let Some(id) = ice.id else { return false };
        effects(id, Event::NativeRowBrokenAtEnd)
            .any(|e| matches!(e, Effect::RedirectOutside(Outside::Archives)))
            && matches!(
                rules(ice).and_then(|d| d.ice).map(|i| i.subs),
                Some([Subroutine::Resolve([
                    Effect::OptionalDraw(_),
                    Effect::Corp(CorpEffect::ShuffleOneFromHq),
                ])])
            )
    }

    /// A paid route through a forced redirect only reaches the chosen
    /// server if the Runner actually breaks that row. Keep its physical
    /// index when the ice also has granted rows.
    pub(crate) fn destination_stop(&self, ice: &Seen) -> Option<usize> {
        if self.level != ARCHITECT {
            return None;
        }
        let (index, BreachChange::OutsideArchives) =
            breach_change(ice, &self.view.run.as_ref()?.server)?
        else {
            return None;
        };
        Some(index)
    }

    /// A reduction applies to the actual breach, not just the printed
    /// multiaccess bonus. The Runner can omit roots to keep pile accesses.
    pub(super) fn reduced_breach(
        &self,
        site: &Server,
        access: Access,
        via: Option<PrintId>,
        penalty: i64,
    ) -> Option<ProjectedAccess> {
        let corp = &self.view.corp;
        let pile = match site.id.as_str() {
            "hq" => self
                .access_width(false, access, via)
                .min(corp.hand_size as i64),
            "rd" => self.access_width(true, access, via).min(corp.deck),
            "archives" => corp.discard.len() as i64,
            _ => 0,
        };
        let skipped = penalty - site.root.len() as i64;
        if skipped >= pile {
            return None;
        }
        if skipped <= 0 {
            return Some(access.into());
        }
        Some(ProjectedAccess {
            source: access,
            limit: pile - skipped,
        })
    }

    pub(super) fn trace_crossing(&self, site: &Server) -> Option<i64> {
        if site.ice.is_empty() || site_tolls(site).next().is_some() {
            return None;
        }
        let mut traces = TraceBudget::new(self, site)?;
        site.ice.iter().rev().try_fold(0, |total, layer| {
            if tolls::layer_damage(layer) > 0 {
                return None;
            }
            Some(
                total
                    + LayerCost::enter(layer).ordinary(0)
                    + tolls::passing(site)
                    + traces.pay(layer)?,
            )
        })
    }
}

impl Seat<'_> {
    /// A single damaging trace cannot flatline a Runner who can tie
    /// the highest bid remaining after the rez. Assume other unresolved
    /// damage may fire when we cannot fund a complete break.
    pub(super) fn uncovered_row_hits(
        &self,
        site: &Server,
        ice: &Seen,
        rez: i64,
        funds: i64,
    ) -> i64 {
        let hit = self.unbroken_damage(ice);
        if tolls::row_tolls(&ice.subs)
            .is_some_and(|fee| fee + LayerCost::enter(ice).ordinary(0) <= funds)
        {
            return 0;
        }
        if let Some(mut t) = TraceBudget::new(self, site)
            && let Some(Subroutine::Trace(trace)) = rules(ice).and_then(|d| d.ice?.subs.first())
            && trace.ice_base.is_none()
            && trace.ice_success.is_none()
            && trace.failure.is_empty()
            && trace.repeat_at.is_none()
            && ice
                .subs
                .first()
                .is_some_and(|row| row.effect.damage.is_some())
        {
            t.bank = (t.bank - rez).max(0);
            if t.contest(i64::from(trace.base), t.bank) <= funds {
                let mut rest = ice.clone();
                rest.subs[0].broken = true;
                return self.unbroken_damage(&rest);
            }
        }
        hit
    }
}
