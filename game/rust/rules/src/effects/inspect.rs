//! A type declaration does not inspect the hidden zone. Bind copies only
//! after the player commits, and keep unrevealed choices out of the menu.
use super::*;
use crate::corp_extra::orders::Choice::{Amount, Type};
use cards::selection::{
    GripMatch,
    Inspection::{self, *},
};

const INVALID: &str = "Invalid inspection choice";

#[cfg(test)]
mod tests;

/// The chooser sees which printing to select, never the opponent's
/// hand handle. The private Action::Select retains the exact copy.
pub struct HandPick {
    pub id: PrintId,
    pub kind: crate::terms::OfferKind,
    pub purpose: Option<crate::terms::PickPurpose>,
    pub by_title: bool,
    pub verb: Option<&'static str>,
}

fn hand_targets(g: &Game, step: Inspection) -> impl Iterator<Item = (&Piece, HandPick)> {
    g.player(g.side.other()).hand.iter().filter_map(move |p| {
        if g.selected.contains(&p.uid) {
            return None;
        }
        let mut pick = HandPick {
            id: p.id,
            kind: crate::terms::OfferKind::Select,
            purpose: None,
            by_title: false,
            verb: None,
        };
        match (g.side, step) {
            (Corp, TrashNamed(kind)) if p.id.card().kind == kind => {
                pick.purpose = Some(crate::terms::PickPurpose::Trash);
                pick.by_title = true;
            }
            (Corp, ShuffleGrip { kind, .. }) if p.id.card().kind == kind => {
                pick.kind = crate::terms::OfferKind::Choice;
                pick.by_title = true;
            }
            (Corp, TrashGrip(_)) if can_trash(p) => {
                pick.purpose = Some(crate::terms::PickPurpose::Trash);
                pick.verb = Some("Trash");
            }
            (Runner, ShuffleHq(_)) => pick.verb = Some("Shuffle"),
            _ => return None,
        }
        Some((p, pick))
    })
}

pub fn hand_pick(g: &Game, step: Inspection, uid: Uid) -> Option<HandPick> {
    hand_targets(g, step)
        .find(|(p, _)| p.uid == uid)
        .map(|(_, pick)| pick)
}

pub fn eligible(g: &Game, kind: Kind) -> impl Iterator<Item = &Piece> {
    g.rig.iter().filter(move |p| {
        p.faceup && p.id.card().kind == kind && !p.id.card().has_subtype("icebreaker")
    })
}

pub(super) fn trash_named(g: &mut Game, print: PrintId) -> Result<()> {
    g.reveal_grip(Runner, false);
    let copies: Vec<_> = g
        .runner
        .hand
        .iter()
        .filter(|p| p.id == print)
        .map(|p| p.uid)
        .collect();
    for uid in copies {
        g.trash_by(Runner, uid)?;
    }
    Ok(())
}

fn can_trash(p: &Piece) -> bool {
    matches!(p.id.card().kind, Kind::Event | Kind::Resource)
}

pub(super) fn trashable(g: &Game) -> impl Iterator<Item = &Piece> {
    g.runner.hand.iter().filter(|p| can_trash(p))
}

fn grip(g: &Game, kind: Kind) -> impl Iterator<Item = &Piece> {
    g.runner
        .hand
        .iter()
        .filter(move |p| p.id.card().kind == kind && !g.selected.contains(&p.uid))
}

pub(super) fn options(g: &Game, step: Inspection, out: &mut Vec<Action>) {
    let amounts = |n| Action::CorpChoice(Amount(n));
    let pick = |p: &Piece| Action::Select(p.uid);
    match step {
        Name(_) | NameInstalled { .. } => out.extend(
            step.types()
                .iter()
                .map(|&kind| Action::CorpChoice(Type(kind))),
        ),
        AdvanceThenName { .. } => {
            out.extend(g.corp_targets().filter(|p| g.advanceable(p)).map(pick))
        }
        PayForAdvancement(max) => out.extend((0..=max).map(amounts)),
        PlacePaid(_) => out.extend(g.installed_targets().map(pick)),
        TrashNamed(_) | ShuffleGrip { .. } | ShuffleHq(_) | TrashGrip(_) => {
            out.extend(crate::visibility::hand_choices(
                hand_targets(g, step).map(|(p, _)| p),
            ));
        }
        Save { kind, .. } => out.extend(
            eligible(g, kind)
                .filter(|p| !g.selected.contains(&p.uid))
                .map(pick),
        ),
        RevealGripToTrash(_) | RevealHq(_) => return,
    }
    if matches!(
        step,
        ShuffleGrip { .. } | ShuffleHq(_) | Save { .. } | TrashGrip(_)
    ) {
        out.push(Action::Answer(false));
    }
}

fn shuffle(g: &mut Game, side: Side) -> Result<()> {
    let picked = std::mem::take(&mut g.selected);
    if picked.is_empty() && side == Runner {
        return Ok(());
    }
    for uid in picked {
        let card = g.take(uid)?;
        g.place_from_hand(card, false);
    }
    g.shuffle(side);
    Ok(())
}

