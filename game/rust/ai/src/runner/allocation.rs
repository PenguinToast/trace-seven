//! Allocate finite encounter resources across the exposed ice, outermost
//! first. A price forecasts the whole approach. The live decision commits
//! only the first activation, then quotes the actual remaining board again.
mod tools;
mod viruses;
use super::*;
use crate::accounts::RunFunds;
pub(crate) use tools::grant_fee;
pub(crate) use tools::reduction;
use tools::{Aid, Assist};
use trace7_rules::cards::ability::Encounter;
use viruses::Supply;
pub(super) use viruses::shared_price;

fn grip_boost(a: &trace7_rules::cards::Ability) -> bool {
    matches!(
        (a.cost, a.effects()),
        (Cost::TrashGrip, [Effect::Runner(RunnerEffect::Boost(_))])
    )
}

/// Potential installs with a limited manual answer but no breaker stats.
/// The allocation still checks charges, strength and each eligible row.
pub(crate) fn manual_answer(d: &Definition) -> bool {
    disrupt::removes_ice(d)
        || grant_fee(d).is_some()
        || reduction(d).is_some()
        || d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::ManualBreak(_)))
        || d.abilities
            .iter()
            .any(|a| matches!(a.encounter(), Some(Encounter::ManualBreak(_))))
}

fn uses_grip(d: &Definition) -> bool {
    rig::manual_cost(d, 0, 1, || 0).is_some_and(|price| price.grip > 0)
        || d.abilities.iter().any(grip_boost)
}

/// Counters needed to destroy the host, given its strength after
/// applying the attachment. Working from that strength avoids counting
/// the attachment's passive reduction twice on a live encounter.
pub(super) fn host_threshold(d: &Definition) -> Option<i64> {
    d.modifiers.iter().find_map(|m| match *m {
        Modifier::TrashHostAtStrength(n) => Some(i64::from(n)),
        _ => None,
    })
}

pub(super) fn weaken_to_remove(ice: &Seen, strength: i64, tool: &Seen) -> Option<i64> {
    if !ice.can_lower_in_encounter()
        || ice.live_text().is_some_and(|d| {
            d.modifiers.contains(&Modifier::ImmuneToTrash)
                || d.modifiers.contains(&Modifier::SuppressHosted)
        })
    {
        return None;
    }
    Some((strength - host_threshold(tool.live_text()?)?).max(0))
}

pub(super) fn weakener(d: &Definition) -> bool {
    d.abilities.iter().any(|a| {
        matches!(
            (a.cost, a.encounter()),
            (Cost::Virus(1), Some(Encounter::Weaken(1)))
        )
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Payment<'a> {
    pub(crate) price: BreakCost,
    pub(crate) clicks: i64,
    printed: bool,
    pub(crate) power: i64,
    pub(crate) weaken: i64,
    tool: Option<&'a str>,
    print: Option<PrintId>,
    applied: i64,
    opener: Option<&'a str>,
    pub(crate) grant: Option<(&'a str, &'static str)>,
    remove: Option<&'a str>,
    pub(crate) trash: Option<&'a str>,
    pub(crate) tags: i64,
    partial: bool,
}

impl<'a> Payment<'a> {
    pub(crate) fn bill(self, ice: &'a Seen) -> LayerCost<'a> {
        LayerCost::activations(ice, self.print, self.tool, self.price)
    }
}

impl Payment<'_> {
    /// Keep counters reserved for inner ice. An offered pump spends
    /// only the account the whole approach assigned to this layer.
    pub(crate) fn funds_boost(&self, offer: &Offer, kind: &str, pumps: usize) -> bool {
        self.tool.is_some()
            && self.tool == offer.card.as_deref()
            && match kind {
                "power" => self.price.power >= pumps as i64,
                "virus" => self.price.virus >= pumps as i64,
                _ => false,
            }
    }
}

#[derive(Default)]
pub(crate) struct Plan<'a> {
    layers: Vec<(&'a str, Option<Payment<'a>>)>,
    trashes: Vec<(&'a str, &'a str)>,
    debits: Vec<Debit<'a>>,
    pub(super) spare_weaken: i64,
}
impl<'a> Plan<'a> {
    pub(crate) fn trashes(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.trashes.iter().map(|&(_, tool)| tool)
    }

    // A later bypass can skip a quoted purchase. Only record costs of
    // the layers actually paid, preserving the physical holder's UID.
    pub(super) fn commit(&self, layer: &Seen, result: &mut alternatives::Traversal) {
        result.spent.extend(
            self.trashes
                .iter()
                .filter(|(ice, _)| *ice == layer.uid)
                .map(|(_, tool)| (*tool).to_owned()),
        );
        if let Some((uid, _)) = self.layer(layer).flatten().and_then(|p| p.grant) {
            result.spent.push(uid.to_owned());
        }
        for debit in self.debits.iter().filter(|d| d.ice == layer.uid) {
            let stock = result.counters.change(debit.holder);
            stock.power -= debit.power;
            stock.virus -= debit.virus;
        }
    }

    pub(crate) fn layer(&self, ice: &Seen) -> Option<Option<Payment<'a>>> {
        self.layers
            .iter()
            .find(|(uid, _)| *uid == ice.uid)
            .map(|(_, p)| *p)
    }

    /// A cheaper bypass, native break or toll can supersede the planned
    /// activation. A later quote is usable only with the strength it priced.
    pub(crate) fn layer_after(&self, ice: &Seen, gains: &Increases) -> Option<Option<Payment<'a>>> {
        self.layer(ice).filter(|p| {
            p.is_none_or(|p| p.tool.is_none() || p.applied == gains.bonus(p.tool, p.print))
        })
    }
}

#[derive(Clone, Copy)]
struct Grant {
    aid: usize,
    name: &'static str,
}

#[derive(Clone)]
struct Purchase {
    assistance: Assist,
    tool: Option<usize>,
    applied: i64,
    price: BreakCost,
    weaken: i64,
}

