//! Public declarations that constrain an installed copy. Resolving the
//! original action again would repeat its payment or printed effect.
use super::*;
use crate::Side::Corp;
use crate::{ScoreScope, Source};
use std::collections::BTreeMap;
mod turn;
pub use turn::Continuation;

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

impl Observation {
    /// Compare the complete public occupants, their turn windows and both
    /// seats' visible balances after translating the known physical slots.
    /// No labels, history events or guessed identities enter this comparison.
    pub fn same_deal(&self, sampled: &Self, copies: &Addresses) -> bool {
        let Some(progress) = self.continuation.as_ref().and_then(|c| c.in_deal(copies)) else {
            return false;
        };
        if (self.active, self.phase, self.side, self.turn, self.window)
            != (
                sampled.active,
                sampled.phase,
                sampled.side,
                sampled.turn,
                sampled.window,
            )
            || self.pool != sampled.pool
            || sampled.continuation.as_deref() != Some(&progress)
            || self.central_runs != sampled.central_runs
            || self.damage_attempts != sampled.damage_attempts
            || self.active_lockdown != sampled.active_lockdown
            || self.restrictions.len() != sampled.restrictions.len()
            || self.servers.len() != sampled.servers.len()
        {
            return false;
        }
        for (a, b) in self.restrictions.iter().zip(&sampled.restrictions) {
            if a.rule != b.rule
                || a.print != b.print
                || copies.get(&a.source) != Some(&b.source)
                || !match (&a.target, &b.target) {
                    (None, None) => true,
                    (Some(id), Some(other)) => copies.get(id) == Some(other),
                    _ => false,
                }
            {
                return false;
            }
        }
        for (a, b) in [(&self.corp, &sampled.corp), (&self.runner, &sampled.runner)] {
            if a.in_deal(copies).as_ref() != Some(b) {
                return false;
            }
        }
        let cards = |a: &[Card], b: &[Card]| {
            a.len() == b.len()
                && a.iter().zip(b).all(|(card, other)| {
                    let mut translated = card.clone();
                    translated.rebind(copies).is_some() && &translated == other
                })
        };
        cards(&self.hand, &sampled.hand)
            && cards(&self.rig, &sampled.rig)
            && self.servers.iter().zip(&sampled.servers).all(|(a, b)| {
                a.id == b.id
                    && a.marked == b.marked
                    && a.lingering == b.lingering
                    && cards(&a.ice, &b.ice)
                    && cards(&a.root, &b.root)
            })
    }
}

impl Card {
    fn rebind(&mut self, copies: &Addresses) -> Option<()> {
        self.uid = copies.get(&self.uid)?.clone();
        if let Some(id) = &mut self.marked_ice {
            *id = copies.get(id)?.clone();
        }
        for child in self.hosted.iter_mut().chain(&mut self.held) {
            child.rebind(copies)?;
        }
        Some(())
    }
}

impl Player {
    fn in_deal(&self, copies: &Addresses) -> Option<Self> {
        let mut next = self.clone();
        next.identity_handle = copies.get(&self.identity_handle)?.clone();
        for ice in &mut next.passage.ice_modifiers {
            ice.source = copies.get(&ice.source)?.clone();
        }
        for card in next
            .identity_held
            .iter_mut()
            .chain(&mut next.discard)
            .chain(&mut next.other)
            .chain(&mut next.scored)
            .chain(&mut next.visible_hand)
        {
            card.rebind(copies)?;
        }
        Some(next)
    }
}

impl Offer {
    /// Translate a decision into a freshly issued position. Compare the
    /// offer itself there, so a new term participates by default. Active
    /// action windows cannot borrow encounter row handles.
    pub fn in_deal(&self, copies: &Addresses) -> Option<Self> {
        fn rebind(id: &mut String, copies: &Addresses) -> Option<()> {
            *id = copies.get(id)?.clone();
            Some(())
        }
        fn site(server: &mut String, copies: &Addresses) -> Option<()> {
            if let Some(host) = server.strip_prefix("host/") {
                *server = format!("host/{}", copies.get(host)?);
            }
            Some(())
        }
        if self.break_quote.is_some() {
            return None;
        }
        let mut next = self.clone();
        if let Some(id) = &mut next.card {
            rebind(id, copies)?;
        }
        if let Some(dest) = &mut next.server {
            site(dest, copies)?;
        }
        if let Some((id, _)) = next.granted_by.as_deref_mut() {
            rebind(id, copies)?;
        }
        if let Some(
            Alternative::AccessTool { source, .. }
            | Alternative::DeclineCopies {
                source: Some(source),
                ..
            },
        ) = next.alternative.as_deref_mut()
        {
            rebind(source, copies)?;
        }
        match &mut next.interaction {
            Some(Interaction::InstallSites(sites)) => {
                for (dest, _) in sites {
                    site(dest, copies)?;
                }
            }
            Some(Interaction::ExchangeStolen(id)) => rebind(id, copies)?,
            Some(
                Interaction::ReleaseProgram(ids)
                | Interaction::MoveHost { targets: ids, .. }
                | Interaction::Sabotage(Sabotage::FinishFromRd { picked: ids, .. }),
            ) => {
                for id in ids {
                    rebind(id, copies)?;
                }
            }
            Some(Interaction::Recover { programs, .. }) => {
                for p in programs {
                    rebind(&mut p.card, copies)?;
                    for id in &mut p.hosts {
                        rebind(id, copies)?;
                    }
                }
            }
            _ => {}
        }
        Some(next)
    }
}

pub(crate) fn restore(
    g: &mut Game,
    v: &Observation,
    copies: &BTreeMap<String, Source>,
) -> Option<()> {
    v.continuation.as_ref()?.restore(g, v, copies)?;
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
    turn::restore_uses(g, v, copies)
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
    /// An installed back can narrow a forecast without revealing a title.
    /// Storage, conditions and Runner cards never supply Corp installs.
    pub fn permits_corp_kind(&self, kind: crate::Kind) -> bool {
        self.installed
            && self.card.hosted_side == Some(Side::Corp)
            && self.card.id.or(self.card.seen_id).map_or_else(
                || {
                    self.host_print.is_none_or(|host| {
                        crate::definition(host).is_some_and(|rule| {
                            crate::corp::install::HostChild::Possible(kind).fits(rule, || 0)
                        })
                    })
                },
                |id| id.card().kind == kind,
            )
    }

    /// The physical sleeve determines which registration supplies a card.
    /// Final installed legality also needs its host in the speculative game.
    pub fn permits(&self, id: PrintId) -> bool {
        if self.installed {
            self.card.hosted_side == Some(id.card().side)
                && self
                    .card
                    .id
                    .or(self.card.seen_id)
                    .is_none_or(|known| known == id)
                && (!id.card().side.is_corp()
                    || self.host_print.is_none_or(|host| {
                        crate::definition(host).is_some_and(|rule| {
                            crate::corp::install::HostChild::Attached(id).fits(rule, || 0)
                        })
                    }))
        } else {
            self.can_store(id)
        }
    }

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
            .installed_cards()
            .chain(&self.corp.scored)
            .chain(&self.runner.scored);
        identities.chain(hosts.flat_map(|host| {
            host.hosted
                .iter()
                .map(move |card| Attachment {
                    host: &host.uid,
                    host_print: host.id.or(host.seen_id),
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
    /// A hypothesis for a pending secret declaration, independent of the
    /// actual Corp choice. A revealed identity uses its visible face.
    pub central: Option<trace7_cards::Central>,
    /// One sampled print for each unrecognized attachment, addressed by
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
