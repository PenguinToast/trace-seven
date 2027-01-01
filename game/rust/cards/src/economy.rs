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
pub use runner::{Bank, RigIncome, Transfer, TrashReward};
mod repeats;
pub use repeats::{Refund, RepeatBasis};
pub mod start;

/// The printed size of each pile affected by an optional sabotage. No
/// private HQ choice or as-yet-unseen card enters this quote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Sabotage {
    pub draw: i64,
    pub amount: i64,
}

impl Effect {
    pub fn sabotage(self) -> Option<u8> {
        match self {
            Self::Runner(RunnerEffect::Response(crate::Response::Sabotage(n))) => Some(n),
            _ => None,
        }
    }
}

impl crate::behavior::Choice {
    /// A free choice between two mutually exclusive benefits.
    pub fn gain_or_draw(&self) -> Option<(i16, u8)> {
        if !self.yes.is_free() || !self.no.is_free() {
            return None;
        }
        match (self.yes.instructions()?, self.no.instructions()?) {
            ([Effect::Gain(n)], [Effect::Draw(d)]) => Some((*n, *d)),
            _ => None,
        }
    }

    /// Read the legal branch, including any draw that resolves before the
    /// Corp chooses its losses. Do not speculate about unrelated effects
    /// or treat paid and compulsory choices as free optional benefits.
    pub fn optional_sabotage(&self) -> Option<Sabotage> {
        if self.side != Side::Runner || !self.yes.is_free() || !self.no.is_free_pass() {
            return None;
        }
        let mut result = Sabotage::default();
        for &step in self.yes.instructions()? {
            match step {
                Effect::Countdown => {}
                Effect::Draw(n) => result.draw += i64::from(n),
                _ => result.amount += i64::from(step.sabotage()?),
            }
        }
        (result.amount > 0).then_some(result)
    }
}

/// Debit only the ordinary pool. A fixed debit requires the entire
/// balance, whereas a per-tag transfer is capped by the current pool.
#[derive(Clone, Copy, Debug)]
pub enum Debit {
    Exact(i16),
    All,
    TransferPerTag(i16),
}

impl Debit {
    /// Amount lost by the Runner, then amount gained by the Corp.
    pub fn quote(self, pool: i64, tags: i64) -> (i64, i64) {
        let pool = pool.max(0);
        match self {
            Self::Exact(n) if pool >= i64::from(n) => (i64::from(n), 0),
            Self::Exact(_) => (0, 0),
            Self::All => (pool, 0),
            Self::TransferPerTag(n) => {
                let amount = tags.max(0).saturating_mul(i64::from(n)).min(pool);
                (amount, amount)
            }
        }
    }
}

/// A printed resource instruction. Both execution and planning read the
/// same values, including the title of any newly created events.
#[derive(Clone, Copy, Debug)]
pub enum Income {
    Joint {
        corp: i16,
        runner: i16,
    },
    Debit(Debit),
    Draw(RunnerDraw),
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
            Self::Draw(rule) => {
                let (n, bonus) = rule.quote(
                    g.context().stats.grip,
                    g.count(Count::GripLimit) as usize,
                    |cards| g.count(Count::RunnerCards(cards)) as usize,
                );
                let draw = Effect::Draw(u8::try_from(n).map_err(|_| "Draw limit")?);
                match bonus {
                    Some(payment) => g.queue(&[draw, payment]),
                    None => g.queue(&[draw]),
                }
            }
            Self::Joint { corp, runner } => {
                if corp > 0 {
                    g.gain(Side::Corp, corp)?;
                }
                g.gain(Side::Runner, runner)
            }
            Self::Debit(rule) => {
                let stats = g.context().stats;
                let (loss, gain) =
                    rule.quote(stats.runner_credits.into(), stats.effective_tags.into());
                let debit = Effect::Corp(CorpEffect::LoseRunnerCredits(loss as i16));
                match rule {
                    Debit::Exact(_) if loss == 0 => Ok(()),
                    Debit::TransferPerTag(_) => g.queue(&[debit, Effect::Gain(gain as i16)]),
                    _ => g.queue(&[debit]),
                }
            }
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

/// Counts available both during resolution and from the Runner's own
/// heap and faceup rig. A card being played has not entered the heap.
#[derive(Clone, Copy, Debug)]
pub enum RunnerCards {
    Resources(&'static str),
    DoublesInHeap,
    CopiesInHeap,
}

impl RunnerCards {
    pub fn count(
        self,
        source: Option<PrintId>,
        heap: impl Iterator<Item = PrintId>,
        rig: impl Iterator<Item = PrintId>,
    ) -> usize {
        match self {
            Self::Resources(subtype) => rig
                .filter(|p| {
                    p.card().kind == trace7_catalog::Kind::Resource && p.card().has_subtype(subtype)
                })
                .count(),
            Self::DoublesInHeap => heap.filter(|p| p.card().has_subtype("double")).count(),
            Self::CopiesInHeap => heap.filter(|p| Some(*p) == source).count(),
        }
    }

