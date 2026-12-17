//! A trace is sequential. A Runner bid commits the amount, then the usual
//! manual funding rules determine which sources pay it.
use super::*;
use crate::rig::credits::{self, Purpose};

#[derive(Clone, Copy, Debug)]
pub(super) enum Bid {
    Switch(u8),
    Corp(u8, bool),
    Runner(u8, bool, i16),
    Funding(u8, bool, i16, i16),
}

fn switches(g: &Game) -> impl Iterator<Item = usize> + '_ {
    g.rig
        .pieces
        .iter()
        .enumerate()
        .filter_map(|(i, p)| (card(p.id).id == "flip_switch").then_some(i))
}

pub(super) fn start(g: &mut Game, site: Site, row: u8) -> Result<(), &'static str> {
    let interrupt = g.active == Side::Runner && switches(g).next().is_some();
    let prompt = if interrupt {
        Bid::Switch(row)
    } else {
        Bid::Corp(row, false)
    };
    ask(g, Pending::Trace(site, prompt))?;
    if interrupt {
        g.side = Side::Runner;
    }
    Ok(())
}

impl Bid {
    pub(super) fn focus(self, g: &Game) -> Option<Value> {
        match self {
            Self::Switch(_) => Some(credits::installed_focus(g, switches(g).next().unwrap())),
            Self::Funding(..) => Some(credits::focus(g, || Value::Null)),
            _ => None,
        }
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            ..Default::default()
        };
        let amounts = match self {
            Self::Switch(_) => {
                if switches(g).nth(1).is_some() {
                    out.extend(switches(g).map(|i| Action {
                        kind: "select",
                        id: Some(g.rig.pieces[i].id),
                        rig: Some(i),
                        purpose: Some("trash"),
                        ..Default::default()
                    }));
                    out.push(Action {
                        mode: Some("decline"),
                        purpose: Some("trash"),
                        ..choice
                    });
                } else {
                    out.extend([true, false].map(|answer| Action {
                        answer: Some(answer),
                        ..choice
                    }));
                }
                return;
            }
            Self::Corp(..) => 0..=g.credits[0],
            Self::Runner(..) => 0..=credits::money(g, Purpose::Other),
            Self::Funding(..) => {
                out.extend(credits::choices(g).map(|n| Action {
                    contribution: Some(n),
                    ..choice
                }));
                return;
            }
        };
        out.extend(amounts.map(|n| Action {
            contribution: Some(n),
            ..choice
        }));
    }

    pub(super) fn choose(self, g: &mut Game, site: Site, a: Action) -> Result<(), &'static str> {
        let mut menu = Vec::new();
        self.options(g, &mut menu);
        if !menu.contains(&a) {
            return Err("Invalid trace decision");
        }
        let (row, flipped, boost, spend, funding) = match self {
            Self::Switch(i) => {
                let slot = a
                    .rig
                    .or_else(|| (a.answer == Some(true)).then(|| switches(g).next().unwrap()));
                if let Some(i) = slot {
                    crate::rig::trash_source(g, i);
                }
                return ask(g, Pending::Trace(site, Self::Corp(i, slot.is_some())));
            }
            Self::Corp(i, flip) => {
                let amount = a.contribution.unwrap();
                g.credits[0] -= amount;
                current_mut(g).pending = Pending::Trace(site, Self::Runner(i, flip, amount));
                g.side = Side::Runner;
                return Ok(());
            }
            Self::Runner(i, flip, amount) => (i, flip, amount, a.contribution.unwrap(), None),
            Self::Funding(i, flip, amount, n) => (i, flip, amount, n, a.contribution),
        };
        if !credits::pay_toll(g, spend, funding)? {
            current_mut(g).pending =
                Pending::Trace(site, Self::Funding(row, flipped, boost, spend));
            return Ok(());
        }
        result(g, site, row, flipped, boost, spend)
    }
}

fn result(
    g: &mut Game,
    site: Site,
    i: u8,
    flipped: bool,
    boost: i16,
    spend: i16,
) -> Result<(), &'static str> {
    current_mut(g).pending = Pending::None;
    let link = if g.identity.digital {
        1
    } else {
        card(g.identities[1]).link.unwrap_or(0)
    } + g
        .rig
        .pieces
        .iter()
        .filter(|p| card(p.id).id == "cybertrooper_talut")
        .count() as i16;
    let trebuchet = card(g.servers.get(site).ok_or("Missing trace source")?.id).id == "trebuchet";
    let base = if flipped {
        0
    } else if trebuchet {
        6
    } else if i == 0 {
        4
    } else {
        3
    };
    if base + i32::from(boost) > i32::from(spend) + i32::from(link) {
        match i {
            _ if trebuchet => g.run.as_mut().unwrap().access_lock = true,
            0 if g.rig.has_kind(Kind::Program) => {
                return ask(g, Pending::Trash(site, Kind::Program));
            }
            1 if g.rig.has_kind(Kind::Hardware) => {
                return ask(g, Pending::Trash(site, Kind::Hardware));
            }
            2 => {
                return crate::rig::Stop::Fire.attempt(g);
            }
            _ => {}
        }
    }
    resolve(g)
}
