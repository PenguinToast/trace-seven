//! Keep the central quota separate from the root. Recompute the candidates
//! from live zones after every access. Only rolling HQ consumes randomness.
use super::*;
use trace7_cards::{Access, Modifier};
pub(crate) mod aside;
pub(super) mod prior;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Active {
    // A new installation can be chosen even if the same physical card
    // already appeared earlier in this breach. Key by installation handle.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    new_roots: Vec<RootDecision>,
    // Only a completed access confers knowledge. Keeping it in the active
    // breach prevents a second breach of HQ from inheriting old hand grants.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    seen_hq: Vec<Uid>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct RootDecision {
    handle: u64,
    include: bool,
}

impl Run {
    // A forced encounter or direct access can suspend the breach.
    fn breach_at_mut(&mut self, server: &str) -> Option<&mut Active> {
        if self.active_breach.is_some() && self.breach_server() == server {
            return self.active_breach.as_mut();
        }
        self.suspended.as_deref_mut()?.breach_at_mut(server)
    }

    /// Returning inspected cards to R&D makes them new access candidates
    /// even when their order was unchanged. Keep the number of accesses and
    /// the remaining quota intact, including under a suspended breach.
    pub(crate) fn returned_to_rd(&mut self, cards: &[Piece]) {
        if self.active_breach.is_some() && self.breach_server() == "rd" {
            self.visited
                .retain(|id| !cards.iter().any(|p| p.uid == *id));
        }
        if let Some(outer) = &mut self.suspended {
            outer.returned_to_rd(cards);
        }
    }

    pub(crate) fn known_hq(&self) -> &[Uid] {
        std::iter::successors(Some(self), |r| r.suspended.as_deref())
            .filter(|r| r.breach_server() == "hq")
            .find_map(|r| r.active_breach.as_ref())
            .map_or(&[], |breach| &breach.seen_hq)
    }

    pub(crate) fn breaching(&self, server: &str) -> bool {
        std::iter::successors(Some(self), |r| r.suspended.as_deref())
            .any(|r| r.active_breach.is_some() && r.breach_server() == server)
    }
}

impl Game {
    /// Reactions to leaving an access may themselves move the inspected
    /// card. Keep the original close below all its remaining reactions.
    /// A suspended outer breach has its own close, even for the same copy.
    pub(crate) fn defer_access_end(&mut self, uid: Uid) {
        use crate::effects::Task;
        let closing = self.queue.iter().enumerate().rev().any(|(i, task)| {
            matches!(task, Task::CloseAccess(card) if *card == uid)
                && self
                    .run
                    .as_ref()
                    .is_none_or(|r| !r.waiting_on_access(i + 1))
        });
        if !closing {
            self.queue.push(Task::CloseAccess(uid));
        }
    }

    /// The first-trash directive is private and lasts only this Runner turn.
    /// Accessing a trashable card counts even if it cannot be paid for.
    pub fn trashable_access_visible_to(&self, seat: Side) -> bool {
        seat == Side::Runner
            && self.active == Side::Runner
            && self.runner_state.trashable_access == Some(self.serial)
    }

