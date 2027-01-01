//! A scoring remote and the centrals draw on the same bank. Budget
//! recurring credits once, in encounter order, and never spend rez funds
//! on an advance or assume a facedown Runner card is a particular breaker.
mod events;
mod investment;
mod pressure;
mod profile;
pub(super) use profile::IceProfile;
mod reactions;
mod reserve;
mod retry;
mod shared;
mod tag;
use super::*;
use trace7_rules::cards::{
    Event,
    ability::{Cost, Encounter, Requirement},
    bonuses::Spend,
    effects,
    ice::BreakPayment,
    rez::Cost as RezCost,
};
use trace7_rules::observation::row::{Passage, PoolPass, Sequence};

struct FundedLayer<'a> {
    // The original slot owns its rez triggers. Both allocation and
    // individual break prices use the resulting defender.
    ice: &'a Seen,
    defender: std::borrow::Cow<'a, Seen>,
    quote: Option<&'a Offer>,
    price: i64,
}

#[test]
fn only_ordinary_rez_spending_reduces_the_inner_defenders_strength() {
    let card = |name: &str| Seen {
        id: Some(trace7_rules::id(name).unwrap()),
        uid: name.into(),
        ..Default::default()
    };
    let mut view = crate::tests::position(trace7_rules::Side::Corp, "action");
    view.corp.credits = 13;
    view.servers = vec![Server {
        id: "rd".into(),
        ice: vec![card("reboot_dark_pool"), card("ice_wall")],
        root: vec![Seen {
            rezzed: true,
            ..card("mumba_temple")
        }],
        ..Default::default()
    }];
    let memory = crate::Memory::default();
    for (recurring, due, strength) in [(0, 1, 2), (1, 0, 3)] {
        view.servers[0].root[0].counters.credit = recurring;
        let seat = Seat::new(&view, &memory, crate::Context::default());
        let (layers, _) = seat.funded_layers(
            seat.server("rd"),
            13,
            Layer::Current,
            &mut RezFunds::default(),
        );
        assert_eq!(layers.len(), 2);
        assert_eq!((layers[0].price, layers[1].price), (due, 3));
        assert_eq!(layers[1].defender.strength, Some(strength));
        assert!(!layers[1].ice.rezzed);
    }
}

/// A single-use break targeting marked ice is an installable answer, but
/// one proposed copy cannot be assigned to two layers of the same route.
pub(super) fn marked_break(id: PrintId) -> Option<(usize, i64)> {
    definition(id)?.abilities.iter().find_map(|a| {
        let Some(Requirement::MarkedIce(_)) = a.requirement else {
            return None;
        };
        let Cost::TrashAndPay(n) = a.cost else {
            return None;
        };
        let Encounter::Break { count, .. } = a.encounter()? else {
            return None;
        };
        Some((usize::from(count), i64::from(n)))
    })
}

pub(super) fn fee(p: &Seen) -> i64 {
    if p.rezzed {
        0
    } else {
        p.rez_cost
            .or_else(|| printed(p)?.cost.map(i64::from))
            .unwrap_or(0)
            .max(0)
    }
}

/// Resolve each hypothetical rez against a private copy of the available
/// accounts. A declined purchase cannot change the next layer's funds.
#[derive(Default)]
struct RezFunds {
    // Only cross-server accounts can already have been drawn down by
    // an earlier approach. Local balances belong to their own room.
    earlier: i64,
    shared: i64,
    accounts: Option<Vec<(bool, trace7_rules::cards::bonuses::Recurring, i64)>>,
}

impl RezFunds {
    fn spend(
        &mut self,
        seat: &Seat<'_>,
        site: &Server,
        ice: &Seen,
        quote: Option<&Offer>,
        before: i64,
        defer: impl FnOnce(i64) -> bool,
    ) -> Option<i64> {
        let price = quote.map_or_else(|| fee(ice), |offer| offer.credit_cost);
        if price == 0 || ice.id.is_none() {
            return (before >= price).then_some(price);
        }
        let card = ice.id?;
        let accounts = self.accounts.get_or_insert_with(|| {
            let mut earlier = self.earlier;
            seat.view
                .servers
                .iter()
                .flat_map(|s| {
                    s.root_contents()
                        .filter(|p| p.rezzed && !p.suppressed && p.counters.credit > 0)
                        .filter_map(move |p| {
                            Some((
                                s.id == site.id,
                                rules(p)?.bonuses.recurring?,
                                p.counters.credit,
                            ))
                        })
                })
                .map(|(here, r, balance)| {
                    let shared = (r.accepts)(Spend::Rez { card, here: false });
                    let used = if shared { balance.min(earlier) } else { 0 };
                    earlier -= used;
                    (here, r, balance - used)
                })
                .collect()
        });
        let spent = quote.map_or_else(
            || {
                let pooled = accounts
                    .iter()
                    .filter(|(here, r, _)| (r.accepts)(Spend::Rez { card, here: *here }))
                    .map(|(_, _, n)| *n)
                    .sum::<i64>();
                (price - pooled).max(0)
            },
            Offer::rez_pool_cost,
        );
        if spent > before || (quote.is_none() && spent > 0 && defer(before - spent)) {
            return None;
        }
        let mut from_cards = price - spent;
        for (here, r, balance) in accounts {
            if (r.accepts)(Spend::Rez { card, here: *here }) {
                let used = from_cards.min(*balance);
                *balance -= used;
                if (r.accepts)(Spend::Rez { card, here: false }) {
                    self.shared += used;
                }
                from_cards -= used;
            }
        }
        Some(spent)
    }
}

pub(super) fn stop(p: &Seen) -> bool {
    !p.suppressed
        && p.forecast_rows(None)
            .iter()
            .any(|r| r.unresolved() && (r.effect.end == Some("run") || r.effect.no_steal))
}

/// Resolve only the plain consequences the defender can account for
/// without opponent choices. Earlier tags can enable a later damage row.
fn pass_damage(ice: &Seen, runner: &Player) -> Option<i64> {
    let bonus = Seat::incomplete_damage(ice);
    let mut total = bonus;
    let mut sequence = Sequence::new(runner);
    for row in ice.forecast_rows(None).iter().filter(|r| r.unresolved()) {
        let hit = sequence.fire(row);
        match hit.passage {
            Passage::Tags(_) | Passage::Damage { .. } | Passage::Dormant => total += hit.damage,
            _ if bonus > 0 && row.effect.end.is_none() => total += hit.damage,
            _ => return None,
        }
    }
    (total > 0).then_some(total)
}

/// Reserve a one-shot tool for every live instruction except plain hits
/// and optional effects. A broken tag row cannot enable later damage.
fn partial_break(ice: &Seen, runner: &Player) -> (usize, i64) {
    if Seat::incomplete_damage(ice) > 0 {
        return (
            ice.forecast_rows(None)
                .iter()
                .filter(|r| r.unresolved())
                .count(),
            0,
        );
    }
    let mut needed = 0;
    let mut hits = 0;
    for row in ice.forecast_rows(None).iter().filter(|r| r.unresolved()) {
        let hit = Sequence::new(runner).fire(row);
        match hit.passage {
            Passage::Damage {
                jack_out: false, ..
            } => hits += hit.damage,
            Passage::Optional | Passage::Dormant => (),
            _ => needed += 1,
        }
    }
    (needed, hits)
}

#[test]
fn projected_tag_gains_enable_damage_without_counting_tagged_status_as_a_tag() {
    let ice = |name| Seen {
        id: Some(trace7_rules::id(name).unwrap()),
        ..Seen::default()
    };
    let mut runner = Player::default();
    // Jaguarundi gives a tag before the core damage.
    assert_eq!(pass_damage(&ice("jaguarundi"), &runner), Some(1));
    // Doomscroll's own tag needs one more to enable the final two damage.
    runner.always_tagged = true;
    assert_eq!(pass_damage(&ice("doomscroll"), &runner), Some(1));
    runner.additional_tags = 1;
    assert_eq!(pass_damage(&ice("doomscroll"), &runner), Some(3));
}

#[test]
fn projected_passage_counts_grants_and_replacements_in_the_active_sequence() {
    let id = trace7_rules::id("doomscroll").unwrap();
    let mut ice = Seen {
        id: Some(id),
        subs: trace7_rules::observation::row::printed_rows(id, None),
        ..Default::default()
    };
    let runner = Player::default();
    // The printed tag and granted tag together activate the last hit.
    let mut grant = ice.subs[0].clone();
    grant.granted = true;
    ice.subs.insert(0, grant);
    assert_eq!(pass_damage(&ice, &runner), Some(3));
    // Breaking both tag rows leaves only the unconditional damage.
    assert_eq!(partial_break(&ice, &runner), (2, 1));
    ice.subs[0].broken = true;
    assert_eq!(pass_damage(&ice, &runner), Some(1));
    // Replacing the tag by a hit changes the outcome without changing length.
    ice.subs[0].broken = false;
    ice.subs[0].passage = ice.subs[2].passage;
    assert_eq!(pass_damage(&ice, &runner), Some(2));
    ice.subs[0].fired = true;
    assert_eq!(partial_break(&ice, &runner), (1, 1));
}

#[test]
fn projected_passage_credit_break_only_charges_live_rows() {
    let mut view = crate::tests::position(trace7_rules::Side::Corp, "action");
    let m = crate::Memory::default();
    let id = trace7_rules::id("n_pot").unwrap();
    let mut ice = Seen {
        id: Some(id),
        ..Default::default()
    };
    assert_eq!(
        Seat::new(&view, &m, crate::Context::default()).with_credit_break(&ice, None),
        Some(3)
    );
    view.runner.points = 3;
    let s = Seat::new(&view, &m, crate::Context::default());
    assert_eq!(s.with_credit_break(&ice, None), Some(6));
    ice.subs = trace7_rules::observation::row::printed_rows(id, Some(s.agenda_stats(0)));
    ice.subs[0].broken = true;
    assert_eq!(s.with_credit_break(&ice, None), Some(3));
    ice.subs[1].fired = true;
    assert_eq!(s.with_credit_break(&ice, None), Some(0));
}

#[test]
fn projected_passage_and_runner_routes_use_same_printed_break_permission() {
    let mut view = crate::tests::position(trace7_rules::Side::Corp, "action");
    let m = crate::Memory::default();
    let ice = |name| Seen {
        id: Some(trace7_rules::id(name).unwrap()),
        ..Default::default()
    };
    let f2p = ice("f2p");
    for (tagged, price) in [(false, Some(4)), (true, None)] {
        view.runner.always_tagged = tagged;
        let pilot = Seat::new(&view, &m, crate::Context::default());
        assert_eq!(pilot.with_credit_break(&f2p, None), price);
        assert_eq!(
            crate::runner::printed_break(&f2p, &view.runner),
            price.map(|p| (0, p))
        );
    }
    let mut ansel = ice("ansel_2_0");
    ansel.subs = trace7_rules::observation::row::printed_rows(ansel.id.unwrap(), None);
    assert_eq!(
        crate::runner::printed_break(&ansel, &view.runner),
        Some((4, 0))
    );
    ansel.subs[0].broken = true;
    ansel.subs[1].fired = true;
    assert_eq!(
        crate::runner::printed_break(&ansel, &view.runner),
        Some((2, 0))
    );
    ansel.suppressed = true;
    assert_eq!(crate::runner::printed_break(&ansel, &view.runner), None);
}

/// Tag pressure can originate before any breaks. Otherwise a layer counts
/// as a soft tag only when the remaining rows offer no harder consequence.
fn tag_layer(p: &Seen) -> bool {
    p.encounter_tag().is_some() || tag_rows(&p.forecast_rows(None))
}

fn tag_rows(rows: &[Row]) -> bool {
    let mut tags = false;
    for row in rows
        .iter()
        .filter(|r| r.unresolved() && r.passage != Passage::Dormant)
    {
        let risk = &row.effect;
        if matches!(row.passage, Passage::TagUnlessPay { .. })
            || !(risk.tag || risk.credit)
            || risk.end.is_some()
            || risk.trash
            || risk.no_steal
            || risk.damage.is_some()
            || risk.damage_per_tag
        {
            return false;
        }
        tags |= risk.tag;
    }
    tags
}

