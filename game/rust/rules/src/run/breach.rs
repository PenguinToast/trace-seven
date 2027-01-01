//! Keep the central quota separate from the root. Recompute the candidates
//! from live zones after every access. Only rolling HQ consumes randomness.
use super::*;
use trace7_cards::{Access, Modifier};
pub(crate) mod aside;
mod decision;
pub(crate) mod request;
pub use decision::{AccessDecision, TrashMethod};
pub(super) mod prior;
mod steal;
pub use steal::{StealBlock, StealCost, StealLimits, StealQuote, StealWindow, UnpaidStealCost};
pub(crate) use steal::{StealPart, pay_printed};

/// When a forecast applies. Two accesses can have identical steal limits
/// but different run taxes, breaker discounts or first-trash rewards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessScope {
    Access,
    Run,
    NextRun(Option<crate::PrintId>),
    NextRunnerTurn,
}

impl AccessScope {
    pub fn current_run(self) -> bool {
        matches!(self, Self::Access | Self::Run)
    }
}

/// Work earned on this access or at the end of its breach. Freeze the
/// operands now. A sibling cannot transfer them to a different window.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) enum AccessGrant {
    Steal,
    Trash,
    Remove,
    Prediction(i16),
    Breach(RunOwner, BreachRequest),
}

impl AccessGrant {
    pub(crate) fn resolve(
        self,
        g: &mut Game,
        source: crate::Source,
        target: Option<Uid>,
    ) -> Result<()> {
        let card = || {
            target
                .filter(|id| Some(*id) == g.accessed_card())
                .ok_or("Missing access target")
        };
        match self {
            Self::Breach(owner, request) => {
                if owner.is_live(g) {
                    request.open(g, source)
                } else {
                    Ok(())
                }
            }
            Self::Steal => {
                let uid = card()?;
                let p = g.piece(uid).ok_or("Missing access target")?;
                if g.cannot_steal(p, &g.steal_taxes(p)) {
                    return Ok(());
                }
                prior::begin(g, p.into(), None, 0);
                complete_steal(g, uid)
            }
            Self::Trash => g.effects(
                Side::Runner,
                source.uid,
                &[Effect::Runner(trace7_cards::RunnerEffect::TrashOnAccess(
                    card()?,
                ))],
            ),
            Self::Remove => super::instructions::remove(g, card()?),
            Self::Prediction(n) => {
                crate::effects::prediction::check_access(g, source.uid, card()?, n)
            }
        }
    }
}

/// Cost observers and replacements can suspend a breach or end its run.
/// Only the original run may consume the remaining instruction.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct BreachContinuation {
    owner: RunOwner,
    step: BreachStep,
    trash_cost: Option<crate::Source>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    retired: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum BreachStep {
    Begin,
    ExtraAccess(u8),
    Redirect {
        destination: trace7_cards::Central,
        on_success: bool,
    },
    CentralBonus(trace7_cards::Central),
    ContinueApproach,
    StopApproach(Uid),
    Settle,
    Finish,
}

impl crate::effects::Task {
    pub fn begin_breach(g: &Game) -> Result<Self> {
        BreachStep::Begin.task(g, None)
    }

    /// Capture the run before a replacement, nested access or trigger can
    /// displace it. Restoring an incomplete breach requires the same owner.
    pub fn finish_breach(g: &Game) -> Result<Self> {
        BreachStep::Finish.task(g, None)
    }
}

impl BreachStep {
    pub(super) fn task(
        self,
        g: &Game,
        trash_cost: Option<crate::Source>,
    ) -> Result<crate::effects::Task> {
        Ok(crate::effects::Task::Breach(BreachContinuation {
            owner: RunOwner::live(g).ok_or("Missing breach run")?,
            step: self,
            trash_cost,
            retired: false,
        }))
    }
}

impl BreachContinuation {
    pub(super) fn has_paid_route(&self) -> bool {
        matches!(
            self.step,
            BreachStep::Redirect { .. }
                | BreachStep::CentralBonus(_)
                | BreachStep::ContinueApproach
                | BreachStep::StopApproach(_)
        )
    }

    pub(super) fn bind_run_owner(&mut self, id: RunOwner) {
        if self.owner.same_attack(id.turn, id.visit) {
            self.owner = id;
        }
    }

    pub(crate) fn retire_sacrifice(&mut self, uid: Uid) {
        if self.trash_cost.is_some_and(|card| card.uid == uid) {
            self.retired = true;
        }
    }

    pub(crate) fn resume(mut self, g: &mut Game) -> Result<()> {
        if self.retired || RunOwner::live(g) != Some(self.owner) {
            return Ok(());
        }
        // Older saves could pause between the credit and the sacrifice.
        // Complete only the outstanding cost on the same installation.
        if let Some(card) = self.trash_cost.take() {
            if !g.rig.iter().any(|p| crate::Source::from(p) == card) {
                return Ok(());
            }
            g.queue.push(crate::effects::Task::Breach(self));
            return g.trash_as_cost(card.uid);
        }
        match self.step {
            BreachStep::Begin => begin_breach(g),
            BreachStep::ExtraAccess(count) => extra_access(g, count.into()),
            BreachStep::Redirect {
                destination,
                on_success,
            } => routes::redirect_after_payment(g, destination, on_success),
            BreachStep::CentralBonus(server) => routes::access_after_payment(g, server),
            BreachStep::ContinueApproach => toll::next(g),
            BreachStep::StopApproach(source) => toll::stop(g, source),
            BreachStep::Settle => settle_breach(g),
            BreachStep::Finish => finish(g),
        }
    }
}

/// An access consumes a copy in one zone. Trashing an Archives root,
/// for example, can make the same card available in the discard pile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Area {
    Root,
    Hand,
    Deck,
    Discard,
    /// A skip effect follows the copy even if it moves.
    Skipped,
}

/// The source of a disclosed access. A root of a central server is
/// installed, and an R&D replacement can access a card already set aside.
/// Neither consumes a position in the live pile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AccessOrigin {
    Installed,
    Hand,
    Deck,
    Archives,
    SetAside,
}

impl AccessOrigin {
    /// Only regular top-down deck accesses advance knowledge of the top of R&D.
    /// A standalone access has no breach total.
    pub fn indexed_rd(self, total: Option<usize>, bottom: bool) -> bool {
        self == Self::Deck && !bottom && total.is_some_and(|n| n > 0)
    }

    fn site(self) -> trace7_cards::combat::AccessSite {
        use trace7_cards::combat::AccessSite;
        match self {
            Self::Installed => AccessSite::Installed,
            Self::Hand => AccessSite::Other,
            Self::Deck | Self::SetAside => AccessSite::Rd,
            Self::Archives => AccessSite::Archives,
        }
    }
}

impl Area {
    fn origin(self) -> Option<AccessOrigin> {
        Some(match self {
            Self::Root => AccessOrigin::Installed,
            Self::Hand => AccessOrigin::Hand,
            Self::Deck => AccessOrigin::Deck,
            Self::Discard => AccessOrigin::Archives,
            Self::Skipped => return None,
        })
    }

    fn slot(choice: Choice, server: &str) -> Result<Self> {
        match choice {
            Choice::Root(_) => Ok(Self::Root),
            Choice::Archives(_) => Ok(Self::Discard),
            Choice::Central => Ok(Self::central(server)),
            _ => Err("Invalid access slot"),
        }
    }

    fn central(server: &str) -> Self {
        if server == "hq" {
            Self::Hand
        } else {
            Self::Deck
        }
    }
}

