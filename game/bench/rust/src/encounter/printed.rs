//! Choices that belong to a printed ability, outside the paid encounter window.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) enum Prompt {
    NameType,
    Reveal,
    Loot,
    Cloud,
    Psi(psi::Bid),
    OtherIce,
    Swap,
    Mycoweb(mycoweb::State),
}

const TYPES: [Kind; 4] = [Kind::Event, Kind::Program, Kind::Hardware, Kind::Resource];

pub(super) fn matching_grip(g: &Game) -> impl Iterator<Item = (usize, CardId)> + '_ {
    let chosen = current(g).chosen;
    g.deal
        .runner
        .hand
        .iter()
        .copied()
        .enumerate()
        .filter(move |&(_, id)| Some(card(id).kind) == chosen)
}

pub(super) fn hit(g: &Game) -> bool {
    g.discard[1]
        .last()
        .is_some_and(|&id| Some(card(id).kind) == current(g).chosen)
}

fn other_ice(g: &Game) -> impl Iterator<Item = Action> + '_ {
    g.servers.iter().flat_map(move |s| {
        s.ice.iter().enumerate().filter_map(move |(i, p)| {
            let site = (s.id, true, i);
            (p.rezzed && site != current(g).site).then_some(Action {
                kind: "select",
                id: Some(p.id),
                site: Some(site),
                ..Default::default()
            })
        })
    })
}

impl Prompt {
    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            ..Default::default()
        };
        let decline = Action {
            mode: Some("decline"),
            ..choice
        };
        let printed = |(i, id)| Action {
            id: Some(id),
            stack_slot: Some(i),
            ..choice
        };
        match self {
            Self::NameType => out.extend((0..4).map(|i| Action {
                runner_type: Some(i),
                ..choice
            })),
            Self::Reveal => {
                out.extend(matching_grip(g).map(printed));
                out.push(decline);
            }
            Self::Loot => out.extend(
                g.deal
                    .runner
                    .deck
                    .iter()
                    .copied()
                    .take(3)
                    .enumerate()
                    .map(printed),
            ),
            Self::Cloud => out.extend(["trash", "tags", "net"].map(|mode| Action {
                mode: Some(mode),
                purpose: Some("mode"),
                ..choice
            })),
            Self::Psi(bid) => bid.options(g, out),
            Self::Mycoweb(s) => s.options(g, out),
            Self::OtherIce => {
                out.extend(other_ice(g));
                out.push(decline);
            }
            Self::Swap => {
                for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                    if card(id).kind == Kind::Ice {
                        out.push(Action {
                            kind: "select",
                            hand: Some(i),
                            id: Some(id),
                            ..Default::default()
                        });
                    }
                }
                out.push(decline);
            }
        }
    }

    pub(super) fn choose(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        let mut menu = vec![];
        self.options(g, &mut menu);
        if !menu.contains(&a) {
            return Err("Invalid printed ice action");
        }
        current_mut(g).pending = Pending::None;
        g.phase = Phase::EncounterIce;
        g.side = Side::Runner;
        match self {
            Self::NameType => {
                current_mut(g).chosen = Some(TYPES[a.runner_type.unwrap() as usize]);
                return priority(g);
            }
            Self::Reveal => {
                if let Some(i) = a.stack_slot {
                    let id = g.deal.runner.hand.remove(i);
                    let start = g.discard[1].len();
                    g.discard[1].push(id);
                    let suspended = reactions::grip_trash(g, start, Resume::Fired)?;
                    crate::servers::roots::damage_trash(g, start, suspended)?;
                    if suspended {
                        return Ok(());
                    }
                }
            }
            Self::Loot => {
                let id = g.deal.runner.deck.remove(a.stack_slot.unwrap());
                g.credits[0] += card(id).cost.unwrap_or(0);
                g.deal.runner.hand.push(id);
                return empty_loot(g);
            }
            Self::Cloud => match a.mode {
                Some("trash") if !g.rig.pieces.is_empty() => return ask(g, Pending::TrashAny),
                Some("tags") => {
                    if crate::identity::take_tags(g, 2)? {
                        return Ok(());
                    }
                }
                Some("net") if take(g, 3, false, Side::Runner, Resume::Fired)? => return Ok(()),
                _ => (),
            },
            Self::Psi(mut bid) => match bid.commit(g, a)? {
                None => return runner(g, Self::Psi(bid)),
                Some(true) if other_ice(g).next().is_some() => {
                    return ask(g, Pending::Printed(Self::OtherIce));
                }
                Some(_) => return priority(g),
            },
            Self::Mycoweb(s) => {
                if s.choose(g, a)? {
                    return Ok(());
                }
            }
            Self::OtherIce => {
                if let Some(site) = a.site {
                    // No board-changing rows or inline ICE movement until
                    // those paths can also rebase the suspended encounter.
                    let name = card(a.id.unwrap()).id.as_str();
                    if !matches!(
                        name,
                        "whitespace"
                            // Damage, conditional stops and the choice to
                            // jack out resolve in the inner encounter.
                            | "anemone"
                            | "karuna"
                            | "diviner"
                            // Boto only trashes from HQ. Its optional end-run
                            // rows never change the suspended ice's location.
                            | "boto"
                            | "afshar"
                            | "palisade"
                            | "ping"
                            | "reverb"
                            | "kessleroid"
                            | "flyswatter"
                            | "hafrun"
                            | "descent"
                            | "tatu_bola"
                            | "sleipnir"
                            | "maskirovka"
                            | "tithe"
                            | "tocsin"
                    ) || crate::servers::roots::active(g, Some(site.0), "zato_city_grid")
                    {
                        return Err("Unsupported forced encounter interaction");
                    }
                    // Crew can weaken the inner ice, and Chisel can add a
                    // virus counter. Both use trash_encountered if they
                    // would actually remove it, which guards nested trash.
                    let outer = g.run.as_mut().unwrap().encounter.take().unwrap();
                    return enter(g, site, Some(Outer::Priority(Box::new(outer))));
                }
                return priority(g);
            }
            Self::Swap => {
                g.phase = Phase::Movement;
                if let Some(i) = a.hand {
                    let site = current(g).site;
                    crate::rig::hosts::edit_ice(g, site.0, &[site.2], Some(site.2));
                    let placed = g.deal.corp.hand.remove(i);
                    g.servers.installed_count += 1;
                    g.servers.hq_install_turn = Some(g.serial);
                    let instance = g.servers.installed_count;
                    let old = g.servers.get_mut(site).ok_or("Missing Tatu-Bola")?;
                    g.deal.corp.hand.push(old.id);
                    *old = Installed {
                        instance,
                        faceup_agenda: false,
                        id: placed,
                        rezzed: false,
                        advancement: 0,
                        credit: 0,
                        power: 0,
                        extra: Default::default(),
                        serial: g.serial,
                        seen: false,
                    };
                    g.run.as_mut().unwrap().encounter = None;
                    return crate::servers::after_swap(g, site, crate::servers::AfterSwap::Tatu);
                }
                return Ok(());
            }
        }
        resolve(g)
    }
}