struct Debit<'a> {
    ice: &'a str,
    holder: &'a Seen,
    virus: i64,
    power: i64,
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
struct Balance {
    ending: retention::Ending,
    retired: bool,
    changed: bool,
    shared: bool,
    power: i64,
    stock: Supply,
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
struct AidBalance {
    uses: i64,
    rate: i64,
    stock: Supply,
}

#[derive(Default, Clone, Copy, PartialOrd, Ord, PartialEq, Eq)]
struct Total {
    blocked: usize,
    tags: i64,
    credits: i64,
    gross: i64,
    clicks: i64,
    grip: i64,
    activations: i64,
}

pub(crate) enum Bank<'a> {
    /// Corp already purchased these layers. Honor the launch event and
    /// price visible unrezzed ice as active without consulting hidden slots.
    Defense {
        site: &'a Server,
        event: bool,
        retired: Option<&'a Seen>,
        funds: &'a RouteFunds<'a>,
    },
    #[cfg(test)]
    Cash(&'a RouteFunds<'a>),
    Launch(&'a Server, &'a RouteFunds<'a>),
    Live(&'a Server, &'a RouteFunds<'a>),
    Passage(&'a RouteFunds<'a>),
    /// One pool of physical accounts across the whole sequence.
    Sweep(&'a RouteFunds<'a>, &'a [Crossing<'a>]),
}

/// Fixed charges happen before the corresponding activation. An
/// expiring grant belongs to a visit, a hosted balance to its holder.
#[derive(Clone, Copy)]
pub(crate) enum Crossing<'a> {
    Visit(&'a str, i64),
    Fee(i64),
    Layer(&'a Seen),
}

#[derive(Clone, Default)]
pub(crate) struct RouteFunds<'a> {
    pub(super) pool: i64,
    temporary: i64,
    pub(crate) held: AbilityFunds,
    visits: crate::accounts::Visits<'a>,
    pub(crate) increases: Increases,
}

impl<'a> RouteFunds<'a> {
    pub(crate) fn new(pool: i64, temporary: i64, mut held: AbilityFunds) -> Self {
        held.retain_ordinary(temporary);
        Self {
            pool,
            temporary,
            held,
            ..Self::default()
        }
    }

    pub(crate) fn live(s: &Seat<'_>, site: &Server) -> Self {
        let balances = s.runner_funds(site);
        let cash = s.view.runner.credits.min(balances.ordinary);
        Self::new(cash, balances.ordinary - cash, balances.program)
    }

    pub(super) fn sweep(pool: i64, held: AbilityFunds, accounts: RunFunds) -> Self {
        Self {
            pool,
            held,
            visits: crate::accounts::Visits::new(accounts, None),
            ..Self::default()
        }
    }

    pub(crate) fn available(&self) -> i64 {
        self.pool + self.temporary
    }

    pub(crate) fn pay(&mut self, bill: LayerCost) -> Option<i64> {
        bill.pay_from(&mut self.pool, &mut self.temporary, &mut self.held)
    }

    /// Advance a funded route by the selected payment and its earned strength.
    pub(crate) fn cross(
        &mut self,
        seat: &Seat<'_>,
        bill: LayerCost,
        same_run: bool,
    ) -> Option<i64> {
        let paid = self.pay(bill)?;
        self.increases.buy(seat, bill, same_run);
        Some(paid)
    }

    /// A defensive estimate can include the cost of earning more credits.
    /// That deficit can never substitute for a required physical account.
    pub(crate) fn project(&mut self, bill: LayerCost) -> Option<i64> {
        bill.project_from(&mut self.pool, &mut self.temporary, &mut self.held)
    }