    pub(crate) fn include_in_breach(&mut self, uid: Uid, include: bool) -> Result<()> {
        let (server, handle) = self
            .servers
            .iter()
            .find_map(|server| {
                let p = server.root_cards().find(|p| p.uid == uid)?;
                Some((&server.id, p.handle))
            })
            .ok_or("Missing new root")?;
        let active = self
            .run
            .as_mut()
            .and_then(|r| r.breach_at_mut(server))
            .ok_or("The breach has ended")?;
        active.new_roots.push(RootDecision { handle, include });
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Payment {
    count: u8,
    selected: Vec<Uid>,
}

impl Payment {
    fn remaining<'a>(&'a self, grip: &'a [Piece]) -> impl Iterator<Item = Uid> + 'a {
        grip.iter()
            .map(|p| p.uid)
            .filter(|uid| !self.selected.contains(uid))
    }
}

impl Run {
    pub fn grip_progress(&self) -> Option<(u8, &[Uid])> {
        let cost = self.grip.as_ref()?;
        Some((cost.count, &cost.selected))
    }
}

pub fn access_visible(g: &Game, side: Side) -> bool {
    let Some(uid) = g.accessed_card() else {
        return false;
    };
    side == Side::Runner
        || g.revealed_access == Some(uid)
        // A deferred card left the deck inside this access. Later reactions
        // must retain the same audience until the access actually closes.
        || (!g.corp.deck.iter().any(|p| p.uid == uid)
            && !g.run.as_ref().is_some_and(|r| r.is_deferred_rd(uid)))
        || g.piece(uid)
            .and_then(|p| definition(p.id))
            .is_some_and(|d| d.modifiers.contains(&Modifier::RevealFromRd))
}

#[derive(Default)]
pub struct Taxes {
    pub credits: i16,
    credit_sources: Vec<crate::PrintId>,
    pub clicks: u8,
    pub net: u8,
    pub grip: u8,
    grip_sources: Vec<crate::Source>,
    pub requires_copy: bool,
}

impl Taxes {
    pub fn grip_prints(&self) -> Vec<crate::PrintId> {
        self.grip_sources.iter().map(|card| card.print).collect()
    }

    fn add(&mut self, source: crate::Source) {
        let id = source.print;
        for m in definition(id).into_iter().flat_map(|d| d.modifiers) {
            match *m {
                Modifier::StealCreditsHere(n) => {
                    self.credits = self.credits.saturating_add(n);
                    self.credit_sources.push(id);
                }
                Modifier::StealClicksHere(n) => self.clicks = self.clicks.saturating_add(n),
                Modifier::StealNetHere(n) => self.net = self.net.saturating_add(n),
                Modifier::StealRequiresCopy => self.requires_copy = true,
                Modifier::StealGripHere(n) => {
                    self.grip = self.grip.saturating_add(n);
                    self.grip_sources.push(source);
                }
                _ => {}
            }
        }
    }
}

pub struct StealQuote {
    pub taxes: Taxes,
    pub fee: i16,
    pub available: i16,
    pub clicks: u8,
    pub net: u8,
    pub card_cost: Option<&'static str>,
    pub missing_target: bool,
}

impl StealQuote {
    pub(super) fn payable(&self, g: &Game) -> bool {
        self.fee <= self.available
            && self.clicks <= g.runner.clicks
            && (self.net == 0 || !g.net_damage_cost_blocked())
            && usize::from(self.net) + usize::from(self.taxes.grip) <= g.runner.hand.len()
            && !self.missing_target
    }
}

impl Game {
    pub fn trash_grip(&self, p: &Piece) -> u8 {
        if !p.rezzed || self.runner_trash_blocked(p) || self.suppressed(p.uid) {
            return 0;
        }
        definition(p.id)
            .into_iter()
            .flat_map(|d| d.modifiers)
            .find_map(|m| {
                if let Modifier::TrashGrip(n) = m {
                    Some(*n)
                } else {
                    None
                }
            })
            .unwrap_or(0)
    }

    pub(crate) fn pay_grip_cost(&mut self, count: u8, sources: Vec<crate::Source>) -> Result<()> {
        if count > 0 {
            self.return_random_grip(count)?;
            self.record_occurrence(crate::Occurrence::GripCost { count, sources });
        }
        Ok(())
    }

    /// Draw without replacement and put each physical card on the bottom
    /// in sampled order. Rotate public handles on the hidden-zone transfer.
    pub(crate) fn return_random_grip(&mut self, count: u8) -> Result<()> {
        if usize::from(count) > self.runner.hand.len() {
            return Err("Insufficient grip");
        }
        for _ in 0..count {
            let i = self.random(self.runner.hand.len());
            let mut piece = self.runner.hand.remove(i);
            self.runner_state.check_grip |= self.runner.hand.is_empty();
            piece.faceup = false;
            self.rotate(&mut piece);
            self.edit_deck(crate::Side::Runner).push(piece);
        }
        Ok(())
    }

    pub(crate) fn steal_restricted(&self) -> bool {
        self.stolen_this_turn
            && definition(self.corp.identity.id).is_some_and(|d| {
                d.modifiers
                    .contains(&trace7_cards::Modifier::OneStealPerTurn)
            })
            && !self.suppressed(self.corp.identity.uid)
    }

    pub(crate) fn steal_restricted_outside_archives(&self) -> bool {
        self.stolen_outside_archives
            && definition(self.corp.identity.id).is_some_and(|d| {
                d.modifiers
                    .contains(&trace7_cards::Modifier::OneNonArchivesStealPerTurn)
            })
            && !self.suppressed(self.corp.identity.uid)
    }

    pub fn cannot_steal(&self, p: &Piece, taxes: &Taxes) -> bool {
        self.steal_restricted()
            || (self.steal_restricted_outside_archives()
                && !self.corp.discard.iter().any(|q| q.uid == p.uid))
            || self.protected_titles.contains(&(p.id, self.serial))
            || self
                .run
                .as_ref()
                .is_some_and(|r| r.protected_prints.iter().any(|(id, _)| *id == p.id))
            || self
                .run
                .as_ref()
                .is_some_and(|r| r.prevent_steal && r.access == Some(p.uid))
            || (taxes.requires_copy && !self.runner.scored.iter().any(|q| q.id == p.id))
    }

    /// The accessed card's actual origin determines its protections even
    /// during a single access redirected to a different central server.
    pub fn steal_taxes(&self, p: &Piece) -> Taxes {
        let mut taxes = Taxes::default();
        let Some(run) = &self.run else { return taxes };
        let site = self.servers.iter().find(|s| {
            let cards = match s.id.as_str() {
                "hq" => &self.corp.hand,
                "rd" => &self.corp.deck,
                "archives" => &self.corp.discard,
                _ => &s.root,
            };
            cards.iter().any(|q| q.uid == p.uid)
        });
        if let Some(site) = site {
            for source in &site.root {
                if source.rezzed && !self.suppressed(source.uid) {
                    taxes.add(source.into());
                }
            }
            for (server, source) in &run.lingering {
                if server == &site.id {
                    taxes.add(*source);
                }
            }
        }
        taxes
    }

    pub(crate) fn steal_clicks(&self, p: &Piece) -> u8 {
        if self.suppressed(p.uid) {
            0
        } else {
            definition(p.id).map_or(0, |d| d.steal_clicks)
        }
    }

    pub(crate) fn steal_net(&self, p: &Piece) -> u8 {
        if self.suppressed(p.uid) {
            0
        } else {
            definition(p.id).map_or(0, |d| d.steal_net)
        }
    }

    pub(crate) fn steal_trash(&self, p: &Piece) -> Option<&'static str> {
        if self.suppressed(p.uid) {
            return None;
        }
        Some(definition(p.id)?.steal_trash?.0)
    }

    fn steal_shuffle(&self, p: &Piece) -> Option<(u8, &'static str)> {
        if self.suppressed(p.uid) {
            return None;
        }
        definition(p.id)?.steal_shuffle
    }

    pub fn steal_quote(&self, p: &Piece) -> StealQuote {
        let taxes = self.steal_taxes(p);
        let trash = self.steal_trash(p);
        let shuffle = self.steal_shuffle(p);
        StealQuote {
            fee: self.steal_fee_with(p, taxes.credits),
            available: available(self),
            clicks: self.steal_clicks(p).saturating_add(taxes.clicks),
            net: self.steal_net(p).saturating_add(taxes.net),
            card_cost: trash.or(shuffle.map(|(_, label)| label)),
            missing_target: shuffle.is_some_and(|(count, _)| self.rig.len() < usize::from(count))
                || trash.is_some()
                    && if crate::corp_extra::selection::grip_cost(p) {
                        usize::from(taxes.net) + usize::from(taxes.grip) >= self.runner.hand.len()
                    } else {
                        !crate::corp_extra::selection::has_target(self, p)
                    },
            taxes,
        }
    }

    /// The same private quote drives the Runner's access hint and disabled
    /// steal action. Only quote the actual, already disclosed agenda.
    pub fn steal_shortfall(&self, print: crate::PrintId) -> Option<StealQuote> {
        if self.side != Side::Runner
            || self
                .run
                .as_ref()
                .is_some_and(|r| r.locked || r.phase != Window::Access)
        {
            return None;
        }
        let p = self.piece(self.accessed_card()?)?;
        if p.id != print || p.id.card().kind != Kind::Agenda {
            return None;
        }
        let quote = self.steal_quote(p);
        (!self.cannot_steal(p, &quote.taxes) && !quote.payable(self)).then_some(quote)
    }
}

/// The access decision closes before its consequences. Preserve the
/// original audience while a stolen agenda's own ability is pending.
pub fn viewed_access(g: &Game, seat: Side) -> Option<&Piece> {
    if let Some(uid) = g.accessed_card() {
        return access_visible(g, seat).then(|| g.piece(uid)).flatten();
    }
    let r = g.run.as_ref()?;
    if r.phase != Window::Breach
        || (seat == Side::Corp
            && !r
                .prior_access
                .as_ref()
                .is_some_and(|p| p.shared && p.index == r.index))
    {
        return None;
    }
    let source = g.prompt?.source;
    if r.visited.last() != Some(&source) {
        return None;
    }
    g.runner.scored.iter().find(|p| p.uid == source && p.faceup)
}

/// Preserve the order choice while an observer could still learn a
/// print. Facedown targets only disclose the ice versus root distinction.
pub(super) fn observes_archive(g: &Game, r: &Run, print: trace7_catalog::PrintId) -> bool {
    let Some(seen) = &r.archived_copies else {
        return false;
    };
    let kind = print.card().kind;
    matches!(kind, Kind::Asset | Kind::Upgrade | Kind::Ice)
        && !seen.contains(&print)
        && g.corp_targets().any(|p| {
            if p.rezzed {
                p.id == print
            } else {
                (p.id.card().kind == Kind::Ice) == (kind == Kind::Ice)
            }
        })
}

impl Game {
    pub fn access_position(&self, uid: Uid) -> (&str, usize, Option<usize>) {
        // A card set aside from R&D is a standalone access, even when
        // a breach replacement left a run active underneath it.
        let aside = self.runner_state.aside.as_ref().and_then(|a| a.current);
        let Some(r) = self.run.as_ref().filter(|_| aside != Some(uid)) else {
            return ("rd", 1, None);
        };
        if r.single_access {
            let site = self
                .servers
                .iter()
                .find(|s| s.root.iter().any(|p| p.uid == uid));
            return (
                site.map_or_else(|| r.breach_server(), |s| s.id.as_str()),
                1,
                None,
            );
        }
        let total = (r.access_limit.is_none() && r.one_other.is_none()).then_some(r.total);
        (r.breach_server(), r.index, total)
    }
}

fn start_access(g: &mut Game, uid: Uid, choice: Option<Choice>) -> Result<()> {
    g.runner_state.required_trash = None;
    // Capture the audience before an observer can leave play while resolving.
    let card = crate::Source::from(g.piece(uid).ok_or("Missing access target")?);
    g.accessed_turn = Some(g.serial);
    // A nested access contributes to the enclosing run, never to an older
    // run suspended while a new one is in progress.
    // Count actual deck accesses here, after any fee, not selected
    // breach slots. A direct access can read the same card again.
    let from_rd = g.corp.deck.iter().any(|p| p.uid == uid);
    if !from_rd
        && g.corp.hand.iter().any(|p| p.uid == uid)
        && let Some(breach) = g.run.as_mut().and_then(|r| r.breach_at_mut("hq"))
        && !breach.seen_hq.contains(&uid)
    {
        breach.seen_hq.push(uid);
    }
    let mut scope = g.run.as_mut();
    while let Some(run) = scope {
        run.actual_accesses = run.actual_accesses.checked_add(1).ok_or("Access limit")?;
        if from_rd {
            run.rd_accessed = run.rd_accessed.checked_add(1).ok_or("Access limit")?;
        }
        if !run.interrupted.is_some_and(|i| i.during_run) {
            break;
        }
        scope = run.suspended.as_deref_mut();
    }
    let print = card.print;
    let kind = print.card().kind;
    if g.run.as_ref().is_some_and(|r| r.archived_copies.is_some())
        && g.corp.discard.iter().any(|p| p.uid == uid)
        && observes_archive(g, active(g)?, print)
    {
        current(g)?
            .archived_copies
            .as_mut()
            .ok_or("Missing access record")?
            .push(print);
    }
    // The waiver expires on access, even if this copy cannot be stolen.
    if kind == Kind::Agenda
        && let Some(run) = &mut g.run
        && let Some(index) = run
            .free_steals
            .iter()
            .position(|&(named, _)| named == print)
    {
        run.free_steals.remove(index);
        let p = g.piece(uid).ok_or("Missing access target")?;
        if !g.cannot_steal(p, &g.steal_taxes(p)) {
            prior::remember(g, uid, Choice::Steal, true)?;
            return complete_steal(g, uid);
        }
    }
    let public = g
        .corp_sources()
        .filter_map(|p| definition(p.id))
        .any(|d| d.modifiers.contains(&Modifier::RevealAccessKind(kind)));
    g.revealed_access = public.then_some(uid);
    // A public Archives card teaches nothing new. A hidden HQ, R&D or
    // installed card does, even if a reaction removes it immediately.
    if g.piece(uid).is_some_and(|p| !p.faceup && !p.rezzed) || !access_visible(g, Side::Corp) {
        g.disclose();
    }
    let accessed = if g.activity.is_some() {
        let (from, index, total) = g.access_position(uid);
        g.record_occurrence(crate::Occurrence::Accessed {
            card,
            direct: g.run.as_ref().is_none_or(|r| r.single_access)
                || g.runner_state
                    .aside
                    .as_ref()
                    .is_some_and(|a| a.current == Some(uid)),
            from: from.to_owned(),
            index,
            total,
            public: access_visible(g, Side::Corp),
        })
    } else {
        None
    };
    g.during_event(accessed, |g| {
        // A title removed on access bypasses the entire trigger window.
        if g.runner_state.remove_on_access.contains(&print) {
            return super::instructions::remove(g, uid);
        }
        // Hosting an agenda or replacing an access from the heap can end
        // this access before the Corp resolves its own abilities. Recheck
        // the same physical target after any suspended Runner reaction.
        let heap = !g.runner_state.access_from_heap.is_empty()
            && !g.corp.discard.iter().any(|p| p.uid == uid);
        let agenda = kind == Kind::Agenda
            && (!g.runner_state.delayed.is_empty() || g.agenda_hosts(uid).next().is_some());
        if !agenda && !heap {
            return continue_access(g, uid, choice);
        }
        g.queue
            .push(crate::effects::Task::ContinueAccess { uid, choice });
        if agenda {
            crate::runner::agenda_accessed(g, uid)?;
        }
        if heap {
            for source in g.runner_state.access_from_heap.clone().into_iter().rev() {
                if g.runner.discard.iter().any(|p| p.uid == source) {
                    g.trigger_on(source, Event::AccessFromHeap, Some(uid))?;
                }
            }
        }
        Ok(())
    })
}

pub(crate) fn continue_access(g: &mut Game, uid: Uid, choice: Option<Choice>) -> Result<()> {
    if g.accessed_card() != Some(uid) {
        return Ok(());
    }
    // Resolve an active player's marked access before scheduling
    // intrinsic card abilities. A successful trash ends this access.
    if let Some(selection) = choice
        && let Some(source) = current(g)?.trash_next_access.take()
        && !matches!(selection, Choice::Archives(_))
    {
        g.queue
            .push(crate::effects::Task::ContinueAccess { uid, choice });
        return g.effects(
            Side::Runner,
            source,
            &[Effect::Runner(trace7_cards::RunnerEffect::TrashOnAccess(
                uid,
            ))],
        );
    }
    let kind = g.piece(uid).ok_or("Missing access target")?.id.card().kind;
    access_reactions(g, uid, kind)?;
    if let Some(choice) = choice {
        return location_reactions(g, uid, choice);
    }
    // Set-aside cards do not belong to a server.
    g.trigger(uid, Event::AccessedOutsideArchives)
}

fn access_reactions(g: &mut Game, uid: Uid, kind: Kind) -> Result<()> {
    g.trigger_conditions(uid, Event::Accessed)?;
    g.trigger(uid, Event::Accessed)?;
    if kind == Kind::Agenda {
        g.trigger_current(crate::Side::Corp, Event::AgendaAccessed)?;
        g.trigger_rezzed_roots(Event::AgendaAccessed)?;
    }
    if g.runner_state.trashable_access != Some(g.serial)
        && g.piece(uid).is_some_and(|p| p.id.card().trash.is_some())
        && g.rig
            .iter()
            .chain(&g.runner.deck)
            .chain(&g.runner.hand)
            .chain(&g.runner.discard)
            .chain(&g.runner.removed)
            .any(|p| {
                definition(p.id).is_some_and(|d| {
                    d.triggers
                        .iter()
                        .any(|t| t.on == Event::FirstTrashableAccess)
                })
            })
    {
        g.runner_state.trashable_access = Some(g.serial);
        crate::runner::notify_on(g, Event::FirstTrashableAccess, Some(uid))?;
    }
    if g.run.as_ref().is_some_and(|r| !r.predictions.is_empty()) {
        crate::runner::notify_on(g, Event::PredictedAccess, Some(uid))?;
    }
    super::instructions::accessed(g, uid, kind)
}

/// Resume the same breach after an access reaction moved the card.
pub fn finish_access(g: &mut Game, uid: Uid) -> Result<()> {
    g.revealed_access = None;
    if let Some(state) = g.runner_state.aside.as_mut() {
        if state.current.take() != Some(uid) {
            return Err("Unexpected set-aside access");
        }
    } else {
        let run = current(g)?;
        if run.access != Some(uid) {
            return Err("Unexpected access target");
        }
        run.access = None;
        // Leaving play during an access trigger can close the access
        // without a decision. Do not keep a receipt from an earlier card.
        if run
            .prior_access
            .as_ref()
            .is_some_and(|a| a.index != run.index)
        {
            run.prior_access = None;
        }
        run.prevent_steal = false;
        run.open(Window::Breach);
    }
    g.record_occurrence(crate::Occurrence::AccessEnded);
    Ok(())
}

fn run_bonus(g: &Game, run: &Run, successful: bool) -> u8 {
    if !run.success_target(g) {
        return 0;
    }
    match run.spec.extra_access {
        // Fixed bonuses are granted by successful-run triggers. Memory
        // bonuses use access count, which also fires on a neutral breach.
        Access::Extra(n) => {
            if successful {
                n
            } else {
                0
            }
        }
        Access::UnusedMemory(limit) => {
            crate::runner::unused_memory(g).clamp(0, i16::from(limit)) as u8
        }
        Access::None | Access::Bottom | Access::Virus => 0,
    }
}

fn additional(g: &Game, run: &Run, server: &str, mut bonus: impl FnMut(&Piece, usize)) -> usize {
    let mut quota = 0;
    if matches!(server, "hq" | "rd") {
        quota += g
            .runner_state
            .next_main_access
            .iter()
            .filter(|(_, turn, _)| *turn == g.serial)
            .map(|(_, _, n)| usize::from(*n))
            .sum::<usize>();
        quota += usize::from(g.central_extra_access);
        quota += usize::from(run.central_access[usize::from(server == "rd")]);
    }
    let first_hq = server == "hq" && !g.breached.iter().any(|s| s == "hq");
    for card in crate::runner::active(g) {
        for &modifier in definition(card.id).into_iter().flat_map(|d| d.modifiers) {
            let n = match modifier {
                Modifier::FirstBreachHq(n) if first_hq => n,
                Modifier::ExtraCentralWhenTagged(n)
                    if matches!(server, "hq" | "rd") && g.is_tagged() =>
                {
                    n
                }
                Modifier::ExtraBreach(target, n)
                    if crate::runner::targets(g, target).any(|s| s == server) =>
                {
                    n
                }
                _ => continue,
            };
            quota += usize::from(n);
            if n > 0 && matches!(server, "hq" | "rd") {
                bonus(card, usize::from(n));
            }
        }
    }
    quota += match run.spec.extra_access {
        Access::None | Access::Bottom => 0,
        Access::Extra(_) | Access::UnusedMemory(_) => 0,
        Access::Virus => run.source.and_then(|uid| g.piece(uid)).map_or(0, |p| {
            let amount = g.viruses(p).max(0) as usize;
            if amount > 0 {
                bonus(p, amount);
            }
            amount
        }),
    };
    quota
}

/// Worst-case price of a breach, from the Runner's public information.
/// Avoid reading hidden print identities or the opponent's credit needs.
pub(crate) fn needs_access_credits(g: &Game) -> bool {
    let Some(run) = &g.run else {
        return false;
    };
    if run.locked {
        return false;
    }
    let money = available(g);
    let fee = |card: &Piece, agenda: bool| {
        if !card.rezzed && !card.faceup {
            if agenda {
                g.steal_price(5, card.advancement).max(6)
            } else {
                6
            }
        } else if card.id.card().kind == Kind::Agenda {
            if agenda { g.steal_fee(card) } else { 0 }
        } else {
            g.trash_cost(card).unwrap_or_default()
        }
    };
    let toll: i16 = g
        .server(&run.server)
        .into_iter()
        .flat_map(|s| toll::approach_offers(g, s))
        .filter_map(|(_, offer)| match offer {
            trace7_cards::ApproachOffer::Runner { credits, .. } => Some(credits),
            trace7_cards::ApproachOffer::AdvancedIce(rate) => Some(toll::advanced_price(g, rate)),
            trace7_cards::ApproachOffer::Corp { .. } => None,
        })
        .sum();
    let replacement = run.replacement(g);
    g.servers
        .iter()
        .filter(|s| routes::root_at_risk(g, run, &s.id))
        .any(|s| {
            let root = s
                .root_cards()
                .filter(|p| !p.fixed_installation())
                .filter(|p| run.access_only.is_empty() || run.access_only.contains(&p.uid))
                .map(|p| fee(p, !central(&s.id)))
                .sum::<i16>();
            let central = if !run.access_only.is_empty() {
                0
            } else if s.id == "archives" {
                g.corp
                    .discard
                    .iter()
                    .map(|p| {
                        if !p.faceup {
                            g.steal_price(5, 0)
                        } else if p.id.card().kind == Kind::Agenda {
                            g.steal_fee(p)
                        } else {
                            0
                        }
                    })
                    .sum()
            } else {
                let extra = replacement.map_or(0, |(_, extra)| usize::from(extra));
                // The breach event has not yet fired. Preview paid bonuses
                // without spending counters or reading any central card.
                let delayed = crate::runner::active(g)
                    .filter_map(|p| {
                        let (server, max) = definition(p.id)?.timing.access_for_power?;
                        (s.id == server.id())
                            .then_some((p.power.max(0) as usize).min(usize::from(max)))
                    })
                    .sum::<usize>();
                let marked =
                    usize::from(s.id == run.server && routes::marked_breach(g, run, &s.id));
                let quota = (1
                    + delayed
                    + marked
                    + additional(g, run, &s.id, |_, _| {})
                    + usize::from(run_bonus(g, run, true))
                    + extra)
                    .min(central_pile(g, &s.id).len());
                g.steal_price(5, 0).max(6).saturating_mul(quota as i16)
            };
            root.saturating_add(central).saturating_add(toll) > money
        })
}

pub(super) fn begin(g: &mut Game) -> Result<()> {
    if !active(g)?.off_run() && (routes::replace(g)? || crate::resource::replace(g)?) {
        return Ok(());
    }
    current(g)?.archive_uses.clear();
    let mut quota = 1;
    if let Some((target, extra)) = active(g)?.replacement(g) {
        let source = active(g)?.source.ok_or("Missing breach source")?;
        g.record_breach_replacement(source, Some(target));
        current(g)?.breach_target = Some(target);
        if extra > 0 {
            g.record_reminder(crate::Occurrence::ExtraAccess(usize::from(extra)));
        }
        quota += usize::from(extra);
    }
    let run = active(g)?;
    let mut passive = Vec::new();
    quota += additional(g, run, run.breach_server(), |card, n| {
        if g.activity.is_some() {
            passive.push((crate::Source::from(card), n));
        }
    });
    if matches!(run.breach_server(), "hq" | "rd") {
        let n = run_bonus(g, run, run.successful);
        quota += usize::from(n);
        if n > 0 {
            g.record_reminder(crate::Occurrence::ExtraAccess(usize::from(n)));
        }
        g.runner_state.next_main_access.clear();
    }
    for (source, amount) in passive {
        g.record_modifier(
            crate::Cause::CardOnly(source),
            crate::Occurrence::ExtraAccess(amount),
        );
    }
    let run = active(g)?;
    let site = g
        .server(run.breach_server())
        .ok_or("Attacked server disappeared")?;
    let mut income = Vec::new();
    for p in site
        .root
        .iter()
        .filter(|p| p.rezzed && !g.suppressed(p.uid))
    {
        for modifier in definition(p.id).into_iter().flat_map(|d| d.modifiers) {
            if let Modifier::ExtraAccessForIncome { extra, per_access } = *modifier {
                quota += usize::from(extra);
                income.push((p.uid, run.index, per_access));
            }
        }
    }
    let one_other = run
        .root_modifier(g, Modifier::LimitOtherAccess)
        .map(|p| (p.uid, p.id));
    let server = run.breach_server().to_owned();
    if let Some(m) = &mut g.mission {
        m.begin_breach(g.corp.discard.len());
    }
    quota += g.begin_raid_breach(&server)?;
    g.breached.push(server);
    let observed = g
        .rig
        .iter()
        .any(|p| p.faceup && g.matches_trigger(p, Event::CleanBreach));
    let run = current(g)?;
    run.active_breach = Some(Active::default());
    run.one_other = one_other;
    run.prior_access = None;
    run.clean_breach = observed;
    run.declines.clear();
    run.continuing_picks = false;
    run.breached_target |= run.breach_server() == run.server;
    run.remaining += quota;
    run.breach_income = income;
    routes::begin(g)
}

pub(super) fn unseen<'a>(
    cards: impl IntoIterator<Item = &'a Piece>,
    run: &'a Run,
) -> impl Iterator<Item = &'a Piece> {
    let only = run
        .one_other
        .filter(|&(uid, _)| run.visited.iter().any(|&seen| seen != uid));
    cards.into_iter().filter(move |p| {
        let decision = run
            .active_breach
            .as_ref()
            .and_then(|b| b.new_roots.iter().find(|d| d.handle == p.handle));
        only.is_none_or(|(uid, _)| p.uid == uid)
            && decision.map_or_else(|| !run.visited.contains(&p.uid), |d| d.include)
            && (run.access_only.is_empty() || run.access_only.contains(&p.uid))
    })
}