impl Run {
    pub(super) fn visited(&self, uid: Uid, area: Area) -> bool {
        self.breach
            .visited
            .iter()
            .any(|&(id, seen)| id == uid && (seen == area || seen == Area::Skipped))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Active {
    /// CR 7.3.8. Already earned and independent of the granting cards.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) delayed: Vec<(crate::Source, BreachRequest)>,
    /// The reduction already in force when this breach began. Earlier
    /// saves stored only the running total on the access window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) penalty: Option<usize>,
    /// The contribution already included in the quota, including zero.
    /// Older saves remember only the remaining accesses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    virus_access: Option<usize>,
    // A new installation can be chosen even if the same physical card
    // already appeared earlier in this breach. Key by installation handle.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    new_roots: Vec<RootDecision>,
    // Only a completed access confers knowledge. Keeping it in the active
    // breach prevents a second breach of HQ from inheriting old hand grants.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    seen_hq: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pending: Option<prior::Pending>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct RootDecision {
    handle: u64,
    include: bool,
}

impl Run {
    pub(super) fn access_limited(&self, g: &Game) -> bool {
        self.remaining_access_limit().is_some() || g.access_limiter().is_some()
    }

    /// A capped access sequence can end before the quoted number of slots.
    /// Use the same disclosure for the picker, board and recorded access.
    pub fn access_total(&self, g: &Game) -> Option<usize> {
        (!self.access_limited(g)).then_some(self.breach.total)
    }

    pub(super) fn bind_breach_penalty(&mut self) {
        if let Some(active) = &mut self.breach.active
            && let Some(local) = self.active.owned()
        {
            active.penalty.get_or_insert(local.access_penalty);
        }
    }

    /// Preview the next breach until it opens. An existing breach keeps
    /// its initial modifier even if a later subroutine resolves during it.
    pub(super) fn breach_penalty(&self) -> usize {
        self.breach
            .active
            .as_ref()
            .and_then(|b| b.penalty)
            .unwrap_or_else(|| self.run_effects().access_penalty)
    }

    /// The Runner chooses which cards to skip. Reserve enough for the
    /// most expensive permitted selection, with the approach toll separate.
    fn breach_reserve(&self, prices: impl Iterator<Item = i16>) -> i16 {
        let penalty = self.breach_penalty();
        let cap = self.remaining_access_limit();
        if penalty == 0 && cap.is_none() {
            return prices.fold(0, i16::saturating_add);
        }
        let mut prices: Vec<_> = prices.collect();
        let n = prices
            .len()
            .saturating_sub(penalty)
            .min(cap.unwrap_or(usize::MAX));
        prices.sort_unstable();
        prices
            .into_iter()
            .rev()
            .take(n)
            .fold(0, i16::saturating_add)
    }

    // A forced encounter or direct access can suspend the breach.
    fn breach_at_mut(&mut self, server: &str) -> Option<&mut Active> {
        if self.breach.active.is_some() && self.breach_server() == server {
            return self.breach.active.as_mut();
        }
        self.suspended.as_deref_mut()?.breach_at_mut(server)
    }

    /// Returning inspected cards to R&D makes them new access candidates
    /// even when their order was unchanged. Keep the number of accesses and
    /// the remaining quota intact, including under a suspended breach.
    pub(crate) fn returned_to_rd(&mut self, cards: &[Piece]) {
        if self.breach.active.is_some() && self.breach_server() == "rd" {
            self.breach
                .visited
                .retain(|&(id, area)| area != Area::Deck || !cards.iter().any(|p| p.uid == id));
        }
        if let Some(outer) = &mut self.suspended {
            outer.returned_to_rd(cards);
        }
    }

    pub(crate) fn known_hq(&self) -> &[Uid] {
        std::iter::successors(Some(self), |r| r.suspended.as_deref())
            .filter(|r| r.breach_server() == "hq")
            .find_map(|r| r.breach.active.as_ref())
            .map_or(&[], |breach| &breach.seen_hq)
    }

    pub(crate) fn breaching(&self, server: &str) -> bool {
        std::iter::successors(Some(self), |r| r.suspended.as_deref())
            .any(|r| r.breach.active.is_some() && r.breach_server() == server)
    }
}

impl Game {
    /// Reactions to leaving an access may themselves move the inspected
    /// card. Keep the original close below all its remaining reactions.
    /// A suspended outer breach has its own close, even for the same copy.
    pub(crate) fn defer_access_end(&mut self, uid: Uid) {
        use crate::effects::Task;
        let closing = self
            .current_instructions()
            .any(|(_, task)| matches!(task, Task::CloseAccess(card) if *card == uid));
        if !closing {
            self.queue.push(Task::CloseAccess(uid));
        }
    }

    /// The first-trash directive is private and lasts only this Runner turn.
    /// Accessing a trashable card counts even if it cannot be paid for.
    pub fn trashable_access_visible_to(&self, seat: Side) -> bool {
        seat == Side::Runner
            && self.active == Side::Runner
            && self.runner_state.this_turn.trashable_access == Some(self.serial)
    }

    pub(crate) fn include_in_breach(&mut self, uid: Uid, include: bool) -> Result<()> {
        let (server, handle) = self
            .servers
            .iter()
            .find_map(|server| {
                let p = server.root_contents().find(|p| p.uid == uid)?;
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
        let cost = self.breach.grip.as_ref()?;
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

impl Game {
    /// Currently available zero-credit alternatives for an installed
    /// non-agenda. Target restrictions and extra costs apply separately.
    pub(crate) fn access_tool_grip(&self, tool: &Piece) -> Option<u8> {
        definition(tool.id)?
            .modifiers
            .iter()
            .filter_map(|m| self.ready_trash_tool(tool, *m))
            .map(|(n, _)| n)
            .min()
    }

    fn ready_trash_tool(&self, tool: &Piece, modifier: Modifier) -> Option<(u8, Choice)> {
        if !tool.faceup || tool.used == Some(self.serial) || self.source_disabled(tool) {
            return None;
        }
        let uid = tool.uid;
        match modifier {
            Modifier::AccessTrashWithGrip(count) => {
                Some((count, Choice::TrashWithGrip { uid, count }))
            }
            Modifier::TrashToAccessTrashDraw(count) => {
                Some((0, Choice::TrashToDraw { uid, count }))
            }
            Modifier::AccessTrashWithVirus if self.viruses(tool) > 0 => {
                Some((0, Choice::TrashWithVirus(uid)))
            }
            _ => None,
        }
    }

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
        for piece in self.sample_grip(count) {
            self.place_from_hand(piece, true);
        }
        Ok(())
    }

    /// A breach replacement can leave a run open beneath a set-aside
    /// access. Only the active physical copy can be protected or paid for.
    pub fn accessed_card(&self) -> Option<Uid> {
        self.run
            .as_ref()
            .and_then(|r| r.breach.access)
            .or_else(|| self.runner_state.aside.as_ref()?.current)
    }

    /// The last permitted access can still be stolen, trashed or contested.
    /// Report no access to the seats only once that window closes.
    pub fn access_closed(&self) -> bool {
        self.accessed_card().is_none() && self.run.as_ref().is_some_and(Run::access_blocked)
    }

    /// These instructions act on the open access itself. A sibling can
    /// close it before ordering or resolution. Compare the physical copy,
    /// even if it has moved. Earned rewards (e.g. for trashing it) survive.
    pub(crate) fn access_trigger_expired(&self, event: Event, subject: Option<Uid>) -> bool {
        // A first-agenda grant carries no target on older signed orders.
        if event == Event::DelayedAgendaAccess && subject.is_none() {
            return self.accessed_card().is_none();
        }
        matches!(
            event,
            Event::Accessed
                | Event::DelayedAgendaAccess
                | Event::AgendaAccessed
                | Event::PredictedAccess
                | Event::OwnFirstNonAgenda
                | Event::OwnFirstRemoteNonAgenda
                | Event::DelayedCardAccess
                | Event::FirstOperationAccess
                | Event::FirstTrashableAccess
                | Event::LeftTrashableCard
                | Event::LeftRdCard
        ) && subject.is_some_and(|uid| self.accessed_card() != Some(uid))
    }

    /// Bind the exact accessed copy. A deferred placement always hides the
    /// face and retires the access handle, even if the run has already ended.
    pub(crate) fn bottom_accessed_rd(&mut self, defer_by: Option<Uid>) -> bool {
        let Some(target) = self.accessed_card() else {
            return false;
        };
        let Some(i) = self.corp.deck.iter().position(|p| p.uid == target) else {
            return false;
        };
        let Some(source) = defer_by else {
            self.corp.deck[i..].rotate_left(1);
            return true;
        };
        let mut card = self.take_deck_at(Side::Corp, i);
        card.faceup = false;
        card.runner_seen = false;
        self.rotate(&mut card);
        if let Some(run) = self.active_run_mut() {
            run.run_effects_mut().deferred_rd.push((source, target));
            self.corp.resolving.push(card);
        } else {
            self.corp.deck.push(card);
        }
        true
    }

    pub(crate) fn prevent_access_steal(&mut self, source: Uid) -> Result<()> {
        if self.accessed_card() != Some(source) {
            return Err("Unexpected access target");
        }
        if let Some(run) = self.run.as_mut().filter(|r| r.breach.access.is_some()) {
            run.breach.prevent_steal = true;
        } else {
            let aside = self.runner_state.aside.as_mut().ok_or("Missing access")?;
            aside.prevent_steal = true;
        }
        Ok(())
    }

    /// Each activation still pays and reveals. Protection applies once to
    /// every copy of a title. Keep prior turns for once-per-game conditions.
    pub(crate) fn protect_title_this_turn(&mut self, id: crate::PrintId) {
        let entry = (id, self.serial);
        if !self.protected_titles.contains(&entry) {
            self.protected_titles.push(entry);
        }
    }
}

/// Take the original audience from the active access, never from the new
/// location of the card, the observer asking a question or an earlier copy.
pub fn viewed_access(g: &Game, seat: Side) -> Option<&Piece> {
    if let Some(uid) = g.accessed_card() {
        return access_visible(g, seat).then(|| g.piece(uid)).flatten();
    }
    let (uid, shared, _) = g.resolving_access()?;
    (seat == Side::Runner || shared)
        .then(|| g.piece(uid))
        .flatten()
}

/// Preserve the order choice while an observer could still learn a
/// print. Facedown targets only disclose the ice versus root distinction.
pub(super) fn observes_archive(g: &Game, r: &Run, print: trace7_catalog::PrintId) -> bool {
    let Some(seen) = &r.run_effects().archived_copies else {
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
    /// Flagship limits a run *against* this server. An additional breach
    /// can visit a different server, and a standalone breach has no attack.
    pub fn access_limiter(&self) -> Option<crate::Source> {
        let run = self.active_run()?;
        if let Some(p) = run.root_modifier(self, Modifier::LimitOtherAccess) {
            return Some(p.into());
        }
        run.persistent_upgrades().iter().find_map(|(site, source)| {
            (site == &run.server && limits_other_access(source.print)).then_some(*source)
        })
    }

    /// Keep the previous reader's per-breach marker on its existing wire
    /// field. It never grants or removes an access for the current reader.
    pub(crate) fn snapshot_breach_limit(&mut self) {
        if self.run.as_ref().is_some_and(|r| r.breach.active.is_some()) {
            let limit = self.access_limiter().map(|s| (s.uid, s.print));
            if let Some(run) = &mut self.run {
                run.breach.one_other = limit;
            }
        }
    }

    /// Once another card has been accessed, only the original installation
    /// can be accessed. A new installation or a discard is a new object.
    pub(super) fn required_access_source(&self) -> Option<crate::Source> {
        let attack = self.active_run()?;
        if attack.run_effects().actual_accesses == 0 {
            return None;
        }
        let limit = self.access_limiter()?;
        (attack.run_effects().only_accessed_upgrade != Some(limit)).then_some(limit)
    }

    pub(crate) fn may_access_installation(&self, uid: Uid) -> bool {
        self.active_run().is_none_or(|r| !r.access_blocked())
            && self.required_access_source().is_none_or(|limit| {
                uid == limit.uid
                    && self
                        .piece(uid)
                        .is_some_and(|p| crate::Source::from(p) == limit)
            })
    }

    pub(super) fn may_access_central(&self) -> bool {
        self.active_run().is_none_or(|r| !r.access_blocked())
            && self.required_access_source().is_none()
    }

    fn resolving_access(&self) -> Option<(Uid, bool, Option<&str>)> {
        self.current_instructions()
            .find_map(|(_, task)| match task {
                crate::effects::Task::EndAccess {
                    uid,
                    shared,
                    direct_server,
                } => Some((*uid, *shared, direct_server.as_deref())),
                _ => None,
            })
    }

    /// The active cursor owns its slot even when the card has moved or
    /// another server is being attacked. Do not infer a location for an
    /// earlier access whose effects are still returning.
    pub(crate) fn access_origin(&self, uid: Uid) -> Option<AccessOrigin> {
        if let Some(r) = &self.run
            && r.breach.access == Some(uid)
        {
            return r
                .breach
                .visited
                .iter()
                .rev()
                .find_map(|&(id, area)| (id == uid).then(|| area.origin()).flatten());
        }
        (self.runner_state.aside.as_ref()?.current == Some(uid)).then_some(AccessOrigin::SetAside)
    }

    pub fn access_position(&self, uid: Uid) -> (&str, usize, Option<usize>) {
        if self.accessed_card().is_none()
            && let Some((card, _, Some(server))) = self.resolving_access()
            && card == uid
        {
            return (server, 1, None);
        }
        // A card set aside from R&D is a standalone access, even when
        // a breach replacement left a run active underneath it.
        let aside = self.runner_state.aside.as_ref().and_then(|a| a.current);
        let Some(r) = self.run.as_ref().filter(|_| aside != Some(uid)) else {
            return ("rd", 1, None);
        };
        if r.breach.single_access {
            let site = self.installed_site(uid);
            return (
                site.map_or_else(|| r.breach_server(), |s| s.id.as_str()),
                1,
                None,
            );
        }
        (r.breach_server(), r.breach.index, r.access_total(self))
    }
}

fn limits_other_access(print: crate::PrintId) -> bool {
    definition(print).is_some_and(|d| d.modifiers.contains(&Modifier::LimitOtherAccess))
}

fn start_access(g: &mut Game, uid: Uid, origin: AccessOrigin) -> Result<()> {
    g.runner_state.required_trash = None;
    // The Runner has seen this installation once its access fee is paid.
    // The first reaction can suspend the access or skip Corp triggers entirely.
    if origin == AccessOrigin::Installed {
        g.piece_mut(uid)
            .ok_or("Missing root")?
            .remember_installation();
    }
    // Capture the audience before an observer can leave play while resolving.
    let card = crate::Source::from(g.piece(uid).ok_or("Missing access target")?);
    g.accessed_turn = Some(g.serial);
    // A nested access contributes to the enclosing run, never to an older
    // run suspended while a new one is in progress.
    // Count actual deck accesses here, after any fee, not selected
    // breach slots. A direct access can read the same card again.
    if origin == AccessOrigin::Hand
        && let Some(breach) = g.run.as_mut().and_then(|r| r.breach_at_mut("hq"))
        && !breach.seen_hq.contains(&uid)
    {
        breach.seen_hq.push(uid);
    }
    // Standalone set-aside instructions can access a card without any
    // run window. They have no attack allowance to consume.
    if let Some(window) = &mut g.run {
        let in_attack = window.attack().is_some();
        let run = window.run_effects_mut();
        if in_attack {
            if run.actual_accesses == 0 {
                run.only_accessed_upgrade = (origin == AccessOrigin::Installed
                    && limits_other_access(card.print))
                .then_some(card);
            } else if run.only_accessed_upgrade != Some(card) {
                run.only_accessed_upgrade = None;
            }
        }
        run.actual_accesses = run.actual_accesses.checked_add(1).ok_or("Access limit")?;
        if origin == AccessOrigin::Deck {
            run.rd_accessed = run.rd_accessed.checked_add(1).ok_or("Access limit")?;
        }
    }
    let print = card.print;
    let kind = print.card().kind;
    if g.run
        .as_ref()
        .is_some_and(|r| r.run_effects().archived_copies.is_some())
        && origin == AccessOrigin::Archives
        && observes_archive(g, active(g)?, print)
    {
        current(g)?
            .run_effects_mut()
            .archived_copies
            .as_mut()
            .ok_or("Missing access record")?
            .push(print);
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
    // Hand evidence is observed before the optional recorder in record_fact.
    // A silent rollout can advance past this access without another decision.
    let accessed = {
        let (from, index, total) = g.access_position(uid);
        g.record_occurrence(crate::Occurrence::Accessed {
            card,
            origin: Some(origin),
            bottom: origin == AccessOrigin::Deck
                && g.run.as_ref().is_some_and(|r| r.bottom_access()),
            direct: g.run.as_ref().is_none_or(|r| r.breach.single_access)
                || g.runner_state
                    .aside
                    .as_ref()
                    .is_some_and(|a| a.current == Some(uid)),
            from: from.to_owned(),
            index,
            total,
            public: access_visible(g, Side::Corp),
        })
    };
    g.during_event(accessed, |g| {
        let mut pending = crate::runner::access_reactions(g, uid, kind == Kind::Agenda);
        if let Some(source) = g.runner_state.access_removal(print) {
            pending.push(crate::runner::Trigger::access(
                g,
                source,
                uid,
                AccessGrant::Remove,
            ));
        }
        if kind == Kind::Agenda
            && let Some(attack) = g.active_run_mut()
            && let Some(index) = attack
                .run_effects()
                .free_steals
                .iter()
                .position(|&(named, _)| named == print)
        {
            let (_, source) = attack.run_effects_mut().free_steals.remove(index);
            pending.push(crate::runner::Trigger::access(
                g,
                source,
                uid,
                AccessGrant::Steal,
            ));
        }
        queue_access(g, uid, origin, pending)
    })
}

/// Older saves have already processed hosting, turn grants and the
/// named waiver. Match only the part of their window still outstanding.
pub(crate) fn continue_access(g: &mut Game, uid: Uid, choice: Option<Choice>) -> Result<()> {
    if g.accessed_card() == Some(uid) {
        let origin = match g.access_origin(uid) {
            Some(origin) => origin,
            // Earlier saves can retain only the choice on this task.
            None => match choice {
                Some(choice) => Area::slot(choice, g.access_position(uid).0)?
                    .origin()
                    .ok_or("Missing access slot")?,
                None => AccessOrigin::SetAside,
            },
        };
        queue_access(g, uid, origin, Vec::new())?;
    }
    Ok(())
}

/// Capture both sides before either side acts. A grant is consumed by
/// the matching access, even if its owner orders a sibling first and
/// ends the access. The active player has priority (CR 9.2.8).
fn queue_access(
    g: &mut Game,
    uid: Uid,
    origin: AccessOrigin,
    mut runner: Vec<crate::runner::Trigger>,
) -> Result<()> {
    use crate::runner::Trigger;
    let kind = g.piece(uid).ok_or("Missing access target")?.id.card().kind;
    if let Some(run) = g.active_run_mut() {
        let predictions = std::mem::take(&mut run.run_effects_mut().predictions);
        if let Some(source) = run.run_effects_mut().trash_next_access.take()
            && origin != AccessOrigin::Archives
        {
            let card = g.piece(source).ok_or("Missing access source")?;
            runner.push(Trigger::access(g, card.into(), uid, AccessGrant::Trash));
        }
        for (source, n) in predictions {
            let card = g.piece(source).ok_or("Missing prediction source")?;
            runner.push(Trigger::access(
                g,
                card.into(),
                uid,
                AccessGrant::Prediction(n),
            ));
        }
    }
    if first_trashable(g, uid) {
        g.runner_state.this_turn.trashable_access = Some(g.serial);
        crate::runner::collect_observers_with(
            g,
            &[Some(Event::FirstTrashableAccess)],
            None,
            |_| Some(uid),
            &mut runner,
        );
    }
    if kind == Kind::Operation && g.first_operation_available() {
        g.runner_state.this_turn.operation_access = Some(g.serial);
        if g.claim_identity_occurrence(Side::Runner, Event::FirstOperationAccess, Some(uid))
            .is_some()
        {
            runner.extend(Trigger::new(
                g,
                &g.runner.identity,
                Event::FirstOperationAccess,
                Some(uid),
            ));
        }
    }
    if kind != Kind::Agenda
        && let Some(trigger) = super::instructions::accessed(g, uid)
    {
        runner.push(trigger);
    }
    if g.active == Side::Corp {
        crate::runner::queue_observers(g, runner)?;
        corp_access_reactions(g, uid, origin)
    } else {
        corp_access_reactions(g, uid, origin)?;
        crate::runner::queue_observers(g, runner)
    }
}

impl Game {
    /// A change of identity cannot create a second first operation.
    /// Older saves only marked the identity that actually used the effect.
    pub(super) fn first_operation_available(&self) -> bool {
        self.runner_state.this_turn.operation_access != Some(self.serial)
            && !(self.runner.identity.used == Some(self.serial)
                && self.matches_trigger(&self.runner.identity, Event::FirstOperationAccess))
    }
}

/// The accessed card, its hosted conditions and other Corp observers
/// become pending together. Keep each instruction tied to this access
/// while the Runner resolves any reactions above it on the stack.
fn corp_access_reactions(g: &mut Game, uid: Uid, origin: AccessOrigin) -> Result<()> {
    let card = g.piece(uid).ok_or("Missing access target")?;
    let pending = access_instructions(
        g,
        card,
        origin.site(),
        g.rezzed_root_observers(Event::AgendaAccessed),
    )
    .collect();
    g.queue_instructions(Event::Accessed, Some(uid), pending);
    Ok(())
}

/// Use the same subject, location and observer conditions as resolution.
/// A public quote may consult only public observers, never cards in HQ.
pub(super) fn archive_instructions<'a>(
    g: &'a Game,
    card: &'a Piece,
) -> impl Iterator<Item = crate::triggers::CorpInstruction> + 'a {
    let roots = g.public_root_observers(Event::AgendaAccessed);
    access_instructions(g, card, trace7_cards::combat::AccessSite::Archives, roots)
}

fn access_instructions<'a>(
    g: &'a Game,
    card: &'a Piece,
    site: trace7_cards::combat::AccessSite,
    roots: impl Iterator<Item = &'a Piece> + 'a,
) -> impl Iterator<Item = crate::triggers::CorpInstruction> + 'a {
    use Event::*;
    use trace7_cards::combat::AccessSite;
    let agenda = card.id.card().kind == Kind::Agenda;
    let identity = (agenda && site == AccessSite::Installed && card.faceup)
        .then_some((&g.corp.identity, FaceupAgendaAccessed));
    let observers = agenda
        .then_some(roots)
        .into_iter()
        .flatten()
        .chain(g.current(Side::Corp).filter(move |_| agenda))
        .map(|p| (p, AgendaAccessed));
    site.events()
        .iter()
        .map(move |&event| (card, event))
        .chain(identity)
        .chain(observers)
        .chain(g.operations_on(card.uid).map(|p| (p, HostAccessed)))
        .filter(move |(p, event)| g.matches_subject(p, *event, Some(card.uid)))
        .map(|(p, event)| crate::triggers::CorpInstruction::new(p.uid, event))
}

fn first_trashable(g: &Game, uid: Uid) -> bool {
    g.runner_state.this_turn.trashable_access != Some(g.serial)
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
}

/// Resume the same breach after an access reaction moved the card.
pub fn finish_access(g: &mut Game, uid: Uid) -> Result<()> {
    release_access(g, uid)?;
    g.record_occurrence(crate::Occurrence::AccessEnded);
    Ok(())
}

/// Consume the choice now. Keep this exact access in scope through its
/// remaining effects and reactions, including nested choices and saves.
pub(crate) fn resolve_access(g: &mut Game, uid: Uid) -> Result<()> {
    let shared = access_visible(g, Side::Corp);
    let direct_server = (g.run.as_ref().is_none_or(|r| r.breach.single_access)
        || g.runner_state
            .aside
            .as_ref()
            .is_some_and(|a| a.current == Some(uid)))
    .then(|| g.access_position(uid).0.to_owned());
    release_access(g, uid)?;
    g.queue.push(crate::effects::Task::EndAccess {
        uid,
        shared,
        direct_server,
    });
    Ok(())
}

fn release_access(g: &mut Game, uid: Uid) -> Result<()> {
    g.revealed_access = None;
    if let Some(state) = g
        .runner_state
        .aside
        .as_mut()
        .filter(|a| a.current == Some(uid))
    {
        state.current = None;
        state.prevent_steal = false;
    } else {
        let run = current(g)?;
        if run.breach.access != Some(uid) {
            return Err("Unexpected access target");
        }
        run.breach.access = None;
        // Leaving play during an access trigger can close the access
        // without a decision. Do not keep a receipt from an earlier card.
        if run
            .breach
            .prior_access
            .as_ref()
            .is_some_and(|a| a.index != run.breach.index)
        {
            run.breach.prior_access = None;
        }
        run.breach.prevent_steal = false;
        run.resume_breach();
    }
    Ok(())
}

impl Game {
    pub(crate) fn next_pile_access(&self) -> usize {
        self.runner_state
            .turn_effects
            .next_main_access
            .iter()
            .filter(|(_, turn, _)| *turn == self.serial)
            .map(|(_, _, n)| usize::from(*n))
            .sum()
    }
}

struct AccessBonus {
    total: usize,
    instruction: usize,
    virus: Option<usize>,
}

fn additional(
    g: &Game,
    run: &Run,
    server: &str,
    successful: bool,
    mut bonus: impl FnMut(&Piece, usize),
) -> AccessBonus {
    let mut quota = 0;
    if matches!(server, "hq" | "rd") {
        quota += g.next_pile_access();
        quota += usize::from(g.turn_effects.central_extra_access);
        quota += usize::from(run.central_bonuses()[usize::from(server == "rd")]);
    }
    let first_hq = server == "hq" && !g.this_turn.breached.iter().any(|s| s == "hq");
    for card in crate::runner::active(g) {
        for &modifier in definition(card.id).into_iter().flat_map(|d| d.modifiers) {
            let n = modifier.breach_bonus(server, first_hq, |target| {
                crate::runner::targets(g, target).any(|s| s == server)
            });
            quota += usize::from(n);
            if n > 0 && matches!(server, "hq" | "rd") {
                bonus(card, usize::from(n));
            }
        }
    }
    // A pending success instruction belongs to this destination. An
    // alternate breach can still earn its own run and turn bonuses.
    let instruction = if run.server == server && run.matches_destination(g) {
        run.spec.extra_access.on_arrival(successful)
    } else {
        Access::None
    };
    let memory = if matches!(instruction, Access::UnusedMemory(_)) {
        i64::from(crate::runner::unused_memory(g))
    } else {
        0
    };
    let virus = if instruction == Access::Virus {
        run.virus_access(g)
    } else {
        None
    };
    let instruction = instruction.count(memory, 0) as usize;
    quota += instruction;
    if let Some(n) = virus.filter(|&n| n > 0)
        && let Some(source) = run.source.and_then(|uid| g.piece(uid))
    {
        bonus(source, n);
        quota += n;
    }
    AccessBonus {
        total: quota,
        instruction,
        virus,
    }
}

impl Run {
    pub(crate) fn bottom_access(&self) -> bool {
        self.spec.extra_access.on_arrival(self.successful) == Access::Bottom
            && self.breach_server() == "rd"
    }

    /// Count shared counters on the initiating copy until breach. A change
    /// during access cannot retroactively change that breach's award.
    pub fn virus_access(&self, g: &Game) -> Option<usize> {
        if self.spec.extra_access != Access::Virus {
            return None;
        }
        if let Some(n) = self.breach.active.as_ref().and_then(|b| b.virus_access) {
            return Some(n);
        }
        Some(
            self.source
                .and_then(|uid| crate::runner::active(g).find(|p| p.uid == uid))
                .map_or(0, |p| g.viruses(p).max(0) as usize),
        )
    }

    /// Quote the ordinary breach before buying pile accesses. At success
    /// the quota is still pending. During a breach it has already been
    /// added to remaining. Never inspect HQ or R&D identities here.
    pub(crate) fn useful_accesses(&self, g: &Game, extra: u8) -> (usize, u8) {
        let site = self.breach_server();
        let size = match site {
            "hq" => g.corp.hand.len(),
            "rd" => g.corp.deck.len(),
            _ => return (0, 0),
        };
        if self.access_blocked() || !self.breach.access_only.is_empty() {
            return (0, 0);
        }
        let mut covered = self.breach.remaining;
        if self.breach.active.is_none() {
            covered += 1 + additional(g, self, site, self.successful, |_, _| {}).total;
        }
        // A reduction applies to the whole breach. A root can be the
        // skipped card, leaving all the pile accesses available.
        let penalty = self.breach_penalty();
        let roots = if penalty == 0 || self.interrupted.is_some_and(|i| i.skip_root) {
            0
        } else {
            g.server(site)
                .map_or(0, |s| root_choices(g, self, s).count())
        };
        let limit = self.remaining_access_limit().unwrap_or(size);
        let accesses = |quota: usize| {
            quota
                .min(size)
                .saturating_sub(penalty.saturating_sub(roots))
                .min(limit)
        };
        let before = accesses(covered);
        (
            before,
            (accesses(covered + usize::from(extra)) - before) as u8,
        )
    }
}

/// Worst-case price of a breach, from the Runner's public information.
/// Avoid reading hidden print identities or the opponent's credit needs.
pub(crate) fn needs_access_credits(g: &Game) -> bool {
    let Some(run) = &g.run else {
        return false;
    };
    if run.steal_locked() {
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
    if run.access_blocked() {
        return toll > money;
    }
    let replacement = run.replacement(g);
    g.servers
        .iter()
        .filter(|s| routes::root_at_risk(g, run, &s.id))
        .any(|s| {
            let root = s
                .root_contents()
                .filter(|p| !g.fixed_installation(p))
                .filter(|p| {
                    run.breach.access_only.is_empty() || run.breach.access_only.contains(&p.uid)
                })
                .map(|p| fee(p, !central(&s.id)));
            let reserve = if !run.breach.access_only.is_empty() {
                run.breach_reserve(root)
            } else if s.id == "archives" {
                let discard = g.corp.discard.iter().map(|p| {
                    if !p.faceup {
                        g.steal_price(5, 0)
                    } else if p.id.card().kind == Kind::Agenda {
                        g.steal_fee(p)
                    } else {
                        0
                    }
                });
                run.breach_reserve(root.chain(discard))
            } else {
                let extra = replacement.map_or(0, |(_, extra)| usize::from(extra));
                // The breach event has not yet fired. Preview its bonuses
                // without spending counters or reading any central card.
                let tagged = matches!(s.id.as_str(), "hq" | "rd") && g.is_tagged();
                let delayed = crate::runner::active(g)
                    .filter_map(|p| {
                        let d = definition(p.id)?;
                        let paid = d
                            .timing
                            .access_for_power
                            .filter(|(server, _)| s.id == server.id())
                            .map_or(0, |(_, max)| {
                                (p.power.max(0) as usize).min(usize::from(max))
                            });
                        let free = d.tagged_central_access().filter(|_| tagged).unwrap_or(0);
                        Some(paid + usize::from(free))
                    })
                    .sum::<usize>();
                let marked =
                    usize::from(s.id == run.server && routes::marked_breach(g, run, &s.id));
                let quota = (1
                    + delayed
                    + marked
                    + additional(g, run, &s.id, !run.success_blocked(g), |_, _| {}).total
                    + extra)
                    .min(central_pile(g, &s.id).len());
                let pile = std::iter::repeat_n(g.steal_price(5, 0).max(6), quota);
                run.breach_reserve(root.chain(pile))
            };
            reserve.saturating_add(toll) > money
        })
}

pub(super) fn begin(g: &mut Game) -> Result<()> {
    begin_at(g, None)
}

pub(super) fn begin_at(
    g: &mut Game,
    replacement: Option<(trace7_cards::Central, u8)>,
) -> Result<()> {
    current(g)?.breach.archive_uses.clear();
    let mut quota = 1;
    if let Some((target, extra)) = replacement {
        let source = active(g)?.source.ok_or("Missing breach source")?;
        g.record_breach_replacement(source, Some(target));
        let window = current(g)?;
        if target.id() != window.server {
            // The original breach was replaced. Do not refund or transfer
            // any increases already earned for that particular breach.
            window.breach.remaining = 0;
        }
        window.breach.target = Some(target);
        if extra > 0 {
            g.record_reminder(crate::Occurrence::ExtraAccess(usize::from(extra)));
        }
        quota += usize::from(extra);
    }
    let run = active(g)?;
    let mut passive = Vec::new();
    let bonus = additional(g, run, run.breach_server(), run.successful, |card, n| {
        if g.activity.is_some() {
            passive.push((crate::Source::from(card), n));
        }
    });
    quota += bonus.total;
    if matches!(run.breach_server(), "hq" | "rd") {
        if bonus.instruction > 0 {
            g.record_reminder(crate::Occurrence::ExtraAccess(bonus.instruction));
        }
        g.runner_state.turn_effects.next_main_access.clear();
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
    for p in site.non_ice().filter(|p| p.rezzed && !g.suppressed(p.uid)) {
        for modifier in definition(p.id).into_iter().flat_map(|d| d.modifiers) {
            if let Modifier::ExtraAccessForIncome { extra, per_access } = *modifier {
                quota += usize::from(extra);
                income.push((p.uid, run.breach.index, per_access));
            }
        }
    }
    let server = run.breach_server().to_owned();
    if let Some(m) = &mut g.mission {
        m.begin_breach(g.corp.discard.len());
    }
    quota += g.begin_raid_breach(&server)?;
    g.this_turn.breached.push(server);
    let run = current(g)?;
    run.note_breach();
    run.breach.active = Some(Active {
        penalty: Some(run.run_effects().access_penalty),
        virus_access: bonus.virus,
        ..Active::default()
    });
    run.breach.prior_access = None;
    run.breach.clean = true;
    run.breach.declines.clear();
    run.breach.continuing_picks = false;
    run.breach.remaining += quota;
    run.breach.income = income;
    g.snapshot_breach_limit();
    routes::begin(g)
}

fn unseen<'a>(
    g: &Game,
    cards: impl IntoIterator<Item = &'a Piece>,
    run: &'a Run,
    area: Area,
) -> impl Iterator<Item = &'a Piece> {
    let only = g.required_access_source();
    cards.into_iter().filter(move |p| {
        let decision = run
            .breach
            .active
            .as_ref()
            .and_then(|b| b.new_roots.iter().find(|d| d.handle == p.handle));
        only.is_none_or(|limit| area == Area::Root && crate::Source::from(*p) == limit)
            && decision.map_or_else(|| !run.visited(p.uid, area), |d| d.include)
            && (run.breach.access_only.is_empty() || run.breach.access_only.contains(&p.uid))
    })
}

impl Run {
    pub(crate) fn can_access_root(&self, g: &Game, site: &crate::Server, uid: Uid) -> bool {
        root_choices(g, self, site).any(|choice| choice == Choice::Root(uid))
    }
}

fn root_choices<'a>(
    g: &'a Game,
    run: &'a Run,
    site: &'a crate::Server,
) -> impl Iterator<Item = Choice> {
    unseen(g, site.root_contents(), run, Area::Root)
        .filter(|p| {
            !g.fixed_installation(p) && !g.runner_state.turn_effects.no_access.contains(&p.uid)
        })
        .map(|p| Choice::Root(p.uid))
}

pub(super) fn unseen_archives<'a>(g: &'a Game, run: &'a Run) -> impl Iterator<Item = &'a Piece> {
    unseen(g, &g.corp.discard, run, Area::Discard)
}

fn unseen_central<'a>(g: &'a Game, run: &'a Run, server: &str) -> impl Iterator<Item = &'a Piece> {
    unseen(g, central_pile(g, server), run, Area::central(server))
}

fn central_pile<'a>(g: &'a Game, server: &str) -> &'a [Piece] {
    match server {
        "hq" => &g.corp.hand,
        "rd" => &g.corp.deck,
        _ => &[],
    }
}

