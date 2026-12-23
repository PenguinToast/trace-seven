//! Public resource terms of a printed play or ability. These describe the
//! owner's instructions before discounts and reactions. Resolution still
//! performs each instruction in order, with the original interruption points.
use crate::{
    Ability, CorpEffect, Definition, Effect, Event, Orders, RunnerEffect, Selection,
    ai::Hint,
    behavior::{Actions, Count, Result},
    orders::Search,
    selection::RunnerPile,
};
use trace7_catalog::{PrintId, Side};

mod runner;
pub use runner::{Bank, RigIncome, Transfer};
mod repeats;
pub use repeats::{Refund, RepeatBasis};
pub mod start;

/// A printed resource instruction. Both execution and planning read the
/// same values, including the title of any newly created events.
#[derive(Clone, Copy, Debug)]
pub enum Income {
    Variable(CreditRule),
    TurnStart(start::Payout),
    Transfer(Transfer),
    Accumulate(Bank),
    /// Evaluate the printed payout after placing the counter.
    Advancement(fn(usize) -> i16),
    BonusOrLosePool {
        minimum: i16,
        bonus: i16,
    },
    ResetPool {
        side: Side,
        credits: i16,
    },
    CreateEvents {
        print: &'static str,
        copies: u8,
    },
}

impl Income {
    pub(crate) const fn on_play(self) -> crate::Trigger {
        self.on(Event::Played)
    }

    pub(crate) const fn on(self, on: Event) -> crate::Trigger {
        crate::Trigger {
            on,
            body: crate::Body::Callback(crate::TriggerCallback::Income(self)),
        }
    }

    pub fn apply(self, g: &mut dyn Actions) -> Result {
        match self {
            Self::Variable(rule) => rule.apply(g),
            Self::TurnStart(rule) => rule.apply(g),
            Self::Transfer(rule) => g.credit_transfer(rule),
            Self::Accumulate(rule) => rule.apply(g),
            Self::Advancement(amount) => {
                let payout = amount(g.context().advancement);
                g.gain(Side::Corp, payout)
            }
            Self::BonusOrLosePool { minimum, bonus } => {
                let balance = g.context().stats.corp_credits;
                g.gain(
                    Side::Corp,
                    if balance >= minimum { bonus } else { -balance },
                )
            }
            Self::ResetPool { side, credits } => {
                let stats = g.context().stats;
                let balance = match side {
                    Side::Corp => stats.corp_credits,
                    Side::Runner => stats.runner_credits,
                };
                g.lose_credits(side, balance);
                g.gain(side, credits)
            }
            Self::CreateEvents { print, copies } => g.create_events(print, copies),
        }
    }
}

/// A variable credit change is priced when its instruction resolves. In
/// particular, a loss following a gain uses the new pool, including reactions.
#[derive(Clone, Copy, Debug)]
pub enum CreditRule {
    PerGripCard,
    LosePerGripCard,
    PerScoredTitle { base: i16 },
}

impl CreditRule {
    fn base(self) -> i64 {
        match self {
            Self::PerScoredTitle { base } => i64::from(base),
            _ => 0,
        }
    }

    pub fn adjustment(self, grip: i64, pool: i64, titles: impl FnOnce() -> i64) -> i64 {
        match self {
            Self::PerGripCard => grip,
            Self::LosePerGripCard => -grip.min(pool.max(0)),
            Self::PerScoredTitle { .. } => titles(),
        }
    }

    pub(crate) const fn on_play(self) -> crate::Trigger {
        Income::Variable(self).on_play()
    }

    pub fn apply(self, g: &mut dyn Actions) -> Result {
        let stats = g.context().stats;
        let amount = self.base()
            + self.adjustment(stats.grip as i64, stats.corp_credits.into(), || {
                g.count(Count::DistinctScoredTitles(Side::Corp)).into()
            });
        g.gain(
            Side::Corp,
            amount
                .try_into()
                .map_err(|_| "Credit change out of range")?,
        )
    }
}

/// Consequences that affect hand space or the ability to chain another play.
/// An unknown continuation is never a guaranteed funding source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FollowUp {
    #[default]
    None,
    Install,
    Play,
    Recover,
    Return(u8),
    ReturnAny,
    Other,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Economy {
    pub credits: i64,
    /// Cards that must be available before returning any of them.
    pub draw: i64,
    pub lose_click: bool,
    pub follow_up: FollowUp,
    pub variable: Option<CreditRule>,
}

