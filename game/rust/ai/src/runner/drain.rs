//! Payments, credit transfers and the optional breach all draw on the
//! balances remaining at the end of an encounter.
use super::*;
use trace7_rules::cards::selection::{Instead, breach::Outcome};

#[derive(Clone, Copy)]
pub(super) enum Drain {
    Take { cap: i64, gain: i64, tags: i64 },
    Match { cap: i64 },
}

/// Change to the spendable pools and tag count. Mandatory success
/// effects happen before the optional breach replacement.
#[derive(Default, Clone, Copy)]
pub(super) struct Swing {
    pub lost: i64,
    pub gained: i64,
    pub tags: i64,
}

impl Swing {
    pub(super) fn apply(self, wallet: race::Wallet) -> race::Wallet {
        race::Wallet {
            cash: wallet.cash + self.gained,
            corp: wallet.corp - self.lost,
            tags: wallet.tags + self.tags,
            ..wallet
        }
    }
}

pub(super) fn credit_value(credits: i64) -> i64 {
    credits * 110
}

impl Seat<'_> {
    /// Successful-run losses precede any optional transfer that
    /// replaces the breach. Multiple installations share one Corp bank.
    pub(crate) fn success_drain(&self, server: &str, bank: i64) -> i64 {
        if bank <= 0 || server != "hq" {
            return 0;
        }
        self.runner_texts()
            .map(Self::hq_drain)
            .sum::<i64>()
            .min(bank)
    }

    pub(super) fn success_swing(&self, site: &str, via: Option<PrintId>, bank: i64) -> Swing {
        let mut swing = Swing::default();
        if let Some(terms) = via.and_then(definition).and_then(|d| d.success_transfer()) {
            (swing.lost, swing.gained) = terms.payout(bank);
            swing.tags = i64::from(terms.tags);
        }
        swing.lost += self.success_drain(site, bank - swing.lost);
        swing
    }

    /// Among affordable payments that deny the largest projected score
    /// window, keep the cheapest. The scoring forecast assumes additional
    /// cash never makes a score less affordable.
    fn denial_threshold(&self, bank: i64, cap: i64) -> Option<i64> {
        let (_, target) = self.delayed_score(bank, bank - cap)?;
        let (mut lo, mut hi) = (1, cap);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self
                .delayed_score(bank, bank - mid)
                .is_some_and(|(_, v)| v >= target)
            {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        Some(lo)
    }

    pub(super) fn denial_value(&self, before: i64, after: i64) -> i64 {
        if after >= before {
            return 0;
        }
        credit_value(before - after)
            + self
                .delayed_score(before, after)
                .map_or(0, |(_, value)| value)
    }
}

impl Drain {
    pub(super) fn from_source(source: Option<PrintId>) -> Option<Self> {
        match definition(source?)?.run_notes.instead? {
            Instead::PayToDrain => Some(Self::Match { cap: i64::MAX }),
            Instead::Transfer {
                limit,
                multiplier,
                tags,
            } => Some(Self::Take {
                cap: limit.into(),
                gain: multiplier.into(),
                tags: tags.into(),
            }),
            _ => None,
        }
    }

    fn amount(self, bank: i64) -> i64 {
        match self {
            Self::Match { cap } | Self::Take { cap, .. } => bank.min(cap),
        }
    }

    /// Consequences at the replacement window. The paid drain spends
    /// Runner credits; neither outcome can also purchase an HQ steal.
    pub(super) fn outcome(self, bank: i64, temporary: i64) -> Swing {
        let lost = self.amount(bank);
        let (gained, tags) = match self {
            Self::Take { gain, tags, .. } => (gain * lost, tags),
            Self::Match { .. } => (-(lost - temporary).max(0), 1),
        };
        Swing { lost, gained, tags }
    }

    pub(super) fn quoted(self, amount: i64) -> Self {
        match self {
            Self::Take { cap, gain, tags } => Self::Take {
                cap: cap.min(amount),
                gain,
                tags,
            },
            Self::Match { cap } => Self::Match {
                cap: cap.min(amount),
            },
        }
    }