fn root_choices<'a>(
    g: &'a Game,
    run: &'a Run,
    site: &'a crate::Server,
) -> impl Iterator<Item = Choice> {
    unseen(site.root_cards(), run)
        .filter(|p| !p.fixed_installation() && !g.runner_state.no_access.contains(&p.uid))
        .map(|p| Choice::Root(p.uid))
}

fn central_pile<'a>(g: &'a Game, server: &str) -> &'a [Piece] {
    match server {
        "hq" => &g.corp.hand,
        "rd" => &g.corp.deck,
        _ => &[],
    }
}

fn complete(g: &mut Game) -> Result<()> {
    let run = current(g)?;
    run.active_breach = None;
    let total = run.index;
    for (uid, start, rate) in std::mem::take(&mut run.breach_income) {
        let accessed =
            i16::try_from(total.saturating_sub(start)).map_err(|_| "Access count overflow")?;
        if accessed > 0 {
            g.start_card(uid);
            g.card_gain(
                uid,
                Side::Corp,
                rate.checked_mul(accessed).ok_or("Credit limit")?,
            )?;
        }
    }
    g.start_rule(crate::Rule::Run);
    let clean = std::mem::take(&mut current(g)?.clean_breach);
    let run = active(g)?;
    let after = run.source.filter(|&uid| {
        !run.off_run()
            && run.success_target(g)
            && g.piece(uid)
                .is_some_and(|p| g.matches_trigger(p, Event::AfterAttackedBreach))
    });
    if clean || after.is_some() {
        // Nested accesses temporarily suspend this run. The earlier
        // clean-breach reaction must resolve before the extras.
        g.queue.push(crate::effects::Task::FinishBreach);
        if let Some(uid) = after {
            g.trigger(uid, Event::AfterAttackedBreach)?;
        }
        if clean {
            crate::runner::notify(g, Event::CleanBreach)?;
        }
        return Ok(());
    }
    finish(g)
}

