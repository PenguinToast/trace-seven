//! Held Runner cards are outside the rig, stack and grip until released.
//! Preserve chosen order and identity when a decision is interrupted.
use super::{
    Action, Choice, Game, INVALID, Kind, Pending, Result, Runner, Uid, ask, finish, install,
    installable_hosted, interrupt,
};
use crate::effects::Task;

pub(super) fn host_copy(g: &mut Game, source: Uid) -> Result<()> {
    let id = g.piece(source).ok_or(INVALID)?.id;
    let uid = g
        .runner
        .hand
        .iter()
        .find(|p| p.id == id)
        .ok_or(INVALID)?
        .uid;
    let copy = g.take(uid)?;
    g.host_card(copy, source, true)
}

pub(super) fn offer_draw(g: &mut Game, source: Uid, limit: u8) -> Result<()> {
    if !g.runner.hand.is_empty()
        && g.rig.iter().any(|p| p.uid == source && p.faceup)
        && g.hosted.iter().filter(|p| p.host == Some(source)).count() < usize::from(limit)
    {
        interrupt(g, Pending::HoldFromGrip { source })?;
    }
    Ok(())
}

fn detach_held(g: &mut Game, host: Uid) -> Result<Vec<crate::Piece>> {
    // Set these aside first. Neither a host leaving play nor an effect
    // drawing or shuffling during the trash cost may act on these cards.
    let ids: Vec<_> = g
        .hosted
        .iter()
        .filter(|p| p.host == Some(host))
        .map(|p| p.uid)
        .collect();
    let mut held = Vec::with_capacity(ids.len());
    for uid in ids {
        let mut card = g.take(uid)?;
        card.host = None;
        card.faceup = false;
        held.push(card);
    }
    Ok(held)
}

pub(super) fn release(g: &mut Game, host: Uid) -> Result<()> {
    let held = detach_held(g, host)?;
    g.queue.push(Task::ShuffleHeld(held));
    g.trash_as_cost(host)
}

pub(super) fn reveal(g: &mut Game, source: Uid, count: u8) -> Result<()> {
    let mut candidates = Vec::new();
    g.reveal_top(crate::Side::Runner, crate::Side::Runner, usize::from(count));
    for card in g.runner.deck.iter().take(usize::from(count)) {
        if card.id.card().kind == Kind::Program {
            candidates.push(card.uid);
        }
    }
    if candidates.is_empty() || !g.rig.iter().any(|p| p.uid == source && p.faceup) {
        g.shuffle(Runner);
        return Ok(());
    }
    candidates.sort_by_key(|uid| g.piece(*uid).map(|p| p.id.name()));
    interrupt(
        g,
        Pending::HoldPrograms {
            source,
            candidates,
            picked: Vec::new(),
        },
    )
}

/// The last counter installs the completed card without paying its printed cost.
/// If legality has changed, the card goes to the heap instead.
pub(crate) fn complete_project(g: &mut Game, uid: Uid) -> Result<()> {
    if !g.piece(uid).is_some_and(|p| install::eligible_free(g, p)) {
        return g.trash(uid);
    }
    let mut p = g.take(uid)?;
    p.host = None;
    g.runner_state.free_install = true;
    g.runner_state.return_to = Some((g.phase, g.side));
    install::begin(g, p, crate::Location::Hosted)
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Grant {
    Equipment {
        connections: bool,
    },
    Required,
    Optional,
    /// Physical cards are held outside all piles until installation finishes.
    Detached(Vec<Uid>),
}

pub fn can_release(g: &Game, source: Uid, discount: i16) -> bool {
    g.hosted
        .iter()
        .any(|p| p.host == Some(source) && install::eligible_with(g, p, discount))
}

fn choices<'a>(
    g: &'a Game,
    source: Uid,
    grant: &'a Grant,
) -> impl Iterator<Item = &'a crate::Piece> {
    g.hosted.iter().filter(move |p| {
        let offered = match grant {
            Grant::Detached(ids) => p.host.is_none() && ids.contains(&p.uid),
            _ => p.host == Some(source) && p.faceup,
        };
        offered && install::eligible(g, p)
    })
}

pub(super) fn pay_host(g: &mut Game, source: Uid, discount: i16) -> Result<()> {
    let cards = detach_held(g, source)?;
    g.queue.push(Task::ChooseHeldInstall {
        source,
        discount,
        cards,
    });
    g.trash_as_cost(source)
}

pub(crate) fn released(
    g: &mut Game,
    source: Uid,
    discount: i16,
    cards: Vec<crate::Piece>,
) -> Result<()> {
    let ids = cards.iter().map(|p| p.uid).collect::<Vec<_>>();
    g.hosted.extend(cards);
    g.queue.push(Task::DiscardUninstalled(ids.clone()));
    g.runner_state.install_discount = discount;
    let grant = Grant::Detached(ids);
    if choices(g, source, &grant).next().is_some() {
        interrupt(g, Pending::InstallHeld { source, grant })
    } else {
        g.runner_state.install_discount = 0;
        Ok(())
    }
}

