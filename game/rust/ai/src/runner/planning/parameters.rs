//! Choose a physical host or exact breaker strength before paying to install.
//! Only visible ice can support a deterministic plan. The next decision is
//! priced again after the placement, power purchase, or start-of-turn growth.
use super::*;
mod projection;
use crate::intent::Parameter;
use trace7_rules::cards::{Event, effects_on, ice::StrengthRule};

pub(crate) struct Binding {
    pub action: usize,
    pub choice: Parameter,
    /// Zero means this turn, one means the first turn after installation.
    pub turn: u8,
    pub server: String,
}

struct Program<'a> {
    index: usize,
    offer: &'a Offer,
    id: PrintId,
}

impl Program<'_> {
    fn memory(&self) -> i64 {
        i64::from(self.id.card().memory.unwrap_or_default())
    }
    fn exact(&self) -> bool {
        definition(self.id).is_some_and(|d| {
            d.power_purchase.is_some()
                && d.breaker
                    .is_some_and(|b| matches!(b.target_strength, StrengthRule::Exact))
        })
    }
}

struct Host<'a> {
    program: &'a Program<'a>,
    ice: &'a Seen,
    released: i64,
    /// A host removed by the counter check contributes no encounter cost.
    strength: Option<i64>,
}

fn installed_bonuses(s: &Seat<'_>, program: PrintId, event: Event) -> impl Iterator<Item = Effect> {
    s.rig()
        .filter(|c| !c.suppressed)
        .filter_map(|c| c.id)
        .flat_map(move |id| effects_on(id, event, Some(0), Some(program)))
}

impl<'a> Host<'a> {
    fn project(s: &Seat<'_>, program: &'a Program<'a>, ice: &'a Seen, turn: u8) -> Option<Self> {
        if !projection::eligible(program.id, ice) {
            return None;
        }
        let target = projection::Attachment::project(s, program.id, ice, turn)?;
        if !target.removed && target.strength == ice.strength {
            return None;
        }
        Some(Self {
            program,
            ice,
            strength: (!target.removed).then_some(target.strength).flatten(),
            released: target.released,
        })
    }
}

/// A proposed first run against a currently unreachable, fully exposed
/// defense. The seat can only promise installation parameters it can pay.
struct Line<'a> {
    site: &'a Server,
    cost: Spend,
    turn: u8,
    virus: Option<Host<'a>>,
}
struct Powered<'a> {
    program: &'a Program<'a>,
    power: i64,
    tool: Seen,
}

impl<'a> Line<'a> {
    fn strength(&self, ice: &Seen) -> Option<i64> {
        self.virus
            .as_ref()
            .filter(|h| h.ice.uid == ice.uid)
            .map_or(ice.strength, |h| h.strength)
    }
    fn quote(&self, seat: &Seat<'_>, exact: Option<Powered<'_>>) -> Option<((i64, i64), Binding)> {
        // A winning breach with no click cost left after launch need
        // not break click-loss rows. Reserve the other clicks for setup.
        let crossing = Seat {
            clicks: if self.turn == 0 && self.cost.clicks == 1 {
                1
            } else {
                seat.clicks
            },
            estimates: Default::default(),
            new_server: Server::default(),
            ..*seat
        };
        let mut spend = self.cost;
        let mut memory = seat.view.runner.max_memory - seat.view.runner.memory;
        let mut grip = seat.hand.len() as i64;
        for ice in &self.site.ice {
            if self
                .virus
                .as_ref()
                .is_some_and(|h| h.ice.uid == ice.uid && h.strength.is_none())
            {
                continue;
            }
            let pass = crossing.cross_layer_at(
                ice,
                exact.as_ref().map(|p| &p.tool),
                self.site.ice.len() > 1,
                self.strength(ice),
            )?;
            spend.cards += pass.cards;
            spend.clicks += pass.clicks;
            spend.credits += pass.credits + tolls::passing(self.site);
        }
        spend.credits = (spend.credits - seat.view.corp.bad_pub).max(0);
        let (program, choice) = if let Some(h) = &self.virus {
            if h.program.memory() > memory {
                return None;
            }
            if let Some(p) = &exact {
                memory += h.released - p.program.memory();
                grip -= 1;
                spend.clicks += p.program.offer.click_cost.max(1);
                spend.credits += cost(p.program.offer) + p.power;
            }
            (h.program, Parameter::Ice(h.ice.uid.clone()))
        } else {
            let p = exact?;
            spend.credits += p.power;
            (p.program, Parameter::Power(p.power))
        };
        let total = cost(program.offer) + spend.credits;
        if program.memory() > memory || grip <= spend.cards {
            return None;
        }
        let (clicks, action) = if self.turn > 0 {
            if total > seat.credits || spend.clicks > 4 {
                return None;
            }
            (
                spend.clicks + program.offer.click_cost.max(1),
                program.index,
            )
        } else {
            seat.setup(program.index, spend, Some((program.index, program.offer)))?
        };
        Some((
            (clicks, total),
            Binding {
                action,
                choice,
                turn: self.turn,
                server: self.site.id.clone(),
            },
        ))
    }
}