fn complete(g: &mut Game) -> Result<()> {
    // Clean-breach abilities still belong to this breach. In particular,
    // the Runner can inspect the HQ copies already accessed while ordering
    // them, before the Corp receives any per-access income.
    let mut pending = Vec::new();
    if std::mem::take(&mut current(g)?.breach.clean) {
        crate::runner::collect_observers(g, &[Some(Event::CleanBreach)], None, &mut pending);
    }
    if !pending.is_empty() {
        g.start_rule(crate::Rule::Run);
        g.queue.push(BreachStep::Settle.task(g, None)?);
        return crate::runner::queue_observers(g, pending);
    }
    settle_breach(g)
}

fn settle_breach(g: &mut Game) -> Result<()> {
    let run = current(g)?;
    let total = run.breach.index;
    for (uid, start, rate) in std::mem::take(&mut run.breach.income) {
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
    // Follow-up breaches get a fresh set of hand grants, even when they
    // suspend this run to access the same server.
    let delayed = current(g)?
        .breach
        .active
        .take()
        .map(|b| b.delayed)
        .unwrap_or_default();
    g.start_rule(crate::Rule::Run);
    let run = active(g)?;
    let after = run.source.filter(|&uid| {
        run.successful_at_target(g)
            && run.breach_server() == run.server
            && g.piece(uid)
                .is_some_and(|p| g.matches_trigger(p, Event::AfterAttackedBreach))
    });
    if !delayed.is_empty() {
        let mut pending = delayed
            .into_iter()
            .map(|(card, request)| crate::runner::Trigger::breach(g, card, run.owner, request))
            .collect::<Vec<_>>();
        if let Some(card) = after.and_then(|id| g.piece(id)) {
            pending.extend(crate::runner::Trigger::new(
                g,
                card,
                Event::AfterAttackedBreach,
                None,
            ));
        }
        g.queue.push(crate::effects::Task::finish_breach(g)?);
        return crate::runner::queue_observers(g, pending);
    }
    if let Some(uid) = after {
        g.queue.push(crate::effects::Task::finish_breach(g)?);
        return g.trigger(uid, Event::AfterAttackedBreach);
    }
    finish(g)
}

pub(super) fn next(g: &mut Game) -> Result<()> {
    let r = active(g)?;
    if r.breach.single_access {
        return finish(g);
    }
    if let Some(left) = r.breach.direct_accesses {
        if left == 0 || r.access_blocked() {
            return finish(g);
        }
        let mut choices = Vec::new();
        if let Some(site) = g.server(&r.server) {
            choices.extend(root_choices(g, r, site));
        }
        if r.server == "archives" {
            choices.extend(unseen_archives(g, r).map(|p| Choice::Archives(p.uid)));
        }
        let hidden = unseen_central(g, r, &r.server)
            .take(usize::from(left))
            .count();
        let total = r.breach.index + usize::from(left).min(choices.len() + hidden);
        if hidden > 0 {
            choices.push(Choice::Central);
        }
        if choices.is_empty() {
            return finish(g);
        }
        let r = current(g)?;
        r.breach.total = total;
        r.open(Window::SelectAccess);
        r.focus = r.source;
        r.choices = choices;
        return Ok(());
    }
    if r.access_blocked() {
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
        choices.extend(unseen_archives(g, r).map(|p| Choice::Archives(p.uid)));
    }
    let hidden = unseen_central(g, r, r.breach_server())
        .take(r.breach.remaining)
        .count();
    // Apply any reduction to the whole breach. The Runner may choose any
    // eligible card until the only cards left are those to skip.
    let penalty = r.breach_penalty();
    let left = (choices.len() + hidden).saturating_sub(penalty);
    if penalty != 0 && left == 0 {
        return complete(g);
    }
    let total = r.breach.index + left;
    // A final faceup card may still have a replacement or an access tool.
    // We are between access windows here. The order menu itself only
    // exists after entering SelectAccess, so test the breach constraints.
    let keep = r.breach.continuing_picks
        && g.can_group_archives()
        && matches!(choices.as_slice(),[Choice::Archives(uid)] if g.piece(*uid).is_some_and(|p|p.faceup));
    if hidden > 0 {
        choices.push(Choice::Central);
    }
    let run = current(g)?;
    run.breach.total = total;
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
    if let Some(cost) = &r.breach.grip {
        out.extend(cost.remaining(&g.runner.hand).map(Action::Select));
        return;
    }
    card_options(g, out);
}

fn card_options(g: &Game, out: &mut Vec<Action>) {
    use crate::pay::Obligation;
    let start = out.len();
    use Action::Encounter;
    let Some(p) = g.accessed_card().and_then(|uid| g.piece(uid)) else {
        return;
    };
    let c = p.id.card();
    let discard = g.corp.discard.iter().any(|q| q.uid == p.uid);
    let blocked = g.runner_trash_blocked(p);
    let grip = usize::from(g.trash_grip(p));
    let trash = Obligation::with_additional(grip != 0);
    // A mandatory free trash replaces even a free steal, but only if
    // that tool can be used and every additional cost can be paid.
    if !blocked
        && grip <= g.runner.hand.len()
        && g.run
            .as_ref()
            .is_some_and(|r| r.run_effects().rd_accessed == 1)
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
        if out.len() > start && trash == Obligation::Required {
            return;
        }
    }
    if c.kind == Kind::Agenda {
        let quote = g.steal_quote(p);
        if quote.payable() {
            out.push(Encounter(Choice::Steal));
        }
        if quote.may_decline() {
            out.push(Encounter(Choice::Leave));
        }
    } else {
        out.push(Encounter(Choice::Leave));
        if !blocked
            && let Some(cost) = g.trash_cost(p)
            && cost <= crate::pay::trash(g)
            && grip <= g.runner.hand.len()
            && !discard
        {
            // The first trashable access can require the basic payment.
            // A tool is still usable when that payment is unaffordable.
            if g.runner_state.required_trash == Some(p.uid) && trash == Obligation::Required {
                out.truncate(start);
                out.push(Encounter(Choice::Trash(cost)));
                return;
            }
            out.push(Encounter(Choice::Trash(cost)));
        }
    }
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
            && let Some(viruses) = g.trash_virus_cost(actor.uid, p)
            && crate::runner::virus::board(g)
                .map(|p| i32::from(p.virus))
                .sum::<i32>()
                >= i32::from(viruses)
        {
            out.push(Encounter(Choice::TrashWithVirus(actor.uid)));
        }
    }
    // One traversal in installed order keeps hosting, named cards and paid
    // trash alternatives in the same source order as other printed actions.
    for tool in g.rig.iter().filter(|p| p.faceup) {
        let Some(d) = definition(tool.id) else {
            continue;
        };
        for modifier in d.modifiers {
            if let Modifier::HostAccess(cost) = *modifier
                && g.can_host_access(tool, p, cost)
            {
                out.push(Encounter(Choice::HostAccess {
                    uid: tool.uid,
                    cost,
                }));
            }
            if discard {
                continue;
            }
            if let Modifier::TrashNamedOnAccess(_) = *modifier
                && !blocked
                && grip <= g.runner.hand.len()
                && g.named_cards.contains(&(tool.uid, p.id))
                && !g.source_disabled(tool)
                && !g
                    .server("archives")
                    .is_some_and(|s| s.has_installation(p.uid))
            {
                out.push(Encounter(Choice::FreeTrash(tool.uid)));
            }
            if tool.used == Some(g.serial) {
                continue;
            }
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
            if *modifier == Modifier::StealthTrashForPower
                && crate::pay::PowerForTrash::on(tool).is_some()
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
            if let Some((count, choice)) = g.ready_trash_tool(tool, *modifier)
                && (!blocked
                    || (matches!(choice, Choice::TrashWithGrip { .. })
                        && d.modifiers.contains(&Modifier::PayUnderTrashProhibition)))
                && (!matches!(choice, Choice::TrashToDraw { .. }) || c.kind != Kind::Agenda)
                && g.runner.hand.len() >= usize::from(count) + grip
            {
                out.push(Encounter(choice));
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
                        (run.breach.hq_accessed==1 && g.corp.hand.iter().any(|q|q.uid==p.uid))
                )
            })
        })
    {
        out.push(Encounter(Choice::FreeTrash(source.uid)));
    }
    // An installed card may require any legal trash, including a tool.
    // Hosting it or removing it from the game is not a trash.
    if trash == Obligation::Required
        && g.live_text(p)
            .is_some_and(|d| d.modifiers.contains(&Modifier::TrashRequired))
        && g.installed_site(p.uid).is_some()
    {
        let trashes = |a: &Action| matches!(a, Encounter(choice) if matches!(g.access_quote(*choice), Some(AccessDecision::Trash { .. })));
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
        if !run.breach.continuing_picks && g.starts_archive_order(run) {
            current(g)?.breach.continuing_picks = true;
        }
        return access(g, choice);
    }
    let uid = g.accessed_card().ok_or("Missing access")?;
    use AccessDecision as D;
    use TrashMethod as T;
    let decision = g.access_quote(choice).ok_or("Invalid access action")?;
    if let D::Steal(quote) = decision {
        return quote.commit(g);
    }
    prior::remember(g, uid, &decision)?;
    let method = match decision {
        D::Trash {
            method,
            return_grip,
        } => {
            if return_grip > 0 {
                let target = g.piece(uid).ok_or("Missing trash target")?;
                g.pay_grip_cost(return_grip, vec![target.into()])?;
            }
            method
        }
        D::Leave => return leave_access(g, uid, None),
        D::Host { source, credits } => {
            let installation = g
                .piece(source)
                .ok_or("Missing access host")?
                .installation_id();
            g.start_card(source);
            g.queue.push(crate::effects::Task::PaidAccessHost {
                target: uid,
                source,
                installation: Some(installation),
            });
            return crate::pay::ability_pay(g, source, credits);
        }
        D::DiscardOnly { source, count } => return begin_grip(g, source, count),
        D::Steal(_) => unreachable!(),
        D::Remove {
            source,
            credits: cost,
        } => {
            // The activation uses this installation's allowance now. Its
            // paid instruction no longer depends on the source staying put.
            g.piece_mut(source).ok_or("Missing removal source")?.used = Some(g.serial);
            g.queue.push(crate::effects::Task::RemoveAccess {
                source,
                target: uid,
                claimed: true,
            });
            return crate::pay::ability_pay(g, source, cost);
        }
    };
    match method {
        T::PowerAndStealth {
            source,
            credits: cost,
        } => {
            // The payment checkpoint may suspend the effect, never part of
            // the cost. The original access must still be open on return.
            g.queue.push(crate::effects::Task::PaidAbilityTrash(uid));
            crate::pay::PowerForTrash::find(g, source)
                .ok_or("Missing power target")?
                .with_stealth(g, cost)
        }
        T::Virus { source, count } => {
            use crate::runner::virus::{Then, spend};
            g.piece_mut(source).ok_or("Missing access ability")?.used = Some(g.serial);
            if source == g.runner.identity.uid {
                return crate::runner::virus::spend_board(g, source, count, Then::TrashAccess(uid));
            }
            spend(g, source, count, Then::TrashAccess(uid))
        }
        T::Grip { source, count } => begin_grip(g, source, count),
        T::Basic(cost) => {
            // Debit against the same physical card used to quote the cost.
            // Closing access first removes asset- and installation-only funds
            // when the split is revalidated, including on a saved payment.
            let card = g.piece(uid).ok_or("Missing trash target")?.into();
            // Keep the paid-for copy installed during reactions to the
            // payment, even if that copy is itself a payment observer.
            g.queue.push(crate::effects::Task::PaidAccessTrash(uid));
            crate::pay::access_trash(g, card, cost)
        }
        T::Free(source) => {
            // A replacement destination does not undo a successful trash.
            let reward = g
                .piece(source)
                .and_then(|p| definition(p.id))
                .and_then(|d| {
                    d.modifiers.iter().find_map(|m| match m {
                        Modifier::TrashNamedOnAccess(n) => Some(*n),
                        _ => None,
                    })
                })
                .map(|amount| {
                    g.on_installation(source, source, |_| {
                        Effect::Runner(trace7_cards::RunnerEffect::Power(amount))
                    })
                })
                .transpose()?;
            settle_access_trash(g, uid, reward)
        }
        T::Sacrifice {
            source,
            draw: count,
        } => {
            g.queue.push(crate::effects::Task::PaidToolTrash {
                target: uid,
                source,
                follow: Effect::Draw(count),
            });
            g.trash_for_ability(source)
        }
    }
}

