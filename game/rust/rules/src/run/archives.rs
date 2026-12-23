//! Access actions and the conservative preview shared by the order menu
//! and the server's one-shot Archives shortcut. Internal physical IDs
//! never cross the wire; the projection translates them to public slots.
use super::{
    Action, Choice, Event, Game, Kind, Piece, Result, Side, Uid, Window, current, definition,
};
use crate::{PrintId, cards::Modifier, pay};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ArchiveTool {
    pub source: Uid,
    pub print: PrintId,
    pub price: i16,
    pub replace: bool,
    pub remove: bool,
    pub safe: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArchiveOffer {
    pub safe: bool,
    pub steal: bool,
    pub tools: Vec<ArchiveTool>,
}

impl Game {
    /// Removing a card from play clears installed counters, exposes it
    /// faceup and trashes any cards previously hosted on it. This move
    /// does not count as trashing or installing the accessed card.
    pub(crate) fn host_corp(&mut self, card: Uid, host: Uid) -> Result<()> {
        if !self.rig.iter().any(|p| p.uid == host && p.faceup)
            || !self
                .piece(card)
                .is_some_and(|p| p.id.card().side == Side::Corp)
        {
            return Err("Invalid host");
        }
        let mut p = self.detach(card)?;
        p.host = Some(host);
        p.faceup = true;
        p.rezzed = false;
        self.hosted.push(p);
        Ok(())
    }

    pub(crate) fn can_spend_host(&self, source: Uid, cost: i16) -> bool {
        self.rig
            .iter()
            .any(|p| p.uid == source && p.faceup && !self.source_disabled(p))
            && self.hosted.iter().any(|p| p.host == Some(source))
            && self.run.is_some()
            && pay::ability(self, source) >= cost
    }

    pub(crate) fn spend_host(&mut self, source: Uid, cost: i16, count: u8) -> Result<()> {
        if !self.can_spend_host(source, cost) {
            return Err("Missing hosted card");
        }
        pay::ability_pay(self, source, cost)?;
        self.trash_as_cost(source)?;
        super::extra_access(self, usize::from(count))
    }

    pub(crate) fn declined_in_archives(&self, source: Uid, target: Uid) -> bool {
        let Some(run) = self.run.as_ref().filter(|r| !r.declines.is_empty()) else {
            return false;
        };
        self.piece(source)
            .is_some_and(|p| run.declines.contains(&(p.id, target)))
    }

    pub(super) fn hosts_on_access<'a>(
        &'a self,
        target: &'a Piece,
    ) -> impl Iterator<Item = (Uid, i16)> + 'a {
        self.rig.iter().filter_map(move |p| {
            if target.id.card().kind == Kind::Agenda || !p.faceup || self.source_disabled(p) {
                return None;
            }
            let cost = definition(p.id)?.modifiers.iter().find_map(|m| match m {
                Modifier::HostAccess(n) => Some(*n),
                _ => None,
            })?;
            (!self.declined_in_archives(p.uid, target.uid)
                && !self.hosted.iter().any(|h| h.host == Some(p.uid))
                && pay::ability(self, p.uid) >= cost)
                .then_some((p.uid, cost))
        })
    }

    pub fn archives_quick(&self) -> bool {
        self.run.as_ref().is_some_and(|r| {
            r.breach_server() == "archives"
                && !self.manual_windows[Side::Runner as usize]
                && r.access_penalty == 0
                && r.one_other.is_none()
                && r.access_limit.is_none()
                && !r.single_access
        })
    }

    /// Never check the text of a facedown discard while pricing a batch.
    pub fn archives_offer(&self, uid: Uid) -> Option<ArchiveOffer> {
        let run = self.run.as_ref()?;
        if !self.archives_quick() {
            return None;
        }
        let p = self
            .corp
            .discard
            .iter()
            .find(|p| p.uid == uid && p.faceup)?;
        let agenda = p.id.card().kind == Kind::Agenda;
        let known = !self.matches_trigger(p, Event::Accessed)
            && !self.matches_trigger(p, Event::AccessedUninstalled)
            && !(agenda && self.matches_trigger(&self.corp.identity, Event::FaceupAgendaAccessed));
        let steal = if known && agenda && !run.locked {
            let q = self.steal_quote(p);
            q.fee == 0
                && q.clicks == 0
                && q.net == 0
                && q.taxes.grip == 0
                && q.card_cost.is_none()
                && !q.missing_target
                && !self.cannot_steal(p, &q.taxes)
                && !self.matches_trigger(p, Event::Stolen)
                && !self.matches_trigger(&self.corp.identity, Event::Stolen)
                && !self
                    .corp
                    .scored
                    .iter()
                    .any(|c| self.matches_trigger(c, Event::AgendaStolen))
                && !crate::runner::active(self).any(|c| self.matches_trigger(c, Event::Stolen))
        } else {
            false
        };
        let mut tools = Vec::new();
        for (source, price) in self.hosts_on_access(p) {
            tools.push(ArchiveTool {
                source,
                print: self.piece(source)?.id,
                price,
                replace: false,
                remove: false,
                safe: known,
            });
        }
        for (source, action) in self.archive_replacements(uid) {
            tools.push(ArchiveTool {
                source,
                print: self.piece(source)?.id,
                price: 0,
                replace: true,
                remove: matches!(action, super::archive_host::Replacement::Remove(_)),
                safe: true,
            });
        }
        if agenda {
            for source in self.agenda_hosts(uid) {
                tools.push(ArchiveTool {
                    source,
                    print: self.piece(source)?.id,
                    price: 0,
                    replace: false,
                    remove: false,
                    safe: known && self.runner_state.delayed.is_empty(),
                });
            }
        }
        Some(ArchiveOffer {
            safe: known && (!agenda || steal),
            steal,
            tools,
        })
    }

    pub fn archives_order(&self) -> bool {
        if !self.archives_quick() {
            return false;
        }
        self.run.as_ref().is_some_and(|r| {
            r.phase == Window::SelectAccess
                && (r.continuing_picks
                    || crate::runner::active(self).any(|p| {
                        definition(p.id).is_some_and(|d| {
                            d.modifiers
                                .iter()
                                .any(|m| matches!(m, Modifier::HostAccess(_)))
                                || d.triggers.iter().any(|t| {
                                    matches!(
                                        t.on,
                                        Event::BeforeArchivesAccess | Event::AgendaAccessed
                                    )
                                })
                        })
                    }))
        })
    }

    pub(super) fn decline_options(&self, out: &mut Vec<Action>) {
        if !self.archives_order() {
            return;
        }
        let mut counts: Vec<(PrintId, Uid, usize)> = Vec::new();
        for c in &self.run.as_ref().unwrap().choices {
            let Choice::Archives(uid) = c else { continue };
            let Some(offer) = self.archives_offer(*uid) else {
                continue;
            };
            let mut titles = Vec::new();
            for t in offer.tools {
                if titles.contains(&t.print) {
                    continue;
                }
                titles.push(t.print);
                if let Some((_, _, n)) = counts.iter_mut().find(|(id, ..)| *id == t.print) {
                    *n += 1;
                } else {
                    counts.push((t.print, t.source, 1));
                }
            }
        }
        for (_, uid, n) in counts {
            if n > 1 {
                out.push(Action::Encounter(Choice::SkipFaceup(uid)))
            }
        }
    }

    pub(crate) fn decline_archives(&mut self, selected: &[Action]) -> Result<()> {
        let mut titles = Vec::new();
        let mut cards = Vec::new();
        let menu = self.actions();
        for a in selected {
            if !menu.contains(a) {
                return Err("Invalid Archives selection");
            }
            match a {
                Action::Encounter(Choice::SkipFaceup(uid)) if cards.is_empty() => {
                    let id = self.piece(*uid).ok_or("Missing source")?.id;
                    if titles.contains(&id) {
                        return Err("Duplicate Archives tool");
                    }
                    titles.push(id);
                }
                Action::Encounter(Choice::Archives(uid))
                    if !cards.contains(uid)
                        && self.corp.discard.iter().any(|p| p.uid == *uid && p.faceup) =>
                {
                    cards.push(*uid)
                }
                _ => return Err("Invalid Archives selection"),
            }
        }
        if titles.is_empty() {
            return Err("Missing Archives source");
        }
        if cards.is_empty() {
            cards.extend(menu.iter().filter_map(|a| match a {
                Action::Encounter(Choice::Archives(uid))
                    if self.corp.discard.iter().any(|p| p.uid == *uid && p.faceup) =>
                {
                    Some(*uid)
                }
                _ => None,
            }));
        }
        let r = current(self)?;
        r.continuing_picks = false;
        for id in titles {
            for &uid in &cards {
                if !r.declines.contains(&(id, uid)) {
                    r.declines.push((id, uid));
                }
            }
        }
        r.open(Window::Breach);
        Ok(())
    }
}
