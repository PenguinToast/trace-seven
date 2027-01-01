//! Set-aside groups belong to the originating effect. The physical cards
//! share a buffer with resolving events. Faceup groups are public.
use super::{After, Choice, INVALID, Pending, ask, finish, install};
use crate::{Action, Game, Kind, Piece, Result, Side::Runner, Uid, effects::Task};

impl Game {
    pub(crate) fn reserve_runner_card(&mut self, source: Uid, mut card: Piece) {
        card.host = None;
        self.runner_state.reserved.push((source, card.uid));
        self.runner.resolving.push(card);
    }

    pub(crate) fn reserve_origin(&self, uid: Uid) -> Option<Uid> {
        self.runner_state
            .reserved
            .iter()
            .find_map(|&(source, card)| (uid == card).then_some(source))
    }

    /// Total to return and total to remove. Partial picks stay set aside
    /// until the group commits, but an installed card has already left it.
    pub fn reserved_recycle_counts(&self, source: Uid, keep: u8) -> (u8, usize) {
        let count = self
            .runner_state
            .reserved
            .iter()
            .filter(|(host, _)| *host == source)
            .count();
        let returned = count.min(usize::from(keep));
        (returned as u8, count - returned)
    }
}

/// The public trail uses one entry per physical copy in stack order,
/// including repeated prints. Only the prefix actually set aside is public.
fn announce_faceup_stack(g: &mut Game, n: usize) {
    for index in 0..n {
        g.record_occurrence(crate::Occurrence::SetAside {
            side: Runner,
            ids: vec![g.runner.deck[index].id],
            batch: false,
        });
    }
}

/// Multiple simultaneous installs can reserve disjoint groups. Keep the
/// actual pieces in the public set-aside zone throughout install prompts.
pub(super) fn reserve(g: &mut Game, source: Uid, count: u8, discount: i16, keep: u8) -> Result<()> {
    let n = g.runner.deck.len().min(usize::from(count));
    announce_faceup_stack(g, n);
    for mut p in g.take_top(Runner, n) {
        p.faceup = true;
        g.reserve_runner_card(source, p);
    }
    g.offer_install_discount(source, discount);
    g.effects(
        Runner,
        source,
        &[crate::Effect::RunnerPile(
            trace7_cards::selection::RunnerPile::ReserveInstall { host: source, keep },
        )],
    )
}

/// A reveal is public even when no program can be installed. Keep the
/// examined cards out of the stack until the last install reaction ends.
pub(super) fn reserve_to_program(g: &mut Game, source: Uid, discount: i16) -> Result<()> {
    if g.runner.deck.is_empty() {
        return Ok(());
    }
    let n = g
        .runner
        .deck
        .iter()
        .position(|p| p.id.card().kind == Kind::Program)
        .map_or(g.runner.deck.len(), |i| i + 1);
    g.reveal_top(Runner, Runner, n);
    for mut p in g.take_top(Runner, n) {
        p.faceup = true;
        g.reserve_runner_card(source, p);
    }
    g.offer_install_discount(source, discount);
    g.effects(
        Runner,
        source,
        &[
            crate::Effect::RunnerPile(trace7_cards::selection::RunnerPile::ReserveProgram(source)),
            crate::Effect::Runner(trace7_cards::RunnerEffect::ReturnReserved),
        ],
    )
}

pub(super) fn return_reserved(g: &mut Game, source: Uid) -> Result<()> {
    g.runner_state.cancel_install();
    let cards: Vec<_> = g
        .runner_state
        .reserved
        .iter()
        .filter_map(|&(s, uid)| (s == source).then_some(uid))
        .collect();
    g.runner_state.reserved.retain(|&(s, _)| s != source);
    for uid in cards {
        if g.runner.resolving.iter().any(|p| p.uid == uid) {
            let card = g.take(uid)?;
            g.place_in_deck(card, false);
        }
    }
    g.shuffle(Runner);
    Ok(())
}

pub(crate) fn installable(g: &Game, p: &Piece) -> bool {
    let card = p.id.card();
    (card.kind == Kind::Program || (card.kind == Kind::Resource && card.has_subtype("virtual")))
        && install::eligible(g, p)
}

