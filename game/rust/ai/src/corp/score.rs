//! Fast scoring. A continuation can include a move which becomes legal
//! after an install or payment. The first step must have a live menu index.
//! No projected action or private target survives the next observation.
use super::*;
mod balances;
mod distinct;
mod frontier;
pub(crate) use balances::transfer_all;
use balances::{Balances, installed};
use frontier::Frontier;
use resources::{Dividend, dividend};
use trace7_rules::cards::selection::{Destination, Target as CardTarget};
const MAX_DEPTH: u8 = 9;
mod tags;
#[cfg(test)]
pub(super) use distinct::Bonus as Reward;
use distinct::{ActionType, Bonus, Pattern};
use trace7_rules::cards::{
    CorpEffect,
    ability::Cost,
    orders::{
        Amount, Benefit, Install, Installed, LocalAdvancement, LocalCards, Orders, Placement, Rule,
        TagPayment,
    },
};

/// Installed targets quote their live requirement. A fresh install
/// inherits the room's discount. Only a basic install spends an action,
/// and a granted install may come from somewhere other than HQ.
#[derive(Clone, Copy)]
enum Location<'s> {
    Board(&'s Server),
    Hand(&'s Server, Option<usize>),
    Granted(&'s Server),
}

impl<'s> Location<'s> {
    fn room(self) -> &'s Server {
        match self {
            Self::Board(s) | Self::Hand(s, _) | Self::Granted(s) => s,
        }
    }
    fn fresh(self) -> bool {
        !matches!(self, Self::Board(_))
    }
    fn from_hand(self) -> bool {
        matches!(self, Self::Hand(..))
    }
}

/// Changes from a setup action before the forecast starts. Keep physical
/// balances and board occupancy separate from the ongoing search state.
#[derive(Default, Clone, Copy)]
struct Preparation {
    balances: Balances,
    extra_protected: bool,
}

type Quality = (i64, i64, i64, i64, i64);

#[derive(Clone)]
pub(super) struct Line<'a> {
    pub action: usize,
    pub donor_target: Option<String>,
    pub target: &'a str,
    pub installing: bool,
    pub wins: bool,
    /// Only the chosen scoring line can remove agendas from Archives.
    pub recycle: u8,
    pub remaining_bank: i64,
    pub(super) hq: Option<usize>,
    /// The review lane records the exact physical offers in the search,
    /// without increasing the live scoring loop's allocation cost.
    #[cfg(test)]
    pub sequence: Vec<usize>,
    #[cfg(test)]
    pub reward: Option<Bonus>,
    pub(super) quality: Quality,
}

impl Line<'_> {
    // Both the planning menu and the subsequent picker must agree
    // even when two physical copies yield exactly the same score.
    fn intent(&self) -> (usize, &str, Option<&str>) {
        (self.action, self.target, self.donor_target.as_deref())
    }
}

pub(super) fn placement(action: &Offer) -> bool {
    rules(action).is_some_and(|d| {
        d.tag_placement().is_some()
            || transfer_all(d)
            || deposit_op(d).is_some()
            || deposit_ability(action).is_some()
            || assets::public_transfer(d).is_some()
            || recycle::capacity(d).is_some()
            || remotes::placement(d)
            || matches!(
                d.order_rule,
                Some(Rule::AdvanceLocal { .. } | Rule::Transfer { .. })
            )
            || placement_count(d.play, true).is_some()
            || free_placement(d).is_some()
            || placement_play(d).is_some()
            || d.abilities
                .iter()
                .any(|a| placement_count(a.effects(), true).is_some())
    })
}

pub(crate) fn placement_count(actions: &[Effect], older: bool) -> Option<i64> {
    actions.iter().find_map(|e| match e {
        // Individually distributed counters may all target the same agenda.
        // The operation must still meet its play conditions in acceleration().
        Effect::Corp(CorpEffect::Orders(
            Orders::PlaceAnywhere(n) | Orders::Distribute(n) | Orders::PlaceIndividually(n),
        )) => Some(i64::from(*n)),
        Effect::AdvancePrevious(n) if older => Some(i64::from(*n)),
        Effect::Corp(CorpEffect::Orders(Orders::PlaceOn { count, target }))
            if match target {
                Placement::PreviouslyInstalled => older,
                Placement::AdvanceableIce => false,
                _ => true,
            } =>
        {
            Some(i64::from(*count))
        }
        _ => None,
    })
}

pub(crate) fn discount(card: &Seen) -> i64 {
    if card.suppressed {
        return 0;
    }
    rules(card)
        .and_then(|d| {
            d.modifiers.iter().find_map(|m| match m {
                Modifier::AdvancementHere(n) if *n < 0 => Some(-i64::from(*n)),
                _ => None,
            })
        })
        .unwrap_or_default()
}

