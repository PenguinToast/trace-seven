//! Rehosting is a move of an installed copy, not another installation.
//! Resolve the current relative positions after each swap or redirect.
use super::{
    Action, Choice, Game, INVALID, Pending, Piece, Result, Uid, definition, finish, install,
    interrupt, run,
};
use trace7_cards::{
    ice::{HostMove, HostMovement, IceHost, Site},
    selection::{GripInstall, Program},
};

/// Only ice protecting a server has a relative position. Movement
/// restrictions decide whether that position is required at either end.
fn ice_host(g: &Game, ice: &Piece) -> Option<IceHost> {
    if ice.id.card().kind != crate::Kind::Ice {
        return None;
    }
    if ice.host.is_some() {
        return Some(IceHost::Hosted);
    }
    g.servers.iter().enumerate().find_map(|(server, site)| {
        let crate::state::Slot::Protecting(index) = site.slot(ice.uid)? else {
            return None;
        };
        Some(IceHost::Protecting(Site {
            server,
            central: run::central(&site.id),
            index,
            outermost: index + 1 == site.ice.len(),
        }))
    })
}

impl Game {
    pub(crate) fn rehost_on_ice(&mut self, program: Uid, target: Uid) -> Result<()> {
        let ice = self.ice_hosts().find(|p| p.uid == target).ok_or(INVALID)?;
        let host = crate::Source::from(ice);
        let hidden_server = if ice.rezzed {
            None
        } else {
            Some(self.installed_site(target).ok_or(INVALID)?.id.clone())
        };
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
    let from = host.and_then(|uid| ice_host(g, g.piece(uid)?));
    g.ice_hosts().filter_map(move |ice| {
        let accepts = rule?;
        if Some(ice.uid) == host {
            return None;
        }
        let occupied = g
            .rig
            .iter()
            .any(|p| p.host == Some(ice.uid) && p.id.card().has_subtype("caissa"));
        accepts(HostMove {
            from,
            to: ice_host(g, ice)?,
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
        .and_then(|p| ice_host(g, g.piece(p.host?)?))
    else {
        return Ok(HostMovement::NoHost);
    };
    if let IceHost::Protecting(site) = host
        && let Some(previous) = site.index.checked_sub(1)
        && g.accepts_hosted_program(&g.servers[site.server].ice[previous])
    {
        let uid = g.servers[site.server].ice[previous].uid;
        g.rehost_on_ice(source, uid)?;
        return Ok(HostMovement::Moved);
    }
    Ok(HostMovement::Blocked)
}

fn programs(g: &Game, source: Uid, filter: Program) -> impl Iterator<Item = &Piece> {
    install::grip_sources(g, Some(GripInstall::ReinstallProgram))
        .filter(move |p| p.uid != source && filter.accepts(p.id) && install::eligible_free(g, p))
}

pub(super) fn offer_program(g: &mut Game, source: Uid, filter: Program) -> Result<()> {
    if programs(g, source, filter).next().is_none() {
        return Ok(());
    }
    g.offer_free_install(source);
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
                let id = g.piece(program).ok_or(INVALID)?.installation_id();
                return super::PaidMove::Rehost(id).pay(g, fee, *target);
            }
            g.rehost_on_ice(program, *target)?;
            finish(g)
        }
        (Pending::InstallOtherProgram { source, filter }, Choice::Pick(uid))
            if programs(g, source, filter).any(|p| p.uid == *uid) =>
        {
            install::granted(g, *uid, None, None)
        }
        _ => Err(INVALID),
    }
}
