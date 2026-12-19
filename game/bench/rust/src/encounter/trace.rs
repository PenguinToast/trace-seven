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

pub(crate) enum Advance {
    More(Bid),
    Funded(Committed, credits::Receipts),
}

/// The printed stakes and both bids are fixed at commitment. Link and
/// legal targets are evaluated only after every payment listener resolves.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Committed {
    strength: i32,
    spend: i16,
    stakes: Stakes,
}

#[derive(Clone, Copy, Debug)]
enum Stakes {
    Lock,
    End,
    Trash(row::Trash),
}

pub(crate) enum Outcome {
    Done,
    End,
    Trash(row::Trash),
}

impl Committed {
    pub(crate) fn resolve(self, g: &mut Game) -> Result<Outcome, &'static str> {
        g.side = Side::Runner;
        let link = if g.identity.digital {
            1
        } else {
            card(g.identities[1]).link.unwrap_or(0)
        } + g.rig.active_count(g.serial, "cybertrooper_talut") as i16;
        if self.strength <= i32::from(self.spend) + i32::from(link) {
            return Ok(Outcome::Done);
        }
        match self.stakes {
            Stakes::Lock => g.run.as_mut().ok_or("Missing trace run")?.access_lock = true,
            Stakes::End => return Ok(Outcome::End),
            Stakes::Trash(target) if target.targets(g).next().is_some() => {
                return Ok(Outcome::Trash(target));
            }
            Stakes::Trash(_) => {}
        }
        Ok(Outcome::Done)
    }
}

fn paid(g: &mut Game) -> Result<(), &'static str> {
    let Pending::PaidTrace(site, trace) = current(g).pending else {
        return Err("Missing paid trace");
    };
    current_mut(g).pending = Pending::None;
    match trace.resolve(g)? {
        Outcome::Done => resolve(g),
        Outcome::End => row::stop(g, site).attempt(g),
        Outcome::Trash(target) => ask(g, Pending::Trash(site, target)),
    }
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
        match self.advance(g, a, trebuchet)? {
            Advance::More(next) => {
                current_mut(g).pending = Pending::Trace(site, next);
                g.side = next.side();
                Ok(())
            }
            Advance::Funded(trace, receipts) => {
                current_mut(g).pending = Pending::PaidTrace(site, trace);
                receipts.then(g, Phase::EncounterChoice, paid)
            }
        }
    }

    // A copied trace from Archives uses the identical bids and funding,
    // without inventing an installed ice slot or a live encounter.
    pub(crate) fn advance(
        self,
        g: &mut Game,
        a: Action,
        trebuchet: bool,
    ) -> Result<Advance, &'static str> {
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
                return Ok(Advance::More(Self::Corp(i, slot.is_some())));
            }
            Self::Corp(i, flip) => {
                let amount = a.contribution.unwrap();
                g.credits[0] -= amount;
                return Ok(Advance::More(Self::Runner(i, flip, amount)));
            }
            Self::Runner(i, flip, amount) => (i, flip, amount, a.contribution.unwrap(), None),
            Self::Funding(i, flip, amount, n) => (i, flip, amount, n, a.contribution),
        };
        let (printed, stakes) = match (trebuchet, row) {
            (true, 1) => (6, Stakes::Lock),
            (false, 0) => (4, Stakes::Trash(row::Trash::Program)),
            (false, 1) => (3, Stakes::Trash(row::Trash::Hardware)),
            (false, 2) => (3, Stakes::End),
            _ => return Err("Unknown trace stakes"),
        };
        let Some(receipts) = credits::allocate_toll(g, spend, funding)? else {
            return Ok(Advance::More(Self::Funding(row, flipped, boost, spend)));
        };
        let trace = Committed {
            strength: if flipped { 0 } else { printed } + i32::from(boost),
            spend,
            stakes,
        };
        Ok(Advance::Funded(trace, receipts))
    }
}