    /// The Runner may keep the breach. Compare the same two available
    /// outcomes in the route quote and again with the actual balances
    /// after all success effects. Never price both as receipts.
    pub(super) fn preferred(
        self,
        seat: &Seat<'_>,
        site: &Server,
        after: race::Wallet,
        temporary: i64,
    ) -> Option<(Swing, i64)> {
        let listed = seat.level == ARCHITECT && seat.opponent.is_some();
        let partial = if listed && matches!(self, Self::Match { .. }) {
            let limit = self.amount(after.corp).min(after.cash + temporary);
            seat.denial_threshold(after.corp, limit)
                .map(|n| self.quoted(n))
        } else {
            None
        };
        let (change, value, net) = std::iter::once(self)
            .chain(partial)
            .filter_map(|payment| {
                let value = payment.value(seat, site, after, temporary);
                if value <= 0 {
                    return None;
                }
                let change = payment.outcome(after.corp, temporary);
                let cost = if listed {
                    seat.lost_contest(Some(&site.id), after, change.apply(after))
                } else {
                    0.
                };
                Some((change, value, value - (100. * cost).round() as i64))
            })
            .max_by_key(|(s, _, v)| (*v, s.gained))?;
        if listed {
            let funds = access::Funding {
                cash: after.cash,
                cards: after.grip,
                temporary,
                ..Default::default()
            };
            let sample = seat.central_sample(site, Access::None, None, funds, after.clicks);
            let alternative = seat.reward(
                site,
                Access::None,
                None,
                BreachEstimate {
                    arrival: Some(funds),
                    sample,
                    grip: after.grip,
                    clicks: after.clicks,
                    hq_denial: seat.hq_denial(
                        site,
                        Access::None,
                        None,
                        funds,
                        after.clicks,
                        sample,
                    ),
                    ..Default::default()
                },
            );
            if net <= alternative {
                return None;
            }
        }
        Some((change, value))
    }

    pub(super) fn value(
        self,
        seat: &Seat<'_>,
        site: &Server,
        after: race::Wallet,
        temporary: i64,
    ) -> i64 {
        let race::Wallet {
            corp: bank,
            cash,
            clicks,
            grip,
            ..
        } = after;
        let change = self.outcome(bank, temporary);
        let amount = change.lost;
        if amount <= 0 {
            return 0;
        }
        // Both forms replace the breach. Test recovery and the strongest
        // affordable reply with both *resulting* balances. Even if the
        // clicks remain, funding the tag removals may take another click.
        let left = change.apply(after);
        if left.cash < 0
            || (seat.clicks_before_tag_reply(left.tags, left.cash) > clicks
                && (seat.tag_reply(left.tags, true, Some(left.corp)) > grip
                    || seat.fatal_tag_swap(left.tags)
                    || seat.opponent.is_none() && matches!(self, Self::Take { .. })))
        {
            return 0;
        }
        if site.id == "hq"
            && seat.memory.knowledge.known_hq().any(|id| {
                seat.future_steal(site, id)
                    .is_some_and(|(fee, actions, lost)| {
                        fee <= cash + temporary && actions <= clicks && lost <= grip
                    })
            })
        {
            return 0;
        }
        match self {
            Self::Take { gain, tags, .. } => {
                let total = left.tags;
                // Match the actual clear policy. In particular, a rig
                // that runs or mills while tagged need not spend the
                // transfer's proceeds clearing those same tags.
                let keeps = seat.opponent.is_some()
                    && (seat.keep_tag(total)
                        || !seat.tag_has_reply(total) && !seat.tags_cost_capital(total));
                let tags = if keeps { 0 } else { tags };
                let income = gain * amount;
                let denial = seat.denial_value(bank, bank - amount);
                // Costs and rewards are in hundredths of a click.
                (denial + income.min(3) * 70 + income * 65
                    - tags * if clicks >= tags { 250 } else { 350 })
                .max(0)
            }
            Self::Match { .. } => {
                let delay = seat
                    .delayed_score(bank, left.corp)
                    .map_or(0, |(_, denied)| {
                        let cost = seat.cash_price(cash, -change.gained)
                            + seat.tag_price(left.cash, clicks, grip, change.tags);
                        (denied - (100. * cost).round() as i64).max(0)
                    });
                // Keep a click to clear the tag, a follow-up run and cash
                // for both. A derezzed route must open outside HQ.
                let opens = seat.view.servers.iter().any(|s| {
                    (s.id == "rd"
                        || !matches!(s.id.as_str(), "hq" | "archives")
                            && !s.root_slots().is_empty())
                        && s.ice.iter().any(|p| !p.rezzed)
                });
                if left.corp == 0 && amount >= 3 && clicks >= 2 && left.cash >= 5 && opens {
                    delay.max(500)
                } else {
                    delay
                }
            }
        }
    }
}