#[derive(Clone, Copy)]
enum Move {
    Advance(Option<fn(usize) -> i16>),
    Place(i64),
    FundedPlacement(i64, i64),
    Expend {
        amount: i64,
        shelter: Option<usize>,
    },
    TrashHq {
        amount: i64,
        minimum: usize,
    },
    Recycle(i64),
    /// Hidden support must be rezzed before the *first* double.
    DoublePlacement {
        amount: i64,
        setup: Option<usize>,
        active: bool,
    },
    Tags(&'static Amount),
    Boost(i64),
    Install(i64),
    Discount(i64),
    Cash(i64),
    Dividend(i64, Dividend),
    Deposit(i64, Option<&'static CardTarget>),
    Withdraw(i64, Option<usize>),
    Collect,
    Tag(i64),
}

fn deposit_op(d: &'static Definition) -> Option<Move> {
    let rule = d.target()?;
    let Destination::AdvanceAndLock(n) = rule.destination else {
        return None;
    };
    (!rule.remote_root && rule.owner.is_none_or(|s| s.is_corp()))
        .then_some(Move::Deposit(i64::from(n), Some(rule)))
}

fn deposit_ability(a: &Offer) -> Option<Move> {
    if a.kind != OfferKind::Ability {
        return None;
    }
    let ability = a.direct_ability()?;
    let [
        Effect::Corp(CorpEffect::Orders(Orders::PlaceOn {
            count,
            target: Placement::AdvanceableIce,
        })),
    ] = ability.effects()
    else {
        return None;
    };
    matches!(ability.cost, Cost::Agenda(1)).then_some(Move::Deposit(i64::from(*count), None))
}

struct Step {
    index: Option<usize>,
    movement: Move,
    category: ActionType,
    price: i64,
    clicks: i64,
    copies: i64,
}

#[derive(Clone, Copy)]
struct Progress {
    balances: Balances,
    donor_target: Option<usize>,
    hq: usize,
    discarded_agenda: bool,
    sheltered: usize,
    recycle: u8,
    played_double: bool,
    installed: bool,
    need: i64,
    credits: i64,
    clicks: i64,
    physical_tags: i64,
    counters: i64,
    spent: i64,
    first: Option<usize>,
    pattern: Option<Pattern>,
    reward: Option<Bonus>,
}

/// The printed threshold for each extra point can differ from
/// the current requirement to score the agenda.
#[derive(Clone, Copy)]
struct BonusPoints {
    base: i64,
    each: i64,
    needed: i64,
}

impl BonusPoints {
    fn new(v: &Observation, p: &Seen) -> Option<Self> {
        let scoring = rules(p)?.scoring?;
        let each = scoring.overadvance.filter(|&n| n > 0)?;
        let face = printed(p)?;
        let printed = face.points?;
        // Extra agenda counters can buy abilities without adding points.
        // Only count steps the card itself values at one point each.
        let goal = (v.corp.goal - v.corp.points - i64::from(printed)).max(0);
        let needed = (1..=goal)
            .take_while(|&n| {
                i16::try_from(n).is_ok_and(|k| {
                    i64::from(scoring.value(trace7_rules::Side::Corp, k, printed))
                        == i64::from(printed) + n
                })
            })
            .count() as i64;
        if needed == 0 {
            return None;
        }
        Some(Self {
            base: i64::from(face.advancement?),
            each: i64::from(each),
            needed,
        })
    }

    fn at(self, n: i64) -> i64 {
        ((n - self.base).max(0) / self.each).min(self.needed)
    }
}

/// Pay the smallest amount that delivers the reachable points. Keep
/// excess credits for the next advance, a rez, or a further score.
fn placement_size(need: i64, counters: i64, limit: i64, bonus: Option<BonusPoints>) -> i64 {
    let mut n = need.min(limit);
    if let Some(b) = bonus {
        let extra = b.at(counters + limit);
        if extra > 0 {
            n = n.max(b.base + b.each * extra - counters);
        }
    }
    n
}

pub(crate) fn placement_payment(v: &Observation, p: &Seen, limit: i64) -> i64 {
    placement_size(
        left(p),
        p.counters.advancement,
        limit,
        BonusPoints::new(v, p),
    )
}

struct Search<'a, 's, 'o> {
    frontier: Option<&'o mut Frontier<'a>>,
    seat: &'s Seat<'s>,
    target: &'a Seen,
    installing: bool,
    points: i64,
    goal: i64,
    held_award: Option<(&'s str, i64)>,
    refund: i64,
    fills_room: bool,
    lethal: bool,
    setup: i64,
    batch: Option<BonusPoints>,
    steps: Vec<Step>,
    best: Option<Line<'a>>,
    budget: u16,
    #[cfg(test)]
    path: Vec<usize>,
}

impl Search<'_, '_, '_> {
    /// Some plays discard HQ directly. A credit-based hand limit can
    /// do the same indirectly after scoring. Count spare clicks as cash.
    fn archives_cost(&self, state: Progress) -> Option<i64> {
        let s = self.seat;
        if !state.discarded_agenda && !(self.installing && s.bank_hq()) {
            return Some(0);
        }
        let others = s
            .hand
            .iter()
            .filter(|p| agenda(*p) && p.uid != self.target.uid)
            .count() as i64;
        let budget = schedule::Bank {
            credits: state.credits,
            clicks: state.clicks,
            ..s.bank()
        }
        .scored(self.target.id?, 0);
        let cash = budget.credits + budget.clicks;
        let room = if state.discarded_agenda {
            0
        } else {
            (s.view.corp.limit + cash - s.view.corp.credits).max(0)
        };
        if room >= others {
            return Some(0);
        }
        let site = s.server("archives");
        let guard = s.coverage_after(site, cash, None);
        (guard.stop || guard.tax > s.view.runner.credits as f64 + 3.).then_some(4 * (others - room))
    }

    fn visit(&mut self, state: Progress, depth: u8) {
        if state.installed && state.need <= 0 {
            // A distinct-action click is restricted. Do not price it as
            // an ordinary click unless this line actually spends it.
            if state.reward == Some(Bonus::Action) && state.pattern.is_some() {
                return;
            }
            if let Some(index) = state.first {
                // Operations and installs spend other cards. Whole-hand costs
                // and agenda expenditures may consume the reserved copy.
                let bonus = self
                    .held_award
                    .filter(|&(uid, _)| {
                        state.hq > 0
                            && !state.discarded_agenda
                            && state.sheltered == 0
                            && (state.recycle == 0
                                || !self
                                    .seat
                                    .recycling_plan(self.target, state.recycle)
                                    .from_hand
                                    .iter()
                                    .any(|p| p.uid == uid))
                    })
                    .map_or(0, |(_, n)| n);
                let points = self.points + bonus + self.batch.map_or(0, |b| b.at(state.counters));
                let wins = points >= self.goal
                    || self.lethal && self.seat.lethal_score_after(self.target, state.credits);
                // A score that gives up another prize in Archives may
                // cost the game. Winning scores need no next turn.
                let exposure = if wins {
                    0
                } else if let Some(loss) = self.archives_cost(state) {
                    loss
                } else {
                    return;
                };
                let quality = (
                    points.min(self.goal),
                    state.credits + 2 * state.clicks - state.spent - exposure
                        + self.setup
                        + if state.hq > 0 {
                            self.seat
                                .tagged_follow_up(self.target, state.credits, state.clicks)
                        } else {
                            0
                        },
                    -state.spent,
                    state.clicks,
                    -i64::from(depth),
                );
                let improves = self
                    .best
                    .as_ref()
                    .is_none_or(|l| (wins, quality) > (l.wins, l.quality));
                if improves || self.frontier.is_some() {
                    let line = Line {
                        donor_target: state
                            .donor_target
                            .and_then(|ix| installed(self.seat.view).nth(ix))
                            .map(|p| p.uid.clone()),
                        action: index,
                        target: &self.target.uid,
                        installing: self.installing,
                        wins,
                        recycle: state.recycle,
                        remaining_bank: state.credits,
                        // Do not let a later forecast reuse the added agenda.
                        hq: (bonus == 0
                            && !state.discarded_agenda
                            && state.sheltered == 0
                            && state.balances.unchanged())
                        .then_some(state.hq),
                        #[cfg(test)]
                        sequence: self.path.clone(),
                        #[cfg(test)]
                        reward: state.reward,
                        quality,
                    };
                    if let Some(frontier) = &mut self.frontier {
                        frontier.offer(&line);
                    }
                    if improves {
                        self.best = Some(line);
                    }
                }
            }
            return;
        }
        if depth >= MAX_DEPTH || self.budget == 0 {
            return;
        }
        self.budget -= 1;
        for i in 0..self.steps.len() {
            let step = &self.steps[i];
            let (mut clicks, mut price, mut index) = (step.clicks, step.price, step.index);
            if let Move::DoublePlacement { setup, active, .. } = step.movement {
                if state.played_double {
                    clicks = 2;
                } else if active && index.is_none() {
                    // During a private look, no operation is on the menu.
                    clicks = 1;
                } else if let Some(rez) = setup {
                    clicks = 1;
                    price += cost(&self.seat.view.offers[rez]);
                    index = Some(rez);
                }
            }
            if step.copies <= 0 || clicks > state.clicks || price > state.credits {
                continue;
            }
            let mut next = Progress {
                credits: state.credits - price,
                clicks: state.clicks - clicks,
                first: state.first.or(index),
                ..state
            };
            if next.first.is_none() {
                continue;
            }
            // Installing, playing, or expending a card removes it
            // before later steps can count it toward an HQ minimum.
            if matches!(step.category, ActionType::Install | ActionType::Operation)
                || matches!(step.movement, Move::Expend { .. })
            {
                let Some(remaining) = next.hq.checked_sub(1) else {
                    continue;
                };
                next.hq = remaining;
            }
            let add = match step.movement {
                Move::Advance(income) if state.installed => {
                    next.credits += schedule::advance_receipt(income, self.refund, state.counters);
                    1
                }
                Move::Install(gain) if !state.installed => {
                    next.installed = true;
                    next.credits += gain;
                    0
                }
                Move::Discount(n) if state.installed => {
                    next.need -= n;
                    0
                }
                Move::Boost(clicks) => {
                    next.clicks += clicks;
                    0
                }
                Move::Dividend(gain, rule) => {
                    let net = self.payout(rule, &next) + gain;
                    if net <= price {
                        continue;
                    }
                    next.credits += net;
                    0
                }
                m @ (Move::Collect | Move::Deposit(..) | Move::Withdraw(..)) => {
                    let Some(count) = self.donor_step(m, &mut next, state.first.is_none()) else {
                        continue;
                    };
                    count
                }
                Move::Cash(gain) => {
                    next.credits += gain;
                    0
                }
                Move::FundedPlacement(n, gain) if state.installed => {
                    // The alternative keeps a card that can earn this
                    // net income later. Debit that option in quality,
                    // but carry the full actual bank into the reply.
                    next.spent += (gain - price).max(0);
                    next.credits += gain;
                    n
                }
                Move::Place(n) if state.installed => n,
                Move::Expend { amount, shelter } if state.installed => {
                    if let Some(slots) = shelter {
                        next.sheltered += 1;
                        if next.sheltered > slots || next.recycle > 0 {
                            continue;
                        }
                    }
                    amount
                }
                Move::TrashHq { amount, minimum } if state.installed && next.hq >= minimum => {
                    next.spent += next.hq as i64;
                    next.hq = 0;
                    next.discarded_agenda = self
                        .seat
                        .hand
                        .iter()
                        .any(|c| agenda(c) && c.uid != self.target.uid);
                    amount
                }
                Move::Recycle(n) if state.installed && state.sheltered == 0 => {
                    next.recycle = n as u8;
                    n
                }
                Move::DoublePlacement { amount, .. } if state.installed => {
                    next.played_double = true;
                    amount
                }
                Move::Tag(n) => {
                    next.physical_tags += n;
                    let mut discount = 0;
                    if self.target.variable_requirement.is_some() {
                        let requirement = |physical| {
                            self.seat.projected_requirement(
                                self.target,
                                self.seat.stats_after_tags(physical),
                            )
                        };
                        let Some((before, after)) =
                            requirement(state.physical_tags).zip(requirement(next.physical_tags))
                        else {
                            continue;
                        };
                        discount = before - after;
                    }
                    if discount <= 0
                        && self
                            .seat
                            .view
                            .runner
                            .effective_tags_with(state.physical_tags)
                            >= state.need
                    {
                        continue;
                    }
                    next.need -= discount;
                    0
                }
                Move::Tags(rule) if state.installed => {
                    let budget = self.seat.tag_budget(next.credits, state.physical_tags);
                    let limit = i64::from((rule.limit)(budget));
                    if limit <= 0 {
                        continue;
                    }
                    let n = placement_size(state.need, state.counters, limit, self.batch);
                    let Some(quote) = i16::try_from(n)
                        .ok()
                        .and_then(|x| rule.quote_for(budget, x))
                    else {
                        continue;
                    };
                    let payment = quote.tag_payment();
                    next.credits -= i64::from(payment.credits);
                    next.physical_tags -= i64::from(payment.remove);
                    let Some(added) = placement_count(&quote.then, !self.installing) else {
                        continue;
                    };
                    added
                }
                _ => continue,
            };
            // A card from HQ costs one draw. Consuming a reusable source
            // of advancement or forfeiting a score is more expensive.
            next.spent += match step.category {
                ActionType::Operation | ActionType::Install => 1,
                ActionType::Ability
                    if matches!(
                        step.movement,
                        Move::Boost(_)
                            | Move::Place(_)
                            | Move::Expend { .. }
                            | Move::Recycle(_)
                            | Move::Withdraw(..)
                    ) =>
                {
                    4
                }
                _ => 0,
            };
            next.need -= add;
            next.counters += add;
            let Ok(gain) = next.record((step.clicks > 0).then_some(step.category)) else {
                continue;
            };
            #[cfg(test)]
            self.path.extend(index);
            self.steps[i].copies -= 1;
            self.visit(next, depth + 1);
            if let Some(gain) = gain {
                self.visit(gain, depth + 1)
            }
            self.steps[i].copies += 1;
            #[cfg(test)]
            if self.steps[i].index.is_some() {
                self.path.pop();
            }
        }
    }
}

/// One activation and, for a Corp forecast, any required rez.
#[derive(Clone, Copy)]
pub(crate) struct LocalPlacement {
    price: i64,
    clicks: i64,
    amount: i64,
}

impl LocalPlacement {
    fn quote(p: &Seen, installed_hq: bool) -> Option<Self> {
        if p.suppressed {
            return None;
        }
        let d = rules(p)?;
        let Rule::AdvanceLocal {
            cost,
            targets: LocalCards::IceAndRoot | LocalCards::AdvanceableRoot,
            counters,
            ..
        } = d.order_rule?
        else {
            return None;
        };
        let ability = d.abilities.first()?;
        let (clicks, amount) = match counters {
            LocalAdvancement::Place(count) => (
                i64::from(ability.cost.clicks()?),
                i64::from(count(installed_hq)),
            ),
            LocalAdvancement::Transfer(n)
                if matches!(ability.cost, Cost::Advancement(k) if k == *n)
                    && p.counters.advancement >= i64::from(*n) =>
            {
                (0, i64::from(*n))
            }
            _ => return None,
        };
        Some(Self {
            price: i64::from(*cost) + defense::fee(p),
            clicks,
            amount,
        })
    }

