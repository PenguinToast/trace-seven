//! An account is identified by its physical card, never its position in
//! the rig. The two public accounts bracket the eligible installed cards.
use super::*;
use crate::{Kind, Piece, PrintId};
use trace7_cards::Modifier::*;
use trace7_cards::bonuses::{CreditScope, Spend, TrashReason};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Purpose {
    Ordinary,
    RemoveTag,
    Trash,
    Ability(Uid),
    Stealth(Uid),
    Install(PrintId),
    PlayEvent,
    PlayRunEvent,
    Trace,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Source {
    Run,
    Card(Uid),
    Pool,
}

/// What a card can provide, independent of its current balance, suppression
/// and the bill being paid. A borrowed ability changes the spending rule,
/// never the subtypes of the physical card holding the credits.
#[derive(Clone, Copy)]
pub struct CreditSource {
    pub recurring: bool,
    pub stealth: bool,
    method: Method,
}

#[derive(Clone, Copy)]
enum Method {
    Restricted(fn(Spend) -> bool),
    Companion(trace7_cards::CompanionSpend),
    DuringRun,
    Resolving,
}

impl CreditSource {
    /// Shared by the live companion and a forecast of the same sponsor.
    pub fn companion_install(spend: Spend) -> bool {
        matches!(spend, Spend::Install(id) if !id.card().has_subtype("connection"))
    }

    /// An ability is paid by its physical user. Host restrictions refer
    /// to that user's installation and to the current encounter, never
    /// to every card that could have activated a similar ability.
    pub fn permits_ability(
        accepts: fn(Spend) -> bool,
        target: PrintId,
        hosted_here: bool,
        encountering_host: bool,
    ) -> bool {
        accepts(Spend::Ability(target))
            || hosted_here && accepts(Spend::HostedAbility)
            || encountering_host && accepts(Spend::EncounterHostAbility(target))
    }

    pub(crate) fn declared(g: &Game, p: &Piece) -> Option<Self> {
        let text = g.ability_text(p)?;
        let recurring = text.bonuses.recurring;
        let method = if let Some(accepts) = recurring.map(|r| r.accepts).or(text.hosted_credits) {
            Method::Restricted(accepts)
        } else if p.id.card().kind == Kind::Event {
            // A run may have been built by a callback or a follow-up.
            // Its captured instruction, not the print's list of possible
            // runs, identifies the physical account for this activation.
            if g.active_run().and_then(|r| r.credit_source()) != Some(p.uid)
                && g.runner_pending
                    .as_ref()
                    .and_then(|p| p.run_credit_source())
                    != Some(p.uid)
                && !text.modifiers.contains(&TrashBudget)
                && !text.modifiers.contains(&LockRunnerPool)
            {
                return None;
            }
            Method::Resolving
        } else {
            text.modifiers.iter().find_map(|m| match *m {
                CompanionCredits { spend, .. } => Some(Method::Companion(spend)),
                RunCredits => Some(Method::DuringRun),
                _ => None,
            })?
        };
        Some(Self {
            recurring: recurring.is_some(),
            stealth: p.id.card().has_subtype("stealth"),
            method,
        })
    }

    fn account(self, p: &Piece) -> Account {
        let mut a = Account::new(Source::Card(p.uid), p.credits);
        a.recurring = self.recurring;
        a.stealth = self.stealth;
        a.companion = p.id.card().has_subtype("companion");
        a
    }

    pub(super) fn corp(self, p: &Piece, spend: Spend) -> Option<Account> {
        let Method::Restricted(accepts) = self.method else {
            return None;
        };
        accepts(spend).then(|| self.account(p))
    }

    fn runner(self, p: &Piece, purpose: Purpose) -> Option<Account> {
        (self.stealth || !matches!(purpose, Purpose::Stealth(_))).then(|| self.account(p))
    }
}

/// A forecast changes the timing of the bill, never the source's rules
/// about the target, server or kind of payment.
#[derive(Clone, Copy)]
enum Window<'a> {
    Live,
    BeforeRun,
    Approach { site: &'a str, initiator: Uid },
    Breach { site: &'a str, successful: bool },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub source: Source,
    pub total: i16,
    pub recurring: bool,
    pub upkeep: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub companion: bool,
    pub empty: bool,
    pub stealth: bool,
}

impl Account {
    // Read the same effective text as eligibility, including borrowed
    // identities. Advice is not part of a saved or signed payment quote.
    fn scope(self, g: &Game) -> CreditScope {
        use trace7_cards::CompanionSpend;
        let Source::Card(uid) = self.source else {
            return CreditScope::Unspecified;
        };
        let Some(text) = g.piece(uid).and_then(|p| g.ability_text(p)) else {
            return CreditScope::Unspecified;
        };
        for modifier in text.modifiers {
            match *modifier {
                RunCredits => return CreditScope::Run,
                CompanionCredits { spend, .. } => {
                    return match spend {
                        CompanionSpend::AfterSuccess => CreditScope::SuccessfulRun,
                        CompanionSpend::Event => CreditScope::Event,
                        CompanionSpend::NonConnectionInstall => CreditScope::NonConnectionInstall,
                        CompanionSpend::ProgramAbilityDuringRun => CreditScope::ProgramDuringRun,
                    };
                }
                _ => {}
            }
        }
        text.credit_scope
    }

    pub(super) fn new(source: Source, total: i16) -> Self {
        Self {
            source,
            total,
            recurring: false,
            upkeep: false,
            companion: false,
            empty: false,
            stealth: false,
        }
    }
    pub(super) fn installed(self, g: &Game) -> bool {
        matches!(self.source, Source::Card(uid) if g.rig.iter().any(|p| p.uid == uid))
    }

    pub fn name(self, g: &Game) -> String {
        match self.source {
            Source::Run => "run".into(),
            Source::Pool => "pool".into(),
            Source::Card(uid) => g.uid(uid),
        }
    }
    pub(super) fn card(
        g: &Game,
        p: &Piece,
        purpose: Purpose,
        target: Option<PrintId>,
        access_price: Option<PrintId>,
    ) -> Option<Self> {
        if p.credits <= 0 {
            return None;
        }
        Self::eligible(g, p, purpose, target, access_price, Window::Live)
    }

    fn eligible(
        g: &Game,
        p: &Piece,
        purpose: Purpose,
        target: Option<PrintId>,
        access_price: Option<PrintId>,
        window: Window<'_>,
    ) -> Option<Self> {
        if !p.faceup || g.suppressed(p.uid) {
            return None;
        }
        let source = CreditSource::declared(g, p)?;
        let mut a = source.runner(p, purpose)?;
        let (server, initiator, successful, encounter) = match window {
            Window::BeforeRun => (None, None, false, None),
            Window::Live => (
                g.active_run().map(|r| r.server.as_str()),
                g.active_run().and_then(|r| r.source),
                g.active_run().is_some_and(|r| r.successful),
                g.run
                    .as_ref()
                    .filter(|r| r.phase == crate::run::Window::EncounterIce)
                    .and_then(|r| r.ice),
            ),
            Window::Approach { site, initiator } => (Some(site), Some(initiator), false, None),
            Window::Breach { site, successful } => (Some(site), None, successful, None),
        };
        let definition = definition(p.id)?;
        let on_empty = || {
            definition
                .triggers
                .iter()
                .any(|t| t.on == trace7_cards::Event::Emptied)
        };
        if let Method::Restricted(accepts) = source.method {
            let spend = match purpose {
                Purpose::Trash => Spend::Trash {
                    target,
                    reason: if g
                        .accessed_card()
                        .is_some_and(|uid| g.installed().any(|p| p.uid == uid))
                    {
                        TrashReason::Installed
                    } else {
                        TrashReason::Other
                    },
                },
                Purpose::Trace => Spend::Trace,
                Purpose::RemoveTag => Spend::RemoveTag,
                Purpose::PlayEvent => Spend::PlayEvent,
                Purpose::PlayRunEvent => Spend::PlayRunEvent,
                Purpose::Install(id) => Spend::Install(id),
                Purpose::Ability(_) | Purpose::Stealth(_) => Spend::Ability(target?),
                Purpose::Ordinary => Spend::Ordinary,
            };
            let eligible = match (spend, purpose) {
                (Spend::Ability(target), Purpose::Ability(uid) | Purpose::Stealth(uid)) => {
                    CreditSource::permits_ability(
                        accepts,
                        target,
                        g.piece(uid).is_some_and(|tool| tool.host == Some(p.uid)),
                        p.host.is_some() && encounter == p.host,
                    )
                }
                _ => accepts(spend),
            };
            if eligible
                || access_price.is_some_and(|id| {
                    accepts(Spend::Trash {
                        target: Some(id),
                        reason: TrashReason::PriceOnly,
                    })
                })
                || (purpose == Purpose::PlayRunEvent && accepts(Spend::PlayEvent))
                || (initiator == Some(p.uid) && accepts(Spend::OwnRun))
                || server.is_some_and(|site| {
                    accepts(Spend::Run {
                        central: crate::run::central(site),
                        hq: site == "hq",
                    })
                })
            {
                a.empty = !a.recurring && on_empty();
                return Some(a);
            }
            return None;
        }
        let kind = target.map(|id| id.card().kind);
        match source.method {
            Method::Companion(spend) => {
                use trace7_cards::CompanionSpend;
                if !match spend {
                    CompanionSpend::AfterSuccess => successful,
                    CompanionSpend::Event => {
                        matches!(purpose, Purpose::PlayEvent | Purpose::PlayRunEvent)
                    }
                    CompanionSpend::NonConnectionInstall => {
                        matches!(purpose, Purpose::Install(id) if CreditSource::companion_install(Spend::Install(id)))
                    }
                    CompanionSpend::ProgramAbilityDuringRun => {
                        server.is_some()
                            && kind == Some(Kind::Program)
                            && matches!(purpose, Purpose::Ability(_) | Purpose::Stealth(_))
                    }
                } {
                    return None;
                }
                a.upkeep = true;
            }
            Method::DuringRun if server.is_some() => a.empty = on_empty(),
            _ => return None,
        }
        Some(a)
    }

    // Pending splits already store a boolean. Derive the current threshold
    // from the card, including when a saved payment is reopened.
    fn excess(self, g: &Game) -> i16 {
        let Source::Card(uid) = self.source else {
            return 0;
        };
        if !self.upkeep {
            return 0;
        }
        g.piece(uid)
            .and_then(|p| definition(p.id))
            .and_then(|d| {
                d.modifiers.iter().find_map(|m| match *m {
                    CompanionCredits { upkeep, .. } if upkeep > 0 => Some(upkeep),
                    _ => None,
                })
            })
            .map_or(0, |threshold| (self.total - (threshold - 1)).max(0))
    }
}

/// Whether this physical run initiator's optional redirect can be paid
/// from public accounts, before and after the Runner's next refresh.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct RedirectFunding {
    pub now: bool,
    pub after_refresh: bool,
}

fn runner_banks(g: &Game) -> impl Iterator<Item = &Piece> {
    std::iter::once(&g.runner.identity)
        .chain(&g.rig)
        .chain(g.current(Runner))
}

/// Credits with the same legal uses can share a balance in a forecast.
/// A refresh restores the recurring allowance only.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, Serialize)]
struct Balance {
    recurring: i16,
    refreshed: i16,
    stored: i16,
}

impl Balance {
    fn add(&mut self, g: &Game, p: &Piece, a: Account) {
        if a.recurring {
            self.recurring = self.recurring.saturating_add(a.total);
            self.refreshed = self
                .refreshed
                .saturating_add(g.refresh_balance(p).unwrap_or(a.total));
        } else {
            self.stored = self.stored.saturating_add(a.total);
        }
    }

    fn spend(&mut self, mut due: i64) -> i64 {
        for source in [&mut self.recurring, &mut self.stored] {
            let paid = due.min(i64::from(*source));
            *source -= paid as i16;
            due -= paid;
        }
        due
    }
}

/// Every eligible physical account enters exactly one class. A credit
/// usable before and during a run must leave both budgets when spent.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, Serialize)]
pub struct EventFunds {
    run_only: Balance,
    any_event: Balance,
    shared: Balance,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventDebit {
    pub pool: i64,
    /// Already included in ordinary run funding.
    pub shared: i64,
}

impl EventFunds {
    pub(crate) fn observe(g: &Game) -> Self {
        let mut funds = Self::default();
        for p in runner_banks(g) {
            let eligible =
                |purpose| Account::eligible(g, p, purpose, None, None, Window::BeforeRun);
            // A run event can use every regular event account as well.
            let Some(a) = eligible(Purpose::PlayRunEvent) else {
                continue;
            };
            let balance = if eligible(Purpose::Ordinary).is_some() {
                &mut funds.shared
            } else if eligible(Purpose::PlayEvent).is_some() {
                &mut funds.any_event
            } else {
                &mut funds.run_only
            };
            balance.add(g, p, a);
        }
        funds
    }

    pub fn refreshed(mut self) -> Self {
        for b in [&mut self.run_only, &mut self.any_event, &mut self.shared] {
            b.recurring = b.refreshed;
        }
        self
    }

    pub fn recurring(self, run: bool) -> i64 {
        i64::from(self.any_event.recurring)
            + i64::from(self.shared.recurring)
            + if run {
                i64::from(self.run_only.recurring)
            } else {
                0
            }
    }

    /// Shared balances spent by an earlier purchase cannot fund the event.
    pub fn reserve_shared(&mut self, used: i64) {
        self.shared.spend(used.max(0));
    }

    /// Reserve the narrowest accounts first. The caller still has to
    /// cover the pool portion before receiving any proceeds of the play.
    pub fn pay(&mut self, id: PrintId, price: i64) -> EventDebit {
        let mut due = price.max(0);
        if id.card().kind != Kind::Event {
            return EventDebit {
                pool: due,
                shared: 0,
            };
        }
        if id.card().has_subtype("run") {
            due = self.run_only.spend(due);
        }
        due = self.any_event.spend(due);
        let pool = self.shared.spend(due);
        EventDebit {
            pool,
            shared: due - pool,
        }
    }
}

/// Installed accounts only. The route must separately price passage
/// and supply any pool or temporary credits still available on arrival.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct AccessFunding {
    pub site: trace7_cards::Central,
    pub stealth: bool,
    pub cost: i16,
    pub count: u8,
    pub available: i16,
    pub ordinary_left: i16,
}

impl AccessFunding {
    pub(crate) fn quotes(g: &Game, source: &Piece, d: &trace7_cards::Definition) -> Box<[Self]> {
        use trace7_cards::{Central, Event};
        let host = if d.storage.is_some() && g.hosted.iter().any(|p| p.host == Some(source.uid)) {
            trace7_cards::effects(source.id, Event::HqBreach).find_map(|step| {
                if let Effect::ExtraAccessForHost { cost, count } = step {
                    Some((cost, count))
                } else {
                    None
                }
            })
        } else {
            None
        };
        if host.is_none()
            && !d
                .modifiers
                .iter()
                .any(|m| matches!(m, PayForCentralAccess { .. }))
        {
            return Box::default();
        }
        [Central::Hq, Central::Rd]
            .into_iter()
            .filter_map(|site| {
                let (cost, count, stealth) =
                    if let Some(n) = d.modifiers.iter().find_map(|m| m.stealth_access(site.id())) {
                        (n, 1, true)
                    } else {
                        let (fee, n) = host.filter(|_| site == Central::Hq)?;
                        (fee, n, false)
                    };
                // A hosted-card purchase is legal even in a neutral breach.
                // Conservatively exclude success-only accounts for that bill.
                let window = Window::Breach {
                    site: site.id(),
                    successful: stealth,
                };
                let eligible = |purpose, target| {
                    runner_banks(g)
                        .filter(|p| p.credits > 0)
                        .filter_map(move |p| Account::eligible(g, p, purpose, target, None, window))
                };
                let purpose = ability_funds(source.uid, stealth);
                let sources = eligible(purpose, Some(source.id)).collect::<Vec<_>>();
                let available = sources.iter().fold(0i16, |n, a| n.saturating_add(a.total));
                let ordinary_left = after_suggested_payment(
                    g,
                    purpose,
                    &sources,
                    cost.min(available),
                    eligible(Purpose::Ordinary, None),
                );
                Some(Self {
                    site,
                    stealth,
                    cost,
                    count,
                    available,
                    ordinary_left,
                })
            })
            .collect()
    }
}

impl RedirectFunding {
    pub(crate) fn quote(g: &Game, source: &Piece, route: trace7_cards::Redirect) -> Self {
        let mut now = route.stealth();
        let mut next = now;
        let window = Window::Approach {
            site: route.origin().id(),
            initiator: source.uid,
        };
        for p in runner_banks(g) {
            let Some(account) = Account::eligible(
                g,
                p,
                Purpose::Stealth(source.uid),
                Some(source.id),
                None,
                window,
            ) else {
                continue;
            };
            now = now.saturating_sub(account.total);
            next = next.saturating_sub(g.refresh_balance(p).unwrap_or(account.total));
        }
        Self {
            now: now <= 0,
            after_refresh: next <= 0,
        }
    }
}

pub(super) fn blocked(g: &Game) -> bool {
    // Each firing keeps its scope through nested instructions and prevention.
    // The parent encounter can belong to a completely different piece of ice.
    g.active_run().is_some_and(|r| r.run_effects().no_spend)
        || g.queue.iter().rev().any(|task| {
            matches!(
                task,
                crate::effects::Task::SubroutineResolved {
                    blocks_spending: true,
                    ..
                }
            )
        })
}

pub(super) fn accounts(g: &Game, purpose: Purpose) -> impl Iterator<Item = Account> + '_ {
    let blocked = blocked(g);
    let stealth = matches!(purpose, Purpose::Stealth(_));
    let target = match purpose {
        Purpose::Ability(uid) | Purpose::Stealth(uid) => g.piece(uid).map(|p| p.id),
        Purpose::Trash => g.accessed_card().and_then(|uid| g.piece(uid)).map(|p| p.id),
        _ => None,
    };
    // An access ability may pay a card's trash price without trashing it.
    // Keep the ability and the accessed card distinct so both restrictions
    // are checked against the right print and the reservation replays once.
    let access_price = if matches!(purpose, Purpose::Ability(_))
        && target
            .and_then(definition)
            .is_some_and(|d| d.modifiers.contains(&RemoveForTrashPrice))
    {
        g.accessed_card().and_then(|uid| g.piece(uid)).map(|p| p.id)
    } else {
        None
    };
    let run = g.active_run().map_or(0, |r| r.credits);
    let lock = g.locked_pool_event();
    let own = if lock.is_some() { 0 } else { g.runner.credits };
    let event = g
        .active_run()
        .and_then(|r| {
            r.funded_event(g).or_else(|| {
                if purpose != Purpose::Trash && access_price.is_none() {
                    return None;
                }
                let uid = r.source?;
                g.runner.resolving.iter().find(|p| {
                    p.uid == uid
                        && p.credits > 0
                        && definition(p.id).is_some_and(|d| d.modifiers.contains(&TrashBudget))
                })
            })
        })
        .or(lock)
        .filter(|p| p.credits > 0)
        .and_then(|p| CreditSource::declared(g, p)?.runner(p, purpose));
    (!stealth && run > 0)
        .then(|| Account::new(Source::Run, run))
        .into_iter()
        .chain(event)
        .chain(
            runner_banks(g).filter_map(move |p| Account::card(g, p, purpose, target, access_price)),
        )
        .chain((!stealth && own > 0).then(|| Account::new(Source::Pool, own)))
        .take(if blocked { 0 } else { usize::MAX })
}

