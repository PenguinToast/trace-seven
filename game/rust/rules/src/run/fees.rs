//! Initiation costs are paid before a run starts, so neither bad publicity
//! nor credits supplied by the run itself can fund them. Never store menu
//! prices in a pending instruction. Requote after the source is paid.
use super::*;
use crate::{pay, runner};
use trace7_cards::Modifier;

#[derive(Clone, Copy, Default)]
pub(crate) struct Price {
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
    pub fn pay(self, g: &mut Game) -> Result<()> {
        if !self.can_pay(g, false) {
            return Err("Unpaid run cost");
        }
        if self.credits > 0 {
            pay::debit(g, self.credits)?;
        }
        if self.clicks > 0 {
            g.spend(Side::Runner, self.clicks)?;
        }
        Ok(())
    }
    pub fn add(&mut self, other: Self) {
        self.credits = self.credits.saturating_add(other.credits);
        self.clicks = self.clicks.saturating_add(other.clicks);
    }
}

pub(crate) fn sources<'a>(
    g: &'a Game,
    site: &'a crate::Server,
) -> impl Iterator<Item = (crate::PrintId, Price)> + 'a {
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
                .then_some((identity.id, Price { credits, clicks: 0 }))
        });
    identity_fees.chain(
        site.root
            .iter()
            .filter(|p| p.rezzed && !g.suppressed(p.uid))
            .filter_map(|p| {
                let mut price = Price::default();
                for modifier in definition(p.id)?.modifiers {
                    if let Modifier::RunTollPerPower { credits, clicks } = modifier {
                        price.add(Price {
                            credits: p.power.saturating_mul(*credits),
                            clicks: u8::try_from(p.power)
                                .unwrap_or(u8::MAX)
                                .saturating_mul(*clicks),
                        });
                    }
                }
                (!price.free()).then_some((p.id, price))
            }),
    )
}

pub(crate) fn quote(g: &Game, site: &crate::Server) -> Price {
    sources(g, site).fold(Price::default(), |mut total, (_, price)| {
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