/// Trash the entire unprotected group before resolving any individual
/// trash reactions. The next printed instruction remains on the queue.
fn trash(g: &mut Game, kind: Kind) -> Result<()> {
    let remaining: Vec<_> = eligible(g, kind)
        .filter(|p| !g.selected.contains(&p.uid))
        .map(|p| p.uid)
        .collect();
    g.selected.clear();
    for uid in remaining {
        if g.rig.iter().any(|p| p.uid == uid) {
            g.trash_by(Corp, uid)?;
        }
    }
    Ok(())
}

pub(super) fn begin(g: &mut Game, source: Uid, step: Inspection) -> Result<()> {
    match step {
        AdvanceThenName { .. } if !g.corp_targets().any(|p| g.advanceable(p)) => Ok(()),
        PlacePaid(_) if g.installed().next().is_none() => Ok(()),
        PayForAdvancement(0) => Ok(()),
        RevealGripToTrash(limit) => {
            g.reveal_grip(Runner, false);
            begin(g, source, TrashGrip(limit))
        }
        TrashGrip(n) if g.selected.len() >= usize::from(n).min(trashable(g).count()) => {
            trash_grip(g)
        }
        RevealHq(n) => {
            g.reveal_hq();
            begin(g, source, ShuffleHq(n))
        }
        ShuffleHq(n) => {
            if g.selected.len() >= usize::from(n).min(g.corp.hand.len()) {
                return shuffle(g, Corp);
            }
            g.ask(Runner, Runner, source, Effect::Inspect(step))
        }
        ShuffleGrip { kind, max }
            if g.selected.len() >= usize::from(max) || grip(g, kind).next().is_none() =>
        {
            shuffle(g, Runner)
        }
        Save { kind, price } => {
            if pay::ordinary(g) < price || eligible(g, kind).count() == g.selected.len() {
                return trash(g, kind);
            }
            g.ask(Runner, Corp, source, Effect::Inspect(step))
        }
        _ => g.ask(Corp, Corp, source, Effect::Inspect(step)),
    }
}

fn trash_grip(g: &mut Game) -> Result<()> {
    for uid in std::mem::take(&mut g.selected) {
        g.trash_by(Corp, uid)?;
    }
    Ok(())
}

pub(super) fn resume(g: &mut Game, source: Uid, step: Inspection, action: Action) -> Result<()> {
    match (step, action) {
        (AdvanceThenName { amount, next }, Action::Select(uid)) => {
            g.place_advancement(uid, amount.into())?;
            begin(g, source, Name(next))
        }
        (TrashNamed(_), Action::Select(uid)) => g.trash_by(Corp, uid),
        (Name(_) | NameInstalled { .. }, Action::CorpChoice(Type(kind)))
            if step.types().contains(&kind) =>
        {
            if let NameInstalled { price } = step {
                return begin(g, source, Save { kind, price });
            }
            if matches!(step, Name(GripMatch::InspectToTrash)) {
                g.record_reminder(crate::Occurrence::NamedType(kind));
                g.inspect_hand(Corp, Runner);
                return if grip(g, kind).next().is_some() {
                    begin(g, source, TrashNamed(kind))
                } else {
                    Ok(())
                };
            }
            g.reveal_grip_by_corp();
            match step {
                Name(GripMatch::BuyAdvancements) => {
                    let count = grip(g, kind).count().min(g.corp.credits as usize);
                    begin(g, source, PayForAdvancement(count as i16))
                }
                Name(GripMatch::Gain(per_card)) => {
                    let n = i16::try_from(grip(g, kind).count()).map_err(|_| INVALID)?;
                    g.card_gain(source, Corp, n.checked_mul(per_card).ok_or(INVALID)?)
                }
                Name(GripMatch::Shuffle(max)) => begin(g, source, ShuffleGrip { kind, max }),
                _ => Err(INVALID),
            }
        }
        (PayForAdvancement(_), Action::CorpChoice(Amount(0))) => Ok(()),
        (PayForAdvancement(_), Action::CorpChoice(Amount(n))) => begin(g, source, PlacePaid(n)),
        (PlacePaid(n), Action::Select(uid)) => g.pay_for_placement(uid, n, n),
        (Save { kind, price }, Action::Select(uid)) => {
            let target = eligible(g, kind)
                .find(|p| p.uid == uid && !g.selected.contains(&uid))
                .map(crate::Source::from)
                .ok_or(INVALID)?;
            pay::demand_for(g, price, crate::PaymentReason::Save(target))?;
            g.selected.push(uid);
            begin(g, source, step)
        }
        (Save { kind, .. }, Action::Answer(false)) => trash(g, kind),
        (TrashGrip(_), Action::Answer(false)) => trash_grip(g),
        (TrashGrip(_) | ShuffleGrip { .. } | ShuffleHq(_), Action::Select(uid)) => {
            g.selected.push(uid);
            begin(g, source, step)
        }
        (ShuffleHq(_), Action::Answer(false)) => shuffle(g, Corp),
        (ShuffleGrip { .. }, Action::Answer(false)) => shuffle(g, Runner),
        _ => Err(INVALID),
    }
}

pub(super) fn trash_up_to_cost(g: &mut Game, limit: i32) -> Result<()> {
    g.reveal_grip(Runner, false);
    let cards: Vec<_> = g
        .runner
        .hand
        .extract_if(.., |p| i32::from(p.id.card().cost.unwrap_or(0)) <= limit)
        .collect();
    if !cards.is_empty() {
        g.trash_from_grip(cards, Corp)?;
    }
    Ok(())
}
