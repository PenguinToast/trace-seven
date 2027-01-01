//! Initiation costs are paid before a run starts, so neither bad publicity
//! nor credits supplied by the run itself can fund them. Never store menu
//! prices in a pending instruction. Requote after the source is paid.
use super::*;
use crate::{PrintId, pay, runner};
use trace7_cards::Modifier;

#[derive(Clone, Copy, Default)]
pub struct Price {
    pub credits: i16,
    pub clicks: u8,
}

impl Price {
    pub fn free(self) -> bool {
        self.credits == 0 && self.clicks == 0
    }
    pub fn can_pay(self, g: &Game, basic: bool) -> bool {
        u16::from(g.runner.clicks) >= u16::from(self.clicks) + u16::from(basic)
            && (self.credits == 0 || self.credits <= pay::ordinary(g))
    }
    pub(crate) fn pay(self, g: &mut Game, server: &str, basic: bool) -> Result<Boundary> {
        if !self.can_pay(g, false) {
            return Err("Unpaid run cost");
        }
        // Record each physical toll independently of the event or ability
        // that started the run. A credit debit can itself fire a reaction.
        let mut clicks = Vec::new();
        let mut credits = Vec::new();
        if !self.free() {
            let site = g.server(server).ok_or("Missing server")?;
            for (card, price) in charges(g, site, basic) {
                if price.clicks > 0 {
                    clicks.push((crate::Source::from(card), card.face));
                }
                if price.credits > 0 {
                    credits.push((crate::Source::from(card), card.face));
                }
            }
        }
        // One payment, including when multiple copies charge it.
        use crate::resolution::cost;
        cost::credits(self.credits, |g, n| pay::run_toll(g, n, credits))
            .and(cost::optional(
                (self.clicks > 0).then_some(self.clicks),
                |g, n| g.spend_run_clicks(n, clicks),
            ))
            .pay(g)
    }
    pub fn add(&mut self, other: Self) {
        self.credits = self.credits.saturating_add(other.credits);
        self.clicks = self.clicks.saturating_add(other.clicks);
    }
}

pub(crate) fn refused(g: &mut Game, server: &str) {
    let Some(site) = g.server(server) else { return };
    let cost = quote(g, site);
    let sources = charges(g, site, false)
        .map(|(p, _)| (crate::Source::from(p), p.face))
        .collect();
    g.record_occurrence(crate::Occurrence::RunRefused {
        server: server.into(),
        credits: cost.credits,
        clicks: cost.clicks,
        unaffordable: !cost.can_pay(g, false),
        sources,
    });
}

pub fn sources<'a>(
    g: &'a Game,
    site: &'a crate::Server,
    basic: bool,
) -> impl Iterator<Item = (crate::PrintId, Price)> + 'a {
    charges(g, site, basic).map(|(p, cost)| (p.id, cost))
}

/// The part of a destination fee that vanishes when the identity is blanked.
/// A successful HQ reset and a blanking run event affect only this component.
pub fn identity_toll(id: PrintId, face: u8, server: &str) -> i16 {
    definition(id)
        .into_iter()
        .flat_map(|d| d.modifiers)
        .map(|m| match m {
            Modifier::RunTax { hq, .. } if face == 0 && server == "hq" => *hq,
            Modifier::RunTax { remote, .. } if face != 0 && !central(server) => *remote,
            _ => 0,
        })
        .fold(0, i16::saturating_add)
}

/// A current can charge the first run and first basic action independently.
/// Future turn projections use both components again after turn rollover.
pub fn current_toll(id: PrintId) -> Price {
    let mut price = Price::default();
    for m in definition(id).into_iter().flat_map(|d| d.modifiers) {
        match *m {
            Modifier::FirstBasicRunClicks(n) => price.clicks = n,
            Modifier::FirstRunnerTurnRunTax(n) => price.credits = n,
            _ => {}
        }
    }
    price
}

