//! Access actions and the conservative preview shared by the order menu
//! and the server's one-shot Archives shortcut. Internal physical IDs
//! never cross the wire; the projection translates them to public slots.
use super::{
    Action, Choice, Event, Game, Kind, Piece, Result, Side, Uid, Window, current, definition,
};
use crate::{PrintId, cards::Modifier, pay};

pub(crate) struct Declines {
    titles: Vec<PrintId>,
    cards: Vec<Uid>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize)]
pub struct ArchiveTool {
    pub source: Uid,
    pub print: PrintId,
    pub price: i16,
    pub replace: bool,
    pub remove: bool,
    pub safe: bool,
}

#[derive(Clone, Debug)]
pub struct ArchiveOffer {
    pub safe: bool,
    pub steal: bool,
    pub tools: Vec<ArchiveTool>,
}

impl PartialEq for ArchiveOffer {
    fn eq(&self, other: &Self) -> bool {
        self.terms() == other.terms()
    }
}
impl Eq for ArchiveOffer {}

impl ArchiveOffer {
    /// The player chooses an ordered list of cards and one tool per card.
    /// The available tools are a set. Compare and sign the same terms while
    /// retaining the original order for the menu and ordinary triggers.
    pub fn terms(&self) -> impl serde::Serialize + Eq {
        #[derive(PartialEq, Eq, serde::Serialize)]
        struct Terms<'a> {
            safe: bool,
            steal: bool,
            tools: Vec<&'a ArchiveTool>,
        }
        let Self { safe, steal, tools } = self;
        let mut tools: Vec<_> = tools.iter().collect();
        tools.sort_unstable_by_key(|tool| tool.source);
        Terms {
            safe: *safe,
            steal: *steal,
            tools,
        }
    }

    /// Translate physical copies to public handles only for display.
    pub fn public(&self, game: &Game) -> impl serde::Serialize + use<> {
        #[derive(serde::Serialize)]
        struct Tool {
            id: PrintId,
            uid: String,
            price: i16,
            action: &'static str,
            safe: bool,
            replace: bool,
        }
        #[derive(serde::Serialize)]
        struct Offer {
            safe: bool,
            tools: Vec<Tool>,
            #[serde(skip_serializing_if = "Option::is_none")]
            steal: Option<bool>,
        }
        Offer {
            safe: self.safe,
            tools: self
                .tools
                .iter()
                .map(|tool| Tool {
                    id: tool.print,
                    uid: game.uid(tool.source),
                    price: tool.price,
                    action: if tool.remove { "remove" } else { "host" },
                    safe: tool.safe,
                    replace: tool.replace,
                })
                .collect(),
            steal: self.steal.then_some(true),
        }
    }
}

impl Game {
    /// Removing a card from play clears installed counters, exposes it
    /// faceup and trashes any cards previously hosted on it. This move
    /// does not count as trashing or installing the accessed card.
    pub(crate) fn host_corp(&mut self, card: Uid, host: Uid) -> Result<()> {
        let host = self
            .rig
            .iter()
            .find(|p| p.uid == host && p.faceup)
            .map(crate::Source::from)
            .ok_or("Invalid host")?;
        if !self
            .piece(card)
            .is_some_and(|p| p.id.card().side == Side::Corp)
        {
            return Err("Invalid host");
        }
        let mut p = self.detach(card)?;
        // Hosting does not trash the accessed card. A persistent access
        // restriction therefore ends when its source leaves the root.
        if let Some(run) = &mut self.run
            && run.one_other.is_some_and(|(source, _)| source == card)
        {
            run.one_other = None;
        }
        p.host = Some(host.uid);
        p.faceup = true;
        p.rezzed = false;
        self.record_occurrence(crate::Occurrence::HostedFaceup {
            card: crate::Source::from(&p),
            host,
        });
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
        let run = self.run.as_ref().ok_or("Missing run")?;
        let server = super::Run::access_central(run.breach_server())?;
        // The credits and the program are one nested cost. Queue the
        // benefit behind both, under the original debit even if the last
        // credit on a bank causes that bank to trash itself.
        crate::resolution::cost::linked(
            self,
            |g| pay::extra_access(g, source, cost, server, count, false),
            |g, checkpoint| {
                let access = super::breach::BreachStep::ExtraAccess(count).task(g, None)?;
                checkpoint.defer(g, access);
                g.trash_as_cost(source)
            },
        )
    }

    pub(crate) fn declined_in_archives(&self, source: Uid, target: Uid) -> bool {
        let Some(run) = self.run.as_ref().filter(|r| !r.declines.is_empty()) else {
            return false;
        };
        self.piece(source)
            .is_some_and(|p| run.declines.contains(&(p.id, target)))
    }

    pub(super) fn can_host_access(&self, host: &Piece, target: &Piece, cost: i16) -> bool {
        target.id.card().kind != Kind::Agenda
            && host.faceup
            && !self.source_disabled(host)
            && !self.declined_in_archives(host.uid, target.uid)
            && !self.hosted.iter().any(|h| h.host == Some(host.uid))
            && pay::ability(self, host.uid) >= cost
    }

