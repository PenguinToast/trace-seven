//! Public declarations that constrain an installed copy. Resolving the
//! original action again would repeat its payment or printed effect.
use super::*;
use crate::Side::Corp;
use crate::{ScoreScope, Source};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rule {
    CannotScore(ScoreScope),
    BlankThroughCorp { next: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restriction {
    pub source: String,
    pub print: PrintId,
    pub target: Option<String>,
    pub rule: Rule,
}

pub(super) fn restrictions(g: &Game) -> Vec<Restriction> {
    let locks = g
        .declared_score_locks()
        .map(|(lock, source, card)| Restriction {
            source: g.public_handle(source.handle),
            print: source.print,
            target: card.map(|p| g.handle(p)),
            rule: Rule::CannotScore(lock.scope),
        });
    let blanks = g
        .declared_suppressions()
        .map(|(source, card, through, _)| Restriction {
            source: g.public_handle(source.handle),
            print: source.print,
            target: Some(g.handle(card)),
            rule: Rule::BlankThroughCorp {
                next: through != g.serial,
            },
        });
    locks.chain(blanks).collect()
}

/// Handles in the seat's input resolve only within this freshly issued deal.
pub type Addresses = BTreeMap<String, String>;

pub(crate) fn restore(
    g: &mut Game,
    v: &Observation,
    copies: &BTreeMap<String, Source>,
) -> Option<()> {
    for r in &v.restrictions {
        let source = *copies.get(&r.source).filter(|p| p.print == r.print)?;
        let target = match &r.target {
            None => None,
            Some(h) => Some(copies.get(h)?.uid),
        };
        match r.rule {
            Rule::CannotScore(scope) => {
                if let Some(uid) = target
                    && !g
                        .installed()
                        .any(|p| p.uid == uid && p.id.card().side == Corp)
                {
                    return None;
                }
                g.score_locks.push(crate::ScoreLock {
                    target,
                    declaration: Some(source),
                    scope,
                });
            }
            Rule::BlankThroughCorp { next } => {
                let uid = target?;
                if (!next && g.active != Corp)
                    || !g
                        .rig
                        .iter()
                        .any(|p| p.uid == uid && p.id.card().kind == crate::Kind::Resource)
                {
                    return None;
                }
                let through = g.serial
                    + if !next {
                        0
                    } else if g.active == Corp {
                        2
                    } else {
                        1
                    };
                g.runner_state.temporary_blanks.push((
                    source,
                    uid,
                    through,
                    g.turn + u32::from(next),
                ));
            }
        }
    }
    Some(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub id: String,
    pub ice: Vec<PrintId>,
    pub root: Vec<PrintId>,
}

/// Hidden assignments. This has no engine state, entropy or live addresses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deal {
    /// Includes a sampled identity for every facedown Runner installation.
    /// These are hypotheses and must be masked again in the Corp view.
    pub rig: Vec<PrintId>,
    pub hands: [Vec<PrintId>; 2],
    pub decks: [Vec<PrintId>; 2],
    pub discard: [Vec<PrintId>; 2],
    pub removed: [Vec<PrintId>; 2],
    pub servers: Vec<Site>,
}
