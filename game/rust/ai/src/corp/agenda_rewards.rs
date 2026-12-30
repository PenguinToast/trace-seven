//! Side benefits of equal-point scoring lines. Only count recipients and
//! amounts visible to the acting Corp at this decision.
use super::*;
use trace7_rules::cards::{CorpEffect, Event, effects, orders::Rule};
mod followthrough;

/// Eligibility uses the printed points. The actual award is for entering
/// the Corp score area from HQ, with no printed on-score effects.
pub(super) fn hand_award(id: PrintId, limit: i64) -> Option<i64> {
    if i64::from(id.card().points.unwrap_or_default()) > limit {
        return None;
    }
    let value = crate::prizes::award(id, trace7_rules::Side::Corp, false)?;
    (value > 0).then_some(value as i64)
}

impl Seat<'_> {
    /// Only count a distinct agenda already in HQ. The printed zero-draw
    /// choice lets the Corp add it without relying on a favorable draw.
    pub(super) fn held_score_award(&self, target: &Seen) -> Option<(&str, i64)> {
        use trace7_rules::cards::Orders;
        let d = rules(target)?;
        // The live draw and the advancement search use the same cap.
        // Proving points in advance also requires a free path with
        // no intervening expenses or unknown card movements.
        let limit = i64::from(d.draw_for_agenda()?);
        let q = d.amount?.quote_for(Default::default(), 0)?;
        if target.suppressed
            || q.pay.unwrap_or_default() != 0
            || q.remove_tags != 0
            || !matches!(q.then.as_slice(), [Effect::Draw(0), _])
            || d.triggers.iter().filter(|t| t.on == Event::Scored).count() != 1
            || !effects(target.id?, Event::Scored)
                .any(|e| matches!(e, Effect::Corp(CorpEffect::Orders(Orders::ChooseAmount))))
        {
            return None;
        }
        self.hand
            .iter()
            .filter(|p| p.uid != target.uid)
            .filter_map(|p| Some((p.uid.as_str(), hand_award(p.id?, limit)?)))
            .min_by_key(|&(_, points)| -points)
    }

    /// The initial offer reveals no card identities. Preserve a mandatory
    /// draw and avoid putting a winning agenda into unprotected Archives.
    /// Once committed the cards left over will be trashed even on decline.
    pub(super) fn free_ice_from_top(&self, a: &Offer) -> Option<i64> {
        let v = self.view;
        use trace7_rules::cards::orders::{Build, Filter, InstallPrice};
        let id = v.focus.as_ref()?.id?;
        let install = definition(id)?.install_order(false)?;
        if install.filter != Filter::Ice || install.price != InstallPrice::Free {
            return None;
        }
        let count = effects(id, Event::Scored).find_map(|effect| match effect {
            Effect::Corp(CorpEffect::Build(Build::OfferTop(n))) => Some(i64::from(n)),
            _ => None,
        })?;
        let ice =
            |o: &Offer| o.pick_purpose == Some(PickPurpose::Install) && o.deck_position.is_some();
        if ice(a) {
            return Some(60 + 10 * i64::from(printed(a)?.cost.unwrap_or(0)));
        }
        let yes = a.answer?;
        if v.offers.iter().any(ice) {
            return Some(7);
        }
        let rescue = v
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .any(|p| !p.suppressed && rules(p).and_then(research::recycler).is_some());
        let safe = v.corp.deck > count
            && !self.spends_last_turns(count)
            && (!near_win(&v.runner, 3) || rescue);
        Some(if yes == safe { 100 } else { 0 })
    }

    /// Spend spare clicks only when they can unlock the entire reward.
    pub(super) fn improve_score(
        &self,
        p: &Seen,
        d: &Definition,
    ) -> Option<(usize, schedule::Bank)> {
        if self.clicks <= 0 {
            return None;
        }
        use trace7_rules::cards::economy::Income;
        if let Some(goal) = d.income_on(Event::Scored).find_map(|income| match income {
            Income::BonusOrLosePool { minimum, .. } => Some(i64::from(minimum)),
            _ => None,
        }) && self.credits < goal
        {
            return self
                .view
                .offers
                .iter()
                .enumerate()
                .filter(|(_, a)| legal(a) && a.click_cost <= self.clicks && cost(a) <= self.credits)
                .filter_map(|(i, a)| {
                    let gain = match a.kind {
                        OfferKind::Credit => 1,
                        OfferKind::Play => self.cash_gain(a),
                        _ => return None,
                    };
                    (gain > 0 && self.credits + gain + self.clicks - a.click_cost.max(1) >= goal)
                        .then_some((gain, i))
                })
                .max()
                .map(|(gain, i)| {
                    let extra = (goal - self.credits - gain).max(0);
                    let bank = schedule::Bank {
                        credits: self.credits + gain + extra,
                        clicks: self.clicks - self.view.offers[i].click_cost.max(1) - extra,
                        ..self.bank()
                    };
                    (i, bank)
                });
        }
        if !d
            .modifiers
            .iter()
            .any(|m| matches!(m, Modifier::IceRezDiscountPerAgendaCounter(1..)))
        {
            return None;
        }
        let step = i64::from(d.scoring?.overadvance?).max(1);
        let extra = (p.counters.advancement - p.advancement?).max(0);
        let needed = step - extra % step;
        let useful = self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .filter(|p| {
                !p.rezzed
                    && printed(*p)
                        .and_then(|c| c.cost)
                        .is_some_and(|n| i64::from(n) > extra / step)
            })
            .count() as i64;
        if useful <= needed || self.credits < needed || self.clicks < needed {
            return None;
        }
        let first = self.offer(OfferKind::Advance, p)?;
        let a = &self.view.offers[first];
        let credits = self.credits - needed * cost(a);
        let clicks = self.clicks - needed * a.click_cost.max(1);
        (credits >= 0 && clicks >= 0).then_some((
            first,
            schedule::Bank {
                credits,
                clicks,
                ..self.bank()
            },
        ))
    }

    /// A negative limit loses at discard even if the Runner cannot
    /// flatline from damage. This is a threat, not an immediate win.
    pub(super) fn threatens_limit(&self, card: &Seen) -> bool {
        let change = rules(card).map_or(0, |d| {
            d.modifiers
                .iter()
                .map(|m| {
                    if let Modifier::MaxRunnerHand(n) = m {
                        i64::from(*n)
                    } else {
                        0
                    }
                })
                .sum::<i64>()
        });
        change < 0 && self.view.runner.limit >= 0 && self.view.runner.limit + change < 0
    }

    pub(super) fn score_opportunity(&self, agenda: &Seen) -> i64 {
        let Some(d) = rules(agenda) else {
            return 0;
        };
        let mut gain = 0;
        use trace7_rules::cards::{
            Orders, Origin,
            orders::{Filter, InstallPrice},
        };
        if let Some(id) = agenda.id
            && let Some(install) = d.install_order(false)
            && install.price == InstallPrice::Free
            && install.filter == Filter::AssetOrUpgrade
            && let Some(limit) = effects(id, Event::Scored).find_map(|effect| match effect {
                Effect::Corp(CorpEffect::Orders(Orders::InstallSeveral {
                    origin: Origin::HandOrArchives,
                    left,
                })) => Some(left),
                _ => None,
            })
        {
            let mut costs: Vec<_> = self
                .hand
                .iter()
                .chain(&self.view.corp.discard)
                .filter_map(printed)
                .filter(|p| matches!(p.kind, Kind::Asset | Kind::Upgrade))
                .filter_map(|p| p.cost)
                .collect();
            costs.sort_unstable_by_key(|&n| std::cmp::Reverse(n));
            gain += costs
                .into_iter()
                .take(limit.into())
                .map(i64::from)
                .sum::<i64>();
        }
        if d.ai
            .iter()
            .any(|hint| matches!(hint, Hint::DrainGripOnScore))
        {
            gain += self
                .view
                .runner
                .credits
                .min(self.view.runner.hand_size as i64);
        }
        for modifier in d.modifiers {
            gain += match *modifier {
                Modifier::MaxRunnerHand(n) => -i64::from(n),
                // Extra HQ space protects agendas and preserves other
                // cards across turns. Value it above a one-time drain.
                Modifier::MaxHandWhileTagged(n) if self.view.runner.tagged() => 2 * i64::from(n),
                _ => 0,
            };
        }
        gain
    }
}
