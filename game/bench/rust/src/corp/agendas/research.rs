//! Installation searches that keep a specific copy live through shuffling,
//! replacement and rez. A Tucana bid also holds the original stolen agenda
//! on the access projection, without making any other R&D card public.
use super::*;

#[derive(Clone, Copy, Debug)]
enum Step {
    Confirm,
    Find,
    Place(CardId, Option<usize>),
    Discount(CardId, &'static str),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Search {
    source: Option<Tucana>,
    step: Step,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::corp) enum Tucana {
    Root(Site),
    Trashed(usize),
}

impl Tucana {
    pub(super) fn site(self) -> Option<Site> {
        match self {
            Self::Root(site) => Some(site),
            Self::Trashed(_) => None,
        }
    }

    pub(super) fn piece(self, g: &Game) -> &crate::servers::Installed {
        match self {
            Self::Root(site) => g.servers.get(site).unwrap(),
            Self::Trashed(i) => &g.run.as_ref().unwrap().removed_tucana[i].copy,
        }
    }
}

pub(crate) fn tucana(g: &mut Game, id: CardId) -> Result<bool, &'static str> {
    let r = g.run.as_ref().unwrap();
    let server = r.access_server();
    let mut matches = roots::sources(g)
        .filter(|(s, p)| s.0 == server && card(p.id).id == "tucana")
        .map(|(site, _)| Tucana::Root(site))
        .chain(
            r.removed_tucana
                .iter()
                .enumerate()
                .filter_map(|(i, grid)| (grid.server == server).then_some(Tucana::Trashed(i))),
        );
    let Some(site) = matches.next() else {
        return Ok(false);
    };
    if matches.next().is_some()
        || !g.servers.power_triggers.is_empty()
        // Trashing Tucana earlier in this breach can already have used
        // Epiphany's first trash-or-steal trigger for the turn.
        || (crate::identity::corp(g) == "epiphany_analytica_nations_undivided"
            && g.identity.corp_used != Some(g.serial))
        || matches!(
            crate::identity::corp(g),
            "poetri_luxury_brands_all_the_rage" | "thule_subsea_safety_below"
        )
        || matches!(
            card(id).id.as_str(),
            "fujii_asset_retrieval"
                | "sting"
                | "tomorrows_headline"
                | "oracle_thinktank"
                | "witch_hunt"
                | "next_big_thing"
        )
    {
        return Err("Unsupported simultaneous Tucana steal triggers");
    }
    drop(matches);
    if matches!(card(id).id.as_str(), "send_a_message" | "the_basalt_spire") {
        if let Tucana::Trashed(i) = site {
            let grid = &r.removed_tucana[i];
            if g.discard[0].get(grid.archive) != Some(&grid.copy.id) {
                return Err("Unsupported Archives reorder before Tucana trigger");
            }
        }
        g.identity.agendas.steal = Some(Steal::Order(Some(site)));
        steal_prompt(g, id);
        return Ok(true);
    }
    g.servers.agenda_turn = Some(g.serial);
    offer(g, id, Some(site));
    Ok(true)
}

pub(in crate::corp) fn offer(g: &mut Game, id: CardId, site: Option<Tucana>) {
    g.identity.agendas.research = Some(Search {
        source: site,
        step: if card(id).id == "architect_deployment_test" && site.is_none() {
            Step::Find
        } else {
            Step::Confirm
        },
    });
    g.servers.agenda = Some((id, g.phase));
    g.side = Side::Corp;
    g.phase = Phase::Agenda;
}

pub(crate) fn ice_discount(g: &Game) -> bool {
    matches!(
        g.identity.agendas.research,
        Some(Search {
            source: Some(_),
            step: Step::Place(..) | Step::Discount(..)
        })
    )
}

pub(crate) fn free(g: &Game) -> bool {
    matches!(
        g.identity.agendas.research,
        Some(Search {
            source: None,
            step: Step::Place(..)
        })
    )
}

fn split_fee(g: &Game, server: &str) -> i16 {
    g.servers.iter().find(|s| s.id == server).unwrap().ice.len() as i16
}

