//! Payments, credit transfers and the optional breach all draw on the
//! balances remaining at the end of an encounter.
use super::*;
use trace7_rules::cards::selection::{Instead, breach::Outcome};

#[derive(Clone, Copy)]
pub(super) enum Drain {
    Take { cap: i64, gain: i64, tags: i64 },
    Match,
}

/// Balances changed by mandatory success triggers, before any
/// breach payment or replacement. A transfer cannot be spent twice.
#[derive(Default, Clone, Copy)]
pub(super) struct Swing {
    pub lost: i64,
    pub gained: i64,
    pub tags: i64,
}

impl Seat<'_> {
    /// Successful-run losses precede any optional transfer that
    /// replaces the breach. Multiple installations share one Corp bank.
    pub(crate) fn success_drain(&self, server: &str, bank: i64) -> i64 {
        if bank <= 0 || server != "hq" {
            return 0;
        }
        self.rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| p.id)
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

    pub(super) fn denial_value(&self, before: i64, after: i64) -> i64 {
        if after >= before {
            return 0;
        }
        (before - after) * 110
            + self
                .delayed_score(before, after)
                .map_or(0, |(_, value)| value)
    }
}

impl Drain {
    pub(super) fn from_source(source: Option<PrintId>) -> Option<Self> {
        match definition(source?)?.run_notes.instead? {
            Instead::PayToDrain => Some(Self::Match),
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
            Self::Match => bank,
            Self::Take { cap, .. } => bank.min(cap),
        }
    }

    pub(super) fn quoted(self, amount: i64) -> Self {
        match self {
            Self::Take { cap, gain, tags } => Self::Take {
                cap: cap.min(amount),
                gain,
                tags,
            },
            Self::Match => self,
        }
    }

    pub(super) fn value(
        self,
        seat: &Seat<'_>,
        site: &Server,
        bank: i64,
        cash: i64,
        clicks: i64,
        grip: i64,
    ) -> i64 {
        let amount = self.amount(bank);
        if amount <= 0 {
            return 0;
        }
        if site.id == "hq"
            && seat.memory.knowledge.known_hq().any(|id| {
                seat.future_steal(site, id)
                    .is_some_and(|(fee, actions, lost)| {
                        fee <= cash && actions <= clicks && lost <= grip
                    })
            })
        {
            return 0;
        }
        match self {
            Self::Take { gain, tags, .. } => {
                let total = seat.view.runner.tags + tags;
                // Match the actual clear policy. In particular, a rig
                // that runs or mills while tagged need not spend the
                // transfer's proceeds clearing those same tags.
                let keeps = seat.opponent.is_some()
                    && (seat.keep_tag(total)
                        || !seat.tag_has_reply(total) && !seat.tags_cost_capital(total));
                if clicks < total
                    && (seat.tag_damage_at(total, true) > grip
                        || seat.fatal_tag_swap(total)
                        || seat.opponent.is_none())
                {
                    return 0;
                }
                let tags = if keeps { 0 } else { tags };
                let income = gain * amount;
                let denial = seat.denial_value(bank, bank - amount);
                // Costs and rewards are in hundredths of a click.
                (denial + income.min(3) * 70 + income * 65
                    - tags * if clicks >= tags { 250 } else { 350 })
                .max(0)
            }
            Self::Match => {
                // Keep a click to clear the tag, a follow-up run and cash
                // for both. A derezzed route must open outside HQ.
                let opens = seat.view.servers.iter().any(|s| {
                    (s.id == "rd"
                        || !matches!(s.id.as_str(), "hq" | "archives") && !s.root.is_empty())
                        && s.ice.iter().any(|p| !p.rezzed)
                });
                if amount >= 3 && clicks >= 2 && cash >= amount + 5 && opens {
                    500
                } else {
                    0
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
                a.kind == "ability"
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
        let bank = self.view.corp.credits;
        let (drain, take) = match actions.iter().find_map(|a| a.breach).map(|q| q.outcome) {
            Some(Outcome::RandomTrash { .. }) => return self.trash_from_hq(),
            Some(Outcome::InstallProgram { .. }) => return None,
            Some(Outcome::Drain { .. }) => {
                // The forecast can assume a full drain. The actual decision
                // must have an affordable quote for that exact loss.
                let index = actions.iter().position(|a| {
                    matches!(a.breach.map(|q| q.outcome), Some(Outcome::Drain { credits, loss, .. })
                        if credits == loss && i64::from(loss) == bank)
                });
                (Drain::Match, index)
            }
            None => {
                let drain @ Drain::Take { .. } = Drain::from_source(run.source)? else {
                    return None;
                };
                let offered = actions
                    .iter()
                    .filter(|a| a.pick_purpose == Some("replace"))
                    .filter_map(|a| a.amount)
                    .max()?;
                let drain = drain.quoted(offered);
                let index = actions.iter().position(|a| {
                    a.pick_purpose == Some("replace") && a.amount == Some(drain.amount(bank))
                });
                (drain, index)
            }
        };
        if drain.value(
            self,
            self.server(&run.server),
            bank,
            self.credits,
            self.clicks,
            self.hand.len() as i64,
        ) > 0
            && let Some(index) = take
        {
            return Some(index);
        }
        actions.iter().position(|a| {
            a.pick_purpose == Some("replace")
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
