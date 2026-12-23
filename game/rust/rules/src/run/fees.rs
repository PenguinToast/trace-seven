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
    pub(crate) fn pay(self, g: &mut Game, server: &str, basic: bool) -> Result<()> {
        if !self.can_pay(g, false) {
            return Err("Unpaid run cost");
        }
        // Record each physical toll independently of the event or ability
        // that started the run. A credit debit can itself fire a reaction.
        let mut clicks = Vec::new();
        if self.clicks > 0 {
            let site = g.server(server).ok_or("Missing server")?;
            clicks.extend(charges(g, site, basic).filter_map(|(card, price)| {
                (price.clicks > 0).then_some((crate::Source::from(card), price.clicks))
            }));
        }
        if self.credits > 0 {
            pay::debit(g, self.credits)?;
        }
        for (source, n) in clicks {
            g.spend_from(Side::Runner, n, Some(source))?;
        }
        Ok(())
    }
    pub fn add(&mut self, other: Self) {
        self.credits = self.credits.saturating_add(other.credits);
        self.clicks = self.clicks.saturating_add(other.clicks);
    }
}

pub fn sources<'a>(
    g: &'a Game,
    site: &'a crate::Server,
    basic: bool,
) -> impl Iterator<Item = (crate::PrintId, Price)> + 'a {
    charges(g, site, basic).map(|(p, cost)| (p.id, cost))
}

fn charges<'a>(
    g: &'a Game,
    site: &'a crate::Server,
    basic: bool,
) -> impl Iterator<Item = (&'a crate::Piece, Price)> + 'a {
    let identity = &g.corp.identity;
    let identity_fees = definition(identity.id)
        .into_iter()
        .flat_map(|d| d.modifiers)
        .filter_map(move |m| {
            let Modifier::RunTax { hq, remote } = m else {
                return None;
            };
            let credits = if identity.face == 0 && site.id == "hq" {
                *hq
            } else if identity.face != 0 && !central(&site.id) {
                *remote
            } else {
                return None;
            };
            (credits > 0 && !g.suppressed(identity.uid))
                .then_some((identity, Price { credits, clicks: 0 }))
        });
    let current = g.current(Side::Corp).and_then(|p| {
        let mut price = Price::default();
        for &m in definition(p.id)?.modifiers {
            match m {
                Modifier::FirstBasicRunClicks(n) if basic && !g.runner_state.basic_run => {
                    price.clicks = n;
                }
                Modifier::FirstRunnerTurnRunTax(n)
                    if g.active == Side::Runner && g.ran.is_empty() =>
                {
                    price.credits = n;
                }
                _ => {}
            }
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
    if g.successful.servers().iter().any(|s| s == "hq") {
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
    if g.runner_state.blocked_servers.contains(&site.id) {
        return Some(RunWarning::AlreadyRan);
    }
    if g.runner_state.runs_blocked {
        return Some(RunWarning::NoMoreRuns);
    }
    if !central(&site.id) && !g.ran.servers().iter().any(|s| central(s)) {
        let first = g.ran.is_empty();
        if let Some(p) = g.corp_sources().find(|p| {
            definition(p.id).is_some_and(|d| {
                d.modifiers.contains(&Modifier::CentralRunBeforeRemote)
                    || first && d.modifiers.contains(&Modifier::FirstRunCentralOnly)
            })
        }) {
            return Some(RunWarning::FirstCentral(p.id));
        }
    }
    if g.runner.scored.is_empty()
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

fn total(g: &Game, site: &crate::Server, basic: bool) -> Price {
    sources(g, site, basic).fold(Price::default(), |mut total, (_, price)| {
        total.add(price);
        total
    })
}

pub(crate) fn amount(g: &Game, action: &Action) -> Option<i16> {
    let name = match action {
        Action::Run(name) => name,
        Action::Runner(runner::Choice::Confirm(true)) => {
            let runner::Pending::RunToll { server, .. } = g.runner_pending.as_ref()? else {
                return None;
            };
            server
        }
        _ => return None,
    };
    Some(quote(g, g.server(name)?).credits)
}