fn needs_stealth(g: &Game, purpose: Purpose) -> bool {
    // A searched program is set aside during replacement review. It is
    // already known to the buyer but has left the stack and is not in play.
    let installing = match purpose {
        Purpose::Install(id) => Some(id),
        _ => None,
    };
    g.rig
        .iter()
        .chain(&g.runner.hand)
        .chain(&g.runner.deck)
        .chain(&g.runner.discard)
        .map(|p| p.id)
        .chain(installing)
        .any(|id| {
            definition(id).is_some_and(|d| {
                d.triggers
                    .iter()
                    .any(|t| t.on == trace7_cards::Event::FirstStealthSpend)
                    || d.run_notes.redirect.is_some_and(|r| r.stealth() > 0)
                    || d.abilities
                        .iter()
                        .any(|a| matches!(a.cost, trace7_cards::Cost::Stealth(_)))
                    || d.bypass.is_some_and(|b| {
                        matches!(b.cost, trace7_cards::ice::BypassCost::Stealth(_))
                    })
                    || d.modifiers.iter().any(|m| match m {
                        ManualPump(terms) | ManualBreak(terms) => terms.with_stealth.is_some(),
                        _ => matches!(
                            m,
                            StealthPump(_)
                                | MixedStealthPump { .. }
                                | StealthTrashForPower
                                | PayForCentralAccess { .. }
                        ),
                    })
            })
        })
}