impl Seat<'_> {
    pub(super) fn drain_choice(&self) -> Option<usize> {
        let actions = &self.view.offers;
        let run = self.view.run.as_ref()?;
        if let Some(ice) = run.ice.as_ref()
            && ice.rezzed
            && printed(ice)
                .and_then(|f| f.cost)
                .is_some_and(|fee| fee >= 4)
        {
            // Derez only once a full break has unlocked the ability.
            if let Some(index) = actions.iter().position(|a| {
                a.kind == OfferKind::Ability
                    && !a.secondary
                    && matches!(
                        a.interaction,
                        Some(trace7_rules::observation::Interaction::Derez { effective: true })
                    )
            }) {
                return Some(index);
            }
        }
        if let Some(index) = self.receipt_choice() {
            return Some(index);
        }
        let drain = match actions.iter().find_map(|a| a.breach).map(|q| q.outcome) {
            Some(Outcome::RandomTrash { .. }) => return self.trash_from_hq(),
            Some(Outcome::InstallProgram { .. }) => return None,
            Some(Outcome::Drain { .. }) => {
                let cap = actions
                    .iter()
                    .filter_map(|a| match a.breach?.outcome {
                        Outcome::Drain { loss, credits, .. } if loss == credits => {
                            Some(i64::from(loss))
                        }
                        _ => None,
                    })
                    .max()?;
                Drain::Match { cap }
            }
            None => {
                let drain @ Drain::Take { .. } = Drain::from_source(run.source)? else {
                    return None;
                };
                let offered = actions
                    .iter()
                    .filter(|a| a.pick_purpose == Some(PickPurpose::Replace))
                    .filter_map(|a| a.amount)
                    .max()?;
                drain.quoted(offered)
            }
        };
        let site = self.server(&run.server);
        let after = self.balances();
        let temporary = (self.runner_funds(site).ordinary - after.cash).max(0);
        if let Some((change, _)) = drain.preferred(self, site, after, temporary)
            && let Some(index) = actions.iter().position(|a| match drain {
                Drain::Match { .. } => {
                    matches!(a.breach.map(|q|q.outcome),Some(Outcome::Drain {credits,loss,..})
                    if credits==loss && i64::from(loss)==change.lost)
                }
                Drain::Take { .. } => {
                    a.pick_purpose == Some(PickPurpose::Replace) && a.amount == Some(change.lost)
                }
            })
        {
            return Some(index);
        }
        actions.iter().position(|a| {
            a.pick_purpose == Some(PickPurpose::Replace)
                && (a.answer == Some(false) || a.mode.as_deref() == Some("decline"))
        })
    }

    fn trash_from_hq(&self) -> Option<usize> {
        // Keep a click to exploit the smaller hand. Never pay for
        // cards that cannot be trashed, or bury a known agenda.
        let actions = &self.view.offers;
        let known = self
            .memory
            .knowledge
            .known_hq()
            .any(|id| id.card().kind == Kind::Agenda);
        if !known
            && let Some((i, _)) = actions
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let Outcome::RandomTrash { clicks, count } = a.breach?.outcome else {
                        return None;
                    };
                    (count >= 2 && clicks == count && i64::from(clicks) < self.clicks)
                        .then_some((i, count))
                })
                .max_by_key(|&(_, count)| count)
        {
            return Some(i);
        }
        actions
            .iter()
            .position(|a| a.mode.as_deref() == Some("breach"))
    }
}