    /// Guard a tool for a future turn, when its usage limit resets.
    pub(super) fn accelerates_install(p: &Seen) -> bool {
        Self::quote(p, true).is_some_and(|q| q.amount > q.clicks)
    }

    /// An already installed target needs no fresh HQ install. On the
    /// next turn usage resets. Never guess at a hidden or unpaid layer.
    pub(crate) fn next_turn(p: &Seen) -> Option<Self> {
        if !p.rezzed {
            return None;
        }
        Self::quote(p, false)
    }

    pub(crate) fn finishes(self, need: i64, clicks: i64, cash: i64) -> bool {
        let advances = (need - self.amount).max(0);
        let spare = clicks - self.clicks - advances;
        spare >= 0 && cash + spare >= self.price + advances
    }
}

pub(super) fn local_placement(p: &Seen, installed_hq: bool) -> Option<LocalPlacement> {
    if p.used.first() == Some(&true) {
        return None;
    }
    LocalPlacement::quote(p, installed_hq)
}

impl Seat<'_> {
    /// First-install income belongs after the install fee. The Runner
    /// can price a fresh turn using only the public, active identity.
    pub(crate) fn first_install_income(&self) -> i64 {
        use trace7_rules::cards::{Event, effects};
        self.view
            .corp
            .active_identity
            .into_iter()
            .flat_map(|id| effects(id, Event::FirstCorpInstall))
            .filter_map(|e| e.credit_gain().map(i64::from))
            .sum()
    }

    fn install_refund(&self) -> i64 {
        if self.view.corp.installed_any {
            0
        } else {
            self.first_install_income()
        }
    }

    /// Gross actions granted by a click operation. Public counts use
    /// physical scored cards, including zero-point and modified agendas.
    pub(crate) fn operation_clicks(&self, d: &Definition) -> Option<i64> {
        use trace7_rules::cards::behavior::Count;
        if let [Effect::GainClicks(n)] = d.play {
            Some(i64::from(*n))
        } else {
            d.ai.iter().find_map(|h| match h {
                Hint::ClicksBy(Count::RunnerAgendas) => Some(self.view.runner.scored.len() as i64),
                _ => None,
            })
        }
    }

    /// A live, free recycler can retrieve expended agendas before
    /// Archives is breached. Reserve its slots for existing prizes
    /// first. Installing over the source would lose the protection.
    fn expend_shelter(&self, location: Location<'_>) -> usize {
        if !self.shared_hard_policy() || self.opponent.is_none() {
            return 0;
        }
        let c = &self.view.corp;
        let slots = self
            .view
            .servers
            .iter()
            .filter(|s| !location.fresh() || s.id != location.room().id)
            .flat_map(Server::root_contents)
            .filter(|p| !p.suppressed)
            .filter_map(|p| p.archive_recovery)
            .filter(|r| {
                r.rez == 0
                    && (r.draws == 0
                        || c.deck > r.draws as i64 + 2
                            && !self.spends_last_turns(r.draws as i64)
                            && !self.exposes_top(r.draws))
            })
            .map(|r| usize::from(r.slots))
            .max()
            .unwrap_or_default();
        slots.saturating_sub(c.discard.iter().filter(agenda).count())
    }