    pub(crate) const fn on_play(self, base: i16) -> crate::Trigger {
        CreditRule::PerRunnerCard { base, cards: self }.on_play()
    }
}

/// Evaluate after the event leaves grip. A pending per-tag payment must
/// use the balance after any reactions to the draw have resolved.
#[derive(Clone, Copy, Debug)]
pub enum RunnerDraw {
    ToLimit,
    PerResourceThenTags(&'static str),
}

impl RunnerDraw {
    pub(crate) const fn on_play(self) -> crate::Trigger {
        Income::Draw(self).on_play()
    }

    pub fn quote(
        self,
        grip: usize,
        limit: usize,
        count: impl FnOnce(RunnerCards) -> usize,
    ) -> (usize, Option<Effect>) {
        match self {
            Self::ToLimit => (limit.saturating_sub(grip), None),
            Self::PerResourceThenTags(kind) => (
                count(RunnerCards::Resources(kind)),
                Some(Effect::GainPerTag),
            ),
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
    PerRunnerAgenda(i16),
    PerArchiveType { base: i16, agenda_bonus: i16 },
    PerRunnerCard { base: i16, cards: RunnerCards },
}

impl CreditRule {
    pub fn runner_agenda_bonus(self, count: usize) -> i64 {
        match self {
            Self::PerRunnerAgenda(rate) => i64::from(rate) * count as i64,
            _ => 0,
        }
    }

    pub fn archive_bonus(self, counts: impl FnOnce() -> (usize, usize)) -> i64 {
        let Self::PerArchiveType { agenda_bonus, .. } = self else {
            return 0;
        };
        let (types, agendas) = counts();
        types as i64
            + if agendas > 0 {
                i64::from(agenda_bonus)
            } else {
                0
            }
    }

    fn base(self) -> i64 {
        match self {
            Self::PerArchiveType { base, .. }
            | Self::PerScoredTitle { base }
            | Self::PerRunnerCard { base, .. } => i64::from(base),
            _ => 0,
        }
    }

    pub fn adjustment(self, grip: i64, pool: i64, titles: impl FnOnce() -> i64) -> i64 {
        match self {
            Self::PerGripCard => grip,
            Self::LosePerGripCard => -grip.min(pool.max(0)),
            Self::PerScoredTitle { .. } => titles(),
            Self::PerArchiveType { .. } | Self::PerRunnerCard { .. } | Self::PerRunnerAgenda(_) => {
                0
            }
        }
    }

    pub(crate) const fn on_play(self) -> crate::Trigger {
        Income::Variable(self).on_play()
    }

    pub fn apply(self, g: &mut dyn Actions) -> Result {
        if let Self::PerRunnerCard { base, cards } = self {
            return g.gain(Side::Runner, base + g.count(Count::RunnerCards(cards)));
        }
        let stats = g.context().stats;
        let amount = self.base()
            + self.runner_agenda_bonus(g.count(Count::RunnerAgendas) as usize)
            + self.archive_bonus(|| {
                (
                    g.count(Count::FaceupArchiveTypes) as usize,
                    g.count(Count::FaceupAgendas) as usize,
                )
            })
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

    pub(crate) fn instructions<'a>(steps: impl IntoIterator<Item = &'a Effect>) -> Self {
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
                Effect::Countdown => {}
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
    /// Credits and changes to the Runner's next turn on each free
    /// answer. Both branches are available to the Corp when played.
    pub fn corp_credit_clicks(&self) -> Option<[(i16, i16); 2]> {
        let crate::TriggerCallback::Optional(choose) = self.binding(Event::Played)? else {
            return None;
        };
        let choice = choose();
        if choice.side != Side::Corp || !self.play.is_empty() || self.triggers.len() != 1 {
            return None;
        }
        let terms = |b: &crate::behavior::Branch| {
            if !b.is_free() {
                return None;
            }
            match b.instructions()? {
                [
                    Effect::Gain(n),
                    Effect::Corp(CorpEffect::NextActions(delta)),
                ] => Some((*n, *delta)),
                _ => None,
            }
        };
        Some([terms(&choice.yes)?, terms(&choice.no)?])
    }

    /// The Runner can choose exactly one of these free answers, in order.
    pub fn runner_gain_or_draw(&self) -> Option<(i16, u8)> {
        let crate::TriggerCallback::Optional(choose) = self.binding(Event::Played)? else {
            return None;
        };
        let choice = choose();
        if choice.side != Side::Runner || !self.play.is_empty() || self.triggers.len() != 1 {
            return None;
        }
        choice.gain_or_draw()
    }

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

    /// The best return for a dedicated advancement bank. Leave counters
    /// with a turn-start reward to that card's separate income plan.
    pub fn advancement_cash_out(&self, advancement: i16) -> Option<i16> {
        if !self.advanceable || self.timing.uses_advancement_at_start {
            return None;
        }
        self.abilities
            .iter()
            .filter_map(|a| a.advancement_cash_out(advancement))
            .max()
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
        let mut out = Economy::instructions(self.play);
        if let Some([(a, _), (b, _)]) = self.corp_credit_clicks() {
            out.credits += i64::from(a.min(b));
        }
        // Some gains precede a conditional loss or an opponent's choice.
        // Only the printed payment to the active player is guaranteed.
        for t in self.triggers.iter().filter(|t| t.on == Event::Played) {
            match t.effect(None) {
                // A new hand is not additional cards in the current one.
                Some(Effect::ShuffleHandAndDiscard) => out.follow_up = FollowUp::Other,
                Some(Effect::Draw(n)) if out.follow_up == FollowUp::None => {
                    out.draw += i64::from(n);
                }
                Some(step) => out.credits += i64::from(step.credit_gain().unwrap_or(0)),
                None => {}
            }
            if let Some(crate::TriggerCallback::Income(instruction)) = t.body.callback() {
                match instruction {
                    Income::Variable(rule) => {
                        out.credits += rule.base();
                        out.variable = Some(rule);
                    }
                    Income::Joint { corp, .. } => {
                        out.credits += i64::from(corp);
                        out.follow_up = FollowUp::Other;
                    }
                    Income::Debit(_)
                    | Income::TurnStart(_)
                    | Income::Accumulate(_)
                    | Income::Transfer(_)
                    | Income::Advancement(_)
                    | Income::BonusOrLosePool { .. } => {}
                    Income::Draw(_) | Income::ResetPool { .. } | Income::CreateEvents { .. } => {
                        out.follow_up = FollowUp::Other
                    }
                }
            }
        }
        out
    }
}

impl Ability {
    /// Bind the same copy-specific counters used before paying the trash cost.
    pub fn advancement_cash_out(&self, advancement: i16) -> Option<i16> {
        use crate::ability::{Cost, Counters};
        let Cost::TrashAndAdvance(required) = self.cost else {
            return None;
        };
        if i16::from(required) > advancement {
            return None;
        }
        if required > 0
            && let [Effect::Gain(amount)] = self.effects()
        {
            return Some(*amount);
        }
        match self.cash_out_effect(Counters {
            advancement,
            ..Counters::default()
        })? {
            Effect::Gain(amount) => Some(amount),
            _ => None,
        }
    }

    pub fn economy(&self, power: i16) -> Economy {
        match self.per_power() {
            Some(sequence) => sequence.economy(power),
            None => Economy::instructions(self.effects()),
        }
    }
}

impl crate::ability::PerPower {
    pub(crate) fn economy(self, power: i16) -> Economy {
        Economy::instructions(self.groups(power).flatten())
    }
}

/// Alternate printings of the same title do not increase this payout.
pub fn distinct_titles(prints: impl Iterator<Item = PrintId>) -> usize {
    prints
        .map(|id| id.card().title.as_str())
        .collect::<std::collections::HashSet<_>>()
        .len()
}

/// Count distinct kinds and agenda copies among faceup Archives cards.
pub fn archive_counts(faceup: impl Iterator<Item = PrintId>) -> (usize, usize) {
    let mut kinds = 0u16;
    let mut agendas = 0;
    for id in faceup {
        let kind = id.card().kind;
        kinds |= 1 << kind as u8;
        agendas += usize::from(kind == trace7_catalog::Kind::Agenda);
    }
    (kinds.count_ones() as usize, agendas)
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

#[test]
fn optional_sabotage_requires_a_costless_decline_without_any_other_effect() {
    use crate::behavior::{Branch, Immediate, Label, Price};

    let esa =
        crate::definition(trace7_catalog::id("esa_afontov_eco_insurrectionist").unwrap()).unwrap();
    let Some(crate::TriggerCallback::Optional(offer)) = esa.binding(Event::FirstCore) else {
        panic!("missing first core damage choice");
    };
    let mut choice = offer();
    let expected = Some(Sabotage { draw: 1, amount: 2 });
    assert_eq!(choice.optional_sabotage(), expected);
    choice.no = Branch::pass(Label::Answer);
    assert_eq!(choice.optional_sabotage(), expected);
    for alternative in [
        Branch::pass(Label::Answer).paying(Price::credits(1)),
        Branch::steps(Label::Answer, &[]).paying(Price::credits(1)),
        Branch::immediate(Label::Answer, Immediate::TrashSelf),
        Branch::steps(Label::Answer, &[Effect::Draw(1)]),
    ] {
        choice.no = alternative;
        assert_eq!(choice.optional_sabotage(), None);
    }
}
