//! Carry an immediate objective across payment and nested decisions. Only the
//! same visible physical source can consume it, always from a fresh legal menu.
use crate::{
    APPRENTICE, ARCHITECT, Effect, Kind, Modifier, Observation, Offer, PrintId, Seat, Seen, rules,
};
use serde::{Deserialize, Serialize};
use trace7_rules::cards::{
    Event, RunnerEffect, definition, effects,
    ice::{Budget, Defense},
};
use trace7_rules::observation::{OfferKind, PickPurpose};
use trace7_rules::observation::{RunEvent, Toll};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Intent {
    turn: u32,
    goal: Option<Goal>,
    boundary: Option<Boundary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reinstall: Option<Reinstall>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expend: Option<Expend>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Goal {
    source: String,
    want: Want,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) enum Want {
    Advance(String),
    Run(String),
    Install(Install),
    Tutor(PrintId),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Install {
    pub(super) sacrifice: Option<String>,
    pub(super) target: Option<String>,
    pub(super) title: Option<PrintId>,
    pub(super) finish: Option<Parameter>,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub(crate) enum Parameter {
    Ice(String),
    Server(String),
    Power(i64),
}

/// An expend rotates its source handle. The Corp can follow this one
/// placement if exactly the chosen HQ copy moved into Archives.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Expend {
    title: PrintId,
    recipient: String,
    hand: Vec<String>,
    discard: Vec<String>,
}

impl Expend {
    fn copies(cards: &[Seen], title: PrintId) -> Vec<String> {
        let mut copies: Vec<_> = cards
            .iter()
            .filter(|p| p.id == Some(title))
            .map(|p| p.uid.clone())
            .collect();
        copies.sort_unstable();
        copies
    }

    fn plan(s: &Seat<'_>, a: &Offer) -> Option<Self> {
        if !s.corp() || a.kind != OfferKind::Expend || !a.direct_ability()?.is_expend() {
            return None;
        }
        let recipient = s.corp_target(a)?;
        let title = a.id?;
        let mut hand = Self::copies(&s.view.hand, title);
        hand.remove(hand.binary_search(a.card.as_ref()?).ok()?);
        Some(Self {
            title,
            recipient,
            hand,
            discard: Self::copies(&s.view.corp.discard, title),
        })
    }

    fn resolve(self, v: &Observation) -> Option<Goal> {
        let source = focus(v)?;
        if !v.side.is_corp()
            || v.focus.as_ref()?.id != Some(self.title)
            || !v.offers.iter().any(|o| o.advances_target())
            || Self::copies(&v.hand, self.title) != self.hand
        {
            return None;
        }
        let mut discard = Self::copies(&v.corp.discard, self.title);
        let i = discard
            .binary_search_by(|uid| uid.as_str().cmp(source))
            .ok()?;
        let source = discard.remove(i);
        (discard == self.discard).then_some(Goal {
            source,
            want: Want::Advance(self.recipient),
        })
    }
}

/// An accessed upgrade can spend itself to force an encounter. Its
/// handle changes on leaving play. Only the Corp can follow the resulting
/// recovery and install, from the targets offered by that same encounter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Reinstall {
    ice: String,
    at: u64,
    title: PrintId,
    server: String,
    placing: bool,
}

impl Reinstall {
    fn plan(v: &Observation, a: &Offer) -> Option<Self> {
        if !crate::visits::access_ice(v, a) {
            return None;
        }
        Some(Self {
            ice: a.card.clone()?,
            at: v.run_event_count,
            title: v.accessing.as_ref()?.id?,
            server: v.access_server.clone()?,
            placing: false,
        })
    }

    fn current(&self, v: &Observation) -> bool {
        v.side.is_corp()
            && v.run_event_count == self.at
            && v.run
                .as_ref()
                .and_then(|r| r.ice.as_ref())
                .is_some_and(|p| p.uid == self.ice)
    }

    fn matches(&self, a: &Offer) -> bool {
        if self.placing {
            a.pick_purpose == Some(PickPurpose::Install) && a.server.as_ref() == Some(&self.server)
        } else {
            a.kind == OfferKind::Select
                && a.id == Some(self.title)
                && matches!(
                    a.pick_purpose,
                    Some(PickPurpose::Recover | PickPurpose::Install)
                )
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Boundary {
    server: String,
    via: Option<String>,
    at: u64,
    choices: Vec<(String, Payment)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Payment {
    Credits(i64),
    Clicks(i64),
    Breach,
}

enum Placement {
    Transfer(i64),
    Mode([Option<trace7_rules::cards::orders::modes::ModeId>; 2]),
    Payment,
    Distribution(i64),
}

fn placement(v: &Observation) -> Option<Placement> {
    use trace7_rules::cards::orders::Rule;
    let d = rules(v.focus.as_ref()?)?;
    if let Some(n) = crate::corp::recycling_capacity(d) {
        return Some(Placement::Distribution(i64::from(n)));
    }
    // Repeated placements can be on the play instruction itself
    // instead of a distribution rule. Retain the chosen recipient.
    let Some(rule) = d.order_rule else {
        if crate::corp::free_placement(d).is_some() {
            return Some(Placement::Payment);
        }
        use trace7_rules::cards::{CorpEffect, Orders};
        return d.play.iter().find_map(|step| match step {
            Effect::Corp(CorpEffect::Orders(Orders::PlaceIndividually(n))) => {
                Some(Placement::Distribution(i64::from(*n)))
            }
            _ => None,
        });
    };
    match rule {
        Rule::Transfer {
            ice_only: false,
            amount_limit: Some((n, _)),
            ..
        } => Some(Placement::Transfer(i64::from(*n))),
        Rule::Modes(_) => crate::corp::placement_play(d).map(|p| Placement::Mode(p.modes)),
        Rule::Distribution { total, .. } => Some(Placement::Distribution(i64::from(*total))),
        _ if d.tag_placement().is_some() => Some(Placement::Payment),
        _ => None,
    }
}

fn focus(v: &Observation) -> Option<&str> {
    if v.phase != "choice"
        || v.ordering
        || v.suggested_funding.is_some()
        || v.trace.is_some()
        || v.psi.is_some()
        || v.window.is_some() && v.offers.iter().any(|o| o.early_answer)
    {
        return None;
    }
    Some(&v.focus.as_ref()?.uid)
}

fn server<'a>(v: &Observation, a: &'a Offer) -> Option<&'a str> {
    a.mode
        .as_deref()
        .or(a.server.as_deref())
        .filter(|s| v.servers.iter().any(|t| t.id == *s))
}

impl Want {
    // None means an intermediate question. Some(false) on every legal
    // option means the original plan is stale and must be abandoned.
    fn matches(&self, v: &Observation, a: &Offer) -> Option<bool> {
        if a.trigger || a.early_answer {
            return None;
        }
        let target = |uid: &String| a.card.as_ref() == Some(uid);
        match self {
            Self::Advance(card)
                if a.advances_target()
                    || (a.kind == OfferKind::Select
                        && a.id.is_some_and(|id| id.card().kind == Kind::Ice)
                        && v.focus
                            .as_ref()
                            .and_then(rules)
                            .and_then(|d| d.target())
                            .is_some_and(|q| {
                                matches!(
                                    q.destination,
                                    trace7_rules::cards::selection::Destination::AdvanceAndLock(_)
                                )
                            })) =>
            {
                Some(target(card))
            }
            Self::Tutor(print) if a.card_pick && a.kind == OfferKind::Select => {
                Some(a.id == Some(*print))
            }
            Self::Run(site) if a.pick_purpose == Some(PickPurpose::Run) => {
                server(v, a).map(|s| s == site)
            }
            Self::Install(w) if !v.side.is_corp() => {
                if let Some(uid) = &w.sacrifice
                    && a.pick_purpose
                        == Some(if w.target.is_none() && w.title.is_none() {
                            PickPurpose::Replace
                        } else {
                            PickPurpose::Trash
                        })
                {
                    return Some(target(uid));
                }
                if w.target.is_some() || w.title.is_some() {
                    return matches!(
                        a.pick_purpose,
                        Some(PickPurpose::Install | PickPurpose::Search)
                    )
                    .then(|| w.target.as_ref().map_or_else(|| a.id == w.title, target));
                }
                match w.finish.as_ref()? {
                    Parameter::Ice(card)
                        if matches!(
                            a.pick_purpose,
                            Some(PickPurpose::HostOnIce | PickPurpose::MarkIce)
                        ) =>
                    {
                        Some(target(card))
                    }
                    Parameter::Server(site) => server(v, a).map(|s| s == site),
                    Parameter::Power(n) => a.amount.map(|x| x == *n),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

impl Boundary {
    fn current(&self, v: &Observation) -> bool {
        let Some(r) = &v.run else { return false };
        if self.server != r.server
            || self.via != r.source_handle
            || v.accessing.is_some()
            || v.phase == "movement"
        {
            return false;
        }
        let Some(n) = v
            .run_event_count
            .checked_sub(self.at)
            .and_then(|n| usize::try_from(n).ok())
        else {
            return false;
        };
        let Some(first) = v.run_events.len().checked_sub(n) else {
            return false;
        };
        !v.run_events[first..]
            .iter()
            .any(|e| matches!(e, RunEvent::Start { .. } | RunEvent::Redirect))
    }
    fn answer(&self, v: &Observation) -> Option<(usize, Option<usize>)> {
        let source = focus(v)?;
        let i = self.choices.iter().position(|(uid, _)| uid == source)?;
        let wanted = self.choices[i].1;
        let toll = v.offers.iter().any(|o| o.toll == Some(Toll::EndRun));
        let replaces = v
            .offers
            .iter()
            .any(|o| o.pick_purpose == Some(PickPurpose::Replace) && o.amount.is_some());
        if !toll && !replaces {
            return None;
        }
        Some((
            i,
            v.offers.iter().position(|a| {
                !a.trigger
                    && match wanted {
                        Payment::Credits(n) => {
                            toll && a.toll == Some(Toll::Pay) && a.credit_cost == n
                        }
                        Payment::Clicks(n) => {
                            toll && a.toll == Some(Toll::Spend) && a.click_cost == n
                        }
                        Payment::Breach => {
                            replaces
                                && a.pick_purpose == Some(PickPurpose::Replace)
                                && a.amount.is_none()
                                && (a.mode.as_deref() == Some("decline") || a.answer == Some(false))
                        }
                    }
            }),
        ))
    }
}

/// A projected copy without an ice assignment cannot stand in for
/// the actual installation when pricing the next action.
pub(crate) fn ice_bound(id: PrintId) -> bool {
    definition(id).is_some_and(|d| d.modifiers.contains(&Modifier::HostIce))
        || effects(id, Event::Installed).any(|e| matches!(e, Effect::Runner(RunnerEffect::MarkIce)))
}

pub(crate) fn site_bound(id: PrintId) -> bool {
    definition(id).is_some_and(|d| {
        d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::BreakAtDesignation(_)))
    })
}

impl Seat<'_> {
    // A stale server choice is replanned from the current menu. Exclude
    // this unassigned copy when finding holes in the existing rig.
    pub(crate) fn best_designation(&self, id: PrintId, unassigned: Option<&str>) -> Option<String> {
        let tool = Seen {
            id: Some(id),
            ..Default::default()
        };
        self.view
            .servers
            .iter()
            .rev()
            .filter(|site| {
                unassigned.is_none()
                    || self
                        .view
                        .offers
                        .iter()
                        .any(|a| server(self.view, a) == Some(site.id.as_str()))
            })
            .max_by_key(|site| {
                let uncovered = site
                    .ice
                    .iter()
                    .filter(|ice| {
                        ice.rezzed
                            && self.breaker_price(&tool, ice).is_some()
                            && if let Some(source) = unassigned {
                                self.rig()
                                    .filter(|p| p.uid != source)
                                    .all(|p| self.breaker_price(p, ice).is_none())
                            } else {
                                self.row_price(ice).is_none()
                            }
                    })
                    .count();
                (
                    self.view.run.as_ref().is_some_and(|r| r.server == site.id),
                    uncovered,
                    self.coverage_gain(site, &tool, unassigned),
                    self.run(&site.id, 0),
                )
            })
            .map(|s| s.id.clone())
    }
    pub(super) fn choose_designation(&self) -> Option<usize> {
        let v = self.view;
        let source = v.focus.as_ref()?;
        let id = source.id?;
        if !v
            .offers
            .iter()
            .any(|a| a.pick_purpose == Some(PickPurpose::TargetServer))
            || !site_bound(id)
        {
            return None;
        }
        let target = self.best_designation(id, Some(&source.uid))?;
        v.offers
            .iter()
            .position(|a| server(v, a) == Some(target.as_str()))
    }
}

fn prepare(s: &Seat<'_>, id: PrintId, credits: i64) -> Option<Parameter> {
    let definition = definition(id)?;
    let v = s.view;
    let current = v.run.as_ref().and_then(|r| r.ice.as_ref());
    let triggers = || effects(id, Event::Installed);
    if current.is_none()
        && let Some(ice) = s.bypass_mark(id, credits, 2)
    {
        return Some(Parameter::Ice(ice.uid.clone()));
    }
    if current.is_none()
        && let Some((_, ice)) = s.break_mark(id)
    {
        return Some(Parameter::Ice(ice.uid.clone()));
    }
    if current.is_none()
        && definition.modifiers.contains(&Modifier::HostIce)
        && let Some(target) = s.choose_host(id, credits)
    {
        return Some(Parameter::Ice(target));
    }
    if ice_bound(id) {
        return v
            .servers
            .iter()
            .flat_map(|site| &site.ice)
            .rev()
            .max_by_key(|ice| {
                (
                    current.is_some_and(|p| p.uid == ice.uid),
                    ice.rezzed,
                    s.row_price(ice).is_none(),
                    s.ice_threat(ice),
                    ice.strength,
                )
            })
            .map(|p| Parameter::Ice(p.uid.clone()));
    }
    if triggers().any(|e| matches!(e, Effect::Runner(RunnerEffect::DesignateServer(_)))) {
        // Coverage is meaningful only for a designated breaker. A
        // payout or delayed run compares the post-install legal menu.
        if !site_bound(id) {
            return None;
        }
        return s.best_designation(id, None).map(Parameter::Server);
    }
    installation_power(v, id, credits).map(Parameter::Power)
}

/// Share the purchasable strength with initial install pricing. The target
/// selection and the later purchase use the same visible defenses and cash.
pub(crate) fn installation_power(v: &Observation, id: PrintId, credits: i64) -> Option<i64> {
    power_for(v, id, credits, v.run.as_ref().and_then(|r| r.ice.as_ref()))
}

pub(crate) fn power_for(
    v: &Observation,
    id: PrintId,
    credits: i64,
    current: Option<&Seen>,
) -> Option<i64> {
    let terms = definition(id)?.power_purchase?;
    if !effects(id, Event::Installed).any(|e| matches!(e, Effect::Runner(RunnerEffect::BuyPower))) {
        return None;
    }
    let budget = Budget {
        credits: credits.max(0).try_into().ok()?,
        strength: id.card().strength.unwrap_or_default(),
        power: 0,
    };
    let mut ice = v
        .servers
        .iter()
        .flat_map(|site| &site.ice)
        .filter(|p| p.rezzed)
        .filter_map(|p| {
            Some(Defense {
                rows: p.subs.len(),
                strength: p.strength?.try_into().ok()?,
                current: current.is_some_and(|ice| ice.uid == p.uid),
            })
        });
    (terms.suggest)(&budget, &mut ice).map(i64::from)
}

fn program(
    s: &Seat<'_>,
    change: crate::runner::InstallMove<'_>,
    discount: i64,
    bank: i64,
) -> Option<(i64, i64)> {
    let id = change.id;
    if id.card().kind != Kind::Program {
        return None;
    }
    let (price, paid) = change.price(discount, None)?;
    if price > bank {
        return None;
    }
    let offer = Offer {
        kind: OfferKind::Play,
        id: Some(id),
        card: change.heap_uid().map(str::to_owned),
        credit_cost: price,
        ..Default::default()
    };
    let d = definition(id)?;
    let mut value = s.with_payment(&paid, |s| s.play_value(&offer, id.card(), d));
    if let Some(run) = s.view.run.as_ref()
        && let Some(ice) = run.ice.as_ref()
        && s.installed_passage(change, ice, s.server(&run.server), &paid)
            .is_some_and(|cost| cost + price <= bank)
    {
        value += 200;
    }
    (value > 0).then_some((value, bank - price))
}

impl Install {
    fn from_heap(install: crate::runner::HeapInstall<'_>, host: Option<&Seen>) -> Self {
        Self {
            sacrifice: install.sacrifice.map(|p| p.uid.clone()),
            target: Some(install.target.uid.clone()),
            finish: host.map(|p| Parameter::Ice(p.uid.clone())),
            title: None,
        }
    }
}

/// When the live rows are lethal, a heap install may be just the
/// first step. Price the tutor and actual breaker against separate
/// funds. Commit only this step and quote again after any memory trash.
fn rescue(s: &Seat<'_>, a: &Offer) -> Option<Install> {
    if a.kind != OfferKind::Ability || s.level != ARCHITECT || s.view.phase != "encounter-ice" {
        return None;
    }
    let heap = rules(a)?.heap_install;
    if heap.is_none() && a.direct_ability()?.program_search_fee().is_none() {
        return None;
    }
    let run = s.view.run.as_ref()?;
    let ice = s.ice()?;
    if run.no_spend || s.unbroken_damage(ice) <= s.hand.len() as i64 || s.flatline_blocked() {
        return None;
    }
    let site = s.server(&run.server);
    let retired = s.rig().find(|p| Some(&p.uid) == a.card.as_ref());
    let cash = s.credits + run.credits - a.credit_cost;
    let quote = |change: crate::runner::InstallMove<'_>,
                 discount,
                 bank: i64,
                 previous: Option<&crate::accounts::InstallSpend>| {
        let change = change.retiring(retired);
        let (price, paid) = change.price(discount, previous)?;
        let pass = s.installed_passage(change, ice, site, &paid)?;
        (bank >= price + pass).then_some((bank - price - pass, bank - price))
    };
    let mut stack = None;
    let mut from_stack = |bank, previous: Option<crate::accounts::InstallSpend>| {
        let cards = stack.get_or_insert_with(|| s.remaining_stack().unwrap_or_default());
        cards
            .iter()
            .filter(|(id, n)| **n > 0 && id.card().kind == Kind::Program)
            .filter_map(|(&id, _)| {
                Some((quote(s.new_install(id), 0, bank, previous.as_ref())?, id))
            })
            .max()
    };
    if let Some(heap) = heap {
        if heap.trade_hint.is_some() || s.heap_locked() {
            return None;
        }
        let targets = || {
            s.remaining_heap()
                .filter_map(|p| Some((p, p.id.filter(|id| (heap.accepts)(*id))?)))
        };
        // Prefer a direct install over an intermediate search.
        let discount = i64::from(heap.discount);
        if let Some((p, id, (_, left))) = targets()
            .filter_map(|(p, id)| Some((p, id, quote(s.heap_install(p)?, discount, cash, None)?)))
            .max_by_key(|t| t.2)
        {
            return Some(Install {
                target: Some(p.uid.clone()),
                finish: prepare(s, id, left),
                ..Default::default()
            });
        }
        for (p, id) in targets() {
            if let Some(fee) = definition(id).and_then(|d| d.program_search_fee())
                && let Some((price, used)) =
                    s.heap_install(p)?.retiring(retired).price(discount, None)
                && from_stack(cash - price - i64::from(fee), Some(used)).is_some()
            {
                return Some(Install {
                    target: Some(p.uid.clone()),
                    ..Default::default()
                });
            }
        }
        return None;
    }
    let ((_, left), id) = from_stack(cash, None)?;
    Some(Install {
        title: Some(id),
        finish: prepare(s, id, left),
        ..Default::default()
    })
}

fn install(s: &Seat<'_>, a: &Offer) -> Option<Install> {
    let id = a.id?;
    let d = definition(id)?;
    let bank = s.credits + s.view.run.as_ref().map_or(0, |r| r.credits) - a.credit_cost;
    if let Some((program, host)) = s.run_trojan(a) {
        return Some(Install {
            target: Some(program.uid.clone()),
            finish: Some(Parameter::Ice(host.uid.clone())),
            ..Default::default()
        });
    }
    if a.kind == OfferKind::Ability
        && let Some((slot, _)) = s.via_discount(d, Some(a))
    {
        let purchase = &s.view.offers[slot];
        let mut chosen = install(s, purchase).unwrap_or_default();
        chosen.target = purchase.card.clone();
        return Some(chosen);
    }
    if a.kind == OfferKind::Play {
        let sacrifice = s.attack_replacement(a).map(|(_, uid)| uid.to_owned());
        let finish = s
            .bound_install()
            .filter(|binding| std::ptr::eq(&s.view.offers[binding.action], a))
            .map(|binding| binding.choice)
            .or_else(|| prepare(s, id, bank));
        return (sacrifice.is_some()
            || finish.is_some()
            || d.program_host.is_some_and(|h| h.search.is_some()))
        .then_some(Install {
            sacrifice,
            finish,
            ..Default::default()
        });
    }
    if let Some(plan) = rescue(s, a) {
        return Some(plan);
    }
    if let Some(heap) = d.heap_install {
        if let Some((binding, host)) = s.heap_preparation()
            && std::ptr::eq(a, &s.view.offers[binding.action])
        {
            return Some(Install::from_heap(binding, Some(host)));
        }
        if let Some((slot, Some(binding))) = s.reply_income()
            && std::ptr::eq(&s.view.offers[slot], a)
        {
            return Some(Install::from_heap(binding, None));
        }
        if let Some((_, binding)) = s.productive_recovery(a) {
            return Some(Install::from_heap(binding, None));
        }
        let sacrifice = heap.trade_hint.and_then(|_| {
            s.rig()
                .filter(|p| p.id.is_some_and(|i| i.card().kind == Kind::Program))
                .min_by_key(|p| {
                    (
                        rules(p).is_some_and(|d| d.breaker.is_some()),
                        p.counters.virus + p.counters.power,
                        p.id.and_then(|i| i.card().cost),
                    )
                })
        });
        let retired = sacrifice.or_else(|| s.rig().find(|p| Some(&p.uid) == a.card.as_ref()));
        let (target, print, _, credits) = s
            .remaining_heap()
            .rev()
            .filter_map(|p| {
                let print = p.id.filter(|&id| (heap.accepts)(id))?;
                let (value, credits) = program(
                    s,
                    s.heap_install(p)?.retiring(retired),
                    heap.discount.into(),
                    bank,
                )?;
                Some((p, print, value, credits.min(bank)))
            })
            .max_by_key(|item| item.2)?;
        return Some(Install {
            sacrifice: sacrifice.map(|p| p.uid.clone()),
            target: Some(target.uid.clone()),
            title: None,
            finish: prepare(s, print, credits),
        });
    }
    if s.level == ARCHITECT && a.direct_ability()?.program_search_fee().is_some() {
        if let Some(title) = s.funded_tutor_target(a) {
            return Some(Install {
                title: Some(title),
                ..Default::default()
            });
        }
        let retired = s.rig().find(|p| Some(&p.uid) == a.card.as_ref());
        // A registered list is unordered. Select a title, never a hypothetical stack handle.
        let (title, _, credits) = s
            .own?
            .iter()
            .filter_map(|(&title, &copies)| {
                let visible = s
                    .rig()
                    .chain(&s.view.hand)
                    .chain(&s.view.runner.discard)
                    .filter(|p| p.id == Some(title))
                    .count();
                if visible >= usize::from(copies) {
                    return None;
                }
                let (value, credits) = program(s, s.new_install(title).retiring(retired), 0, bank)?;
                Some((title, value, credits))
            })
            .max_by_key(|item| item.1)?;
        return Some(Install {
            title: Some(title),
            finish: prepare(s, title, credits),
            ..Default::default()
        });
    }
    None
}

impl Seat<'_> {
    /// Select an install from the Runner's own registered multiset. At
    /// encounter time a necessary breaker is worth searching for only if
    /// the search, installation and actual passage can all be funded.
    pub(super) fn search_during_encounter(&self, offer: &Offer) -> bool {
        if self.level != ARCHITECT
            || offer.kind != OfferKind::Ability
            || self.view.phase != "encounter-ice"
        {
            return false;
        }
        let Some(run) = self.view.run.as_ref() else {
            return false;
        };
        let Some(ice) = &run.ice else {
            return false;
        };
        let available = self.credits + run.credits;
        if self.ice_threat(ice) == 0 || self.row_price(ice).is_some_and(|price| price <= available)
        {
            return false;
        }
        if rescue(self, offer).is_some() {
            return true;
        }
        let Some(plan) = install(self, offer) else {
            return false;
        };
        let (change, discount) = if let Some(id) = plan.title {
            (self.new_install(id), 0)
        } else if let Some(handle) = plan.target
            && let Some(change) = self
                .view
                .runner
                .discard
                .iter()
                .find(|p| p.uid == handle)
                .and_then(|p| self.heap_install(p))
            && let Some(heap) = rules(offer).and_then(|d| d.heap_install)
        {
            (change, i64::from(heap.discount))
        } else {
            return false;
        };
        let retired = self
            .rig()
            .find(|p| Some(&p.uid) == plan.sacrifice.as_ref().or(offer.card.as_ref()));
        let change = change.retiring(retired);
        change.price(discount, None).is_some_and(|(install, paid)| {
            self.installed_passage(change, ice, self.server(&run.server), &paid)
                .is_some_and(|price| price + offer.credit_cost + install <= available)
        })
    }
}

impl Goal {
    fn plan(s: &Seat<'_>, a: &Offer) -> Option<Self> {
        if !matches!(a.kind, OfferKind::Play | OfferKind::Ability) {
            return None;
        }
        let source = a.card.as_ref()?;
        let want = if s.corp() {
            if let Some(target) = s.tutor_goal(a) {
                Want::Tutor(target)
            } else {
                Want::Advance(s.corp_target(a)?)
            }
        } else if let Some(id) = s.breaker_tutor(a) {
            Want::Tutor(id)
        } else if !a.run_targets.is_empty()
            && rules(a).is_some_and(|d| d.run_notes.automatic.is_some())
            && let Some((slot, site)) = s.finish_hand()
            && s.view.offers[slot].card.as_ref() == Some(source)
            && a.run_targets.contains(&site)
        {
            Want::Run(site)
        } else if !a.run_targets.is_empty() {
            // In open-list play a new destination menu is a fresh plan.
            // The event is already paid and the top of R&D may now be
            // one click away from the mandatory draw.
            if s.opponent.is_some() {
                return None;
            }
            let (site, _) = a
                .run_targets
                .iter()
                .rev()
                .map(|site| (site, s.offered_route(a, site)))
                .filter(|(_, score)| *score > 0)
                .max_by_key(|(_, score)| *score)?;
            Want::Run(site.clone())
        } else {
            Want::Install(install(s, a)?)
        };
        Some(Self {
            source: source.clone(),
            want,
        })
    }
}

impl Intent {
    #[cfg(test)]
    pub(crate) fn has_tutor_goal(&self) -> bool {
        self.goal
            .as_ref()
            .is_some_and(|g| matches!(g.want, Want::Tutor(_)))
    }

    pub(super) fn observe(&mut self, v: &Observation, level: u8) {
        if self.turn != v.turn || level == APPRENTICE || v.phase == "action" {
            *self = Self {
                turn: v.turn,
                ..Self::default()
            };
        }
        if v.suggested_funding.is_none()
            && let Some(moved) = self.expend.take()
        {
            self.goal = moved.resolve(v);
        }
        if self.boundary.as_ref().is_some_and(|b| !b.current(v)) {
            self.boundary = None;
        }
        if self.reinstall.as_ref().is_some_and(|p| !p.current(v)) {
            self.reinstall = None;
        }
    }

    /// The resource payment and later placement need the same recipient.
    pub(super) fn advance_recipient<'v>(&self, v: &'v Observation) -> Option<&'v Seen> {
        let g = self.goal.as_ref()?;
        if self.turn != v.turn || g.source != focus(v)? {
            return None;
        }
        let Want::Advance(uid) = &g.want else {
            return None;
        };
        v.servers
            .iter()
            .flat_map(|s| s.root_contents())
            .find(|p| &p.uid == uid && crate::agenda(*p) && !p.cannot_score)
    }

    pub(super) fn follow(&self, v: &Observation, level: u8) -> Option<usize> {
        if level == APPRENTICE || self.turn != v.turn {
            return None;
        }
        if let Some(plan) = &self.reinstall
            && plan.current(v)
            && let Some(index) = v.offers.iter().position(|a| plan.matches(a))
        {
            return Some(index);
        }
        let source = focus(v)?;
        if let Some(b) = &self.boundary
            && b.current(v)
            && let Some((_, Some(i))) = b.answer(v)
        {
            return Some(i);
        }
        let g = self.goal.as_ref().filter(|g| g.source == source)?;
        if matches!(g.want, Want::Advance(_))
            && let Some(plan) = placement(v)
        {
            let recipient = self.advance_recipient(v)?;
            if let Placement::Mode(row) = plan {
                for mode in row.into_iter().flatten() {
                    if let Some(i) = v
                        .offers
                        .iter()
                        .position(|o| o.mode.as_deref() == Some(mode.name()))
                    {
                        return Some(i);
                    }
                }
            }
            if let Placement::Transfer(limit) = plan
                && v.offers
                    .iter()
                    .any(|o| o.pick_purpose == Some(PickPurpose::MoveFrom))
            {
                let (donor, _) = crate::corp::transfer_donor(v, recipient, limit)?;
                return v.offers.iter().position(|o| {
                    o.pick_purpose == Some(PickPurpose::MoveFrom)
                        && o.card.as_ref() == Some(&donor.uid)
                });
            }
            if matches!(plan, Placement::Payment)
                && let Some(limit) = v.offers.iter().filter_map(|o| o.amount).max()
            {
                let amount = crate::corp::placement_payment(v, recipient, limit);
                return v.offers.iter().position(|o| o.amount == Some(amount));
            }
            // A split shipment can use its spare counters elsewhere once
            // this agenda is ready and earns no additional points.
            if let Placement::Distribution(total) = plan
                && crate::corp::placement_payment(v, recipient, total) == 0
            {
                return None;
            }
        }
        v.offers
            .iter()
            .position(|a| g.want.matches(v, a) == Some(true))
    }

    /// Bind an evaluated approach to the actual run and physical source.
    /// A new run on the same server must not consume these payments.
    pub(crate) fn plan_exit(&mut self, v: &Observation, choices: Vec<(String, Payment)>) {
        self.turn = v.turn;
        self.boundary = v
            .run
            .as_ref()
            .filter(|r| {
                !choices.is_empty() && !v.side.is_corp() && !r.no_access && r.ice_ahead == 0
            })
            .map(|r| Boundary {
                server: r.server.clone(),
                via: r.source_handle.clone(),
                at: v.run_event_count,
                choices,
            });
    }

    #[cfg(test)]
    pub(crate) fn choose_heap(
        &mut self,
        v: &Observation,
        binding: crate::runner::HeapInstall<'_>,
        host: &Seen,
    ) {
        assert!(binding.hosts.contains(&host.uid));
        self.turn = v.turn;
        self.goal = Some(Goal {
            source: v.offers[binding.action].card.clone().unwrap(),
            want: Want::Install(Install::from_heap(binding, Some(host))),
        });
    }

    pub(crate) fn installing(&self) -> Option<&str> {
        let goal = self.goal.as_ref()?;
        matches!(goal.want, Want::Install(_)).then_some(goal.source.as_str())
    }

    /// A priced installation names this copy's nested parameter. Keep
    /// the funding or memory release and replan any subsequent run.
    pub(super) fn bind_install(&mut self, a: &Offer, parameter: &Parameter) {
        if let Some(g) = &mut self.goal
            && a.card.as_ref() == Some(&g.source)
            && let Want::Install(w) = &mut g.want
        {
            w.finish = Some(parameter.clone());
        }
    }

    pub(super) fn bind_run(&mut self, a: &Offer, site: &str) {
        if let Some(source) = &a.card {
            self.goal = Some(Goal {
                source: source.clone(),
                want: Want::Run(site.to_owned()),
            });
        }
    }

    pub(super) fn remember_for(&mut self, s: &Seat<'_>, a: &Offer) {
        if s.level == APPRENTICE {
            return;
        }
        let v = s.view;
        self.turn = v.turn;
        if let Some(next) = Reinstall::plan(v, a) {
            self.reinstall = Some(next);
        } else if let Some(plan) = &mut self.reinstall {
            // A different selection, a decline or the destination itself
            // consumes the plan. Do not retarget a later install prompt.
            if plan.matches(a) && !plan.placing {
                plan.placing = a.pick_purpose == Some(PickPurpose::Install);
            } else if v
                .offers
                .iter()
                .any(|o| o.pick_purpose == Some(PickPurpose::Install))
            {
                self.reinstall = None;
            }
        }
        if v.phase == "movement" && a.kind == OfferKind::Continue {
            self.plan_exit(v, s.completion_choices().unwrap_or_default());
        } else if let Some(b) = &mut self.boundary
            && let Some((i, _)) = b.answer(v)
        {
            b.choices.remove(i);
            if b.choices.is_empty() {
                self.boundary = None;
            }
        }
        if let Some(plan) = Expend::plan(s, a) {
            self.expend = Some(plan);
            self.goal = None;
            return;
        }
        if let Some(new) = Goal::plan(s, a) {
            self.goal = Some(new);
            return;
        }
        let Some(mut g) = self.goal.take() else {
            return;
        };
        if focus(v) != Some(&g.source) {
            if v.phase == "choice" || v.suggested_funding.is_some() {
                self.goal = Some(g);
            }
            return;
        }
        // Keep the recipient through amount, donor and repeated counter
        // decisions on this physical source. Drop a mismatched choice.
        if matches!(g.want, Want::Advance(_))
            && match placement(v) {
                Some(Placement::Mode(row)) => row
                    .into_iter()
                    .flatten()
                    .any(|id| a.mode.as_deref() == Some(id.name())),
                Some(Placement::Payment) => a.amount.is_some(),
                // Intermediate batch payments are not placement decisions.
                // Keep the recipient through both pickers and confirmation.
                Some(Placement::Distribution(_))
                    if v.offers.iter().any(|o| {
                        matches!(
                            o.pick_purpose,
                            Some(PickPurpose::Trash | PickPurpose::Recycle)
                        )
                    }) =>
                {
                    true
                }
                Some(_) => g.want.matches(v, a) == Some(true),
                None => false,
            }
        {
            self.goal = Some(g);
            return;
        }
        if matches!(g.want, Want::Install(_))
            && !v.offers.iter().any(|o| g.want.matches(v, o).is_some())
        {
            self.goal = Some(g);
            return;
        }
        if let Want::Install(w) = &mut g.want {
            if matches!(
                a.pick_purpose,
                Some(PickPurpose::Trash | PickPurpose::Replace)
            ) && w.sacrifice.is_some()
                && a.card == w.sacrifice
            {
                w.sacrifice = None;
                self.goal = Some(g);
            } else if matches!(
                a.pick_purpose,
                Some(PickPurpose::Install | PickPurpose::Search)
            ) && w.finish.is_some()
                && let Some(card) = &a.card
                && (w.target.as_ref() == Some(card) || w.title.is_some() && a.id == w.title)
            {
                g.source = card.clone();
                w.target = None;
                w.title = None;
                w.sacrifice = None;
                self.goal = Some(g);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Context, Memory, tests::position};
    use trace7_rules::{Side, id, observation::Run};

    fn remember(intent: &mut Intent, v: &Observation, i: usize) {
        let memory = Memory::default();
        let seat = Seat::new(
            v,
            &memory,
            Context {
                level: ARCHITECT,
                ..Default::default()
            },
        );
        intent.remember_for(&seat, &v.offers[i]);
    }

    #[test]
    fn prepared_install_follows_only_the_chosen_copy_across_funding_and_ownership_change() {
        let mut v = position(Side::Runner, "choice");
        let mut intent = Intent {
            turn: v.turn,
            goal: Some(Goal {
                source: "chip".into(),
                want: Want::Install(Install {
                    sacrifice: Some("spent".into()),
                    target: Some("second".into()),
                    title: None,
                    finish: Some(Parameter::Ice("wall".into())),
                }),
            }),
            ..Default::default()
        };
        let card = |uid: &str| Seen {
            uid: uid.into(),
            ..Default::default()
        };
        let select = |uid: &str, purpose| Offer {
            kind: OfferKind::Select,
            pick_purpose: PickPurpose::from_key(purpose),
            id: Some(id("parasite").unwrap()),
            card: Some(uid.into()),
            ..Default::default()
        };
        v.focus = Some(card("chip"));
        v.offers = vec![select("spent", "trash")];
        assert_eq!(intent.follow(&v, 2), Some(0));
        remember(&mut intent, &v, 0);
        v.offers = vec![select("first", "install"), select("second", "install")];
        v.suggested_funding = Some(1);
        assert_eq!(intent.follow(&v, 2), None);
        remember(&mut intent, &v, 0);
        v.suggested_funding = None;
        assert_eq!(intent.follow(&v, 2), Some(1));
        remember(&mut intent, &v, 1);
        v.offers = vec![select("wall", "hostOnIce")];
        assert_eq!(intent.follow(&v, 2), None);
        v.focus = Some(card("second"));
        assert_eq!(intent.follow(&v, 2), Some(0));
        v.offers = vec![select("different", "hostOnIce")];
        assert_eq!(intent.follow(&v, 2), None);
        remember(&mut intent, &v, 0);
        assert!(intent.goal.is_none());
    }

    #[test]
    fn spending_clicks_at_approach_preserves_the_plan_for_the_breach_prompt() {
        let mut v = position(Side::Runner, "movement");
        v.corp.hand_size = 1;
        v.runner.clicks = 3;
        v.runner.credits = 5;
        v.run = Some(Run {
            server: "hq".into(),
            source: Some(id("account_siphon").unwrap()),
            source_handle: Some("event".into()),
            ..Default::default()
        });
        v.servers.push(trace7_rules::observation::Server {
            id: "hq".into(),
            root: vec![Seen {
                uid: "toll".into(),
                id: Some(id("manegarm_skunkworks").unwrap()),
                rezzed: true,
                ..Default::default()
            }],
            ..Default::default()
        });
        v.offers.push(Offer {
            kind: OfferKind::Continue,
            ..Default::default()
        });
        let mut intent = Intent::default();
        remember(&mut intent, &v, 0);
        // Paying the approach alone leaves an optional replacement open.
        // A plan that needs the breach can explicitly reserve it.
        let mut open = intent.clone();
        intent.plan_exit(
            &v,
            vec![
                ("toll".into(), Payment::Clicks(2)),
                ("event".into(), Payment::Breach),
            ],
        );
        v.phase = "choice";
        v.focus = Some(Seen {
            uid: "toll".into(),
            ..Default::default()
        });
        v.offers = vec![
            Offer {
                toll: Some(Toll::EndRun),
                ..Default::default()
            },
            Offer {
                toll: Some(Toll::Spend),
                click_cost: 2,
                ..Default::default()
            },
        ];
        assert_eq!(intent.follow(&v, ARCHITECT), Some(1));
        assert_eq!(open.follow(&v, ARCHITECT), Some(1));
        remember(&mut open, &v, 1);
        remember(&mut intent, &v, 1);
        v.runner.clicks -= 2;
        v.focus.as_mut().unwrap().uid = "event".into();
        v.offers = vec![
            Offer {
                pick_purpose: Some(PickPurpose::Replace),
                amount: Some(0),
                ..Default::default()
            },
            Offer {
                pick_purpose: Some(PickPurpose::Replace),
                answer: Some(false),
                ..Default::default()
            },
        ];
        assert_eq!(intent.follow(&v, ARCHITECT), Some(1));
        assert_eq!(open.follow(&v, ARCHITECT), None);
        assert_eq!(crate::choose(&v, ARCHITECT).unwrap(), 1);
    }

    #[test]
    fn redirected_run_may_not_spend_a_previous_runs_toll_even_back_at_the_same_site() {
        let mut v = position(Side::Runner, "choice");
        v.run = Some(Run {
            server: "hq".into(),
            source_handle: Some("event".into()),
            ..Default::default()
        });
        v.focus = Some(Seen {
            uid: "toll".into(),
            ..Default::default()
        });
        v.offers = vec![
            Offer {
                toll: Some(Toll::EndRun),
                ..Default::default()
            },
            Offer {
                toll: Some(Toll::Spend),
                click_cost: 2,
                ..Default::default()
            },
        ];
        let mut intent = Intent {
            turn: v.turn,
            boundary: Some(Boundary {
                server: "hq".into(),
                via: Some("event".into()),
                at: 3,
                choices: vec![("toll".into(), Payment::Clicks(2))],
            }),
            ..Default::default()
        };
        v.run_event_count = 4;
        v.run_events = vec![RunEvent::Bid];
        assert_eq!(intent.follow(&v, 2), Some(1));
        v.run.as_mut().unwrap().source_handle = Some("different".into());
        assert_eq!(intent.follow(&v, 2), None);
        v.run.as_mut().unwrap().source_handle = Some("event".into());
        v.run_events[0] = RunEvent::Redirect;
        intent.observe(&v, 2);
        assert!(intent.boundary.is_none());
    }
}

#[cfg(test)]
mod installs;

#[cfg(test)]
mod coverage;

#[cfg(test)]
mod tutor;
