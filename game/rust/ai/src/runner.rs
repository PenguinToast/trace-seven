//! Plan from the Runner's visible board and remembered reveals. Every
//! encounter and follow-up run is repriced from current legal offers.
mod access;
pub(crate) use access::TrashQuote;
pub(crate) mod access_trace;
mod allocation;
mod strength;
pub(crate) use strength::Increases;
mod alternatives;
mod retention;
mod selection;
pub(crate) use allocation::{Bank, RouteFunds, grant_fee, manual_answer, reduction};
pub(crate) use selection::RunnerChoice;
mod bankhar;
mod benefits;
mod boundary;
mod central;
mod closing;
mod selective;
pub(crate) use selective::BreakWallet;
mod directives;
pub(crate) use central::{access_limit, bypass_blocked, grows_access, rd_charge};
pub(crate) use directives::ready_click_break;
pub(crate) use hosting::{accepts_program, altered_host, alters_host, hosted_bypass, paid_bypass};
mod contest;
mod cross_access;
pub(crate) mod danger;
mod denial;
mod deployment;
mod development;
mod disrupt;
pub(crate) use disrupt::removal;
mod drain;
mod draw_priority;
mod economy;
mod exchange;
mod exhaustion;
pub(crate) use exchange::repeatable_swap;
mod faceup;
#[cfg(test)]
mod fixtures;
mod funding;
mod heist;
mod horizon;

/// Reuse the same scoring and theft estimates across different attacks.
/// A modified or synthetic server must receive a fresh quote.
#[derive(Default)]
pub(crate) struct Prices {
    remote: crate::corp::Quotes<(usize, i64, i64), Option<std::rc::Rc<contest::Forecast>>>,
    prizes: crate::corp::Quotes<(usize, Option<(i64, i64, i64)>), Option<closing::Pool>>,
}

/// A reduction caps the completed breach, after all installed and
/// conditional bonuses. Keep the source for bottom and virus accesses.
#[derive(Clone, Copy)]
pub(crate) struct ProjectedAccess {
    source: Access,
    limit: i64,
}

impl From<Access> for ProjectedAccess {
    fn from(source: Access) -> Self {
        Self {
            source,
            limit: i64::MAX,
        }
    }
}

/// Estimates depend on the whole approach, including any paid accesses.
/// Only a payable removal contributes the installation's denial reward.
#[derive(Default, Clone, Copy)]
struct BreachEstimate<'a> {
    agenda: Option<f64>,
    grip: i64,
    timely: bool,
    rd_unpayable: bool,
    sample: Option<closing::Sample>,
    hq_denial: i64,
    arrival: Option<access::Funding>,
    operation: i64,
    install: Option<&'a Seen>,
    drawn: i64,
    clicks: i64,
}

/// Quote one legal activation. A charged source can enter this turn's
/// funding plan only while the action is on the menu. Its printed
/// payout alone does not establish that it has the counters.
fn offered_click_gain(a: &Offer) -> Option<i64> {
    if a.kind != OfferKind::Ability || a.early_answer || a.secondary || a.play_warning {
        return None;
    }
    let ability = a.direct_ability()?;
    match (ability.cost, ability.effects()) {
        (Cost::ClickAndTrash(_) | Cost::ClickPower(1..), [Effect::GainClicks(n)])
            if i64::from(*n) > a.click_cost.max(1) =>
        {
            Some(i64::from(*n))
        }
        _ => None,
    }
}

fn infection(d: &Definition, ice: &Seen) -> Option<i64> {
    if ice.counters.virus > 0 {
        return None;
    }
    d.abilities
        .iter()
        .find_map(|a| match (a.cost, a.encounter()) {
            (Cost::Pay(price), Some(trace7_rules::cards::ability::Encounter::Infect(class)))
                if matches_class(ice, class) =>
            {
                Some(i64::from(price))
            }
            _ => None,
        })
}

/// Forecast only the public face change caused by a run event.
pub(crate) fn event_face(ice: &Seen, via: Option<PrintId>) -> Option<PrintId> {
    if !ice.rezzed || ice.suppressed {
        return None;
    }
    let facts = trace7_rules::cards::reactions::RunFacts {
        via,
        successful: false,
    };
    let steps = rules(ice)?.run_effects(
        trace7_rules::cards::Event::RunStarted,
        facts,
        ice.counters.credit.try_into().ok()?,
    );
    steps.into_iter().find_map(|step| match step {
        Effect::TurnOver { reverse, .. } => Some(reverse),
        _ => None,
    })
}
mod hosting;
mod mission;
mod objectives;
mod ordered;
mod passage;
pub(crate) use passage::encounters::payment_lock;
mod planning;
pub(crate) mod position;
pub(crate) use planning::InstallMove;
pub(crate) use planning::heap::HeapInstall;
mod preparation;
mod pressure;
mod prize;
mod raid_choices;
mod receipts;
mod rig;
mod routes;
pub(crate) use routes::printed_break;
mod investment;
pub(crate) use investment::dedicated_power;
pub(crate) mod race;
mod setup;
mod sweep;
mod tags;
mod trace_passage;
pub(crate) mod tradeoffs;
use super::*;
use crate::accounts::AbilityFunds;
use crate::encounter::{BreakGoal, LayerCost};
use std::cell::OnceCell;
use std::num::NonZeroUsize;
use trace7_rules::cards::combat::AccessSite;
use trace7_rules::cards::{
    Access, Pump, RunnerEffect,
    ability::Cost,
    ice::{BreakLimit, BreakPayment},
};

/// These two scales differ for runs. A single immutable decision can ask
/// for either one first. Hypothetical positions must score their own offers.
#[derive(Default)]
pub(super) struct Scores {
    precise: OnceCell<Precise>,
    ranks: OnceCell<Vec<i64>>,
}

struct Precise {
    cents: Vec<i64>,
    /// Offers valued as routes rather than by their ordinary action rank.
    routes: Vec<usize>,
    // A bid can be negative even though the run is executable. Keep the
    // wallet for each actual destination until the turn comparison.
    visits: Vec<RunBid>,
}

struct RunBid {
    action: usize,
    destination: usize,
    cents: i64,
    arrival: alternatives::Arrival,
}

fn route_rank(cents: i64) -> i64 {
    (cents + 5).div_euclid(10)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct BreakCost {
    pub(crate) credits: i64,
    /// Strength actually purchased, including overage from the final pump.
    pub(crate) increase: i64,
    pub(crate) ordinary: i64,
    pub(crate) stealth: i64,
    power: i64,
    pub(crate) virus: i64,
    pub(crate) retire: bool,
    pub(crate) grip: i64,
    /// Consumes this copy’s once-per-turn subtype change.
    subtype: bool,
    /// Rows broken by one payment. Derezzing the ice does not break any.
    batch: Option<NonZeroUsize>,
}
impl BreakCost {
    pub(crate) fn paid(credits: i64) -> Self {
        Self {
            credits,
            ..Default::default()
        }
    }
    fn activation(credits: i64, batch: usize) -> Self {
        Self {
            credits,
            batch: NonZeroUsize::new(batch),
            ..Default::default()
        }
    }
}

#[derive(Clone, Copy, Default)]
struct EarlierBreaks<'a> {
    increase: i64,
    run_event: bool,
    successful: bool,
    installation_host: Option<&'a str>,
    used_elsewhere: bool,
    new_run: bool,
}

struct Approach {
    unbroken: bool,
    // Both risk fields use hundredths, like the route and menu quotes.
    risk: i64,
    anonymous: i64,
    // Chance of a printed random-discard stop on an unbroken row.
    discard_stop: f64,
    corp_credits: i64,
    clicks: i64,
    credits: i64,
    drained: i64,
    program_spent: i64,
    run_stealth: i64,
    grip: i64,
    pending_install: bool,
}

impl Approach {
    /// Run-wide Stealth may remain on the rig after a pool payment.
    /// Those credits cannot be carried into the next turn as cash.
    fn pool_spent(&self, starting_cash: i64) -> i64 {
        self.drained
            .max(starting_cash - (self.credits - self.run_stealth))
    }

    fn pool_left(&self, starting_cash: i64) -> i64 {
        (starting_cash - self.pool_spent(starting_cash)).max(0)
    }
}

fn site_tolls(site: &Server) -> impl Iterator<Item = (i64, i64)> + '_ {
    site.root_contents()
        .filter(|p| p.rezzed && !p.suppressed)
        .filter_map(|p| p.id.and_then(tolls::approach_toll))
}

/// Choosing a destination after the event was paid must not spend it twice.
/// A future attack may use the proceeds of its setup clicks, but its payout
/// only counts as a reward, never as money to get through the ice.
#[derive(Clone, Copy)]
enum Launch<'a> {
    Now,
    AfterCredits(i64),
    /// Only the event charge can use event accounts. A replay from a newly
    /// purchased tool also expends a grip card and its installation fee.
    FromHeap {
        purchase: Option<i64>,
    },
    Prepared(preparation::Step<'a>),
    /// Price a declined rez or the follow-up whose guard is now unaffordable.
    Clear {
        bank: i64,
        step: preparation::Step<'a>,
    },
}

pub(super) fn removable_match(ice: &Seen, class: Class) -> bool {
    matches_class(ice, class)
        && (ice.suppressed
            || ice
                .live_text()
                .is_some_and(|d| !d.modifiers.contains(&Modifier::ImmuneToTrash)))
}

pub fn matches_class(ice: &Seen, class: Class) -> bool {
    class.subtype().is_none_or(|name| ice.ice_has_type(name))
}

/// The printed contribution available to either planner before installing
/// or revealing a candidate. Never consult the actual hidden card.
pub(super) fn projected_strength(id: PrintId, server: &str, ice: &Seen) -> Option<i64> {
    let base = id.card().strength?;
    let bonus = definition(id)
        .and_then(|d| d.protection)
        .filter(|_| !ice.suppressed)
        .map_or(0, |p| p.bonus(Some(server), || ice.ice_advancement()));
    Some(i64::from(base + bonus))
}