/// Paying to install a card happens before the card itself is active.
/// Spending the first qualifying credit now can forfeit a later reward.
/// This is advice for the paying seat, never a change to eligible sources.
fn install_tradeoff(
    g: &Game,
    purpose: Purpose,
    sources: &[Account],
    assigned: &[i16],
    owed: i16,
) -> bool {
    let Purpose::Install(id) = purpose else {
        return false;
    };
    let Some(def) = definition(id) else {
        return false;
    };
    let modifiers = def.modifiers;
    let companion = modifiers.contains(&CompanionReward)
        && g.runner_state.this_turn.companion != Some(g.serial);
    let installed =
        modifiers.contains(&InstalledSpendReward) && !g.runner_state.this_turn.installed_spend;
    let hardware = modifiers.contains(&RunHardwareSpendReward);
    let forfeits = move |a: Account| {
        ((installed || companion && a.companion) && a.installed(g))
            || (hardware && matches!(a.source, Source::Card(uid) if g.first_run_hardware_use(uid)))
    };
    if !companion && !installed && !hardware
        || sources
            .iter()
            .zip(assigned)
            .any(|(&a, &n)| n > 0 && forfeits(a))
    {
        return false;
    }
    let remaining = &sources[assigned.len()..];
    let safe: i32 = remaining
        .iter()
        .filter(|&&a| !forfeits(a))
        .map(|a| i32::from(a.total))
        .sum();
    safe >= i32::from(owed) && remaining.iter().copied().any(forfeits)
}