impl Seat<'_> {
    fn program_choices(&self) -> impl Iterator<Item = Program<'_>> {
        self.view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(index, offer)| {
                if offer.kind != "play"
                    || offer.secondary
                    || offer.early_answer
                    || offer.play_warning
                {
                    return None;
                }
                let id = offer.id?;
                if id.card().kind != Kind::Program || !definition(id)?.pay_extra.is_empty() {
                    return None;
                }
                Some(Program { index, offer, id })
            })
    }

    pub(crate) fn bound_install(&self) -> Option<Binding> {
        if self.level != ARCHITECT
            || !self.practice
            || self.view.phase != "action"
            || self.view.active.is_corp()
            || self.view.run.is_some()
        {
            return None;
        }
        let programs: Vec<_> = self
            .program_choices()
            .filter(|p| {
                p.exact()
                    || p.id.card().has_subtype("virus")
                        && definition(p.id).is_some_and(|d| {
                            d.modify_strength.is_some() && d.modifiers.contains(&Modifier::HostIce)
                        })
            })
            .collect();
        if programs.is_empty() {
            return None;
        }
        let mut best = None;
        let need = self.view.runner.goal - self.view.runner.points;
        let turn = u8::from(self.clicks == 1);
        for run in self
            .view
            .offers
            .iter()
            .filter(|a| a.kind == "run" && !a.early_answer)
        {
            let Some(site) = run.server.as_deref().map(|s| self.server(s)) else {
                continue;
            };
            if site.ice.is_empty()
                || site.ice.iter().any(|ice| !ice.rezzed)
                || site_tolls(site).next().is_some()
            {
                continue;
            }
            let prize = self.prize(site);
            let win = prize.points >= need;
            if !win && (turn == 0 || matches!(site.id.as_str(), "hq" | "rd" | "archives")) {
                continue;
            }
            if site
                .ice
                .iter()
                .all(|ice| self.cross_layer(ice, None, true).is_some())
            {
                continue;
            }
            let mut spend = prize.spend;
            spend.clicks += run.click_cost.max(1);
            spend.credits += cost(run);
            let hosts = programs.iter().filter(|p| !p.exact()).flat_map(|p| {
                site.ice
                    .iter()
                    .filter_map(move |ice| Host::project(self, p, ice, turn))
            });
            for virus in std::iter::once(None).chain(hosts.map(Some)) {
                let line = Line {
                    site,
                    cost: spend,
                    turn,
                    virus,
                };
                let mut consider = |exact| {
                    if let Some((price, selection)) = line.quote(self, exact) {
                        let key = (!win, price);
                        if best.as_ref().is_none_or(|(prev, old): &(_, Binding)| {
                            (selection.turn, key, &selection.server)
                                < (old.turn, *prev, &old.server)
                        }) {
                            best = Some((key, selection));
                        }
                    }
                };
                if line.virus.is_some() {
                    consider(None)
                }
                for p in programs.iter().filter(|p| p.exact()) {
                    let bonus = if turn == 0 {
                        installed_bonuses(self, p.id, Event::BreakerInstalled)
                            .map(|e| match e {
                                Effect::TurnStrength(_, n) => i64::from(n),
                                _ => 0,
                            })
                            .sum()
                    } else {
                        0
                    };
                    let base = bonus + i64::from(p.id.card().strength.unwrap_or_default());
                    for n in site
                        .ice
                        .iter()
                        .filter_map(|ice| line.strength(ice))
                        .filter(|n| *n >= base)
                    {
                        let tool = Seen {
                            id: Some(p.id),
                            strength: Some(n),
                            installed_this_turn: turn == 0,
                            ..Default::default()
                        };
                        consider(Some(Powered {
                            program: p,
                            power: n - base,
                            tool,
                        }))
                    }
                }
            }
        }
        best.map(|(_, selection)| selection)
    }
}

impl Seat<'_> {
    /// Reprice the host at the moment of installation. Hidden guards
    /// are weighted by the public list. Physical handles, never candidate
    /// print identities, become the private continuation target.
    pub(crate) fn choose_host(&self, program: PrintId, bank: i64) -> Option<String> {
        if let Some((_, ice)) = self.host_investment(program, bank) {
            return Some(ice.uid.clone());
        }
        let turns = u8::from(self.clicks <= 1);
        let mut best = None;
        for site in &self.view.servers {
            for ice in &site.ice {
                let odds = self.hosted_odds(program, site, ice, turns, bank);
                if odds > 0. && best.is_none_or(|(prior, _)| odds > prior) {
                    best = Some((odds, &ice.uid));
                }
            }
        }
        best.map(|(_, target)| target.clone())
    }
}