/// Shuffle every copy, including the card just chosen by title.
pub(super) fn shuffle_copy(g: &mut Game, mut slot: usize) -> usize {
    if let Some(samples) = &mut g.samples {
        samples.extend((2..=g.deal.corp.deck.len()).rev());
    }
    for from in (1..g.deal.corp.deck.len()).rev() {
        let to = g.deal.chance.random(from + 1);
        g.deal.corp.deck.swap(from, to);
        if slot == from {
            slot = to;
        } else if slot == to {
            slot = from;
        }
    }
    slot
}

impl Search {
    fn top_five(self, g: &Game) -> bool {
        self.source.is_none()
            && g.servers
                .agenda_id()
                .is_some_and(|id| card(id).id == "architect_deployment_test")
    }

    fn valid(self, g: &Game, id: CardId) -> bool {
        if self.source.is_some() {
            card(id).kind == Kind::Ice
        } else {
            servers::can_install(g, id)
        }
    }

    pub(super) fn focus(self, g: &Game) -> Value {
        match self.step {
            Step::Confirm | Step::Find if self.source.is_none() => g.servers.agenda_focus(),
            Step::Confirm => self
                .source
                .unwrap()
                .piece(g)
                .projection(true, Some(Side::Corp)),
            Step::Find => Value::Null,
            Step::Place(id, _) | Step::Discount(id, _) => {
                let mut focus = json!({"id":card(id).id});
                if let Some(n) = servers::requirement(g, id) {
                    focus["advancement"] = json!(n);
                }
                focus
            }
        }
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            ..Default::default()
        };
        match self.step {
            Step::Confirm => out.extend([true, false].map(|answer| Action {
                answer: Some(answer),
                ..choice
            })),
            Step::Find => {
                let purpose = self.source.is_none().then_some("install");
                let start = out.len();
                let top = self.top_five(g);
                for (i, &id) in g
                    .deal
                    .corp
                    .deck
                    .iter()
                    .take(if top { 5 } else { usize::MAX })
                    .enumerate()
                {
                    if self.valid(g, id) {
                        out.push(Action {
                            kind: "select",
                            id: Some(id),
                            stack_slot: Some(i),
                            deck_position: top.then_some(i + 1),
                            purpose,
                            ..choice
                        });
                    }
                }
                out[start..].sort_by_key(|a| a.id);
                out.push(Action {
                    mode: Some("decline"),
                    purpose,
                    ..choice
                });
            }
            Step::Place(id, _) => {
                let start = out.len();
                servers::quotes(
                    g,
                    Action {
                        id: Some(id),
                        purpose: Some("install"),
                        ..choice
                    },
                    out,
                );
                for a in &mut out[start..] {
                    a.id = None;
                    a.credit_cost = self.source.is_none().then_some(0);
                }
            }
            Step::Discount(_, s) => {
                let fee = split_fee(g, s);
                let first = 3.min(fee);
                out.extend(
                    std::iter::once(first)
                        .chain((0..=3).filter(|&n| n != first && fee - n <= g.credits[0]))
                        .map(|n| Action {
                            contribution: Some(n),
                            ..choice
                        }),
                );
            }
        }
    }

    pub(super) fn answer(mut self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        self.step = match self.step {
            Step::Confirm if a.answer == Some(true) => {
                if !g.deal.corp.deck.iter().any(|&id| self.valid(g, id)) {
                    shuffle(g);
                    return finish(g);
                }
                Step::Find
            }
            Step::Confirm => return finish(g),
            Step::Find => {
                let Some(i) = a.stack_slot else {
                    if !self.top_five(g) {
                        shuffle(g);
                    }
                    return finish(g);
                };
                let id = g.deal.corp.deck[i];
                if self.source.is_some() {
                    if g.effect.recovered.is_some() {
                        return Err("Unsupported nested Tucana search");
                    }
                    g.effect.recovered = Some(g.deal.corp.deck.remove(i));
                    shuffle(g);
                    Step::Place(id, None)
                } else {
                    let slot = if self.top_five(g) {
                        i
                    } else {
                        shuffle_copy(g, i)
                    };
                    Step::Place(id, Some(slot))
                }
            }
            Step::Place(id, slot) => {
                g.phase = Phase::Effect;
                servers::install(
                    g,
                    Action {
                        id: Some(id),
                        stack_slot: slot,
                        ..a
                    },
                )?;
                if self.source.is_some() {
                    let dest = match a.server.unwrap() {
                        "new" => g.servers.sites.last().unwrap().id,
                        s => s,
                    };
                    self.step = Step::Discount(id, dest);
                    g.identity.agendas.research = Some(self);
                }
                return after_install(g);
            }
            Step::Discount(id, dest) => {
                let discount = a.contribution.unwrap();
                if matches!(card(id).id.as_str(), "piranhas" | "biawak" | "hafrun") {
                    return Err("Unsupported additional Tucana rez cost");
                }
                let depth = split_fee(g, dest);
                if depth > g.credits[0] + discount {
                    return Err("Invalid Tucana discount");
                }
                g.credits[0] -= (depth - discount).max(0);
                g.effect.recovered = None;
                let s = g.servers.sites.iter_mut().find(|s| s.id == dest).unwrap();
                g.servers.installed_count += 1;
                s.ice.push(Installed {
                    instance: g.servers.installed_count,
                    faceup_agenda: false,
                    id,
                    rezzed: false,
                    advancement: 0,
                    credit: 0,
                    power: 0,
                    extra: Default::default(),
                    serial: g.serial,
                    seen: true,
                });
                let site = (dest, true, depth as usize);
                let vovo = roots::vovo_discount(g, dest, true);
                if let Some(fee) = servers::ice_fee(g, id, discount - 3 - vovo) {
                    g.credits[0] -= fee;
                    rez(g, site, id)?;
                } else if card(g.identities[0]).id == "hyoubu_institute_absolute_clarity" {
                    return Err("Unsupported Hyoubu reveal on Tucana");
                }
                return finish(g);
            }
        };
        g.identity.agendas.research = Some(self);
        Ok(())
    }
}