#[test]
fn projected_passage_scores_current_rows_and_keeps_encounter_tags() {
    let view = crate::tests::position(trace7_rules::Side::Corp, "action");
    let m = crate::Memory::default();
    let pilot = Seat::new(&view, &m, crate::Context::default());
    let ice = |name| {
        let id = trace7_rules::id(name).unwrap();
        Seen {
            id: Some(id),
            subs: trace7_rules::observation::row::printed_rows(id, None),
            ..Default::default()
        }
    };
    let mut guard = ice("tithe");
    assert_eq!(pilot.layer_threat(&guard, None), 0.6);
    guard.subs[1].broken = true;
    assert_eq!(pilot.layer_threat(&guard, None), 3.1);
    guard.subs[0].fired = true;
    assert_eq!(pilot.layer_threat(&guard, None), 0.);
    let mut tag = ice("matrix_analyzer");
    assert!(tag_layer(&tag));
    tag.subs[0] = ice("tithe").subs.remove(0);
    assert!(!tag_layer(&tag));
    let mut cost = ice("funhouse");
    cost.subs[0].broken = true;
    assert!(tag_layer(&cost));
    cost.suppressed = true;
    assert!(!tag_layer(&cost));
}

/// Physical slots in one observation. A synthetic route with a modified
/// copy cannot share a quote with its original, even if the UID matches.
#[derive(Default, Eq, PartialEq)]
pub(super) struct Position {
    server: usize,
    budget: i64,
    outer: Option<usize>,
}

#[derive(Clone, Copy)]
pub(super) struct Launch {
    pub prior_rez: i64,
    pub grip: i64,
    pub event: bool,
}

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub(super) struct Guard {
    /// Initiation is paid before spending the run purse. Kept separate
    /// from tolls to quote events, repeats and redirects on the same ice.
    pub entry: crate::runs::Entry,
    /// Projected defender purchases, when this wall already includes
    /// the cheaper of paying the flat fee and removing its source.
    pub defended: Option<crate::prizes::SiteTax>,
    /// Cross-server recurring credits used in addition to the ordinary bank.
    pub shared_rez: i64,
    pub grip: i64,
    pub paid: i64,
    pub tax: f64,
    pub stop: bool,
    /// This route may consume a finite tool or account. A later
    /// attempt cannot renew that payment without a fresh quote.
    pub single_use: bool,
    /// This funded route clears virus counters before the breach.
    pub purged: bool,
    pub no_spend: bool,
    // An install deterrent need not be a mandatory payment. Track the
    // part a Runner could instead pay in cards or in bioroid clicks.
    pub toll: i64,
    pub damage: i64,
    /// Damage that still fires when the subroutines are bypassed.
    pub passage: i64,
    /// Damage from rows with no available break on this route.
    pub forced_rows: i64,
    pub shield_used: bool,
    pub damage_tax: f64,
    pub bioroid: i64,
    pub bioroid_tax: f64,
    pub forced_clicks: i64,
    /// Included in forced clicks. Only the first attempt can lose this layer.
    pub retries: i64,
    pub breaker_cash: i64,
    pub gate: Option<(i64, i64)>,
}

impl Guard {
    pub(super) fn mandatory_damage(self) -> i64 {
        self.passage + self.forced_rows
    }

    /// A Runner can accept optional hits to keep reaching cards. Count
    /// actual credit and click payments when deciding whether a layer
    /// can stop those visits or slow a virus rebuilding its counters.
    pub(super) fn mandatory_cost(self) -> Self {
        Self {
            tax: self.toll as f64 + self.entry_rank(),
            ..self
        }
    }

    fn entry_rank(self) -> f64 {
        let fee = self.entry.visits(1, true, true);
        fee.credits as f64 + 1.5 * fee.clicks as f64
    }

    /// Price the ice separately from initiation and the approach toll. A bioroid
    /// without a breaker requires clicks even when cash is abundant.
    pub(super) fn passages(self) -> impl Iterator<Item = (i64, f64)> {
        let (gate, clicks) = self.gate.unwrap_or_default();
        let base = self.tax - self.entry_rank() - (gate as f64).min(clicks as f64 * 1.5);
        let common = (base - self.bioroid_tax - self.retries as f64).max(self.toll as f64);
        // A breaker can buy the outer rows while an inner layer still
        // requires clicks. Compare this mixed route with clicking both.
        let pay = (self.forced_clicks, common + self.breaker_cash as f64);
        let all = self.bioroid + self.retries;
        let click = (all > self.forced_clicks).then_some((all, common));
        std::iter::once(pay).chain(click)
    }
}

/// Hypothetical route changes share the same encounter order and rez
/// budget as the live route, without mutating an observation.
#[derive(Clone, Copy, Default)]
pub(super) enum Layer<'a> {
    #[default]
    Current,
    /// Compare an optional mass rez with the actual active layers, even
    /// when another layer could be rezzed for free or from a recurring pool.
    Rezzed,
    /// Evaluate one installed piece without spending tools at an outer
    /// layer or crediting server upgrades for the resulting stop.
    Alone(&'a Seen),
    /// Outermost first after applying public run-event changes.
    DuringRun {
        approaches: &'a [&'a Seen],
        skipped: &'a [&'a Seen],
    },
    Outside(&'a Seen),
    /// Only the layers inside the approached ice can still be rezzed.
    Inside(usize),
    Substitute {
        slot: &'a Seen,
        alternative: &'a Seen,
    },
}