pub(super) fn next(g: &mut Game) -> Result<()> {
    let r = active(g)?;
    if r.single_access {
        return finish(g);
    }
    if let Some(left) = r.direct_accesses {
        if left == 0 || r.breaks.no_access || r.access_limit.is_some_and(|max| r.index >= max) {
            return finish(g);
        }
        let mut choices = Vec::new();
        if let Some(site) = g.server(&r.server) {
            choices.extend(root_choices(g, r, site));
        }
        if r.server == "archives" {
            choices.extend(unseen(&g.corp.discard, r).map(|p| Choice::Archives(p.uid)));
        }
        let hidden = unseen(central_pile(g, &r.server), r)
            .take(usize::from(left))
            .count();
        let total = r.index + usize::from(left).min(choices.len() + hidden);
        if hidden > 0 {
            choices.push(Choice::Central);
        }
        if choices.is_empty() {
            return finish(g);
        }
        let r = current(g)?;
        r.total = total;
        r.open(Window::SelectAccess);
        r.focus = r.source;
        r.choices = choices;
        return Ok(());
    }
    if r.breaks.no_access || r.access_limit.is_some_and(|max| r.index >= max) {
        return complete(g);
    }
    let mut choices = Vec::new();
    if !r.interrupted.is_some_and(|resume| resume.skip_root)
        && let Some(site) = g.server(r.breach_server())
    {
        choices.extend(root_choices(g, r, site));
    }
    if r.breach_server() == "archives" {
        // The full breach is authoritative, including every public discard.
        // Automation may choose a legal target, never bypass its reactions.
        choices.extend(unseen(&g.corp.discard, r).map(|p| Choice::Archives(p.uid)));
    }
    let hidden = unseen(central_pile(g, r.breach_server()), r)
        .take(r.remaining)
        .count();
    // Apply any reduction to the whole breach. The Runner may choose any
    // eligible card until the only cards left are those to skip.
    let left = (choices.len() + hidden).saturating_sub(r.access_penalty);
    if r.access_penalty != 0 && left == 0 {
        return complete(g);
    }
    let total = r.index + left;
    // A final faceup card may still have a replacement or an access tool.
    // We are between access windows here. The order menu itself only
    // exists after entering SelectAccess, so test the breach constraints.
    let keep = r.continuing_picks
        && g.can_group_archives()
        && matches!(choices.as_slice(),[Choice::Archives(uid)] if g.piece(*uid).is_some_and(|p|p.faceup));
    if hidden > 0 {
        choices.push(Choice::Central);
    }
    let run = current(g)?;
    run.total = total;
    match choices.as_slice() {
        [] => complete(g),
        &[one] if !keep => access(g, one),
        _ => {
            run.open(Window::SelectAccess);
            run.choices = choices;
            Ok(())
        }
    }
}