    /// Apply the same visit boundaries and fixed payments when comparing
    /// allocations as when replaying the selected sequence.
    pub(super) fn advance(&mut self, step: Crossing<'a>, limit: Limit) -> Option<()> {
        match step {
            Crossing::Visit(site, grant) => {
                self.increases.next_run();
                self.visits.leave(&mut self.temporary, &mut self.held);
                self.temporary = grant + self.visits.enter(site, &mut self.held);
            }
            Crossing::Fee(n) => {
                limit.charge(self, LayerCost::bypass(n))?;
            }
            Crossing::Layer(_) => {}
        }
        Some(())
    }
}

/// Keep enough of both resources for access. Above the operating
/// reserve one basic click can replace one credit. A successful-run
/// rebate can compensate that click, but only after the steal.
struct Exchange {
    spendable: i64,
    spare_clicks: i64,
    surplus: i64,
    click_value: i64,
}

impl Exchange {
    fn price(&self, cost: Total) -> (usize, i64, i64, i64, i64, i64, Total) {
        (
            cost.blocked,
            (cost.credits - self.spendable).max(0),
            (cost.clicks - self.spare_clicks).max(0),
            cost.tags,
            (cost.credits - self.surplus).max(0),
            cost.credits + self.click_value * cost.clicks,
            cost,
        )
    }
}

#[derive(Clone, Hash, PartialEq, Eq)]
struct Pool {
    viruses: i64,
    aids: Vec<AidBalance>,
    remaining: Vec<Balance>,
    grip: i64,
    clicks: i64,
    weaken: Supply,
}
struct Budget<'a> {
    seat: &'a Seat<'a>,
    new_run: bool,
    cash: i64,
    launch_clicks: Option<i64>,
    run_event: bool,
    aids: Vec<Aid<'a>>,
    pool: Pool,
    tools: Vec<(&'a Seen, Option<Box<Seen>>)>,
}

impl<'a> Budget<'a> {
    /// Realize the winning allocation on physical holders only once.
    /// Reserve constrained costs before assigning unrestricted virus
    /// costs, even when the latter occur on the outermost ice.
    fn debits<I: Iterator<Item = &'a Seen>>(
        &self,
        steps: &[&'a str],
        choices: &[Option<Purchase>],
        rig: impl Fn() -> I,
    ) -> Vec<Debit<'a>> {
        let mut debits: Vec<Debit<'a>> = Vec::new();
        let purchased = || {
            steps
                .iter()
                .zip(choices)
                .filter_map(|(&ice, p)| Some((ice, p.as_ref()?)))
        };
        let mut take = |ice: &'a str, holder: &'a Seen, virus: i64, power| {
            let used: i64 = debits
                .iter()
                .filter(|d| d.holder.uid == holder.uid)
                .map(|d| d.virus)
                .sum();
            let paid = virus.min(holder.counters.virus - used);
            if paid > 0 || power > 0 {
                debits.push(Debit {
                    ice,
                    holder,
                    virus: paid,
                    power,
                });
            }
            virus - paid
        };
        let mut restricted = |ice, card: &'a Seen, virus, power| {
            let left = take(ice, card, virus, power);
            if left > 0
                && let Some(donor) = Seat::virus_donor(card, rig())
            {
                take(ice, donor, left, 0);
            }
        };
        for (ice, p) in purchased() {
            for &(i, n) in &p.assistance.spend {
                let aid = &self.aids[i];
                if (aid.virus > 0 || aid.power > 0)
                    && let Some(card) = rig().find(|q| q.uid == aid.uid)
                {
                    restricted(ice, card, aid.virus * n as i64, aid.power * n as i64);
                }
            }
            if let Some(i) = p.tool
                && !self.pool.remaining[i].shared
                && (p.price.virus > 0 || p.price.power > 0)
            {
                restricted(ice, self.tools[i].0, p.price.virus, p.price.power);
            }
        }
        for (ice, p) in purchased().filter(|(_, p)| p.weaken > 0) {
            let sources = || rig().filter(|p| p.live_text().is_some_and(weakener));
            let donor = sources().find_map(|p| Seat::virus_donor(p, rig()));
            let mut left = p.weaken;
            for holder in sources().chain(donor) {
                left = take(ice, holder, left, 0);
                if left == 0 {
                    break;
                }
            }
        }
        for (ice, p) in purchased().filter(|(_, p)| {
            p.price.virus > 0 && p.tool.is_some_and(|i| self.pool.remaining[i].shared)
        }) {
            let mut left = p.price.virus;
            for holder in rig().filter(|p| p.counters.virus > 0) {
                left = take(ice, holder, left, 0);
                if left == 0 {
                    break;
                }
            }
        }
        debits
    }

    fn options(&self, ice: &Seen, increases: &Increases) -> Vec<Purchase> {
        let seat = self.seat;
        let mut out = self.purchases(ice, increases);
        for (aid, source) in self.aids.iter().enumerate() {
            let Some(virus) = source.grant() else {
                continue;
            };
            let prepaid = virus == 0;
            if prepaid
                && seat
                    .view
                    .run
                    .as_ref()
                    .and_then(|r| r.ice.as_ref())
                    .is_none_or(|p| p.uid != ice.uid)
            {
                continue;
            }
            for name in hosting::PRIMARY.into_iter().filter_map(Class::subtype) {
                if ice.ice_has_type(name)
                    || prepaid
                        && !seat
                            .view
                            .offers
                            .iter()
                            .any(|a| a.mode.as_deref() == Some(name))
                {
                    continue;
                }
                let mut changed = ice.clone();
                hosting::grant_class(&mut changed, name);
                // The grant doesn't answer any rows alone. Require a full
                // purchase under the modified types, with the same target
                // restrictions, strength and finite accounts as usual.
                for mut p in self.purchases(&changed, increases) {
                    if p.tool.is_none() || p.price.subtype {
                        continue;
                    }
                    p.assistance.grant = Some(Grant { aid, name });
                    p.assistance.virus += virus;
                    p.assistance.spend.push((aid, 1));
                    out.push(p);
                }
            }
        }
        out
    }
    fn purchases(&self, ice: &Seen, increases: &Increases) -> Vec<Purchase> {
        let seat = self.seat;
        let cash = self.cash;
        let mut out = Vec::new();
        let strength = seat.ice_strength_for(ice, self.new_run);
        let n = if ice.can_lower_in_encounter() {
            self.pool.weaken.available(0).min(strength.max(0))
        } else {
            0
        };
        if n > 0
            && let Some(weaken) = ice
                .hosted
                .iter()
                .filter(|p| seat.retired.is_none_or(|gone| !crate::leaves_with(gone, p)))
                .filter_map(|p| weaken_to_remove(ice, strength, p))
                .filter(|&cost| cost > 0 && cost <= n)
                .min()
        {
            out.push(Purchase {
                tool: None,
                applied: 0,
                price: BreakCost::default(),
                weaken,
                assistance: Assist::default(),
            });
        }
        let rows = seat.breaks_needed_after(ice, self.launch_clicks);
        let mut options = Assist::options(ice, rows, &self.aids, seat);
        // Destroying the ice replaces all its rows. Only reductions may
        // precede it. Debit each single-use source in the same finite pool.
        let exposure =
            |grip, tags, fee| seat.exposed_tag_hit(grip, self.pool.clicks, cash - fee, tags);
        for (i, aid) in self.aids.iter().enumerate() {
            let Some(source) = aid.trash() else { continue };
            let (damage, added) = seat.unbroken_hit(ice);
            // A reserve test after credit loss can stop this run as
            // surely as an unconditional row. Run-only funds don't count.
            let indirect = seat.ice_threat(ice) < 75
                && damage <= self.pool.grip
                && ice.pool_pass().is_none_or(|pass| pass.available(cash));
            if indirect && !exposure(self.pool.grip - damage, added, 0) {
                continue;
            }
            for option in &options {
                if !option.spend.iter().all(|&(j, _)| self.aids[j].reduction()) {
                    continue;
                }
                let mut last = None;
                for weaken in 0..=n {
                    let Some((fee, tags)) =
                        disrupt::removal(ice, strength - option.reduction - weaken, source)
                    else {
                        continue;
                    };
                    if last == Some(tags) || indirect && exposure(self.pool.grip, tags, fee) {
                        continue;
                    }
                    last = Some(tags);
                    let mut assistance = option.clone();
                    assistance.spend.push((i, 1));
                    assistance.tags = tags;
                    out.push(Purchase {
                        tool: None,
                        applied: 0,
                        price: BreakCost {
                            credits: fee,
                            ordinary: fee,
                            ..Default::default()
                        },
                        weaken,
                        assistance,
                    });
                    if tags == 0 {
                        break;
                    }
                }
            }
        }
        // Clicks, cards from grip and a second source can cover disjoint
        // rows. The remaining resources belong to the whole approach.
        if !ice.printed_abilities_locked(&seat.view.runner)
            && let Some(d) = ice.live_text()
        {
            let click = d.ice.filter(|def| def.break_clicks > 0);
            let trash = d.modifiers.contains(&Modifier::BreakWithGrip);
            if click.is_some() || trash {
                for n in 0..options.len() {
                    let left = options[n].left(ice, rows);
                    for count in 1..=left {
                        let (cost, grip) = click.map_or((0, count as i64), |def| {
                            (
                                count.div_ceil(usize::from(def.break_count.max(1))) as i64
                                    * i64::from(def.break_clicks),
                                0,
                            )
                        });
                        if cost > self.pool.clicks || grip > self.pool.grip {
                            break;
                        }
                        options.push(options[n].printed(count, cost, grip));
                    }
                }
            }
        }
        let extra = options
            .iter()
            .any(|p| p.clicks > 0)
            .then(|| seat.extra_break_price())
            .flatten();
        for assistance in options {
            let left = assistance.left(ice, rows);
            if left > 0
                && left < rows
                && assistance.clicks > 0
                && let Some(fee) = extra
                && let Some(boost) = assistance.spend.iter().try_fold(0i64, |sum, &(i, _)| {
                    self.aids[i]
                        .boost_price(strength - assistance.reduction)
                        .map(|n| sum + n)
                })
            {
                // Buying one native or granted break opens successive
                // partial-break offers. Do not refresh the opener.
                let ordinary = fee * left as i64;
                out.push(Purchase {
                    tool: None,
                    applied: 0,
                    price: BreakCost {
                        grip: assistance.discards,
                        credits: ordinary + boost,
                        ordinary,
                        ..Default::default()
                    },
                    weaken: 0,
                    assistance: assistance.clone(),
                });
            }
            if left == 0 {
                let Some(credits) = assistance.spend.iter().try_fold(0i64, |sum, &(idx, _)| {
                    self.aids[idx]
                        .boost_price(strength - assistance.reduction)
                        .map(|n| sum + n)
                }) else {
                    continue;
                };
                out.push(Purchase {
                    tool: None,
                    applied: 0,
                    price: BreakCost {
                        grip: assistance.discards,
                        credits,
                        ..Default::default()
                    },
                    weaken: 0,
                    assistance,
                });
                continue;
            }
            for (tool, (source, updated)) in self.tools.iter().enumerate() {
                let piece = updated.as_deref().unwrap_or(*source);
                if assistance
                    .spend
                    .iter()
                    .any(|&(i, _)| self.aids[i].power > 0 && self.aids[i].uid == piece.uid)
                {
                    continue;
                }
                let mut previous = None;
                let prior = EarlierBreaks {
                    increase: increases.on(piece),
                    run_event: self.run_event,
                    new_run: self.new_run,
                    ..Default::default()
                };
                for weaken in 0..=n {
                    let adjusted = strength - assistance.reduction - weaken;
                    let quote = if self.pool.remaining[tool].shared {
                        shared_price(
                            piece,
                            ice,
                            seat.breaker_strength_for(piece, ice, prior),
                            adjusted,
                            left,
                        )
                    } else {
                        seat.break_cost_with_grip(piece, ice, adjusted, left, prior, self.pool.grip)
                    };
                    let Some(mut price) = quote else {
                        continue;
                    };
                    price.grip += assistance.discards;
                    if previous == Some(price) {
                        continue;
                    }
                    previous = Some(price);
                    let item = Purchase {
                        tool: Some(tool),
                        applied: prior.increase,
                        price,
                        weaken,
                        assistance: assistance.clone(),
                    };
                    if self.pool.quote(&item).is_some() {
                        out.push(item);
                    }
                }
            }
        }
        out
    }

    fn payment(&self, p: &Purchase, focus: Option<&str>) -> Payment<'a> {
        let support = || p.assistance.spend.iter().map(|(i, _)| &self.aids[*i]);
        let opener = support()
            .filter(|t| !t.reduction() && t.trash().is_none() && t.grant().is_none())
            .min_by_key(|t| t.conditional());
        Payment {
            tool: p.tool.map(|i| self.tools[i].0.uid.as_str()),
            print: p.tool.and_then(|i| self.tools[i].0.id),
            applied: p.applied,

            grant: p.assistance.grant.map(|g| (self.aids[g.aid].uid, g.name)),
            opener: opener
                .filter(|t| !t.conditional() || p.tool.is_none())
                .map(|t| t.uid),
            printed: p.assistance.printed,
            clicks: p.assistance.clicks,
            partial: (opener.is_some() || p.assistance.printed) && p.tool.is_some(),
            remove: support()
                .filter(|t| t.reduction())
                .min_by_key(|t| Some(t.uid) != focus)
                .map(|t| t.uid),
            trash: support().find(|t| t.trash().is_some()).map(|t| t.uid),
            tags: p.assistance.tags,
            weaken: p.weaken,
            price: p.price,
            power: p.price.power
                + p.assistance
                    .spend
                    .iter()
                    .map(|&(i, n)| self.aids[i].power * n as i64)
                    .sum::<i64>(),
        }
    }
}
impl Pool {
    fn reserved(&self) -> i64 {
        self.weaken.reserved()
            + self.aids.iter().map(|a| a.stock.reserved()).sum::<i64>()
            + self
                .remaining
                .iter()
                .map(|b| b.stock.reserved())
                .sum::<i64>()
    }