fn start_chosen(g: &mut Game, mut card: crate::Piece) -> Result<()> {
    card.faceup = true;
    card.host = None;
    install::begin(g, card, crate::Location::Hosted)
}

fn connection_discount(g: &Game, host: &crate::Piece) -> i16 {
    if g.active != Runner || host.used == Some(g.serial) {
        return 0;
    }
    g.rig
        .iter()
        .filter(|p| p.faceup && p.id.card().unique && p.id.card().has_subtype("connection"))
        .count() as i16
}

pub fn equipment<'a>(
    g: &'a Game,
    host: &crate::Piece,
    connections: bool,
    activation: i16,
) -> impl Iterator<Item = (&'a crate::Piece, i16)> + Clone {
    let discount = if connections {
        connection_discount(g, host)
    } else {
        0
    };
    let source = host.uid;
    g.hosted.iter().filter_map(move |p| {
        if p.host != Some(source) || !p.faceup {
            return None;
        }
        let reserve = crate::pay::shared_install_cost(g, source, p.id, activation);
        if !install::eligible_with(g, p, discount - reserve) {
            return None;
        }
        Some((
            p,
            (install::cost(g, p) - discount).max(install::extra_cost(g, p)),
        ))
    })
}

pub(super) fn offer_equipment(g: &mut Game, source: Uid, connections: bool) -> Result<()> {
    let host = g.piece(source).ok_or(INVALID)?;
    let discount = if connections {
        connection_discount(g, host)
    } else {
        0
    };
    if equipment(g, host, connections, 0).next().is_none() {
        return Ok(());
    }
    g.runner_state.install_discount = discount;
    interrupt(
        g,
        Pending::InstallHeld {
            source,
            grant: Grant::Equipment { connections },
        },
    )
}

pub(super) fn offer_install(
    g: &mut Game,
    source: Uid,
    discount: i16,
    optional: bool,
) -> Result<()> {
    g.runner_state.install_discount = discount;
    if installable_hosted(g, source).next().is_some() {
        interrupt(
            g,
            Pending::InstallHeld {
                source,
                grant: if optional {
                    Grant::Optional
                } else {
                    Grant::Required
                },
            },
        )?;
    } else {
        g.runner_state.install_discount = 0;
    }
    Ok(())
}

pub(super) fn options(g: &Game, pending: &Pending, out: &mut Vec<Action>) {
    let pick = |uid| Action::Runner(Choice::Pick(uid));
    match pending {
        Pending::HoldFromGrip { .. } => {
            out.extend(g.runner.hand.iter().map(|p| pick(p.uid)));
            out.push(Action::Runner(Choice::Pass));
        }
        Pending::HoldPrograms {
            candidates, picked, ..
        } => {
            out.extend(
                candidates
                    .iter()
                    .filter(|p| !picked.contains(p))
                    .map(|p| pick(*p)),
            );
            out.push(Action::Runner(Choice::Pass));
        }
        Pending::InstallHeld { source, grant } => {
            out.extend(choices(g, *source, grant).map(|p| pick(p.uid)));
            if matches!(grant, Grant::Optional) {
                out.push(Action::Runner(Choice::Pass));
            }
        }
        _ => unreachable!(),
    }
}

pub(super) fn resume(g: &mut Game, pending: Pending, choice: &Choice) -> Result<()> {
    match (pending, choice) {
        (Pending::HoldFromGrip { source }, Choice::Pick(uid)) => {
            g.host_hidden(source, *uid)?;
            finish(g)?;
            g.draw(Runner, 1)
        }
        (Pending::HoldFromGrip { .. }, Choice::Pass) => finish(g),
        (
            Pending::HoldPrograms {
                source,
                candidates,
                mut picked,
            },
            reply,
        ) => {
            match reply {
                Choice::Pick(uid) if candidates.contains(uid) && !picked.contains(uid) => {
                    picked.push(*uid);
                    if picked.len() < candidates.len() {
                        return ask(
                            g,
                            Pending::HoldPrograms {
                                source,
                                candidates,
                                picked,
                            },
                        );
                    }
                }
                Choice::Pass => {}
                _ => return Err(INVALID),
            }
            for uid in picked {
                let card = g.take(uid)?;
                g.host_card(card, source, true)?;
            }
            g.shuffle(Runner);
            finish(g)
        }
        (
            Pending::InstallHeld {
                grant: Grant::Optional,
                ..
            },
            Choice::Pass,
        ) => {
            g.runner_state.install_discount = 0;
            finish(g)
        }
        (Pending::InstallHeld { source, grant }, Choice::Pick(uid))
            if choices(g, source, &grant).any(|p| p.uid == *uid) =>
        {
            let card = g.take(*uid)?;
            if matches!(grant, Grant::Equipment { connections: true }) {
                let serial = g.serial;
                g.piece_mut(source).ok_or(INVALID)?.used = Some(serial);
            }
            start_chosen(g, card)
        }
        _ => Err(INVALID),
    }
}
