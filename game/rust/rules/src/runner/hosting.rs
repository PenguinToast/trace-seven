//! Rehosting is a move of an installed copy, not another installation.
//! Resolve the current relative positions after each swap or redirect.
use super::{
    Action, Choice, Game, INVALID, Pending, Piece, Result, Uid, definition, finish, install,
    interrupt, modifiers, run,
};
use trace7_cards::{
    Modifier,
    ice::{HostMove, HostMovement, Site},
    selection::Program,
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
    destinations(g, program.map(|p| p.id), program.and_then(|p| p.host))
}

/// Price a prospective install against the same host positions as the
/// installed program. Resolve again after installation effects settle.
pub(crate) fn destinations(
    g: &Game,
    program: Option<crate::PrintId>,
    host: Option<Uid>,
) -> impl Iterator<Item = &Piece> {
    let rule = program.and_then(|id| definition(id)?.host_move);
    let on_ice = host
        .and_then(|uid| g.piece(uid))
        .is_some_and(|p| p.id.card().kind == crate::Kind::Ice);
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
        accepts(HostMove {
            on_ice,
            from,
            to,
            occupied,
        })
        .then_some(ice)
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

pub(crate) fn advance(g: &mut Game, source: Uid) -> Result<HostMovement> {
    let Some(host) = g
        .rig
        .iter()
        .find(|p| p.uid == source)
        .and_then(|p| p.host)
        .filter(|uid| {
            g.piece(*uid)
                .is_some_and(|p| p.id.card().kind == crate::Kind::Ice)
        })
    else {
        return Ok(HostMovement::NoHost);
    };
    let position = positions(g)
        .find(|(_, p)| p.uid == host)
        .map(|(site, _)| site);
    if let Some(site) = position
        && let Some(previous) = site.index.checked_sub(1)
        && legal_host(&g.servers[site.server].ice[previous])
    {
        let uid = g.servers[site.server].ice[previous].uid;
        g.rehost_on_ice(source, uid)?;
        return Ok(HostMovement::Moved);
    }
    Ok(HostMovement::Blocked)
}

fn programs(g: &Game, source: Uid, filter: Program) -> impl Iterator<Item = &Piece> {
    g.runner
        .hand
        .iter()
        .chain(
            (!g.heap_locked())
                .then_some(&g.runner.discard)
                .into_iter()
                .flatten(),
        )
        .filter(move |p| p.uid != source && filter.accepts(p.id) && install::eligible_free(g, p))
}

pub(super) fn offer_program(g: &mut Game, source: Uid, filter: Program) -> Result<()> {
    if programs(g, source, filter).next().is_none() {
        return Ok(());
    }
    g.runner_state.offer_free_install();
    interrupt(g, Pending::InstallOtherProgram { source, filter })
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
        Pending::InstallOtherProgram { source, filter } => {
            out.extend(programs(g, *source, *filter).map(pick))
        }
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
                if g.uses_paid_moves() {
                    let id = g.piece(program).ok_or(INVALID)?.installation_id();
                    return super::PaidMove::Rehost(id).pay(g, fee, *target);
                }
                crate::pay::ability_pay(g, program, fee)?;
            }
            g.rehost_on_ice(program, *target)?;
            finish(g)
        }
        (Pending::InstallOtherProgram { source, filter }, Choice::Pick(uid))
            if programs(g, source, filter).any(|p| p.uid == *uid) =>
        {
            let from = g.location_before_move(*uid);
            let mut card = g.take(*uid)?;
            card.faceup = true;
            install::begin(g, card, from)
        }
        _ => Err(INVALID),
    }
}