    fn quote(&self, p: &Purchase) -> Option<BreakCost> {
        let mut price = p.price;
        let mut reserved = self.reserved();
        if !self.weaken.reserve(p.weaken, &mut reserved) {
            return None;
        }
        for &(index, n) in &p.assistance.spend {
            let aid = self.aids[index];
            if aid.uses < n as i64 || !aid.stock.reserve(aid.rate * n as i64, &mut reserved) {
                return None;
            }
        }
        if let Some(i) = p.tool {
            let account = self.remaining[i];
            if account.retired {
                return None;
            }
            price = account
                .ending
                .settle(price, account.power, account.stock.available(reserved));
        }
        (p.assistance.clicks <= self.clicks
            && price.virus + p.weaken + p.assistance.virus <= self.viruses
            && price.grip <= self.grip
            && p.tool.is_none_or(|i| {
                (self.remaining[i].shared
                    || price.virus <= self.remaining[i].stock.available(reserved))
                    && (!price.subtype || !self.remaining[i].changed)
                    && price.power <= self.remaining[i].power
            }))
        .then_some(price)
    }
    fn change(&mut self, p: &Purchase, direction: i64) {
        self.grip -= direction * p.price.grip;
        self.clicks -= direction * p.assistance.clicks;
        self.weaken.local -= direction * p.weaken;
        self.viruses -= direction * (p.weaken + p.price.virus + p.assistance.virus);
        if let Some(i) = p.tool {
            if !self.remaining[i].shared {
                self.remaining[i].stock.local -= direction * p.price.virus;
            }
            if p.price.retire {
                self.remaining[i].retired = direction > 0;
            }
            if p.price.subtype {
                self.remaining[i].changed = direction > 0;
            }
            self.remaining[i].power -= direction * p.price.power;
        }
        for (i, n) in &p.assistance.spend {
            let aid = &mut self.aids[*i];
            aid.uses -= direction * (*n as i64);
            aid.stock.local -= direction * (*n as i64) * aid.rate;
        }
    }
}