fn begin_grip(g: &mut Game, uid: Uid, count: u8) -> Result<()> {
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
    run.breach.grip = Some(payment);
    Ok(())
}

pub(crate) fn complete_steal(g: &mut Game, uid: Uid) -> Result<()> {
    // CR 7.1.7. A cost reaction can move this physical copy. Closing
    // its access retires the instruction, even if the UID still exists.
    if g.accessed_card() != Some(uid) {
        prior::averted(g, uid);
        return Ok(());
    }
    resolve_access(g, uid)?;
    if let Some((prior, _)) = prior::settle(g, uid) {
        prior.result = AccessResult::Stolen;
    }
    g.mission_collect(uid);
    if let Some(attack) = g.active_run_mut() {
        attack.run_effects_mut().stolen = true;
    }
    if let Some(run) = &mut g.run {
        run.breach.clean = false;
    }
    g.steal(uid)
}

pub(super) fn select(g: &mut Game, uid: Uid) -> Result<()> {
    let payment = if let Some(state) = &mut g.runner_state.aside {
        &mut state.grip
    } else {
        &mut g.run.as_mut().ok_or("Missing access")?.breach.grip
    };
    let cost = payment.as_mut().ok_or("Missing grip cost")?;
    cost.selected.push(uid);
    if cost.selected.len() != usize::from(cost.count) {
        return Ok(());
    }
    let paid = payment.take().ok_or("Missing grip cost")?;
    let uid = g.accessed_card().ok_or("Missing access")?;
    // The selections are one payment. Replacements, memory checks and
    // reactions to the lost cards all precede the paid effect.
    g.queue.push(crate::effects::Task::PaidAbilityTrash(uid));
    g.trash_grip_cost(&paid.selected)
}