// Each group has two consecutive ranks, recurring then stored.
const ORDINARY: u8 = 3;
const RESERVED_STEALTH: u8 = 7;

/// Apply the partial order only within the ordinary and reserved Stealth
/// card groups. Each time, take the first source with no narrower option.
/// Recurrence and quote order break ties in the recommendation. Return
/// true when the choice of which remaining uses to give up needs consent.
/// Sorting by pairwise comparisons would not give a transitive ordering.
fn prioritize(g: &Game, accounts: &[Account], parts: &mut [(u8, usize, i16)], owed: i16) -> bool {
    parts.sort_unstable();
    for first in [ORDINARY, RESERVED_STEALTH] {
        let start = parts.partition_point(|p| p.0 < first);
        let end = parts.partition_point(|p| p.0 <= first + 1);
        let mut due = i32::from(owed) - parts[..start].iter().map(|p| i32::from(p.2)).sum::<i32>();
        let group = &mut parts[start..end];
        if group.len() < 2 || due <= 0 || due >= group.iter().map(|p| i32::from(p.2)).sum::<i32>() {
            continue;
        }
        let mut scopes: Vec<_> = group.iter().map(|p| accounts[p.1].scope(g)).collect();
        for i in 0..group.len() {
            let rest = &scopes[i..];
            if let Some(j) = CreditScope::first_narrowest(rest) {
                scopes[i..=i + j].rotate_right(1);
                group[i..=i + j].rotate_right(1);
            }
            due -= i32::from(group[i].2);
            if due <= 0 {
                // Only compare credits we would spend with credits we could
                // spare instead. Two incomparable banks may both be required
                // before a more flexible third one. A partial bank is in both.
                let spare = i + usize::from(due == 0);
                return scopes[..=i].iter().any(|&paid| {
                    scopes[spare..]
                        .iter()
                        .any(|&kept| paid != kept && !paid.narrower_than(kept))
                });
            }
        }
    }
    false
}

