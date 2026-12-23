//! Rehosting is a move of an installed copy, not another installation.
//! Resolve the current relative positions after each swap or redirect.
use super::{
    Action, Choice, Effect, Game, INVALID, Pending, Piece, Result, Runner, RunnerEffect, Uid,
    definition, finish, install, interrupt, modifiers, run,
};
use trace7_cards::{
    Modifier,
    ice::{HostMove, Site},
};

fn positions(g: &Game) -> impl Iterator<Item = (Site, &Piece)> {
    g.servers.iter().enumerate().flat_map(|(server, site)| {
        site.ice.iter().enumerate().map(move |(index, ice)| {
            (
                Site {
                    server,
                    central: run::central(&site.id),
                    index,
                    outermost: index + 1 == site.ice.len(),
                },
                ice,
            )
        })
    })
}

impl Game {
    pub(crate) fn rehost_on_ice(&mut self, program: Uid, target: Uid) -> Result<()> {
        let (site, ice) = positions(self)
            .find(|(_, p)| p.uid == target)
            .ok_or(INVALID)?;
        let host = crate::Source::from(ice);
        let hidden_server = (!ice.rezzed).then(|| self.servers[site.server].id.clone());
        let piece = self
            .rig
            .iter_mut()
            .find(|p| p.uid == program && p.faceup)
            .ok_or(INVALID)?;
        piece.host = Some(target);
        let card = crate::Source::from(&*piece);
        self.record_occurrence(crate::Occurrence::Rehosted {
            card,
            host,
            hidden_server,
        });
        Ok(())
    }
}

fn legal_host(p: &Piece) -> bool {
    !p.rezzed || !modifiers(p).contains(&Modifier::CannotHost)
}

pub(crate) fn targets(g: &Game, uid: Uid) -> impl Iterator<Item = &Piece> {
    let program = g.rig.iter().find(|p| p.faceup && p.uid == uid);
    let rule = program.and_then(|p| definition(p.id)?.host_move);
    let host = program.and_then(|p| p.host);
    let from = host.and_then(|uid| {
        positions(g)
            .find(|(_, p)| p.uid == uid)
            .map(|(site, _)| site)
    });
    positions(g).filter_map(move |(to, ice)| {
        let accepts = rule?;
        if !legal_host(ice) || Some(ice.uid) == host {
            return None;
        }
        let occupied = g
            .rig
            .iter()
            .any(|p| p.host == Some(ice.uid) && p.id.card().has_subtype("caissa"));
        accepts(HostMove { from, to, occupied }).then_some(ice)
    })
}

pub(crate) fn offer(g: &mut Game, source: Uid, program: Uid, optional: bool) -> Result<()> {
    if targets(g, program).next().is_none() {
        return Ok(());
    }
    interrupt(
        g,
        Pending::MoveHost {
            source,
            program,
            optional,
            price: None,
        },
    )
}

pub(super) fn advance(g: &mut Game, source: Uid) -> Result<()> {
    let Some(host) = g.rig.iter().find(|p| p.uid == source).and_then(|p| p.host) else {
        return Ok(());
    };
    let Some((site, _)) = positions(g).find(|(_, p)| p.uid == host) else {
        return Ok(());
    };
    if let Some(previous) = site.index.checked_sub(1)
        && legal_host(&g.servers[site.server].ice[previous])
    {
        let uid = g.servers[site.server].ice[previous].uid;
        return g.rehost_on_ice(source, uid);
    }
    // Finish reactions to the trash before offering a discounted install.
    g.effects(Runner, source, &[Effect::Runner(RunnerEffect::Promote)])?;
    g.trash_by(Runner, source)
}

fn promotions(g: &Game, source: Uid) -> impl Iterator<Item = &Piece> {
    g.runner
        .hand
        .iter()
        .chain(&g.runner.discard)
        .filter(move |p| {
            p.uid != source && p.id.card().has_subtype("caissa") && install::eligible(g, p)
        })
}

pub(super) fn promote(g: &mut Game, source: Uid) -> Result<()> {
    g.runner_state.free_install = true;
    if promotions(g, source).next().is_none() {
        g.runner_state.free_install = false;
        return Ok(());
    }
    interrupt(g, Pending::Promote { source })
}

pub(super) fn options(g: &Game, pending: &Pending, out: &mut Vec<Action>) {
    let pick = |p: &Piece| Action::Runner(Choice::Pick(p.uid));
    match pending {
        Pending::MoveHost {
            program, optional, ..
        } => {
            out.extend(targets(g, *program).map(pick));
            if *optional {
                out.push(Action::Runner(Choice::Pass));
            }
        }
        Pending::Promote { source } => out.extend(promotions(g, *source).map(pick)),
        _ => (),
    }
}

pub(super) fn resume(g: &mut Game, pending: Pending, choice: &Choice) -> Result<()> {
    match (pending, choice) {
        (Pending::MoveHost { optional: true, .. }, Choice::Pass) => finish(g),
        (Pending::MoveHost { program, price, .. }, Choice::Pick(target))
            if targets(g, program).any(|p| p.uid == *target) =>
        {
            if let Some(fee) = price {
                crate::pay::ability_pay(g, program, fee)?;
            }
            g.rehost_on_ice(program, *target)?;
            finish(g)
        }
        (Pending::Promote { source }, Choice::Pick(uid))
            if promotions(g, source).any(|p| p.uid == *uid) =>
        {
            if g.runner.discard.iter().any(|p| p.uid == *uid) {
                g.runner_state.heap_install = Some(*uid);
            }
            let from = g.location_before_move(*uid);
            let mut card = g.take(*uid)?;
            card.faceup = true;
            install::begin(g, card, from)
        }
        _ => Err(INVALID),
    }
}
