//! Runner selections returning physical cards to the grip. Only expose
//! sorted copies when looking at the stack, never their positions.
use super::*;
use cards::selection::ToGrip::{self, *};

fn candidates(g: &Game, rule: ToGrip) -> impl Iterator<Item = &Piece> {
    let cards = match rule {
        Heap { .. } => &g.runner.discard,
        Installed { .. } => &g.rig,
        Top { .. } | Breaker => &g.runner.deck,
    };
    let limit = if matches!(rule, Heap { .. }) && g.heap_locked() {
        0
    } else if let Top { count, .. } = rule {
        usize::from(count)
    } else {
        cards.len()
    };
    cards.iter().take(limit).filter(move |p| {
        !g.selected.contains(&p.uid)
            && match rule {
                Heap {
                    first_virus: Some(first),
                } => p.uid != first && p.id.card().has_subtype("virus"),
                Installed { .. } => {
                    p.faceup && matches!(p.id.card().kind, Kind::Program | Kind::Hardware)
                }
                Breaker => {
                    p.id.card().kind == Kind::Program && p.id.card().has_subtype("icebreaker")
                }
                Top { .. } | Heap { first_virus: None } => true,
            }
    })
}

pub(super) fn remaining(g: &Game, rule: ToGrip) -> Option<usize> {
    let (max, _) = rule.group()?;
    let left = max.checked_sub(g.selected.len())?;
    Some(candidates(g, rule).take(left).count())
}

pub(super) fn options(g: &Game, rule: ToGrip, out: &mut Vec<Action>) {
    let mut cards: Vec<_> = candidates(g, rule).collect();
    if matches!(rule, Top { .. } | Breaker) {
        cards.sort_by_key(|p| p.id.name());
    }
    out.extend(cards.into_iter().map(|p| Action::Select(p.uid)));
    if rule.optional() {
        out.push(Action::Answer(false));
    }
}

pub(super) fn begin(g: &mut Game, source: Uid, rule: ToGrip) -> Result<()> {
    if let Top { count, .. } = rule
        && g.selected.is_empty()
    {
        g.look_at_top(Runner, Runner, usize::from(count), true);
    }
    if candidates(g, rule).next().is_some() {
        g.ask(Runner, Runner, source, Effect::ToGrip(rule))
    } else {
        // "No cards" is still a completed search or recovery.
        finish(g, source, rule)
    }
}

pub(super) fn resolve(g: &mut Game, source: Uid, rule: ToGrip, action: Action) -> Result<()> {
    let selected = match action {
        Action::Select(uid) if candidates(g, rule).any(|p| p.uid == uid) => uid,
        Action::Answer(false) if rule.optional() => return finish(g, source, rule),
        _ => return Err("Invalid card for the grip"),
    };
    if rule == (Heap { first_virus: None })
        && g.piece(selected)
            .is_some_and(|p| p.id.card().has_subtype("virus"))
    {
        return begin(
            g,
            source,
            Heap {
                first_virus: Some(selected),
            },
        );
    }
    g.selected.push(selected);
    if remaining(g, rule).is_some_and(|n| n > 0) {
        return begin(g, source, rule);
    }
    finish(g, source, rule)
}

fn finish(g: &mut Game, source: Uid, rule: ToGrip) -> Result<()> {
    if matches!(rule, Installed { .. }) {
        return g.return_selected(Runner, source);
    }
    if let Heap {
        first_virus: Some(first),
    } = rule
    {
        if !g
            .runner
            .discard
            .iter()
            .any(|p| p.uid == first && p.id.card().has_subtype("virus"))
        {
            return Err("Missing first virus");
        }
        let p = g.take(first)?;
        g.give_to_hand(p, crate::Location::Discard);
    }
    let chosen = std::mem::take(&mut g.selected);
    if rule == Breaker {
        let found = chosen.first().map(|&uid| g.take(uid)).transpose()?;
        if let Some(p) = &found {
            g.reveal_group(Runner, vec![p.id], Some(crate::Location::Deck), true);
        }
        g.shuffle(Runner);
        if let Some(p) = found {
            g.give_to_hand(p, crate::Location::Deck);
        }
    } else {
        for uid in chosen {
            let p = g.take(uid)?;
            let from = if matches!(rule, Top { .. }) {
                crate::Location::Deck
            } else {
                crate::Location::Discard
            };
            g.give_to_hand(p, from);
        }
        if matches!(rule, Top { .. }) {
            g.shuffle(Runner);
        }
    }
    Ok(())
}

impl Game {
    /// The selected child must leave before any of its hosts. Defer each
    /// uninstall so triggered effects can resolve before the next one.
    pub(crate) fn return_selected(&mut self, owner: Side, source: Uid) -> Result<()> {
        let mut picked = std::mem::take(&mut self.selected);
        if let [host, child] = picked.as_slice() {
            let mut current = *child;
            for _ in 0..self.rig.len() {
                let Some(parent) = self.piece(current).and_then(|p| p.host) else {
                    break;
                };
                if parent == *host {
                    picked.swap(0, 1);
                    break;
                }
                current = parent;
            }
        }
        for (index, uid) in picked.into_iter().rev().enumerate() {
            // An earlier uninstall may reduce MU. Resolve that obligation
            // after its reactions and before moving the next selected copy.
            if index != 0 {
                self.queue
                    .push(Task::RunnerAfter(runner::After::CheckMemory));
            }
            self.enqueue(owner, source, None, &[Effect::ReturnInstalled(uid)]);
        }
        Ok(())
    }
}
