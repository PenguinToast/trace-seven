//! A type declaration does not inspect the hidden zone. Bind copies only
//! after the player commits, and keep unrevealed choices out of the menu.
use super::*;
use crate::corp_extra::orders::Choice::Amount;
use cards::selection::{
    GripMatch,
    Inspection::{self, *},
};

const INVALID: &str = "Invalid inspection choice";

pub(crate) fn types(g: &Game, step: Inspection) -> &'static [Kind] {
    use Kind::*;
    const ALL: [Kind; 10] = [
        Event, Hardware, Program, Resource, Agenda, Asset, Ice, Operation, Upgrade, Identity,
    ];
    if matches!(step, Name(GripMatch::Gain(_))) {
        const HISTORICAL: [Kind; 10] = [
            Event, Resource, Program, Hardware, Asset, Ice, Operation, Upgrade, Agenda, Identity,
        ];
        return if g.pool_version < 6 {
            &HISTORICAL[..4]
        } else {
            &HISTORICAL
        };
    }
    if g.pool_version < 6 {
        &ALL[..4]
    } else if matches!(step, NameInstalled { .. }) {
        &[Event, Hardware, Program, Resource, Identity]
    } else {
        &ALL
    }
}

pub(crate) fn eligible(g: &Game, kind: Kind) -> impl Iterator<Item = &Piece> {
    g.rig.iter().filter(move |p| {
        p.faceup && p.id.card().kind == kind && !p.id.card().has_subtype("icebreaker")
    })
}

pub(super) fn trash_named(g: &mut Game, print: PrintId) -> Result<()> {
    g.reveal_grip_by_corp();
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

pub(super) fn trashable(g: &Game) -> impl Iterator<Item = &Piece> {
    g.runner
        .hand
        .iter()
        .filter(|p| matches!(p.id.card().kind, Kind::Event | Kind::Resource))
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
        Name(_) | NameInstalled { .. } => out.extend((0..types(g, step).len() as i16).map(amounts)),
        AdvanceThenName { .. } => {
            out.extend(g.corp_targets().filter(|p| g.advanceable(p)).map(pick))
        }
        PayForAdvancement(max) => out.extend((0..=max).map(amounts)),
        PlacePaid(_) => out.extend(g.corp_targets().chain(&g.rig).map(pick)),
        ShuffleGrip { kind, .. } => out.extend(grip(g, kind).map(pick)),
        ShuffleHq(_) => out.extend(
            g.corp
                .hand
                .iter()
                .filter(|p| !g.selected.contains(&p.uid))
                .map(pick),
        ),
        Save { kind, .. } => out.extend(
            eligible(g, kind)
                .filter(|p| !g.selected.contains(&p.uid))
                .map(pick),
        ),
        TrashGrip(_) => out.extend(
            trashable(g)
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
        let mut card = g.take(uid)?;
        card.faceup = false;
        g.player_mut(side).deck.insert(0, card);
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
            g.reveal_grip_by_corp();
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
        (Name(_) | NameInstalled { .. }, Action::CorpChoice(Amount(i))) => {
            let kind = *types(g, step).get(i as usize).ok_or(INVALID)?;
            if let NameInstalled { price } = step {
                return begin(g, source, Save { kind, price });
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
        (PlacePaid(n), Action::Select(uid)) => {
            g.pay(Corp, n)?;
            g.place_advancement(uid, n)
        }
        (Save { price, .. }, Action::Select(uid)) => {
            pay::demand(g, price)?;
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
    g.reveal_grip_by_corp();
    let cards: Vec<_> = g
        .runner
        .hand
        .extract_if(.., |p| i32::from(p.id.card().cost.unwrap_or(0)) <= limit)
        .collect();
    let start = g.runner.discard.len();
    for mut p in cards {
        g.record_occurrence(Occurrence::Trash {
            from: crate::Location::Hand,
            card: Source::from(&p),
            by: Corp,
        });
        p.faceup = true;
        g.runner.discard.push(p);
    }
    if g.runner.discard.len() > start {
        runner::trashed(g, start)?;
    }
    Ok(())
}