fn charges<'a>(
    g: &'a Game,
    site: &'a crate::Server,
    basic: bool,
) -> impl Iterator<Item = (&'a crate::Piece, Price)> + 'a {
    let identity = &g.corp.identity;
    let credits = identity_toll(identity.id, identity.face, &site.id);
    let identity_fees = (credits > 0 && !g.suppressed(identity.uid))
        .then_some((identity, Price { credits, clicks: 0 }))
        .into_iter();
    let current = g.current(Side::Corp).and_then(|p| {
        let mut price = current_toll(p.id);
        if !basic || g.runner_state.this_turn.basic_run {
            price.clicks = 0;
        }
        if g.active != Side::Runner || !g.this_turn.ran.is_empty() {
            price.credits = 0;
        }
        (!price.free()).then_some((p, price))
    });
    identity_fees
        .chain(
            site.root
                .iter()
                .filter(|p| p.rezzed && !g.suppressed(p.uid))
                .filter_map(|p| {
                    let mut price = Price::default();
                    for modifier in definition(p.id)?.modifiers {
                        if let Modifier::CreditRunToll(credits) = modifier {
                            price.credits = price.credits.saturating_add(*credits);
                        }
                        if let Modifier::ClickRunToll(clicks) = modifier {
                            price.clicks = price.clicks.saturating_add(*clicks);
                        }
                        if let Modifier::RunTollPerPower { credits, clicks } = modifier {
                            price.add(Price {
                                credits: p.power.saturating_mul(*credits),
                                clicks: u8::try_from(p.power)
                                    .unwrap_or(u8::MAX)
                                    .saturating_mul(*clicks),
                            });
                        }
                    }
                    (!price.free()).then_some((p, price))
                }),
        )
        .chain(current)
}

pub(crate) fn score_toll(g: &Game, site: &crate::Server) -> Option<Uid> {
    if g.this_turn.successful.servers().iter().any(|s| s == "hq") {
        return None;
    }
    site.root
        .iter()
        .rfind(|p| {
            p.rezzed
                && !g.suppressed(p.uid)
                && definition(p.id).is_some_and(|d| {
                    d.modifiers
                        .contains(&Modifier::TrashScoreUnlessSuccessfulHq)
                })
        })
        .map(|p| p.uid)
}

/// A prohibition is independent of a payable toll. Source prints come
/// exclusively from public, active cards, never unrezzed root slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunWarning {
    AlreadyRan,
    NoMoreRuns,
    NeedAgenda(PrintId),
    FirstCentral(PrintId),
    NeedHq(PrintId),
    NoProtectedServer,
    NoAffordableServer,
}

pub fn prohibition(g: &Game, site: &crate::Server) -> Option<RunWarning> {
    prohibition_for(g, site, trace7_cards::Initiation::Normal)
}

pub(crate) fn prohibition_for(
    g: &Game,
    site: &crate::Server,
    payment: trace7_cards::Initiation,
) -> Option<RunWarning> {
    if g.runner_state
        .turn_effects
        .blocked_servers
        .contains(&site.id)
    {
        return Some(RunWarning::AlreadyRan);
    }
    if g.runner_state.turn_effects.runs_blocked {
        return Some(RunWarning::NoMoreRuns);
    }
    if !central(&site.id) && !g.this_turn.ran.servers().iter().any(|s| central(s)) {
        let first = g.this_turn.ran.is_empty();
        if let Some(p) = g.corp_sources().find(|p| {
            definition(p.id).is_some_and(|d| {
                d.modifiers.contains(&Modifier::CentralRunBeforeRemote)
                    || first && d.modifiers.contains(&Modifier::FirstRunCentralOnly)
            })
        }) {
            return Some(RunWarning::FirstCentral(p.id));
        }
    }
    if payment != trace7_cards::Initiation::Free
        && g.runner.scored.is_empty()
        && let Some(owner) = score_toll(g, site)
    {
        return g.piece(owner).map(|p| RunWarning::NeedAgenda(p.id));
    }
    site.root
        .iter()
        .find(|p| {
            p.rezzed
                && !g.suppressed(p.uid)
                && definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::NoRunHere))
        })
        .map(|p| RunWarning::NeedHq(p.id))
}

pub fn quote(g: &Game, site: &crate::Server) -> Price {
    total(g, site, false)
}

pub fn basic(g: &Game, site: &crate::Server) -> Price {
    total(g, site, true)
}

/// Public facts for the action quote. Ineligible sites never become
/// drag targets but the activation remains legal.
pub struct Offer<'a> {
    pub servers: Vec<&'a str>,
    pub short: Vec<Shortfall<'a>>,
    pub blocked: Option<RunWarning>,
    pub spent: Price,
    pub refund: u8,
    pub once: bool,
    pub commitment: Option<trace7_cards::ability::Text>,
}

pub struct Shortfall<'a> {
    pub server: &'a str,
    pub missing: Price,
    pub sources: Vec<PrintId>,
}

/// A picker remains usable after a different allocation. Its warning
/// reflects the actual credits left, before any run-only money appears.
pub fn shortfall<'a>(g: &'a Game, site: &'a crate::Server) -> Option<Shortfall<'a>> {
    shortfall_after(g, site, false, g.runner.clicks, || pay::ordinary(g))
}