fn rez(g: &mut Game, site: Site, id: CardId) -> Result<(), &'static str> {
    if site.1 {
        servers::check_ice_rez(g, id)?;
        g.servers.get_mut(site).unwrap().rezzed = true;
        servers::after_ice_rez(g, site)?;
    } else if card(id).kind == Kind::Agenda {
        g.servers.get_mut(site).unwrap().seen = true;
        crate::identity::reveal(g);
    } else {
        if card(id).id == "plutus" {
            return Err("Unsupported Plutus free rez");
        }
        roots::rez(g, site, 0)?;
    }
    if g.phase != Phase::Agenda || g.servers.rez_offer.is_some() {
        return Err("Unsupported nested install-and-rez ability");
    }
    Ok(())
}

pub(super) fn after_install(g: &mut Game) -> Result<(), &'static str> {
    // Both Bangun's orientation and a retained Tranquility Home Grid
    // resolve after placement but before the free rez or reveal.
    if g.phase == Phase::Replace
        || (g.phase == Phase::Identity && g.identity.bangun.is_some() && free(g))
        || (g.phase == Phase::RootChoice && g.servers.prompt.is_some_and(|p| p.search_install()))
    {
        return Ok(());
    }
    if !matches!(g.phase, Phase::Effect | Phase::Response) || crate::rig::resources::waits(g) {
        return Err("Unsupported search installation triggers");
    }
    g.phase = Phase::Agenda;
    if ice_discount(g) {
        return Ok(());
    }
    let (site, id) = roots::installed(g)
        .find(|(site, _)| g.servers.get(*site).unwrap().instance == g.servers.installed_count)
        .ok_or("Missing free install")?;
    rez(g, site, id)?;
    finish(g)
}

fn finish(g: &mut Game) -> Result<(), &'static str> {
    g.identity.agendas.research = None;
    crate::corp::finish_agenda(g)
}