    /// At mulligan there are no action offers yet. Project the known
    /// opening hand only, without a lucky mandatory draw. Keep the
    /// same room, click and cost checks as a live completion.
    pub(crate) fn opening_score_bank(&self, target: &Seen) -> Option<i64> {
        let first = Seat {
            clicks: 3,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        first
            .scoring_rooms()
            .filter_map(|site| {
                first
                    .completion(
                        target,
                        Location::Hand(site, None),
                        None,
                        Some(0),
                        Preparation::default(),
                    )
                    .map(|line| line.remaining_bank)
            })
            .max()
    }

    /// Delaying an install makes sense only if we can finish from HQ.
    /// Ask the same search at the estimated opening bank. It must find
    /// a legal room, cover the installation and respect the scoring lock.
    pub(super) fn fast_from_hand(&self, target: &Seen, credits: i64) -> bool {
        let next = Seat {
            clicks: 3,
            credits,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        next.scoring_rooms()
            .any(|site| next.score_after(target, site, 0, true).is_some())
    }

    pub(super) fn offer(&self, kind: OfferKind, p: &Seen) -> Option<usize> {
        self.view
            .offers
            .iter()
            .position(|a| a.kind == kind && a.card.as_deref() == Some(&p.uid) && legal(a))
    }

    /// Forecast the post-payment installation using the same benefit as
    /// resolution. A spent final counter may leave the Runner tagged.
    fn recoverable(
        &self,
        target: &Seen,
        payment: TagPayment,
        install: &Install,
        clicks: i64,
    ) -> bool {
        let runner = &self.view.runner;
        let remaining = runner.tags - i64::from(payment.remove);
        let credits = self.credits - i64::from(payment.credits);
        if !agenda(target) || remaining < 0 || credits < 0 || self.blocks_same_turn_score(target) {
            return false;
        }
        let extra = match install.after.and_then(|after| {
            after(Installed {
                source_advancement: 0,
                removable_tags: card_tags(remaining),
                tagged: runner.tagged_with(remaining),
            })
        }) {
            Some(Benefit::Advance(n)) => i64::from(n),
            _ => 0,
        };
        let Some(required) = self.projected_requirement(target, self.stats_after_tags(remaining))
        else {
            return false;
        };
        let needed = (required - extra).max(0);
        needed <= clicks.min(credits)
    }

    /// Prefer a score, full recovery, or an executable tag finish.
    /// Otherwise remove exposed points before the Runner clears the tag.
    pub(super) fn return_stolen(&self) -> Option<plans::Award> {
        if self.level != ARCHITECT {
            return None;
        }
        self.view
            .runner
            .scored
            .iter()
            .filter_map(|p| {
                let (points, price) = crate::prizes::returnable(p)?;
                if matches!(price, Cost::ClickRemoveTag) && self.view.runner.tags == 0 {
                    return None;
                }
                let i = self.view.offers.iter().position(|a| {
                    legal(a)
                        && a.kind == OfferKind::Ability
                        && a.card.as_ref() == Some(&p.uid)
                        && a.direct_ability().is_some_and(|ab| {
                            matches!(ab.cost, Cost::ClickRemoveTag | Cost::Click(1))
                        })
                })?;
                Some((points, i))
            })
            .max()
            .map(|(points, i)| plans::Award::score(i, 0, false).deny(points as i64))
    }

    pub(super) fn recover_agenda(&self) -> Option<plans::Award> {
        if self.level != ARCHITECT
            || self.view.runner.scored.is_empty()
            || self
                .view
                .servers
                .iter()
                .any(|s| s.root_contents().any(agenda))
        {
            return None;
        }
        let budget = self.tag_budget(self.credits, self.view.runner.tags);
        self.view.offers.iter().enumerate().find_map(|(i, a)| {
            if !legal(a) || a.kind != OfferKind::Play {
                return None;
            }
            let (amount, install) = rules(a)?.agenda_recovery()?;
            self.view
                .runner
                .scored
                .iter()
                .filter_map(|p| {
                    let points = printed(p)?.points?;
                    let quote = amount.quote_for(budget, points)?;
                    if !self.recoverable(
                        p,
                        quote.tag_payment(),
                        install,
                        self.clicks - a.click_cost.max(1),
                    ) {
                        return None;
                    }
                    Some((
                        i64::from(points),
                        i64::from(p.score_points.unwrap_or(points)),
                    ))
                })
                .max()
                .map(|(points, denied)| {
                    plans::Award::score(i, points, near_win(&self.view.corp, points)).deny(denied)
                })
        })
    }

    pub(super) fn recovery_price(&self, a: &Offer) -> Option<i64> {
        let Some(trace7_rules::observation::Interaction::RecoverAgenda(payment)) = &a.interaction
        else {
            return None;
        };
        let (_, install) = rules(self.view.focus.as_ref()?)?.agenda_recovery()?;
        let price = a.amount?;
        let reachable = self.view.runner.scored.iter().any(|p| {
            printed(p).and_then(|c| c.points).map(i64::from) == Some(price)
                && (self.level != ARCHITECT || self.recoverable(p, *payment, install, self.clicks))
        });
        Some(if reachable { price + 3 } else { -1 })
    }

    fn recycling_step(&self, target: &Seen, installing: bool) -> Option<Step> {
        let installed = self
            .view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .filter(|p| !p.suppressed)
            .filter_map(|p| {
                let cap = recycle::capacity(rules(p)?)?;
                let action = if p.rezzed {
                    OfferKind::Ability
                } else {
                    OfferKind::Rez
                };
                let index = self.offer(action, p);
                if index.is_none() && !(installing && p.rezzed) {
                    return None;
                }
                let price = index.map_or(0, |i| cost(&self.view.offers[i]));
                Some((cap, index, price, false))
            });
        let held = self.view.offers.iter().enumerate().filter_map(|(i, a)| {
            if a.kind != OfferKind::Play || a.server.as_deref() != Some("new") || !legal(a) {
                return None;
            }
            let cap = recycle::capacity(rules(a)?)?;
            let price = cost(a) + i64::from(printed(a)?.cost?);
            Some((cap, Some(i), price, true))
        });
        installed
            .chain(held)
            .filter_map(|(cap, index, price, needs_install)| {
                let amount = self.recycling_plan(target, cap).total();
                if amount == 0 {
                    return None;
                }
                let step = Step {
                    index,
                    movement: Move::Recycle(amount),
                    category: if needs_install {
                        ActionType::Install
                    } else {
                        ActionType::Ability
                    },
                    price,
                    clicks: i64::from(needs_install),
                    copies: 1,
                };
                Some(((amount - step.clicks, -price, amount), step))
            })
            .max_by_key(|(quality, _)| *quality)
            .map(|(_, step)| step)
    }

    fn acceleration(
        &self,
        target: &Seen,
        location: Location<'_>,
        extra_protected: bool,
    ) -> Vec<Step> {
        let site = location.room();
        let installing = location.fresh();
        let mut steps = Vec::new();
        let older = !target.installed_this_turn && !installing;
        let acts = &self.view.offers;
        let advance = self.offer(OfferKind::Advance, target);
        // Restricted clicks temporarily filter out repeated actions. They
        // can be used again after the first live, different action.
        let restricted = self.view.corp.distinct_actions.filter(|a| a.restricted);
        let can_advance = !rules(target).is_some_and(|d| {
            d.modifiers.iter().any(
                |m| matches!(m,Modifier::AdvanceAtPoints(n) if self.view.corp.points<i64::from(*n)),
            )
        });
        if can_advance
            && (advance.is_some()
                || self.view.phase != "action"
                || installing
                || self.credits == 0
                || restricted.is_some_and(|h| h.advance))
        {
            let extra = rules(target).and_then(Definition::advancement_income);
            steps.push(Step {
                index: advance,
                movement: Move::Advance(extra),
                category: ActionType::Advance,
                price: advance.map_or(1, |i| cost(&acts[i])),
                clicks: 1,
                copies: left(target),
            })
        }
        for p in site
            .root_contents()
            .filter(|p| !p.rezzed && discount(p) > 0)
        {
            let index = self.offer(OfferKind::Rez, p);
            let price = index.map_or_else(|| defense::fee(p), |i| cost(&acts[i]));
            if index.is_some() || price > self.credits || installing && self.view.phase == "choice"
            {
                steps.push(Step {
                    index,
                    movement: Move::Discount(discount(p)),
                    category: ActionType::Ability,
                    price,
                    clicks: 0,
                    copies: 1,
                })
            }
        }
        // A recycling placement is paid for by distinct agendas. Several
        // installed or held tools must not each count the same fuel.
        if let Some(step) = self.recycling_step(target, installing) {
            steps.push(step);
        }
        // A click ability can buy additional actions without repeating
        // the operation basic action. Rezzing it does not use another click.
        for p in self
            .view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .filter(|p| !p.suppressed)
        {
            let Some(d) = rules(p) else { continue };
            if p.rezzed
                && p.counters.advancement > 0
                && target.print().is_some_and(assets::public_recipient)
                && let Some(amount) = assets::public_transfer(d)
                && let Some(price) = d.abilities.iter().find_map(|a| match a.cost {
                    Cost::Pay(n) => Some(i64::from(n)),
                    _ => None,
                })
            {
                let index = self.offer(OfferKind::Ability, p);
                if index.is_some() || installing {
                    steps.push(Step {
                        index,
                        movement: Move::Withdraw(
                            amount,
                            installed(self.view).position(|q| p.uid == q.uid),
                        ),
                        category: ActionType::Ability,
                        price,
                        clicks: 0,
                        copies: p.counters.advancement / amount,
                    });
                }
            }
            if let Some(net) = crate::income::stored_clicks(d) {
                let index = self.offer(
                    if p.rezzed {
                        OfferKind::Ability
                    } else {
                        OfferKind::Rez
                    },
                    p,
                );
                if index.is_some() {
                    steps.push(Step {
                        index,
                        movement: Move::Boost(net + 1),
                        category: ActionType::Ability,
                        price: if p.rezzed { 0 } else { defense::fee(p) },
                        clicks: 1,
                        copies: 1,
                    });
                }
            }
        }
        for p in site.root_contents() {
            if let Some(quote) =
                local_placement(p, location.from_hand() || self.view.corp.installed_hq)
            {
                let index = self.offer(
                    if p.rezzed {
                        OfferKind::Ability
                    } else {
                        OfferKind::Rez
                    },
                    p,
                );
                if index.is_some() || installing {
                    steps.push(Step {
                        index,
                        movement: if matches!(
                            rules(p).and_then(|d| d.order_rule),
                            Some(Rule::AdvanceLocal {
                                counters: LocalAdvancement::Transfer(_),
                                ..
                            })
                        ) {
                            Move::Withdraw(
                                quote.amount,
                                installed(self.view).position(|q| q.uid == p.uid),
                            )
                        } else {
                            Move::Place(quote.amount)
                        },
                        category: ActionType::Ability,
                        price: quote.price,
                        clicks: quote.clicks,
                        copies: 1,
                    });
                }
            }
        }
        // Generate changes and withdrawals independently. Search
        // enforces the required balances at each step.
        let needs_counters = self.hand.iter().filter_map(rules).any(|d| {
            transfer_all(d)
                || matches!(
                    d.order_rule,
                    Some(Rule::Transfer {
                        ice_only: false,
                        ..
                    })
                )
                || matches!(dividend(d), Some(Dividend::Ice(_) | Dividend::Advanced(_)))
        });
        if needs_counters {
            for (i, a) in acts.iter().enumerate().filter(|(_, a)| legal(a)) {
                if let Some(movement) = deposit_ability(a) {
                    steps.push(Step {
                        index: Some(i),
                        movement,
                        category: ActionType::Ability,
                        price: cost(a),
                        clicks: a.click_cost,
                        copies: 1,
                    });
                }
            }
        }
        let mut available = None;
        for p in self.hand {
            if p.uid != target.uid
                && let Some(d) = rules(p)
            {
                for ability in d.abilities {
                    let Cost::Expend { clicks, credits } = ability.cost else {
                        continue;
                    };
                    let Some(count) = placement_count(ability.effects(), older) else {
                        continue;
                    };
                    let shelter = if agenda(p)
                        && !printed(target)
                            .and_then(|f| f.points)
                            .is_some_and(|n| near_win(&self.view.corp, i64::from(n)))
                    {
                        let slots = *available.get_or_insert_with(|| self.expend_shelter(location));
                        if slots == 0 {
                            continue;
                        }
                        Some(slots)
                    } else {
                        None
                    };
                    let index = self.offer(OfferKind::Expend, p);
                    if index.is_some() || installing {
                        steps.push(Step {
                            index,
                            movement: Move::Expend {
                                amount: count,
                                shelter,
                            },
                            category: ActionType::Ability,
                            price: i64::from(credits),
                            clicks: i64::from(clicks),
                            copies: 1,
                        });
                    }
                }
            }
            let Some(face) = printed(p).filter(|f| f.kind == Kind::Operation) else {
                continue;
            };
            let Some(d) = rules(p) else { continue };
            let movement = if transfer_all(d) {
                Move::Collect
            } else if needs_counters && let Some(deposit) = deposit_op(d) {
                deposit
            } else if let Some(n) = self.convertible_layers(d) {
                if n == 0 {
                    continue;
                }
                Move::Place(n.min(left(target)))
            } else if let Some(n) = placement_count(d.play, older).or_else(|| free_placement(d)) {
                if d.play
                    .iter()
                    .chain(d.pay_extra)
                    .any(|e| matches!(e, Effect::TrashHand))
                {
                    use trace7_rules::cards::Condition::OtherCardsInHq;
                    let minimum = match d.first_unmet(false, |c| !matches!(c, OtherCardsInHq(..))) {
                        Some(OtherCardsInHq(n, _)) => usize::from(n),
                        _ => 0,
                    };
                    Move::TrashHq { amount: n, minimum }
                } else {
                    Move::Place(n)
                }
            } else if self.shared_hard_policy()
                && can_advance
                && let Some(mode) = placement_play(d)
            {
                Move::FundedPlacement(mode.amount, mode.income)
            } else if remotes::placement(d) {
                let occupied = self.protected_rooms() + usize::from(extra_protected);
                let fills = installing && !site.ice.is_empty() && site.root_slots().is_empty();
                let mut discount = self
                    .view
                    .servers
                    .iter()
                    .filter(|s| !(installing && s.id == site.id))
                    .flat_map(Server::root_contents)
                    .filter(|asset| remotes::first_double_discount(asset, false));
                let active = discount.clone().any(|p| p.rezzed);
                let setup = (!active)
                    .then(|| discount.find_map(|p| self.offer(OfferKind::Rez, p)))
                    .flatten();
                Move::DoublePlacement {
                    amount: occupied as i64 + i64::from(fills),
                    setup,
                    active,
                }
            } else if let Some(Rule::Transfer {
                amount_limit: Some((limit, _)),
                ice_only: false,
                ..
            }) = d.order_rule
            {
                Move::Withdraw(i64::from(*limit), None)
            } else if let Some(amount) = d.tag_placement() {
                Move::Tags(amount)
            } else if let Some(n) = self.operation_clicks(d).filter(|n| *n > 1) {
                Move::Boost(n)
            } else {
                continue;
            };
            let index = self.offer(OfferKind::Play, p);
            let price = index.map_or(i64::from(face.cost.unwrap_or_default()), |i| cost(&acts[i]));
            let clicks = index.map_or_else(
                || p.print().map_or(1, play_clicks),
                |i| acts[i].click_cost.max(1),
            );
            // The current menu can omit a double on the last click or
            // a tool that becomes affordable later in the forecast.
            // Check why it was absent using the observed budget.
            if index.is_none()
                && (d.has_play_restrictions()
                    || self.view.phase == "action"
                        && self.view.hand.iter().any(|h| h.uid == p.uid)
                        && price <= self.view.corp.credits
                        && clicks <= self.view.corp.clicks
                        && !matches!(movement, Move::Tags(_) | Move::Withdraw(..) | Move::Collect)
                        && !restricted.is_some_and(|h| h.operation))
            {
                continue;
            }
            steps.push(Step {
                index,
                movement,
                category: ActionType::Operation,
                price,
                clicks,
                copies: 1,
            })
        }
        for p in self
            .view
            .corp
            .scored
            .iter()
            .filter(|p| !p.suppressed && p.counters.agenda > 0)
        {
            let Some(d) = rules(p) else { continue };
            for ability in d.abilities {
                let Cost::Agenda(n) = ability.cost else {
                    continue;
                };
                let Some(count) = placement_count(ability.effects(), older) else {
                    continue;
                };
                let index = self.offer(OfferKind::Ability, p);
                if index.is_none() && !installing {
                    continue;
                }
                let available = p.counters.agenda / i64::from(n.max(1));
                steps.push(Step {
                    index,
                    movement: Move::Place(count),
                    category: ActionType::Ability,
                    price: 0,
                    clicks: 0,
                    copies: available.min(if ability.once { 1 } else { 3 }),
                });
            }
        }
        let tagged_placement = steps.iter().any(|s| matches!(s.movement, Move::Tags(_)));
        if tagged_placement || target.variable_requirement.is_some() {
            for (index, copies, n) in self.stored_tags() {
                if !tagged_placement
                    && !self
                        .projected_requirement(
                            target,
                            self.stats_after_tags(self.view.runner.tags + n),
                        )
                        .zip(target.advancement)
                        .is_some_and(|(after, before)| after < before)
                {
                    continue;
                }
                steps.push(Step {
                    index: Some(index),
                    movement: Move::Tag(n),
                    category: ActionType::Ability,
                    price: 0,
                    clicks: 0,
                    copies,
                })
            }
        }
        // Prefer an existing scoring window over spending the first click
        // on a basic advance. A placement must target an older install.
        if steps
            .first()
            .is_some_and(|s| matches!(s.movement, Move::Advance(_)))
        {
            steps.rotate_left(1);
        }
        steps
    }

    pub(super) fn finish<'a>(
        &self,
        p: &'a Seen,
        source: Option<&Server>,
        draw: Option<(usize, PrintId)>,
    ) -> Option<Line<'a>> {
        self.finish_into(p, source, draw, None)
    }