pub(crate) fn remove_access(g: &mut Game, source: Uid, target: Uid, claimed: bool) -> Result<()> {
    if g.accessed_card() != Some(target) {
        prior::settle(g, target);
        return Ok(());
    }
    // Earlier tasks still owe the use. A missing source cannot undo
    // the paid instruction or charge an unrelated card.
    if !claimed && let Some(tool) = g.rig.iter_mut().find(|p| p.uid == source) {
        tool.used = Some(g.serial);
    }
    let from = g.location_before_move(target);
    let card = g.detach(target)?;
    g.place_removed(card, from, trace7_cards::Removal::RemoveTarget);
    if let Some((prior, tool)) = prior::settle(g, target) {
        prior.removed_by = tool;
    }
    if !crate::runner::access_left(g, target)? {
        finish_access(g, target)?;
    }
    Ok(())
}

pub(crate) fn leave_access(
    g: &mut Game,
    uid: Uid,
    host: Option<crate::installation::CardBinding>,
) -> Result<()> {
    if g.accessed_card() != Some(uid) {
        prior::averted(g, uid);
        return Ok(());
    }
    // Access-end reactions inspect the original zone. They may still
    // need this exact card to reveal it after it has moved to a host.
    let pending = crate::runner::access_left(g, uid)?;
    if let Some(host) = host {
        if host.in_rig(g).is_some_and(|p| p.faceup) {
            g.host_corp(uid, host.uid())?;
            prior::hosted(g, uid);
        } else {
            prior::averted(g, uid);
        }
    }
    if pending {
        Ok(())
    } else {
        finish_access(g, uid)
    }
}