/// A sweep reserves its payoff before crossing. Single-run forecasts
/// may compare a shortfall (for example to plan an economy click), but
/// only a funded line can be selected by the final traversal.
#[derive(Clone, Copy, Default)]
pub(super) enum Limit {
    #[default]
    Forecast,
    Funded,
}

impl Limit {
    fn charge(self, funds: &mut RouteFunds, bill: LayerCost) -> Option<i64> {
        match self {
            Self::Forecast => funds.project(bill),
            Self::Funded => funds.pay(bill),
        }
    }
}

#[derive(Clone, Eq, PartialEq, Hash)]
struct Position {
    stock: Pool,
    increases: Increases,
    held: Vec<i64>,
    pool: i64,
    temporary: i64,
    accounts: RunFunds,
}

struct Menu {
    projected: Option<Box<Seen>>,
    initial: Vec<Purchase>,
}

#[derive(Default)]
struct Search<'a> {
    limit: Limit,
    layers: Vec<&'a Seen>,
    charges: Vec<Crossing<'a>>,
    exchange: Option<Exchange>,
    spare_weaken: i64,
    best: Option<Total>,
    visited: Vec<std::collections::HashMap<Position, Total>>,
    choices: Vec<Option<Purchase>>,
    current: Vec<Option<Purchase>>,
}

impl<'a> Search<'a> {
    fn visit(
        &mut self,
        pricing: &Budget<'a>,
        budget: &mut Pool,
        menus: &[Menu],
        sum: Total,
        mut funds: RouteFunds<'a>,
        mut cursor: usize,
    ) {
        if self.best.is_some_and(|best| {
            self.exchange
                .as_ref()
                .map_or(sum >= best, |e| e.price(sum) >= e.price(best))
        }) {
            return;
        }
        let Some((next, rest)) = menus.split_first() else {
            self.best = Some(sum);
            self.spare_weaken = budget
                .weaken
                .available(budget.reserved())
                .min(budget.viruses);
            self.choices.clone_from(&self.current);
            return;
        };
        let layer = self.layers[self.current.len()];
        while let Some(&step) = self.charges.get(cursor) {
            cursor += 1;
            if matches!(step, Crossing::Layer(ice) if ice.uid == layer.uid) {
                break;
            }
            if funds.advance(step, self.limit).is_none() {
                return;
            }
        }
        // Requote only when a prior purchase survived. A fixed table of
        // prices would charge for the same strength at every layer.
        let adjusted = funds
            .increases
            .any()
            .then(|| pricing.options(next.projected.as_deref().unwrap_or(layer), &funds.increases));
        let next = adjusted.as_ref().unwrap_or(&next.initial);
        // Equal remaining balances at the same layer have the same
        // continuations, independent of how earlier ice was broken.
        if next.len() > 1 && !rest.is_empty() {
            let visited = &mut self.visited[rest.len()];
            let state = Position {
                stock: budget.clone(),
                increases: funds.increases.clone(),
                held: funds.held.balances(),
                pool: funds.pool,
                temporary: funds.temporary,
                accounts: funds.visits.accounts.clone(),
            };
            if visited.get(&state).is_some_and(|&prev| prev <= sum) {
                return;
            }
            visited.insert(state, sum);
        }
        let mut available = false;
        for p in next {
            let Some(price) = budget.quote(p) else {
                continue;
            };
            let mut chosen = p.clone();
            chosen.price = price;
            // Price the same physical activation replayed by this layer.
            // Different balances can make equal gross prices diverge later.
            let mut remaining = funds.clone();
            let bill = if let Some(tool) = p.tool {
                LayerCost::ability(layer, pricing.tools[tool].0, price)
            } else {
                LayerCost::bypass(price.credits)
            };
            let Some(net) = self.limit.charge(&mut remaining, bill) else {
                continue;
            };
            remaining
                .increases
                .buy(pricing.seat, bill, !pricing.new_run);
            available = true;
            budget.change(&chosen, 1);
            self.current.push(Some(chosen));
            self.visit(
                pricing,
                budget,
                rest,
                Total {
                    blocked: sum.blocked,
                    tags: sum.tags + p.assistance.tags,
                    credits: sum.credits + net,
                    gross: sum.gross + price.credits,
                    clicks: sum.clicks + p.assistance.clicks,
                    grip: sum.grip + p.price.grip,
                    activations: sum.activations
                        + p.weaken
                        + price.power
                        + price.virus
                        + i64::from(price.retire)
                        + p.assistance
                            .spend
                            .iter()
                            .map(|(_, n)| *n as i64)
                            .sum::<i64>(),
                },
                remaining,
                cursor,
            );
            budget.change(&self.current.pop().unwrap().unwrap(), -1);
        }
        if !available {
            self.current.push(None);
            self.visit(
                pricing,
                budget,
                rest,
                Total {
                    blocked: sum.blocked + 1,
                    ..sum
                },
                funds,
                cursor,
            );
            self.current.pop();
        }
    }
}