pub(super) fn options(g: &Game, r: &Run, out: &mut Vec<Action>) {
    use Action::Encounter;
    if r.phase == Window::SelectAccess {
        out.extend(r.choices.iter().copied().map(Encounter));
        return;
    }
    if let Some(cost) = &r.grip {
        out.extend(cost.remaining(&g.runner.hand).map(Action::Select));
        return;
    }
    card_options(g, out);
}

fn trashes_accessed_card(choice: Choice) -> bool {
    matches!(
        choice,
        Choice::Trash(_)
            | Choice::FreeTrash(_)
            | Choice::TrashWithStealth { .. }
            | Choice::TrashWithVirus(_)
            | Choice::TrashWithGrip { .. }
            | Choice::TrashToDraw { .. }
    )
}

fn card_options(g: &Game, out: &mut Vec<Action>) {
    let start = out.len();
    use Action::Encounter;
    let Some(p) = g.accessed_card().and_then(|uid| g.piece(uid)) else {
        return;
    };
    let c = p.id.card();
    let discard = g.corp.discard.iter().any(|q| q.uid == p.uid);
    let blocked = g.runner_trash_blocked(p);
    let grip = usize::from(g.trash_grip(p));
    // A mandatory free trash replaces even a free steal, but only if
    // that tool can be used and every additional cost can be paid.
    if !blocked
        && grip <= g.runner.hand.len()
        && g.run.as_ref().is_some_and(|r| r.rd_accessed == 1)
        && g.corp.deck.iter().any(|q| q.uid == p.uid)
    {
        out.extend(
            g.rig
                .iter()
                .filter(|tool| {
                    tool.faceup
                        && !g.source_disabled(tool)
                        && definition(tool.id)
                            .is_some_and(|d| d.modifiers.contains(&Modifier::MandatoryTrashFirstRd))
                })
                .map(|tool| Encounter(Choice::FreeTrash(tool.uid))),
        );
        if out.len() > start {
            return;
        }
    }
    if blocked {
        out.push(Encounter(Choice::Leave));
    } else if c.kind == Kind::Agenda {
        let quote = g.steal_quote(p);
        let restricted = g.cannot_steal(p, &quote.taxes);
        if !restricted && quote.payable(g) {
            out.push(Encounter(Choice::Steal));
        }
        if restricted
            || quote.fee > 0
            || quote.clicks > 0
            || quote.net > 0
            || quote.taxes.grip > 0
            || quote.card_cost.is_some()
        {
            out.push(Encounter(Choice::Leave));
        }
    } else {
        out.push(Encounter(Choice::Leave));
        if let Some(cost) = g.trash_cost(p)
            && cost <= crate::pay::trash(g)
            && grip <= g.runner.hand.len()
            && !discard
        {
            // The first trashable access can require the basic payment.
            // A tool is still usable when that payment is unaffordable.
            if g.runner_state.required_trash == Some(p.uid) {
                out.truncate(start);
                out.push(Encounter(Choice::Trash(cost)));
                return;
            }
            out.push(Encounter(Choice::Trash(cost)));
        }
    }
    out.extend(
        g.hosts_on_access(p)
            .map(|(uid, cost)| Encounter(Choice::HostAccess { uid, cost })),
    );
    if !discard {
        let actor = &g.runner.identity;
        if c.kind != Kind::Agenda
            && !blocked
            && grip <= g.runner.hand.len()
            && actor.used != Some(g.serial)
            && !g.suppressed(actor.uid)
            && definition(actor.id).is_some_and(|d| {
                d.modifiers
                    .contains(&Modifier::AccessTrashForPrintedCostInViruses)
            })
            && crate::runner::virus::board(g)
                .map(|p| i32::from(p.virus))
                .sum::<i32>()
                >= i32::from(c.cost.unwrap_or_default())
        {
            out.push(Encounter(Choice::TrashWithVirus(actor.uid)));
        }
        for tool in g
            .rig
            .iter()
            .filter(|p| p.faceup && p.used != Some(g.serial))
        {
            let Some(d) = definition(tool.id) else {
                continue;
            };
            for modifier in d.modifiers {
                if *modifier == Modifier::RemoveForTrashPrice
                    && !g.source_disabled(tool)
                    && let Some(cost) = g.trash_cost(p)
                    && cost <= crate::pay::ability(g, tool.uid)
                {
                    out.push(Encounter(Choice::RemoveAccess {
                        uid: tool.uid,
                        cost,
                    }));
                }
                if let Modifier::TrashToAccessTrashDraw(count) = *modifier
                    && !blocked
                    && grip <= g.runner.hand.len()
                    && c.kind != Kind::Agenda
                {
                    out.push(Encounter(Choice::TrashToDraw {
                        uid: tool.uid,
                        count,
                    }));
                }
                if *modifier == Modifier::StealthTrashForPower
                    && tool.power > 0
                    && !blocked
                    && !g.source_disabled(tool)
                    && grip <= g.runner.hand.len()
                    && let Some(cost) = c.cost
                    && cost <= crate::pay::stealth(g, tool.uid)
                {
                    out.push(Encounter(Choice::TrashWithStealth {
                        uid: tool.uid,
                        cost,
                    }));
                }
                if *modifier == Modifier::AccessTrashWithVirus
                    && !blocked
                    && grip <= g.runner.hand.len()
                    && g.viruses(tool) > 0
                {
                    out.push(Encounter(Choice::TrashWithVirus(tool.uid)));
                }
                if let Modifier::AccessTrashWithGrip(count) = *modifier
                    && (!blocked || d.modifiers.contains(&Modifier::PayUnderTrashProhibition))
                    && g.runner.hand.len() >= usize::from(count) + grip
                {
                    out.push(Encounter(Choice::TrashWithGrip {
                        uid: tool.uid,
                        count,
                    }));
                }
            }
        }
    }
    // Unlike a once-per-turn installed tool, an event may pay for
    // several cards during the same multiaccess.
    if !blocked
        && !discard
        && let Some(source) = g
            .run
            .as_ref()
            .and_then(|r| r.source)
            .and_then(|uid| g.piece(uid))
        && source.id.card().kind == Kind::Event
        && let Some(d) = definition(source.id)
    {
        for modifier in d.modifiers {
            if let Modifier::AccessTrashWithGrip(count) = *modifier
                && g.runner.hand.len() >= grip + usize::from(count)
            {
                out.push(Encounter(Choice::TrashWithGrip {
                    uid: source.uid,
                    count,
                }));
            }
        }
    }
    if !blocked
        && !discard
        && grip <= g.runner.hand.len()
        && !g.named_cards.is_empty()
        && !g
            .server("archives")
            .is_some_and(|s| s.root.iter().any(|q| q.uid == p.uid))
    {
        for source in g
            .rig
            .iter()
            .filter(|q| q.faceup && g.named_cards.contains(&(q.uid, p.id)))
        {
            if !g.source_disabled(source)
                && definition(source.id).is_some_and(|d| {
                    d.modifiers
                        .iter()
                        .any(|m| matches!(m, Modifier::TrashNamedOnAccess(_)))
                })
            {
                out.push(Encounter(Choice::FreeTrash(source.uid)));
            }
        }
    }
    // The event belongs to this particular run. Root accesses never
    // consume the first hand-card opportunity, even on a multiaccess.
    if !blocked
        && !discard
        && grip <= g.runner.hand.len()
        && let Some(run) = g.run.as_ref()
        && let Some(source) = run.source.and_then(|uid| g.piece(uid))
        && definition(source.id).is_some_and(|d| {
            d.modifiers.iter().any(|m| {
                matches!(
                    m,Modifier::FreeAccessTrash{first_hq} if !first_hq ||
                        (run.hq_accessed==1 && g.corp.hand.iter().any(|q|q.uid==p.uid))
                )
            })
        })
    {
        out.push(Encounter(Choice::FreeTrash(source.uid)));
    }
    // An installed card may require any legal trash, including a tool.
    // Hosting it or removing it from the game is not a trash.
    if definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::TrashRequired))
        && !g.suppressed(p.uid)
        && g.servers
            .iter()
            .any(|s| s.root.iter().any(|q| q.uid == p.uid))
    {
        let trashes = |a: &Action| matches!(a, Encounter(choice) if trashes_accessed_card(*choice));
        if out[start..].iter().any(trashes) {
            out.extract_if(start.., |a| !trashes(a)).for_each(drop);
        }
    }
}

