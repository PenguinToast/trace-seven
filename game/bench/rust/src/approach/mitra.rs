//! Mitra Aman resolves before paid abilities. A swap installs a new copy
//! in the same position, without staging an ordinary install or a new approach.
use super::*;
use crate::catalog::Kind;

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug)]
pub(crate) enum Prompt {
    Offer(
        #[cfg_attr(
            feature = "checkpoint",
            serde(deserialize_with = "crate::checkpoint::site")
        )]
        Site,
    ),
    Swap,
}

pub(super) fn current(g: &Game) -> Option<Prompt> {
    g.run.as_ref()?.mitra
}

pub(super) fn start(g: &mut Game) -> Phase {
    let server = g.run.as_ref().unwrap().server;
    let source = crate::servers::roots::sources(g)
        .find(|(site, p)| site.0 == server && card(p.id).id == "mitra_aman")
        .map(|(site, _)| site);
    if let Some(site) = source {
        g.side = Side::Corp;
        g.run.as_mut().unwrap().mitra = Some(Prompt::Offer(site));
        Phase::IceRez
    } else {
        Phase::ApproachIce
    }
}

pub(super) fn after_trash(g: &mut Game) -> Result<(), &'static str> {
    g.credits[0] += 3;
    if g.deal
        .corp
        .hand
        .iter()
        .chain(&g.discard[0])
        .any(|&id| card(id).kind == Kind::Ice)
    {
        g.run.as_mut().ok_or("Missing Mitra run")?.mitra = Some(Prompt::Swap);
        g.side = Side::Corp;
        g.phase = Phase::IceRez;
    } else {
        g.side = Side::Runner;
        g.phase = Phase::ApproachIce;
    }
    Ok(())
}

impl Prompt {
    pub(super) fn focus(self, g: &Game) -> Value {
        match self {
            Self::Offer(site) => g
                .servers
                .get(site)
                .unwrap()
                .projection(site.0.starts_with("remote"), Some(Side::Corp)),
            Self::Swap => Value::Null,
        }
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        if matches!(self, Self::Offer(_)) {
            out.extend([true, false].map(|answer| Action {
                kind: "choice",
                answer: Some(answer),
                ..Default::default()
            }));
            return;
        }
        for (archives, cards) in [(false, &g.deal.corp.hand), (true, &g.discard[0])] {
            for (i, &id) in cards.iter().enumerate() {
                if card(id).kind == Kind::Ice {
                    out.push(Action {
                        kind: "select",
                        id: Some(id),
                        hand: (!archives).then_some(i),
                        archives: archives.then_some(i),
                        ..Default::default()
                    });
                }
            }
        }
        out.push(Action {
            kind: "choice",
            mode: Some("decline"),
            ..Default::default()
        });
    }

    pub(super) fn choose(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        g.run.as_mut().unwrap().mitra = None;
        g.side = Side::Runner;
        g.phase = Phase::ApproachIce;
        match self {
            Self::Offer(site) if a.answer == Some(true) => {
                sacrifice::trash(g, site, AfterTrash::Mitra)
            }
            Self::Swap if a.id.is_some() => swap(g, a),
            _ => Ok(()),
        }
    }
}

fn swap(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let site = location(g).ok_or("Missing approached ice")?;
    let old = g.servers.get(site).ok_or("Missing Mitra ice")?;
    let prior = old.id;
    let public = old.rezzed;
    let id = if let Some(i) = a.hand {
        let incoming = g.deal.corp.hand.remove(i);
        g.deal.corp.hand.push(prior);
        g.servers.hq_install_turn = Some(g.serial);
        incoming
    } else {
        let i = a.archives.ok_or("Missing Mitra Archives slot")?;
        g.reactions
            .remove_archive(&mut g.archives_public, g.run.as_mut(), i);
        let incoming = g.discard[0].remove(i);
        g.archive(prior, public);
        incoming
    };
    crate::rig::hosts::edit_ice(g, site.0, &[site.2], Some(site.2));
    g.servers.installed_count += 1;
    // During approach, the new ice really does replace the current one.
    g.run.as_mut().unwrap().approached_ice = Some(g.servers.installed_count);
    *g.servers.get_mut(site).unwrap() = Installed {
        instance: g.servers.installed_count,
        faceup_agenda: false,
        id,
        rezzed: false,
        advancement: 0,
        credit: 0,
        power: 0,
        extra: Default::default(),
        serial: g.serial,
        seen: false,
    };
    crate::servers::after_swap(g, site, crate::servers::AfterSwap::Mitra)
}