impl Seat<'_> {
    pub(super) fn runner_plan(&self, menu: &crate::Menu) -> Option<usize> {
        if self.level == ARCHITECT
            && self.view.phase == "action"
            && !self.view.active.is_corp()
            && self.view.run.is_none()
        {
            // An income plan could replace a safe credit with a run.
            // Decide whether to wait before comparing ways to earn.
            if self.view.corp.deck <= 1
                && self.view.mission.is_none()
                && self.view.heist.is_none()
                && let Some(i) = self.protect_last_draw()
            {
                return Some(i);
            }
            if self.practice {
                let (choice, parameter) = self.compare_runner_plans(menu)?;
                let _ = menu.turn.set((choice, parameter));
                return Some(choice.index);
            }
        }
        if self.level == ARCHITECT
            && self.view.phase == "action"
            && let Some(i) = self.exhaust_rd()
        {
            return Some(i);
        }
        if self.level == ARCHITECT
            && let Some(i) = self
                .survive_pass()
                .or_else(|| self.sacrifice_payment())
                .or_else(|| self.encounter_tools())
                .or_else(|| self.central_finish())
                .or_else(|| self.denial_target())
                .or_else(|| self.central_pick())
        {
            return Some(i);
        }

        if self.level == ARCHITECT
            && self.view.phase == "choice"
            && let Some(line) = self.recover_stack()
        {
            return Some(line.action);
        }

        if let Some(i) = self.replay_pick() {
            return Some(i);
        }
        if let Some(i) = self.refill_for_turn_end() {
            if self.level == ARCHITECT
                && let Some(win) = self.winning_run()
            {
                return Some(win);
            }
            return Some(i);
        }
        if let Some(i) = self.refill_answer().or_else(|| self.refill_for_retry()) {
            return Some(i);
        }
        if self.view.phase == "response"
            && !self.view.active.is_corp()
            && self.clicks > 0
            && self.view.run.is_none()
            && let Some(i) = self.inspect_before_run()
        {
            return Some(i);
        }
        if self.view.phase == "response"
            && let Some(i) = self.sweep()
        {
            return Some(i);
        }
        if let Some(i) = self.facedown_offer().or_else(|| self.reserve_clicks()) {
            return Some(i);
        }
        if self.level == ARCHITECT
            && self.practice
            && let Some(i) = self.rig_decision()
        {
            return Some(i);
        }

        if let Some(index) = self.other_root() {
            return Some(index);
        }
        if let Some(i) = self
            .retain_breaker()
            .or_else(|| self.let_toll_fire())
            .or_else(|| self.prepare_break())
            .or_else(|| self.selective_break())
            .or_else(|| self.selective_pump())
            .or_else(|| self.choose_boost())
            .or_else(|| self.remove_or_open())
            .or_else(|| self.kill_host())
            .or_else(|| self.use_allocation())
            .or_else(|| self.fund_encounter())
            && !self.sacrifices_access(&self.view.offers[i])
        {
            return Some(i);
        }
        if self.level == ARCHITECT
            && let Some(i) = self.triggered_benefit()
        {
            return Some(i);
        }
        if let Some(i) = self.prepare_faceup_access() {
            return Some(i);
        }
        if let Some(i) = self.agenda_host() {
            return Some(i);
        }
        if let Some(i) = self
            .drain_choice()
            .or_else(|| self.mark_breach())
            .or_else(|| self.choose_designation())
            .or_else(|| self.choose_class())
            .or_else(|| self.move_program())
            .or_else(|| self.installs_at_the_ice())
            .or_else(|| self.ordered_choice())
            .or_else(|| self.exchange_ice())
        {
            return Some(i);
        }
        if let Some((binding, _)) = self.heap_preparation() {
            return Some(binding.action);
        }
        if let Some((i, _)) = self.reply_income() {
            if self.view.phase == "action"
                && let Some(win) = self.winning_run()
            {
                return Some(win);
            }
            return Some(i);
        }
        if let Some(i) = self.fund_objective() {
            return Some(i);
        }
        if let Some(i) = self
            .bankhar_assignment()
            .or_else(|| self.job_decision())
            .or_else(|| self.raid_preparation())
        {
            return Some(i);
        }
        if self.level == ARCHITECT
            && let Some(i) = self.required_attack(menu).or_else(|| self.collect_income())
        {
            return Some(i);
        }
        // The single-install and draw-before-run plans require no public
        // lists. Compare them in closed games before committing the click.
        if self.level == ARCHITECT
            && !self.practice
            && self.view.phase == "action"
            && !self.view.active.is_corp()
            && self.view.run.is_none()
            && self.view.mission.is_none()
            && self.view.heist.is_none()
        {
            let best = *self.menu_scores(menu).iter().max()?;
            return self.prepare_run(best);
        }
        if self.practice
            && (self.level != ARCHITECT || self.view.phase == "choice")
            && !self.view.active.is_corp()
            && self.view.run.is_none()
        {
            return self.route_menu(menu);
        }
        None
    }

    fn layers(&self) -> impl Iterator<Item = &Seen> {
        self.view.servers.iter().flat_map(|s| &s.ice)
    }

    pub(super) fn breaker_price(&self, tool: &Seen, ice: &Seen) -> Option<i64> {
        let strength = self.encounter_strength(ice);
        self.breaker_price_at(tool, ice, strength, self.breaks_needed(ice))
    }

    /// A hypothetical Corp install has no live subroutine rows yet.
    pub(super) fn breaker_price_at(
        &self,
        tool: &Seen,
        ice: &Seen,
        strength: i64,
        rows: usize,
    ) -> Option<i64> {
        self.breaker_quote_at(tool, ice, strength, rows)
            .map(|price| price.credits)
    }

    pub(crate) fn breaker_quote_at(
        &self,
        tool: &Seen,
        ice: &Seen,
        strength: i64,
        rows: usize,
    ) -> Option<BreakCost> {
        self.breaker_quote_after(tool, ice, strength, rows, 0)
    }

    pub(crate) fn breaker_quote_after(
        &self,
        tool: &Seen,
        ice: &Seen,
        strength: i64,
        rows: usize,
        increase: i64,
    ) -> Option<BreakCost> {
        let quote = self.break_cost(
            tool,
            ice,
            strength,
            rows,
            EarlierBreaks {
                increase,
                ..Default::default()
            },
        )?;
        self.funded_break(tool, quote)
    }

    fn funded_break(&self, tool: &Seen, quote: BreakCost) -> Option<BreakCost> {
        let available = self.counted_viruses(tool, false);
        let quote = quote.settled(tool, available);
        (quote.power <= tool.counters.power && quote.virus <= available).then_some(quote)
    }

    pub(crate) fn attack_break(
        &self,
        tool: &Seen,
        ice: &Seen,
        grip: i64,
        run_event: bool,
    ) -> Option<BreakCost> {
        self.attack_break_after(tool, ice, grip, run_event, 0)
    }

    pub(crate) fn attack_break_after(
        &self,
        tool: &Seen,
        ice: &Seen,
        grip: i64,
        run_event: bool,
        increase: i64,
    ) -> Option<BreakCost> {
        let new_run = self.view.run.is_none() || !self.access_scope.current_run();
        let quote = self.break_cost_with_grip(
            tool,
            ice,
            self.ice_strength_for(ice, new_run),
            self.breaks_needed(ice),
            EarlierBreaks {
                increase,
                run_event,
                new_run,
                ..Default::default()
            },
            grip,
        )?;
        self.funded_break(tool, quote)
    }

    fn break_cost(
        &self,
        tool: &Seen,
        ice: &Seen,
        strength: i64,
        rows: usize,
        prior: EarlierBreaks<'_>,
    ) -> Option<BreakCost> {
        self.break_cost_with_grip(
            tool,
            ice,
            strength,
            rows,
            prior,
            self.view.runner.hand_size as i64,
        )
    }

    fn break_conditions(&self, prior: EarlierBreaks<'_>) -> trace7_rules::run::BreakConditions {
        let current_turn =
            self.access_scope != AccessScope::NextRunnerTurn && !self.view.active.is_corp();
        let source = match self.access_scope {
            AccessScope::NextRun(via) => via,
            AccessScope::NextRunnerTurn => None,
            _ if !prior.new_run => self.view.run.as_ref().and_then(|r| r.source),
            _ => None,
        };
        trace7_rules::run::BreakConditions {
            successful: prior.successful || current_turn && self.view.runner.successful_run,
            trashed_own: current_turn && self.view.runner.passage.trashed_own,
            run_event: prior.run_event || source.is_some_and(|id| id.card().is_run_event()),
        }
    }

    // A planned route can include ordinary draws before launching. Use
    // the projected grip only for that quote. Real menus use today's grip.
    fn break_cost_with_grip(
        &self,
        tool: &Seen,
        ice: &Seen,
        strength: i64,
        rows: usize,
        prior: EarlierBreaks<'_>,
        grip: i64,
    ) -> Option<BreakCost> {
        if !prior.new_run && self.break_locked(&tool.uid) {
            return None;
        }
        let d = rules(tool)?;
        let mut breaker = d
            .breaker
            .or_else(|| rig::declared_breaker(d, tool.declared?))?;
        let accepts = |class| matches_class(ice, class) || self.first_subtype(ice, class);
        if let Some(alt) = d.alternate_break {
            let quote = alt.quote(
                breaker,
                tool.installed_this_turn,
                self.rig().filter_map(|p| p.id),
            );
            breaker = quote.preferred(accepts).unwrap_or(breaker);
        }
        let change = !accepts(breaker.class);
        let subtype_fee = if change {
            let fee = d.encounter_subtype_fee?;
            if tool.encounter_subtype_spent
                || self.view.phase == "encounter-ice"
                    && self
                        .view
                        .run
                        .as_ref()
                        .and_then(|r| r.ice.as_ref())
                        .is_some_and(|p| p.uid == ice.uid)
            {
                return None;
            }
            i64::from(fee)
        } else {
            0
        };
        if tool.suppressed
            || !self.supports_layer(tool, ice, d, prior.used_elsewhere, prior.installation_host)
        {
            return None;
        }
        let defending = i16::try_from(strength).ok()?;
        let start = self.breaker_strength_for(tool, ice, prior);
        let gap = (i64::from(defending) - start).max(0);
        let current = !prior.new_run && self.access_scope.current_run();
        let tax = || self.view.projected_breaker_tax(ice, current);
        if let Some(price) = rig::manual_cost(d, gap, rows, || i64::from(tax())) {
            return (price.grip <= grip).then_some(price);
        }
        if let Some(fixed) = d.modifiers.iter().find_map(|m| match m {
            Modifier::BoostAndBreak { fixed } => Some(*fixed),
            _ => None,
        }) {
            let minimum = fixed.map_or(1, |(fee, _)| i64::from(fee));
            let fee = self.combined_fee(tool, ice, minimum, current);
            let rows = i64::try_from(rows.max(1)).ok()?;
            return if let Some((_, power)) = fixed {
                // The first activation to reach strength also breaks
                // rows. Only earlier activations are pure boosts.
                let n = i64::from(power).max(1);
                let boosts = ((gap + n - 1) / n - 1).max(0);
                let batches = (rows + n - 1) / n;
                let mut price =
                    BreakCost::activation((boosts + batches) * (minimum + fee), n as usize);
                price.increase = (boosts + batches) * n;
                Some(price)
            } else {
                let mut price = BreakCost::activation(gap.max(rows) + fee, rows as usize);
                price.increase = gap.max(rows);
                Some(price)
            };
        }
        let stealth_break = d.abilities.iter().find_map(|a| a.stealth_break());
        if let Some((limit, price)) = stealth_break {
            breaker.break_count = limit;
            breaker.break_cost = price;
        }
        breaker =
            self.break_conditions(prior)
                .quote(d, breaker, self.rig().filter_map(|p| p.id), tax());
        let amount = match breaker.pump {
            Pump::Fixed(n) | Pump::Power(n) | Pump::Virus(n) => i64::from(n),
            Pump::Icebreakers => {
                // A potential install contributes to its own pump as
                // soon as it joins the rig. A live copy is already there.
                let installed = self.rig().any(|p| std::ptr::eq(p, tool));
                self.rig()
                    .filter(|p| printed(p).is_some_and(|c| c.has_subtype("icebreaker")))
                    .count() as i64
                    + i64::from(!installed)
            }
        };
        let stealth = d.modifiers.iter().find_map(|m| match m {
            Modifier::StealthPump(n) if *n > 0 => Some(i64::from(*n)),
            _ => None,
        });
        let amount = stealth.unwrap_or(amount);
        // Discard pumps use the visible size of the grip. This forecast
        // never looks at the identities of an opponent's cards.
        let discard = gap > 0 && amount <= 0;
        let amount = if discard {
            d.abilities
                .iter()
                .filter_map(|a| match (a.cost, a.effects()) {
                    (Cost::TrashGrip, [Effect::Runner(RunnerEffect::Boost(n))]) if *n > 0 => {
                        Some(i64::from(*n))
                    }
                    _ => None,
                })
                .max()
                .filter(|n| *n * grip >= gap)?
        } else {
            amount
        };
        let boosts = (gap + amount.max(1) - 1) / amount.max(1);
        let stealth_pumps = if stealth.is_some() { boosts } else { 0 };
        // Between runs the live quote excludes run-only stealth. It
        // becomes spendable by this installed breaker upon approach.
        let wallet = if (stealth.is_some() || stealth_break.is_some())
            && self.view.run.is_none()
            && !tool.uid.is_empty()
        {
            tool.stealth
                .max(self.projected_stealth(tool.id?, None, None))
        } else {
            tool.stealth
        };
        if stealth_pumps > wallet {
            return None;
        }
        let boosted = i16::try_from(start + boosts * amount).ok()?;
        if breaker
            .target_strength
            .restriction(defending, boosted)
            .is_some()
        {
            return None;
        }
        let pump = if stealth.is_some() {
            boosts
        } else {
            boosts * i64::from(breaker.pump_cost)
        };
        let rows = rows.max(1);
        // No primary break is printed. A separately paid derez can still
        // let us pass, but must not trigger any per-row losses.
        let Some(capacity) = NonZeroUsize::new(breaker.break_count.capacity(rows)) else {
            use trace7_rules::cards::ability::Encounter;
            let price = d
                .abilities
                .iter()
                .find_map(|a| match (a.cost, a.encounter()) {
                    (Cost::Pay(price), Some(Encounter::Derez(class))) if accepts(class) => {
                        Some(i64::from(price))
                    }
                    _ => None,
                })?;
            return Some(BreakCost {
                credits: pump + price,
                increase: boosts * amount,
                stealth: stealth_pumps,
                ..Default::default()
            });
        };
        let capacity = capacity.get();
        let batches = rows.div_ceil(capacity) as i64;
        if batches > 1
            && matches!(
                breaker.payment,
                BreakPayment::OncePerEncounter | BreakPayment::TrashSelf
            )
        {
            return None;
        }
        // A partial break can buy the remaining subroutines from the
        // rig instead of activating a power-limited breaker again.
        let (batches, extra) = if batches > 1
            && matches!(breaker.payment, BreakPayment::Power(_))
            && let Some(fee) = self.extra_break_price_for(self.corp() || !prior.new_run)
        {
            (1, (rows - capacity) as i64 * fee)
        } else {
            (batches, 0)
        };
        let activations = batches * i64::from(breaker.break_cost);
        if stealth_break.is_some() && activations + stealth_pumps > wallet {
            return None;
        }
        let mut price = BreakCost::activation(
            subtype_fee + pump + activations + extra + infection(d, ice).unwrap_or_default(),
            capacity,
        );
        price.ordinary = extra;
        price.increase = boosts * amount;
        price.stealth = stealth_pumps
            + if stealth_break.is_some() {
                activations
            } else {
                0
            };
        price.subtype = change;
        if discard {
            price.grip = boosts;
        }
        for key in ["power", "virus"] {
            let pump = if breaker.pump.counter() == Some(key) {
                boosts
            } else {
                0
            };
            let cost = breaker
                .payment
                .counter()
                .filter(|(k, _)| *k == key)
                .map_or(0, |(_, n)| batches * i64::from(n));
            if key == "power" {
                price.power = cost + pump;
            } else {
                price.virus = cost + pump;
            }
        }
        Some(price)
    }

    /// Pay to change the type only when this breaker can use the
    /// change and no ordinary passage costs as little.
    pub(super) fn buy_encounter_subtype(&self, source: &Seen) -> Option<bool> {
        rules(source)?.encounter_subtype_fee?;
        let ice = self.ice()?;
        let strength = self.encounter_strength(ice);
        let rows = self.breaks_needed(ice);
        let funds = self.current_break_funds()?;
        let quote = |tool: &Seen| {
            let q = self.breaker_quote_at(tool, ice, strength, rows)?;
            let net = LayerCost::ability(ice, tool, q).ordinary(&funds.program);
            Some((q, net))
        };
        let tool = self.rig().find(|p| p.uid == source.uid)?;
        // An optional credit-paid change resolves before the paid window.
        // Keep the money if the selected route instead uses a counter.
        if self
            .rig()
            .any(|p| rules(p).and_then(allocation::grant_fee).is_some())
            && self
                .encounter_payment(ice, BreakGoal::Pass)
                .is_some_and(|p| p.grant.is_some())
        {
            return Some(false);
        }
        Some(
            rows > 0
                && quote(tool).is_some_and(|(bid, price)| {
                    bid.subtype
                        && price <= funds.ordinary
                        && self.accessory_price(ice).is_none_or(|c| c > price)
                        && !self
                            .rig()
                            .filter_map(quote)
                            .any(|(p, due)| !p.subtype && p.grip == 0 && due <= price)
                }),
        )
    }

    /// Price an upcoming encounter with an installed breaker. Keep
    /// restricted activations separate from the mandatory entry charge.
    pub(crate) fn layer_cost<'a>(&'a self, ice: &'a Seen) -> Option<LayerCost<'a>> {
        self.quoted_layer(ice, BreakGoal::Pass)
    }

    fn quoted_layer<'a>(&'a self, ice: &'a Seen, goal: BreakGoal) -> Option<LayerCost<'a>> {
        let rows = self
            .row_bills(ice, self.view.runner.hand_size as i64, goal, None)
            .min_by_key(|bill| bill.total())?;
        Some(LayerCost::enter(ice).plus(rows))
    }

    /// Only the pump and subroutines. Used once entry has been paid or
    /// to check coverage. For an upcoming layer use layer_cost.
    pub(super) fn row_price(&self, ice: &Seen) -> Option<i64> {
        self.row_price_with_grip(ice, self.view.runner.hand_size as i64, BreakGoal::Pass)
    }

    /// A fresh rez can exhaust the bank after launch. Withdraw one
    /// charge only if live, dedicated sources cover the shortfall
    /// on an access-preserving answer to this layer. Reprice when paid.
    fn fund_encounter(&self) -> Option<usize> {
        let run = self.view.run.as_ref()?;
        if self.view.phase != "encounter-ice" || run.no_spend || run.no_access {
            return None;
        }
        let ice = run.ice.as_ref()?;
        let mut payouts = self
            .view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| self.power_income_terms(a).map(|income| (i, income)));
        let first = payouts.next()?;
        let grip = self.hand.len() as i64;
        if !ice
            .subs
            .iter()
            .any(|r| r.unresolved() && r.effect.end == Some("run"))
            && self.destination_stop(ice).is_none()
            && self.unbroken_damage(ice) <= grip
        {
            return None;
        }
        let funds = self.runner_funds(self.server(&run.server));
        let price = self.row_bill(ice, grip, BreakGoal::Access, &funds.program)?;
        let due = price.ordinary(&funds.program) - funds.ordinary;
        if due <= 0 {
            return None;
        }
        // A menu can describe several ways to act with one physical copy.
        // Count its balance once and commit only the first withdrawal.
        let mut sources = Vec::new();
        let mut available = 0;
        for (i, income) in std::iter::once(first).chain(payouts) {
            let source = self.view.offers[i].card.as_deref()?;
            if sources.contains(&source) {
                continue;
            }
            available += income.gain * income.uses;
            if available >= due {
                return Some(first.0);
            }
            sources.push(source);
        }
        None
    }

    fn row_price_with_grip(&self, ice: &Seen, grip: i64, goal: BreakGoal) -> Option<i64> {
        self.row_bills(ice, grip, goal, None)
            .map(LayerCost::total)
            .min()
    }

    pub(crate) fn funded_rows<'a>(
        &'a self,
        ice: &'a Seen,
        held: &AbilityFunds,
    ) -> Option<LayerCost<'a>> {
        self.row_bill(
            ice,
            self.view.runner.hand_size as i64,
            BreakGoal::Pass,
            held,
        )
    }

    pub(crate) fn tool_bill<'a>(&self, ice: &'a Seen, tool: &'a Seen) -> Option<LayerCost<'a>> {
        self.tool_bill_after(ice, tool, 0)
    }

    fn tool_bill_after<'a>(
        &self,
        ice: &'a Seen,
        tool: &'a Seen,
        increase: i64,
    ) -> Option<LayerCost<'a>> {
        let cost = self.breaker_quote_after(
            tool,
            ice,
            self.encounter_strength(ice),
            self.breaks_needed(ice),
            increase,
        )?;
        Some(LayerCost::ability(ice, tool, cost))
    }

    pub(crate) fn row_bill<'a>(
        &'a self,
        ice: &'a Seen,
        grip: i64,
        goal: BreakGoal,
        held: &AbilityFunds,
    ) -> Option<LayerCost<'a>> {
        self.row_bill_after(ice, grip, goal, held, &Increases::default())
    }

    pub(crate) fn row_bill_after<'a>(
        &'a self,
        ice: &'a Seen,
        grip: i64,
        goal: BreakGoal,
        held: &AbilityFunds,
        gains: &Increases,
    ) -> Option<LayerCost<'a>> {
        self.row_bills(ice, grip, goal, Some(gains))
            .filter(|bill| bill.eligible(held))
            .min_by_key(|bill| (bill.ordinary(held), bill.total()))
    }

    fn row_bills<'a>(
        &'a self,
        ice: &'a Seen,
        grip: i64,
        goal: BreakGoal,
        gains: Option<&Increases>,
    ) -> impl Iterator<Item = LayerCost<'a>> {
        let strength = self.encounter_strength(ice);
        let rows = self.breaks_needed(ice);
        self.rig()
            .filter(move |p| goal.allows(*p))
            .filter_map(move |p| {
                let cost =
                    self.breaker_quote_after(p, ice, strength, rows, gains.map_or(0, |s| s.on(p)))?;
                (cost.grip <= grip).then(|| LayerCost::ability(ice, p, cost))
            })
            .chain(self.accessory_price(ice).map(LayerCost::bypass))
    }

    /// Convert the live trash bid (twentieths) to attack value
    /// (hundredths). The same target contributes on either route.
    fn removal_reward(&self, target: &Seen) -> i64 {
        self.removal_bid(self.trash_value(target, true))
    }

    fn removal_bid(&self, value: i64) -> i64 {
        let weight = if self.trash_payoff() { 95 } else { 75 };
        value * weight / 20
    }

    fn may_hold_agenda(&self, p: &Seen) -> bool {
        p.print()
            .or_else(|| self.memory.knowledge.known_root(&p.uid))
            .map_or_else(
                || {
                    self.unknown_prize(p)
                        && self
                            .view
                            .hosted_installation(p)
                            .is_none_or(|a| a.permits_corp_kind(Kind::Agenda))
                },
                |id| id.card().kind == Kind::Agenda,
            )
    }

    fn known_agenda_reward(&self) -> i64 {
        if near_win(&self.view.corp, 2) || near_win(&self.view.runner, 2) {
            210
        } else {
            139
        }
    }

    fn reward(
        &self,
        site: &Server,
        access: impl Into<ProjectedAccess>,
        via: Option<PrintId>,
        breach: BreachEstimate<'_>,
    ) -> i64 {
        let quota = access.into();
        let access = quota.source;
        let BreachEstimate {
            agenda: mut estimate,
            grip,
            timely,
            rd_unpayable,
            ..
        } = breach;
        if let Some(reward) = self.mission_reward(site, via) {
            return reward;
        }
        let name = site.id.as_str();
        let memory = &self.memory.runs;
        if let Some(gain) = self.breach_reward(name) {
            // First success replaces access. An unrevealed Archives or
            // an exposed agenda cannot also contribute to this reward.
            return self.replacement_value(name, gain);
        }
        let visits = memory.visits(name);
        let repeat = memory.repeated(
            self.view,
            name,
            self.level,
            self.opponent.is_some(),
            access == Access::Bottom,
        );
        let corp = &self.view.corp;
        let remote = !matches!(name, "hq" | "rd" | "archives");

        // The current steal restriction applies to unseen agendas too.
        // A charging engine or profitable removal can still justify a run.
        let may_steal = self.steal_window().may_steal(name == "archives");
        let mut prize = |p: &Seen| {
            let known = p
                .print()
                .or_else(|| self.memory.knowledge.known_root(&p.uid));
            if let Some(id) = known.filter(|print| print.card().kind == Kind::Agenda) {
                // A known agenda that would offer only Leave is not
                // a prize. Keep other root and independent run rewards.
                if !p.suppressed
                    && let Some(d) = definition(id)
                {
                    let installed = breach
                        .install
                        .is_some_and(|payment| self.steal_accepts(d, payment));
                    if self.steal_rig_shortfall(d) > i64::from(installed)
                        || breach.arrival.is_some_and(|funds| {
                            prizes::steal_cards(d) > funds.cards + breach.drawn
                        })
                    {
                        return 0;
                    }
                }
                return if self.local_steal_tax(site).permits(
                    self,
                    id,
                    false,
                    definition(id).filter(|_| !p.suppressed),
                ) {
                    self.known_agenda_reward()
                } else {
                    0
                };
            }
            if known.is_none() {
                // An unidentified central root is an upgrade. It cannot
                // itself be an agenda, so use the value of the central
                // pile rather than assigning the prize of a blind remote.
                if !remote || !may_steal || !self.may_hold_agenda(p) {
                    return 0;
                }
                // A substituted breach may have revealed only the
                // removed upgrade. Try the remaining unknown once.
                if repeat
                    && self.view.mission.is_none()
                    && (visits > 1 || site.root_contents().count() != 1)
                {
                    return 0;
                }
                let placed = p.counters.advancement;
                let base = match self.level {
                    APPRENTICE => 40,
                    ARCHITECT => 95,
                    _ => 88,
                } + if placed == 0 {
                    0
                } else if self.level == ARCHITECT {
                    50
                } else {
                    30
                };
                if self.view.heist.is_some()
                    || self.view.mission.is_some()
                    || self.level != ARCHITECT
                {
                    return base;
                }
                let odds = *estimate.get_or_insert_with(|| {
                    self.memory
                        .knowledge
                        .remote(self.view, site, self.opponent)
                        .estimate
                });
                // As in the other Runner scores, one reward point
                // corresponds to ten rank units. A good read cannot
                // justify a run with too few cards to take the hit.
                let premium = (120.0 * (odds - 0.55)).round() as i64;
                if self.ambush_shortfall(site, grip + self.access_cover(name, 0)) {
                    return base + premium.min(0);
                }
                return base + premium;
            }
            if remote
                && site.root_contents().count() == 1
                && let Some(value) = self.raid_threat(p)
            {
                return value;
            }
            {
                // Withdrawing a prize on success protects later
                // installations. Price this and a local scoring
                // discount at the live removal bid after passage.
                if remote
                    && self.level == ARCHITECT
                    && breach.arrival.is_some()
                    && (self.opponent.is_some() && crate::corp::local_discount(p) > 0
                        || p.rezzed && !p.suppressed && access_trace::escape(p).is_some())
                {
                    return (self.removal_reward(p) + 5) / 10;
                }
                // A known income asset is an opportunity to deny
                // money only while it still has a payout to deny.
                let funded = self.credits >= 3
                    || known.is_some_and(|id| {
                        self.trash_price(p, id, true)
                            .is_some_and(|fee| fee <= self.trash_credits(id, true))
                    });
                if remote
                    && site.root_contents().count() == 1
                    && self.finale()
                    && known.and_then(definition).is_some_and(income)
                {
                    return self.raid_denial(p, funded);
                }
                if remote
                    && self.level == ARCHITECT
                    && self.opponent.is_some()
                    && self.view.heist.is_none()
                    && self.view.mission.is_none()
                    && let Some(value) = self.bank_denial_value(p)
                {
                    // Rank accepted purchases by the payout still
                    // available. The separate payment test keeps its
                    // more conservative cap on spending the reserve.
                    return (self.removal_bid(value.min(240)) + 5) / 10;
                }
                let pressure = remote
                    && self.view.heist.is_none()
                    && corp.credits < 8
                    && site.root_contents().count() == 1
                    && !p.suppressed
                    && (p.counters.credit == 0 || p.counters.credit > 3)
                    && known.and_then(definition).is_some_and(income);
                if remote
                    && known.is_some_and(|id| id.card().kind == Kind::Asset)
                    && !known.and_then(definition).is_some_and(income)
                {
                    // Apply the same card-owned denial priority as at
                    // access. Trash-focused rigs can value a target
                    // even when the Corp itself is already well funded.
                    let steal_threat = self.level == ARCHITECT
                        && funded
                        && known
                            .and_then(definition)
                            .is_some_and(crate::income::steal_threat);
                    (self.removal_reward(p) + 5) / 10 + if steal_threat { 80 } else { 0 }
                        - if funded { 0 } else { 20 }
                } else if self.level == ARCHITECT {
                    (if funded { 48 } else { 15 }) + if pressure { 22 } else { 0 }
                } else {
                    15
                }
            }
        };
        // If the only apparent reward is an installed card we would
        // leave, its value is zero. Other roots and independently earned
        // income still compete. Recompute after every board change.
        let root = if let Some(choice) = breach
            .arrival
            .and_then(|funds| self.known_access_choice(site, funds, None))
        {
            choice.value() + breach.operation
        } else {
            site.root_contents()
                .filter_map(|p| {
                    if remote
                        && p.print().is_none()
                        && self.memory.knowledge.known_root(&p.uid).is_none()
                        && !self.unknown_prize(p)
                    {
                        let removal = breach
                            .arrival
                            .and_then(|funds| self.upgrade_removal(site, p, funds))
                            .unwrap_or_default();
                        return Some(removal + breach.operation);
                    }
                    let remembered;
                    let card = if p.print().is_none()
                        && let Some(id) = self.memory.knowledge.known_root(&p.uid)
                    {
                        remembered = Seen {
                            seen_id: Some(id),
                            ..p.clone()
                        };
                        &remembered
                    } else {
                        p
                    };
                    let cost = match breach.arrival {
                        Some(arrival) => {
                            let funds = self.enter_root(site, arrival)?;
                            self.root_investment(card, funds)? + 58 * (arrival.cash - funds.cash)
                        }
                        None => 0,
                    };
                    Some(
                        prize(card) * 10
                            + breach.operation
                            + 800
                                * i64::from(
                                    self.winning_access_trigger(card)
                                        || self.protects_scoring_lock(card),
                                )
                            - cost,
                    )
                })
                .max()
                .unwrap_or(0)
        };

        let hq = if self.level == ARCHITECT { 37 } else { 43 };
        let rd = if self.level == ARCHITECT { 39 } else { 46 };
        // A known agenda can still be excluded by a live title, copy or
        // server restriction. Keep the known location, not its steal premium.
        let offered_prize =
            |id: PrintId| id.card().kind == Kind::Agenda && self.future_steal(site, id).is_some();
        let central_reward = match name {
            _ if !may_steal => 0,
            "archives"
                if corp.discard.iter().filter(|p| agenda(*p)).any(|p| {
                    p.id.is_some_and(|id| {
                        self.future_steal(site, id)
                            .is_some_and(|(cash, clicks, cards)| {
                                cash <= self.credits + self.view.corp.bad_pub
                                    && clicks < self.clicks
                                    && cards <= grip
                            })
                    })
                }) =>
            {
                160
            }
            // Count each unseen access once in the central bonus. A
            // face-down discard alone is weak evidence of an agenda.
            "archives" if corp.discard.iter().any(|p| p.id.is_none()) => {
                if self.opponent.is_some() { 4 } else { 34 }
            }
            "archives"
                if repeat
                    && self.view.mission.is_none()
                    && self.view.heist.is_none()
                    && via.is_none()
                    && site.root_slots().is_empty()
                    && self.designated_income(name) + self.successful_run_income(name) < 3 =>
            {
                0
            }
            "archives" => 4,
            "rd" if corp.deck > 0 => {
                let count = self.access_width(true, quota, via).max(1) as usize;
                let listed = self.opponent.is_some() && access != Access::Bottom;
                let prefix = || self.memory.knowledge.prefix().take(count);
                if listed && prefix().any(offered_prize) {
                    if rd_unpayable && prefix().count() >= count.min(corp.deck as usize) {
                        0
                    } else {
                        self.known_agenda_reward()
                    }
                } else if listed && prefix().count() >= count {
                    0
                } else if repeat
                    && (self.width_from_viruses(true) > 0
                        || self.stored_access(true) > 0
                        || listed
                            && prefix().next().is_some()
                            && self.breach_bonus("rd", false) > 0)
                    && count.min(corp.deck as usize) > prefix().count()
                {
                    // A new counter or interface extends this breach.
                    rd
                } else if !repeat || self.view.mission.is_some() || access != Access::None {
                    rd
                } else {
                    0
                }
            }
            "hq" if corp.hand_size > 0 => {
                let n = corp.hand_size as i64;
                let known = || self.memory.knowledge.known_hq();
                if self.opponent.is_some() && known().any(offered_prize) {
                    if n == 1 {
                        self.known_agenda_reward()
                    } else {
                        hq + 45 / n
                    }
                } else if self.opponent.is_some() && known().count() >= corp.hand_size {
                    0
                } else if !repeat {
                    hq
                } else if self.level == ARCHITECT && self.opponent.is_some() {
                    // A new breach samples the hand again. Use the
                    // unknown fraction even if the profile is too
                    // small to price a funded sample below. A replaced
                    // breach or a stolen card leaves no retained miss.
                    hq * (n - known().count() as i64) / n
                } else if n == 1 {
                    0
                } else {
                    // HQ can yield a different card, but with diminishing
                    // returns as the Runner repeats the same approach.
                    let penalty = if self.level == ARCHITECT { 27 } else { 23 };
                    hq - penalty * i64::from(visits.max(1))
                }
            }
            _ => 0,
        };
        let multi = if may_steal && name == "hq" && corp.hand_size > 1 && self.first_hq_bonus() {
            18
        } else {
            0
        };
        let bonus = if let Some(bonus) = self.redirect_bonus(name, via) {
            bonus
        } else if central_reward <= 0
            || repeat && !(name == "archives" && self.memory.knowledge.unseen_mills() > 0)
        {
            0
        } else if name == "archives"
            && let Some(value) = self.archive_reward(site, breach)
        {
            // The known steal and the hidden sample share the same
            // wallet. Never purchase two prizes with that balance.
            (value - 10 * central_reward).max(0)
        } else {
            self.central_bonus(site, timely)
        };
        // The unrounded HQ value is 3.65. Keep the five-cent difference
        // while comparing close central alternatives and planned setups.
        let central = breach
            .sample
            .map_or(10 * (central_reward + multi), |s| s.reward)
            + breach.hq_denial
            + bonus
            + if (central_reward > 0 || !may_steal) && self.level == ARCHITECT {
                self.growth_value(name, repeat)
            } else {
                0
            }
            + if self.first_run_charge(name) > 0 || name == "hq" && !repeat && self.loads_rd() {
                150
            } else {
                0
            }
            - if self.level == ARCHITECT
                && name == "hq"
                && central_reward > 0
                && central_reward <= hq
            {
                5
            } else {
                0
            };
        if self.level != ARCHITECT && central_reward > 0 {
            return central - if name == "rd" { 5 } else { 0 };
        }
        // A designated card pays out even when the Runner already knows
        // the next card is a miss. The balance caps the final installment.
        root.max(central) + self.designated_income(name) * if self.credits < 10 { 135 } else { 65 }
    }

    /// Spending the last click on a guarded single access can leave
    /// us short for next turn's contest. Keep the urgency for a cheap,
    /// wide or paying run and when either side can close the game.
    fn opportune_breach(&self, site: &Server, width: i64) -> bool {
        self.opponent.is_none()
            || site.ice.is_empty()
            || width > 1
            || near_win(&self.view.runner, 2)
            || near_win(&self.view.corp, 2)
            || self.successful_run_income(&site.id) > 0
            || self.designated_income(&site.id) > 0
            || self.covered_by_bypass(site)
            || site.ice.iter().all(|p| !p.rezzed && p.print().is_none())
                && self.opponent.is_some_and(|list| {
                    !list.keys().any(|&id| {
                        id.card().kind == Kind::Ice
                            && i64::from(id.card().cost.unwrap_or(0)) <= self.view.corp.credits
                            && self.memory.knowledge.copies(Some(list), id) > 0
                    })
                })
    }

    fn central_bonus(&self, site: &Server, timely: bool) -> i64 {
        match site.id.as_str() {
            "archives" => {
                let unseen = self
                    .view
                    .corp
                    .discard
                    .iter()
                    .filter(|p| p.id.is_none())
                    .take(4)
                    .count() as i64;
                // Unseen R&D cards were not selected by the Corp.
                // Value the first like a fresh central access, then
                // additional cards with diminishing returns.
                let fresh = (self.memory.knowledge.unseen_mills() as i64).min(unseen);
                return 55 * (unseen - fresh)
                    + if fresh > 0 {
                        350 + 200 * (fresh - 1)
                    } else {
                        0
                    };
            }
            "rd" | "hq" => (),
            _ => return 0,
        }
        // Registered quantities or cards already held reveal what the
        // deck rewards. Never look at the order of the remaining stack.
        let rd_engine = |d: &Definition| {
            d.ai.iter().any(|h| {
                matches!(
                    h,
                    Hint::Setup(trace7_rules::cards::ai::Setup::GrowingAccess)
                )
            }) || d
                .modifiers
                .iter()
                .any(|m| matches!(m, Modifier::ExtraBreach(trace7_rules::cards::Target::Rd, _)))
                || d.play_runs()
                    .any(|step| step.run.extra_access == Access::Bottom)
        };
        let runs_rd = site.id == "rd"
            && match self.own {
                Some(list) => list
                    .iter()
                    .any(|(&id, &n)| n > 0 && definition(id).is_some_and(rd_engine)),
                None => self.rig().chain(self.hand).filter_map(rules).any(rd_engine),
            };
        let closing = self.level == ARCHITECT
            && !self.memory.runs.successful()
            && self.arrival_succeeds(&site.id)
            && self.hand.len() >= 3
            && self.clicks <= 2 + i64::from(self.can_stop_run(site))
            && self.view.heist.is_none()
            && timely;
        45 * (i64::from(runs_rd) + i64::from(site.marked)) + 135 * i64::from(closing)
    }

    fn replaces_access(&self, via: Option<PrintId>) -> bool {
        use trace7_rules::cards::selection::Instead;
        match via.and_then(definition).and_then(|d| d.run_notes.instead) {
            Some(Instead::TrashTopRd(_)) => self.view.corp.deck > 0,
            Some(Instead::HeapProgram) if self.level == ARCHITECT => false,
            Some(Instead::PayForTagAccess) | None => false,
            Some(_) => true,
        }
    }

    // Credit income is a reward even on a known miss. It is not progress
    // if the run keeps replacing the Corp's mandatory draw. Keep the
    // non-income reasons to run separate so both estimates use them.
    fn success_progress(&self, site: &str, source: Option<PrintId>, draw: i64) -> bool {
        self.replaces_access(source)
            || self.success_payoff(site)
            || self.success_drain(site, self.view.corp.credits) > 0
            || self.useful_draws(draw, self.hand.len() as i64, self.clicks, 0) > 0
    }

    pub(crate) fn independent_run_reward(
        &self,
        site: &str,
        via: Option<PrintId>,
        instruction: Option<&trace7_rules::cards::Run>,
    ) -> bool {
        if !self.arrival_succeeds(site) {
            return false;
        }
        let matches = instruction.is_none_or(|p| runs::fixed(p.target).is_none_or(|s| s == site));
        let (draw, cash) = self.first_success_bonus();
        self.success_progress(site, via.filter(|_| matches), draw)
            || matches
                && (instruction.is_some_and(|p| p.gain_after_success > 0 || p.take_on_success > 0)
                    || routes::success_income_at(via, self.server(site).ice.len()) > 0)
            || self.breach_reward(site).is_some()
            || self.designated_income(site) > 0
            || self.successful_run_income(site) > 0
            || self.identity_income(site) > 0
            || cash > 0
    }

    /// Layer costs share one bank. A sequence of survivable hits can
    /// flatline the Runner even though no single subroutine would do so.
    pub(super) fn passage(&self, layers: &[Seen], budget: i64, grip: i64) -> Option<i64> {
        let site = self.view.run.as_ref().map_or("", |r| r.server.as_str());
        self.approach_cost(site, layers.iter(), budget, grip, 0, None)
            .map(|a| a.risk)
    }

    fn approach_cost<'p>(
        &'p self,
        site: &str,
        layers: impl DoubleEndedIterator<Item = &'p Seen> + Clone,
        budget: i64,
        grip: i64,
        rez_tax: i64,
        approach: Option<routes::Entry<'p>>,
    ) -> Option<Approach> {
        let goal = if approach.is_some() {
            BreakGoal::Access
        } else {
            BreakGoal::Pass
        };
        self.approach_from(
            site, layers, budget, grip, rez_tax, approach, None, goal, None,
        )
    }

    /// A continuation starts after entry and carries the remaining
    /// restricted bank. It doesn't reenter the subset comparison.
    fn approach_from<'p>(
        &'p self,
        site: &str,
        layers: impl DoubleEndedIterator<Item = &'p Seen> + Clone,
        mut budget: i64,
        mut grip: i64,
        rez_tax: i64,
        mut approach: Option<routes::Entry<'p>>,
        carried: Option<(AbilityFunds, Increases)>,
        goal: BreakGoal,
        mut result: Option<&mut alternatives::Traversal>,
    ) -> Option<Approach> {
        if let Some(result) = result.as_deref_mut() {
            result.spent.clear();
            result.counters = Default::default();
            result.installed = None;
            result.outside_archives = None;
            result.access_penalty = 0;
            result.hq_returns = 0;
        }
        let remote = !matches!(site, "hq" | "rd" | "archives");
        let fresh = carried.is_none();
        let (mut held, mut increases) = carried.unwrap_or_else(|| {
            let bank = if self.level == ARCHITECT {
                self.accounts_after(
                    self.server(site),
                    approach.and_then(|e| e.setup.install),
                    None,
                    false,
                )
                .program
            } else {
                AbilityFunds::default()
            };
            (bank, Increases::default())
        });
        let program = held.total();
        if fresh && approach.is_some() && self.level == ARCHITECT {
            grip -= self.entry_damage(self.server(site));
            if grip < 0 {
                return None;
            }
        }
        let mut penalty = 0;
        let mut thin_grip = 0;
        let mut outer_grip = None;
        let mut paid_clicks = 0;
        let mut drained = 0;
        let mut encounter_income = 0;
        let tool = approach.as_ref().and_then(|e| e.setup.install);
        // A projected strength boost can point to a tool already on
        // the board. Count its memory and finite counters only once.
        let install = tool.filter(|p| p.uid.is_empty() || !self.rig().any(|t| t.uid == p.uid));
        let mut anonymous = 0;
        let mut discard_stop = 0.;
        let bankhar = self.level == ARCHITECT
            && (self.memory.runs.bankhar.as_deref() == Some(site) || self.assigning_bankhar());
        let mut traces = None;
        let mut unbroken = true;
        let mut consumed_removals = Vec::new();
        let mut bypasses = None;
        // A skipped encounter takes no charges from the shared tools.
        // Use the same encounter order for budgeting and for traversal.
        let bypass = approach.and_then(|a| self.automatic_bypass(a.event));
        let opening = self.opening_bank();
        let encounters = layers.rev().scan((0, opening), |(count, bank), ice| {
            // A skipped encounter can still cost a rez. Layers already
            // funded by a sampled defense arrive active and pay nothing here.
            let mut dormant = self.level == ARCHITECT
                && !ice.rezzed
                && !ice.suppressed
                && rules(ice)
                    .and_then(|d| d.rez_cost)
                    .is_some_and(|c| c.requires_forfeit())
                && self.view.corp.forfeit_cost_capacity() == 0;
            let fee = ice
                .print()
                .and_then(|face| horizon::layers::defense::purchase(ice, face, rez_tax));
            let affordable = ice.rezzed || fee.unwrap_or(1 + rez_tax) <= *bank;
            if self.level == ARCHITECT
                && !dormant
                && let Some(price) = fee
            {
                if price > *bank {
                    dormant = true;
                } else {
                    *bank -= price;
                }
            }
            let skip = !dormant
                && affordable
                && bypass.is_some_and(|via| {
                    *count += 1;
                    self.skips_encounter(self.server(site), ice, via, *count)
                });
            Some((ice, skip, dormant, *bank))
        });
        // Ordinary Stealth can survive while pool money is spent.
        // A passage without a launch record still carries that split.
        let pool_left = |budget: i64, entry: Option<routes::Entry>, held: &AbilityFunds| {
            entry
                .map_or_else(
                    || self.credits.min(budget - held.ordinary_stealth()),
                    |e| e.cash.min(budget),
                )
                .max(0)
        };
        let pay = |bill: LayerCost,
                   budget: &mut i64,
                   held: &mut AbilityFunds,
                   arrival: &mut Option<routes::Entry>| {
            let mut cash = pool_left(*budget, *arrival, held);
            let mut temporary = *budget - cash;
            let paid = bill.pay_from(&mut cash, &mut temporary, held)?;
            if let Some(entry) = arrival {
                entry.cash = cash;
            }
            *budget = cash + temporary;
            Some(paid)
        };
        let allocate = |passed,
                        grip,
                        funds: i64,
                        held: &AbilityFunds,
                        increases: &Increases,
                        arrival: Option<routes::Entry>| {
            let cash = pool_left(funds, arrival, held);
            let mut balances = RouteFunds::new(cash, funds - cash, held.clone());
            balances.increases.clone_from(increases);
            self.allocate_prepared(
                encounters
                    .clone()
                    .skip(passed)
                    .filter_map(|(ice, skip, dormant, _)| (!skip && !dormant).then_some(ice)),
                grip,
                if arrival.is_some() {
                    allocation::Bank::Launch(self.server(site), &balances)
                } else {
                    allocation::Bank::Passage(&balances)
                },
                arrival.map_or(self.clicks, |entry| entry.clicks),
                install,
                goal,
            )
        };
        let mut planned = allocate(0, grip, budget, &held, &increases, approach);
        if let Some(plan) = &planned {
            consumed_removals.extend(plan.trashes());
        }
        let mut emergency = self.reactive_route(install, planned.as_ref());
        let mut projected_tags = self.view.runner.tags;
        let mut encounter_tags = routes::EncounterTags::default();
        let mut slid = false;
        let mut pass_hit = false;
        let passed = tolls::passing(self.server(site));
        let mut corp = opening;
        for (position, (ice, skip, dormant, remaining)) in encounters.clone().enumerate() {
            corp = remaining;
            held.retain_ordinary(budget - pool_left(budget, approach, &held));
            if passed > 0 {
                pay(
                    LayerCost::bypass(passed),
                    &mut budget,
                    &mut held,
                    &mut approach,
                )?;
                drained += passed;
            }
            if ice.rezzed || skip {
                let n = self.pass_loss(tolls::layer_damage(ice), &mut pass_hit);
                if n > grip {
                    return None;
                }
                grip -= n;
                penalty += 85 * n;
            }
            if std::mem::take(&mut slid) || skip || dormant {
                continue;
            }
            if position == 0 && bankhar && !ice.rezzed && ice.print().is_none() {
                let hits = if ice.rezzed { ice.subs.len() as i64 } else { 3 };
                if grip < hits {
                    return None;
                }
                if self
                    .funded_rows(ice, &held)
                    .is_none_or(|cost| cost.ordinary(&held) > budget)
                {
                    grip -= hits;
                    penalty += 85 * hits;
                    continue;
                }
            }
            // A remembered derezzed wall is a specific threat. Once
            // it can be paid for, check the known rows and host tools
            // exactly as for a rezzed layer. Unknown prints stay unknown.
            let event = event_face(ice, approach.as_ref().and_then(|a| a.event))
                .map(|id| self.paid_layer(ice, id, self.server(site), corp));
            let ice = event.as_ref().unwrap_or(ice);
            let projected;
            let ice = if self.level == ARCHITECT
                && (!ice.rezzed || corp != opening && event.is_none())
                && let Some(id) = ice.print()
            {
                projected = self.defending_layer(ice, id, self.server(site), corp);
                if !ice.rezzed {
                    let n = self.pass_loss(tolls::layer_damage(&projected), &mut pass_hit);
                    if n > grip {
                        return None;
                    }
                    grip -= n;
                    penalty += 85 * n;
                }
                projected.as_ref()
            } else {
                ice
            };
            if !ice.rezzed {
                let bank = corp - rez_tax;
                if bank <= 0
                    || printed(ice).is_some_and(|p| i64::from(p.cost.unwrap_or_default()) > bank)
                {
                    continue;
                }
                unbroken = false;
                let coverage = self.breaker_count() + usize::from(tool.is_some());
                if self.level == ARCHITECT {
                    let share = self
                        .uncovered_after(
                            bank,
                            Some(ice),
                            None,
                            tool,
                            Some((self.server(site), budget)),
                        )
                        .unwrap_or_else(|| {
                            if tool
                                .and_then(rules)
                                .and_then(|d| d.breaker)
                                .is_some_and(|b| b.class == Class::Any)
                            {
                                0.
                            } else {
                                (3usize.saturating_sub(coverage) as f64) / 3.0
                            }
                        });
                    let reserve = if remote { 270. } else { 108. };
                    let short = if budget >= 4 {
                        0
                    } else if remote {
                        200
                    } else {
                        70
                    };
                    let uncertain = (share * reserve).round() as i64 + short;
                    anonymous += uncertain;
                    penalty += 25 + uncertain;
                } else {
                    penalty += if coverage >= 2 { 40 } else { 90 };
                }
                if bank >= 4 && grip < 2 {
                    if self.level == ARCHITECT && budget >= 4 && self.opponent.is_some() {
                        if position == 0 && ice.print().is_none() {
                            outer_grip = Some(grip);
                        }
                        thin_grip += 1;
                    } else {
                        penalty += 300;
                    }
                }
                continue;
            }
            // A paid access ambush can become live on approach even
            // when the Runner breaks every subroutine. Count only
            // unconditional encounter income before launching the run.
            if self.level == ARCHITECT && self.view.run.is_none() && !ice.suppressed {
                encounter_income += routes::gain_on(ice.id, trace7_rules::Event::Encountered);
            }
            if approach.is_none() && self.view.run.is_some() && crate::visits::resets_run(ice) {
                // Reaching this ice again offers its own exit. The loop
                // guard there compares both balances after each payment,
                // including income from traversing the outer layers.
                continue;
            }
            // Encounter grants depend on the grip and tags on arrival.
            // Price the bypass before committing to those rows.
            let grants = self.encounter_rows(ice, site, grip.max(0) as usize, projected_tags);
            let ice = grants.as_ref().unwrap_or(ice);
            let allocation = if grants.is_none() {
                planned.as_ref()
            } else {
                None
            };
            // A portable bypass can answer an otherwise expensive encounter.
            // Spend each copy and its turn allowance in encounter order,
            // including any tool installed by the preceding setup click.
            if self.opponent.is_some()
                && ice.rezzed
                && bypasses
                    .get_or_insert_with(|| self.bypass_plan(self.rig().chain(install)))
                    .available()
                && (approach.as_ref().is_some_and(|a| a.clicks > 0)
                    || !self.can_stop_run(self.server(site)))
                && self.prefer_bypass(
                    site,
                    ice,
                    1,
                    budget,
                    self.row_bill_after(ice, grip, goal, &held, &increases),
                    &held,
                )
                && bypasses
                    .as_mut()
                    .is_some_and(|plan| plan.pay(self, ice, self.server(site)))
            {
                penalty += 40;
                projected_tags += i64::from(Self::pass_without_decoder(ice));
                continue;
            }
            // Paying a repeatable bypass skips the encounter, including
            // beneficial subroutines. Keep breaker-only credits for
            // inner layers and still account for passing this ice.
            if let Some(fee) = paid_bypass(
                ice,
                self.server(site),
                ice.subs.len(),
                self.rig().chain(install),
                self.opponent.is_some(),
            ) && self.ice_threat(ice) > 0
                && fee <= budget
            {
                let normal = allocation
                    .as_ref()
                    .and_then(|plan| plan.layer_after(ice, &increases))
                    .map_or_else(
                        || self.row_bill_after(ice, grip, goal, &held, &increases),
                        |step| step.map(|p| p.bill(ice)),
                    );
                if self.paid_bypass_worth(site, ice, normal, fee, &held) {
                    pay(
                        LayerCost::bypass(fee),
                        &mut budget,
                        &mut held,
                        &mut approach,
                    )?;
                    projected_tags += i64::from(Self::pass_without_decoder(ice));
                    if approach.is_none() {
                        penalty += fee.min(12) * 40;
                    }
                    continue;
                }
            }
            // A bypass above avoids the encounter. Otherwise even a
            // free subroutine break must leave enough cash after entry.
            let via = approach
                .and_then(|a| a.event)
                .or_else(|| self.view.run.as_ref()?.source);
            let toll = pay(
                encounter_tags.enter(self, site, ice, via)?,
                &mut budget,
                &mut held,
                &mut approach,
            )?;
            // Passage also requires a way past any *other* rezzed guard
            // the Corp can force us to encounter with an unbeatable bid.
            if self.level == ARCHITECT
                && budget < 2
                && !ice.suppressed
                && rules(ice)
                    .and_then(|d| d.psi)
                    .is_some_and(|p| p.stakes == trace7_rules::cards::psi::Stakes::ForceEncounter)
                && budget < self.corp_bid_ceiling(corp)
            {
                let target = self.server(site);
                let pool = pool_left(budget, approach, &held);
                if self.view.servers.iter().flat_map(|s| &s.ice).any(|other| {
                    other.uid != ice.uid
                        && other.rezzed
                        && !other.suppressed
                        && self.closed_guard(
                            other,
                            RouteFunds::new(pool.min(budget), (budget - pool).max(0), held.clone()),
                            install,
                        )
                        && !self
                            .bypass_plan(self.rig().chain(install))
                            .pay(self, other, target)
                }) {
                    return None;
                }
            }
            if approach.is_none() {
                penalty += toll * 40;
            }
            if position == 0
                && bankhar
                && self
                    .funded_rows(ice, &held)
                    .is_none_or(|cost| cost.ordinary(&held) > budget)
            {
                // Replacing subroutines leaves encounter obligations intact.
                let hits = ice.subs.len() as i64;
                if grip < hits {
                    return None;
                }
                grip -= hits;
                penalty += 85 * hits;
                continue;
            }
            if self.needs_decoder(site, ice) {
                let price = self
                    .rig()
                    .chain(tool)
                    .filter(|tool| printed(*tool).is_some_and(|c| c.has_subtype("decoder")))
                    .filter_map(|tool| self.tool_bill_after(ice, tool, increases.on(tool)))
                    .min_by_key(|bill| (bill.ordinary(&held), bill.total()))?;
                pay(price, &mut budget, &mut held, &mut approach)?;
                increases.buy(self, price, self.access_scope.current_run());
                continue;
            }
            if Self::pass_without_decoder(ice)
                && !self.rig().chain(tool).any(|p| {
                    printed(p).is_some_and(|c| c.has_subtype("decoder"))
                        && self
                            .tool_bill_after(ice, p, increases.on(p))
                            .is_some_and(|bill| bill.ordinary(&held) <= budget)
                })
            {
                projected_tags += 1;
            }
            let extra_rows = self.project_hq_stop(ice, None);
            let ice = extra_rows.as_ref().unwrap_or(ice);
            let conditional = self.conditional_stop(ice, grip.max(0) as usize, None);
            let ice = conditional.as_ref().unwrap_or(ice);
            let trashes = self.targetless_trashes(ice, tool);
            let ice = trashes.as_ref().unwrap_or(ice);
            if self.level == ARCHITECT && approach.is_some() {
                let active = self.server(site);
                if let Some(inner) = active
                    .ice
                    .iter()
                    .position(|p| p.uid == ice.uid)
                    .and_then(|n| n.checked_sub(1))
                    .map(|n| &active.ice[n])
                    && let Some((_, swap)) = self.shift_past(ice, inner)
                    && self
                        .row_bill_after(ice, grip, goal, &held, &increases)
                        .is_some_and(|bill| bill.ordinary(&held) + swap <= budget)
                {
                    slid = true;
                    pay(
                        LayerCost::bypass(swap),
                        &mut budget,
                        &mut held,
                        &mut approach,
                    )?;
                }
            }
            // Price the same projected face once even if several encounter
            // restrictions inspect it before the normal break forecast.
            let price = OnceCell::new();
            // An empty allocation menu has no affordable limited tool.
            // Its fallback must not spend the run event already played,
            // or a grip card lost on an outer layer.
            let arriving = grip;
            let row_bill = || {
                *price.get_or_init(|| self.row_bill_after(ice, arriving, goal, &held, &increases))
            };
            let row_price = || row_bill().map(|bill| bill.ordinary(&held));
            if (extra_rows.is_some()
                || grants
                    .as_ref()
                    .is_some_and(|p| p.subs.iter().any(|r| r.granted && r.displayed_end)))
                && row_price().is_none_or(|n| n > budget)
            {
                return None;
            }
            if self.level == ARCHITECT && approach.is_some() {
                grip -= passage::encounters::encounter_hit(ice);
                if grip < 0 {
                    return None;
                }
                if self.borrows_stop(ice) && row_price().is_none() {
                    return None;
                }
                if passage::encounters::payment_lock(ice) {
                    // An unbroken payment lock leaves credits in the account
                    // but prevents spending them on an inner layer or steal.
                    if let Some(bill) = row_bill()
                        && pay(bill, &mut budget, &mut held, &mut approach).is_some()
                    {
                        increases.buy(self, bill, self.access_scope.current_run());
                        unbroken = false;
                    } else {
                        budget = 0;
                        held = AbilityFunds::default();
                    }
                    continue;
                }
            }
            let risk = self.ice_threat(ice);
            if risk == 0 {
                // A break that would divert the run is deliberately omitted.
                if let Some(path) = result.as_deref_mut() {
                    path.hq_returns += self.hq_return_capacity(ice);
                }
                continue;
            }
            let allocated = allocation
                .as_ref()
                .and_then(|plan| plan.layer_after(ice, &increases));
            let setup = tool
                .filter(|p| goal.allows(*p))
                .filter(|_| install.is_none() || allocated.is_none())
                .and_then(|payer| {
                    let p = self.breaker_quote_after(
                        payer,
                        ice,
                        self.encounter_strength(ice),
                        self.breaks_needed(ice),
                        increases.on(payer),
                    )?;
                    // Never discard the card we just installed.
                    (self.level != ARCHITECT || install.is_none() || p.grip == 0)
                        .then(|| LayerCost::ability(ice, payer, p))
                });
            let installed = allocated.map_or_else(row_bill, |step| step.map(|q| q.bill(ice)));
            let temporary = budget - pool_left(budget, approach, &held);
            let expense = |bill: LayerCost, bank: i64| {
                let q = bill.estimate(bank - temporary, temporary, &held);
                (q.pool + q.temporary, q.restricted)
            };
            // Keep the chosen source. Equal numerical prices need not
            // spend the same credits, cards or clicks.
            let breaker = setup
                .into_iter()
                .chain(self.encounter_install(ice, &held).map(|(_, bill)| bill))
                .chain(self.stored_break(ice, &held).map(|(_, bill)| bill))
                .map(|bill| (bill, None))
                .chain(installed.map(|bill| (bill, allocated.flatten())))
                .filter(|(bill, _)| bill.eligible(&held))
                .min_by_key(|(bill, _)| expense(*bill, budget))
                .map(|(bill, payment)| (bill, payment, None))
                .or_else(|| {
                    let (bill, route) = emergency
                        .as_ref()?
                        .quote(self, ice, site, &held, &increases)?;
                    Some((bill, None, Some(route)))
                });
            let price = breaker.as_ref().map(|(bill, _, _)| bill.total());
            let funds = self.encounter_funds(ice, site, price);
            if let Some(entry) = &mut approach {
                let lost = funds.entry.min(entry.cash.min(budget).max(0));
                entry.cash -= lost;
                budget -= lost;
                drained += lost;
            }
            let protect = self.protect_rig(site, ice);
            let native = protect
                .map(|fee| (0, fee))
                .or_else(|| self.native_break(ice, self.breaks_needed(ice)));
            let activation = breaker
                .into_iter()
                .chain(
                    native
                        .filter(|(clicks, _)| *clicks == 0)
                        .map(|(_, fee)| (LayerCost::paid().with_pool(fee), None, None)),
                )
                .filter(|(bill, _, _)| expense(*bill, budget).0 <= budget)
                .min_by_key(|(bill, _, _)| expense(*bill, budget));
            // Destroying the ice is not a full break. Pay with ordinary
            // funds and carry any tags into inner encounters. Only price
            // an independent removal on layers the allocator did not see.
            let destruction = activation
                .as_ref()
                .and_then(|(_, payment, _)| {
                    let p = payment.as_ref()?;
                    Some((p.trash?, p.price.credits, p.tags))
                })
                .or_else(|| {
                    if allocated.is_some() || activation.is_some() || risk < 75 || native.is_some()
                    {
                        return None;
                    }
                    let q = self.forecast_removal(ice, budget, &consumed_removals, install)?;
                    consumed_removals.push(q.0);
                    Some(q)
                });
            if let Some((uid, fee, tags)) = destruction {
                if let Some(result) = result.as_deref_mut() {
                    if let Some(plan) = allocation.as_ref().filter(|_| allocated.is_some()) {
                        plan.commit(ice, result);
                    } else {
                        result.spent.push(uid.to_owned());
                    }
                }
                pay(
                    LayerCost::bypass(fee),
                    &mut budget,
                    &mut held,
                    &mut approach,
                )?;
                if tags > 0 && self.tag_stops_run(site) {
                    return None;
                }
                if tags > 0 {
                    projected_tags += tags;
                    let (cash, clicks) = approach
                        .as_ref()
                        .map_or((budget, self.clicks), |a| (a.cash, a.clicks));
                    penalty += if self.level == ARCHITECT {
                        (58. * self.tag_price(cash, clicks, grip, tags)).round() as i64
                    } else {
                        100 * tags
                    };
                }
                continue;
            }
            if let Some(path) = result.as_deref_mut() {
                let returns = self.exposed_hq_returns(
                    self.server(site),
                    ice,
                    activation.as_ref().map(|(bill, _, _)| *bill),
                    || {
                        let cash = pool_left(budget, approach, &held);
                        BreakWallet {
                            cash,
                            temporary: budget - cash,
                            held: held.clone(),
                            increases: increases.clone(),
                            grip,
                            clicks: approach.map_or(self.clicks, |a| a.clicks),
                        }
                    },
                );
                path.hq_returns += returns;
                // Letting the shuffle fire saves the full break, but
                // additional encounter rows still need their own answer.
                if returns > 0 && !ice.subs.iter().any(|r| r.granted && r.unresolved()) {
                    continue;
                }
            }
            if fresh
                && self.level == ARCHITECT
                && install.is_none()
                && !slid
                && !bankhar
                && let Some(entry) = &mut approach
                && let Some((price, _, _)) = activation.as_ref()
                && protect.is_none()
                && native.is_none()
                && let Some(result) = self.subset_layer(
                    self.server(site),
                    ice,
                    BreakWallet {
                        cash: entry.cash.min(budget),
                        temporary: (budget - entry.cash).max(0),
                        held: held.clone(),
                        increases: increases.clone(),
                        grip,
                        clicks: entry.clicks,
                    },
                    *price,
                )
            {
                unbroken = false;
                penalty += result.risk;
                projected_tags += result.tags;
                entry.cash = result.left.cash;
                budget = entry.cash + result.left.temporary;
                held = result.left.held;
                increases = result.left.increases;
                grip = result.left.grip;
                drained += result.loss;
                continue;
            }
            let quote = activation
                .as_ref()
                .map(|(bill, _, _)| expense(*bill, budget).0);
            // Only pay a discard when that particular break is used.
            // Spare cards are still needed to survive damage on the way in.
            let cards = activation
                .as_ref()
                .and_then(|(_, payment, _)| *payment)
                .map_or(0, |p| p.price.grip);
            // Paying a toll fires the row, unlike a break. Keep
            // restricted breaker funds and any unbroken-row triggers.
            if let Some(fee) = tolls::row_tolls(&ice.subs)
                && fee <= budget
                && (quote.is_none_or(|paid| fee < paid || fee == paid && cards > 0)
                    || cards > 0
                        && fresh
                        && activation.as_ref().is_some_and(|(bill, _, _)| {
                            let wallet = BreakWallet {
                                cash: budget - temporary,
                                temporary,
                                held: held.clone(),
                                increases: increases.clone(),
                                grip,
                                clicks: approach.as_ref().map_or(self.clicks, |e| e.clicks),
                            };
                            self.toll_saves_grip(self.server(site), ice, wallet, *bill, cards, fee)
                        }))
            {
                pay(
                    LayerCost::bypass(fee),
                    &mut budget,
                    &mut held,
                    &mut approach,
                )?;
                if approach.is_none() {
                    penalty += 40 * fee;
                }
                // Paying the outer toll releases cards reserved for
                // its break. No activations have consumed counters yet.
                if position == 0 && cards > 0 && self.level == ARCHITECT {
                    planned = allocate(1, grip, budget, &held, &increases, approach);
                    consumed_removals.clear();
                    if let Some(plan) = &planned {
                        consumed_removals.extend(plan.trashes());
                    }
                    emergency = self.reactive_route(install, planned.as_ref());
                }
                continue;
            }
            if self.level == ARCHITECT
                && quote.is_none()
                && let Some(trace) = traces
                    .get_or_insert_with(|| trace_passage::TraceBudget::new(self, self.server(site)))
                    .as_mut()
                && let Some(price) = trace.pay(ice).or_else(|| {
                    // Buy off a fixed trace only when this preserves
                    // necessary clicks for an affordable inner crossing.
                    let (cost, _) = native.filter(|(n, _)| *n > 0)?;
                    let left = approach.as_ref()?.clicks;
                    let mut trial = *trace;
                    let price = trial.pay_damage_trace(ice)?;
                    if !self.needs_inner_clicks(
                        self.server(site),
                        ice,
                        cost,
                        budget - price,
                        left,
                        grip,
                    ) {
                        return None;
                    }
                    *trace = trial;
                    Some(price)
                })
            {
                pay(
                    LayerCost::bypass(price),
                    &mut budget,
                    &mut held,
                    &mut approach,
                )?;
                continue;
            }
            // Only an unresolved instruction can change our breach. All
            // bypasses and removals above have already left this layer.
            if self.level == ARCHITECT && activation.is_none() {
                use trace_passage::BreachChange;
                match trace_passage::breach_change(ice, site) {
                    Some((_, BreachChange::OutsideArchives)) => {
                        if let Some(result) = result.as_deref_mut() {
                            result.outside_archives = Some(position);
                        }
                        return None;
                    }
                    Some((_, BreachChange::Reduce { base, count })) => {
                        if let Some(result) = result.as_deref_mut()
                            && let Some(trace) = traces.get_or_insert_with(|| {
                                trace_passage::TraceBudget::new(self, self.server(site))
                            })
                        {
                            if let Some(price) = trace.defend_access(base, budget) {
                                pay(
                                    LayerCost::bypass(price),
                                    &mut budget,
                                    &mut held,
                                    &mut approach,
                                )?;
                            } else {
                                result.access_penalty += count;
                            }
                        }
                    }
                    _ => {}
                }
            }
            if let Some(entry) = &mut approach {
                if protect.is_some() && quote.is_none() {
                    return None;
                }
                let tag = routes::tag_passage(ice, &self.view.runner);
                if tag.is_some() {
                    if let Some(trace7_rules::observation::row::EncounterTag::Cost(n)) =
                        ice.encounter_tag()
                    {
                        projected_tags += i64::from(n);
                    }
                    penalty += 100;
                }
                if let Some(clear) = tag.filter(|clear| quote.is_none_or(|p| p > *clear)) {
                    // Recovery happens after the run. Inner ice still sees
                    // the tags from both the encounter and unresolved rows.
                    use trace7_rules::observation::row::Passage;
                    for row in ice.subs.iter().filter(|r| r.unresolved()) {
                        projected_tags += match row.passage {
                            Passage::Tags(n) => i64::from(n),
                            Passage::TagUnlessPay { tags, .. } => i64::from(tags),
                            _ => 0,
                        };
                    }
                    if clear <= budget {
                        budget -= clear;
                    } else {
                        // The replacement cost of clearing a tag is not an
                        // entry fee. The Runner can take the unbroken rows
                        // instead. Price that risk as openIce does.
                        let rows = ice.subs.iter().filter(|s| !s.broken && !s.fired).count();
                        penalty += 50 * rows as i64 + 180;
                    }
                } else if let Some(loss) = entry
                    .loss(ice, budget)
                    .filter(|loss| quote.is_none_or(|price| *loss < price))
                {
                    entry.cash -= loss;
                    drained += loss;
                    budget -= loss;
                } else if let Some((bill, payment, bought)) = activation {
                    unbroken = false;
                    if let Some(payment) = payment {
                        if let (Some(result), Some(plan)) = (result.as_deref_mut(), &allocation) {
                            plan.commit(ice, result);
                        }
                        entry.clicks -= payment.clicks;
                        if entry.clicks < 0 {
                            return None;
                        }
                        paid_clicks += payment.clicks;
                    }
                    grip -= cards;
                    if grip < 0 {
                        return None;
                    }
                    let mut pool = entry.cash.min(budget).max(0);
                    let mut temporary = budget - pool;
                    bill.pay_from(&mut pool, &mut temporary, &mut held)?;
                    increases.buy(self, bill, self.access_scope.current_run());
                    if let Some(route) = bought {
                        emergency = Some(route);
                    }
                    budget = pool + temporary;
                    if budget < entry.cash && funds.between > pool {
                        return None;
                    }
                    let lost = (funds.after + funds.between).min(pool);
                    budget += funds.gain - lost;
                    entry.cash = pool + funds.gain - lost;
                    drained += lost - funds.gain;
                } else if let Some((clicks, _)) = native
                    && clicks > 0
                    && clicks <= entry.clicks
                    && self.unbroken_damage(ice) > 0
                {
                    unbroken = false;
                    // Spending the full click cost also prevents the hit.
                    // Do not charge the grip a second time for broken rows.
                    paid_clicks += clicks;
                    entry.clicks -= clicks;
                } else {
                    penalty += 10
                        * entry.unbroken(
                            self,
                            ice,
                            grip,
                            price,
                            &mut discard_stop,
                            &mut paid_clicks,
                        )?;
                    let lost = funds.unbroken.min(entry.cash.min(budget).max(0));
                    entry.cash -= lost;
                    budget -= lost;
                    drained += lost;
                    grip -= self.unbroken_damage(ice);
                    if grip < 0 {
                        return None;
                    }
                }
                continue;
            }
            if let Some((bill, _, bought)) = activation {
                unbroken = false;
                grip -= cards;
                if grip < 0 {
                    return None;
                }
                let paid = pay(bill, &mut budget, &mut held, &mut approach)?;
                increases.buy(self, bill, self.access_scope.current_run());
                if let Some(route) = bought {
                    emergency = Some(route);
                }
                penalty += paid.min(12) * 40;
            } else {
                let damage = self.unbroken_damage(ice);
                grip -= damage;
                if grip < 0 || risk >= 75 {
                    return None;
                }
                penalty += if self.level == APPRENTICE { 5 } else { 10 } * risk;
                if damage > 0 && grip == 0 {
                    penalty += 250;
                }
            }
        }
        if let Some(entry) = &mut approach {
            let target = self.server(self.redirected(site, entry.event).map_or(site, |s| s.id()));
            for (price, clicks) in site_tolls(target) {
                // Ice may have consumed the clicks needed to pass the toll.
                // Keep enough permanent credits for a known steal, but spend
                // expiring run money when it would preserve scarce clicks.
                let cash = entry.cash.min(budget);
                let hosted = budget - cash;
                if self.pay_approach_toll(target, price, clicks, entry.clicks, cash, hosted) {
                    let mut temporary = hosted;
                    entry.cash = cash;
                    LayerCost::bypass(price).pay_from(
                        &mut entry.cash,
                        &mut temporary,
                        &mut held,
                    )?;
                    budget = entry.cash + temporary;
                } else {
                    entry.clicks -= clicks;
                    penalty += 150;
                }
            }
        }
        let destination = approach
            .and_then(|a| a.event)
            .and_then(|id| self.alternate(id))
            .filter(|p| p.entry.id() == site)
            .map_or(site, |p| p.success.id());
        if self.arrival_succeeds(destination) {
            let hit = self.success_hit(self.server(destination));
            if hit > grip && !self.flatline_blocked() {
                return None;
            }
            grip = (grip - hit).max(0);
            penalty += 100 * hit;
        }
        if let Some(result) = result {
            result.tags = projected_tags - self.view.runner.tags;
            if emergency.is_some()
                || held.total() < program
                || approach.and_then(|a| a.setup.charge).is_some()
            {
                result.counters.payment = Some(held.spent());
            }
            if let Some(route) = emergency {
                if let Some(tool) = route.commit(&mut result.spent) {
                    result.installed = Some(tool);
                }
            }
        }
        let traces = traces.flatten();
        if thin_grip > 0 {
            penalty += self.hidden_grip_cost(
                thin_grip,
                self.server(site),
                approach.and_then(|e| e.event),
                outer_grip,
            );
        }
        if paid_clicks > 0 {
            let cash = approach.map_or(0, |a| a.cash.min(budget));
            penalty += (120. * self.break_click_price(cash, paid_clicks)).round() as i64;
        }
        Some(Approach {
            unbroken,
            corp_credits: traces.map_or(corp, |t| t.pool(corp)) + encounter_income,
            risk: penalty,
            anonymous,
            discard_stop,
            clicks: approach.map_or(0, |a| {
                (a.clicks - traces.map_or(0, |t| t.lost_clicks)).max(0)
            }),
            credits: budget,
            program_spent: program - held.total(),
            run_stealth: held.ordinary_stealth(),
            drained,
            grip,
            pending_install: approach.is_some_and(|e| e.pending_install),
        })
    }

    pub(super) fn run(&self, name: &str, fee: i64) -> i64 {
        // In an event's second menu the credit and click were already paid.
        let via = self.memory.runs.pending_source(self.view);
        let plan = self.view.pending_run.as_ref();
        // A basic run still needs its click. A second destination menu
        // follows payment and must use the remaining budget as-is.
        let clicks = i64::from(self.view.phase == "action");
        self.route(name, via, fee, clicks, plan, Launch::Now)
    }

    pub(super) fn offered_route(&self, selected: &Offer, name: &str) -> i64 {
        route_rank(self.offered_route_cents(selected, name))
    }

    fn offered_route_cents(&self, selected: &Offer, name: &str) -> i64 {
        self.prepared_offer(selected, name, 0, Launch::Now)
    }

    fn prepared_offer(
        &self,
        selected: &Offer,
        name: &str,
        setup_clicks: i64,
        launch: Launch<'_>,
    ) -> i64 {
        self.quote_offer(selected, name, setup_clicks, launch, None)
    }

    fn quote_offer(
        &self,
        selected: &Offer,
        name: &str,
        setup_clicks: i64,
        launch: Launch<'_>,
        result: Option<&mut Option<alternatives::Arrival>>,
    ) -> i64 {
        let opening = selected.run_start();
        if self.clicks <= selected.click_cost + setup_clicks
            && opening.is_some_and(|step| step.takes_tag())
            && self.memory.knowledge.tag_plan(self.opponent)
            && !(self.level == ARCHITECT
                && selected
                    .id
                    .and_then(|id| self.alternate(id))
                    .is_some_and(|r| r.takes_tag))
        {
            return 0;
        }
        let fee = cost(selected);
        let quote = |seat: &Seat<'_>, out: Option<&mut Option<alternatives::Arrival>>| {
            seat.quote_route(
                name,
                selected.id,
                fee,
                runs::entry_clicks(selected) + setup_clicks,
                opening.map(|step| step.run),
                launch,
                out,
            )
        };
        // A mandatory tag can pay for a connection before the run
        // starts. If the live purchase widens this very breach, quote
        // its real quota, remaining grip and bank instead of a setup bid.
        if self.level == ARCHITECT
            && self.opponent.is_some()
            && self.view.phase == "action"
            && matches!(launch, Launch::Now)
            && self.projected_install.is_none()
            && selected.kind == OfferKind::Ability
            && opening.is_some_and(|step| step.takes_tag())
            && selected.id.and_then(|id| self.alternate(id)).is_some()
            && let Some((tool, purchase, grip)) = self.first_tag_purchase(
                self.credits - fee,
                self.clicks - runs::entry_clicks(selected),
                self.hand.len() as i64,
            )
            && rules(tool).is_some_and(|d| {
                d.tagged_central_access().is_some()
                    && !d.has_play_restrictions()
                    && d.pay_extra.is_empty()
            })
        {
            let mut before = self.balances();
            before.cash -= purchase.price;
            before.grip = grip;
            return self.with_payment(&purchase.paid, |seat| {
                seat.with_rig(before, &[&tool.uid], Some(tool), |next| {
                    let mut after = None;
                    let score = quote(next, result.as_ref().map(|_| &mut after));
                    if let Some(out) = result
                        && let Some(mut visit) = after
                    {
                        visit.spent.push(tool.uid.clone());
                        visit
                            .counters
                            .payment
                            .get_or_insert_default()
                            .extend(&purchase.paid);
                        if visit.installed.is_none() {
                            visit.installed = Some(Box::new(tool.clone()));
                        }
                        *out = Some(visit);
                    }
                    score
                })
            });
        }
        quote(self, result)
    }

    fn route(
        &self,
        name: &str,
        via: Option<PrintId>,
        fee: i64,
        clicks: i64,
        plan: Option<&trace7_rules::cards::Run>,
        launch: Launch<'_>,
    ) -> i64 {
        let price = self.route_cents(name, via, fee, clicks, plan, launch);
        route_rank(price)
    }

    fn route_cents(
        &self,
        name: &str,
        via: Option<PrintId>,
        fee: i64,
        clicks: i64,
        plan: Option<&trace7_rules::cards::Run>,
        launch: Launch<'_>,
    ) -> i64 {
        self.quote_route(name, via, fee, clicks, plan, launch, None)
    }

    fn quote_route(
        &self,
        name: &str,
        via: Option<PrintId>,
        fee: i64,
        clicks: i64,
        plan: Option<&trace7_rules::cards::Run>,
        mut launch: Launch<'_>,
        result: Option<&mut Option<alternatives::Arrival>>,
    ) -> i64 {
        // The setup click has already paid the pool portion in Step::income.
        // Settle its sponsors before quoting the event, run or any redirects.
        if let Launch::Prepared(step) | Launch::Clear { step, .. } = &mut launch
            && let Some(charge) = step.charge.take()
        {
            let (_, paid) = self.install_payment(charge.print, charge.due, None);
            let mut visit = None;
            let score = self.with_payment(&paid, |s| {
                s.quote_route(
                    name,
                    via,
                    fee,
                    clicks,
                    plan,
                    launch,
                    result.as_ref().map(|_| &mut visit),
                )
            });
            if let (Some(out), Some(mut arrival)) = (result, visit) {
                arrival
                    .counters
                    .payment
                    .get_or_insert_default()
                    .extend(&paid);
                *out = Some(arrival);
            }
            return score;
        }
        // Only breakers are disabled by this run instruction. Keep
        // other installed programs and their access bonuses available.
        if via.is_some_and(|id| {
            trace7_rules::cards::effects(id, trace7_rules::Event::OwnRunStarted)
                .any(|e| matches!(e, Effect::DisablePrograms))
        }) {
            let disabled: Vec<_> = self
                .rig()
                .filter(|p| {
                    printed(p).is_some_and(|c| c.kind == Kind::Program)
                        && rules(p).is_some_and(|d| d.breaker.is_some())
                })
                .map(|p| p.uid.as_str())
                .collect();
            if !disabled.is_empty() {
                return self.with_rig(self.balances(), &disabled, None, |next| {
                    next.quote_route(name, via, fee, clicks, plan, launch, result)
                });
            }
        }
        self.with_access_scope(AccessScope::NextRun(via), |attack| {
            attack.quote_destination(name, via, fee, clicks, plan, launch, None, result)
        })
    }

    fn quote_destination(
        &self,
        origin: &str,
        via: Option<PrintId>,
        launch_fee: i64,
        launch_clicks: i64,
        instruction: Option<&trace7_rules::cards::Run>,
        launch: Launch<'_>,
        outside_archives: Option<usize>,
        result: Option<&mut Option<alternatives::Arrival>>,
    ) -> i64 {
        let name = if outside_archives.is_some() {
            "archives"
        } else {
            origin
        };
        let entry_site = self.server(origin);
        let (fee, clicks, plan) = (launch_fee, launch_clicks, instruction);
        // The event still paid for the launch and supplied its run
        // credits. A success tied to another central pays no reward.
        let applies = outside_archives.is_none()
            || plan.is_none_or(|p| {
                use trace7_rules::cards::Target;
                match p.target {
                    Target::Hq | Target::Rd | Target::HqOrRd => false,
                    Target::UnrunCentral => self.memory.runs.visits(name) == 0,
                    _ => true,
                }
            });
        // Pay and traverse the entry server. A changed success target
        // uses that root's reactions, a replacement breach does not.
        let alternate = via
            .and_then(|id| self.alternate(id))
            .filter(|a| a.entry.id() == name);
        let breach = self.server(alternate.map_or(name, |a| a.breach.id()));
        let success_site = alternate.map_or(name, |a| a.success.id());
        let succeeds = self.arrival_succeeds(success_site);
        let success_source = via.filter(|_| succeeds && applies);
        let priced_plan = plan.copied().map(|mut p| {
            if let Some(a) = alternate
                && a.bonus > 0
            {
                p.extra_access = Access::Extra(a.bonus);
            }
            // A neutral breach still spends temporary credits and applies
            // static access bonuses, but cannot trigger rewards for success.
            if !succeeds {
                p.gain_after_success = 0;
            }
            if !succeeds || !applies {
                p.take_on_success = 0;
                p.draw_on_success = 0;
                p.extra_access = if applies {
                    p.extra_access.on_arrival(succeeds)
                } else {
                    Access::None
                };
            }
            p
        });
        let plan = priced_plan.as_ref();
        let access = plan.map_or(Access::None, |p| p.extra_access);
        let clear = matches!(launch, Launch::Clear { .. });
        let setup = match launch {
            Launch::Prepared(step) | Launch::Clear { step, .. } => step,
            Launch::Now | Launch::FromHeap { .. } => preparation::Step::default(),
            Launch::AfterCredits(n) => preparation::Step {
                income: n,
                ..Default::default()
            },
        };
        // The destination menu follows payment, but precedes run
        // creation. Temporary credits still fund the approach.
        let reserve = via.and_then(|id| self.paid_run_reserve(id));
        let funds = plan.map_or(0, |p| i64::from(p.credits)) + reserve.unwrap_or(0);
        let tax = plan.map_or(0, |p| i64::from(p.rez_tax));
        let target = self.server(name);
        if self.level == ARCHITECT
            && self.view.run.is_none()
            && self.view.heist.is_none()
            && self.view.mission.is_none()
            && plan.is_none_or(|p| !p.suppress_root && p.gain_after == 0)
            && self.can_vacate(target)
            && routes::gain_on(via, trace7_rules::Event::OwnRunEnded) == 0
        {
            return 0;
        }
        if self.practice
            && self
                .memory
                .runs
                .repeats_stop(self.view, target, via, clicks)
        {
            return 0;
        }
        // The Corp can withdraw a lone prize on success. Price the
        // root that actually remains, using the arrival bank, grip
        // and removal tools. A second attack on R&D is a fresh choice.
        let escaped =
            if success_site == breach.id && succeeds && plan.is_none_or(|p| !p.suppress_root) {
                self.after_withdrawal(breach)
            } else {
                None
            };
        let defended = breach;
        let breach = escaped.as_ref().unwrap_or(breach);
        let forecast = if escaped.is_none()
            && self.opponent.is_some()
            && !matches!(name, "hq" | "rd" | "archives")
        {
            self.remote_forecast_at(target, self.credits + setup.income)
        } else {
            None
        };
        let recharge = self.first_run_charge(origin);
        let cross_access = self.replaces_with_remote_access(success_source);
        // All launchers supply the gross event price in the action
        // phase. Later target and confirmation prompts follow payment.
        let (event_spend, shared) = if self.view.phase == "action"
            && let Some(id) = via
        {
            let bill = match launch {
                Launch::FromHeap { purchase } => fee - purchase.unwrap_or_default(),
                _ => fee,
            };
            let debit = self.event_payment(id, bill);
            (bill - debit.pool, debit.shared)
        } else {
            (0, 0)
        };
        let fee = fee - event_spend;
        let (fee, extra, due) = match via {
            Some(id) if self.view.phase == "action" => {
                let (entry, extra) = runs::card_fees(self.view, entry_site, id, true);
                (fee + entry, extra, entry)
            }
            _ if self.view.pending_run.is_some() => {
                // The source has been paid; the initiation toll has
                // not. A destination or confirmation can carry no
                // action price even when the server charges a fee.
                let (entry, extra) = runs::entry_fees(self.view, entry_site, true, false);
                (fee.max(entry), extra, entry)
            }
            Some(_) => (fee, 0, 0),
            None => {
                let (entry, _) = runs::entry_fees(self.view, entry_site, true, true);
                (fee.max(entry), 0, entry)
            }
        };
        let (opening_cash, opening_draw) = if self.level == ARCHITECT && self.view.run.is_none() {
            self.mature_run_banks()
                .fold((0, 0), |(c, n), (_, gain, draw)| (c + gain, n + draw))
        } else {
            (0, 0)
        };
        if (due > 0 || opening_cash > 0) && self.credits + setup.income < fee {
            return -1000;
        }
        let cash = self.credits + setup.income - fee + recharge + opening_cash;
        let opening_draw = opening_draw.min(
            self.view
                .runner
                .deck
                .min(self.view.runner.draw_limit.map_or(i64::MAX, |n| n as i64))
                .saturating_sub(setup.draw)
                .max(0),
        );
        let setup = preparation::Step {
            draw: setup.draw + opening_draw,
            ..setup
        };
        let refund = self.memory.runs.event_refund(self.view, via);
        let clicks = clicks + extra - refund;
        if extra > 0 && clicks > self.clicks {
            return -1000;
        }
        let toll = self.server_tolls(name, cash, self.clicks - clicks);
        let cash = cash - toll.credits;
        let clicks = clicks + toll.clicks;
        let raid = self.raid_run(target, via, access, cash, self.clicks - clicks);
        let ordinary = self.runner_accounts(target).ordinary - shared;
        let budget = cash + self.view.corp.bad_pub + funds + raid.temporary + ordinary;
        let event = self.view.phase == "action"
            && !matches!(launch, Launch::FromHeap { purchase: None })
            && via.is_some_and(|id| id.card().kind == Kind::Event);
        // Forecasts can ask about a hypothetical event with an empty grip.
        // Never treat a zero-damage entrance as lethal.
        let grip = (self.hand.len() as i64 + setup.draw
            - i64::from(setup.used.is_some())
            - i64::from(setup.install.is_some())
            - i64::from(event))
        .max(0);
        let additional = if event {
            via.and_then(definition)
                .map_or(0, |d| d.additional_grip_cost() as i64)
        } else {
            0
        };
        let grip = grip
            - additional
            - setup
                .install
                .and_then(Visible::print)
                .map_or(0, |id| self.install_damage(id));
        if grip < 0 {
            return -1000;
        }
        if self.damage_at_success(success_site, grip) || self.entry_damage(target) > grip {
            return -1000;
        }
        let pressure = self.root_priority(target, budget, grip);
        if pressure < 0 {
            return -1000;
        }
        if self.level == ARCHITECT
            && self.opponent.is_some()
            && via.is_none()
            && !clear
            && (self.forced_loss(
                target,
                target.ice.len(),
                cash,
                budget - cash - ordinary,
                grip,
            ) || self.exhausts_grip(target, budget, grip))
        {
            return -1000;
        }
        let forecast_access = self.practice
            || self.finale()
            || self.level == ARCHITECT
                && self.view.mission.is_none()
                && self.view.heist.is_none()
                && !matches!(name, "rd" | "hq" | "archives");
        let entry = forecast_access.then_some(routes::Entry {
            // The grip debit belongs to the play. The source's
            // redirect, changed ice face and bypass also apply when
            // choosing a destination after payment or from the heap.
            event: via,
            clicks: self.clicks - clicks,
            cash,
            setup,
            pending_install: false,
        });
        // An outside redirect ends this encounter without passing its
        // ice. Cross the outer prefix and the new server's ice with one
        // budget, one allocation of counters and one paid launch.
        let redirected;
        let layers = if let Some(crossed) = outside_archives {
            redirected = target
                .ice
                .iter()
                .chain(&entry_site.ice[entry_site.ice.len() - crossed..])
                .cloned()
                .collect::<Vec<_>>();
            &redirected[..]
        } else if clear {
            &[][..]
        } else {
            &target.ice[..]
        };
        let now = matches!(launch, Launch::Now | Launch::FromHeap { .. });
        let bypass = via
            .filter(|_| now && outside_archives.is_none())
            .and_then(|id| self.bypass_arrival(target, id));
        let bypassed = bypass.is_some();
        // Quote passage with access first. A second quote may use a
        // breaker that locks access, but only for a separate objective.
        let mut without_access = false;
        let removal = via
            .and_then(definition)
            .and_then(|d| d.run_notes.first_matching_break)
            .is_some_and(|class| layers.iter().any(|p| removable_match(p, class)));
        let optional_drain = drain::Drain::from_source(via.filter(|_| applies));
        let mut traversal = (result.is_some()
            || optional_drain.is_some()
            || self.level == ARCHITECT
                && layers.iter().any(|ice| {
                    trace_passage::affects_breach(ice) || self.hq_return_capacity(ice) > 0
                }))
        .then(alternatives::Traversal::default);
        let Some(mut after) = bypass
            .map(|(arrival, returns)| {
                if let Some(path) = traversal.as_mut() {
                    path.hq_returns = returns;
                }
                arrival
            })
            .or_else(|| {
                let goal = if entry.is_some() {
                    BreakGoal::Access
                } else {
                    BreakGoal::Pass
                };
                self.approach_from(
                    name,
                    layers.iter(),
                    budget,
                    grip,
                    tax,
                    entry,
                    None,
                    goal,
                    traversal.as_mut(),
                )
            })
            .or_else(|| {
                if entry.is_none()
                    || !self
                        .rig()
                        .chain(setup.install)
                        .any(|p| !BreakGoal::Access.allows(p))
                    || !(removal || self.independent_run_reward(success_site, via, plan))
                {
                    return None;
                }
                without_access = true;
                self.approach_from(
                    name,
                    layers.iter(),
                    budget,
                    grip,
                    tax,
                    entry,
                    None,
                    BreakGoal::Pass,
                    traversal.as_mut(),
                )
            })
        else {
            if let Some(crossed) = traversal.as_ref().and_then(|t| t.outside_archives) {
                return self.quote_destination(
                    origin,
                    via,
                    launch_fee,
                    launch_clicks,
                    instruction,
                    launch,
                    Some(crossed),
                    result,
                );
            }
            if self.level == ARCHITECT
                && let Some(entry) = entry
            {
                return self
                    .stopped_receipt(target, entry, budget, grip, fee + toll.credits, result)
                    .unwrap_or(0);
            }
            return 0;
        };
        let via = via.filter(|_| applies);
        // A root can deny success after the last ice but before any
        // income from success. An earlier toll may have spent the bid.
        if self.level == ARCHITECT
            && after.credits < 2
            && after.credits < self.corp_bid_ceiling(after.corp_credits)
            && target.root_contents().any(|p| {
                p.rezzed_text()
                    .and_then(|d| d.psi)
                    .is_some_and(|terms| terms.stakes == trace7_rules::cards::psi::Stakes::EndRun)
            })
        {
            return 0;
        }
        // This forecast assumes passage. Credit each physical host once;
        // the repeated-run ledger also tracks when a tool returns to grip.
        let passed_clicks: i64 = layers
            .iter()
            .flat_map(|ice| &ice.hosted)
            .filter(|tool| !tool.suppressed)
            .filter_map(|tool| rules(tool).and_then(passage::click_refund))
            .map(|(gain, _)| gain)
            .sum();
        // The Corp can decline the draw, return a card and shuffle.
        // Forecast only the breach against these piles. The live seat
        // keeps its reads until the Corp actually makes that choice.
        let returns = traversal.as_ref().map_or(0, |path| path.hq_returns);
        let returned = returns.min(self.view.corp.hand_size);
        let piles = (returns > 0 && matches!(breach.id.as_str(), "hq" | "rd")).then(|| {
            let mut view = self.view.clone();
            view.corp.hand_size -= returned;
            view.corp.deck += returned as i64;
            let mut memory = self.memory.clone();
            memory.knowledge.project_hq_returns(returned);
            (view, memory)
        });
        let projected = piles.as_ref().map(|(view, memory)| Seat {
            view,
            memory,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        });
        let at_breach = projected.as_ref().unwrap_or(self);
        let covered =
            at_breach.can_cover_rd(breach, entry.is_some_and(|e| e.clicks > after.clicks));
        let repayment = if succeeds && !bypassed {
            entry.map_or(0, |e| {
                self.click_repayment((e.clicks - after.clicks).max(0))
            })
        } else {
            0
        };
        after.clicks += passed_clicks;
        if self.view.run.is_none() && !self.view.corp.scored.is_empty() {
            let hit = self.scored_run_hit();
            if hit > after.grip && !self.flatline_blocked() {
                return -1000;
            }
            after.grip = (after.grip - hit).max(0);
        }
        if let Launch::Clear { bank, .. } = launch {
            after.corp_credits = bank;
        }
        let swing = if succeeds {
            self.success_swing(success_site, success_source, after.corp_credits)
        } else {
            drain::Swing::default()
        };
        let bank_before = after.corp_credits;
        after.corp_credits -= swing.lost;
        let mut denial = self.denial_value(bank_before, after.corp_credits);
        // Replacing a mandatory draw buys the Corp another turn. Trading
        // that draw for one recoverable credit is not lasting denial.
        // Keep extra drain and any concrete delay to scoring.
        if breach.id == "hq" && at_breach.view.corp.hand_size == 0 {
            denial -= drain::credit_value(swing.lost.min(returned as i64));
        }
        if swing.tags > 0 {
            denial -= (100.
                * self.tag_price(
                    after.credits + swing.gained,
                    after.clicks,
                    after.grip,
                    swing.tags,
                ))
            .round() as i64;
        }
        let (first_draw, first_cash) = if succeeds {
            self.first_success_bonus()
        } else {
            (0, 0)
        };
        let draw_value = if self.level == ARCHITECT && self.view.heist.is_none() {
            120 * self.useful_draws(first_draw, after.grip, after.clicks, setup.draw)
        } else {
            0
        };
        let (ongoing, identity) = if succeeds {
            (
                self.successful_run_income(success_site),
                self.identity_income(success_site),
            )
        } else {
            (0, 0)
        };
        let passed = outside_archives.unwrap_or(0) + target.ice.len();
        let success = if succeeds {
            swing.gained
                + ongoing
                + first_cash
                + identity
                + self.designated_income(success_site)
                + raid.income
                + routes::success_income_at(via, passed)
                + plan.map_or(0, |p| i64::from(p.take_on_success))
        } else {
            0
        };
        // If even the free trace beats our link and arrival bank, the
        // only card we can reach is the source. Funding a trash or
        // bringing a legal removal tool reopens the two-run line.
        if forecast_access && succeeds && success_site == breach.id {
            let bank = after.credits + success;
            if let Some((defense, base)) = access_trace::guard(breach)
                && bank + self.view.runner.link + self.trace_accounts() < base
            {
                let funds = access::Funding {
                    cash: bank,
                    cards: after.grip + self.access_cover(success_site, setup.draw),
                    ..Default::default()
                };
                without_access |= self.purchase(defense, true, true, funds).is_none()
                    && self.tool_trash(defense, funds).is_none();
            }
        }
        let success_only = |after: &Approach, denial: i64| {
            // A central sweep, income and removing ice survive an
            // access lock. An agenda or installed asset does not.
            let objective =
                if removal || self.success_payoff_after(success_site, after.clicks + repayment) {
                    800
                } else {
                    0
                };
            let payout = success
                + self.breach_reward(success_site).unwrap_or(0)
                + plan.map_or(0, |p| i64::from(p.gain_after_success));
            let spent = fee + (cash - after.credits).max(0);
            objective + denial + draw_value + 100 * (payout - spent) - after.risk
        };
        if without_access && !self.replaces_access(via) {
            return success_only(&after, denial);
        }
        // Redirects can change which hosted accounts pay for the breach.
        let spent = (budget - after.credits).max(0);
        if breach.id != target.id {
            let remaining = (ordinary - spent).max(0);
            after.credits +=
                (self.runner_accounts(breach).ordinary - shared - spent).max(0) - remaining;
        }
        // Keep independent rewards for success when a pass effect
        // prevents buying or stealing any of the accessed cards.
        if forecast_access
            && layers
                .iter()
                .any(|p| p.rezzed && Self::pass_reserve(p) > after.clicks.max(0))
        {
            let finish = plan.map_or(0, |p| {
                i64::from(p.gain_after) + i64::from(p.gain_after_success)
            });
            let payout = success + finish + routes::gain_on(via, trace7_rules::Event::OwnRunEnded);
            let objective = if succeeds {
                self.run_objective(target, via, funds, fee, refund)
            } else {
                0
            };
            return objective
                + denial
                + draw_value
                + 100 * (payout - spent - fee - toll.clicks - toll.credits)
                - after.risk;
        }
        if self.level == ARCHITECT
            && self.view.phase == "action"
            && self.projected_install.is_none()
            && alternate.is_some_and(|a| a.takes_tag)
            && self.view.runner.tags == 0
            && after.grip > 0
        {
            // A purchase at launch cannot use the breach proceeds.
            // Credit only a free installation, leaving the same bank
            // for the approach and the steal. Its value is incremental
            // to installing it ourselves, capped at a saved click and
            // discount. Never add its potential accesses a second time.
            let saved = self.first_tag_install_bid(0, after.clicks, after.grip);
            if saved > 0 {
                let cost = self.tag_price((cash - spent).max(0), after.clicks, after.grip - 1, 1);
                denial += ((10 * saved).min(300) - (100. * cost).round() as i64).max(0);
            }
        }
        let bank = after.credits + success;
        // A payment from the rig before breach can already widen this
        // attack. Pool losses and temporary run money are not payments
        // from installed sources. Use the approach, not the redirect's bank.
        let charge = |spent: i64, path: &Approach| {
            event_spend > 0
                || (path.program_spent > 0
                    || ordinary > 0
                        && spent
                            > path.drained.max(0) + self.view.corp.bad_pub + funds + raid.temporary)
                    && !Self::outside_spend_risk(target)
        };
        let (quota, left, premium) = if forecast_access
            && self.level == ARCHITECT
            && matches!(breach.id.as_str(), "hq" | "rd")
        {
            at_breach.price_arrival(
                breach,
                access,
                via,
                bank,
                spent,
                &after,
                charge(spent, &after),
            )
        } else {
            (access, bank, 0)
        };
        let penalty = traversal.as_ref().map_or(0, |t| t.access_penalty);
        let quota = if penalty > 0
            && !self.replaces_access(via)
            && self.breach_reward(&breach.id).is_none()
        {
            let Some(reduced) = at_breach.reduced_breach(breach, quota, via, penalty) else {
                return success_only(&after, denial);
            };
            reduced
        } else {
            quota.into()
        };
        let quota = if covered
            && quota.source != Access::Bottom
            && !self.replaces_access(via)
            && self.breach_reward(&breach.id).is_none()
        {
            let shifted = self.below_cover(quota, via);
            let count = shifted.limit.min(self.view.corp.deck) as usize;
            if breach.root_slots().is_empty()
                && self
                    .memory
                    .knowledge
                    .prefix()
                    .take(count)
                    .filter(|id| id.card().kind != Kind::Agenda)
                    .count()
                    == count
            {
                return success_only(&after, denial);
            }
            shifted
        } else {
            quota
        };
        let prize = if forecast_access && self.level != APPRENTICE {
            at_breach.known_rd_points(breach, quota, via, left, after.clicks, after.grip)
        } else {
            None
        };
        if self.level == ARCHITECT
            && self.view.run.is_none()
            && alternate.is_some_and(|r| r.takes_tag)
            && self.memory.knowledge.tag_plan(self.opponent)
            && after.clicks + repayment == 0
        {
            // Price the breach first. No Corp turn follows a final
            // steal. Otherwise a commitment on the last click gives
            // up the option to clear, even after a free crossing.
            if !prize.is_some_and(|points| near_win(&self.view.runner, points)) {
                return 0;
            }
        }
        // Suppress only the known agenda reward. Replacements, root
        // removals and independent run income can still pay out.
        let rd_unpayable = forecast_access
            && self.level == ARCHITECT
            && prize.is_none()
            && (quota.source != access
                || quota.limit != i64::MAX
                || via.is_none() && self.memory.runs.fresh_rd() == Some(false))
            && self.view.heist.is_none()
            && self.view.mission.is_none();
        // The approach can be open even when the server we breach is
        // protected, for example after redirecting a successful run.
        let pool = after.pool_left(cash) + success;
        let timely = clear
            || !matches!(breach.id.as_str(), "rd" | "hq")
            || self.opportune_breach(target, self.access_width(breach.id == "rd", quota, via))
            // A visible defense can be just as cheap as an open lane.
            // Check the bank and options left by the actual crossing.
            || self.level==ARCHITECT
                && after.grip>=grip && after.risk==0
                && layers.iter().all(|p|p.rezzed)
                && (pool>=self.credits || pool>=self.cash_reserve()
                    && self.funded_followup(self.credits,self.credits-pool,after.grip,after.clicks)==0.);

        let arrival = access::Funding {
            cash: pool.min(left),
            temporary: (left - pool).max(0),
            cards: after.grip,
            ..Default::default()
        };
        let (sample, hq_denial) = if self.level == ARCHITECT
            && forecast_access
            && self.breach_reward(&breach.id).is_none()
            && success_source
                .and_then(definition)
                .is_none_or(|d| d.run_notes.instead.is_none())
        {
            let funds = access::Funding {
                cards: arrival.cards + self.access_cover(success_site, setup.draw),
                ..arrival
            };
            let sample = at_breach.central_sample(breach, quota, via, funds, after.clicks);
            let denial = at_breach.hq_denial(breach, quota, via, funds, after.clicks, sample);
            (sample, denial)
        } else {
            (None, 0)
        };
        let drawn = if forecast_access {
            (self.access_cover(success_site, setup.draw)
                + plan.map_or(0, |p| i64::from(p.draw_on_success))
                + Self::mode_draw(success_source))
            .min((self.view.runner.deck - setup.draw).max(0))
            .min(
                self.view
                    .runner
                    .draw_limit
                    .map_or(i64::MAX, |n| (n as i64 - opening_draw).max(0)),
            )
        } else {
            0
        };
        let mut value = self.job_reward(target, plan).unwrap_or_else(|| {
            at_breach.reward(
                breach,
                quota,
                via,
                BreachEstimate {
                    agenda: forecast.as_ref().map(|f| f.agenda),
                    grip,
                    timely,
                    rd_unpayable,
                    sample,
                    hq_denial,
                    arrival: (forecast_access && self.level != APPRENTICE).then_some(arrival),
                    operation: at_breach.denied_operation_value(breach, budget, tax),
                    install: setup.install,
                    drawn,
                    clicks: after.clicks,
                },
            )
        });
        let access_funds = access::Funding {
            cards: arrival.cards + drawn,
            ..arrival
        };
        let delay = if escaped.is_some()
            && !without_access
            && !self.replaces_access(via)
            && self.breach_reward(&breach.id).is_none()
        {
            self.displaced_score(defended, &after, access_funds)
        } else {
            0
        };
        value += delay;
        let payout = (forecast_access
            && succeeds
            && !self.replaces_access(via)
            && self.breach_reward(&breach.id).is_none())
        .then(|| self.optional_receipt(breach, success_source, arrival.cash, value, false))
        .flatten();
        if let Some(receipt) = &payout {
            value = receipt.value;
        }
        if forecast_access && self.level == ARCHITECT && payout.is_none() {
            value += at_breach.removal_breach(breach, quota, via, after.clicks, sample);
        }
        if let Some(recovery) =
            success_source.and_then(|id| self.tagged_recovery(id, pool, after.clicks, after.grip))
        {
            // The trigger replaces this breach; Archives and its
            // installed root are not additional rewards.
            if recovery <= 0 {
                return recovery;
            }
            value = recovery;
        }
        if let Some(depth) = success_source.and_then(|id| self.matching_depth(id, None)) {
            if self.pass_tag_lethal(target, grip, cash, self.clicks - clicks) {
                return 0;
            }
            value += if depth < 3 { -500 } else { 165 * depth };
        }
        let objective = if succeeds {
            self.run_objective(target, via, funds, fee, refund)
        } else {
            100 * refund
        };
        // Even when no card is worth changing, an event or a marked
        // installation can pay out. Do not assign it a second access prize.
        if succeeds && self.level == ARCHITECT {
            value += self.first_hq_utility(success_site);
            value += self.hq_derez(success_site, after.clicks);
        }
        value += draw_value + 100 * repayment;
        if first_cash > 0 || identity > 0 || ongoing > 0 {
            let mut income = identity + first_cash;
            if self.breach_reward(&breach.id).is_none() {
                // Replacement value already includes installed income.
                income += ongoing;
            }
            // A repeated empty access for one credit cannot beat the
            // basic credit action. Rate income alongside a real payoff,
            // or on its own only if it can beat that action.
            if value > 0 || income > 1 {
                value += income * if self.credits < 10 { 135 } else { 65 };
            }
        }
        // The first central success licenses a held resource. Count it
        // even on empty Archives while a click remains to deploy it.
        if succeeds
            && after.clicks > 0
            && after.grip > 0
            && matches!(success_site, "rd" | "hq" | "archives")
            && self.enables_mill(after.credits, after.clicks)
        {
            // Compare the same two-click purchase across centrals.
            // A possible access is a tiebreaker for a setup run, not
            // another full reward on top of the installation. Prefer
            // an open route to risking the held resource on ice.
            let setup = if target.ice.is_empty() { 1100 } else { 1000 };
            value = value.max(setup + value / 12);
        }
        if let Some(run) = plan.filter(|p| p.draw_on_success > 1) {
            let cover = self.access_cover(success_site, setup.draw);
            let draws = self.useful_draws(
                i64::from(run.draw_on_success),
                after.grip + cover,
                after.clicks,
                setup.draw + cover,
            );
            value += 180 * (draws - i64::from(event)).max(0);
        }
        let premium = if sample.is_some() {
            -58 * (bank - left).max(0)
        } else {
            premium
        };
        value += premium + pressure + objective - 100 * (toll.clicks + toll.credits);
        // A successful sabotage run sends cards to Archives instead
        // of accessing HQ. Keep the same passage and event-stop risk.
        let sabotage = success_source
            .and_then(definition)
            .filter(|_| success_site == "hq")
            .and_then(|d| {
                d.modifiers.iter().find_map(|m| match *m {
                    Modifier::ReplaceSabotage(n) => Some(i64::from(n)),
                    _ => None,
                })
            });
        if let Some(n) = sabotage {
            let c = &self.view.corp;
            let supply = c.deck + c.hand_size as i64;
            let attack = after.clicks > 0 && self.server("archives").ice.is_empty();
            // The Corp chooses the split. Only exhausting both piles
            // forces an empty R&D, and only an affordable second visit
            // can exploit a milled agenda this turn.
            let removal = if n >= supply && c.deck > 0 {
                2400
            } else {
                n.min(supply) * (if attack { 240 } else { 180 })
            };
            value = removal + 100 * success - 100 * (toll.clicks + toll.credits);
        }
        let drain = optional_drain.filter(|_| succeeds);
        // Either the run instruction or its source's printed end trigger
        // can pay even on failure. Neither can fund the current breach.
        let end_income = plan.map_or(0, |p| i64::from(p.gain_after))
            + routes::gain_on(via, trace7_rules::Event::OwnRunEnded);
        // A known miss can still load a counter for a wider return.
        // Preserve the physical arrival through the remaining safety
        // checks. The turn planner must fund a second attack to use it.
        let builds_access = value <= 0
            && forecast_access
            && succeeds
            && after.clicks > 0
            && self.opponent.is_some()
            && self.level == ARCHITECT
            && matches!(name, "hq" | "rd")
            && self.return_access(name).grows();
        if value <= 0
            && !builds_access
            && denial == 0
            && drain.is_none()
            && !cross_access
            && end_income == 0
            && plan.is_none_or(|p| p.gain_after_success == 0)
            // On a compulsory run, zero can beat a narrow loss for
            // real accesses. Charge the quoted passage into an empty
            // room just like any other known route.
            && !(self.level == ARCHITECT
                && via.is_none()
                && breach.id.starts_with("remote")
                && breach.root_slots().is_empty()
                && !layers.is_empty()
                && layers.iter().all(|p| p.rezzed))
        {
            // An unchanged, fully observed top card makes a fresh run
            // strictly worse than passing, even with no ice to pay for.
            return if breach.id == "rd"
                && self.level == ARCHITECT
                && access != Access::Bottom
                && self.memory.runs.fresh_rd() == Some(false)
                && self.memory.knowledge.prefix().count()
                    >= self.access_width(true, quota, via) as usize
            {
                -100
            } else {
                0
            };
        }
        if via
            .and_then(definition)
            .is_some_and(|d| !d.run_notes.bypasses.is_empty())
            && (bypassed || !now && via.is_some_and(|id| self.bypass_passage(target, id).is_some()))
        {
            value += 120 * target.ice.len() as i64;
        }
        if name == "archives"
            && breach.id == name
            && self.practice
            && self.level == ARCHITECT
            && self.opponent.is_some()
            && via
                .and_then(definition)
                .is_none_or(|d| d.run_notes.instead.is_none())
            && self.archive_follow_up(breach, after.clicks)
        {
            // A blind miss has a separate payoff, worth less than a fresh
            // R&D card because using the information or strength takes time.
            value += 290;
        }
        let at_window = race::Wallet {
            corp: after.corp_credits,
            cash: arrival.cash,
            clicks: after.clicks,
            grip: access_funds.cards,
            tags: self.view.runner.tags + swing.tags + traversal.as_ref().map_or(0, |r| r.tags),
        };
        let mut replacement = None;
        if let Some(drain) = drain
            && self.breach_reward(&breach.id).is_none()
            && let Some((change, price)) =
                drain.preferred(self, breach, at_window, arrival.temporary)
        {
            replacement = Some((change, (price - value).max(0)));
            value = value.max(price);
        }
        value += denial + 75 * swing.gained;
        let spend = after.pool_spent(cash);
        let credit_price = if self.level == ARCHITECT { 58 } else { 36 };
        // Only the permanent debit reduces the approach budget. A
        // restricted balance can also save money on a later event.
        let competing = if self.level == ARCHITECT && event_spend > 0 {
            let spent_card = via.filter(|_| !matches!(launch, Launch::FromHeap { .. }));
            self.competing_event(spent_card, setup, after.clicks, event_spend)
        } else {
            0
        };
        let launch_bid = credit_price * (fee + competing);
        let approach_tax = if self.level == ARCHITECT && self.opponent.is_some() && spend > 0 {
            let bank = cash.min(self.credits - fee);
            // Run payouts cannot finance the approach, but can preserve
            // a later purchase. Shared and expiring funds cost no pool.
            let deferred =
                self.funded_followup(bank, (spend - success).max(0), after.grip, after.clicks);
            (credit_price as f64 * (self.cash_price(bank, spend) + deferred)).round() as i64
        } else {
            credit_price * spend
        };
        let mut contest_cost = 0;
        // A paid central approach can strand a steal in another room.
        // Success income and actual Corp spending can reopen that window.
        if self.level == ARCHITECT
            && self.view.run.is_none()
            && matches!(name, "hq" | "rd")
            && !near_win(&self.view.runner, 3)
            && spend + fee > 0
        {
            let now = self.balances();
            let pursued = race::Wallet {
                cash: (cash - spend).max(0) + success,
                clicks: after.clicks,
                grip: after.grip,
                corp: after.corp_credits,
                ..now
            };
            contest_cost = (116. * self.lost_contest(Some(name), now, pursued)).round() as i64;
            value -= contest_cost;
        }
        if cross_access {
            // This replaces the entire breach. Pay the same approach
            // and event costs as any other run, then value one target.
            let removal = self.remote_access_value(name, bank, after.grip);
            return (removal + objective
                - approach_tax
                - launch_bid
                - after.risk
                - 100 * (toll.clicks + toll.credits))
                .max(0);
        }
        let mut priced_ice = None;
        let mut missed_sample = 0;
        if sabotage.is_some() || payout.is_some() {
            value -= approach_tax;
        } else if self.level == ARCHITECT
            && !removal
            && self.view.run.is_none()
            && self.view.phase == "action"
            && plan.is_none_or(|p| !p.suppress_root && p.gain_after == 0)
            && replacement.is_none()
            && (self.would_sustain_on_passage(breach, returned, quota, via)
                && !at_breach.has_root_target(breach, access_funds)
                || at_breach.would_sustain_on_access(breach, access_funds))
            && Self::free_run_trash(via).is_none()
            // When the whole pool fits in HQ, the Corp can keep moving
            // the same cards back without having to discard. A cash
            // payout alone doesn't justify maintaining that cycle.
            && if self.one_hand_left() {
                !succeeds || !self.success_progress(success_site, success_source, first_draw)
            } else {
                !self.independent_run_reward(success_site, via, plan)
            }
        {
            return 0;
        } else if forecast_access {
            if self.level == ARCHITECT
                && self.opponent.is_some()
                && matches!(name, "hq" | "rd")
                && !clear
                && !self.can_remove_prize(breach, via)
                && self.steal_taxes(breach).pool > left
                && self.clicks > clicks
                && self.view.offers.iter().any(|a| a.kind == OfferKind::Credit)
            {
                return 0;
            }
            // A concealed agenda has the same local fee as a known one.
            // An early exit or a declined steal cannot earn its points.
            if self.level == ARCHITECT
                && breach.id.starts_with("remote")
                && prizes::SiteTax::active(breach).grip > 0
                && self.minimum_access_cover(breach, after.corp_credits).1 > after.grip + drawn
                && !self.independent_run_reward(success_site, via, plan)
                && !self.can_win_breach(
                    breach,
                    1,
                    access::Funding {
                        cards: after.grip + drawn,
                        ..arrival
                    },
                    after.clicks,
                )
            {
                return 0;
            }
            if self.fatal_open_access(
                breach,
                after.corp_credits,
                after.grip + drawn,
                after.credits + success,
                after.clicks,
                true,
            ) {
                return -1000;
            }
            if breach.id == "archives"
                && !self.replaces_access(via)
                && self.breach_reward(&breach.id).is_none()
                && !self.flatline_blocked()
                && self.known_access_damage(breach) > after.grip + drawn
                && !self.can_win_breach(
                    breach,
                    1,
                    access::Funding {
                        cards: after.grip + drawn,
                        ..arrival
                    },
                    after.clicks,
                )
            {
                return -1000;
            }
            let reply_bank =
                pool + end_income + plan.map_or(0, |p| i64::from(p.gain_after_success));
            if self.level == ARCHITECT
                && self.opponent.is_some()
                && self.view.run.is_none()
                && succeeds
                && self.withdraw_for_reply(
                    breach,
                    after.grip + drawn,
                    reply_bank,
                    after.clicks,
                    self.view.runner.deck - setup.draw - drawn,
                    || {
                        self.win_before_reply(
                            breach,
                            self.access_width(breach.id == "rd", quota, via).max(1) as usize,
                            access::Funding {
                                cards: after.grip + drawn,
                                ..arrival
                            },
                            reply_bank,
                            after.clicks,
                            sample,
                        )
                    },
                )
            {
                return -1000;
            }
            if self.level == ARCHITECT
                && drain.is_none()
                && !self.replaces_access(via)
                && self.risks_forced_steal(
                    breach,
                    self.access_width(breach.id == "rd", quota, via).max(1) as usize,
                    access_funds,
                    after.clicks,
                )
            {
                return -1000;
            }
            // Do not spend the last click, grip or a run event on a known
            // approach only to jack out at the final movement window.
            // Use the same possibility of a payable win as the live exit.
            if self.level == ARCHITECT
                && breach.id != "archives"
                && self.opponent.is_some()
                && self.view.runner.deck > setup.draw
                && (breach.id.starts_with("remote")
                    || after.grip < grip
                    || after.clicks == 0 && layers.iter().all(|ice| ice.rezzed)
                    // At a paid destination prompt the event has already
                    // left the grip and drawing is no longer an option.
                    || self.view.pending_run.is_some()
                    || event
                        && self.view.runner.draw_limit != Some(0)
                        && self.view.offers.iter().any(|a| a.kind == OfferKind::Draw))
                && drain.is_none()
                && via
                    .and_then(definition)
                    .is_none_or(|d| d.run_notes.instead.is_none())
                && !self.flatline_blocked()
                && self.withdraw_at_access(
                    breach,
                    after.grip + drawn,
                    after.corp_credits,
                    after.clicks,
                    || {
                        self.can_win_breach(
                            breach,
                            self.access_width(breach.id == "rd", quota, via).max(1) as usize,
                            access::Funding {
                                cards: after.grip + drawn,
                                ..arrival
                            },
                            after.clicks,
                        )
                    },
                )
            {
                return 0;
            }
            if self.level == ARCHITECT
                && self.opponent.is_some()
                && self.ambush_reply(breach, after.grip + drawn, after.clicks, after.corp_credits)
                && via
                    .and_then(definition)
                    .is_none_or(|d| d.run_notes.instead.is_none())
            {
                return -1000;
            }
            if self.raid_core_risk(target, after.grip) {
                return 0;
            }
            value += raid.value;
            let attack = entry.map(|entry| contest::Attack {
                value,
                budget,
                grip,
                tax,
                entry,
            });
            if let (Some(path), Some(attack)) = (alternate, attack)
                && self.alternate_access_chance(path, attack) == Some(0.)
            {
                return 0;
            }
            if let (Some(attack), Some(forecast)) = (attack, &forecast) {
                if !matches!(target.id.as_str(), "hq" | "rd" | "archives") {
                    value +=
                        (100. * self.score_denial(target, after.credits) * (1. - forecast.agenda))
                            .round() as i64;
                }
                let (bid, priced) = self.contest_bid(target, attack, &after, forecast);
                value += bid;
                priced_ice = priced;
            }
            // Temporary funds can pay for breaks, not for playing the
            // event that supplied them. Charge permanent credits once.
            let hard = self.level == ARCHITECT;
            value -= approach_tax;
            value = self.route_access_value(
                breach,
                plan,
                if access == Access::Virus {
                    via
                } else {
                    success_source
                },
                budget - after.credits,
                value,
                sample.is_some(),
            );
            if hard
                && breach.id == "rd"
                && let Some(id) = success_source
            {
                let discount = self.access_width(true, quota, via).min(self.view.corp.deck);
                value += self.install_after_access(id, arrival.cash, discount);
            }
            if success_source.and_then(definition).is_some_and(|d| {
                matches!(
                    d.run_notes.instead,
                    Some(trace7_rules::cards::selection::Instead::OrderRd(_))
                )
            }) {
                value += self.reorder_value(target, 2);
            }
            if self.level != APPRENTICE {
                if prize.is_some_and(|points| near_win(&self.view.runner, points)) {
                    value = value.max(2000);
                }
                if !matches!(name, "hq" | "rd" | "archives")
                    && via.is_none()
                    && let Some(cost) = self.known_steal_cost(target)
                    && (cost.credits > after.credits + success
                        || self.steal_cover(target, cost) > after.grip + drawn
                        || cost.clicks > after.clicks)
                {
                    return 0;
                }
            }
            // An exposed steal has a specific payout and can deny an
            // imminent win. Only use the hidden pool for a blind breach.
            if hard && via.is_none() && self.opponent.is_some() {
                if let Some(risk) =
                    self.exposed_steal_risk(breach, &after, cash, success, setup.draw)
                {
                    if risk {
                        value -= 2100;
                    }
                } else if self.clicks == 1
                    && !near_win(&self.view.corp, 2)
                    && !near_win(&self.view.runner, 2)
                    && self.response_risk(
                        after.grip,
                        after.pool_left(cash) + success,
                        self.steal_threat(),
                    )
                {
                    return 0;
                }
            }
            if hard
                && via.is_none()
                && self.clicks > 1
                && self.view.runner.deck > 0
                && (self
                    .central_loss(name, after.grip, after.corp_credits, false)
                    .is_some()
                    || self.response_risk(
                        after.grip,
                        after.pool_left(cash),
                        self.view.corp.points.max(self.view.runner.points),
                    ))
            {
                value -= 500;
            }
            if hard && self.opponent.is_some() && matches!(breach.id.as_str(), "hq" | "rd") {
                let income = closing::Receipts {
                    bank: cash,
                    // Hidden assignments change whether the breach works.
                    // Value it against the same quoted price in every world.
                    tax: (launch_bid + approach_tax) as f64 / 100.,
                    success,
                    after_run: end_income + plan.map_or(0, |p| i64::from(p.gain_after_success)),
                };
                let at_access =
                    |path: &Approach, income: closing::Receipts, access, fee, sample| {
                        let paid = Approach {
                            credits: path.credits - fee,
                            grip: path.grip + self.access_cover(success_site, setup.draw),
                            ..*path
                        };
                        at_breach.access_pressure(breach, access, via, &paid, income, sample)
                    };
                let mut pressure = at_access(&after, income, quota, bank - left, sample);
                // Keep the source's contingent payout in the ordinary run
                // value. Compare hidden replies against a shared budget of
                // guaranteed credits without reusing that payout as reserve.
                let contingent = plan.map_or(0, |p| i64::from(p.take_on_success));
                let blind = closing::Receipts {
                    success: success - contingent - swing.gained,
                    after_run: 0,
                    ..income
                };
                // The same affordable ICE replies can deny a normal
                // breach. Neither a loaded HQ nor a fresh R&D card
                // pays if the Runner cannot get to it. Don't charge a
                // replacement or root payoff as a pile sample.
                let stake = sample
                    .filter(|_| {
                        !clear
                            && !without_access
                            && breach.root_slots().is_empty()
                            && !self.replaces_access(via)
                    })
                    .map_or(0, |s| s.reward + hq_denial);
                if (pressure > 0. || stake > after.anonymous)
                    && layers.iter().any(|ice| !ice.rezzed)
                    && let Some(attack) = attack
                    && let Some((reach, weighted)) =
                        self.breach_forecast(target, attack, 6, |path| {
                            if pressure <= 0. {
                                return 0.;
                            }
                            let gain = self
                                .success_swing(success_site, success_source, path.corp_credits)
                                .gained;
                            let blind = closing::Receipts {
                                success: blind.success + gain,
                                ..blind
                            };
                            let bank = path.credits + blind.success;
                            let (width, left, _) = self.price_arrival(
                                breach,
                                access,
                                via,
                                bank,
                                (budget - path.credits).max(0),
                                path,
                                charge((budget - path.credits).max(0), path),
                            );
                            at_access(
                                path,
                                blind,
                                ProjectedAccess {
                                    source: width,
                                    ..quota
                                },
                                bank - left,
                                None,
                            )
                        })
                {
                    pressure = weighted;
                    // Approach uncertainty already charged for possible
                    // unknown stops. Keep the separate cost of probing
                    // each layer, but don't pay twice for the lost prize.
                    missed_sample = ((1. - reach) * stake as f64).round() as i64 - after.anonymous;
                }
                value += (100. * pressure).round() as i64;
            }
            if !matches!(breach.id.as_str(), "hq" | "rd")
                && !self.replaces_access(via)
                && self.breach_reward(&breach.id).is_none()
            {
                value -= 100 * self.known_access_damage(breach).min(after.grip.max(0));
            }
            // Without a public registration the Corp's faction cannot
            // rule out an imported ambush, even on a fresh installation.
            let bonus = self.access_cover(success_site, setup.draw);
            let cover = grip + bonus;
            let short = if self.opponent.is_none()
                && self.view.mission.is_none()
                && self.view.heist.is_none()
            {
                target.root_contents().any(|p| {
                    let need = 2 + p.counters.advancement;
                    p.print().is_none()
                        && self.memory.knowledge.known_root(&p.uid).is_none()
                        && cover < need
                })
            } else {
                self.ambush_shortfall(target, cover)
            };
            if self.level != APPRENTICE && self.view.runner.deck > setup.draw && short {
                value -= if hard { 1500 } else { 1100 };
            }
            let at_access = after.grip + bonus;
            if self.avoid_unlisted_ambush(target, at_access) {
                return 0;
            }
            // A run which looked survivable at launch may have spent
            // the last cover card on ice. Recheck at access separately.
            if hard
                && self.opponent.is_some()
                && self.ambush_shortfall(target, at_access)
                && (self.view.runner.deck > setup.draw
                    || !near_win(&self.view.corp, 2)
                    || !target.root_contents().any(|p| p.counters.advancement > 0))
            {
                let win = forecast
                    .as_ref()
                    .map_or(0., |f| f.decisive_contest(self.view, target, &after));
                if win <= 0.5 {
                    return -1000;
                }
                value -= (2000. * (1. - win)).round() as i64;
            }
            // A loss from the pool doesn't spend any of the event's
            // credits. The whole allowance can still cover unknown ice.
            if funds > 0
                && after.credits + after.drained == budget
                && layers.iter().any(|p| !p.rezzed)
                && (self.breaker_count() > 0 || setup.install.is_some())
            {
                value += 55;
            }
        }
        let hit = routes::exit_damage(via);
        let mut exit_cost = 0;
        if hit.cards > 0 {
            // Keep the full budget until access. A payable winning steal
            // ends play before the source can deal any damage.
            let credits = after.credits + success;
            let cards = after.grip + self.access_cover(success_site, setup.draw);
            let payable = self
                .known_steal_cost(breach)
                .filter(|p| p.credits <= credits && p.cards <= cards && p.clicks <= after.clicks);
            let winning = payable.is_some() && self.visible_win(breach)
                || self
                    .known_rd_points(breach, quota, via, left, after.clicks, cards)
                    .is_some_and(|points| near_win(&self.view.runner, points));
            if winning {
                value = value.max(2000);
            } else {
                let remaining = cards
                    - payable.map_or_else(
                        || self.known_access_damage(breach),
                        |p| self.steal_cover(breach, p),
                    );
                let hit = hit.against(self, remaining);
                if remaining < hit.cards {
                    return -1000;
                }
                // Price the lost card even if the Corp stops the run,
                // plus the permanent reduction of the grip limit.
                exit_cost = hit.price();
            }
        }
        let denied = if tax > 0 && self.view.corp.credits > 0 {
            layers.iter().filter(|card| !card.rezzed).count() as i64
        } else {
            0
        };
        let later = self.level == APPRENTICE && self.memory.runs.attempts() > 0;
        let revenue = plan.map_or(0, |p| {
            i64::from(p.take_on_success + p.gain_after_success)
                + routes::success_income_at(success_source, passed)
        });
        let investment = (fee + after.pool_spent(cash) - revenue).max(0);
        let fresh = if sabotage.is_some() {
            0
        } else {
            self.fresh_central(
                breach,
                quota,
                &after,
                via,
                investment + bank - left,
                timely,
                sample,
            )
        };
        // Allow one credit for the event card. Stopping the run risks
        // its access value, but leaves this unconditional payout intact.
        let exit_income_bid = 100 * (end_income - 1).max(0);
        if after.pending_install {
            value = value.min(1000);
        }
        let net = value + fresh - after.risk - if later { 300 } else { 0 } + 65 * denied;
        let mut risk = 0;
        // With no registration, do not book contingent income beyond
        // a hidden encounter the Corp may be able to buy.
        let mut passed = if self.opponent.is_none() && !clear {
            layers
                .iter()
                .rev()
                .take_while(|p| p.rezzed || p.print().is_some())
                .count() as f64
        } else {
            layers.len() as f64
        };
        // The card is already spent at the destination prompt. Its
        // success and per-pass rewards are still at risk there.
        let per_pass = plan.map_or(0, |p| i64::from(p.gain_after_per_passed));
        // Access pressure can pay even when the Corp stops a run
        // by spending its reserve. A success-only income payment
        // cannot. Remove that receipt from the probe value and price
        // it at the actual modeled chance of reaching the server.
        let receipt = if forecast_access && sabotage.is_none() {
            plan.map_or(0, |p| {
                self.contingent_income_bid(p, success_source, breach.ice.len())
            })
        } else {
            0
        };
        let receipt = receipt + payout.as_ref().map_or(0, |r| r.value);
        let mut recovery = 0;
        let mut stopped = priced_ice.map_or(0., |reach| 1. - reach);
        if self.opponent.is_some()
            && (priced_ice.is_none() || per_pass > 0)
            && (via.is_some_and(|id| id.card().kind == Kind::Event) || receipt > 0)
            && !clear
            && let Some(entry) = entry
            && plan
                .is_none_or(|p| p.rez_tax == 0 && !p.add_printed_rez && p.ice_rez_limit != Some(0))
            && via
                .and_then(definition)
                .is_none_or(|d| d.run_notes.bypasses.is_empty())
        {
            let spent = if self.practice { spend } else { 0 };
            let paid = if self.practice { approach_tax } else { 0 };
            let remaining = (after.credits - (cash - spent)).max(0);
            let (chance, expected, draw_value) =
                self.event_passage(target, entry, cash + remaining, grip);
            passed = expected;
            recovery = draw_value;
            // The remote forecast already charged for lost access.
            // On centrals keep both the click returned on play and
            // the pressure from inducing the Corp to buy a layer.
            if priced_ice.is_none() {
                stopped = chance;
                let at_risk = (net + paid - 150 * refund - receipt).max(0);
                risk = (at_risk as f64 * chance * chance).round() as i64;
            }
        }
        // An event stop and the lost pile sample can be the same
        // denial. Its success-only receipts remain a separate risk.
        risk = risk.max(missed_sample) + (receipt as f64 * stopped).round() as i64;
        let extra = (passed * (credit_price * per_pass) as f64).round() as i64;
        // The grip hit, unconditional payout, entry fee and click
        // refund survive a random stop. Access does not.
        if after.discard_stop > 0. {
            let conditional = (net + after.risk + extra - risk - 150 * refund).max(0);
            risk += (conditional as f64 * after.discard_stop).round() as i64;
        }
        // Breaking the rows cannot stop the Corp from sacrificing
        // this ice at the server. Keep ordinary access pressure: the
        // Corp must either admit us or unblock a later attack. But
        // the consumed event will not pay out on that later run.
        let local_stop = self.level == ARCHITECT
            && layers
                .iter()
                .any(|ice| ice.rezzed && crate::encounter::local_stop(ice));
        if local_stop {
            let premium_at_risk = if via
                .and_then(definition)
                .is_some_and(|d| d.success_transfer().is_some())
            {
                (denial + 75 * swing.gained).max(0)
            } else {
                // Optional transfers already displaced the ordinary breach
                // bid. Keep the pressure for opening the next approach but
                // remove any premium for this one-use event on a known stop.
                replacement.map_or(0, |(_, premium)| premium)
            };
            risk += ((receipt + premium_at_risk) as f64 * (1. - stopped)).round() as i64;
            // A basic run can force the same sacrifice without
            // losing a card. Charge only while the event is still
            // in hand, before its destination prompt.
            if event && (receipt > 0 || premium_at_risk > 0 || replacement.is_some()) {
                risk += (100. * self.grip_price(grip, 1)).round() as i64;
            }
            stopped = 1.;
        }
        // A certain income attack may complete the very same funding
        // plan as banking, with time left to play the transaction.
        let income = end_income
            + plan.map_or(0, |p| i64::from(p.gain_after_success))
            + payout.as_ref().map_or(0, |r| r.cash());
        let tempo = if (receipt > 0 || end_income > 0)
            && succeeds
            && after.discard_stop == 0.
            && swing.tags == 0
            && stopped == 0.
            && after.risk == 0
            && (breach.root_slots().is_empty()
                || payout.is_some() && breach.root_contents().all(|p| p.rezzed))
            && hit.cards == 0
            && !after.pending_install
        {
            self.funding_premium(arrival.cash + income, after.clicks)
        } else {
            0
        };
        let grade = net + 100 * opening_cash + exit_income_bid + recovery + extra
            - risk
            - launch_bid
            - exit_cost
            + tempo;
        if let Some(result) = result {
            let transfer = replacement.map(|(change, _)| change).unwrap_or_default();
            let access = !without_access
                && payout.is_none()
                && (!self.replaces_access(via)
                    || optional_drain.is_some() && replacement.is_none())
                && self.breach_reward(&breach.id).is_none();
            let mut traversal = traversal.unwrap_or_default();
            if opening_cash > 0 {
                traversal
                    .spent
                    .extend(self.mature_run_banks().map(|(p, _, _)| p.uid.clone()));
            }
            *result = Some(alternatives::Arrival {
                replacement: payout.map(|r| r.change(self, breach)),
                // Conservatively charge the quoted approach even when
                // stopped further out. No breach toll, successful-run
                // receipt, draw, or repayment is available on this path.
                stopped: (stopped > 0.
                    && (receipt > 0 || swing.lost > 0 || swing.tags > 0 || replacement.is_some()))
                .then(|| {
                    (
                        stopped,
                        race::Wallet {
                            corp: bank_before,
                            cash: pool - success + end_income,
                            grip: (after.grip - hit.cards).max(0),
                            clicks: after.clicks,
                            tags: self.view.runner.tags + traversal.tags,
                        },
                    )
                }),
                spent: traversal.spent,
                counters: traversal.counters,
                installed: traversal.installed,
                wallet: transfer.apply(at_window),
                funding_site: target.id.clone(),
                site: breach.id.clone(),
                source: via,
                succeeds,
                access: (access && escaped.is_none()).then_some(quota),
                displaces_score: access && delay > 0,
                temporary: arrival.temporary,
                run_stealth: after.run_stealth,
                income,
                refund: repayment,
                drawn: drawn + opening_draw,
                certain: !local_stop
                    && after.risk == 0
                    && after.discard_stop == 0.
                    && layers.iter().all(|ice| ice.rezzed)
                    && breach.root_contents().all(|p| p.print().is_some()),
                contest_cost,
            });
        }
        // A refund does not make an otherwise empty run productive.
        if grade > 0 {
            grade + 150 * passed_clicks
        } else {
            grade
        }
    }

    // Limit elective actions to their own printed mode and a real click
    // commitment. Free paid-window abilities can otherwise reoffer forever.
    pub(super) fn runner_click(&self, action: &Offer) -> i64 {
        let Some(d) = rules(action) else {
            return 0;
        };
        if self.level == ARCHITECT
            && self.view.runner.tags > 0
            && !self.keep_tag(self.view.runner.tags)
            && let Some(q) = tags::relief(action)
            && q.cash >= -self.view.runner.basic_remove_tag_cost()
        {
            let base = self
                .tag_priority()
                .max(self.payout_priority(action, d).unwrap_or_default());
            return base + 1;
        }
        if action.direct_ability().is_some_and(setup::draw_charge) {
            let r = &self.view.runner;
            let cap = r.limit + i64::from(self.discard_kinds().is_some());
            return if r.deck >= 2
                && r.draw_limit.is_none_or(|n| n >= 2)
                && (self.hand.len() as i64) < cap
            {
                70
            } else {
                -10
            };
        }
        if self.practice
            && let Some((_, value)) = self.via_discount(d, Some(action))
        {
            return value;
        }
        if let Some(value) = self
            .mill_action(action)
            .or_else(|| self.direct_archive_breach(action))
        {
            return value;
        }
        if let Some(value) = self.replay_bid(action) {
            return value;
        }
        if let Some(value) = self.storage_priority(action, d) {
            return value;
        }
        if let Some(score) = self.draw_and_bank(action) {
            return score;
        }
        let Some(ability) = action.direct_ability() else {
            return 0;
        };
        // A reusable engine can refill after this payout. Hold single-use
        // sources for a plan that can make use of the extra click.
        if matches!(ability.cost, Cost::ClickPower(_)) && offered_click_gain(action).is_some() {
            return 110;
        }
        if investment::power_payout(ability).is_some()
            && self.opponent.is_some()
            && self.view.phase == "action"
            && self.credits < self.money_goal()
        {
            return 101;
        }
        if !matches!(ability.cost.clicks(), Some(1..)) {
            return 0;
        }
        if let Some(score) = self.payout_priority(action, d) {
            return score;
        }
        let mut best = 0;
        if let Some(plan) = runs::run_plan(action) {
            let route = runs::destinations(action, plan.target)
                .map(|site| self.offered_route(action, site))
                .max()
                .unwrap_or_default();
            if route > 0 {
                // Practice prices the success payout and access depth
                // in the full approach, before choosing the ability.
                best = route;
                if !self.practice {
                    let extra = match plan.extra_access {
                        Access::Extra(n) => i64::from(n),
                        Access::Virus => self
                            .rig()
                            .find(|p| action.card.as_deref() == Some(&p.uid))
                            .map_or(0, |p| self.counted_viruses(p, false)),
                        _ => 0,
                    };
                    let access_value = if self.level == ARCHITECT { 15 } else { 19 };
                    let growth = i64::from(plan.extra_access == Access::Virus) * 8;
                    let credits = i64::from(plan.gain_after_success + plan.take_on_success);
                    best += extra.min(3) * access_value
                        + growth
                        + credits * if self.credits < 8 { 10 } else { 5 };
                }
            }
        }
        for effect in ability.effects() {
            match effect {
                Effect::Draw(n) if *n >= 2 && self.hand.len() < 4 => best = best.max(109),
                Effect::Gain(n)
                    if i64::from(*n) - cost(action) > 1
                        && self.credits < 6
                        && self.ordinary_income_cost(ability) =>
                {
                    best = best.max(104)
                }
                _ => (),
            }
        }
        best
    }

    pub(super) fn runner_play(&self, action: &Offer, face: &Card, d: &Definition) -> i64 {
        // A real install offer quotes the whole payment. Evaluate the
        // purchase and its follow-ups against the same remaining accounts.
        if self.level == ARCHITECT
            && (self.view.phase == "action"
                && action.kind == OfferKind::Play
                && action.card.is_some()
                || action.pick_purpose == Some(PickPurpose::Install))
            && matches!(face.kind, Kind::Program | Kind::Resource | Kind::Hardware)
            && let Some(id) = action.id
            && let (debit, paid) = self.install_payment(id, cost(action), None)
            && debit < cost(action)
        {
            let sponsored = Offer {
                credit_cost: debit,
                ..action.clone()
            };
            return self.with_payment(&paid, |s| s.play_value(&sponsored, face, d));
        }
        self.play_value(action, face, d)
    }

    /// The offer has already been priced against this seat's balances.
    pub(super) fn play_value(&self, action: &Offer, face: &Card, d: &Definition) -> i64 {
        if self.save_trojan_click(action) {
            return 0;
        }
        if self.practice
            && face.kind == Kind::Event
            && let Some((_, score)) = self.via_discount(d, Some(action))
        {
            return score;
        }
        if self.level == ARCHITECT
            && matches!(
                d.play,
                [Effect::RunnerPile(
                    trace7_rules::cards::selection::RunnerPile::DerezIce
                )]
            )
        {
            let bid = self.derez_target(Some(action)).map_or(0, |(bid, _)| bid);
            return self.priced(bid, cost(action));
        }
        if self.level == ARCHITECT
            && matches!(
                d.play,
                [Effect::RunnerPile(
                    trace7_rules::cards::selection::RunnerPile::ForceRez
                )]
            )
        {
            return self.force_guard(Some(action)).map_or(0, |(_, score)| score);
        }
        if self.practice
            && self.level == ARCHITECT
            && matches!(
                d.play,
                [Effect::ToGrip(
                    trace7_rules::cards::selection::ToGrip::Heap { .. }
                )]
            )
            && let Some(bid) = self.recover_heap_bid(cost(action))
        {
            return bid;
        }
        if let Some(score) = self.recover_program_play(action, d) {
            return score;
        }
        if let Some(score) = self.hand_penalty_value(d) {
            return score;
        }
        if let Some(value) = self.replay_bid(action) {
            return value;
        }
        if self.central_payoff(d) {
            return 155;
        }
        if let Some(score) = self.revealed_run(action) {
            return route_rank(score);
        }
        let price = cost(action);
        let targets = &action.run_targets;
        if !targets.is_empty() {
            let plan = runs::run_plan(action);
            let funds = plan.map_or(0, |plan| i64::from(plan.credits));
            return targets
                .iter()
                .map(String::as_str)
                .map(|name| {
                    let route = self.offered_route(action, name);
                    if route <= 0 {
                        return 0;
                    }
                    if self.practice {
                        return route;
                    }
                    let depth = self.server(name).ice.len() as i64;
                    let bonus = if let Some(Access::Extra(n)) = plan.map(|p| p.extra_access) {
                        let rate = if self.level == ARCHITECT { 15 } else { 19 };
                        i64::from(n.min(3)) * rate
                    } else if funds > 0
                        && self.credits < 3
                        && (depth > 0 || !self.server(name).root_slots().is_empty())
                    {
                        9
                    } else {
                        0
                    };
                    route + bonus
                })
                .max()
                .unwrap_or(0);
        }
        if self.level == ARCHITECT
            && self.view.runner.deck > self.view.runner.limit
            && self.clicks >= 2
            && !self.installed(&face.id)
            && d.abilities
                .iter()
                .any(|a| Self::income_draw(a, 0).is_some())
        {
            return 93;
        }
        if let Some(score) = self
            .extend_turn(action, d)
            .or_else(|| self.stack_install_value(d, price))
            .or_else(|| self.hosted_stack_value(action, d))
        {
            return score;
        }
        if self.level == ARCHITECT
            && self.opponent.is_some()
            && self.credits >= 3
            && face.kind == Kind::Hardware
        {
            let grip = self.hand.len() as i64;
            let r = &self.view.runner;
            if grip >= r.limit
                && (grip > r.limit || r.deck > 0 && r.draw_limit != Some(0))
                && self
                    .end_turn_install(action)
                    .is_some_and(|score| score >= 198)
            {
                return self.priced(10, price);
            }
        }
        if let Some(score) = self.install_investment(action, face, d) {
            return score;
        }
        if self.worth_discount(face, d) {
            return self.priced(86, price);
        }
        if d.ai.iter().any(|h| matches!(h, Hint::IndependentIncome)) {
            return action
                .id
                .and_then(|id| self.campaign_income(id, d, price))
                .unwrap_or(71);
        }
        if let Some((score, _)) = action
            .id
            .and_then(|id| self.host_investment(id, self.credits - price))
        {
            return self.priced(score, price);
        }
        if self.installed(&face.id) && !action.id.is_some_and(|id| self.stacks_engine(id, d)) {
            return 0;
        }
        if face.kind == Kind::Program {
            if let Some(score) = self.income_replacement(action) {
                return score;
            }
            if self.needs_release(action, face) {
                return 0;
            }
        }
        if let Some(score) = self.setup_priority(action, d) {
            return score;
        }
        if let Some(b) = d.breaker {
            return self.breaker_install(action, b);
        }
        if let Some(provider) = action.id
            && self.hand.iter().filter_map(Seen::print).any(|id| {
                definition(id).is_some_and(|d| d.breaker.is_some())
                    && self.grip_install(id).space() < 0
                    && self.programs_fit(self.hand.len() as i16, [provider, id])
            })
        {
            return 103;
        }
        if d.ai.iter().any(|h| matches!(h, Hint::DeferredIncome)) {
            return 87;
        }
        if self.unneeded_meat_shield(d) {
            return 0;
        }
        if d.prevention.is_some() && self.credits - price >= 2 {
            return 76;
        }
        if d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::ExtraBreach(_, _) | Modifier::RunCredits))
        {
            return 91;
        }
        if matches!(face.kind, Kind::Hardware | Kind::Program | Kind::Resource) {
            let engine = draw_priority::engine_value(d);
            if engine == 0 && self.practice && self.level > APPRENTICE {
                return action.id.map_or(0, |id| self.engine_install(id, d, price));
            }
            return engine;
        }
        0
    }
}