    pub(super) fn hosts_on_access<'a>(
        &'a self,
        target: &'a Piece,
    ) -> impl Iterator<Item = (Uid, i16)> + 'a {
        self.rig.iter().filter_map(move |p| {
            let cost = definition(p.id)?.modifiers.iter().find_map(|m| match m {
                Modifier::HostAccess(n) => Some(*n),
                _ => None,
            })?;
            self.can_host_access(p, target, cost)
                .then_some((p.uid, cost))
        })
    }

    pub fn archives_quick(&self) -> bool {
        self.automation().smart(Side::Runner) && self.can_group_archives()
    }

    pub(super) fn can_group_archives(&self) -> bool {
        self.run.as_ref().is_some_and(|r| {
            r.breach_server() == "archives"
                && r.direct_accesses.is_none()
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
        let mut offer = self.archive_terms(uid, run)?;
        // Keep the legal trigger set intact for ordinary and manual play.
        // Smart orders only the representative of an interchangeable group,
        // so quoting another physical copy would sign an unreachable choice.
        for replace in [true, false] {
            let mut sources = offer
                .tools
                .iter()
                .filter(|tool| tool.replace == replace)
                .map(|tool| tool.source);
            let Some((first, second)) = sources.next().zip(sources.next()) else {
                continue;
            };
            // Ordinary paid host abilities are not simultaneous triggers.
            if !replace && !self.agenda_hosts(uid).any(|source| source == first) {
                continue;
            }
            let ids = [first, second]
                .into_iter()
                .chain(sources)
                .collect::<Vec<_>>();
            if self.equivalent_order(Side::Runner, Some(uid), &ids) {
                offer
                    .tools
                    .retain(|tool| tool.replace != replace || tool.source == first);
            }
        }
        Some(offer)
    }

    fn archive_terms(&self, uid: Uid, run: &super::Run) -> Option<ArchiveOffer> {
        let p = self
            .corp
            .discard
            .iter()
            .find(|p| p.uid == uid && p.faceup)?;
        let agenda = p.id.card().kind == Kind::Agenda;
        let predictable = super::instructions::matching_offer(self, uid).is_none();
        let bypass = self.runner_state.remove_on_access.contains(&p.id)
            || (agenda && run.free_steals.iter().any(|(named, _)| *named == p.id));
        let known = predictable
            && !bypass
            && super::breach::archive_instructions(self, p)
                .next()
                .is_none();
        let steal = if known && agenda && !run.locked {
            let q = self.steal_quote(p);
            !q.may_decline()
                && q.payable()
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
        for (source, price) in self.hosts_on_access(p).filter(|_| !bypass) {
            tools.push(ArchiveTool {
                source,
                print: self.piece(source)?.id,
                price,
                replace: false,
                remove: false,
                safe: known,
            });
        }
        // A competing unquoted replacement needs a real ordering decision.
        for (source, action) in self.archive_replacements(uid).filter(|_| predictable) {
            tools.push(ArchiveTool {
                source: source.uid,
                print: source.id,
                price: 0,
                replace: true,
                remove: matches!(action, super::archive_host::Replacement::Remove(_)),
                safe: true,
            });
        }
        if agenda && !bypass {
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
        self.phase == crate::Phase::Run
            && self.automation().smart(Side::Runner)
            && self.can_order_archives()
    }

    pub(crate) fn may_decline_archives(&self, print: PrintId) -> bool {
        definition(print).is_some_and(|d| d.decline_archives)
    }

    pub(super) fn can_order_archives(&self) -> bool {
        self.can_group_archives()
            && self.run.as_ref().is_some_and(|r| {
                r.phase == Window::SelectAccess
                    && (r.continuing_picks
                        || crate::runner::active(self).any(|p| self.may_decline_archives(p.id)))
            })
    }

    /// Preserve a final choice once there were competing access choices.
    /// A declared decline can restore an ordinary forced access to one
    /// agenda followed by inert discards. In that case a newly trashed
    /// card must get its own replacement prompt, not a second order.
    pub(super) fn starts_archive_order(&self, run: &super::Run) -> bool {
        if !self.can_order_archives() {
            return false;
        }
        let mut competing = false;
        for &choice in &run.choices {
            if let Choice::Archives(uid) = choice
                && let Some(card) = self.piece(uid).filter(|p| p.faceup)
            {
                if self.before_archives_access(uid).next().is_some()
                    || self.agenda_hosts(uid).next().is_some()
                    || self.hosts_on_access(card).next().is_some()
                {
                    return true;
                }
                if card.id.card().kind != Kind::Agenda
                    && !self.matches_trigger(card, Event::Accessed)
                    && !self.matches_trigger(card, Event::AccessedUninstalled)
                {
                    continue;
                }
            }
            if competing {
                return true;
            }
            competing = true;
        }
        false
    }

    pub(super) fn decline_options(&self, out: &mut Vec<Action>) {
        if !self.automation().smart(Side::Runner) {
            return;
        }
        // A running event can also decline multiple matching targets, but
        // cannot be committed as a one-click host or removal operation.
        if let Some(run) = self.run.as_ref()
            && let Some(source) = run.source
            && self.piece(source).is_some_and(|p| {
                self.may_decline_archives(p.id)
                    && self.matches_trigger(p, Event::BeforeArchivesAccess)
            })
            && run
                .choices
                .iter()
                .filter(|choice| {
                    matches!(choice,Choice::Archives(uid)
                if super::instructions::matching_offer(self,*uid)==Some(source))
                })
                .nth(1)
                .is_some()
        {
            out.push(Action::Encounter(Choice::SkipFaceup(source)))
        }
        if !self.can_order_archives() {
            return;
        }
        let mut counts: Vec<(PrintId, Uid, usize)> = Vec::new();
        let Some(run) = &self.run else { return };
        for c in &run.choices {
            let Choice::Archives(uid) = c else { continue };
            let Some(offer) = self.archive_terms(*uid, run) else {
                continue;
            };
            let mut titles = Vec::new();
            for t in offer.tools {
                if !self.may_decline_archives(t.print) || titles.contains(&t.print) {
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

    pub(crate) fn archive_declines(&self, selected: &[Action]) -> Result<Declines> {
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
        Ok(Declines { titles, cards })
    }

    pub(crate) fn apply_declines(&mut self, Declines { titles, cards }: Declines) -> Result<()> {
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