pub(super) fn apply(g: &mut Game, choice: Choice) -> Result<()> {
    if let Some(run) = g.run.as_ref().filter(|r| r.phase == Window::SelectAccess) {
        if let Choice::SkipFaceup(_) = choice {
            return g.apply_declines(g.archive_declines(&[Action::Encounter(choice)])?);
        }
        if !run.continuing_picks && g.starts_archive_order(run) {
            current(g)?.continuing_picks = true;
        }
        return access(g, choice);
    }
    let uid = g.accessed_card().ok_or("Missing access")?;
    prior::remember(g, uid, choice, false)?;
    if trashes_accessed_card(choice) {
        let target = g.piece(uid).ok_or("Missing trash target")?;
        let grip = g.trash_grip(target);
        if grip > 0 {
            g.pay_grip_cost(grip, vec![target.into()])?;
        }
    }
    if let Choice::RemoveAccess { uid: source, cost } = choice {
        g.queue.push(crate::effects::Task::RemoveAccess {
            source,
            target: uid,
        });
        return crate::pay::ability_pay(g, source, cost);
    }
    if let Choice::TrashWithStealth { uid: source, cost } = choice {
        // Credit spending can open a new choice. Retain the original
        // physical access until the counter and trash have both resolved.
        g.queue.push(crate::effects::Task::PowerTrashAccess {
            source,
            target: uid,
            credits: cost,
        });
        return g.pay_for(crate::PaymentReason::PowerAndStealth(source), |g| {
            crate::pay::stealth_pay(g, source, cost)
        });
    }
    if let Choice::TrashWithVirus(source) = choice {
        use crate::runner::virus::{Then, spend};
        g.piece_mut(source).ok_or("Missing access ability")?.used = Some(g.serial);
        if source == g.runner.identity.uid {
            let count = g
                .piece(uid)
                .and_then(|p| p.id.card().cost)
                .unwrap_or_default();
            return crate::runner::virus::spend_board(
                g,
                source,
                u8::try_from(count).map_err(|_| "Invalid virus cost")?,
                Then::TrashAccess(uid),
            );
        }
        return spend(g, source, 1, Then::TrashAccess(uid));
    }
    if let Choice::TrashWithGrip { uid, count } = choice {
        let payment = Payment {
            count,
            selected: Vec::new(),
        };
        let serial = g.serial;
        let source = g.piece_mut(uid).ok_or("Missing access ability")?;
        if source.id.card().kind != Kind::Event {
            source.used = Some(serial);
        }
        if let Some(state) = g.runner_state.aside.as_mut() {
            state.grip = Some(payment);
            return g.ask(
                Side::Runner,
                Side::Runner,
                uid,
                Effect::Aside(trace7_cards::selection::Aside::Grip),
            );
        }
        let run = current(g)?;
        run.open(Window::GripCost);
        run.focus = Some(uid);
        run.grip = Some(payment);
        return Ok(());
    }
    if choice == Choice::Steal {
        let p = g.piece(uid).ok_or("Missing agenda")?;
        let taxes = g.steal_taxes(p);
        if g.cannot_steal(p, &taxes) {
            return Err("Cannot steal this agenda");
        }
        let fee = g.steal_fee_with(p, taxes.credits);
        let purpose = crate::PaymentReason::Steal {
            card: p.into(),
            public: access_visible(g, Side::Corp),
        };
        if taxes.clicks > 0 {
            g.spend(Side::Runner, taxes.clicks)?;
        }
        g.pay_grip_cost(taxes.grip, taxes.grip_sources)?;
        // Spending non-pool credits may interrupt the steal. Keep the
        // accessed agenda in its original zone until those reactions end.
        if taxes.net == 0 && fee > 0 {
            g.queue.push(crate::effects::Task::PayPrintedSteal(uid));
            return crate::pay::pay_receipt(g, fee, purpose);
        }
        crate::pay::pay_receipt(g, fee, purpose)?;
        if taxes.net > 0 {
            // This is a separate damage event from a printed cost. Its
            // reactions resolve before paying any cost on the agenda.
            g.queue.push(crate::effects::Task::PayPrintedSteal(uid));
            return g.damage_cost(usize::from(taxes.net), trace7_cards::behavior::Damage::Net);
        }
        return pay_printed(g, uid);
    }
    if let Choice::HostAccess { uid: source, cost } = choice {
        // A payment observer can interrupt the debit. The accessed card
        // stays in its original zone until that window has resolved.
        g.start_card(source);
        g.queue.push(crate::effects::Task::PaidAccessHost {
            target: uid,
            source,
        });
        return crate::pay::ability_pay(g, source, cost);
    }
    if choice == Choice::Leave {
        return leave_access(g, uid, None);
    }
    if let Choice::Trash(cost) = choice {
        // Debit against the same physical card used to quote the cost.
        // Closing access first removes asset- and installation-only funds
        // when the split is revalidated, including on a saved payment.
        let card = g.piece(uid).ok_or("Missing trash target")?;
        let purpose = crate::PaymentReason::Trash {
            card: card.into(),
            public: access_visible(g, Side::Corp),
        };
        // Keep the paid-for copy installed during reactions to the
        // payment, even if that copy is itself a payment observer.
        g.queue.push(crate::effects::Task::PaidAccessTrash(uid));
        return crate::pay::pay_receipt(g, cost, purpose);
    }
    finish_access(g, uid)?;
    match choice {
        Choice::FreeTrash(source) => {
            // A replacement destination does not undo a successful trash.
            // Resolve the reward after any reactions on the accessed card.
            if let Some(amount) = g
                .piece(source)
                .and_then(|p| definition(p.id))
                .and_then(|d| {
                    d.modifiers.iter().find_map(|m| match m {
                        Modifier::TrashNamedOnAccess(n) => Some(*n),
                        _ => None,
                    })
                })
                && g.piece(uid).is_some_and(|p| !p.immune_to_trash())
            {
                g.effects(
                    Side::Runner,
                    source,
                    &[Effect::Runner(trace7_cards::RunnerEffect::Power(amount))],
                )?;
            }
            trash(g, uid)
        }
        Choice::TrashToDraw { uid: source, count } => {
            g.trash_as_cost(source)?;
            g.effects(Side::Runner, source, &[Effect::Draw(count)])?;
            trash(g, uid)
        }
        _ => Err("Invalid access action"),
    }
}