pub(crate) fn take_install(g: &mut Game, source: Uid, uid: Uid, keep: Option<u8>) -> Result<()> {
    if g.runner_state.return_to.is_some() {
        return Err(INVALID);
    }
    let slot = g
        .runner_state
        .reserved
        .iter()
        .position(|&pair| pair == (source, uid))
        .ok_or(INVALID)?;
    g.runner_state.reserved.remove(slot);
    let incoming = g.take(uid)?;
    if let Some(keep) = keep {
        g.effects(
            Runner,
            source,
            &[crate::Effect::RunnerPile(
                trace7_cards::selection::RunnerPile::ReserveRecycle { host: source, keep },
            )],
        )?;
    }
    super::reactions::set_return(g, (g.phase, g.side))?;
    // Reserved cards share a physical buffer with resolving events but
    // have already moved to the public set-aside zone.
    install::begin(g, incoming, crate::Location::Other)
}

pub(crate) fn recycle(g: &mut Game, source: Uid) -> Result<()> {
    let kept = std::mem::take(&mut g.selected);
    for &uid in &kept {
        let p = g.take(uid)?;
        g.return_for_shuffle(p);
    }
    g.shuffle(Runner);
    let removed = g
        .runner_state
        .reserved
        .iter()
        .filter_map(|&(s, uid)| (s == source && !kept.contains(&uid)).then_some(uid))
        .collect::<Vec<_>>();
    g.runner_state.reserved.retain(|&(s, _)| s != source);
    for uid in removed {
        let p = g.take(uid)?;
        g.place_removed(p, crate::Location::Aside, trace7_cards::Removal::Cleanup);
    }
    Ok(())
}

const TYPES: [Kind; 3] = [Kind::Hardware, Kind::Program, Kind::Resource];

fn eligible(g: &Game, kind: Kind) -> impl Iterator<Item = &Piece> {
    g.runner.resolving.iter().filter(move |p| {
        p.id.card().kind == kind
            && g.runner_state.held_install.contains(&p.uid)
            && install::eligible(g, p)
    })
}

pub(super) fn options(g: &Game, pending: &Pending, out: &mut Vec<Action>) {
    match pending {
        Pending::ChooseInstallType { .. } => {
            out.extend(super::type_choices(&TYPES));
        }
        Pending::ChooseSetAside { kind, .. } => {
            out.extend(eligible(g, *kind).map(|p| Action::Runner(Choice::Pick(p.uid))));
            out.push(Action::Runner(Choice::Pass));
        }
        _ => (),
    }
}

fn hold(g: &mut Game, source: Uid, mut count: u8, kind: Kind) -> Result<()> {
    if !g.runner_state.held_install.is_empty() || count == 0 {
        return Err(INVALID);
    }
    let mut end = 0;
    for card in &g.runner.deck {
        end += 1;
        count -= u8::from(card.id.card().kind == kind);
        if count == 0 {
            break;
        }
    }
    if end > 0 {
        g.disclose();
    }
    announce_faceup_stack(g, end);
    for mut p in g.take_top(Runner, end) {
        p.faceup = true;
        g.runner_state.held_install.push(p.uid);
        g.runner.resolving.push(p);
    }
    g.offer_free_install(source);
    if eligible(g, kind).next().is_none() {
        shuffle(g)?;
        return finish(g);
    }
    ask(g, Pending::ChooseSetAside { source, kind })
}

pub(super) fn shuffle(g: &mut Game) -> Result<()> {
    g.runner_state.cancel_install();
    for uid in std::mem::take(&mut g.runner_state.held_install) {
        if let Some(i) = g.runner.resolving.iter().position(|p| p.uid == uid) {
            let p = g.runner.resolving.remove(i);
            g.return_for_shuffle(p);
        }
    }
    g.shuffle(Runner);
    Ok(())
}

pub(super) fn resume(g: &mut Game, pending: Pending, choice: &Choice) -> Result<()> {
    match (pending, choice) {
        (Pending::ChooseInstallType { source, count }, Choice::Type(kind))
            if TYPES.contains(kind) =>
        {
            hold(g, source, count, *kind)
        }
        (Pending::ChooseSetAside { .. }, Choice::Pass) => {
            shuffle(g)?;
            finish(g)
        }
        (Pending::ChooseSetAside { kind, .. }, Choice::Pick(uid))
            if eligible(g, kind).any(|p| p.uid == *uid) =>
        {
            let p = g.take(*uid)?;
            g.queue.push(Task::RunnerAfter(After::ShuffleHeld));
            install::begin(g, p, crate::Location::Other)
        }
        _ => Err(INVALID),
    }
}