/// Expiring credits are first. Avoid emptying a self-trashing source and
/// reserve stealth if it may be needed later. Suggestions never authorize a
/// debit and depend only on the owner's deck and visible balances.
pub(super) fn suggest(
    g: &Game,
    purpose: Purpose,
    sources: &[Account],
    assigned: &[i16],
    owed: i16,
) -> (Vec<i16>, bool) {
    const UPKEEP: u8 = 2;
    let accounts = &sources[assigned.len()..];
    let running = g.active_run().is_some();
    let stealth = accounts.iter().any(|a| a.stealth) && needs_stealth(g, purpose);
    let pool = accounts.last().is_some_and(|p| p.source == Source::Pool);
    let tradeoff = install_tradeoff(g, purpose, sources, assigned, owed);
    let mut ask = tradeoff || stealth && accounts.iter().any(|a| !a.stealth);
    let mut parts = Vec::new();
    for (i, a) in accounts.iter().enumerate() {
        // A Current stays in the resolving zone, but its recurring credits
        // survive the run and compete with other restricted sources.
        let expiring_event = |uid| {
            !a.recurring
                && g.piece(uid)
                    .is_some_and(|p| p.id.card().kind == Kind::Event)
        };
        let rank = match a.source {
            Source::Run => 0,
            Source::Pool => 5,
            // Preserve the choice of when to earn a first-use reward, even
            // without a separate ability that requires Stealth.
            Source::Card(uid)
                if a.stealth
                    && (running || !a.recurring)
                    && (stealth
                        || (a.installed(g)
                            && missed_rewards(g, *a, accounts, std::iter::empty())
                                .next()
                                .is_some())) =>
            {
                if expiring_event(uid) {
                    6
                } else {
                    RESERVED_STEALTH + u8::from(!a.recurring)
                }
            }
            Source::Card(uid) if expiring_event(uid) => 1,
            Source::Card(_) => ORDINARY + u8::from(!a.recurring),
        };
        let excess = a.excess(g);
        if excess > 0 {
            parts.push((UPKEEP, i, excess));
        }
        let ordinary = a.total - excess - i16::from(a.empty);
        if ordinary > 0 {
            parts.push((rank, i, ordinary));
        }
        if a.empty {
            parts.push((9, i, 1));
        }
    }
    ask |= prioritize(g, accounts, &mut parts, owed);
    let mut split = vec![0; accounts.len()];
    let mut remaining = owed;
    for (rank, i, available) in parts {
        let paid = remaining.min(available);
        ask |= rank == UPKEEP && paid > 0 && accounts[i].stealth && pool;
        split[i] += paid;
        remaining -= paid;
        if remaining == 0 {
            break;
        }
    }
    for (i, a) in accounts.iter().enumerate() {
        ask |= a.empty && owed >= a.total && split[i] >= a.total - 1;
    }
    ask |= accounts.iter().any(|a| {
        missed_rewards(g, *a, sources, assigned.iter().chain(&split).copied())
            .next()
            .is_some()
    });
    (split, ask)
}