pub(crate) fn pay_printed(g: &mut Game, uid: Uid) -> Result<()> {
    let p = g.piece(uid).ok_or("Missing agenda")?;
    let clicks = g.steal_clicks(p);
    let net = g.steal_net(p);
    let shuffle = g.steal_shuffle(p);
    let trash = g.steal_trash(p);
    if clicks > 0 {
        g.spend(Side::Runner, clicks)?;
    }
    if let Some((count, _)) = shuffle {
        if g.rig.len() < usize::from(count) {
            return Err("Not enough installed cards");
        }
        g.queue.push(crate::effects::Task::CompleteSteal(uid));
        return g.ask(
            Side::Runner,
            Side::Corp,
            uid,
            Effect::Corp(trace7_cards::CorpEffect::ShuffleInstalledForSteal(count)),
        );
    }
    if trash.is_some() {
        g.queue.push(crate::effects::Task::CompleteSteal(uid));
        return g.ask(
            Side::Runner,
            Side::Corp,
            uid,
            Effect::Corp(trace7_cards::CorpEffect::SelectCards(
                trace7_cards::Selection::PayTrash,
            )),
        );
    }
    if net > 0 {
        // The unpreventable cost can still trigger a damage reaction.
        // Keep the card under access until those choices resolve.
        g.queue.push(crate::effects::Task::CompleteSteal(uid));
        return g.damage_cost(usize::from(net), trace7_cards::behavior::Damage::Net);
    }
    complete_steal(g, uid)
}

pub(crate) fn complete_steal(g: &mut Game, uid: Uid) -> Result<()> {
    finish_access(g, uid)?;
    g.mission_collect(uid);
    if let Some(run) = &mut g.run {
        run.stolen = true;
        run.clean_breach = false;
    }
    g.steal(uid)
}

pub(super) fn select(g: &mut Game, uid: Uid) -> Result<()> {
    let payment = if let Some(state) = &mut g.runner_state.aside {
        &mut state.grip
    } else {
        &mut g.run.as_mut().ok_or("Missing access")?.grip
    };
    let cost = payment.as_mut().ok_or("Missing grip cost")?;
    cost.selected.push(uid);
    if cost.selected.len() != usize::from(cost.count) {
        return Ok(());
    }
    let paid = payment.take().ok_or("Missing grip cost")?;
    let uid = g.accessed_card().ok_or("Missing access")?;
    finish_access(g, uid)?;
    for card in paid.selected {
        g.trash_as_cost(card)?;
    }
    // Under a prohibition the Runner may still pay the cost.
    if g.piece(uid).is_some_and(|p| !g.runner_trash_blocked(p)) {
        trash(g, uid)?;
    }
    Ok(())
}

pub(crate) fn leave_access(g: &mut Game, uid: Uid, host: Option<Uid>) -> Result<()> {
    if g.accessed_card() != Some(uid) {
        return Err("The accessed card changed during a payment");
    }
    // Access-end reactions inspect the original zone. They may still
    // need this exact card to reveal it after it has moved to a host.
    let pending = crate::runner::access_left(g, uid)?;
    if let Some(source) = host {
        g.host_corp(uid, source)?;
    }
    if pending {
        Ok(())
    } else {
        finish_access(g, uid)
    }
}

pub(crate) fn trash_after_payment(g: &mut Game, uid: Uid) -> Result<()> {
    if g.accessed_card() != Some(uid) {
        return Err("Access ended before paying the counter");
    }
    finish_access(g, uid)?;
    trash(g, uid)
}

fn trash(g: &mut Game, uid: Uid) -> Result<()> {
    // Only the Runner trashing the revealed, active upgrade during
    // access can leave a lasting rule. Keep the original server.
    if !active(g)?.off_run()
        && let Some(p) = g.piece(uid)
        && p.rezzed
        && !g.suppressed(uid)
        && let Some(site) = g
            .servers
            .iter()
            .find(|s| s.root.iter().any(|q| q.uid == uid))
        && definition(p.id).is_some_and(|d| d.persists_after_access_trash())
    {
        let entry = (site.id.clone(), crate::Source::from(p));
        current(g)?.lingering.push(entry);
    }
    if let Some(run) = &mut g.run {
        run.clean_breach = false;
    }
    g.mission_collect(uid);
    let priced = g
        .piece(uid)
        .is_some_and(|p| p.id.card().trash.unwrap_or(0) > 0);
    // Record where this copy was accessed before trashing it moves it to Archives.
    let central = g
        .corp
        .hand
        .iter()
        .chain(&g.corp.deck)
        .chain(&g.corp.discard)
        .any(|p| p.uid == uid);
    g.trash_accessed(uid)?;
    if !g.corp.discard.iter().any(|p| p.uid == uid) {
        prior::did_not_trash(g, uid);
    }
    crate::runner::access_trash(g, uid, priced, central)
}

/// Charge only a card physically installed in a remote root. A
/// replacement access can be from a different server than the run.
fn root_fee(g: &Game, uid: Uid) -> i16 {
    let identity = &g.corp.identity;
    let fee: i16 = definition(identity.id)
        .into_iter()
        .flat_map(|d| d.modifiers)
        .filter_map(|m| match *m {
            Modifier::RemoteAccessCost(n) => Some(n),
            _ => None,
        })
        .sum();
    if fee > 0 && !g.suppressed(identity.uid) && g.remote_roots().any(|p| p.uid == uid) {
        fee
    } else {
        0
    }
}