impl Seat<'_> {
    /// A projected face with an installed UID keeps that copy's
    /// counters. Replace its old face so the route spends them once.
    pub(crate) fn rig_with<'a>(
        &'a self,
        install: Option<&'a Seen>,
    ) -> impl Iterator<Item = &'a Seen> {
        self.rig()
            .filter(move |p| {
                install.is_none_or(|q| !std::ptr::eq(*p, q) && (q.uid.is_empty() || q.uid != p.uid))
            })
            .chain(install)
    }

    pub(crate) fn has_grip_breaker(&self) -> bool {
        self.rig().filter_map(|p| p.live_text()).any(uses_grip)
    }

    #[cfg(test)]
    pub(crate) fn allocation<'a>(
        &'a self,
        layers: impl Iterator<Item = &'a Seen>,
        grip: i64,
        available: Option<i64>,
    ) -> Option<Plan<'a>> {
        self.allocate_route(layers, grip, available, self.clicks)
    }

    #[cfg(test)]
    pub(crate) fn allocate_route<'a>(
        &'a self,
        layers: impl Iterator<Item = &'a Seen>,
        grip: i64,
        available: Option<i64>,
        clicks: i64,
    ) -> Option<Plan<'a>> {
        let funds = RouteFunds::new(
            available.unwrap_or(self.view.runner.credits),
            0,
            AbilityFunds::default(),
        );
        self.allocate_prepared(
            layers,
            grip,
            if available.is_some() {
                Bank::Cash(&funds)
            } else {
                Bank::Passage(&funds)
            },
            clicks,
            None,
            BreakGoal::Pass,
        )
    }

    pub(crate) fn allocate_prepared<'a>(
        &'a self,
        layers: impl Iterator<Item = &'a Seen>,
        grip: i64,
        bank: Bank<'_>,
        clicks: i64,
        install: Option<&'a Seen>,
        goal: BreakGoal,
    ) -> Option<Plan<'a>> {
        // A manually paid boost or break needs the same grip budget
        // before the run and at the encounter, even on the lower tiers.
        if self.level != ARCHITECT
            && (self.corp()
                || !self
                    .rig_with(install)
                    .any(|p| p.live_text().is_some_and(uses_grip)))
        {
            return None;
        }
        let funds = match bank {
            Bank::Live(_, funds)
            | Bank::Launch(_, funds)
            | Bank::Passage(funds)
            | Bank::Sweep(funds, _)
            | Bank::Defense { funds, .. } => funds,
            #[cfg(test)]
            Bank::Cash(funds) => funds,
        };
        let immediate = match bank {
            Bank::Live(..) => true,
            #[cfg(test)]
            Bank::Cash(_) => true,
            _ => false,
        };
        let retired = match bank {
            Bank::Defense { retired, .. } => retired,
            _ => None,
        };
        let rig = || {
            self.rig_with(install)
                .filter(|p| retired.is_none_or(|q| !crate::leaves_with(q, p)))
        };
        let mut budget = Budget {
            seat: self,
            cash: funds.pool,
            new_run: matches!(bank, Bank::Sweep(..)) || !self.access_scope.current_run(),
            // Only launch carries the true post-setup click count. Other
            // callers may reserve clicks they still stand to lose.
            launch_clicks: matches!(bank, Bank::Launch(..)).then_some(clicks),
            run_event: matches!(bank, Bank::Defense { event: true, .. }),
            aids: Vec::new(),
            tools: Vec::new(),
            pool: Pool {
                viruses: rig().map(|p| p.counters.virus).sum(),
                grip,
                clicks: clicks.max(0),
                weaken: Supply::default(),
                remaining: Vec::new(),
                aids: Vec::new(),
            },
        };
        let mut limited = false;
        if let Some(aid) = IdentityText::main(&self.view.runner).and_then(Aid::identity) {
            budget.pool.aids.push(AidBalance {
                uses: aid.uses as i64,
                rate: 0,
                stock: Supply::default(),
            });
            budget.aids.push(aid);
        }
        let mut sacrifice = false;
        let added = match bank {
            Bank::Defense { site, .. } | Bank::Launch(site, _) => install
                // A changed attack face with the same UID is not an installation.
                .filter(|p| p.uid.is_empty() || !self.view.faceup_rig(None).any(|q| q.uid == p.uid))
                .map(|p| (p, site)),
            _ => None,
        };
        for piece in rig().filter(|p| !p.suppressed) {
            let Some(d) = rules(piece) else {
                continue;
            };
            let stock = Supply {
                local: piece.counters.virus,
                donor: Self::virus_donor(piece, rig()).map_or(0, |p| p.counters.virus),
            };
            if weakener(d) {
                budget.pool.weaken.local += stock.local;
                budget.pool.weaken.donor = budget.pool.weaken.donor.max(stock.donor);
            }
            if let Some(aid) = Aid::active(piece, d, self, stock.available(0), funds.available()) {
                // Every such breaker draws from one common set of sacrifices.
                if d.modifiers.iter().any(|m| {
                    matches!(m,Modifier::ManualBreak(x)
                    if x.cost==trace7_rules::cards::ice::InterfaceCost::TrashInstalled)
                }) && std::mem::replace(&mut sacrifice, true)
                {
                    continue;
                }
                budget.pool.aids.push(AidBalance {
                    uses: aid.uses as i64,
                    rate: aid.virus,
                    stock,
                });
                budget.aids.push(aid);
            }
            if !goal.allows(piece) || self.break_locked(&piece.uid) {
                continue;
            }
            let shared = viruses::can_spend_shared(d);
            if !shared
                && d.breaker.is_none()
                && piece
                    .declared
                    .and_then(|class| rig::declared_breaker(d, class))
                    .is_none()
            {
                continue;
            }
            let ending = retention::Ending::of(piece);
            limited |= ending != retention::Ending::Keep
                || piece
                    .pump_profile
                    .or_else(|| piece.id.map(trace7_rules::run::PumpProfile::printed))
                    .is_some_and(|p| {
                        p.during_encounter(
                            !budget.new_run,
                            piece.id.is_some_and(|id| self.extends_first(id)),
                        ) != trace7_rules::run::BoostDuration::Encounter
                    })
                || shared
                || d.encounter_subtype_fee.is_some()
                || d.breaker.is_some_and(|b| {
                    b.pump.counter().is_some()
                        || matches!(b.payment, BreakPayment::Power(_) | BreakPayment::Virus(_))
                })
                || uses_grip(d);
            let updated = added
                .filter(|(p, _)| !std::ptr::eq(*p, piece))
                .and_then(|(p, site)| {
                    self.companion_after_install(piece, p, retired.or(self.retired), site)
                });
            limited |= updated.is_some();
            budget.tools.push((piece, updated.map(Box::new)));
            budget.pool.remaining.push(Balance {
                ending,
                retired: false,
                changed: piece.encounter_subtype_spent,
                shared,
                stock,
                power: piece.counters.power,
            });
        }
        let mut ordinary = budget.aids.is_empty()
            && (!limited && budget.pool.weaken.available(0) == 0 || budget.tools.is_empty());
        let mut charges = Vec::new();
        let held = &funds.held;
        let mut steps = Vec::new();
        let mut selected = Vec::new();
        let mut menus = Vec::new();
        let mut entry = 0;
        let removal = budget.aids.iter().any(|t| t.trash().is_some());
        let grant = budget.aids.iter().any(|a| a.grant().is_some());
        for layer in layers {
            let projected;
            let ice = if layer.rezzed && layer.id.is_some() {
                layer
            } else if let Bank::Defense { site, .. } = bank
                && let Some(id) = layer.print()
            {
                // Preserve printed rows on a proposal. Its public strength
                // includes the server and advancement bonuses.
                if ordinary
                    && budget.pool.weaken.available(0) == 0
                    && !layer
                        .live_text()
                        .is_some_and(|d| d.modifiers.contains(&Modifier::BreakWithGrip))
                    && self.extra_break_price().is_none()
                {
                    continue;
                }
                projected = self.rez_layer(layer, id, site);
                &projected
            } else if (removal || grant)
                && !self.corp()
                && !layer.rezzed
                && let Bank::Live(site, _) | Bank::Launch(site, _) = bank
                && let Some(id) = layer.print()
                && layer
                    .rez_cost
                    .unwrap_or_else(|| i64::from(id.card().cost.unwrap_or(0)))
                    <= self.view.corp.credits
            {
                projected = self.rez_layer(layer, id, site);
                &projected
            } else {
                continue;
            };
            if self
                .view
                .run
                .as_ref()
                .and_then(|r| r.ice.as_ref())
                .is_none_or(|current| current.uid != ice.uid)
            {
                let fee = LayerCost::enter(ice).total();
                entry += fee;
                if fee > 0 {
                    charges.push(Crossing::Fee(fee));
                }
            }
            if self.breaks_needed_after(ice, budget.launch_clicks) == 0 {
                continue;
            }
            if ordinary
                && (budget.pool.weaken.available(0) > 0 && !ice.hosted.is_empty()
                    || ice
                        .live_text()
                        .is_some_and(|d| d.modifiers.contains(&Modifier::BreakWithGrip))
                    || matches!(
                        ice.printed_break(&self.view.runner),
                        Some(trace7_rules::cards::ice::PrintedBreak::Clicks { .. })
                    ) && self.extra_break_price().is_some())
            {
                ordinary = false;
            }
            if ordinary {
                continue;
            }
            // A single limited activation can cover the remaining stop
            // when a trash row has no target. Include a planned install
            // before deciding whether that row can safely resolve.
            let exposed = self.targetless_trashes(ice, install);
            if exposed
                .as_ref()
                .is_some_and(|p| self.breaks_needed_after(p, budget.launch_clicks) == 0)
            {
                continue;
            }
            let mut options = budget.options(exposed.as_ref().unwrap_or(ice), &funds.increases);
            if options.is_empty() {
                continue;
            }
            if steps.is_empty() && immediate {
                let funded = |p: &Purchase| {
                    let bill = budget.payment(p, None).bill(layer);
                    bill.eligible(held) && bill.ordinary(held) <= funds.available()
                };
                if options.iter().any(funded) {
                    options.retain(funded);
                }
            }
            charges.push(Crossing::Layer(layer));
            selected.push(layer);
            steps.push(layer.uid.as_str());
            menus.push(Menu {
                projected: exposed
                    .or_else(|| (!std::ptr::eq(ice, layer)).then(|| ice.clone()))
                    .map(Box::new),
                initial: options,
            });
        }
        if steps.is_empty() {
            return None;
        }
        let exchange = if let Bank::Live(site, _) | Bank::Launch(site, _) = bank
            && (removal
                || menus.iter().any(|m| {
                    m.initial.len() > 1 && m.initial.iter().any(|p| p.assistance.clicks > 0)
                })) {
            let steal = self.known_steal_cost(site).unwrap_or_default();
            let spendable = (funds.available() - entry - steal.credits).max(0);
            Some(Exchange {
                spendable,
                spare_clicks: (clicks - steal.clicks).max(0),
                surplus: (spendable - self.cash_reserve()).max(0),
                click_value: i64::from(self.click_repayment(1) == 0),
            })
        } else {
            None
        };
        let mut search = Search {
            limit: if matches!(bank, Bank::Sweep(..)) {
                Limit::Funded
            } else {
                Limit::Forecast
            },
            layers: selected,
            charges: match bank {
                Bank::Sweep(_, steps) => steps.to_vec(),
                _ => charges,
            },
            exchange,
            visited: vec![Default::default(); menus.len()],
            ..Search::default()
        };
        search.visit(
            &budget,
            &mut budget.pool.clone(),
            &menus,
            Total::default(),
            funds.clone(),
            0,
        );
        search.best?;
        let focus = self.view.focus.as_ref().map(|f| f.uid.as_str());
        Some(Plan {
            spare_weaken: search.spare_weaken,
            debits: budget.debits(&steps, &search.choices, rig),
            trashes: steps
                .iter()
                .zip(&search.choices)
                .flat_map(|(&ice, option)| {
                    option
                        .iter()
                        .flat_map(|p| &p.assistance.spend)
                        .map(move |&(i, _)| (ice, i))
                })
                .filter_map(|(ice, i)| {
                    let aid = &budget.aids[i];
                    (aid.reduction() || aid.trash().is_some()).then_some((ice, aid.uid))
                })
                .chain(steps.iter().zip(&search.choices).filter_map(|(&ice, p)| {
                    let p = p.as_ref()?;
                    p.price
                        .retire
                        .then(|| (ice, budget.tools[p.tool.unwrap()].0.uid.as_str()))
                }))
                .collect(),
            layers: steps
                .into_iter()
                .zip(
                    search
                        .choices
                        .into_iter()
                        .map(|p| p.map(|p| budget.payment(&p, focus))),
                )
                .collect(),
        })
    }

    pub(crate) fn encounter_payment<'a>(
        &'a self,
        ice: &'a Seen,
        goal: BreakGoal,
    ) -> Option<Payment<'a>> {
        let run = self.view.run.as_ref()?;
        let s = self.server(&run.server);
        let inside = s.ice.iter().position(|p| p.uid == ice.uid)?;
        let bank = RouteFunds::live(self, s);
        let plan = self.allocate_prepared(
            std::iter::once(ice).chain(s.ice[..inside].iter().rev()),
            self.hand.len() as i64,
            Bank::Live(s, &bank),
            self.clicks,
            None,
            goal,
        )?;
        plan.layer(ice)?
    }

    /// Compare the same current-layer bill before and after an optional
    /// purchase during a paid ability. Don't reserve for an unfunded plan
    /// or assume a restricted credit can pay both bills.
    pub(super) fn strands_encounter(
        &self,
        price: i64,
        paid: &crate::accounts::InstallSpend,
    ) -> bool {
        let Some(run) = &self.view.run else {
            return false;
        };
        if self.view.pending_weakening <= 0 {
            return false;
        }
        let Some(mut ice) = run.ice.clone() else {
            return false;
        };
        ice.strength = ice.strength.map(|n| n - self.view.pending_weakening);
        let Some(pay) = self.encounter_payment(&ice, BreakGoal::Pass) else {
            return false;
        };
        let site = self.server(&run.server);
        let bill = pay.bill(&ice);
        let before = self.runner_funds(site);
        let after = self.with_payment(paid, |s| s.runner_funds(site));
        bill.ordinary(&before.program) <= before.ordinary
            && bill.ordinary(&after.program) > after.ordinary - price
    }

    pub(super) fn use_allocation(&self) -> Option<usize> {
        let run = self.view.run.as_ref()?;
        let ice = run.ice.as_ref()?;
        let pay = self.encounter_payment(ice, BreakGoal::Pass)?;
        let menu = &self.view.offers;
        let funds = self.runner_funds(self.server(&run.server));
        let funded = pay.bill(ice).ordinary(&funds.program) <= funds.ordinary;
        // Optional on-encounter removal resolves before paid abilities.
        if let Some(source) = self.view.focus.as_ref()
            && rules(source).and_then(tools::reduction).is_some()
        {
            return menu
                .iter()
                .position(|a| a.answer == Some(funded && pay.remove == Some(source.uid.as_str())));
        }
        if pay.trash.is_some() && (!funded || pay.remove.is_some() || run.phase != "encounter-ice")
        {
            return None;
        }
        if let Some(source) = pay.trash
            && pay.weaken == 0
        {
            return menu.iter().position(|a| {
                a.card.as_deref() == Some(source)
                    && a.kind == OfferKind::Ability
                    && a.direct_ability()
                        .is_some_and(|b| match (b.cost, b.encounter()) {
                            (Cost::TakeTags(_), Some(Encounter::Weaken(_))) => pay.tags > 0,
                            (Cost::TrashAndPay(_), Some(Encounter::TrashIce { .. })) => {
                                pay.tags == 0
                            }
                            _ => false,
                        })
            });
        }
        if pay.weaken > 0 {
            // Hold counters for a funded solution. An otherwise stranded
            // partial break can still be considered by the damage policy.
            if !funded {
                return None;
            }
            return self
                .view
                .offers
                .iter()
                .position(|a| a.kind == OfferKind::Ability && rules(a).is_some_and(weakener));
        }
        if let Some((source, name)) = pay.grant {
            if self.view.phase == "choice"
                && self.view.focus.as_ref().is_some_and(|f| f.uid == source)
            {
                return menu.iter().position(|a| a.mode.as_deref() == Some(name));
            }
            if run.phase != "encounter-ice" || !funded {
                return None;
            }
            return menu.iter().position(|a| {
                a.card.as_deref() == Some(source)
                    && a.direct_ability()
                        .is_some_and(|b| matches!(b.encounter(), Some(Encounter::GrantSubtype)))
            });
        }
        if let Some(source) = pay.opener {
            if run.phase != "encounter-ice" {
                return None;
            }
            return menu.iter().position(|a| {
                a.card.as_deref() == Some(source)
                    && (a.kind == OfferKind::Ability || a.auto_break)
                    && if pay.price.credits > 0 && pay.power > 0 && pay.tool.is_none() {
                        a.pump_strength > 0
                    } else {
                        a.pump_strength == 0 && (pay.power == 0 || a.credit_cost == 0)
                    }
            });
        }
        if pay.printed {
            return menu.iter().position(|a| {
                a.kind == OfferKind::RunnerAbility
                    && a.card.as_deref() == Some(&ice.uid)
                    && a.direct_break().is_some()
            });
        }
        let source = pay.tool?;
        if run.phase == "encounter-ice"
            && (pay.price.retire
                || pay.price.grip > 0
                || pay.price.virus > 0
                || pay.power > 0 && self.extra_break_price().is_some())
            && !menu
                .iter()
                .any(|a| a.auto_break && a.card.as_deref() == Some(source))
        {
            // Pump only during the encounter and only until a break
            // is offered. An early pump can consume the last grip
            // card needed for the actual break.
            let offered = || {
                menu.iter()
                    .enumerate()
                    .filter(|(_, a)| a.card.as_deref() == Some(source))
            };
            return offered()
                .find(|(_, a)| {
                    (a.direct_break().is_some()
                        || a.direct_ability().is_some_and(viruses::is_break))
                        && !(pay.power > 0
                            && a.direct_ability()
                                .is_some_and(|b| matches!(b.cost, Cost::TrashAndPay(_))))
                })
                .or_else(|| {
                    offered().find(|(_, a)| {
                        a.pump_strength > 0
                            || a.direct_ability().and_then(viruses::boost).is_some()
                            || pay.price.grip > 0 && a.direct_ability().is_some_and(grip_boost)
                    })
                })
                .map(|(index, _)| index);
        }
        if pay.partial {
            return menu
                .iter()
                .position(|a| a.card.as_deref() == Some(source) && a.direct_break().is_some());
        }
        menu.iter()
            .position(|a| a.auto_break && a.card.as_deref() == Some(source))
    }
}
