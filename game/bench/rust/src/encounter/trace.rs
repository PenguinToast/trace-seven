//! A trace is sequential. A Runner bid commits the amount, then the usual
//! manual funding rules determine which sources pay it.
use super::*;
use crate::rig::credits::{self, Purpose};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Bid {
    Switch(u8),
    Corp(u8, bool),
    Runner(u8, bool, i16),
    Funding(u8, bool, i16, i16),
}

pub(crate) enum Outcome {
    More(Bid),
    Won(u8),
    Lost,
}

fn switches(g: &Game) -> impl Iterator<Item = usize> + '_ {
    g.rig
        .active(g.serial)
        .filter_map(|(i, p)| (card(p.id).id == "flip_switch").then_some(i))
}

pub(super) fn start(g: &mut Game, site: Site, row: u8) -> Result<(), &'static str> {
    let prompt = Bid::new(g, row);
    ask(g, Pending::Trace(site, prompt))?;
    g.side = prompt.side();
    Ok(())
}

impl Bid {
    pub(crate) fn new(g: &mut Game, row: u8) -> Self {
        // Only the first active copy matches. Its single prompt can still
        // select another copy to trash.
        let first = switches(g).next();
        if g.active == Side::Runner
            && let Some(slot) = first
        {
            crate::reactions::immediate(g, "beforeTrace", g.rig.pieces[slot].id);
            Self::Switch(row)
        } else {
            Self::Corp(row, false)
        }
    }

    pub(crate) fn side(self) -> Side {
        if matches!(self, Self::Corp(..)) {
            Side::Corp
        } else {
            Side::Runner
        }
    }

    pub(crate) fn focus_source(self, g: &Game) -> Option<crate::tensor::focus::Source> {
        use crate::tensor::focus::Source;
        match self {
            Self::Switch(_) => switches(g).next().map(Source::Rig),
            Self::Funding(..) => credits::focus_source(g, None),
            _ => None,
        }
    }

    pub(crate) fn focus(self, g: &Game) -> Option<Value> {
        match self {
            Self::Switch(_) => Some(credits::installed_focus(g, switches(g).next().unwrap())),
            Self::Funding(..) => Some(credits::focus(g, || Value::Null)),
            _ => None,
        }
    }

    pub(crate) fn options(self, g: &Game, out: &mut Vec<Action>) {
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
        let trebuchet =
            card(g.servers.get(site).ok_or("Missing trace source")?.id).id == "trebuchet";
        let outcome = self.advance(g, a, trebuchet)?;
        current_mut(g).pending = Pending::None;
        match outcome {
            Outcome::More(next) => {
                current_mut(g).pending = Pending::Trace(site, next);
                g.side = next.side();
                return Ok(());
            }
            Outcome::Won(_) if trebuchet => g.run.as_mut().unwrap().access_lock = true,
            Outcome::Won(0) if g.rig.has_kind(Kind::Program) => {
                return ask(g, Pending::Trash(site, row::Trash::Program));
            }
            Outcome::Won(1) if g.rig.has_kind(Kind::Hardware) => {
                return ask(g, Pending::Trash(site, row::Trash::Hardware));
            }
            Outcome::Won(2) => return super::row::stop(g, site).attempt(g),
            _ => {}
        }
        resolve(g)
    }

    // A copied trace from Archives uses the identical bids and funding,
    // without inventing an installed ice slot or a live encounter.
    pub(crate) fn advance(
        self,
        g: &mut Game,
        a: Action,
        trebuchet: bool,
    ) -> Result<Outcome, &'static str> {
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
                return Ok(Outcome::More(Self::Corp(i, slot.is_some())));
            }
            Self::Corp(i, flip) => {
                let amount = a.contribution.unwrap();
                g.credits[0] -= amount;
                return Ok(Outcome::More(Self::Runner(i, flip, amount)));
            }
            Self::Runner(i, flip, amount) => (i, flip, amount, a.contribution.unwrap(), None),
            Self::Funding(i, flip, amount, n) => (i, flip, amount, n, a.contribution),
        };
        if !credits::pay_toll(g, spend, funding)? {
            return Ok(Outcome::More(Self::Funding(row, flipped, boost, spend)));
        }
        let link = if g.identity.digital {
            1
        } else {
            card(g.identities[1]).link.unwrap_or(0)
        } + g.rig.active_count(g.serial, "cybertrooper_talut") as i16;
        let base = if flipped {
            0
        } else if trebuchet {
            6
        } else if row == 0 {
            4
        } else {
            3
        };
        Ok(
            if base + i32::from(boost) > i32::from(spend) + i32::from(link) {
                Outcome::Won(row)
            } else {
                Outcome::Lost
            },
        )
    }
}