pub(super) fn pay_access(g: &mut Game, uid: Uid, price: i16, accept: bool) -> Result<()> {
    if !accept {
        current(g)?.open(Window::Breach);
        return Ok(());
    }
    if price != root_fee(g, uid) {
        return Err("Invalid access fee");
    }
    crate::pay::demand(g, price)?;
    reveal(g, Choice::Root(uid), uid)
}

pub(super) fn access(g: &mut Game, choice: Choice) -> Result<()> {
    let run = active(g)?;
    if choice == Choice::Central
        && run.breach_server() == "hq"
        && let Some(index) = run
            .first_hq
            .and_then(|first| unseen(&g.corp.hand, run).position(|p| p.uid == first))
    {
        return access_at(g, choice, Some(index));
    }
    if choice == Choice::Central
        && run.breach_server() == "hq"
        && let Some(source) = run.hq_selector
    {
        return g.ask(
            Side::Corp,
            Side::Corp,
            source,
            Effect::Corp(trace7_cards::CorpEffect::ChooseHqAccess),
        );
    }
    access_at(g, choice, None)
}

// Only the Corp's private menu receives HQ UIDs. Restore reconstructs the
// candidates from the same live zones, restrictions and per-breach cursor.
pub(crate) fn hq_candidates(g: &Game) -> impl Iterator<Item = Uid> + '_ {
    g.run
        .iter()
        .filter(|run| run.hq_selector.is_some() && run.remaining > 0 && run.breach_server() == "hq")
        .flat_map(|run| unseen(&g.corp.hand, run))
        .map(|p| p.uid)
}

pub(crate) fn select_hq(g: &mut Game, uid: Uid) -> Result<()> {
    let index = hq_candidates(g)
        .position(|candidate| uid == candidate)
        .ok_or("Invalid HQ access")?;
    access_at(g, Choice::Central, Some(index))
}

pub(super) fn access_at(g: &mut Game, choice: Choice, selected: Option<usize>) -> Result<()> {
    let r = active(g)?;
    let uid = match choice {
        Choice::Root(uid) | Choice::Archives(uid) => uid,
        Choice::Central => {
            let index = if r.breach_server() == "hq" {
                let count = unseen(&g.corp.hand, r).count();
                if count == 0 {
                    return Err("Empty HQ");
                }
                selected.unwrap_or_else(|| g.random(count))
            } else if let Some(index) = selected {
                index
            } else if r.successful
                && r.spec.extra_access == Access::Bottom
                && r.breach_server() == "rd"
            {
                unseen(&g.corp.deck, r)
                    .count()
                    .checked_sub(1)
                    .ok_or("Empty R&D")?
            } else {
                0
            };
            let r = active(g)?;
            let uid = unseen(central_pile(g, r.breach_server()), r)
                .nth(index)
                .ok_or("Missing central access")?
                .uid;
            let r = current(g)?;
            r.remaining = r
                .remaining
                .checked_sub(1)
                .ok_or("No remaining central access")?;
            uid
        }
        _ => return Err("Invalid access slot"),
    };
    if matches!(choice, Choice::Archives(_)) && crate::runner::archive_replacements(g, uid)? {
        return Ok(());
    }
    enter_slot(g, choice, uid)
}

pub(super) fn enter_slot(g: &mut Game, choice: Choice, uid: Uid) -> Result<()> {
    // Consume the inclusion before a fee or an access trigger can interrupt.
    // Reinstalling this copy again gets its own decision.
    if matches!(choice, Choice::Root(_))
        && let Some(active) = g.run.as_mut().and_then(|r| r.active_breach.as_mut())
        && !active.new_roots.is_empty()
        && let Some(p) = g
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .find(|p| p.uid == uid)
    {
        active.new_roots.retain(|d| d.handle != p.handle);
    }
    let run = current(g)?;
    if let Some(left) = &mut run.direct_accesses {
        *left = left.checked_sub(1).ok_or("No direct access remaining")?;
    }
    run.index += 1;
    if choice == Choice::Central && run.breach_server() == "hq" {
        run.hq_accessed += 1;
    }
    run.visited.push(uid);
    if let Some(scope) = run.interrupted.and_then(|i| i.access_scope) {
        g.queue.resume(Some(scope));
    } else if !run.single_access {
        g.start_rule(crate::Rule::Access);
    }
    if matches!(choice, Choice::Root(_)) {
        let price = root_fee(g, uid);
        if price > 0 {
            current(g)?.prior_access = None;
            // Consume the slot but do not expose a face or record an
            // access until its fee has actually been paid.
            if available(g) >= price {
                current(g)?.open(Window::RootFee { uid, price });
            } else {
                current(g)?.open(Window::Breach);
            }
            return Ok(());
        }
    }
    reveal(g, choice, uid)
}

fn reveal(g: &mut Game, choice: Choice, uid: Uid) -> Result<()> {
    let run = current(g)?;
    run.open(Window::Access);
    run.access = Some(uid);
    run.prevent_steal = false;
    g.raid_access(uid);
    start_access(g, uid, Some(choice))
}

fn location_reactions(g: &mut Game, uid: Uid, choice: Choice) -> Result<()> {
    // Accessing a root of Archives still counts as an installed access.
    if !matches!(choice, Choice::Archives(_)) {
        g.trigger(uid, Event::AccessedOutsideArchives)?;
    }
    if choice == Choice::Central && active(g)?.breach_server() == "rd" {
        g.trigger(uid, Event::AccessedFromRd)?;
    }
    if !matches!(choice, Choice::Root(_)) {
        g.trigger(uid, Event::AccessedUninstalled)?;
    }
    if let Choice::Root(_) = choice {
        g.piece_mut(uid).ok_or("Missing root")?.runner_seen = true;
        g.trigger(uid, Event::AccessedInstalled)?;
        if g.piece(uid)
            .is_some_and(|p| p.faceup && p.id.card().kind == Kind::Agenda)
        {
            g.trigger(g.corp.identity.uid, Event::FaceupAgendaAccessed)?;
        }
    }
    if g.runner.identity.used != Some(g.serial)
        && g.piece(uid)
            .is_some_and(|p| p.id.card().kind == Kind::Operation)
        && g.matches_trigger(&g.runner.identity, Event::FirstOperationAccess)
    {
        g.runner.identity.used = Some(g.serial);
        g.trigger_on(
            g.runner.identity.uid,
            Event::FirstOperationAccess,
            Some(uid),
        )?;
    }
    Ok(())
}

/// tests/server/legacyFlags.test.ts:8. Today's state stores the stacked
/// bonus and the remaining rez budget, not the names of the sources.
#[test]
fn a_second_save_preserves_stacked_central_bonuses_and_a_spent_ice_rez() {
    use crate::test_support::{install, restore, table};
    let mut game = table();
    let uid = install(&mut game, "ice_wall");
    let mut ice = game.server_mut("hq").unwrap().ice.pop().unwrap();
    ice.rezzed = false;
    game.server_mut("rd").unwrap().ice.push(ice);
    game.apply(crate::Action::Run("rd".into())).unwrap();
    game.central_extra_access = 4;
    game.run.as_mut().unwrap().ice_rezzes_left = Some(0);
    for _ in 0..2 {
        game = restore(&game);
        let run = game.run.as_ref().unwrap();
        for (central, n) in [("hq", 5), ("rd", 5), ("archives", 1)] {
            assert_eq!(1 + additional(&game, run, central, |_, _| {}), n);
        }
        let mut options = Vec::new();
        game.rez_options(&mut options, Some(uid));
        assert!(
            !options
                .iter()
                .any(|a| matches!(a,crate::Action::Rez{uid:target,..} if *target==uid))
        );
        assert!(!game.ice_rez_available(0));
    }
}