pub(crate) fn trash_after_payment(g: &mut Game, uid: Uid) -> Result<()> {
    settle_access_trash(g, uid, None)
}

pub(crate) fn trash_with_tool(g: &mut Game, uid: Uid, source: Uid, follow: Effect) -> Result<()> {
    let reward = crate::effects::Task::Apply {
        owner: Side::Runner,
        source,
        subject: None,
        event: None,
        sibling: None,
        effect: follow,
    };
    settle_access_trash(g, uid, Some(reward))
}

/// The payment belongs to this access. Its reactions can close the access
/// or change a prohibition. Check while a hidden target is still identified.
fn settle_access_trash(g: &mut Game, uid: Uid, reward: Option<crate::effects::Task>) -> Result<()> {
    if g.accessed_card() == Some(uid) {
        let blocked = g.runner_trash_blocked(g.piece(uid).ok_or("Missing trash target")?);
        resolve_access(g, uid)?;
        if !blocked {
            return g.trash_accessed_with_reward(uid, reward);
        }
    }
    prior::averted(g, uid);
    Ok(())
}

/// The movement has passed prevention and is about to leave its server.
pub(crate) fn collect_access_trash(g: &mut Game, uid: Uid) -> Result<()> {
    // A standalone access can trash a card without a run. Only an active
    // run can retain the trashed upgrade's rule on its original server.
    if let Some(p) = g.piece(uid)
        && p.rezzed
        && !g.suppressed(uid)
        && let Some(site) = g.installed_site(uid)
        && definition(p.id).is_some_and(|d| d.persists_after_access_trash())
    {
        let entry = (site.id.clone(), crate::Source::from(p));
        if let Some(attack) = g.active_run_mut() {
            attack.run_effects_mut().lingering.push(entry);
        }
    }
    if let Some(run) = &mut g.run {
        run.breach.clean = false;
    }
    g.mission_collect(uid);
    Ok(())
}