fn shortfall_after<'a>(
    g: &'a Game,
    site: &'a crate::Server,
    blank: bool,
    clicks: u8,
    funds: impl FnOnce() -> i16,
) -> Option<Shortfall<'a>> {
    let tolls = || charges(g, site, false).filter(|(p, _)| !blank || p.uid != g.corp.identity.uid);
    let mut missing = Price::default();
    for (_, price) in tolls() {
        missing.add(price);
    }
    missing.clicks = missing.clicks.saturating_sub(clicks);
    if missing.credits > 0 {
        missing.credits = (missing.credits - funds()).max(0);
    }
    if missing.free() {
        return None;
    }
    let mut sources = Vec::new();
    for (p, price) in tolls() {
        if ((missing.credits > 0 && price.credits > 0) || (missing.clicks > 0 && price.clicks > 0))
            && !sources.contains(&p.id)
        {
            sources.push(p.id);
        }
    }
    Some(Shortfall {
        server: &site.id,
        missing,
        sources,
    })
}

pub(crate) fn offer<'a>(
    g: &'a Game,
    action: &Action,
    target: trace7_cards::Target,
    mut refund: u8,
    once: bool,
    commitment: Option<trace7_cards::ability::Text>,
) -> Offer<'a> {
    let mut blank = false;
    if let Action::Play { uid, .. } = action
        && let Some(p) = g.piece(*uid)
    {
        blank = definition(p.id).is_some_and(|d| {
            d.modifiers
                .contains(&Modifier::BlankIdentitiesWhileResolving)
        });
        if p.id.card().has_subtype("run") && g.runner_state.this_turn.played_run != Some(g.serial) {
            for effect in runner::active(g)
                .flat_map(|p| trace7_cards::effects(p.id, crate::Event::FirstRunEventPlayed))
            {
                if let Effect::GainClicks(n) = effect {
                    refund = refund.saturating_add(n);
                }
            }
        }
    }
    let terms = g.action_terms(action);
    let spent = Price {
        clicks: terms.clicks.unwrap_or_default(),
        credits: terms.credits.unwrap_or_default(),
    };
    let clicks = g
        .runner
        .clicks
        .saturating_sub(spent.clicks)
        .saturating_add(refund);
    let mut funds = None;
    let mut servers = Vec::new();
    let mut short = Vec::new();
    for server in runner::targets(g, target) {
        let Some(site) = g.server(server) else {
            continue;
        };
        if let Some(reason) = shortfall_after(g, site, blank, clicks, || {
            *funds.get_or_insert_with(|| pay::initiation_funds(g, action, spent.credits))
        }) {
            if servers.is_empty() {
                short.push(reason);
            }
        } else {
            servers.push(server);
        }
    }
    let mut blocked = None;
    if servers.is_empty() {
        blocked = g.prohibited_runs(target).next().map(|(_, reason)| reason);
        if blocked.is_none() && short.is_empty() {
            blocked = Some(match target {
                trace7_cards::Target::Protected => RunWarning::NoProtectedServer,
                _ => RunWarning::NoAffordableServer,
            });
        }
    } else {
        short.clear();
    }
    Offer {
        servers,
        short,
        blocked,
        spent,
        refund,
        once,
        commitment,
    }
}

/// Quote from the live charge sources. A current can tax the first
/// run and the first basic run independently, including after an event.
pub(crate) fn forecast(g: &Game, site: &crate::Server) -> Option<crate::observation::RunCharge> {
    let current = g.current(Side::Corp).map(|p| p.uid);
    let mut once = Price::default();
    let mut repeat = Price::default();
    for (p, price) in charges(g, site, true) {
        if Some(p.uid) == current {
            once.add(price);
        } else {
            repeat.add(price);
        }
    }
    (!once.free() || !repeat.free()).then(|| crate::observation::RunCharge {
        server: site.id.clone(),
        clicks: repeat.clicks.into(),
        credits: repeat.credits.into(),
        first_basic: once.clicks.into(),
        first_run: once.credits.into(),
    })
}

fn total(g: &Game, site: &crate::Server, basic: bool) -> Price {
    sources(g, site, basic).fold(Price::default(), |mut total, (_, price)| {
        total.add(price);
        total
    })
}

fn destination<'a>(g: &'a Game, action: &Action) -> Option<(&'a crate::Server, bool)> {
    let (name, basic) = match action {
        Action::Run(name) => (name, true),
        Action::Runner(runner::Choice::Confirm(true)) => {
            let runner::Pending::RunToll { server, .. } = g.runner_pending.as_ref()? else {
                return None;
            };
            (server, false)
        }
        _ => return None,
    };
    Some((g.server(name)?, basic))
}

pub(crate) fn selected(g: &Game, action: &Action) -> Option<Price> {
    let (site, basic) = destination(g, action)?;
    Some(total(g, site, basic))
}

pub(crate) fn amount(g: &Game, action: &Action) -> Option<i16> {
    Some(selected(g, action)?.credits)
}

pub(crate) fn credit_sources(g: &Game, action: &Action) -> Option<Vec<crate::Source>> {
    let (site, basic) = destination(g, action)?;
    Some(
        charges(g, site, basic)
            .filter(|(_, price)| price.credits > 0)
            .map(|(source, _)| source.into())
            .collect(),
    )
}