impl super::Pending {
    /// One hosted credit can earn a first-use reward the suggested payment
    /// misses. Exchange only pool money, preserving Stealth, expiring funds
    /// and any last credit whose use would empty an account and trash it.
    pub(crate) fn bonus_credit(&self, g: &Game, advice: &super::Advice) -> bool {
        let Some(&account) = self.sources.get(self.assigned.len()) else {
            return false;
        };
        advice.warning.is_none()
            && advice.split.first() == Some(&0)
            && self
                .sources
                .last()
                .is_some_and(|a| a.source == Source::Pool)
            && advice.split.last().is_some_and(|&n| n > 0)
            && account.total > i16::from(account.empty)
            && !self.rewards(g, account, &advice.split).is_empty()
            && !(account.stealth && needs_stealth(g, self.purpose))
    }
}

/// Offer the bonus only when no proposed or committed credit would earn it.
/// An assigned source is never reconsidered on a later payment screen.
pub(super) fn missed_rewards<'a>(
    g: &'a Game,
    source: Account,
    sources: &[Account],
    payment: impl Iterator<Item = i16>,
) -> impl Iterator<Item = PrintId> + 'a {
    let mut companion = source.companion && g.runner_state.this_turn.companion != Some(g.serial);
    let mut installed = !g.runner_state.this_turn.installed_spend && source.installed(g);
    let rewards_hardware =
        |a: Account| matches!(a.source, Source::Card(uid) if g.first_run_hardware_use(uid));
    let mut hardware = rewards_hardware(source);
    if companion || installed || hardware {
        for (a, _) in sources.iter().zip(payment).filter(|(_, n)| *n > 0) {
            companion &= !a.companion;
            installed &= !a.installed(g);
            hardware &= !rewards_hardware(*a);
        }
    }
    let candidates: &[Piece] = if companion || installed || hardware {
        &g.rig
    } else {
        &[]
    };
    candidates
        .iter()
        .filter(move |p| {
            p.faceup
                && !g.suppressed(p.uid)
                && definition(p.id).is_some_and(|d| {
                    (companion
                        && p.used != Some(g.serial)
                        && d.modifiers.contains(&CompanionReward))
                        || (installed && d.modifiers.contains(&InstalledSpendReward))
                        || (hardware
                            && p.used != Some(g.serial)
                            && d.modifiers.contains(&RunHardwareSpendReward))
                })
        })
        .map(|p| p.id)
}