impl Economy {
    /// Number of cards consumed from the deck if the instruction succeeds.
    pub fn net_draw(self) -> i64 {
        match self.follow_up {
            FollowUp::Return(n) => self.draw - i64::from(n),
            _ => self.draw,
        }
    }

    pub fn cash_only(self) -> bool {
        self.credits > 0 && self.draw == 0 && !self.lose_click
    }

    pub fn direct(self) -> bool {
        self.follow_up == FollowUp::None && !self.lose_click && self.variable.is_none()
    }

    pub(crate) fn instructions(steps: &[Effect], mut power: i16) -> Self {
        let mut out = Self::default();
        for &step in steps {
            match step {
                Effect::Gain(n) => out.credits += i64::from(n),
                Effect::Draw(n) => out.draw += i64::from(n),
                Effect::GainTogether {
                    credits,
                    cards,
                    publicity,
                } => {
                    out.credits += i64::from(credits);
                    out.draw += i64::from(cards);
                    if publicity > 0 {
                        out.follow_up = FollowUp::Other;
                    }
                }
                Effect::LoseClick => out.lose_click = true,
                Effect::Runner(RunnerEffect::DrawPerPower { credit_change }) => {
                    let each = Self::instructions(&power_step(credit_change), 0);
                    let n = i64::from(power.max(0));
                    out.draw += n * each.draw;
                    out.credits += n * each.credits;
                }
                Effect::Runner(RunnerEffect::DepletePower(n)) => power -= depletion(power, n),
                // This extra placement does not consume the payout.
                Effect::RunnerPile(RunnerPile::VirusOnCorp) => {}
                Effect::Corp(CorpEffect::SelectCards(Selection::GrantedPlay))
                    if out.follow_up == FollowUp::Install => {}
                _ if out.follow_up != FollowUp::None => out.follow_up = FollowUp::Other,
                Effect::Corp(CorpEffect::Orders(Orders::InstallSeveral { .. })) => {
                    out.follow_up = FollowUp::Install
                }
                Effect::Corp(CorpEffect::Orders(Orders::PlayNonterminal)) => {
                    out.follow_up = FollowUp::Play
                }
                Effect::Corp(CorpEffect::ToHq(Search::Recover)) => {
                    out.follow_up = FollowUp::Recover
                }
                Effect::Corp(CorpEffect::SelectCards(Selection::TopOfDeck)) => {
                    out.follow_up = FollowUp::Return(1)
                }
                Effect::Corp(CorpEffect::ShuffleFromHand(n)) => out.follow_up = FollowUp::Return(n),
                Effect::Corp(CorpEffect::ShuffleUpToFromHand(None)) => {
                    out.follow_up = FollowUp::ReturnAny
                }
                _ => out.follow_up = FollowUp::Other,
            }
        }
        out
    }
}

impl Definition {
    pub fn play_income(&self) -> impl Iterator<Item = Income> + '_ {
        self.income_on(Event::Played)
    }

    pub fn income_on(&self, event: Event) -> impl Iterator<Item = Income> + '_ {
        self.triggers
            .iter()
            .filter_map(move |t| match t.body.callback() {
                Some(crate::TriggerCallback::Income(rule)) if t.on == event => Some(rule),
                _ => None,
            })
    }

    pub fn advancement_income(&self) -> Option<fn(usize) -> i16> {
        self.income_on(Event::Advanced).find_map(|rule| match rule {
            Income::Advancement(amount) => Some(amount),
            _ => None,
        })
    }

    /// Bind the same copy-specific counters used before paying the trash cost.
    pub fn advancement_cash_out(&self, advancement: i16) -> Option<i16> {
        use crate::ability::{Cost, Counters};
        if !self.advanceable {
            return None;
        }
        self.abilities.iter().find_map(|ability| {
            if !matches!(ability.cost, Cost::TrashAndAdvance(0)) {
                return None;
            }
            match ability.cash_out_effect(Counters {
                advancement,
                ..Counters::default()
            })? {
                Effect::Gain(amount) => Some(amount),
                _ => None,
            }
        })
    }

    /// Strategic opt-in for using a play as a refill. Numerical terms
    /// always come from the printed instructions, including click losses.
    pub fn refill(&self) -> Option<Economy> {
        self.ai
            .iter()
            .any(|h| matches!(h, Hint::Refill))
            .then(|| self.play_economy())
    }

    pub fn play_economy(&self) -> Economy {
        let mut out = Economy::instructions(self.play, 0);
        // Some gains precede a conditional loss or an opponent's choice.
        // Only the printed payment to the active player is guaranteed.
        for t in self.triggers.iter().filter(|t| t.on == Event::Played) {
            if let Some(n) = t.effect(None).and_then(|step| step.credit_gain()) {
                out.credits += i64::from(n);
            }
            if let Some(crate::TriggerCallback::Income(instruction)) = t.body.callback() {
                match instruction {
                    Income::Variable(rule) => {
                        out.credits += rule.base();
                        out.variable = Some(rule);
                    }
                    Income::TurnStart(_)
                    | Income::Accumulate(_)
                    | Income::Transfer(_)
                    | Income::Advancement(_)
                    | Income::BonusOrLosePool { .. } => {}
                    Income::ResetPool { .. } | Income::CreateEvents { .. } => {
                        out.follow_up = FollowUp::Other
                    }
                }
            }
        }
        out
    }
}