/// Change only the set of breakers used for the route quote. Removing a
/// specific installed copy must leave other copies and alternatives live.
#[derive(Clone, Copy, Default)]
pub(super) enum Tools<'a> {
    #[default]
    Current,
    Install(&'a Seen),
    Without(&'a Seen),
    Swap {
        spare: &'a Seen,
        tool: &'a Seen,
    },
}

impl<'a> Layer<'a> {
    fn proposed(self) -> Option<&'a Seen> {
        match self {
            Self::Current
            | Self::Rezzed
            | Self::DuringRun { .. }
            | Self::Alone(_)
            | Self::Inside(_) => None,
            Self::Outside(p) | Self::Substitute { alternative: p, .. } => Some(p),
        }
    }
    fn skipped(self, ice: &Seen) -> bool {
        matches!(self, Self::DuringRun { skipped, .. } if skipped.iter().any(|p| p.uid == ice.uid))
    }

    pub(super) fn layers(self, site: &'a Server) -> impl Iterator<Item = &'a Seen> {
        self.approaches(site).filter(move |p| !self.skipped(p))
    }

    fn approaches(self, site: &'a Server) -> impl Iterator<Item = &'a Seen> {
        let outer = if let Self::Outside(p) | Self::Alone(p) = self {
            Some(p)
        } else {
            None
        };
        let n = match self {
            Self::Inside(index) => index,
            Self::Alone(_) | Self::DuringRun { .. } => 0,
            _ => site.ice.len(),
        };
        let changed = if let Self::DuringRun { approaches, .. } = self {
            approaches
        } else {
            &[]
        };
        outer.into_iter().chain(changed.iter().copied()).chain(
            site.ice
                .iter()
                .take(n)
                .rev()
                .filter(move |ice| !matches!(self, Self::Rezzed) || ice.rezzed)
                .map(move |original| match self {
                    Self::Substitute { slot, alternative } if std::ptr::eq(original, slot) => {
                        alternative
                    }
                    _ => original,
                }),
        )
    }
}

impl Seat<'_> {
    /// Estimate the cheapest way past the printed ice. Damage can be
    /// absorbed and a bioroid can be clicked even without a breaker.
    pub(super) fn install_threat(&self, p: &Seen, site: &Server) -> f64 {
        let projected = self
            .encounter_rows(
                p,
                &site.id,
                self.view.runner.hand_size,
                self.view.runner.tags,
            )
            .or_else(|| self.forecast_stop_rows(p, site))
            .or_else(|| self.project_hq_stop(p, None))
            .or_else(|| self.conditional_stop(p, self.view.runner.hand_size, Some(p)));
        let p = projected.as_ref().unwrap_or(p);
        let price = self
            .rig()
            .filter_map(|tool| {
                self.install_break(tool, p, site)
                    .map(|q| q.credits + if self.level == ARCHITECT { q.grip } else { 0 })
            })
            .min();
        let price = self.with_credit_break(p, price);
        self.layer_threat(p, price)
    }

    /// The ice itself may let a Runner pay to break individual rows.
    /// Forecast the live stops from their conditions, both on install and
    /// on an existing server. The remaining rows can be left unbroken.
    fn with_credit_break(&self, p: &Seen, other: Option<i64>) -> Option<i64> {
        let runner = &self.view.runner;
        let stats = self.agenda_stats(runner.hand_size);
        let Some((0, price)) = p.printed_break_price(runner, Some(stats)) else {
            return other;
        };
        Some(other.map_or(price, |old| old.min(price)))
    }

    fn install_break(
        &self,
        tool: &Seen,
        ice: &Seen,
        site: &Server,
    ) -> Option<crate::runner::BreakCost> {
        self.install_break_after(tool, ice, self.guard_quote(ice, site)?.encountered(), 0)
    }

    fn install_break_after(
        &self,
        tool: &Seen,
        ice: &Seen,
        strength: i64,
        increase: i64,
    ) -> Option<crate::runner::BreakCost> {
        let rows = ice
            .forecast_rows(None)
            .iter()
            .filter(|r| r.unresolved())
            .count();
        self.breaker_quote_after(tool, ice, strength, rows, increase)
    }

    /// The registered list can establish odds, never a card location.
    /// Count only tools whose installation and use fit before the run.
    pub(super) fn grip_answer_risk(&self, ice: &Seen, site: &Server) -> f64 {
        let Some(list) = self.opponent else { return 0. };
        let runner = &self.view.runner;
        if runner.hand_size == 0 {
            return 0.;
        }
        let mut answers = 0;
        for &id in list.keys() {
            if definition(id).and_then(|d| d.breaker).is_none() {
                continue;
            }
            let tool = self.grip_install(id).program(site);
            if self.install_break(&tool, ice, site).is_some_and(|q| {
                let held = self.runner_accounts(site).program;
                crate::encounter::LayerCost::ability(ice, &tool, q).ordinary(&held)
                    + i64::from(id.card().cost.unwrap_or(0))
                    <= runner.credits + 2
            }) {
                if self.memory.knowledge.held(id.name()) {
                    return 1.;
                }
                answers += usize::from(self.memory.knowledge.possible(self.opponent, id.name()));
            }
        }
        let size = runner.hand_size + runner.deck.max(0) as usize;
        horizon::sample(size, answers, runner.hand_size as f64)
    }

    fn layer_threat(&self, p: &Seen, price: Option<i64>) -> f64 {
        if !self.payable_layer(p, 0) {
            return 0.;
        }
        let runner = &self.view.runner;
        let rows = p.forecast_rows(Some(self.agenda_stats(runner.hand_size)));
        let active = || {
            rows.iter()
                .filter(|r| r.unresolved() && r.passage != Passage::Dormant)
        };
        let count = active().count();
        let forced_tag = p.encounter_tag().is_some();
        if count == 0 && !forced_tag {
            return 0.;
        }
        let price = price.unwrap_or(9).min(9) as f64;
        if matches!(
            p.printed_break(runner),
            Some(trace7_rules::cards::ice::PrintedBreak::Clicks { .. })
        ) {
            return price.min(if count >= 3 { 4.5 } else { 3.5 });
        }
        if active().any(|r| r.effect.end == Some("run") || r.effect.no_steal) {
            return price;
        }
        if let Some(fee) = self.passage_fee(p, &rows) {
            return price.min(fee as f64);
        }
        if let Some(pass) = PoolPass::from_rows(&rows) {
            let spare = if self.view.active.is_corp() && self.view.run.is_none() {
                3
            } else {
                0
            };
            return if pass.available(runner.credits + spare) {
                price.min(pass.loss as f64)
            } else {
                price
            };
        }
        if forced_tag || tag_rows(&rows) {
            let deterrent = if runner.effective_tags() >= 2 || near_win(runner, 3) {
                0.4
            } else if runner.tagged() || !self.tag_payoffs() {
                1.
            } else if forced_tag {
                3.
            } else {
                2.
            };
            // An encounter tag must be taken even if every row is broken.
            return if forced_tag {
                deterrent
            } else {
                price.min(deterrent)
            };
        }
        if active().any(|row| matches!(row.passage, Passage::TagUnlessPay { .. })) {
            return (price + 1.3).min(2.3);
        }
        let mut sequence = Sequence::new(runner);
        let hit = active()
            .map(|row| sequence.fire(row))
            .find(|hit| hit.damage > 0);
        let cap = if let Some(hit) = hit {
            match hit.passage {
                Passage::Damage { jack_out: true, .. } => {
                    if runner.hand_size >= 4 {
                        3.
                    } else {
                        5.
                    }
                }
                Passage::ConditionalStopOnHit => 1.9,
                // Even a free break must spend a finite counter or let the
                // Corp gain. This is a flat deterrent, not a toll.
                _ if hit.damage == 1 && active().any(|r| matches!(r.passage, Passage::Gain(_))) => {
                    return 0.6;
                }
                _ => 3.1,
            }
        } else if active().any(|r| {
            matches!(
                r.passage,
                Passage::PayOr { .. }
                    | Passage::CorpPayToContinue(_)
                    | Passage::EndUnlessNetDamage(_)
            )
        }) {
            3.3
        } else if active().any(|r| r.effect.trash) {
            2.7
        } else {
            0.9
        };
        price.min(cap)
    }

    /// Share the unrounded price between tactical planning and ordinary
    /// menu scoring. Only the tactical rank is rounded to tenths.
    pub(super) fn quoted_ice(&self, index: usize, face: &Card) -> f64 {
        self.estimates.ice.get_or_price(index, || {
            let offer = &self.view.offers[index];
            let room = self.server(offer.server.as_deref().unwrap_or_default());
            self.ice_install(offer, face, room)
        })
    }

    pub(super) fn ice_install(&self, action: &Offer, face: &Card, site: &Server) -> f64 {
        let Some(ice) = self
            .hand
            .iter()
            .find(|p| Some(&p.uid) == action.card.as_ref())
        else {
            return 0.;
        };
        self.ice_placement(
            ice,
            face,
            site,
            action.server.as_deref().unwrap_or_default(),
        )
    }

    pub(super) fn ice_placement(&self, ice: &Seen, face: &Card, site: &Server, name: &str) -> f64 {
        // Encounter grants can turn an otherwise redundant tag into a
        // hard stop. Use the same forecast as the approaching Runner.
        let projected =
            self.encounter_rows(ice, name, self.view.runner.hand_size, self.view.runner.tags);
        let ice = projected.as_ref().unwrap_or(ice);
        let bank = self.credits + self.clicks - 1;
        let price = i64::from(face.cost.unwrap_or(0));
        let count = site.ice.len() as i64;
        let payable = price <= bank - count;
        // Retain enough for the newly installed ice after paying for the
        // occupied ice slots. One future basic credit per click is available.
        if !payable
            && count >= 2
            && remote(site)
            && site.root_slots().is_empty()
            && self.view.phase == "action"
            && self.shared_hard_policy()
        {
            return 0.;
        }
        let guard = self.guard(site, bank);
        let defense = if guard.stop {
            guard.tax.max(9.)
        } else {
            guard.tax
        };
        let mut coverage = if self.redundant_tag(ice, site) {
            0.
        } else {
            self.added_defense(ice, site, bank)
        };
        let agendas = self.hand.iter().filter(agenda).count();
        let deployed = self
            .view
            .servers
            .iter()
            .any(|s| s.root_contents().any(agenda));
        let hard = self.level == ARCHITECT;
        let easy = self.level == APPRENTICE;
        let profile = self.ice_profile();
        let fortress = self.fortress();
        let attrition = hard && profile.attrition;
        // Income, an additional launch, and an exposed tag each
        // improve the trade even when the rig can pay to break.
        let (recurring, one_shot) = if hard && payable {
            self.investment_pressure(ice, site)
        } else {
            (0, 0)
        };
        let fee = coverage;
        coverage += (recurring + one_shot) as f64;
        // A single-use answer to the proposed layer cannot also
        // remove an inner stop. Buy the pair for a scoring window.
        if self.opponent.is_some()
            && self.removal_price(ice, site).is_some()
            && (!hard
                || !remote(site)
                || count == 0
                || guard.stop
                || !self.coverage_after(site, bank - count, Some(ice)).stop)
        {
            return 0.;
        }
        if hard
            && !deployed
            && !remote(site)
            && price + count <= self.credits
            && let Some(score) = self.stop_dive(site, ice)
        {
            return score;
        }
        if hard
            && !deployed
            && payable
            && self.opponent.is_some()
            && self.view.phase == "action"
            && !remote(site)
            && self.clicks == 1
            && let Some(score) = self.closing_relief(site, ice)
        {
            return score;
        }
        if hard
            && payable
            && !remote(site)
            && let Some(score) = self.protect_approach(site, ice, bank)
        {
            return score;
        }
        if remote(site) && self.expand_remotes() {
            if !site.ice.is_empty() {
                return 0.1;
            }
            let priority = if site.root_slots().is_empty() {
                // Advancement from occupied remotes also needs a scoring
                // lane. Set one aside before icing the next income asset.
                let reserve = self.shared_policy()
                    && self.own.is_some_and(|list| {
                        !list
                            .keys()
                            .any(|&id| definition(id).is_some_and(remotes::remote_income))
                    });
                let vacant = self
                    .view
                    .servers
                    .iter()
                    .filter(|s| remote(s) && !s.ice.is_empty() && s.root_slots().is_empty())
                    .take(2)
                    .count();
                if reserve && vacant > 0 || self.opponent.is_some() && vacant >= 2 {
                    return 0.;
                }
                if reserve && !deployed && agendas > 0 && coverage >= 1.3 && payable {
                    return 10.3;
                }
                6.6
            } else if self.cash_out_after_install() {
                9.7
            } else {
                8.8
            };
            return priority + coverage * 0.08;
        }
        // A card effect can grant a placement even without a budget to
        // rez it this turn. Price that shortfall below rather than spending
        // another action evaluating whether to buy the install itself.
        if self.opponent.is_some()
            && !payable
            && !(self.view.phase == "choice"
                && self
                    .view
                    .offers
                    .iter()
                    .any(|a| a.pick_purpose == Some(PickPurpose::Install)))
        {
            return 0.;
        }
        // Never finance a new central layer with the credits reserved
        // for the scoring server's next defense.
        if hard
            && self.opponent.is_some()
            && self.view.phase == "action"
            && matches!(name, "hq" | "rd")
            && let Some(room) = self
                .view
                .servers
                .iter()
                .find(|s| s.root_contents().any(agenda))
        {
            let cash = bank - self.guard(room, i64::MAX / 2).paid;
            if price + count > cash {
                return 0.;
            }
            // Keep HQ composition, the ice install fee and the Runner's
            // entire next turn in the same before/after comparison.
            if let Some(score) = self.central_relief(site, ice, cash) {
                return score;
            }
        }
        // Reinforcement refers to an additional layer. On an open
        // server the first layer is priced by standalone coverage instead.
        // Compare complete routes after paying the surcharge, which can
        // strand a previously affordable inner layer.
        let gain = (count > 0 && self.opponent.is_some() && self.view.phase == "action")
            .then(|| self.coverage_after(site, bank - count, Some(ice)).tax - defense);
        let red_team = self.installed("red_team");
        let mut score = match name {
            "rd" | "hq" => {
                let rd = name == "rd";
                let multi = self.installed_accesses(name) > 1.
                    || hard
                        && rd
                        && self.arrival_succeeds(name)
                        && self.rd_trash_program(None).is_some()
                    || self.growth_value(name, false) > 0
                    || rd
                        && self.rig().any(|p| {
                            p.live_text().is_some_and(|d| {
                                d.ai.iter().any(|h| {
                                    matches!(
                                        h,
                                        trace7_rules::cards::ai::Hint::Setup(
                                            trace7_rules::cards::ai::Setup::GrowingAccess
                                        )
                                    )
                                })
                            })
                        })
                    || self.stored_access(rd) > 0
                    || !rd && self.first_hq_bonus();
                let pressure = if rd {
                    multi
                } else {
                    agendas > 1 || (agendas > 0 && multi)
                };
                // Only the actual rig increases the chance of stealing now.
                // A listed event can still make a cheap route worth closing.
                let risk = if !hard {
                    None
                } else if rd {
                    self.rd_risk(self.installed_accesses(name) as usize)
                } else {
                    Some(self.hq_after_install())
                };
                let (hit, win) = risk.unwrap_or_default();
                let urgency = hit + win * 1.5;
                let repeat = if hard {
                    self.memory
                        .knowledge
                        .expected_extra_accesses(self.view, self.opponent, name)
                } else {
                    0.
                };
                if let Some(gain) = gain {
                    if gain <= 0. {
                        return 0.;
                    }
                    if hit > 0.
                        && defense <= 2.5
                        && gain >= 1.3
                        && coverage >= 2.
                        && (win > 0. || multi || repeat >= 0.5)
                    {
                        return 10. + urgency + gain.min(8.) * 0.15;
                    }
                }
                if !easy && rd && count == 0 && coverage >= 1.3 && payable && (multi || win >= 0.5)
                {
                    return (if risk.is_some() { 10. + urgency } else { 10.9 })
                        + coverage.min(8.) * 0.15;
                }
                if !rd
                    && hard
                    && defense < 3.
                    && coverage >= 2.
                    && payable
                    && (count == 0 || multi)
                    && (win > 0. || (hit >= 0.5 && (pressure || self.clicks == 1)))
                {
                    return 10. + urgency + coverage.min(8.) * 0.15;
                }
                // Once one central has two layers, close a remaining
                // open route before stacking more ice on the other.
                if hard
                    && self.view.mission.is_none()
                    && count == 0
                    && payable
                    && coverage >= 1.3
                    && self.server(if rd { "hq" } else { "rd" }).ice.len() >= 2
                {
                    return 9.6 + coverage.min(8.) * 0.08;
                }
                // Asset-heavy lists cannot depend on drawing a second layer.
                // Keep one ice for each productive central before stacking it.
                if profile.scarce_ice
                    && count < 2
                    && !(self.opponent.is_some() && self.expand_remotes())
                {
                    let priority = if count == 0 { 10.6 } else { 7.5 };
                    let hq = if rd {
                        0.
                    } else if agendas == 0 {
                        -2.
                    } else {
                        0.5
                    };
                    return priority + hq + coverage * 0.08;
                }
                let mut base: f64 = if !rd && agendas == 0 {
                    2.7
                } else if attrition {
                    8.
                } else if fortress {
                    if rd { 4.55 } else { 4.45 }
                } else if rd {
                    6.3
                } else {
                    6.25
                };
                if pressure && hard {
                    base += 1.1
                }
                if count > 0 {
                    base -= if hard {
                        if pressure && defense <= 10. {
                            0.5
                        } else if fortress {
                            1.3
                        } else {
                            2.5
                        }
                    } else if pressure && defense <= 4. {
                        1.5
                    } else {
                        3.2
                    };
                }
                if hard && defense <= 2.5 && count < 2 && coverage >= 3. && payable {
                    if rd {
                        if pressure || count > 0 {
                            base = base.max(if pressure { 8.3 } else { 6.1 })
                        }
                    } else {
                        let rush = !deployed
                            && agendas == 1
                            && self.hand.iter().filter(agenda).any(|p| left(p) <= 3)
                            && self.clicks >= 2
                            && coverage >= 7.
                            && self.credits >= price;
                        let payoff = multi
                            || red_team
                            || self.rig().any(|p| {
                                p.id.is_some_and(|id| id.name() == "wake_implant_v2a_jrj")
                                    && p.counters.power < 3
                            });
                        if !rush && (hit >= 0.25 || (payoff && agendas > 0)) {
                            base = base.max(8.1 + hit)
                        } else if payoff && count == 0 {
                            base = base.max(5.4)
                        }
                    }
                    if !pressure && !deployed {
                        base += (8.3 - base).max(0.) * (repeat * hit).min(1.);
                    }
                }
                // A cheap successful central run can finance the next
                // attack even when this server has no agendas at risk.
                if hard
                    && (rd || agendas > 0 || red_team)
                    && defense < 4.5
                    && coverage >= 1.3
                    && count < 3
                    && payable
                    && (red_team
                        || self.installed("pennyshaver")
                        || self.view.runner.identity.map(PrintId::name)
                            == Some("zahya_sadeghi_versatile_smuggler"))
                {
                    base = base.max(if !rd && multi && agendas > 0 { 9. } else { 8. });
                }
                base
            }
            "archives" => {
                if !hard || count > 0 || !payable || coverage < 1.3 {
                    return 0.;
                }
                let urgent = self.view.corp.discard.iter().any(agenda);
                if !urgent && !(red_team && profile.spare_ice) {
                    return 0.;
                }
                return (if urgent { 10. } else { 5.6 }) + coverage * 0.2 - price as f64 * 0.22;
            }
            _ => {
                if profile.scarce_ice
                    && count == 0
                    && !deployed
                    && self.opponent.is_some()
                    && self.view.phase == "action"
                    && !site
                        .root_slots()
                        .iter()
                        .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Asset))
                    && !self.server("hq").ice.is_empty()
                    && !self.server("rd").ice.is_empty()
                    && !self
                        .view
                        .servers
                        .iter()
                        .any(|s| remote(s) && !s.ice.is_empty() && self.guard(s, self.credits).stop)
                {
                    let after = self.coverage_after(site, bank, Some(ice));
                    if after.stop
                        && self
                            .hand
                            .iter()
                            .filter(agenda)
                            .any(|p| self.credits >= after.paid + left(p))
                    {
                        // Once both centrals are covered, keep the spare
                        // stop for a scoring remote the Corp can finance.
                        return 9.2;
                    }
                }
                // The exposed tool may compress a future install into a
                // same-turn score, even when no agenda is in HQ yet.
                if profile.scarce_ice
                    && count == 0
                    && payable
                    && site
                        .root_contents()
                        .any(score::LocalPlacement::accelerates_install)
                {
                    return 10.;
                }
                // Consider the scoring line before ruling out a second
                // remote. A better room may fit this turn's actual budget.
                if self.opponent.is_some()
                    && self.view.phase == "action"
                    && !deployed
                    && agendas > 0
                    && self.clicks >= 1
                    && !site
                        .root_slots()
                        .iter()
                        .any(|p| printed(p).is_some_and(|f| f.kind == Kind::Asset))
                    && let Some(score) = self.secure_install(ice, site, bank, agendas)
                {
                    return score;
                }
                if gain.is_some_and(|n| n <= 0.)
                    || coverage < 1.3
                    || site.root_slots().iter().any(|p| {
                        printed(p).is_some_and(|f| f.kind == Kind::Asset && f.id != "urtica_cipher")
                    })
                {
                    return 0.;
                }
                // An asset occupies the agenda slot. If *all* the
                // protected rooms are in use, develop a scoring lane
                // without overwriting an engine or stacking a central.
                let mut blocked = false;
                if count == 0 {
                    for s in self
                        .view
                        .servers
                        .iter()
                        .filter(|s| remote(s) && !s.ice.is_empty())
                    {
                        if easy
                            || !s.root_slots().iter().any(|p| {
                                printed(p).is_some_and(|c| {
                                    c.kind == Kind::Asset && !c.has_subtype("ambush")
                                })
                            })
                        {
                            return 0.;
                        }
                        blocked = true;
                    }
                }
                let enough = if hard {
                    (self.view.runner.credits + 5).min(13)
                } else if easy {
                    2
                } else {
                    6
                };
                let base = if blocked
                    && self.shared_policy()
                    && self.clicks > 1
                    && agendas > 0
                    && !deployed
                    && install::vacant(site)
                    && coverage >= 2.
                    && payable
                {
                    10.3
                } else if agendas == 0 && !deployed {
                    if hard { 4.5 } else { 3.3 }
                } else if count == 0 {
                    if easy {
                        5.5
                    } else if attrition {
                        6.
                    } else if fortress {
                        8.
                    } else if hard {
                        7.5
                    } else {
                        6.3
                    }
                } else if defense < enough as f64 {
                    if fortress {
                        6.55
                    } else if hard {
                        7.3
                    } else {
                        6.9
                    }
                } else {
                    3.7
                };
                base - if hard && deployed && self.credits < count + price {
                    3.
                } else {
                    0.
                }
            }
        };
        let weight = if attrition {
            0.85
        } else if fortress {
            0.16
        } else if hard {
            0.2
        } else {
            0.31
        };
        score += weight * (coverage - 3.2) - (price - bank).max(0) as f64 * 0.42;
        // A central prize stays behind the same paid layer on
        // subsequent turns. Compare two probes against one purchase.
        // Exclude one-shot effects and add no value for an empty HQ.
        if recurring > 0 && count == 0 && (name == "rd" || name == "hq" && agendas > 0) {
            let spread = recurring as f64 + fee;
            score += (spread - price as f64 / 2.).clamp(0., 2.);
        }
        // A possible breaker in grip discounts the first guard on a
        // scoring remote. Central pressure already includes the Runner's
        // access odds and should not receive this second discount.
        if count == 0
            && self.opponent.is_some()
            && self.view.phase == "action"
            && remote(site)
            && (site.root_contents().any(agenda)
                || agendas > 0
                    && !site
                        .root_slots()
                        .iter()
                        .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Asset)))
            && self
                .hand
                .iter()
                .any(|p| p.uid != ice.uid && printed(p).is_some_and(|c| c.kind == Kind::Ice))
            && self.coverage_after(site, bank, Some(ice)).stop
        {
            score -= self.grip_answer_risk(ice, site);
        }
        // The Runner can switch routes. A payable first layer on a
        // live central often protects more than a second on an already
        // closed lane. Keep the tactical priorities above for a winning
        // steal, multiaccess or a funded dive.
        if self.opponent.is_some()
            && self.view.phase == "action"
            && matches!(name, "rd" | "hq")
            && payable
            && coverage >= 1.3
            && self.own.is_some()
            && !profile.swarm
            && !near_win(&self.view.runner, 2)
            && !near_win(&self.view.corp, 2)
        {
            let developed = self
                .rig()
                .filter(|p| p.live_text().is_some_and(|d| d.breaker.is_some()))
                .take(2)
                .count()
                == 2;
            let weight = if developed { 0.5 } else { 1. };
            let flooded = self.hq_after_install().0 >= 0.5;
            let hit = if name == "rd" {
                self.rd_risk(1).map_or(0., |r| r.0)
            } else {
                self.hq_after_install().0
            };
            if count == 0 && !(name == "rd" && flooded) {
                score += (2. * weight * (5. * hit).min(1.)).min((9.5 - score).max(0.));
            } else if count > 0 && !(name == "hq" && flooded) && self.installed_accesses(name) <= 1.
            {
                let open = if name == "hq" {
                    self.server("rd").ice.is_empty()
                } else {
                    agendas > 0 && self.server("hq").ice.is_empty()
                };
                let needs_remote = agendas > 0
                    && !self.view.servers.iter().any(|s| {
                        remote(s)
                            && !s.ice.is_empty()
                            && (s.root_slots().is_empty() || s.root_contents().any(agenda))
                    });
                let closed = guard.stop || defense > (self.view.runner.credits + 3) as f64;
                let loss = if closed { 3. } else { 1.5 };
                score -= loss * weight * if open || needs_remote { 1. } else { 0.5 };
            }
        }
        score -= count as f64 * 0.95 + price as f64 * 0.065;
        if site.ice.iter().any(|p| p.id == ice.id) {
            score -= 1.3
        }
        // Earlier in the turn only reward closing HQ after the layer has
        // passed the marginal tax check. A visible change in exposure alone
        // does not justify stacking redundant tag effects on the same server.
        if name == "hq"
            && !deployed
            && self.opponent.is_some()
            && self.view.phase == "action"
            && self.clicks > 1
            && agendas > 0
            && score < 10.
            && let Some(urgent) = self.closing_relief(site, ice)
        {
            score = score.max(urgent);
        }
        // A spare click can make an otherwise affordable multiaccess run
        // prohibitively expensive. Reserve the cost of protecting HQ too.
        if name == "rd"
            && !deployed
            && score < 5.
            && defense > 2.5
            && defense <= (self.view.runner.credits + 3) as f64
            && let Some(delta) = gain.filter(|&n| n >= 2.)
            && let Some((hit, win)) = self.rd_risk(self.installed_accesses(name) as usize)
            && hit > 0.
            && (win > 0.
                || self.installed_accesses(name) > 1.
                || self.installed("conduit")
                || self.installed("medium"))
            && self.hq_after_install().1 == 0.
        {
            let funds = self.credits - count - self.guard(self.server("hq"), self.credits).paid;
            let next = self.coverage_after(site, funds, Some(ice));
            if next.tax >= defense + 2. {
                let closes = next.stop || next.tax > (self.view.runner.credits + 3) as f64;
                score = score.max((if closes { 4.5 } else { 3.4 }) + delta.min(8.) * 0.05);
            }
        }
        score
    }

    /// Reprice a scoring attempt after installing the proposed outer
    /// layer. Account for its click, the surcharge and the entire rez
    /// budget, including any existing ice and root tolls.
    pub(super) fn secure_install(
        &self,
        ice: &Seen,
        site: &Server,
        bank: i64,
        agendas: usize,
    ) -> Option<f64> {
        let surcharge = site.ice.len() as i64;
        let route = self.coverage_after(site, bank - surcharge, Some(ice));
        let after = if route.stop {
            route
        } else {
            // A passable layer can protect a score by making the
            // combined route and theft unaffordable. Keep the action
            // only if staging the actual agenda below confirms it.
            self.scoring_guard(site, route, bank - surcharge)
        };
        // A passable layer can also close a route without a root
        // upgrade. Require an imminent scoring plan on this budget.
        let toll_only = !after.stop && after.toll <= route.toll;
        if toll_only && (!self.shared_hard_policy() || self.clicks < 2 || route.toll == 0) {
            return None;
        }
        // Buying a room for next turn gives the Runner a whole turn
        // against the current centrals and a hand with one fewer blank.
        // Reserve the bonus for a first room. A vacant guarded room can
        // be reinforced under the ordinary placement priorities.
        let tomorrow = self.clicks == 1;
        if tomorrow
            && (self.level != ARCHITECT
                || !site.ice.is_empty()
                || self
                    .view
                    .servers
                    .iter()
                    .any(|s| remote(s) && !s.ice.is_empty() && install::vacant(s))
                || self.view.corp.deck < 3
                || self.central_exposure_risk() >= 0.25
                || (!self.guard(self.server("hq"), bank).stop && self.hq_after_install().0 >= 0.5))
        {
            return None;
        }
        if tomorrow && self.forgoes_central_cover(ice, bank) {
            // The same ice has useful work now. Do not restore the
            // speculative room through the generic empty-slot bonus.
            return Some(0.);
        }
        let funds = self.credits - surcharge - after.paid;
        let with_refund = funds + self.bank().refund;
        let acceleration = self.delayed_advances();
        let probe = Seat {
            clicks: if tomorrow { 3 } else { self.clicks - 1 },
            credits: self.credits - surcharge,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let mut delayed: Option<f64> = None;
        for p in self.hand.iter().filter(agenda) {
            let face = printed(p)?;
            // A Runner can accept harm instead of paying to break
            // every row, or find a cheaper answer before we score.
            if toll_only
                && (self.can_contest(site, p.id?, after.mandatory_cost())
                    || self.reveal_risk(site, Layer::Outside(ice), bank - surcharge, 0, p)
                        >= 1. / 3.)
            {
                continue;
            }
            if !tomorrow && let Some(value) = probe.prepare_scoring_room(site, ice, p, after) {
                delayed = Some(delayed.unwrap_or(0.).max(value as f64 / 10.));
            }
            let rescue = !tomorrow
                && agendas == 1
                && self.view.corp.deck > 2
                && near_win(
                    &self.view.runner,
                    i64::from(face.points.unwrap_or_default()),
                )
                && left(p) <= 3 + acceleration
                && with_refund >= 3;
            if !rescue
                && (funds < 3
                    || with_refund < left(p)
                    || left(p) > probe.clicks + 2 + acceleration
                    || self.coverage_after(site, bank, None).stop)
            {
                continue;
            }
            if probe.stage_behind(p.id, face, site, Layer::Outside(ice)) < 100
                || !route.stop && self.stage_agenda(p.id, face, site) >= 100
                || self.view.servers.iter().any(|other| {
                    remote(other)
                        && !other.ice.is_empty()
                        && !other
                            .root_slots()
                            .iter()
                            .any(|q| printed(q).is_some_and(|c| c.kind == Kind::Asset))
                        && (if tomorrow { &probe } else { self }).stage_agenda(p.id, face, other)
                            >= if rescue { 1 } else { 100 }
                })
            {
                continue;
            }
            return Some(if rescue {
                13. + after.tax.min(20.) * 0.1 - after.paid as f64 * 0.02
            } else {
                let priority = if tomorrow { 10.6 } else { 11.5 };
                priority + after.tax.min(10.) * 0.1 - self.grip_answer_risk(ice, site)
            });
        }
        delayed
    }

    /// Would putting this same ice on a central save a likely steal?
    /// Compare the Runner's funded turns after removing the ice from
    /// HQ in either line. Developing a room and then staging a slow
    /// agenda can leave a bare R&D open across the next mandatory draw.
    fn forgoes_central_cover(&self, ice: &Seen, bank: i64) -> bool {
        ["hq", "rd"].into_iter().any(|name| {
            if !self
                .view
                .offers
                .iter()
                .any(|a| a.card.as_ref() == Some(&ice.uid) && a.server.as_deref() == Some(name))
            {
                return false;
            }
            let site = self.server(name);
            let before = self.guard(site, bank);
            let after = self.coverage_after(site, bank - site.ice.len() as i64, Some(ice));
            let hit = |wall| self.central_odds(site, wall, Some(ice)).map(|p| p.0);
            let (Some(mut exposed), Some(guarded)) = (hit(before), hit(after)) else {
                return false;
            };
            if name == "rd"
                && site.ice.is_empty()
                && exposed > 0.
                && guarded == 0.
                && self.hand.iter().filter(agenda).all(|p| left(p) > 2)
                && let Some((two_tops, _)) = self.rd_risk(2)
            {
                exposed = exposed.max(two_tops);
            }
            exposed - guarded >= 0.25
        })
    }

    pub(super) fn payable_layer(&self, ice: &Seen, forfeits: usize) -> bool {
        if ice.rezzed {
            return true;
        }
        match rules(ice).and_then(|d| d.rez_cost) {
            Some(cost) if cost.requires_forfeit() => {
                self.view.corp.forfeit_cost_capacity() > forfeits
            }
            Some(RezCost::DerezIce { subtype, .. }) => self
                .view
                .servers
                .iter()
                .flat_map(|s| &s.ice)
                .any(|p| p.rezzed && p.ice_has_type(subtype)),
            _ => true,
        }
    }

    fn can_bypass(&self, ice: &Seen) -> bool {
        self.view
            .servers
            .iter()
            .find(|site| site.ice.iter().any(|gate| gate.uid == ice.uid))
            .is_some_and(|site| self.bypass_plan(self.rig()).pay(self, ice, site))
    }

    #[cfg(test)]
    pub(crate) fn run_defense(
        &self,
        server: &str,
        budget: i64,
        via: Option<PrintId>,
    ) -> (i64, f64, bool) {
        let site = self.server(server);
        let guard = via.map_or_else(
            || self.guard(site, budget),
            |id| self.guard_for_run(site, budget, id),
        );
        (guard.toll, guard.tax, guard.stop)
    }

    #[cfg(test)]
    pub(crate) fn defense_at(&self, server: &str, budget: i64) -> (f64, bool) {
        let guard = self.guard(self.server(server), budget);
        (guard.tax, guard.stop)
    }

    pub(super) fn guard(&self, site: &Server, budget: i64) -> Guard {
        if let Some(r) = self.view.run.as_ref().filter(|r| r.server == site.id)
            && let Some(event) = r.source.filter(|id| id.card().kind == Kind::Event)
        {
            return self.guard_for_run(site, budget, event);
        }
        self.price_defense(site, budget, Layer::Current, None)
    }

    pub(super) fn guard_after(
        &self,
        site: &Server,
        budget: i64,
        change: Layer<'_>,
        prior_rez: i64,
    ) -> Guard {
        if prior_rez == 0 {
            return match change {
                Layer::Current => self.guard(site, budget),
                _ => self.price_defense(site, budget, change, None),
            };
        }
        self.defense_for_attack(
            site,
            budget,
            change,
            Tools::Current,
            0,
            Launch {
                prior_rez,
                grip: self.view.runner.hand_size as i64,
                event: false,
            },
        )
    }

    /// During installation the Runner still has a turn to deploy a known
    /// breaker. Charge the click and install once, and require that same
    /// program and the existing rig to cover all affordable layers.
    pub(super) fn coverage_after(&self, site: &Server, budget: i64, outer: Option<&Seen>) -> Guard {
        self.coverage_with(site, budget, outer.map_or(Layer::Current, Layer::Outside))
    }

    pub(super) fn coverage_with(&self, site: &Server, budget: i64, change: Layer<'_>) -> Guard {
        let mut guard = self.price_defense(site, budget, change, None);
        if guard.no_spend || guard.stop || guard.tax > 0. {
            self.heap_breaker(site, budget, change, &mut guard);
            self.stack_breaker(site, budget, change, &mut guard);
        }
        let Some(list) = self.opponent else {
            return guard;
        };
        if !self.view.active.is_corp() || (!guard.no_spend && !guard.stop && guard.tax == 0.) {
            return guard;
        }
        let runner = &self.view.runner;

        for &print in list.keys() {
            if !self.memory.knowledge.held(print.name())
                || definition(print)
                    .is_none_or(|d| d.breaker.is_none() && crate::runner::grant_fee(d).is_none())
                || self.grip_install(print).space() < 0
            {
                continue;
            }
            let cost = i64::from(print.card().cost.unwrap_or_default());
            if cost > runner.credits + 2 {
                continue;
            }
            let tool = self.grip_install(print).program(site);
            let mut next = self.price_defense(site, budget, change, Some(&tool));
            next.tax += (cost + 1) as f64;
            if !next.stop {
                guard.no_spend &= next.no_spend;
            }
            if !next.stop && (guard.stop || next.tax < guard.tax) {
                // The cheaper route already spends an install and uses a
                // different set of breakers. It has no quoted damage swap.
                next.damage = next.mandatory_damage();
                next.damage_tax = next.damage as f64;
                guard = next;
            }
        }
        guard
    }

    pub(super) fn projected_entry(&self, site: &Server) -> crate::runs::Entry {
        if self.view.run.is_none() && self.corp() && self.level == ARCHITECT {
            crate::runs::Entry::quote(self.view, site)
        } else {
            // Live attacks, including a subsequent redirect, already paid.
            Default::default()
        }
    }

    pub(super) fn price_defense(
        &self,
        site: &Server,
        budget: i64,
        change: Layer<'_>,
        extra: Option<&Seen>,
    ) -> Guard {
        if site.root_slots().is_empty()
            && change.approaches(site).next().is_none()
            && self.projected_entry(site) == crate::runs::Entry::default()
        {
            return Guard::default();
        }
        let price = || {
            self.prepared_defense(
                site,
                budget,
                change,
                extra.map_or(Tools::Current, Tools::Install),
                0,
            )
        };
        if extra.is_some() {
            return price();
        }
        let outer = match change {
            Layer::Current => None,
            Layer::Outside(ice) => {
                let Some(slot) = self.hand.iter().position(|p| std::ptr::eq(p, ice)) else {
                    return price();
                };
                Some(slot)
            }
            _ => return price(),
        };
        let Some(server) = self.view.servers.iter().position(|s| std::ptr::eq(s, site)) else {
            return price();
        };
        self.estimates.guards.get_or_price(
            Position {
                server,
                budget,
                outer,
            },
            price,
        )
    }

    /// Cash carried into an attack changes the outcome of conditional
    /// stops. Run-only funding cannot satisfy a credit-pool threshold.
    pub(super) fn prepared_defense(
        &self,
        site: &Server,
        budget: i64,
        change: Layer<'_>,
        tools: Tools<'_>,
        saved: i64,
    ) -> Guard {
        self.defense_for_attack(
            site,
            budget,
            change,
            tools,
            saved,
            Launch {
                prior_rez: 0,
                grip: self.view.runner.hand_size as i64,
                event: false,
            },
        )
    }

    /// The same purchase order supplies the encounter forecast and the
    /// Runner's allocation of limited tools. Skipping an encounter still
    /// spends its rez funds and can trigger pay-on-rez and pass effects.
    fn funded_layers<'a>(
        &'a self,
        site: &'a Server,
        budget: i64,
        change: Layer<'a>,
        recurring: &mut RezFunds,
    ) -> (Vec<FundedLayer<'a>>, i64) {
        let mut layers = Vec::new();
        let (mut paid, mut shift, mut forfeits, mut slid) = (0, 0, 0, false);
        let available = || {
            change
                .approaches(site)
                .filter(|ice| !self.host_expires(ice, false))
        };
        for (pos, ice) in available().enumerate() {
            if std::mem::take(&mut slid) {
                continue;
            }
            if !change.skipped(ice)
                && let Some(inner) = available().nth(pos + 1)
                && !change.skipped(inner)
                && let Some((_, cost)) = self.shift_past(ice, inner)
            {
                slid = true;
                shift += cost;
            }
            if !self.payable_layer(ice, forfeits) {
                continue;
            }
            // At a live approach the offered price and eligible payment
            // accounts are authoritative. A forecast that includes this
            // layer commits to its purchase. Only future layers can wait.
            let quote = (pos == 0 && matches!(change, Layer::Inside(_) | Layer::DuringRun { .. }))
                .then(|| self.offer(OfferKind::Rez, ice))
                .flatten()
                .map(|i| &self.view.offers[i]);
            let before = budget - paid;
            let Some(price) = recurring.spend(self, site, ice, quote, before, |after| {
                self.level != APPRENTICE
                    && !matches!(change, Layer::DuringRun { .. })
                    && self.loses_stop(available().skip(pos + 1), before, after)
                    && self.can_defer(site, ice, after)
            }) else {
                continue;
            };
            paid += price;
            if !ice.rezzed
                && rules(ice)
                    .and_then(|d| d.rez_cost)
                    .is_some_and(RezCost::requires_forfeit)
            {
                forfeits += 1;
            }

            let defender = ice.print().map_or(std::borrow::Cow::Borrowed(ice), |id| {
                self.defending_layer(ice, id, site, budget - paid)
            });
            layers.push(FundedLayer {
                ice,
                defender,
                price,
                quote,
            });
        }
        (layers, shift)
    }
    pub(super) fn defense_for_attack(
        &self,
        site: &Server,
        budget: i64,
        change: Layer<'_>,
        tools: Tools<'_>,
        saved: i64,
        launch: Launch,
    ) -> Guard {
        let mut guard = Guard::default();
        let next_turn = self.view.active.is_corp() && self.view.run.is_none();
        let spare = if next_turn {
            3
        } else {
            (self.view.runner.clicks - i64::from(self.view.run.is_none())).max(0)
        };
        // A remote scoring window needs an access. Live runs and central
        // pressure can still pay out by replacing the breach.
        let goal = if remote(site) && self.view.run.is_none() {
            crate::encounter::BreakGoal::Access
        } else {
            crate::encounter::BreakGoal::Pass
        };
        let (removed, extra) = match tools {
            Tools::Install(tool) => (None, Some(tool)),
            Tools::Swap { spare, tool } => (Some(spare), Some(tool)),
            Tools::Without(tool) => (Some(tool), None),
            _ => (None, None),
        };
        let mut purged = false;
        let mut recurring = RezFunds {
            earlier: launch.prior_rez,
            ..Default::default()
        };
        let (layers, shift) = self.funded_layers(site, budget, change, &mut recurring);
        guard.tax += shift as f64;
        guard.toll += shift;
        let accounts = self.accounts_after(site, extra, removed, false);
        let mut breaker_funds = accounts.program;
        let run_money = accounts.ordinary
            + self
                .view
                .run
                .as_ref()
                .map_or(self.view.corp.bad_pub, |r| r.credits);
        // Settle earlier ordinary costs against the remaining physical
        // qualifiers. A preserved Stealth balance can outlive pool cash.
        let ordinary_split = |toll: i64, losses: i64, held: &crate::accounts::AbilityFunds| {
            let cash = self.view.runner.credits + saved - losses;
            let earlier = crate::encounter::LayerCost::bypass(toll).estimate(cash, run_money, held);
            (cash - earlier.pool, run_money - earlier.temporary)
        };
        let allocation = (self.level == ARCHITECT
            && !layers.is_empty()
            && matches!(
                tools,
                Tools::Current | Tools::Install(_) | Tools::Swap { .. }
            ))
        .then(|| {
            let (cash, temporary) = ordinary_split(guard.toll, 0, &breaker_funds);
            let funds = crate::runner::RouteFunds::new(cash, temporary, breaker_funds.clone());
            self.allocate_prepared(
                layers
                    .iter()
                    .filter(|p| !change.skipped(p.ice))
                    .map(|p| p.defender.as_ref()),
                launch.grip,
                crate::runner::Bank::Defense {
                    site,
                    event: launch.event,
                    retired: removed,
                    funds: &funds,
                },
                spare,
                extra,
                goal,
            )
        })
        .flatten();
        // An allocated route has already spent finite break powers.
        let mut power = if allocation.is_none() {
            self.shared_breaks(site, change)
        } else {
            None
        };
        let mut losses = 0;
        let mut preceding_loss = 0;
        let mut activation_losses = 0;
        let mut tagged = false;
        let attack_tools = || {
            self.rig_with(extra)
                .filter(move |p| removed.is_none_or(|old| p.uid != old.uid))
        };
        let mut bypasses = None;
        let mut spent_removals: Vec<_> =
            allocation.iter().flat_map(|plan| plan.trashes()).collect();
        let mut single_use = power.is_some() || !spent_removals.is_empty();
        let mut spent_click_tools = Vec::new();
        let mut increases = crate::runner::Increases::default();
        let mut marked = match tools {
            Tools::Install(tool) | Tools::Swap { tool, .. } => tool.id.and_then(|id| {
                marked_break(id).or_else(|| self.host_break_capacity(id).map(|rows| (rows, 0)))
            }),
            _ => None,
        };
        let mut pass_hit = false;
        let mut shield_used = false;
        let mut passage = 0;
        let mut retries = 0;
        let mut recurring_toll = 0;
        let mut discards = self.hand.iter().filter(|p| {
            self.corp() && !agenda(*p) && change.proposed().is_none_or(|added| added.uid != p.uid)
        });

        for layer in &layers {
            let ice = layer.ice;
            let (pool, temporary) = ordinary_split(guard.toll, losses, &breaker_funds);
            breaker_funds.retain_ordinary(temporary);
            guard.paid += layer.price;
            // A local sacrifice can wait until the Runner has paid
            // to approach the prize. Breaking or bypassing its rows
            // still requires a new run. Destroying the layer does not.
            let local = self.level == ARCHITECT
                && crate::encounter::local_stop(ice)
                && self.sacrifice_protects(site);
            retries += i64::from(local);
            // Pay for each activation with a different card from HQ.
            // The hit and its prevention precede even a bypass or
            // removal. A second run cannot trigger the same rez.
            if !ice.rezzed
                && !ice.suppressed
                && let Some(hit) = ice.id.and_then(crate::encounter::hq_rez_hit)
                && discards.next().is_some()
            {
                let loss = self.pass_loss(hit, &mut pass_hit);
                shield_used |= hit > loss;
                passage += loss;
                single_use = true;
            }
            // Only a purchase can activate this copy. A live quote carries
            // the eligible consequences, including the physical subject.
            // For hypothetical future layers use the printed forecast.
            // The result persists inside this traversal only.
            if let Some(offer) = layer.quote {
                use trace7_rules::observation::IceRez;
                for effect in &offer.rez.ice {
                    tagged |= matches!(effect, IceRez::Tag(1..));
                    purged |= matches!(effect, IceRez::Purge);
                }
            } else if self.opponent.is_some()
                && !ice.suppressed
                && !ice.rezzed
                && let Some(id) = ice.id
            {
                for effect in effects(id, Event::RezzedAgainstThisServer) {
                    tagged |= matches!(effect, Effect::Tag(1..));
                    purged |=
                        matches!(effect, Effect::Corp(trace7_rules::cards::CorpEffect::Purge));
                }
            }
            // The direct damage triggered by passing an active layer
            // is currently net. Quote prevention on the full chain,
            // not once per layer. Only earlier hits reduce grip here.
            let previous = passage;
            let previous_hit = pass_hit;
            let previous_shield = shield_used;
            let hit = tolls::layer_damage(ice);
            let loss = self.pass_loss(hit, &mut pass_hit);
            shield_used |= hit > loss;
            passage += loss;
            // A bypass skips the encounter only. It neither refunds the
            // activation nor rolls back the effects above.
            if change.skipped(ice) {
                continue;
            }
            if let Some((tax, takes_tag)) = self.decoder_tax(ice, tools) {
                tagged |= takes_tag;
                guard.tax += tax as f64;
                continue;
            }
            let proposed = change
                .proposed()
                .is_some_and(|added| std::ptr::eq(added, ice));
            let grip = (launch.grip - guard.grip - guard.damage - previous).max(0) as usize;
            let grants = self.encounter_rows(
                ice,
                &site.id,
                grip,
                self.view.runner.tags.max(i64::from(tagged)),
            );
            let allocation = if grants.is_none() {
                allocation.as_ref()
            } else {
                None
            };
            let mut projected = grants
                .or_else(|| self.forecast_stop_rows(ice, site))
                .or_else(|| self.project_hq_stop(ice, change.proposed()))
                .or_else(|| self.conditional_stop(ice, grip, change.proposed()));
            if let Some(rows) = &mut projected {
                rows.strength = layer.defender.strength;
                rows.encounter_delta = layer.defender.encounter_delta;
            }
            let defender = projected.as_ref().unwrap_or(&layer.defender);
            let ice = projected.as_ref().unwrap_or(ice);
            let breaking = |seat: &Seat<'_>, added: Option<&Seen>| {
                seat.rig_with(added)
                    .filter(|p| removed.is_none_or(|old| p.uid != old.uid))
                    .filter(|tool| goal.allows(*tool) && !seat.break_locked(&tool.uid))
                    .filter_map(|tool| {
                        let q = if proposed && !ice.rezzed {
                            seat.install_break_after(
                                tool,
                                defender,
                                seat.encounter_strength(defender),
                                increases.on(tool),
                            )
                        } else {
                            seat.attack_break_after(
                                tool,
                                defender,
                                launch.grip,
                                launch.event,
                                increases.on(tool),
                            )
                        }?;
                        // A purged forecast may use a short-lived copy of the rig.
                        // The installation that actually pays is still the same.
                        let user = attack_tools().find(|p| p.uid == tool.uid)?.uid.as_str();
                        Some((LayerCost::activations(ice, tool.id, Some(user), q), q.grip))
                    })
                    .min_by_key(|(bill, grip)| (bill.ordinary(&breaker_funds), *grip, bill.total()))
            };
            let mut payment = if purged {
                let released = removed.map(|p| p.uid.as_str());
                self.with_rig(self.balances(), released.as_slice(), extra, |rig| {
                    rig.after_purge(site, 0, |seat| breaking(seat, None))
                })
            } else {
                breaking(self, extra)
            };
            let mut removed_for = None;
            if let Some(step) = allocation.as_ref().and_then(|plan| plan.layer_after(ice, &increases))
                // A purge invalidates reductions paid with virus counters.
                // It does not prevent a separately reserved removal whose
                // activation and strength threshold don't depend on them.
                && (!purged || step.is_some_and(|p| p.trash.is_some() && p.price.virus + p.weaken == 0))
                && step.is_none_or(|price| price.clicks == 0)
            {
                // Keep the cash alternative to a click break. Dropping
                // its click cost would leave those same clicks available
                // to raise money, get through another ice, or steal.
                payment = step.map(|p| (p.bill(ice), p.price.grip));
                single_use |= step
                    .is_some_and(|p| p.power + p.price.virus + p.weaken > 0 || p.grant.is_some());
                removed_for = step
                    .filter(|p| p.trash.is_some())
                    .map(|p| (p.price.credits, p.tags));
            }
            let rows = ice
                .forecast_rows(None)
                .iter()
                .filter(|r| r.unresolved())
                .count();
            use crate::encounter::LayerCost;
            let entry = LayerCost::enter(ice);
            // Compare complete alternatives before debiting a physical
            // account. In particular, a bypass preserves breaker money
            // for an inner layer and never pays this encounter's entry.
            let mut best = None;
            let mut left = breaker_funds.clone();
            let mut gained = increases.clone();
            let mut consider = |cost: LayerCost, cards: i64, uses_mark: bool| {
                if !cost.eligible(&breaker_funds) {
                    return;
                }
                let cash = pool.max(0);
                let bill = cost.estimate(cash, temporary, &breaker_funds);
                let choice = (
                    bill.pool + bill.temporary,
                    cards,
                    bill.restricted,
                    uses_mark,
                );
                if best.is_none_or(|old| choice < old) {
                    // A defense still has a price when it exceeds the Runner's
                    // pool. Only model that deficit in ordinary credits, never
                    // invent a required activation account.
                    let mut projected =
                        crate::runner::RouteFunds::new(cash, temporary, breaker_funds.clone());
                    if projected.project(cost).is_some() {
                        best = Some(choice);
                        left = projected.held;
                        gained.clone_from(&increases);
                        gained.buy(self, cost, self.access_scope.current_run());
                    }
                }
            };
            let printed_rows = ice.forecast_rows(None);
            let row_toll = self.passage_fee(ice, &printed_rows).filter(|&fee| {
                // A damage payment is optional. When the bank cannot
                // cover it, retain the route that spends grip instead.
                printed_rows
                    .iter()
                    .any(|r| r.unresolved() && r.effect.end.is_some())
                    || entry.with_pool(fee).total()
                        <= self.runner_funds(site).ordinary + saved - guard.toll - losses
            });
            if let Some(fee) = row_toll {
                consider(entry.with_pool(fee), 0, false);
            }
            if let Some((price, cards)) = payment {
                consider(entry.plus(price), cards, false);
            }
            if let Some((_, deployment)) = self.encounter_install(ice, &breaker_funds) {
                consider(entry.plus(deployment), 0, false);
            }
            if let Some(price) = self.with_credit_break(ice, None) {
                consider(entry.with_pool(price), 0, false);
            }
            // A limited tool may target just the stopping rows.
            // Leave optional Corp effects intact only when the
            // incomplete encounter itself carries no further hit.
            let targeted = if rows > 1 && (marked.is_some() || !ice.hosted.is_empty()) {
                let (needed, hits) = partial_break(ice, &self.view.runner);
                if hits == 0 { needed } else { rows }
            } else {
                rows
            };
            if targeted > 0
                && self.hosted_coverage(
                    ice,
                    self.view.run.is_none() && self.view.active.is_corp(),
                    purged,
                ) >= targeted
            {
                single_use = true;
                consider(entry, 0, false);
            }
            if let Some((count, price)) = marked
                && targeted > 0
                && targeted <= count
                && stop(ice)
                && self.permits_break_source(ice, extra)
                && !(extra
                    .and_then(Seen::live_text)
                    .is_some_and(|d| d.modifiers.contains(&Modifier::HostIce))
                    && !crate::runner::accepts_program(ice))
            {
                consider(entry.with_pool(price), 0, true);
            }
            if let Some(price) = crate::runner::paid_bypass(ice, site, rows, attack_tools(), true) {
                consider(LayerCost::bypass(price), 0, false);
            }
            // A funded breaker may buy only the stopping rows. Cover
            // that answer when it funds the remainder of a visible lane.
            if ice.rezzed
                && matches!(tools, Tools::Current)
                && matches!(change, Layer::Current)
                && stop(ice)
                && entry.total() == 0
                && self.encounter_funds(ice, &site.id, None).entry == 0
                && let Some((price, 0)) = payment
                && let Some((total, 0, restricted, false)) = best
                && total + restricted == price.total()
            {
                let funds = self.runner_funds(site);
                let ordinary = (funds.ordinary + saved - guard.toll - losses).max(0);
                let cash = pool.clamp(0, ordinary);
                let w = crate::runner::BreakWallet {
                    cash,
                    temporary: ordinary - cash,
                    held: breaker_funds.clone(),
                    increases: increases.clone(),
                    grip: launch.grip - guard.grip - guard.damage - previous,
                    clicks: spare - guard.forced_clicks,
                };
                let grip = w.grip;
                if let Some(answer) = self.subset_layer(site, ice, w, price) {
                    best = Some((
                        ordinary - answer.left.cash - answer.left.temporary,
                        grip - answer.left.grip,
                        breaker_funds.total() - answer.left.held.total(),
                        false,
                    ));
                    left = answer.left.held;
                    gained = answer.left.increases;
                }
            }
            let payment = best.map(|(cost, cards, _, _)| (cost, cards));
            // A discard costs a future draw even when the break costs no
            // credits. Keep the cash toll separate for affordability.
            let mut route = payment.map(|(fee, _)| fee);
            let mut discards = payment.map_or(0, |(_, cards)| cards);
            // A one-shot tool may reserve its activations for the
            // stopping rows on the final ice, taking only plain damage.
            if self.level == ARCHITECT
                && route.is_none()
                && ice.rezzed
                && site.ice.first().is_some_and(|p| p.uid == ice.uid)
                && rows > 0
            {
                let (needed, hits) = partial_break(ice, &self.view.runner);
                // With every stop dormant the marked tool can instead
                // break the remaining damage. Dormant instructions do
                // not consume any of its limited activations.
                let (needed, hits) = if needed == 0 && hits > 0 {
                    let live = printed_rows
                        .iter()
                        .filter(|r| r.unresolved() && r.passage != Passage::Dormant)
                        .count();
                    (live, 0)
                } else {
                    (needed, hits)
                };
                if needed > 0
                    && needed < rows
                    && let Some(cost) = self
                        .rig()
                        .filter(|p| {
                            !p.suppressed
                                && !self.break_locked(&p.uid)
                                && p.marked_ice.as_ref().is_some_and(|u| *u == ice.uid)
                        })
                        .filter_map(|p| p.id.and_then(marked_break))
                        .filter_map(|(n, cost)| (n >= needed).then_some(cost))
                        .min()
                {
                    let cost = entry.with_pool(cost).total();
                    single_use = true;
                    guard.grip += hits;
                    guard.toll += cost;
                    guard.tax += cost as f64;
                    continue;
                }
            }
            if ice.suppressed && !stop(ice) {
                continue;
            }
            if self.level == ARCHITECT && payment.is_none_or(|p| p != (0, 0)) {
                if (stop(ice)
                    || self.opponent.is_some()
                        && self.layer_threat(ice, route.map(|n| n + discards)) > 0.)
                    && bypasses
                        .get_or_insert_with(|| self.bypass_plan(attack_tools()))
                        .pay(self, defender, site)
                {
                    single_use = true;
                    continue;
                }
                if stop(ice)
                    && self.opponent.is_some()
                    && let Some(install::Removal {
                        price: n,
                        tags,
                        uid,
                        aid,
                    }) = self.removal_tool(ice, site, &spent_removals)
                    && payment.is_none_or(|p| p > (entry.with_pool(n).total(), 0))
                {
                    discards = 0;
                    spent_removals.push(uid);
                    spent_removals.extend(aid);
                    removed_for = Some((n, tags));
                    best = None;
                    route = Some(entry.with_pool(n).total());
                }
            }
            if let Some((_, tags)) =
                removed_for.filter(|(n, _)| route == Some(entry.with_pool(*n).total()))
            {
                retries -= i64::from(local);
                tagged |= tags > 0;
                // Removal pays the encounter entry but avoids pass triggers.
                pass_hit = previous_hit;
                shield_used = previous_shield;
                passage = previous;
                let paid = route.unwrap_or_default();
                activation_losses += self.encounter_funds(ice, &site.id, None).entry;
                if paid > 0 {
                    preceding_loss = activation_losses;
                }
                let charge = |g: &mut Guard| {
                    g.toll += paid;
                    g.tax += paid as f64;
                };
                if let Some(pool) = &mut power {
                    pool.charge(rows, route, charge);
                }
                charge(&mut guard);
                continue;
            }

            // A once-per-turn interface also works on a proposed or
            // unrezzed guard. Spend the physical copy exactly once.
            if self.level == ARCHITECT
                && route.is_none()
                && stop(ice)
                && ice.printed_break(&self.view.runner).is_none()
                && let Some((uid, clicks, extra)) = attack_tools().find_map(|p| {
                    if self.break_locked(&p.uid) {
                        return None;
                    }
                    let (width, clicks) = crate::runner::ready_click_break(p, next_turn)?;
                    let projected = (!ice.rezzed && ice.subs.is_empty()).then(|| {
                        let mut guard = ice.clone();
                        guard.subs = ice.forecast_rows(None).into_owned();
                        guard
                    });
                    let guard_ice = projected.as_ref().unwrap_or(ice);
                    let exposed = self.targetless_trashes(guard_ice, extra);
                    let needed = self.breaks_needed(exposed.as_ref().unwrap_or(guard_ice));
                    let extra = self.extend_break(needed, width)?;
                    (rows > 0
                        && clicks <= spare - guard.forced_clicks
                        && self.permits_break_source(ice, Some(p))
                        && !spent_click_tools.contains(&p.uid))
                    .then_some((&p.uid, clicks, extra))
                })
            {
                spent_click_tools.push(uid.clone());
                let charge = clicks as f64 * 1.2;
                guard.bioroid += clicks;
                guard.bioroid_tax += charge;
                guard.forced_clicks += clicks;
                guard.tax += charge;
                route = Some(entry.with_pool(extra).total());
            }
            let pass = ice.pool_pass();
            let threat = if self.level == ARCHITECT
                && let Some(pass) = pass
            {
                let loss = pass.loss;
                // Drain the pool only once per passed layer. Run credits
                // cover activations, but never a loss or the reserve test.
                let bank = if self.view.active.is_corp() && self.view.run.is_none() {
                    self.contest_bank(3) + saved
                } else {
                    self.view.runner.credits
                };
                let spent = (guard.toll - self.run_funding(site)).max(0);
                if pass.available(bank - spent - losses)
                    && route.is_none_or(|n| loss < n || loss == n && discards > 0)
                {
                    losses += loss;
                    if let Some(pool) = &mut power {
                        pool.charge(rows, Some(loss), |g| g.tax += loss as f64);
                    }
                    guard.tax += loss as f64;
                    continue;
                }
                route.unwrap_or(9).min(9) as f64
            } else {
                let tax = self.layer_threat(ice, route);
                // Once the Runner elects to accept a soft tag, another
                // tag-only layer cannot impose a second full deterrent.
                if tax > 0. && tag_layer(ice) && std::mem::replace(&mut tagged, true) {
                    0.4
                } else {
                    tax
                }
            };
            if let Some((_, _, spent, uses_mark)) = best {
                single_use |= spent > 0 || uses_mark;
                breaker_funds = left;
                increases = gained;
                if uses_mark {
                    marked = None;
                }
            }
            // The payment route fires the rows, so it incurs no
            // credit loss triggered by breaking a printed subroutine.
            let paid_rows = row_toll.is_some_and(|fee| {
                route == Some(entry.with_pool(fee).total())
                    && best.is_some_and(|(_, cards, held, mark)| cards + held == 0 && !mark)
            });
            // A second approach still faces intact layers. Count only
            // fixed mandatory payments, at most the cheapest legal break.
            if !local
                && row_toll.is_some()
                && remote(site)
                && ice.printed_break(&self.view.runner).is_none()
                && let Some(price) = route
            {
                use trace7_rules::cards::ice::Penalty;
                let mandatory: i64 = printed_rows
                    .iter()
                    .filter(|r| r.unresolved())
                    .filter_map(|r| match r.passage {
                        Passage::PayOr {
                            credits,
                            penalty: Penalty::EndRun,
                        } => Some(i64::from(credits)),
                        _ => None,
                    })
                    .sum();
                recurring_toll += price.min(mandatory);
            }
            let flows = self.encounter_funds(ice, &site.id, route.filter(|_| !paid_rows));
            let required = stop(ice)
                || row_toll.is_some()
                || pass.is_some()
                || flows.between + flows.after > 0
                    && ice.subs.iter().any(|r| r.effect.end == Some("unless"));
            if self.level == ARCHITECT {
                if required && route.is_some_and(|fee| fee > 0) {
                    preceding_loss = activation_losses + flows.entry + flows.between;
                }
                activation_losses += flows.entry
                    + if route.is_some() {
                        flows.between + flows.after
                    } else {
                        flows.unbroken
                    };
            }
            let lock = route.is_none()
                && remote(site)
                && ice.printed_break(&self.view.runner).is_none()
                && crate::runner::payment_lock(ice);
            // A credit estimate is not a way to break an instruction.
            // When there is no payment route for plain net damage, the
            // cards are compulsory for a breach. Reserve the same finite
            // protection used for other damage along the route.
            let unavoidable = (self.level == ARCHITECT
                && threat > 0.
                && route.is_none()
                && ice.printed_break(&self.view.runner).is_none()
                && Self::incomplete_damage(ice) == 0
                && !self.flatline_blocked()
                && printed_rows.iter().filter(|r| r.unresolved()).all(|r| {
                    matches!(r.passage, Passage::Dormant)
                        || matches!(r.passage, Passage::Damage { .. })
                            && r.effect.net_damage
                            && r.effect.pay_instead.is_none()
                }))
            .then(|| {
                let mut sequence = Sequence::new(&self.view.runner);
                printed_rows
                    .iter()
                    .filter(|r| r.unresolved())
                    .map(|row| {
                        let hit = sequence.fire(row).damage;
                        let loss = self.pass_loss(hit, &mut pass_hit);
                        shield_used |= hit > loss;
                        loss
                    })
                    .sum::<i64>()
            });
            let charge = |guard: &mut Guard| {
                guard.no_spend |= lock;
                guard.grip += discards;
                if self.level == ARCHITECT
                    && threat > 0.
                    && rules(ice).is_some_and(|d| d.ice.is_some())
                {
                    if let Some(ability @ trace7_rules::cards::ice::PrintedBreak::Clicks { .. }) =
                        ice.printed_break(&self.view.runner)
                    {
                        let stops = ice
                            .forecast_rows(None)
                            .iter()
                            .filter(|r| {
                                r.unresolved() && (r.effect.end == Some("run") || r.effect.no_steal)
                            })
                            .count();
                        let clicks = ability.price(stops).0;
                        guard.bioroid += clicks;
                        guard.bioroid_tax += threat;
                        if let Some(cash) = route {
                            if clicks > 0 {
                                guard.breaker_cash += cash;
                            }
                        } else {
                            guard.forced_clicks += clicks;
                        }
                    } else if let Some(price) = route
                        && required
                    {
                        guard.toll += if flows.after + flows.between > 0 {
                            price
                        } else {
                            price.min(threat as i64)
                        };
                    } else if let Some(hits) = unavoidable {
                        guard.damage += hits;
                        guard.forced_rows += hits;
                        guard.damage_tax += threat;
                    } else if let Some(hits) = pass_damage(ice, &self.view.runner) {
                        guard.damage += hits;
                        guard.damage_tax += threat;
                    }
                }
                // Price deterrence separately from a guaranteed stop. Damage,
                // tags and bioroid clicks can make a route costly even without
                // requiring credits. Use the same estimate for proposed layers.
                guard.tax += threat;
                guard.stop |= threat >= 7. && route.is_none();
            };
            if let Some(pool) = &mut power {
                pool.charge(rows, route, charge);
            }
            charge(&mut guard);
        }
        if let Some(pool) = power {
            guard = pool.finish(guard.paid);
        }
        guard.purged = purged;
        guard.single_use = single_use
            || retries > 0
            || !spent_click_tools.is_empty()
            || !spent_removals.is_empty();
        // This is a lower bound. Refresh restricted run money, and
        // never charge again for a trashed or otherwise removed layer.
        guard.shared_rez = recurring.shared;
        guard.retries = retries;
        guard.forced_clicks += retries;
        if retries > 0 {
            let paid_again = retries * (recurring_toll - self.run_funding(site)).max(0);
            guard.toll += paid_again;
            guard.tax += (retries + paid_again) as f64;
        }
        // A finite break allocation replaces the row quote, but cannot
        // undo passing the layers. Charge these hits exactly once.
        guard.shield_used = shield_used;
        let passage = if passage > 0 && self.flatline_blocked() {
            passage.min(launch.grip.max(0))
        } else {
            passage
        };
        guard.passage = passage;
        guard.damage += passage;
        guard.damage_tax += passage as f64;
        guard.tax += passage as f64;
        if activation_losses > 0 {
            let pool = (guard.toll - self.run_funding(site)).max(0);
            let reserve = if pool > 0 { preceding_loss } else { 0 };
            let loss = activation_losses.min((self.view.runner.credits - pool).max(0));
            guard.toll += reserve;
            guard.tax += reserve.max(loss) as f64;
        }
        if matches!(change, Layer::Alone(_)) {
            return guard;
        }
        guard.entry = self.projected_entry(site);
        // Only the identity component can be cleared by an HQ success.
        // An alternative HQ entrance never turns off a root or current fee.
        if guard.entry.identity > 0 && remote(site) {
            let reset = self
                .view
                .servers
                .iter()
                .find(|s| s.id == "hq")
                .filter(|_| !self.archives_into_hq())
                .map_or(0, |hq| {
                    let wall = self.defense_for_attack(hq, 0, Layer::Rezzed, tools, saved, launch);
                    if wall.stop {
                        guard.entry.identity
                    } else {
                        wall.entry.visits(1, false, false).credits
                            + (wall.toll - self.run_funding(hq)).max(0)
                    }
                });
            if reset < guard.entry.identity {
                guard.entry = guard.entry.without_identity();
                guard.toll += reset;
                guard.tax += reset as f64;
            }
        }
        guard.tax += guard.entry_rank();
        let passed = tolls::passing(site)
            * if matches!(change, Layer::Rezzed) {
                site.ice.len()
            } else {
                change.approaches(site).count()
            } as i64;
        guard.toll += passed;
        guard.tax += passed as f64;
        // Each funded end-the-run at approach buys a complete additional
        // traversal and a click. Keep agendas out of the discard budget.
        let mut spare = self.hand.iter().filter(|p| !agenda(*p)).count() as i64;
        for p in site.root_contents().filter(|p| !p.suppressed) {
            let Some((charge, count)) = stop_price(p) else {
                continue;
            };
            let uses = ((budget - guard.paid - fee(p)) / charge).min(spare / count);
            if uses > 0 {
                guard.tax += (guard.tax + 3.) * uses as f64;
                guard.paid += fee(p) + uses * charge;
                spare -= uses * count;
            }
        }
        let hit = self.success_hit(site);
        guard.damage += hit;
        guard.damage_tax += hit as f64;
        guard.tax += hit as f64;
        // Price the first active approach toll with whatever money
        // remains after rezzing ice. The Runner chooses the cheaper route.
        if let Some((p, (credits, clicks))) = site
            .root_contents()
            .filter(|p| !p.suppressed)
            .find_map(|p| Some((p, crate::tolls::approach_toll(p.id?)?)))
            && fee(p) <= budget - guard.paid
        {
            guard.paid += fee(p);
            guard.gate = Some((credits, clicks));
            guard.tax += (credits as f64).min(clicks as f64 * 1.5);
        }
        // An affordable tag spender can force a second run. It
        // never protects itself and the reserve is paid only once.
        if tagged
            && !guard.stop
            && self.opponent.is_some()
            && let Some(cost) = self.tag_stop_reserve(site, budget - guard.paid)
        {
            guard.paid += cost;
            guard.tax += 2.5;
        }
        // Choose a single strength bonus before the first approach.
        // The same physical breaker, including its remaining counters,
        // must handle every layer. A live boost is already on the face.
        if self.level == ARCHITECT
            && next_turn
            && matches!(tools, Tools::Current)
            && (guard.stop || guard.no_spend || guard.tax > 0.)
        {
            for tool in self
                .estimates
                .opening_tools
                .get_or_init(|| self.opening_tools())
            {
                let next = self.defense_for_attack(
                    site,
                    budget,
                    change,
                    Tools::Install(tool),
                    saved,
                    launch,
                );
                if !next.stop && (guard.stop || next.tax < guard.tax) {
                    guard = next;
                }
            }
        }
        guard
    }

    pub(super) fn strong_stop(&self, p: &Seen) -> bool {
        stop(p)
            && self.payable_layer(p, 0)
            && self.layer_cost(p).map(|q| q.total()).is_none_or(|n| n >= 3)
    }

    pub(super) fn loses_stop<'a>(
        &self,
        mut layers: impl Iterator<Item = &'a Seen>,
        before: i64,
        after: i64,
    ) -> bool {
        layers.any(|p| {
            !p.rezzed
                && fee(p) <= before
                && fee(p) > after
                && self.strong_stop(p)
                && !self.can_bypass(p)
        })
    }

    fn can_defer(&self, site: &Server, ice: &Seen, after: i64) -> bool {
        let Some(d) = rules(ice) else { return false };
        if d.triggers
            .iter()
            .any(|t| matches!(t.on, Event::Rezzed | Event::EncounteredHere))
        {
            return false;
        }
        if tag_layer(ice) {
            return true;
        }
        if ice.subs.is_empty() {
            return false;
        }
        if ice.subs.iter().all(|r| {
            r.effect.damage.is_some()
                && r.effect.end.is_none()
                && !r.effect.tag
                && !r.effect.trash
                && !r.effect.core
        }) {
            let mut bank = after;
            let access = self.arrival_hits(site, &mut bank).total()
                + site
                    .root_contents()
                    .map(|p| self.access_damage(p, bank))
                    .sum::<i64>();
            self.unbroken_damage(ice) + access.max(1) < self.view.runner.hand_size as i64
        } else {
            ice.subs.iter().all(|r| {
                r.effect.end == Some("run")
                    && r.effect.damage.is_none()
                    && !r.effect.tag
                    && !r.effect.trash
            }) && self.rig().any(|p| {
                rules(p).and_then(|d| d.breaker).is_some_and(|b| {
                    matches!(b.payment, BreakPayment::Credits) && b.pump.counter().is_none()
                }) && self
                    .breaker_price(p, ice)
                    .is_some_and(|n| n <= self.view.runner.credits.min(1))
            })
        }
    }

    fn access_damage(&self, card: &Seen, bank: i64) -> i64 {
        if card.suppressed {
            return 0;
        }
        rules(card).map_or(0, |d| {
            d.access_damage(AccessSite::Installed, bank, card.counters.advancement)
        })
    }

    pub(super) fn redundant_tag(&self, p: &Seen, site: &Server) -> bool {
        self.level > APPRENTICE
            && tag_layer(p)
            && (self.view.runner.effective_tags() >= 2 || site.ice.iter().any(tag_layer))
    }

    pub(super) fn funded_defense(&self) -> Option<(usize, i64)> {
        if self
            .view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .any(agenda)
        {
            return None;
        }
        let fee = self
            .view
            .servers
            .iter()
            .filter(|s| {
                s.id != "archives"
                    && (!remote(s)
                        || !s
                            .root_slots()
                            .iter()
                            .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Asset)))
            })
            .flat_map(|s| &s.ice)
            .chain(self.hand)
            .filter(|p| {
                !p.rezzed && printed(p).is_some_and(|c| c.kind == Kind::Ice) && self.strong_stop(p)
            })
            .map(fee)
            .max()
            .unwrap_or_default();
        let advances = self
            .hand
            .iter()
            .filter(agenda)
            .map(left)
            .max()
            .unwrap_or_default()
            .clamp(0, 3);
        if fee == 0 || self.credits >= fee + (advances - self.start_income()).max(0) {
            return None;
        }
        let mut best = (0, None);
        for (i, a) in self
            .view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| legal(a))
        {
            let gain = self.cash_gain(a);
            let score = if a.kind == OfferKind::Play && gain >= 3 {
                if self.credits < fee { 19 } else { 11 }
            } else if a.kind == OfferKind::Play
                && a.server.as_deref() == Some("new")
                && !agenda(a)
                && rules(a).is_some_and(income)
                && !self
                    .view
                    .servers
                    .iter()
                    .flat_map(Server::root_contents)
                    .any(|p| p.id == a.id)
            {
                9
            } else if a.kind == OfferKind::Ability || a.kind == OfferKind::Rez {
                let Some(d) = rules(a) else { continue };
                let Some((ability, mine)) = d.income_abilities().find(|(ability, _)| {
                    a.kind == OfferKind::Rez || a.ability_id == Some(ability.id)
                }) else {
                    continue;
                };
                let Some(clicks) = ability.cost.clicks().filter(|&n| n > 0).map(i64::from) else {
                    continue;
                };
                let mut uses = self.clicks / clicks;
                if let Cost::ClickAgenda(n @ 1..) = ability.cost {
                    let Some(copy) = self
                        .view
                        .corp
                        .scored
                        .iter()
                        .find(|p| Some(&p.uid) == a.card.as_ref())
                    else {
                        continue;
                    };
                    uses = uses.min(copy.counters.agenda / i64::from(n));
                }
                if a.kind == OfferKind::Rez && self.rez(a) <= 0 {
                    continue;
                }
                let stored = self
                    .view
                    .servers
                    .iter()
                    .flat_map(Server::root_contents)
                    .find(|p| Some(&p.uid) == a.card.as_ref())
                    .map(|p| {
                        p.counters.credit
                            + if p.rezzed {
                                0
                            } else {
                                d.credits_loaded_on_rez()
                            }
                    });
                let gross = mine.repeated(uses, stored);
                let fee = if a.kind == OfferKind::Rez {
                    a.rez_pool_cost()
                } else {
                    cost(a)
                };
                if uses > 0 && gross - fee > uses * clicks {
                    12
                } else {
                    0
                }
            } else {
                0
            };
            if score > best.0 {
                best = (score, Some(i))
            }
        }
        best.1.map(|i| (i, 10 * best.0))
    }
}

pub(super) fn stop_price(p: &Seen) -> Option<(i64, i64)> {
    effects(p.id?, Event::ApproachServer).find_map(|e| match e {
        Effect::EndForCreditsAndTrash { credits, cards } if credits > 0 && cards > 0 => {
            Some((i64::from(credits), i64::from(cards)))
        }
        _ => None,
    })
}