fn runner(g: &mut Game, p: Prompt) -> Result<(), &'static str> {
    ask(g, Pending::Printed(p))?;
    g.side = Side::Runner;
    Ok(())
}

pub(super) fn loot(g: &mut Game) -> Result<(), &'static str> {
    if g.deal.runner.deck.is_empty() {
        return empty_loot(g);
    }
    if card(g.identities[0]).id == "hyoubu_institute_absolute_clarity" {
        return Err("Unsupported Hyoubu reveal from Loot Box");
    }
    ask(g, Pending::Printed(Prompt::Loot))
}

fn empty_loot(g: &mut Game) -> Result<(), &'static str> {
    if let Some(samples) = &mut g.samples {
        samples.extend((2..=g.deal.runner.deck.len()).rev());
    }
    g.deal.shuffle(false);
    crate::approach::sacrifice::trash(g, current(g).site, crate::approach::AfterTrash::Fired)
}

pub(super) fn cloud_eater(g: &mut Game) -> Result<bool, &'static str> {
    let e = current(g);
    if e.cloud_offered
        || card(e.ice).id != "cloud_eater"
        || !g
            .servers
            .get(e.site)
            .is_some_and(|p| p.rezzed && p.extra.cloud_eater_rez == Some(g.serial))
        || crate::rig::hosts::attached(g, e.site, "hush")
    {
        return Ok(false);
    }
    current_mut(g).cloud_offered = true;
    runner(g, Prompt::Cloud)?;
    Ok(true)
}