impl Ability {
    pub fn economy(&self, power: i16) -> Economy {
        Economy::instructions(self.effects(), power)
    }
}

/// The number of repetitions is fixed before the first draw. Each step is
/// queued separately so that reactions resolve before the next payment.
pub fn power_step(credit_change: i16) -> [Effect; 2] {
    [Effect::Gain(credit_change), Effect::Draw(1)]
}

pub fn depletion(power: i16, count: u8) -> i16 {
    power.clamp(0, count.into())
}

/// Alternate printings of the same title do not increase this payout.
pub fn distinct_titles(prints: impl Iterator<Item = PrintId>) -> usize {
    prints
        .map(|id| id.card().title.as_str())
        .collect::<std::collections::HashSet<_>>()
        .len()
}

/// A printed source of credits for repeated activation planning. The
/// instruction fixes the amount. The available balance is seat-visible.
#[derive(Clone, Copy, Debug)]
pub enum Payout {
    FromCounters(i16),
    TakeAllPlus(i16),
    Fixed(i16),
}

impl Payout {
    pub fn amount(self, balance: i64) -> i64 {
        match self {
            Self::FromCounters(limit) => balance.min(i64::from(limit)),
            Self::TakeAllPlus(extra) => balance + i64::from(extra),
            Self::Fixed(n) => i64::from(n),
        }
    }

    pub fn repeated(self, uses: i64, balance: Option<i64>) -> i64 {
        match self {
            Self::FromCounters(limit) => (uses * i64::from(limit)).min(balance.unwrap_or(i64::MAX)),
            Self::TakeAllPlus(extra) => balance.unwrap_or(0) + uses * i64::from(extra),
            Self::Fixed(n) => uses * i64::from(n),
        }
    }
}

impl Definition {
    /// A later run may require repayment. This describes the immediate
    /// gain when the Runner spends the first click, including a paid toll.
    pub fn first_runner_click_income(&self) -> Option<i16> {
        self.modifiers.iter().find_map(|m| match m {
            crate::Modifier::FirstClickIncome(amount) => Some(*amount),
            _ => None,
        })
    }

    /// Immediate Archives recovery. An activation removes this source
    /// and consumes no clicks, so the copy can protect one breach.
    pub fn archive_recovery(&self) -> Option<(&Ability, u8)> {
        self.abilities
            .iter()
            .find_map(|a| match (a.cost, a.effects()) {
                (crate::Cost::RemoveSelf, [Effect::Corp(CorpEffect::Recycle(n))]) => Some((a, *n)),
                _ => None,
            })
    }

    /// Guaranteed credits placed on this copy when it rezzes. An optional
    /// deposit, an external observer or a later refill isn't available yet.
    pub fn credits_loaded_on_rez(&self) -> i64 {
        self.triggers
            .iter()
            .filter(|t| t.on == Event::Rezzed)
            .filter_map(|t| match t.effect(None)? {
                Effect::Load(n) => Some(i64::from(n)),
                _ => None,
            })
            .sum()
    }

    pub fn income_abilities(&self) -> impl Iterator<Item = (&Ability, Payout)> {
        self.abilities.iter().filter_map(|a| Some((a, a.payout?)))
    }

    pub fn collects_counters(&self) -> bool {
        self.income_abilities()
            .any(|(_, payout)| matches!(payout, Payout::FromCounters(_)))
    }
}

/// Mandatory draws before the newly active source becomes available.
pub fn rez_draws(id: PrintId) -> usize {
    crate::effects(id, Event::Rezzed)
        .filter_map(|e| match e {
            Effect::Draw(n) => Some(usize::from(n)),
            _ => None,
        })
        .sum()
}