    fn finish_into<'a>(
        &self,
        p: &'a Seen,
        source: Option<&Server>,
        draw: Option<(usize, PrintId)>,
        mut frontier: Option<&mut Frontier<'a>>,
    ) -> Option<Line<'a>> {
        if let Some(site) = source {
            return self.completion_into(
                p,
                Location::Board(site),
                draw,
                None,
                Preparation::default(),
                frontier,
            );
        }
        // Compare executable lines. Two upgrades can differ in price,
        // clicks, usage limits or counters. Keep the first equal offer.
        let mut best: Option<Line> = None;
        let mut empty = [None; 2];
        for (index, offer) in self.view.offers.iter().enumerate() {
            if offer.kind != OfferKind::Play
                || offer.card.as_deref() != Some(&p.uid)
                || !legal(offer)
            {
                continue;
            }
            let Some(name) = offer.server.as_deref() else {
                continue;
            };
            let site = self.server(name);
            if site.root_slots().is_empty() {
                // Some payouts depend on filling a protected remote.
                // All other empty rooms with the same fee are equivalent.
                let quoted = &mut empty[usize::from(!site.ice.is_empty())];
                if *quoted == Some(cost(offer)) {
                    continue;
                }
                *quoted = Some(cost(offer));
            } else if !install::vacant(site)
                && (site.root_slots().iter().any(agenda)
                    || !site
                        .root_slots()
                        .iter()
                        .any(|p| local_placement(p, true).is_some()))
            {
                continue;
            }
            let Some(line) = self.completion_into(
                p,
                Location::Hand(site, Some(index)),
                draw,
                None,
                Preparation::default(),
                frontier.as_deref_mut(),
            ) else {
                continue;
            };
            if best
                .as_ref()
                .is_none_or(|old| (line.wins, line.quality) > (old.wins, old.quality))
            {
                best = Some(line);
            }
        }
        best
    }

    /// The originating action is the real first offer. The caller has
    /// already removed its costs, clicks and spent cards. An agenda
    /// fetched into HQ still needs an installation. A granted install
    /// is fresh but paid. No hypothetical index can leave this quote.
    pub(super) fn score_after(
        &self,
        p: &Seen,
        site: &Server,
        origin: usize,
        install: bool,
    ) -> Option<bool> {
        let location = if install {
            Location::Hand(site, None)
        } else if site.root_contents().any(|card| card.uid == p.uid) {
            Location::Board(site)
        } else {
            Location::Granted(site)
        };
        self.completion(p, location, None, Some(origin), Preparation::default())
            .map(|l| l.wins)
    }

    /// A private look authorizes just the exposed prints. Charge the
    /// activation and any quoted install fee before this query. The fresh
    /// install avoids HQ and may award counters or credits of its own.
    pub(super) fn top_score(
        &self,
        id: PrintId,
        site: &Server,
        clicks: i64,
        credits: i64,
    ) -> Option<(bool, Quality)> {
        if !self.view.active.is_corp()
            || clicks < 0
            || credits < 0
            || id.card().kind != Kind::Agenda
            || !remote(site)
            || !install::vacant(site)
        {
            return None;
        }
        let (counters, income) = definition(id)?.outside_hq_reward().unwrap_or_default();
        let mut p = Seen {
            id: Some(id),
            advancement: Some(self.estimated_requirement(id, 0)),
            ..Default::default()
        };
        p.counters.advancement = counters;
        let ready = Seat {
            credits: credits + income,
            clicks,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let line = ready.completion(
            &p,
            Location::Granted(site),
            None,
            Some(0),
            Preparation::default(),
        )?;
        // Removing this card also spends a card of R&D.
        (line.wins || self.view.corp.deck > schedule::mandatory_draw(&p))
            .then_some((line.wins, line.quality))
    }

    fn completion<'a>(
        &self,
        p: &'a Seen,
        location: Location<'_>,
        draw: Option<(usize, PrintId)>,
        origin: Option<usize>,
        prep: Preparation,
    ) -> Option<Line<'a>> {
        self.completion_into(p, location, draw, origin, prep, None)
    }

    fn completion_into<'a>(
        &self,
        p: &'a Seen,
        location: Location<'_>,
        draw: Option<(usize, PrintId)>,
        origin: Option<usize>,
        prep: Preparation,
        frontier: Option<&mut Frontier<'a>>,
    ) -> Option<Line<'a>> {
        let face = printed(p)?;
        let d = rules(p)?;
        let points = i64::from(face.points?);
        let me = &self.view.corp;
        let fresh = location.fresh() || p.installed_this_turn;
        if p.cannot_score
            || fresh && self.blocks_same_turn_score(p)
            || !near_win(me, points) && schedule::mandatory_draw(p) > me.deck
        {
            return None;
        }
        let held_award = if self.shared_hard_policy() && !near_win(me, points) {
            self.held_score_award(p)
        } else {
            None
        };
        let lethal = self.lethal_score(p);
        let setup = p.id.map_or(0, |id| self.score_setup(id));
        if origin.is_none()
            && !location.fresh()
            && let Some(mut action) = self.offer(OfferKind::Score, p)
        {
            let points = points + held_award.map_or(0, |(_, n)| n);
            // An asset included in our score forecast must actually be
            // rezzed before the score. Pay for one, then price the rest
            // again on the next seat observation.
            if lethal
                && !near_win(me, points)
                && !self.lethal_score_after(p, 0)
                && let Some(rez) = self
                    .view
                    .servers
                    .iter()
                    .flat_map(Server::root_contents)
                    .filter(|p| !p.rezzed && Self::first_agenda_hit(p).is_some())
                    .find_map(|p| self.offer(OfferKind::Rez, p))
            {
                action = rez;
            }
            let mut bank = self.bank();
            if !lethal
                && !near_win(me, points)
                && self.level == ARCHITECT
                && let Some(before) = self.improve_score(p, d)
            {
                (action, bank) = before;
            }
            let ready = Line {
                // An optional operation can draw, move, or discard
                // other cards. Never reuse those uncertain follow-ups.
                hq: (held_award.is_none() && self.view.offers[action].kind != OfferKind::Play)
                    .then_some(self.hand.len()),
                donor_target: None,
                action,
                target: &p.uid,
                installing: false,
                wins: near_win(me, points) || lethal,
                recycle: 0,
                remaining_bank: bank.credits,
                #[cfg(test)]
                sequence: vec![action],
                #[cfg(test)]
                reward: None,
                quality: (
                    points,
                    bank.credits + 2 * bank.clicks + setup,
                    0,
                    bank.clicks,
                    0,
                ),
            };
            if let Some(frontier) = frontier {
                frontier.offer(&ready);
            }
            return Some(ready);
        }
        if !location.fresh() && left(p) == 0 {
            return None;
        }
        let site = location.room();
        let discount = if location.fresh() {
            site.root_contents()
                .filter(|p| p.rezzed)
                .map(discount)
                .sum()
        } else {
            0
        };
        let installing = location.from_hand();
        let mut steps = self.acceleration(p, location, prep.extra_protected);
        if let Location::Hand(_, install) = location {
            // Retain enough legal clicks for the chosen tools. Installing
            // first also avoids paying for an action we cannot yet target.
            steps.insert(
                0,
                Step {
                    index: install,
                    movement: Move::Install(self.install_refund()),
                    category: ActionType::Install,
                    price: install.map_or(0, |i| cost(&self.view.offers[i])),
                    clicks: 1,
                    copies: 1,
                },
            )
        }
        if let Some((_, print)) = draw {
            let d = definition(print)?;
            let count = self.operation_clicks(d)?;
            steps.push(Step {
                index: None,
                category: ActionType::Operation,
                movement: Move::Boost(count),
                price: i64::from(print.card().cost?),
                clicks: 1,
                copies: 1,
            });
        }
        let need = left(p) - discount;
        let extra = steps
            .iter()
            .map(|s| match s.movement {
                Move::Collect => need,
                Move::Withdraw(n, _) => s.copies * n,
                Move::Tags(_) => self.credits,
                Move::Tag(n) => s.copies * n,
                Move::Recycle(n)
                | Move::Place(n)
                | Move::FundedPlacement(n, _)
                | Move::Expend { amount: n, .. }
                | Move::TrashHq { amount: n, .. }
                | Move::DoublePlacement { amount: n, .. }
                | Move::Boost(n)
                | Move::Discount(n) => s.copies * n,
                _ => 0,
            })
            .sum::<i64>();
        let pattern = self.distinct_pattern();
        if need + i64::from(installing) > self.clicks + extra + i64::from(pattern.is_some()) {
            return None;
        }
        // The basic line requires no financing if all of its advances
        // can be made now. Do not convert spare clicks into hypothetical
        // income before scoring, even if a mine pays more than a click.
        let mut delivered = self.bank();
        let funded = !installing
            && need <= self.clicks
            && steps.iter().any(|s| {
                let Move::Advance(income) = s.movement else {
                    return false;
                };
                let mut bank = self.credits;
                let funded = s.index.is_some()
                    && (0..need).all(|step| {
                        if bank < s.price {
                            return false;
                        }
                        bank -= s.price;
                        let counters = p.counters.advancement + step;
                        if counters == 0 {
                            bank += delivered.refund;
                        }
                        if let Some(amount) = income {
                            bank += i64::from(amount((counters + 1) as usize));
                        }
                        true
                    });
                if funded {
                    delivered.credits = bank;
                }
                funded
            });
        // Paying for the final advance can close a profitable offer.
        // A plain transaction fits before the score only with a spare
        // click. Price the same operation and liabilities as the live
        // funding choice, and count what scoring itself will pay.
        if funded
            && self.shared_hard_policy()
            && self.clicks > need
            && !lethal
            && !near_win(me, points)
            && pattern.is_none()
            && let Some(index) = self.closing_transaction(delivered.scored(p.id?, 0).credits)
        {
            let a = &self.view.offers[index];
            let price = cost(a);
            steps.push(Step {
                index: Some(index),
                category: ActionType::Operation,
                movement: Move::Cash(self.cash_gain(a) + price),
                price,
                clicks: 1,
                copies: 1,
            });
        }
        if !funded {
            for (i, a) in self.view.offers.iter().enumerate() {
                if !legal(a)
                    || a.kind == OfferKind::Play
                        && origin.is_some()
                        && !self.hand.iter().any(|p| Some(&p.uid) == a.card.as_ref())
                {
                    continue;
                }
                let price = cost(a);
                let movement = if a.kind == OfferKind::Play
                    && a.click_cost <= 1
                    && let Some(d) = rules(a)
                    && let Some(rule) = dividend(d)
                {
                    Move::Dividend(self.quote_income(d.play_economy(), price).credits, rule)
                } else {
                    let gain = self.cash_gain(a);
                    if gain <= 0 || a.kind == OfferKind::Ability && a.click_cost != 1 {
                        continue;
                    }
                    Move::Cash(gain + price)
                };
                steps.push(Step {
                    index: Some(i),
                    movement,
                    category: {
                        if a.kind == OfferKind::Credit {
                            ActionType::Credit
                        } else if a.kind == OfferKind::Play {
                            ActionType::Operation
                        } else {
                            ActionType::Ability
                        }
                    },
                    price,
                    clicks: 1,
                    copies: if a.kind == OfferKind::Credit {
                        self.clicks
                    } else {
                        1
                    },
                })
            }
            // A cash operation can appear only after an earlier payout.
            // A projected step cannot be the first real choice. Never
            // treat an unexplained absence or a restricted play as legal.
            for p in self.hand {
                let (Some(face), Some(d)) = (printed(p), rules(p)) else {
                    continue;
                };
                let price = i64::from(face.cost.unwrap_or_default());
                if face.kind != Kind::Operation
                    || face.has_subtype("terminal")
                    || d.has_play_restrictions()
                    || price <= self.view.corp.credits
                        && self.view.phase == "action"
                        && self.view.hand.iter().any(|h| h.uid == p.uid)
                    || self.offer(OfferKind::Play, p).is_some()
                {
                    continue;
                }
                let terms = d.play_economy();
                if terms.draw > 0 || terms.lose_click || terms.variable.is_some() {
                    continue;
                }
                let movement = if let Some(rule) = dividend(d) {
                    Move::Dividend(terms.credits, rule)
                } else if terms.credits > price && d.target().is_none() {
                    Move::Cash(terms.credits)
                } else {
                    continue;
                };
                steps.push(Step {
                    index: None,
                    category: ActionType::Operation,
                    movement,
                    price,
                    clicks: p.print().map_or(1, play_clicks),
                    copies: 1,
                });
            }
        }
        let mut search = Search {
            frontier,
            fills_room: location.fresh() && site.root_slots().is_empty(),
            seat: self,
            target: p,
            installing,
            points,
            goal: me.goal - me.points,
            held_award,
            refund: delivered.refund,
            lethal,
            setup,
            batch: BonusPoints::new(self.view, p),
            steps,
            best: None,
            budget: 384,
            #[cfg(test)]
            path: Vec::new(),
        };
        let mut start = Progress {
            balances: prep.balances,
            donor_target: None,
            hq: self.hand.len() + usize::from(draw.is_some()),
            discarded_agenda: false,
            sheltered: 0,
            recycle: 0,
            played_double: false,
            installed: !installing,
            need,
            credits: self.credits
                + if matches!(location, Location::Granted(_)) {
                    self.install_refund()
                } else {
                    0
                },
            clicks: self.clicks,
            physical_tags: self.view.runner.tags,
            counters: p.counters.advancement,
            spent: 0,
            first: origin,
            pattern,
            reward: None,
        };
        if let Some((index, _)) = draw {
            start.first = Some(index);
            start.clicks -= 1;
            if let Some(gain) = start.record(Some(ActionType::Draw)).ok()? {
                search.visit(gain, 0);
            }
        }
        search.visit(start, 0);
        search.best
    }

    pub(super) fn fast_score(&self) -> Option<Line<'_>> {
        self.score_into(None)
    }

    fn score_into<'a>(&'a self, mut frontier: Option<&mut Frontier<'a>>) -> Option<Line<'a>> {
        self.view
            .servers
            .iter()
            .flat_map(|s| s.root_contents().filter(agenda).map(move |p| (p, Some(s))))
            .chain(self.hand.iter().filter(agenda).map(|p| (p, None)))
            .filter_map(|(p, s)| self.finish_into(p, s, None, frontier.as_deref_mut()))
            .fold(None, |best, line| {
                let key = |candidate: &Line| {
                    let remove_winner = self.opponent.is_some()
                        && candidate.installing
                        && self
                            .hand
                            .iter()
                            .find(|p| p.uid == candidate.target)
                            .and_then(|p| prizes::prize(p.id?, false))
                            .is_some_and(|value| near_win(&self.view.runner, value as i64));
                    let (threat, reward) = self
                        .hand
                        .iter()
                        .chain(self.view.servers.iter().flat_map(Server::root_contents))
                        .find(|p| p.uid == candidate.target)
                        .map_or((false, 0), |p| {
                            (
                                self.threatens_limit(p),
                                self.score_opportunity(p) + self.remote_refund(p),
                            )
                        });
                    (
                        candidate.wins,
                        threat,
                        candidate.quality,
                        reward,
                        remove_winner,
                    )
                };
                match best {
                    Some(prior)
                        if key(&prior)
                            .cmp(&key(&line))
                            .then_with(|| {
                                if self.compare_corp_plans() {
                                    line.intent().cmp(&prior.intent())
                                } else {
                                    std::cmp::Ordering::Equal
                                }
                            })
                            .is_ge() =>
                    {
                        Some(prior)
                    }
                    _ => Some(line),
                }
            })
    }

    /// Count only printed, unconditional click operations in the registered
    /// remainder. Do not inspect R&D order or assume any specific top card.
    pub(super) fn draw_for_score(&self) -> Option<(usize, f64)> {
        if self.level < ARCHITECT || self.clicks < 2 || self.view.corp.deck < 2 {
            return None;
        }
        let targets = || {
            self.hand.iter().filter(agenda).filter(|p| {
                printed(*p).is_some_and(|f| {
                    near_win(&self.view.corp, i64::from(f.points.unwrap_or_default()))
                })
            })
        };
        targets().next()?;
        let index = self
            .view
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Draw && legal(a))?;
        let mut hits = 0u16;
        for (print, copies) in self.remaining_corp_deck()? {
            let Some(d) = definition(print) else { continue };
            if print.card().kind != Kind::Operation
                || play_clicks(print) > 1
                || d.has_play_restrictions()
                || self.operation_clicks(d).is_none_or(|n| n <= 1)
            {
                continue;
            }
            if targets().any(|p| {
                self.finish(p, None, Some((index, print)))
                    .is_some_and(|l| l.wins)
            }) {
                hits += copies
            }
        }
        (hits > 0).then_some((index, f64::from(hits) / self.view.corp.deck as f64))
    }

    /// An installed reduction can support consecutive three-click
    /// scores. Save the missing credit now when the first agenda pays
    /// for one placement on the second instead of consuming another click.
    pub(super) fn bank_for_successive_scores(&self) -> Option<usize> {
        if self.level != ARCHITECT || self.clicks != 1 {
            return None;
        }
        for site in self
            .view
            .servers
            .iter()
            .filter(|s| remote(s) && !s.root_contents().any(agenda))
        {
            for grid in site.root_contents().filter(|p| !p.rezzed) {
                let reduction = discount(grid);
                if reduction <= 0 {
                    continue;
                }
                let Some(price) = grid.rez_cost.or_else(|| printed(grid)?.cost.map(i64::from))
                else {
                    continue;
                };
                for first in self
                    .hand
                    .iter()
                    .filter(|p| agenda(*p) && !self.blocks_same_turn_score(p))
                {
                    let start = (left(first) - reduction).max(0);
                    if start > 2 {
                        continue;
                    }
                    let placement = rules(first)
                        .into_iter()
                        .flat_map(|d| d.abilities)
                        .filter(|a| matches!(a.cost, Cost::Agenda(1)))
                        .filter_map(|a| placement_count(a.effects(), false))
                        .max()
                        .unwrap_or_default();
                    if placement <= 0 {
                        continue;
                    }
                    if self.hand.iter().any(|p| {
                        let second = (left(p) - reduction - placement).max(0);
                        p.uid != first.uid
                            && agenda(p)
                            && !self.blocks_same_turn_score(p)
                            && second <= 2
                            && price + start + second == self.credits + 1
                    }) {
                        return self
                            .view
                            .offers
                            .iter()
                            .position(|a| a.kind == OfferKind::Credit && legal(a));
                    }
                }
            }
        }
        None
    }

    /// Stage a local upgrade so the agenda need not spend a turn in
    /// the remote. Include the upgrade's rez, any counters to be
    /// transferred, the room's ice and next turn's install from HQ.
    fn prepare_local_score(&self) -> Option<usize> {
        if self.level != ARCHITECT
            || self.view.corp.deck == 0
            || self
                .view
                .servers
                .iter()
                .any(|s| s.root_contents().any(agenda))
        {
            return None;
        }
        self.view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(index, a)| {
                if !matches!(a.kind, OfferKind::Play | OfferKind::Advance) || !legal(a) {
                    return None;
                }
                let Rule::AdvanceLocal { counters, .. } = rules(a)?.order_rule? else {
                    return None;
                };
                let held = a.kind == OfferKind::Play;
                let uid = a.card.as_ref()?;
                let (room, source) = if held {
                    (
                        self.server(a.server.as_deref()?),
                        self.hand.iter().find(|p| &p.uid == uid)?,
                    )
                } else {
                    self.view
                        .servers
                        .iter()
                        .find_map(|s| Some((s, s.root_contents().find(|p| &p.uid == uid)?)))?
                };
                if !remote(room)
                    || !install::vacant(room)
                    || printed(source)?.kind != Kind::Upgrade
                    || held && room.root_contents().any(|p| p.id == source.id)
                {
                    return None;
                }
                let advances = match counters {
                    LocalAdvancement::Transfer(n) => i64::from(*n) - source.counters.advancement,
                    LocalAdvancement::Place(_)
                        if held
                            && !self
                                .view
                                .servers
                                .iter()
                                .flat_map(Server::root_contents)
                                .any(|p| p.id == source.id) =>
                    {
                        0
                    }
                    _ => return None,
                };
                let spare = self.clicks - i64::from(held) - advances;
                if advances < 0 || !held && advances == 0 || spare < 0 {
                    return None;
                }
                let funds = self.credits + spare - cost(a) - advances + i64::from(!held);
                if funds < 0 {
                    return None;
                }
                let mut charged = source.clone();
                charged.counters.advancement += advances;
                let future = LocalPlacement::quote(&charged, true)?;
                let wall = self.guard(room, funds);
                let cash = funds + self.start_income() - wall.paid;
                let target = self.hand.iter().filter(agenda).any(|p| {
                    !self.blocks_same_turn_score(p)
                        && left(p) > 2
                        && future.finishes(left(p), 2, cash)
                });
                // Use the last click to stage the upgrade instead of
                // burning a live top-install grant too late to score.
                // This is an opportunity, not a known draw.
                let via_deck = || {
                    let grant = self.view.offers.iter().find(|a| {
                        a.kind == OfferKind::Ability
                            && legal(a)
                            && self.top_install_priority(a).is_some()
                    })?;
                    let q = LocalPlacement::quote(&charged, false)?;
                    let choices = self.remaining_corp_deck()?;
                    Some(choices.keys().any(|&id| {
                        id.card().kind == Kind::Agenda
                            && !self.blocks_same_turn_score(&id)
                            && self.estimated_requirement(id, 0) > 2
                            && q.finishes(
                                self.estimated_requirement(id, 0),
                                3 - grant.click_cost.max(1),
                                cash - cost(grant),
                            )
                    }))
                };
                (target
                    || held
                        && self.clicks == 1
                        && self.view.corp.deck > 1
                        && via_deck() == Some(true))
                .then_some((wall.stop, wall.toll, index))
            })
            .max()
            .map(|(_, _, i)| i)
    }

    pub(super) fn stage_grid(&self) -> Option<usize> {
        if let Some(index) = self.prepare_local_score() {
            return Some(index);
        }
        if !self.hand.iter().any(|p| discount(p) > 0)
            || self
                .view
                .servers
                .iter()
                .filter(|s| remote(s) && install::vacant(s))
                .any(|s| s.root_contents().any(|p| discount(p) > 0))
        {
            return None;
        }
        // Buy a local reduction only if it unlocks a funded score next
        // turn. A saved placement can turn a four-counter agenda into a
        // candidate too. Prefer a room that protects the investment.
        let mut best = None;
        for (i, a) in self
            .view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| legal(a) && a.kind == OfferKind::Play)
        {
            let Some(grid) = self
                .hand
                .iter()
                .find(|p| Some(&p.uid) == a.card.as_ref() && discount(p) > 0)
            else {
                continue;
            };
            let Some(name) = a.server.as_deref() else {
                continue;
            };
            let site = self.server(name);
            if !remote(site) || !install::vacant(site) {
                continue;
            }
            let mut room = Server {
                id: site.id.clone(),
                root: site.root.clone(),
                ..Default::default()
            };
            let mut paid = grid.clone();
            paid.rezzed = true;
            room.root.push(paid);
            let bank = self.credits - cost(a) - defense::fee(grid) + self.start_income();
            let bonus = if self.clicks > 1 {
                self.view
                    .offers
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| legal(o) && o.click_cost == 1)
                    .map(|(j, o)| (self.cash_gain(o), j))
                    .filter(|(gain, _)| *gain > 1)
                    .max()
            } else {
                None
            };
            for (extra, first) in [(0, i)].into_iter().chain(bonus) {
                let cash = bank + extra + self.clicks - 1 - i64::from(extra > 0);
                if cash < 0 {
                    continue;
                }
                let held: Vec<_> = self
                    .hand
                    .iter()
                    .filter(|p| {
                        p.uid != grid.uid
                            && (extra == 0 || self.view.offers[first].card.as_ref() != Some(&p.uid))
                    })
                    .cloned()
                    .collect();
                for prize in held.iter().filter(agenda) {
                    let future = Seat {
                        credits: cash,
                        clicks: 3,
                        hand: &held,
                        estimates: Default::default(),
                        new_server: Server::default(),
                        ..*self
                    };
                    let Some(wins) = future.score_after(prize, &room, i, true) else {
                        continue;
                    };
                    if future.score_after(prize, site, i, true).is_some() {
                        continue;
                    }
                    let guard =
                        self.guard(site, (cash - (left(prize) - discount(grid)).max(0)).max(0));
                    let priority = (wins, guard.stop, guard.toll, extra == 0, -cost(a));
                    if best.is_none_or(|(prev, _)| priority > prev) {
                        best = Some((priority, first));
                    }
                }
            }
        }
        best.map(|(_, action)| action)
    }
}
