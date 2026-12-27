//! Public declarations that constrain an installed copy. Resolving the
//! original action again would repeat its payment or printed effect.
use super::*;
use crate::Side::Corp;
use crate::{ScoreScope, Source};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Rule {
    CannotScore(ScoreScope),
    BlankThroughCorp { next: bool },
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

/// A visible physical slot. Storage offers and their quoted prices do not
/// represent additional copies. Only the sleeve is known for a hidden card.
pub struct Attachment<'a> {
    pub host: &'a str,
    host_print: Option<PrintId>,
    pub card: &'a Card,
    pub installed: bool,
}

impl Attachment<'_> {
    /// Constrain a hypothetical assignment using the public host and its
    /// printed storage rule. A hidden back itself never supplies a print.
    pub fn can_store(&self, id: PrintId) -> bool {
        if self.installed
            || self.card.hosted_condition.is_some()
            || self.card.hosted_side != Some(id.card().side)
            || self.card.id.is_some_and(|known| known != id)
        {
            return false;
        }
        let Some(orientation) = self.card.orientation else {
            return false;
        };
        let Some(host) = self.host_print else {
            return true;
        };
        crate::definition(host)
            .and_then(|rule| rule.storage)
            .is_none_or(|rule| rule.permits(host, id, orientation == Orientation::Faceup))
    }
}

impl Observation {
    /// Shared inventory for counting public copies, proposing hidden ones
    /// and binding the resulting game. Preserve the order on each host.
    pub fn attachments(&self) -> impl Iterator<Item = Attachment<'_>> {
        let identities = [&self.corp, &self.runner].into_iter().flat_map(|player| {
            player.identity_held.iter().map(move |card| Attachment {
                host: &player.identity_handle,
                host_print: player.identity,
                card,
                installed: false,
            })
        });
        let hosts = self
            .rig
            .iter()
            .chain(
                self.servers
                    .iter()
                    .flat_map(|s| s.ice.iter().chain(&s.root)),
            )
            .chain(&self.corp.scored)
            .chain(&self.runner.scored);
        identities.chain(hosts.flat_map(|host| {
            host.hosted
                .iter()
                .map(move |card| Attachment {
                    host: &host.uid,
                    host_print: host.id,
                    card,
                    installed: card.hosted_condition.is_none(),
                })
                .chain(host.held.iter().map(move |card| Attachment {
                    host: &host.uid,
                    host_print: host.id,
                    card,
                    installed: false,
                }))
        }))
    }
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
    /// One sampled print for each unrecognized held card, addressed by
    /// the observing seat's handle. Visible cards need no assignment.
    pub held: BTreeMap<String, PrintId>,
    /// Includes a sampled identity for every facedown Runner installation.
    /// These are hypotheses and must be masked again in the Corp view.
    pub rig: Vec<PrintId>,
    pub hands: [Vec<PrintId>; 2],
    pub decks: [Vec<PrintId>; 2],
    pub discard: [Vec<PrintId>; 2],
    pub removed: [Vec<PrintId>; 2],
    pub servers: Vec<Site>,
}
