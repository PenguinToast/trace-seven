//! A shuffle or bottom placement is not a draw. Keep the original pile
//! intact while choosing, and rotate handles only when moving the cards.
use super::*;
use cards::selection::RunnerPile::{self, *};

fn available(g: &Game, rule: RunnerPile) -> impl Iterator<Item = &Piece> {
    let pile = if matches!(rule, Look(_)) {
        &g.runner.deck
    } else {
        &g.runner.discard
    };
    let limit = if let Look(n) = rule {
        usize::from(n)
    } else {
        pile.len()
    };
    pile.iter().take(limit).filter(move |p| match rule {
        Look(_) | RecoverOne => true,
        BottomProgram => p.id.card().kind == Kind::Program,
        RecycleDifferent(_) => !g.selected.iter().any(|&uid| {
            g.piece(uid)
                .is_some_and(|q| q.id.card().title == p.id.card().title)
        }),
    })
}

pub(super) fn remaining(g: &Game, rule: RunnerPile) -> Option<usize> {
    let RecycleDifferent(max) = rule else {
        return None;
    };
    let n = usize::from(max).checked_sub(g.selected.len())?;
    let mut titles: Vec<&str> = Vec::new();
    if n == 0 {
        return Some(0);
    };
    for p in available(g, rule) {
        if !titles.contains(&p.id.card().title.as_str()) {
            titles.push(p.id.card().title.as_str());
            if titles.len() == n {
                break;
            }
        }
    }
    Some(titles.len())
}

pub(super) fn options(g: &Game, rule: RunnerPile, out: &mut Vec<Action>) {
    out.extend(available(g, rule).map(|p| Action::Select(p.uid)));
    if rule != RecoverOne {
        out.push(Action::Answer(false));
    }
}

pub(super) fn begin(g: &mut Game, source: Uid, rule: RunnerPile) -> Result<()> {
    if available(g, rule).next().is_some() && remaining(g, rule) != Some(0) {
        g.ask(Runner, Runner, source, Effect::RunnerPile(rule))
    } else if matches!(rule, RecycleDifferent(_)) {
        recycle(g, source)
    } else {
        Ok(())
    }
}

fn recycle(g: &mut Game, source: Uid) -> Result<()> {
    let mut titles: Vec<&str> = Vec::new();
    for uid in std::mem::take(&mut g.selected) {
        let mut p = g.take(uid)?;
        if titles.contains(&p.id.card().title.as_str()) {
            return Err("Choose one copy per title");
        }
        titles.push(p.id.card().title.as_str());
        p.faceup = false;
        g.rotate(&mut p);
        g.runner.deck.push(p);
    }
    g.shuffle(Runner);
    let event = g.take(source)?;
    g.runner.removed.push(event);
    Ok(())
}

pub(super) fn resolve(g: &mut Game, source: Uid, rule: RunnerPile, action: Action) -> Result<()> {
    match (rule, action) {
        (RecycleDifferent(_), Action::Answer(false)) => recycle(g, source),
        (_, Action::Answer(false)) if rule != RecoverOne => Ok(()),
        (_, Action::Select(uid)) if available(g, rule).any(|p| p.uid == uid) => {
            if matches!(rule, RecycleDifferent(_)) {
                g.selected.push(uid);
                return begin(g, source, rule);
            }
            let mut p = g.take(uid)?;
            p.faceup = false;
            g.rotate(&mut p);
            if rule == RecoverOne {
                g.runner.hand.push(p);
            } else {
                g.runner.deck.push(p);
            }
            Ok(())
        }
        _ => Err("Invalid selection"),
    }
}

pub(super) fn reveal_top(g: &mut Game, uid: Uid) -> Result<crate::PrintId> {
    let mut p = g.take(uid)?;
    let id = p.id;
    g.revealed.push(id);
    g.rotate(&mut p);
    g.runner.hand.push(p);
    Ok(id)
}

pub(super) fn reveal_run(g: &mut Game, source: Uid) -> Result<()> {
    let mut spec = cards::Run::ANY;
    if let Some(uid) = g.runner.deck.first().map(|p| p.uid) {
        spec.credits = reveal_top(g, uid)?.card().cost.unwrap_or(0);
        g.piece_mut(source).ok_or("Missing run event")?.credits = spec.credits;
    }
    runner::choose_run(g, source, spec)
}