/// Charge only a card physically installed in a remote root. A
/// replacement access can be from a different server than the run.
fn root_fee(g: &Game, uid: Uid) -> i16 {
    let identity = &g.corp.identity;
    let fee = definition(identity.id).map_or(0, |d| d.remote_access_fee());
    if fee > 0 && !g.suppressed(identity.uid) && g.remote_roots().any(|p| p.uid == uid) {
        fee
    } else {
        0
    }
}

pub(super) fn pay_access(g: &mut Game, uid: Uid, price: i16, accept: bool) -> Result<()> {
    // RootFee is itself a commitment to this installation. A restored
    // direct fee can lack the ordinary breach's slot reservation. Consume
    // that slot on either answer, without charging or counting it twice.
    let run = current(g)?;
    if run.breach.visited.last() != Some(&(uid, Area::Root)) {
        run.breach.visited.push((uid, Area::Root));
    }
    if !accept {
        run.open(Window::Breach);
        return Ok(());
    }
    if price != root_fee(g, uid) {
        return Err("Invalid access fee");
    }
    crate::pay::demand(g, price)?;
    reveal(g, uid, AccessOrigin::Installed)
}

pub(super) fn access(g: &mut Game, choice: Choice) -> Result<()> {
    let run = active(g)?;
    if choice == Choice::Central
        && run.breach_server() == "hq"
        && let Some(index) = run
            .breach
            .first_hq
            .and_then(|first| unseen(g, &g.corp.hand, run, Area::Hand).position(|p| p.uid == first))
    {
        return access_at(g, choice, Some(index));
    }
    if choice == Choice::Central
        && run.breach_server() == "hq"
        && let Some(source) = run.run_effects().hq_selector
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
        .filter(|run| {
            run.run_effects().hq_selector.is_some()
                && run.breach.remaining > 0
                && run.breach_server() == "hq"
        })
        .flat_map(|run| unseen(g, &g.corp.hand, run, Area::Hand))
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
    // A direct replacement such as Top Hat has no breach loop to check
    // the allowance. Its positional choice cannot override a prohibition.
    if r.breach.single_access && matches!(choice, Choice::Central) && !g.may_access_central() {
        return finish(g);
    }
    let uid = match choice {
        Choice::Root(uid) | Choice::Archives(uid) => uid,
        Choice::Central => {
            let index = if r.breach_server() == "hq" {
                let count = unseen(g, &g.corp.hand, r, Area::Hand).count();
                if count == 0 {
                    return Err("Empty HQ");
                }
                selected.unwrap_or_else(|| g.random(count))
            } else if let Some(index) = selected {
                index
            } else if r.bottom_access() {
                unseen(g, &g.corp.deck, r, Area::Deck)
                    .count()
                    .checked_sub(1)
                    .ok_or("Empty R&D")?
            } else {
                0
            };
            let r = active(g)?;
            let uid = unseen_central(g, r, r.breach_server())
                .nth(index)
                .ok_or("Missing central access")?
                .uid;
            let r = current(g)?;
            r.breach.remaining = r
                .breach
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
        && let Some(active) = g.run.as_mut().and_then(|r| r.breach.active.as_mut())
        && !active.new_roots.is_empty()
        && let Some(p) = g
            .servers
            .iter()
            .flat_map(crate::Server::root_contents)
            .find(|p| p.uid == uid)
    {
        active.new_roots.retain(|d| d.handle != p.handle);
    }
    let run = current(g)?;
    if let Some(left) = &mut run.breach.direct_accesses {
        *left = left.checked_sub(1).ok_or("No direct access remaining")?;
    }
    run.breach.index += 1;
    if choice == Choice::Central && run.breach_server() == "hq" {
        run.breach.hq_accessed += 1;
    }
    let area = Area::slot(choice, run.breach_server())?;
    run.breach.visited.push((uid, area));
    if let Some(scope) = run.interrupted.and_then(|i| i.access_scope) {
        g.queue.resume(Some(scope));
    } else if !run.breach.single_access {
        g.start_rule(crate::Rule::Access);
    }
    if matches!(choice, Choice::Root(_)) {
        let price = root_fee(g, uid);
        if price > 0 {
            current(g)?.breach.prior_access = None;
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
    reveal(g, uid, area.origin().ok_or("Invalid access slot")?)
}

fn reveal(g: &mut Game, uid: Uid, origin: AccessOrigin) -> Result<()> {
    let run = current(g)?;
    run.open(Window::Access);
    run.breach.access = Some(uid);
    // A single access can already have a prohibition from its instruction.
    // Normal accesses cleared the previous prohibition in release_access.
    g.raid_access(uid);
    start_access(g, uid, origin)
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
    game.turn_effects.central_extra_access = 4;
    game.run.as_mut().unwrap().run_effects_mut().ice_rezzes_left = Some(0);
    for _ in 0..2 {
        game = restore(&game);
        let run = game.run.as_ref().unwrap();
        for (central, n) in [("hq", 5), ("rd", 5), ("archives", 1)] {
            assert_eq!(
                1 + additional(&game, run, central, run.successful, |_, _| {}).total,
                n
            );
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
