//! Manual-priority movement and ordinary central-server breaches.
use crate::catalog::{Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};

pub(crate) mod breach_cards;
mod timing;
pub(crate) mod trash;
pub(crate) use timing::run_phase;

#[derive(Clone, Debug)]
pub(crate) struct RetainedGrid {
    pub server: &'static str,
    pub copy: crate::servers::Installed,
    pub archive: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ArchivedIce {
    pub instance: u32,
    pub slot: usize,
    pub public: bool,
}

/// Follow the initiating copy through costs and delayed listeners. Its
/// public address follows that installation into the heap only.
#[derive(Clone, Copy, Debug)]
pub(crate) struct InstalledSource {
    pub id: CardId,
    pub target: crate::rig::RigTarget,
    pub heap: Option<usize>,
}

impl From<&crate::rig::Installed> for InstalledSource {
    fn from(p: &crate::rig::Installed) -> Self {
        Self {
            id: p.id,
            target: p.target(),
            heap: None,
        }
    }
}

/// A physical card can leave its access zone to start an encounter, then
/// return before access resolves. A second copy never inherits the decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AccessLocation {
    Archives(usize),
    Hq(usize),
    Rd(usize),
    Installed(std::num::NonZeroU32),
    ReturnedRoot(&'static str),
}

#[derive(Clone, Debug, Default)]
pub struct Run {
    pub server: &'static str,
    pub position: usize,
    // A redirect changes the attacked server now, but restarts approach
    // only after the current priority window has finished.
    pub(crate) redirected: bool,
    pub(crate) derezzed_ice: bool,
    pub(crate) passed_ice: usize,
    pub(crate) bravado: Vec<u32>,
    // Unrezzed passes do not consume S-Dobrado's first or second encounter.
    pub(crate) encounters: usize,
    pub(crate) free_agendas: Vec<CardId>,
    // The public run balance includes event credits. Track the temporary
    // bad-publicity portion separately for manual allocation.
    pub credits: i16,
    pub(crate) publicity: i16,
    pub(crate) successful: bool,
    pub(crate) virtuoso: Option<u32>,
    // A paid stop can precede the final reaction to a pass or successful
    // run. Keep its phase, credits and settled rows until the owner returns.
    pub(crate) stop_requested: bool,
    // Terminal effects leave the interrupted run window on the table.
    // The public run timing can differ from the prompt phase. Capture
    // it before lethal damage discards the stack of suspended reactions.
    pub(crate) lost_in_window: Option<&'static str>,
    pub(crate) fired_subroutine: bool,
    pub(crate) ryo_trash: bool,
    pub(crate) breached_target: bool,
    // Hosts whose last card was taken from the discard pile this breach.
    // Also marks Heliamphora's once-per-breach replacement.
    pub(crate) hosted_from_archives: Vec<usize>,
    // Pending candidate, consumed on hosting. The other matched copies
    // can still be ordered but cannot access or host its replacement.
    pub(crate) archive_candidate: Option<usize>,
    pub(crate) fire: Option<(CardId, Option<usize>)>,
    pub(crate) approach_source: Option<InstalledSource>,
    pub(crate) standalone: bool,
    // Off-run breaches and nested runs park the previous run here.
    // Its pending matches stay on the shared reaction stack.
    pub(crate) suspended: Option<Box<Run>>,
    pub(crate) deferred: Vec<crate::rig::run_end::Deferred>,
    // Détente and Deep Dive use the access queue for reactions and
    // payments without creating a run or breach in the player's view.
    pub(crate) outside_run: bool,
    // The exempt copy for this access, plus any persistent copy trashed
    // during access. Hosting a root does not make it persistent.
    pub(crate) flagship: Option<u32>,
    retained_flagship: Option<u32>,
    other_accessed: bool,
    // A scored Transport Monopoly may prevent success in any paid run
    // window, even if the run ends before reaching the server.
    pub(crate) no_success: bool,
    pub(crate) ended: bool,
    pub(crate) shred_used: bool,
    pub(crate) interrupt: Option<&'static str>,
    // Printed types accessed from Archives, even if the physical copy
    // leaves Archives before the run-end reaction.
    pub(crate) charm: Vec<CardId>,
    // Overclock remains in play during run-end reactions. Its last printed
    // counter stays visible after the credits cease to be spendable.
    pub(crate) expired_event_credits: Option<i16>,
    pub slot: Option<usize>,
    // An access may outlive both the accessed card and the encountered
    // ice. Own the continuation here, outside either physical piece.
    pub(crate) access_encounter: Option<CardId>,
    pub(crate) moved_access: Option<AccessLocation>,
    // A forced encounter during a breach never advances the run route.
    // Bind its projected ice by installation, separately from the access source.
    pub(crate) access_ice: Option<u32>,
    pub remaining: Vec<usize>,
    pub total: usize,
    pub index: usize,
    pub encounter: Option<crate::encounter::Encounter>,
    // The inner ice has left play, but its paid window can still be open.
    // Keep Konjin off the live board overlay until both players pass.
    pub(crate) suspended_konjin: Option<crate::encounter::SuspendedEncounter>,
    // After a Baklan derez, the closed encounter still supplies settled
    // rows during movement. Never offer breaker actions from this snapshot.
    pub(crate) baklan_rows: Option<Box<(u32, crate::encounter::Encounter)>>,
    // A self-trash removes the ICE immediately, but boosts on the rig
    // survive its nested choices and the rest of the priority window.
    pub(crate) displaced_boosts: Vec<i16>,
    // The current approach, including movement. A replacement cannot
    // inherit it. Archives retains the physical handle even for a card back.
    pub(crate) approached_ice: Option<u32>,
    pub(crate) archived_ice: Option<ArchivedIce>,
    pub(crate) replacement_ice: Option<crate::corp::yagi::Replacement>,
    // Backup Plan marks a physical installation, not a title or server slot.
    pub(crate) last_ice: Option<u32>,
    pub(crate) retry_ice: Option<u32>,
    // The unique GameDragon Pro can retain boosts on only one breaker.
    pub(crate) retained_boost: i16,
    pub(crate) brasilia: Option<crate::approach::brasilia::State>,
    pub(crate) mitra: Option<crate::approach::mitra::Prompt>,
    pub(crate) vacated: bool,
    pub(crate) window_target: Option<u32>,
    // Payment is complete while an outside-pool spend trigger is resolving.
    paid_access: bool,
    pub root: bool,
    // Pinhole Threading accesses one other root without breaching it.
    // Run-end effects and the successful server still use `server`.
    pub(crate) other_root: Option<&'static str>,
    // Eru attacks Archives but opens an ordinary R&D breach, including its root.
    pub(crate) breach_server: Option<&'static str>,
    // A trashed Mahkota keeps modifying trash costs at its server during this run.
    removed_grid: Option<&'static str>,
    // In Runner trash order. A snapshot belongs to this run and server,
    // even if a replacement has since occupied the same root slot.
    pub(crate) persistent: Vec<RetainedGrid>,
    removed_daniela: Option<&'static str>,
    pub(crate) roots: Vec<usize>,
    pub(crate) central: usize,
    // Opportunities beyond the current unvisited pool. A card entering
    // HQ or a shuffle of R&D can make them available during this breach.
    deferred_central: usize,
    pub(crate) broke: bool,
    // Mayfly marks its own physical installation on this run. A run
    // started by a run-end listener has an independent set of marks.
    pub(crate) trash_at_run_end: Vec<crate::rig::RigTarget>,
    hidden: Vec<usize>,
    // Visibility follows physical copies independently of the remaining
    // random targets. Only a completed selection grants knowledge.
    pub(crate) accessed_hq: Vec<(usize, CardId)>,
    pub(crate) stolen: bool,
    pub(crate) stolen_focus: Option<CardId>,
    // CR 7.4.6a. The Runner chooses without seeing the new root card.
    pub(crate) include_root: Option<Box<crate::servers::Inclusion>>,
    // HQ card chosen for Vaporframe. The accessed card remains in Archives.
    pub(crate) vaporframe: Option<usize>,
    pub(crate) recovering: bool,
    pub(crate) protected: Vec<CardId>,
    pub(crate) no_break: Vec<usize>,
    // Each paid Tsarevna keeps its own one-break limit for the entire run.
    // The restriction follows the copy when a different ice leaves the row.
    pub(crate) restricted_ice: Vec<u32>,
    // Store each affected physical copy per ezaM activation. A later install
    // at the same position cannot inherit a previous piece's bonus.
    pub(crate) boosted_ice: Vec<u32>,
    // Thunderbolt grants one additional row per rez to that physical
    // installation until this run ends, including repeat encounters.
    pub(crate) thunderbolt: Vec<u32>,
    // Starlit Knight snapshots the tag count on each encounter. Keep its
    // grants for this physical installation, even after moving inward.
    pub(crate) starlit: Vec<(u32, u8)>,
    pub(crate) weakened_ice: Vec<u32>,
    pub(crate) access_lock: bool,
    approached: Vec<&'static str>,
    pub(crate) adrian: Option<bool>,
    pub(crate) ending_tags: bool,
    pub(crate) detached_tag: Option<Phase>,
}

impl Run {
    // A route swap hides the current ice and its rows even during a
    // forced encounter. The rules still resolve that encounter normally.
    pub(crate) fn projected_encounter(&self) -> Option<&crate::encounter::Encounter> {
        self.encounter
            .as_ref()
            .filter(|_| self.replacement_ice.is_none())
    }

    pub(crate) fn projected_ice(&self) -> Option<u32> {
        if let Some(suspended) = &self.suspended_konjin {
            Some(suspended.departed)
        } else if self.access_encounter.is_some() {
            self.access_ice
        } else {
            self.approached_ice
        }
    }

    /// During a paid window or detached subroutine, the projected ice
    /// can already be in Archives. Never substitute a different encounter
    /// or a newly trashed copy of the same print.
    pub(crate) fn departed_ice(&self, g: &Game) -> Option<ArchivedIce> {
        let ice = self.archived_ice?;
        (!self.ended
            && self.encounter.is_none()
            && self.replacement_ice.is_none()
            && self.projected_ice() == Some(ice.instance)
            && g.archives_public.get(ice.slot) == Some(&ice.public))
        .then_some(ice)
    }

    pub(crate) fn public_departed_ice(&self, g: &Game) -> Option<usize> {
        self.departed_ice(g)
            .filter(|ice| ice.public)
            .map(|ice| ice.slot)
    }

    pub(crate) fn event_balance(&self) -> i16 {
        self.credits - self.publicity
    }
    pub(crate) fn thunderbolt_rows(&self, instance: u32) -> u8 {
        self.thunderbolt.iter().filter(|&&x| x == instance).count() as u8
    }
    pub(crate) fn extra_rows(&self, instance: u32) -> u8 {
        self.thunderbolt_rows(instance)
            + self
                .starlit
                .iter()
                .filter_map(|&(host, n)| (host == instance).then_some(n))
                .sum::<u8>()
    }
    pub(crate) fn strength_bonus(&self, instance: u32) -> i16 {
        self.boosted_ice.iter().filter(|&&x| x == instance).count() as i16
            - 6 * self.weakened_ice.iter().filter(|&&x| x == instance).count() as i16
    }

    // Like oneOtherAccess in engine/access.ts, consult the attacked root
    // between cards. Its current modifier may differ from the one at success.
    fn access_limit(&self, servers: &crate::servers::Servers) -> Option<u32> {
        if self.standalone || self.fire.is_some() || !matches!(self.server, "hq" | "rd") {
            return None;
        }
        servers
            .iter()
            .find(|s| s.id == self.server)?
            .root
            .iter()
            .find(|p| p.rezzed && card(p.id).id == "flagship")
            .map(|p| p.instance)
            .or(self.retained_flagship)
    }

    pub(crate) fn access_server(&self) -> &'static str {
        self.other_root
            .or(self.breach_server)
            .unwrap_or(self.server)
    }

    /// The breach and its public origin stay with the original server.
    /// Only operations on the accessed installation follow its new site.
    pub(crate) fn root_server(&self) -> &'static str {
        match self.moved_access {
            Some(AccessLocation::ReturnedRoot(server)) => server,
            _ => self.access_server(),
        }
    }

    pub(crate) fn in_breach(&self) -> bool {
        !self.ended
            && self.other_root.is_none()
            && (self.breached_target || self.breach_server.is_some())
    }

    /// Before accesses are fixed, Conduit is a live modifier, not an
    /// extra access granted at success. Its source may leave play, gain
    /// counters or be muted while success and breach effects resolve.
    pub(crate) fn central_count(&self, g: &Game) -> usize {
        if self.successful
            && self.access_server() == "rd"
            && g.rig.run_source.is_some_and(|i| !crate::rig::muted(g, i))
        {
            self.central + g.rig.bonus_access()
        } else {
            self.central
        }
    }

    fn steal_grip(&self, g: &Game) -> usize {
        let server = if g.effect.aside_access {
            "rd"
        } else {
            self.access_server()
        };
        2 * (usize::from(self.removed_daniela == Some(server))
            + usize::from(crate::servers::roots::active(
                g,
                Some(server),
                "daniela_jorge_inacio",
            )))
    }

    pub(crate) fn trash_grip(&self, g: &Game) -> usize {
        if self.root
            && let Some(i) = self.slot
        {
            return trash::grip_cost(g, (self.root_server(), false, i));
        }
        0
    }

    pub(crate) fn cannot_steal_or_trash(&self, id: CardId) -> bool {
        self.access_lock || self.protected.contains(&id)
    }
    pub fn seen_hq(&self, i: usize, id: CardId) -> bool {
        !self.ended && self.access_server() == "hq" && self.accessed_hq.contains(&(i, id))
    }

    /// Access candidates follow physical root cards through replacement
    /// and return to HQ. Keep the current total fixed until the next access.
    pub(crate) fn leave_root(&mut self, server: &str, slot: usize) {
        if self.access_server() == server {
            self.roots.retain_mut(|i| {
                if *i == slot {
                    return false;
                }
                *i -= usize::from(*i > slot);
                true
            });
        }
    }

    pub(crate) fn leave_hq(&mut self, hand: &[usize]) {
        if hand.is_empty() {
            return;
        }
        // Rebase once for a simultaneous move. Printed IDs can repeat.
        let rebase = |i: &mut usize| {
            if hand.contains(i) {
                return false;
            }
            *i -= hand.iter().filter(|&&slot| slot < *i).count();
            true
        };
        if let Some(AccessLocation::Hq(i)) = &mut self.moved_access
            && !rebase(i)
        {
            self.moved_access = None;
        }
        if self.access_server() != "hq" {
            return;
        }
        self.accessed_hq.retain_mut(|(i, _)| rebase(i));
        if !self.hidden.is_empty() {
            self.hidden.retain_mut(rebase);
            self.recount_hidden();
        }
        if !self.root
            && let Some(i) = &mut self.slot
            && !rebase(i)
        {
            self.slot = None;
        }
    }
    pub(crate) fn add_hidden_hq(&mut self, added: std::ops::Range<usize>) {
        if self.accessing_pile("hq") {
            self.hidden.extend(added);
        }
    }

    /// Before the first access, access_counted() reads the entire pile. A
    /// draw or recovery during an encounter or success window cannot start
    /// a partial candidate list or cap the pending central allowance.
    fn accessing_pile(&self, server: &str) -> bool {
        self.index > 0 && !self.ended && self.other_root.is_none() && self.access_server() == server
    }

    fn recount_hidden(&mut self) {
        let remaining = self.central + self.deferred_central;
        self.central = remaining.min(self.hidden.len());
        self.deferred_central = remaining - self.central;
    }

    /// Slots are physical copies. A move out of R&D removes a slot while a
    /// move into R&D (even from the same pile) gives the moved card a fresh
    /// UID. Unmoved cards retain their visited status, regardless of print.
    fn rebase_rd(&mut self, remap: impl Fn(usize) -> Option<usize>, fresh: std::ops::Range<usize>) {
        if let Some(AccessLocation::Rd(i)) = self.moved_access {
            self.moved_access = remap(i).map(AccessLocation::Rd);
        }
        if !self.accessing_pile("rd") || self.central + self.deferred_central == 0 {
            return;
        }
        self.hidden.retain_mut(|i| {
            let Some(pos) = remap(*i) else {
                return false;
            };
            *i = pos;
            !fresh.contains(i)
        });
        if !fresh.is_empty() {
            self.hidden.extend(fresh);
            self.hidden.sort_unstable();
        }
        self.recount_hidden();
    }

    pub(crate) fn leave_rd(&mut self, slot: usize) {
        self.rebase_rd(|i| (i != slot).then_some(i - usize::from(i > slot)), 0..0);
    }

    pub(crate) fn reorder_rd(&mut self, order: &[usize]) {
        self.rebase_rd(
            |i| Some(order.iter().position(|&old| old == i).unwrap_or(i)),
            0..order.len(),
        );
    }

    pub(crate) fn bottom_rd(&mut self, len: usize) {
        self.rebase_rd(|i| Some(i.checked_sub(1).unwrap_or(len - 1)), len - 1..len);
    }

    pub(crate) fn add_archives(&mut self, slots: std::ops::Range<usize>) {
        if self.accessing_pile("archives") && self.adrian != Some(true) {
            self.remaining.extend(slots);
        }
    }

    /// Keep the current access total fixed. Only the next access counts
    /// the surviving copies and any later arrivals in their new slots.
    pub(crate) fn leave_archive(&mut self, slot: usize) {
        if let Some(AccessLocation::Archives(i)) = self.moved_access {
            self.moved_access =
                (i != slot).then_some(AccessLocation::Archives(i - usize::from(i > slot)));
        }
        self.remaining.retain_mut(|i| {
            if *i == slot {
                return false;
            }
            *i -= usize::from(*i > slot);
            true
        });
    }

    /// An interrupted access keeps its original piece even when a card moves
    /// between piles. Match the departing slot *before* rebasing that pile.
    pub(crate) fn move_access(&mut self, from: AccessLocation, to: AccessLocation) {
        if let AccessLocation::Rd(pos) = to {
            self.rebase_rd(|i| Some(i + usize::from(i >= pos)), pos..pos + 1);
        }
        if self.moved_access == Some(from) {
            self.moved_access = Some(to);
        }
    }

    pub(crate) fn leave_top_rd(&mut self, n: usize) -> bool {
        self.rebase_rd(|i| i.checked_sub(n), 0..0);
        if self.accessing_pile("rd")
            && !self.root
            && let Some(i) = self.slot
        {
            self.slot = i.checked_sub(n);
            return self.slot.is_none();
        }
        false
    }

    /// Return true if the draw also moved the card being accessed out of R&D.
    pub(crate) fn central_draw(&mut self, added: std::ops::Range<usize>) -> bool {
        if let Some(AccessLocation::Rd(i)) = self.moved_access
            && i < added.len()
        {
            self.moved_access = Some(AccessLocation::Hq(added.start + i));
        }
        let moved = self.leave_top_rd(added.len());
        self.add_hidden_hq(added);
        moved
    }

    pub fn focused(&self, g: &Game) -> Option<CardId> {
        if let Some((id, _)) = crate::reactions::access_trash(g) {
            return Some(id);
        }
        let i = self.slot?;
        if g.effect.aside_access {
            return g.effect.aside.get(i).map(|p| p.id);
        }
        if self.root {
            return g.servers.get((self.root_server(), false, i)).map(|p| p.id);
        }
        match self.access_server() {
            "hq" => g.deal.corp.hand.get(i).copied(),
            "rd" => g.deal.corp.deck.get(i).copied(),
            _ => g.discard[0].get(i).copied(),
        }
    }

    /// Audience is fixed at the start of access, before a steal moves the
    /// agenda. Cards set aside from R&D are already outside the deck.
    pub(crate) fn deck_access(&self, g: &Game) -> bool {
        self.access_server() == "rd" && !self.root && !g.effect.aside_access
    }

    pub(crate) fn counted_access(&self, g: &Game) -> bool {
        !self.outside_run
            && self.other_root.is_none()
            && self.flagship.is_none()
            && !g.effect.aside_access
    }

    pub(crate) fn visible_access(&self, g: &Game) -> Option<CardId> {
        let id = self
            .access_encounter
            .or(self.stolen_focus)
            .or_else(|| self.focused(g))?;
        // Only reveal an R&D access to the Corp at an explicit reveal prompt.
        if g.side == Side::Corp
            && self.deck_access(g)
            && !matches!(
                card(id).id.as_str(),
                "behold"
                    | "byte"
                    | "mavirus"
                    | "increased_drop_rates"
                    | "ganked"
                    | "nightmare_archive"
                    | "esca"
            )
        {
            return None;
        }
        Some(id)
    }
}

// The removed pile is append-only. Keep newly removed cards behind cards
// already in the play area when the Runner began installing.
fn removals(g: &Game, side: Side) -> (&[CardId], &[CardId]) {
    let removed = &g.servers.removed;
    let boundary = match side {
        Side::Corp => removed.len(),
        Side::Runner => g.rig.removed_before_install().unwrap_or(removed.len()),
    };
    removed.split_at(boundary)
}

pub(crate) fn event_slot(g: &Game) -> usize {
    g.delayed.event_slot.unwrap_or_else(|| {
        removals(g, Side::Runner)
            .0
            .iter()
            .filter(|&&id| card(id).side == Side::Runner)
            .count()
    })
}

fn resolving_cards(g: &Game, side: Side) -> impl Iterator<Item = CardId> + '_ {
    g.delayed
        .operation_parents
        .iter()
        .map(|&(id, _)| id)
        .chain(g.resolving)
        .chain(g.effect.recovered)
        .filter(move |&id| card(id).side == side)
}

/// Both paid removal prompts open immediately after appending their
/// source. Locate that entry even with an event and a duplicate in play.
pub(crate) fn last_runner_removal(g: &Game) -> Option<usize> {
    if card(*g.servers.removed.last()?).side != Side::Runner {
        return None;
    }
    let (settled, later) = removals(g, Side::Runner);
    if !later.is_empty() {
        // Removals during an install follow the incoming card.
        return projected_other(g, Side::Runner, g.side.is_corp())
            .count()
            .checked_sub(1);
    }
    let mut slot = settled
        .iter()
        .filter(|&&id| card(id).side == Side::Runner)
        .count()
        .checked_sub(1)?;
    if event_slot(g) <= slot {
        slot += resolving_cards(g, Side::Runner).count();
    }
    Some(slot)
}

pub(crate) fn other_cards(g: &Game, side: Side) -> impl Iterator<Item = CardId> + '_ {
    let (removed, _) = removals(g, side);
    let (early, late) = removed.split_at(g.delayed.lockdown_slot.unwrap_or(removed.len()));
    let settled = early
        .iter()
        .copied()
        .chain(g.delayed.lockdown)
        .chain(late.iter().copied())
        .filter(move |&id| card(id).side == side);
    let slot = if side.is_corp() {
        g.delayed.commandment_slot.unwrap_or(removed.len() + 1)
    } else {
        event_slot(g)
    };
    settled
        .clone()
        .take(slot)
        .chain(resolving_cards(g, side))
        .chain(settled.skip(slot))
        .chain(
            g.effect
                .revealed
                .iter()
                .copied()
                .filter(move |_| !side.is_corp()),
        )
        .chain(
            g.effect
                .aside
                .iter()
                .map(|p| p.id)
                .filter(move |_| side.is_corp()),
        )
}

/// Keep the verifier and policy in the same physical play-area order.
/// Hosted incoming programs are already represented on their host.
pub(crate) fn projected_other(
    g: &Game,
    side: Side,
    show_ob: bool,
) -> impl Iterator<Item = CardId> + '_ {
    let (_, later) = removals(g, side);
    other_cards(g, side)
        .chain(g.identity.ob.filter(|_| show_ob).and_then(|o| o.held))
        .chain(g.revealed)
        .chain(g.rig.nested.aside.iter().copied())
        .chain(g.rig.other_program())
        .chain(later.iter().copied())
        .filter(move |&id| card(id).side == side)
}

pub fn initiate(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let server = a.server.ok_or("Missing run target")?;
    if !crate::servers::roots::can_run(g, server) {
        return Err("Unsupported prohibited remote from run effect");
    }
    // A basic run opts in to its printed price directly. A run originating
    // in a played event can still be declined after the event resolves.
    let fee = crate::identity::run_cost(g, server);
    if fee > 0 && (g.resolving.is_some() || g.rig.fire_start.is_some()) {
        // Overclock is funded before the run offer. Its credits become
        // spendable during the run, after paying to initiate it.
        if g.resolving.is_some_and(|id| card(id).id == "overclock") {
            g.effect.credits = 5;
        }
        g.effect.event_toll = Some(crate::effects::EventToll::Initial(server));
        g.phase = Phase::Effect;
        return Ok(());
    }
    // Only a basic run pays a click here. Installed abilities enter via
    // accepted_toll even when paying their own costs removed the source.
    if g.rig.run_source.is_none() && g.resolving.is_none() && g.rig.fire_start.is_none() {
        g.clicks[1] -= 1;
    }
    accepted_toll(g, server)
}

pub(super) fn accepted_toll(g: &mut Game, server: &'static str) -> Result<(), &'static str> {
    begin(g, server, false)
}

fn begin(g: &mut Game, server: &'static str, free: bool) -> Result<(), &'static str> {
    start(g, server, free, None)
}

fn start(
    g: &mut Game,
    server: &'static str,
    free: bool,
    parent: Option<Box<Run>>,
) -> Result<(), &'static str> {
    let s = g
        .servers
        .iter()
        .find(|s| s.id == server)
        .ok_or("Unknown server")?;
    let position = s.ice.len();
    if !free {
        g.clicks[1] = g.clicks[1]
            .checked_sub(crate::servers::roots::run_clicks(g, server))
            .ok_or("Cannot pay Cold Site Server clicks")?;
        let fee = crate::identity::run_cost(g, server);
        let funds = if g.effect.pool_locked {
            &mut g.effect.credits
        } else {
            &mut g.credits[1]
        };
        if *funds < fee {
            return Err("Cannot pay run fee");
        }
        *funds -= fee;
    }
    let credits = match g.resolving.map(|id| card(id).id.as_str()) {
        Some("overclock") => 5,
        Some("concerto" | "aircheck" | "trick_shot") => g.effect.credits,
        _ => 0,
    };
    g.rig.note_run(server);
    if let Some(runs) = &mut g.structured_runs {
        let counts = runs.entry(server).or_default();
        counts[0] = counts[0]
            .checked_add(1)
            .ok_or("Too many public run starts")?;
    }
    #[cfg(feature = "listener-audit")]
    if let Some(events) = &mut g.run_events {
        events.push(("start", server));
    }
    g.run = Some(Run {
        server,
        position,
        retry_ice: parent
            .as_ref()
            .and_then(|r| if free { r.last_ice } else { None }),
        suspended: parent,
        fire: g.rig.fire_start.take(),
        approach_source: g
            .rig
            .run_source
            .map(|i| &g.rig.pieces[i])
            .filter(|p| {
                crate::reactions::triggers(p.id)
                    .on_before_approach
                    .is_some()
            })
            .map(InstalledSource::from),
        credits: credits + i16::from(g.bad_pub),
        publicity: i16::from(g.bad_pub),
        ..Run::default()
    });
    g.phase = Phase::Initiation;
    let mut window = crate::reactions::Window::interrupt(g, "runStart", Phase::RootChoice, |g| {
        // During runStart, removing the outermost ice leaves the original
        // position visible. At the end, approach from outside the new row.
        if let Some(r) = &mut g.run
            && let Some(s) = g.servers.iter().find(|s| s.id == r.server)
        {
            r.position = s.ice.len();
        }
        g.side = Side::Runner;
        Ok(())
    });
    crate::servers::roots::run_start(g, &mut window)?;
    crate::rig::run_start(g, &mut window)?;
    if !window.is_empty() {
        window.start(g)?;
    }
    if g.winner.is_some() {
        g.run.as_mut().unwrap().lost_in_window = Some(Phase::Initiation.name());
        return Ok(());
    }
    Ok(())
}

pub(crate) fn sync_start(g: &mut Game) -> Result<(), &'static str> {
    if crate::rig::credits::money(g, crate::rig::credits::Purpose::Other) >= 4 {
        g.effect.sync = true;
        g.phase = Phase::Effect;
    } else {
        g.effect.sync_tag = crate::identity::take_tag(g)?;
    }
    Ok(())
}

/// A remote disappears as soon as its last installed card leaves. Keep the
/// run alive through the paid ability, nested choices and both passes (CR
/// 8.5.8). Outside priority, check after the resolving effect has returned.
pub(crate) fn finish_if_vanished(g: &mut Game) -> bool {
    let server = g.run.as_ref().unwrap().server;
    if !server.starts_with("remote") || g.servers.iter().any(|s| s.id == server) {
        return false;
    }
    g.side = Side::Runner;
    g.passed = false;
    finish(g);
    true
}

/// Complete a run after the effect that ended it has resolved. Corp attempts
/// go through Stop::attempt and its wouldEndRun window before reaching here.
/// A breach can finish normally even when success was prevented.
pub(crate) fn finish(g: &mut Game) {
    if g.run.as_ref().is_some_and(|r| r.standalone) {
        // A click ability can start a breach outside a run. The access
        // queue is shared, but this is not a new run-end timing window.
        g.run = g.run.take().unwrap().suspended.map(|outer| *outer);
        if g.run.is_some() {
            finish(g);
        } else {
            crate::effects::finish(g);
        }
        return;
    }
    if g.run.as_ref().is_some_and(|r| r.ended) {
        let result = if crate::reactions::current(g, "runEnd") {
            crate::reactions::resume(g)
        } else {
            Err("Missing parent run-end window")
        };
        if let Err(reason) = result {
            g.run.as_mut().unwrap().interrupt = Some(reason);
        }
        return;
    }
    g.reactions.end_run();
    if let Err(reason) = crate::encounter::complete_fire(g) {
        g.run.as_mut().unwrap().interrupt = Some(reason);
        return;
    }
    if crate::reactions::current(g, "passIce") {
        g.run.as_mut().unwrap().stop_requested = true;
    }
    if let Err(reason) = crate::encounter::encounter_end(g, crate::encounter::after_stop) {
        g.run.as_mut().unwrap().interrupt = Some(reason);
    }
}

// Encounter-end and boost cleanup have already run when the suspended
// pass finally returns. Neither is replayed on the settled outer ice.
pub(crate) fn finish_after_pass(g: &mut Game) -> Result<(), &'static str> {
    if let Some(r) = &mut g.run {
        r.displaced_boosts.clear();
        if r.access_encounter.take().is_some() {
            r.moved_access = None;
            r.access_ice = None;
            r.archived_ice = None;
            r.encounter = None;
        }
        if g.resolving.is_some_and(|id| {
            matches!(
                card(id).id.as_str(),
                "overclock" | "concerto" | "aircheck" | "trick_shot"
            )
        }) {
            let balance = r.event_balance();
            g.effect.credits = *r.expired_event_credits.get_or_insert(balance);
        }
        r.credits = 0;
        r.publicity = 0;
        r.ended = true;
    }
    crate::rig::run_end::begin(g)
}

pub(crate) fn complete_end(g: &mut Game) -> Result<(), &'static str> {
    crate::breakers::finish(g);
    let run = g.run.take().ok_or("Missing completed run")?;
    g.side = Side::Runner;
    if let Some(mut parent) = run.suspended {
        // The two runs shared one event. Restore the suspended board
        // context but retain the balance left by the nested run.
        if parent.expired_event_credits.is_some() {
            parent.expired_event_credits = Some(g.effect.credits);
        }
        g.run = Some(*parent);
        if !crate::reactions::current(g, "runEnd") {
            return Err("Missing suspended run-end window");
        }
        return crate::reactions::resume(g);
    }
    crate::effects::after_run_attempt(g);
    Ok(())
}

pub(crate) fn second_run(g: &mut Game, server: &'static str) -> Result<(), &'static str> {
    if !crate::reactions::current(g, "runEnd") || g.run.as_ref().is_none_or(|r| !r.ended) {
        return Err("Missing run-end source for second run");
    }
    let previous = g.run.take().unwrap();
    g.effect.again = true;
    let retry = g
        .resolving
        .is_some_and(|id| card(id).id == "always_have_a_backup_plan");
    // A retry starts a fresh run on the original server without tolls.
    let server = if retry { previous.server } else { server };
    start(g, server, retry, Some(Box::new(previous)))
}

fn choose(g: &mut Game, index: usize) -> Result<(), &'static str> {
    if crate::rig::breach_tools::host(g, index)? {
        return Ok(());
    }
    choose_without_host(g, index)
}

pub(crate) fn choose_without_host(g: &mut Game, index: usize) -> Result<(), &'static str> {
    let r = g.run.as_mut().unwrap();
    r.root = index < r.roots.len();
    let mut exempt = false;
    r.slot = Some(if r.root {
        let i = r.roots.remove(index);
        let p = g
            .servers
            .get_mut((r.access_server(), false, i))
            .ok_or("Missing queued root access")?;
        exempt = r.flagship == Some(p.instance);
        p.seen = true;
        i
    } else if r.access_server() == "archives" {
        r.remaining.remove(index - r.roots.len())
    } else {
        r.central -= 1;
        let i = if r.access_server() == "hq" {
            if let Some(trace) = &mut g.samples {
                trace.push(r.hidden.len())
            }
            g.deal.chance.random(r.hidden.len())
        } else {
            0
        };
        r.hidden.remove(i)
    });
    let id = g
        .run
        .as_ref()
        .unwrap()
        .focused(g)
        .ok_or("Invalid access target")?;
    let r = g.run.as_mut().unwrap();
    if !r.root && r.access_server() == "hq" && !g.effect.aside_access {
        r.accessed_hq.push((r.slot.unwrap(), id));
    }
    // An Archives card hosted instead of accessed never reaches this point.
    r.other_accessed |= !exempt;
    r.index += 1;
    g.identity.accessed = true;
    g.phase = Phase::Access;
    breach_cards::on_access(g, id)
}

/// Match.shuffle gives every R&D card a fresh UID. Prior visits no longer
/// exclude any slot, but a suspended encounter follows its physical card
/// through the same swaps. The original access total lasts until next().
pub(crate) fn shuffle_rd(g: &mut Game) {
    let deck = &mut g.deal.corp.deck;
    if let Some(samples) = &mut g.samples {
        samples.extend((2..=deck.len()).rev());
    }
    let tracked = g.run.as_mut().and_then(|r| {
        if r.accessing_pile("rd") && !g.effect.aside_access {
            r.hidden.clear();
            if r.central + r.deferred_central > 0 {
                r.hidden.extend(0..deck.len());
                r.recount_hidden();
            }
        }
        match &mut r.moved_access {
            Some(AccessLocation::Rd(i)) => Some(i),
            _ => None,
        }
    });
    g.deal.chance.shuffle_tracking(deck, tracked);
}

/// A search that started shuffles even if no eligible card was taken.
pub(crate) fn search_rd_to_hq(g: &mut Game, slot: Option<usize>) {
    if let Some(i) = slot {
        let hq = g.deal.corp.hand.len();
        g.deal.corp.hand.push(g.deal.corp.deck.remove(i));
        if let Some(r) = &mut g.run {
            r.move_access(AccessLocation::Rd(i), AccessLocation::Hq(hq));
            r.leave_rd(i);
            r.add_hidden_hq(hq..hq + 1);
        }
    }
    shuffle_rd(g);
}

/// Match the access generator's zone check after the encounter. If the same
/// piece came back, the original decision resumes without replaying its
/// on-access effects. Installed is one zone even across different servers.
pub(crate) fn after_access_encounter(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    let r = g.run.as_mut().unwrap();
    match r.moved_access.take() {
        Some(AccessLocation::Installed(instance)) if r.root => {
            let Some((server, false, slot)) = crate::reactions::installed_site(g, instance) else {
                return next(g);
            };
            let r = g.run.as_mut().unwrap();
            r.moved_access = Some(AccessLocation::ReturnedRoot(server));
            r.slot = Some(slot);
        }
        Some(location @ AccessLocation::Hq(i)) if !r.root && r.access_server() == "hq" => {
            r.slot = Some(i);
            r.moved_access = Some(location);
        }
        Some(AccessLocation::Rd(i)) if !r.root && r.access_server() == "rd" => r.slot = Some(i),
        _ => return next(g),
    }
    if g.run.as_ref().unwrap().focused(g) != Some(id) {
        return Err("Missing returned access source");
    }
    Ok(())
}

pub(crate) fn next(g: &mut Game) -> Result<(), &'static str> {
    let r = g.run.as_mut().unwrap();
    if g.effect.aside_access && r.outside_run {
        let remaining = r.slot;
        crate::effects::finish_dive(g, remaining);
        return Ok(());
    }
    r.slot = None;
    r.moved_access = None;
    r.stolen_focus = None;
    if g.effect.aside_access {
        crate::effects::finish_aside(g);
        return Ok(());
    }
    if r.other_root.take().is_some() {
        finish(g);
        return Ok(());
    }
    if r.deferred_central > 0 {
        // The current access keeps its original total through its reactions.
        // Recount only as the next access is offered.
        r.recount_hidden();
    }
    // Filter the next choice, not the underlying access allowance. Even
    // when only Flagship is currently legal, hosting it can reopen the rest.
    r.flagship = r.access_limit(&g.servers);
    if let Some(instance) = r.flagship {
        r.total = 0;
        if r.other_accessed {
            if let Some(index) = r.roots.iter().position(|&i| {
                g.servers
                    .get((r.access_server(), false, i))
                    .is_some_and(|p| p.instance == instance)
            }) {
                return choose_without_host(g, index);
            }
            finish(g);
            return Ok(());
        }
    } else {
        // Access candidates are refreshed between cards. Hermes can
        // remove a pending root during the prior card's steal reactions.
        r.total = r.index + r.roots.len() + r.remaining.len() + r.central;
    }
    match r.remaining.len() + r.roots.len() + usize::from(r.central > 0) {
        0 => finish(g),
        1 => return choose(g, 0),
        _ => {
            if r.roots
                .iter()
                .any(|&i| g.servers.get((r.access_server(), false, i)).is_none())
            {
                return Err("Missing queued root access");
            }
            if r.remaining.iter().any(|&i| i >= g.discard[0].len()) {
                return Err("Missing queued Archives access");
            }
            g.phase = Phase::SelectAccess;
        }
    }
    Ok(())
}

// Match after the last pass on the original server. Approach-server
// listeners on the destination wait for the redirect and its payment.
fn before_approach(g: &mut Game) -> Result<(), &'static str> {
    use crate::reactions::{self, BeforeApproach, Source, Window, triggers};
    let mut w = Window::nested(g, "beforeApproach", Phase::RigChoice, breach);
    crate::rig::baker::listen(g, &mut w)?;
    if let Some(rule) = g.resolving.and_then(|id| triggers(id).on_before_approach) {
        if rule != BeforeApproach::MaintenanceAccess {
            return Err("Unknown beforeApproach event");
        }
        w.push(Source::event(g)?, "beforeApproach", |g, _| {
            let run = g.run.as_mut().unwrap();
            if run.server == "archives" {
                run.server = "hq";
            }
            reactions::resume(g)
        });
    }
    if w.is_empty() {
        return breach(g);
    }
    w.start(g)
}

// Count approaches per server. A new approach after returning outside
// matches a fresh window, but does not reset first-approach abilities.
pub(crate) fn breach(g: &mut Game) -> Result<(), &'static str> {
    let r = g.run.as_mut().unwrap();
    let server = r.server;
    let first = !r.approached.contains(&server);
    if first {
        r.approached.push(server);
    }
    let mut w = crate::reactions::Window::nested(g, "approachServer", Phase::Toll, reach_server);
    crate::servers::roots::approach_server(g, server, first, &mut w)?;
    if w.is_empty() {
        return reach_server(g);
    }
    w.start(g)
}

fn reach_server(g: &mut Game) -> Result<(), &'static str> {
    if finish_if_vanished(g) {
        return Ok(());
    }
    if g.run.as_ref().unwrap().position > 0 {
        crate::approach::start(g);
        return Ok(());
    }
    let server = g.run.as_ref().unwrap().server;
    let s = g.servers.iter().find(|s| s.id == server).unwrap();
    let r = g.run.as_mut().unwrap();
    r.roots.extend(0..s.root.len());
    r.flagship = r.access_limit(&g.servers);
    if r.flagship.is_some() {
        r.no_success = true;
    }
    if r.no_success {
        r.central = 1;
        // Reaching the server still causes a breach. Only the success
        // window and the effects conditional on success are skipped.
        return crate::effects::breach::begin(g);
    }
    r.central = 1;
    r.successful = true;
    if let Some(runs) = &mut g.structured_runs {
        // A redirect can succeed at a server with zero starts.
        runs.entry(server).or_default()[1] = 1;
    }
    #[cfg(feature = "listener-audit")]
    if let Some(events) = &mut g.run_events {
        events.push(("success", server));
    }
    let mut window = crate::reactions::Window::new("success", Phase::Trigger, after_success);
    crate::rig::success(g, server, &mut window)?;
    crate::servers::roots::success(g, server, &mut window)?;
    g.success = true;
    window.start(g)
}

pub(crate) fn argus(g: &mut Game, _: Action) -> Result<(), &'static str> {
    let server = g.run.as_ref().ok_or("Missing Argus run")?.server;
    if g.servers
        .iter()
        .any(|s| s.id == server && !s.ice.is_empty())
    {
        crate::encounter::reactions::meat(g, 2, crate::encounter::Resume::Argus)?;
        if g.winner.is_some() || g.phase == Phase::Damage {
            return Ok(());
        }
    }
    crate::reactions::resume(g)
}

fn after_success(g: &mut Game) -> Result<(), &'static str> {
    g.side = Side::Runner;
    g.phase = Phase::ApproachServer;
    if g.run
        .as_ref()
        .ok_or("Missing successful run")?
        .stop_requested
    {
        finish(g);
        return Ok(());
    }
    crate::rig::replacement::begin(g)
}

pub(crate) fn pinhole(g: &mut Game) -> Result<(), &'static str> {
    // The replacement still consumes the breach when Adrian Seis
    // restricts access to itself. No card in another root is eligible.
    let run = g.run.as_ref().unwrap();
    let server = run.server;
    if run.adrian != Some(true)
        && g.servers
            .iter()
            .any(|s| s.id != server && !s.root.is_empty())
    {
        g.phase = Phase::Effect;
        return Ok(());
    }
    // Replacement cancels this breach even when no other root exists.
    finish(g);
    Ok(())
}

pub(crate) fn pinhole_targets(g: &Game, out: &mut Vec<Action>) {
    let attacked = g.run.as_ref().unwrap().server;
    for s in g.servers.iter().filter(|s| s.id != attacked) {
        for (i, p) in s.root.iter().enumerate() {
            out.push(Action {
                kind: "select",
                purpose: Some("access"),
                id: (p.rezzed || p.faceup()).then_some(p.id),
                site: Some((s.id, false, i)),
                ..Default::default()
            });
        }
    }
}

pub(crate) fn pinhole_select(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut legal = vec![];
    pinhole_targets(g, &mut legal);
    if !legal.contains(&a) {
        return Err("Invalid Pinhole Threading target");
    }
    let (server, _, slot) = a.site.unwrap();
    let r = g.run.as_mut().unwrap();
    r.other_root = Some(server);
    r.roots.clear();
    r.roots.push(slot);
    r.central = 0;
    choose(g, 0)
}

pub(crate) fn direct_hq(g: &mut Game) -> Result<(), &'static str> {
    let n = g.deal.corp.hand.len();
    if n == 0 || g.run.is_some() {
        return Err("Invalid direct access from HQ");
    }
    if let Some(trace) = &mut g.samples {
        trace.push(n);
    }
    let slot = g.deal.chance.random(n);
    direct_access(g, "hq", slot, g.deal.corp.hand[slot])
}

pub(crate) fn direct_access(
    g: &mut Game,
    server: &'static str,
    slot: usize,
    id: CardId,
) -> Result<(), &'static str> {
    if g.run.is_some() {
        return Err("Nested off-run access");
    }
    g.run = Some(Run {
        server,
        standalone: true,
        outside_run: true,
        slot: Some(slot),
        index: 1,
        ..Default::default()
    });
    g.identity.accessed = true;
    g.phase = Phase::Access;
    breach_cards::on_access(g, id)
}

pub(crate) fn standalone_rd(g: &mut Game) -> Result<(), &'static str> {
    standalone_breach(g, "rd")
}

pub(crate) fn follow_up_hq(g: &mut Game) -> Result<(), &'static str> {
    if g.run.as_ref().is_none_or(|r| !r.ended || r.standalone) {
        return Err("Invalid Virtuoso follow-up");
    }
    standalone_breach(g, "hq")
}

fn standalone_breach(g: &mut Game, server: &'static str) -> Result<(), &'static str> {
    let target = g.servers.iter().find(|s| s.id == server).unwrap();
    if target
        .root
        .iter()
        .any(|p| p.rezzed && matches!(card(p.id).id.as_str(), "flagship" | "adrian_seis"))
    {
        return Err("Unsupported restricted standalone breach");
    }
    g.run = Some(Run {
        server,
        suspended: g.run.take().map(Box::new),
        standalone: true,
        central: 1,
        roots: (0..target.root.len()).collect(),
        ..Run::default()
    });
    crate::effects::breach::begin(g)
}

pub(crate) fn begin_access(g: &mut Game) -> Result<(), &'static str> {
    let run = g.run.as_mut().unwrap();
    run.breached_target |= run.access_server() == run.server;
    crate::rig::tags::access(g)
}

pub(crate) fn access_counted(g: &mut Game) -> Result<(), &'static str> {
    use crate::reactions::{self, ArchivesFlipped, Source, Window, triggers};
    let mut n = g.run.as_ref().unwrap().central_count(g);
    let r = g.run.as_mut().unwrap();
    if matches!(r.access_server(), "hq" | "rd") {
        n += std::mem::take(&mut g.rig.next_main);
    }
    let mut flipped = 0;
    r.hidden.clear();
    r.deferred_central = 0;
    r.accessed_hq.clear();
    r.hosted_from_archives.clear();
    match r.access_server() {
        "hq" => r.hidden.extend(0..g.deal.corp.hand.len()),
        // Keep every unvisited slot when later cards can be reached after
        // an intervening draw, insertion or reorder. A lone access has no
        // later candidates to track.
        "rd" if n > 0 => {
            let len = g.deal.corp.deck.len();
            let count = if n == 1 && r.roots.is_empty() {
                len.min(1)
            } else {
                len
            };
            r.hidden.extend(0..count);
        }
        "archives" => {
            flipped = g.archives_public.iter().filter(|&&public| !public).count();
            g.archives_public.fill(true);
            r.remaining.extend(0..g.discard[0].len());
        }
        _ => {}
    }
    r.central = r.hidden.len().min(n);
    if r.adrian == Some(true) {
        r.central = 0;
        r.remaining.clear();
        // The psi game kept only Adrian's physical copy on the attacked
        // server. A replacement breach builds a fresh root list elsewhere.
        // Its breach triggers still resolve, but none of its roots qualify.
        if r.access_server() != r.server {
            r.roots.clear();
        }
    }
    if matches!(r.access_server(), "hq" | "rd") && r.adrian != Some(true) {
        r.deferred_central = n - r.central;
    }
    if r.flagship.is_some() {
        r.total = 0;
    } else {
        r.total = r.remaining.len() + r.roots.len() + r.central;
    }
    if flipped >= 2 {
        let mut w = Window::new("archivesFlipped", Phase::SelectAccess, next);
        for (i, p) in g.rig.active(g.serial) {
            if triggers(p.id).on_flipped == Some(ArchivesFlipped::Nurse) {
                w.push(Source::rig(g, i)?, "archivesFlipped", |g, _| {
                    crate::rig::draw::then(g, 2, Phase::SelectAccess, reactions::resume)
                });
            }
        }
        return w.start(g);
    }
    next(g)
}

fn trash_cost(g: &Game, r: &Run, p: &crate::catalog::Card) -> Option<i16> {
    let mut amount = i16::from(p.trash?);
    if r.root
        && p.kind == Kind::Asset
        && (r.removed_grid == Some(r.access_server())
            || crate::servers::roots::active(g, Some(r.access_server()), "mahkota_langit_grid"))
    {
        amount += 2;
    }
    if g.rig.pieces.iter().any(|q| card(q.id).id == "demolisher") {
        amount = (amount - 1).max(0);
    }
    Some(amount)
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    let r = g.run.as_ref().unwrap();
    let choice = Action {
        kind: "choice",
        ..Action::default()
    };
    match g.phase {
        Phase::Toll => {
            if g.rig.funding.is_some() {
                out.extend(crate::rig::credits::choices(g).map(|n| Action {
                    contribution: Some(n),
                    ..choice
                }));
                return;
            }
            let choice = Action {
                purpose: Some("mode"),
                ..choice
            };
            out.push(Action {
                mode: Some("end"),
                ..choice
            });
            if g.clicks[1] >= 2 {
                out.push(Action {
                    mode: Some("click"),
                    click_cost: Some(2),
                    ..choice
                });
            }
            if crate::rig::credits::money(g, crate::rig::credits::Purpose::Other) >= 5 {
                out.push(Action {
                    mode: Some("pay"),
                    credit_cost: Some(5),
                    ..choice
                });
            }
        }
        Phase::ApproachIce | Phase::Inward => crate::approach::options(g, out),
        Phase::AccessChoice if g.effect.eye => {
            out.extend(
                g.deal
                    .runner
                    .hand
                    .iter()
                    .enumerate()
                    .map(|(i, &id)| Action {
                        kind: "select",
                        id: Some(id),
                        hand: Some(i),
                        purpose: Some("trash"),
                        ..Default::default()
                    }),
            );
        }
        Phase::AccessChoice if g.rig.carnivore.is_some() => {
            crate::rig::heap::payment_options(g, out)
        }
        Phase::AccessChoice => breach_cards::options(g, out),
        Phase::Funding => {
            if g.rig.shackleton.is_some() {
                out.extend([true, false].map(|answer| Action {
                    answer: Some(answer),
                    ..choice
                }));
                return;
            }
            for n in crate::rig::credits::choices(g) {
                out.push(Action {
                    contribution: Some(n),
                    ..choice
                });
            }
        }
        Phase::SelectAccess => {
            let choice = Action {
                purpose: Some("access"),
                ..choice
            };
            for &i in &r.roots {
                let site = (r.access_server(), false, i);
                let p = g.servers.get(site).unwrap();
                out.push(Action {
                    id: (p.rezzed || p.faceup()).then_some(p.id),
                    site: Some(site),
                    ..choice
                });
            }
            for &i in &r.remaining {
                out.push(Action {
                    id: g.archives_public[i].then_some(g.discard[0][i]),
                    archives: Some(i),
                    ..choice
                });
            }
            if r.central > 0 {
                out.push(choice)
            }
        }
        Phase::Access => {
            let id = r.focused(g).unwrap();
            let p = card(id);
            let locked = r.cannot_steal_or_trash(id);
            if p.kind == Kind::Agenda && (r.other_root.is_some() || locked) {
                out.push(Action {
                    access: Some("leave"),
                    ..choice
                });
                if !locked {
                    crate::rig::access_abilities(g, out);
                }
            } else if p.kind == Kind::Agenda {
                breach_cards::agenda_options(g, p, out);
                crate::rig::access_abilities(g, out);
            } else {
                out.push(Action {
                    access: Some("leave"),
                    ..choice
                });
                if !locked
                    && (r.root || r.access_server() != "archives")
                    && g.deal.runner.hand.len() >= r.trash_grip(g)
                    && let Some(price) = trash_cost(g, r, p)
                    && crate::rig::credits::money(g, crate::rig::credits::Purpose::Trash) >= price
                {
                    out.push(Action {
                        access: Some("trash"),
                        credit_cost: Some(price),
                        ..choice
                    });
                }
                crate::rig::access_abilities(g, out);
                if locked {
                    // Ansel and Perfect Recall prevent trashing via programs too.
                    // Non-trash abilities such as Cupellation still work.
                    out.retain(|a| a.access != Some("trash"));
                }
            }
        }
        _ => {
            if matches!(g.phase, Phase::Initiation | Phase::ApproachServer) {
                crate::corp::options(g, out);
            } else if g.phase == Phase::Movement {
                crate::servers::roots::paid_options(g, out);
            }
            if g.phase != Phase::Jack {
                crate::rig::priority(g, out);
            }
            out.push(Action {
                kind: "continue",
                ..Action::default()
            });
            if g.phase == Phase::Jack {
                out.push(Action {
                    kind: "jack-out",
                    ..Action::default()
                });
            }
        }
    }
}

/// Removal moves the card to the end of the Corp's public 'other' pile.
/// Access continues if this is the same zone, including either set-aside event.
fn remove_accessed_from_game(g: &mut Game, terminal: bool) -> Result<bool, &'static str> {
    if g.effect.aside_access {
        let r = g.run.as_mut().unwrap();
        let i = r.slot.ok_or("Missing set-aside access")?;
        g.effect.aside[i..].rotate_left(1);
        r.slot = Some(g.effect.aside.len() - 1);
        return Ok(true);
    }
    let id = remove_accessed(g, terminal)?;
    g.servers.removed.push(id);
    Ok(false)
}

// Remove exactly the selected copy and rebase remaining access indices.
// Mandatory interrupts such as Nightmare Archive also move the copy.
fn remove_accessed(g: &mut Game, terminal: bool) -> Result<CardId, &'static str> {
    let r = g.run.as_mut().unwrap();
    let i = r.slot.take().ok_or("Missing access")?;
    if g.effect.aside_access {
        return Ok(g.effect.aside.remove(i).id);
    }
    if r.root {
        let server = r.root_server();
        let old = g.servers.remove_root((server, false, i), !terminal);
        r.leave_root(server, i);
        g.bad_pub += old.returned_bad_pub(g, server);
        return Ok(old.id);
    }
    match r.access_server() {
        "hq" => {
            r.leave_hq(&[i]);
            Ok(g.deal.corp.hand.remove(i))
        }
        "rd" => {
            let id = g.deal.corp.deck.remove(i);
            r.leave_rd(i);
            Ok(id)
        }
        _ => {
            g.reactions
                .remove_archive(&mut g.archives_public, Some(r), i);
            Ok(g.discard[0].remove(i))
        }
    }
}

fn payment(g: &mut Game, cost: i16, action: Action) -> Result<bool, &'static str> {
    use crate::rig::credits::{self, Purpose};
    if std::mem::take(&mut g.run.as_mut().unwrap().paid_access) {
        return Ok(true);
    }
    let run = g.run.as_ref().unwrap();
    let id = run
        .stolen_focus
        .or_else(|| run.focused(g))
        .ok_or("Missing accessed card")?;
    let purpose = if card(id).kind == Kind::Agenda {
        Purpose::Other
    } else if g.rig.hosting_access.is_some() {
        Purpose::Ability
    } else if g.rig.lampades.is_some() {
        Purpose::StealthProgram
    } else {
        Purpose::Trash
    };
    let receipts = credits::allocate(g, purpose, cost, action.contribution)?;
    if receipts.as_ref().is_some_and(credits::Receipts::is_empty) {
        return Ok(true);
    }
    g.phase = Phase::Funding;
    if let Some(receipts) = receipts {
        receipts.then(g, Phase::Funding, paid_access)?;
    }
    Ok(false)
}

fn paid_access(g: &mut Game) -> Result<(), &'static str> {
    g.run
        .as_mut()
        .ok_or("Missing access after payment")?
        .paid_access = true;
    g.side = Side::Runner;
    g.phase = Phase::Funding;
    apply(
        g,
        Action {
            kind: "choice",
            ..Default::default()
        },
    )
}

fn access(g: &mut Game, action: Action) -> Result<(), &'static str> {
    access_action(g, action, false)
}

pub(crate) fn finish_carnivore(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    g.phase = Phase::Access;
    let trash = Action {
        kind: "choice",
        access: Some("trash"),
        access_rig: Some(slot),
        ..Action::default()
    };
    access_action(g, trash, true)
}

pub(crate) fn finish_eye(g: &mut Game) -> Result<(), &'static str> {
    g.phase = Phase::Access;
    access_action(
        g,
        Action {
            kind: "choice",
            access: Some("trash"),
            access_event: true,
            ..Default::default()
        },
        true,
    )
}

fn access_action(g: &mut Game, action: Action, carnivore: bool) -> Result<(), &'static str> {
    let r = g.run.as_ref().unwrap();
    let id = r.focused(g).ok_or("Invalid access")?;
    let p = card(id);
    if r.cannot_steal_or_trash(id) && matches!(action.access, Some("steal" | "trash")) {
        return Err("Cannot steal or trash this card");
    }
    let tool = action.access_rig;
    if action.access == Some("ability") && action.purpose == Some("host") {
        let k = tool.ok_or("Missing hosting program")?;
        if !g
            .rig
            .pieces
            .get(k)
            .is_some_and(|p| card(p.id).id == "cupellation" && p.cupellation.is_none())
            || p.kind == Kind::Agenda
            || action.credit_cost != Some(1)
        {
            return Err("Invalid Cupellation host");
        }
        // Hosting is not a trash. Pay with the same manual sources as
        // other program abilities and track the physical copy through
        // depletion of a credit source earlier in the rig.
        g.rig.hosting_access = Some(k);
        if !payment(g, 1, action)? {
            return Ok(());
        }
        let k = g
            .rig
            .hosting_access
            .take()
            .ok_or("Missing Cupellation during payment")?;
        let r = g.run.as_mut().unwrap();
        // The breach visits a physical card in a particular zone. A root
        // hosted at Archives is still new if it later enters the discard.
        if !r.root && r.accessing_pile("archives") && !g.effect.aside_access {
            r.hosted_from_archives.push(k);
        }
        let hosted = remove_accessed(g, false)?;
        g.rig.pieces[k].cupellation = Some(hosted);
        return next(g);
    }
    if (tool.is_some() || action.access_event) && g.phase != Phase::Funding && !carnivore {
        let mut menu = vec![];
        crate::rig::access_abilities(g, &mut menu);
        if action.access != Some("trash") || !menu.contains(&action) {
            return Err("Invalid access trash ability");
        }
    }
    // Pay before the ability, credit sources or their interrupts. A Funding
    // continuation and the second half of a tool payment must never pay twice.
    if !carnivore && g.phase == Phase::Access {
        let count = match action.access {
            Some("trash") => r.trash_grip(g),
            Some("steal") => r.steal_grip(g),
            _ => 0,
        };
        if count > g.deal.runner.hand.len() {
            return Err("Cannot afford access grip cost");
        }
        trash::pay_grip(g, count);
        if action.access_event {
            g.effect.eye = true;
            g.phase = Phase::AccessChoice;
            return Ok(());
        }
    }
    let r = g.run.as_ref().unwrap();
    if !carnivore
        && let Some(k) = tool
        && card(g.rig.pieces[k].id).id == "carnivore"
    {
        return crate::rig::heap::start_payment(g, k);
    }
    let lampades = tool.is_some_and(|k| card(g.rig.pieces[k].id).id == "lampades");
    match action.access {
        Some("leave")
            if p.kind != Kind::Agenda
                || r.cannot_steal_or_trash(id)
                || r.other_root.is_some()
                || breach_cards::extra_cost(g, p) =>
        {
            next(g)
        }
        Some("steal") if p.kind == Kind::Agenda && r.other_root.is_none() => {
            let fee = breach_cards::steal_fee(g, p);
            if fee > 0 && !payment(g, fee, action)? {
                return Ok(());
            }
            // Combined steal costs count once, after payment reactions finish.
            crate::rig::credits::corp_demand(g, fee);
            match breach_cards::access_text(g, p) {
                Some("melies_city_luxury_line") => {
                    g.clicks[1] = g.clicks[1]
                        .checked_sub(1)
                        .ok_or("Cannot afford steal click")?;
                }
                Some("sds_drone_deployment") => {
                    if !g.rig.has_kind(Kind::Program) {
                        return Err("Missing program to steal SDS");
                    }
                    g.phase = Phase::AccessChoice;
                    return Ok(());
                }
                _ => {}
            }
            breach_cards::steal(g, id)
        }
        Some("trash")
            if (p.trash.is_some() || tool.is_some() || action.access_event)
                && (r.root || r.access_server() != "archives") =>
        {
            let daniela = !r.standalone && r.trash_grip(g) != 0;
            let grid = r.root
                && p.id == "mahkota_langit_grid"
                && g.servers
                    .get((r.root_server(), false, r.slot.unwrap()))
                    .unwrap()
                    .rezzed;
            let printed_payout = trash::batch_payout(id) || p.id == "vaporframe_fabricator";
            let payout = printed_payout
                && r.root
                && g.servers
                    .get((r.root_server(), false, r.slot.unwrap()))
                    .unwrap()
                    .rezzed;
            if lampades {
                // The counter is spent only after all funding reactions. A
                // depleted Toolkit may leave play and shift the source slot.
                g.rig.lampades = tool;
                if !payment(g, p.cost.ok_or("Missing Lampades cost")?, action)? {
                    return Ok(());
                }
                let k = g.rig.lampades.take().ok_or("Missing Lampades")?;
                *g.rig.pieces[k].power.as_mut().unwrap() -= 1;
            } else if let Some(k) = tool {
                if !carnivore {
                    crate::rig::trash_source(g, k);
                }
            } else if !action.access_event && !payment(g, trash_cost(g, r, p).unwrap(), action)? {
                return Ok(());
            }
            let r = g.run.as_ref().unwrap();
            let listeners = if r.root {
                let target = (r.root_server(), false, r.slot.unwrap());
                trash::Listeners::collect(g, target)?
            } else {
                trash::Listeners::default()
            };
            let r = g.run.as_ref().unwrap();
            // Match.trash: only a Runner trash of an active revealed
            // source retains its listeners. Hosting bypasses this path.
            if r.root
                && !r.standalone
                && !r.ended
                && crate::reactions::triggers(id).persistent_listener
            {
                let server = r.root_server();
                let site = (server, false, r.slot.unwrap());
                let snapshot = crate::servers::roots::sources(g)
                    .find_map(|(s, card)| (s == site).then(|| card.clone()));
                if let Some(snapshot) = snapshot {
                    g.run.as_mut().unwrap().persistent.push(RetainedGrid {
                        server,
                        copy: snapshot,
                        archive: Some(g.discard[0].len()),
                    });
                }
            }
            let r = g.run.as_ref().unwrap();
            if r.root
                && p.id == "flagship"
                && let Some(instance) = r.flagship
                && g.servers
                    .get((r.root_server(), false, r.slot.unwrap()))
                    .is_some_and(|p| p.instance == instance)
            {
                g.run.as_mut().unwrap().retained_flagship = Some(instance);
            }
            remove_accessed(g, false)?;
            let r = g.run.as_mut().unwrap();
            if daniela {
                r.removed_daniela = Some(r.access_server());
            }
            if grid {
                r.removed_grid = Some(r.access_server());
            }
            if r.root && r.accessing_pile("archives") {
                // Access permission follows the physical card, but a visit
                // belongs to its zone. Even under Adrian's restriction the
                // selected root itself is still eligible in Archives.
                r.remaining.push(g.discard[0].len());
            }
            let gourmand = tool.is_some() && !lampades && !carnivore;
            g.archive(id, true);
            let intrinsic = printed_payout.then_some(payout);
            trash::open(g, id, gourmand, intrinsic, listeners)
        }
        _ => Err("Invalid access action"),
    }
}

pub(crate) fn yes_no(out: &mut Vec<Action>) {
    out.extend([true, false].map(|answer| Action {
        kind: "choice",
        answer: Some(answer),
        ..Action::default()
    }));
}

pub(crate) fn finish_trash_effects(
    g: &mut Game,
    id: CardId,
    draw: bool,
) -> Result<(), &'static str> {
    // The entire trash event resolves before Gourmand draws.
    if draw {
        if crate::rig::draw::gourmand(g, id)? {
            // Retain the accessed card, not the next card in the vacated slot.
            let run = g.run.as_mut().ok_or("Missing Gourmand breach")?;
            run.slot = None;
            run.stolen_focus = Some(id);
            return Ok(());
        }
        g.deal.draw(false, 1)?;
    }
    after_trash(g, id)
}

pub(crate) fn after_trash(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    crate::identity::access_trash(g, id)
}

pub fn apply(g: &mut Game, a: Action) -> Result<(), &'static str> {
    match (g.phase, a.kind) {
        (Phase::AccessChoice, _) if g.effect.eye => {
            let i = a.hand.ok_or("Missing Eye for an Eye cost")?;
            if a.kind != "select"
                || a.purpose != Some("trash")
                || g.deal.runner.hand.get(i).copied() != a.id
                || a.id.is_none()
            {
                return Err("Invalid Eye for an Eye cost");
            }
            g.effect.eye = false;
            let heap = g.discard[1].len();
            g.discard[1].push(g.deal.runner.hand.remove(i));
            if crate::encounter::reactions::grip_trash(g, heap, crate::encounter::Resume::Eye)? {
                return Ok(());
            }
            return finish_eye(g);
        }
        (Phase::AccessChoice, _) if g.rig.carnivore.is_some() => {
            return crate::rig::heap::payment(g, a);
        }
        (Phase::AccessChoice, _) => return breach_cards::resolve(g, a),
        (Phase::Toll, "choice") => {
            if g.rig.funding.is_some() || a.mode == Some("pay") {
                let Some(receipts) = crate::rig::credits::allocate_toll(g, 5, a.contribution)?
                else {
                    return Ok(());
                };
                return receipts.then(g, Phase::Effect, crate::reactions::resume);
            }
            match a.mode {
                Some("end") => return crate::rig::Stop::Toll.attempt(g),
                Some("click") => g.clicks[1] -= 2,
                _ => return Err("Invalid toll choice"),
            }
            return crate::reactions::resume(g);
        }
        (Phase::ApproachIce | Phase::Inward, _)
        | (Phase::Initiation | Phase::ApproachServer, "rez") => {
            return crate::approach::apply(g, a);
        }
        (Phase::Funding, "choice") => {
            if g.rig.shackleton.is_some() {
                return crate::rig::credits::resolve_outside(g, a);
            }
            if let Some(k) = g.rig.hosting_access {
                return access(
                    g,
                    Action {
                        access: Some("ability"),
                        purpose: Some("host"),
                        access_rig: Some(k),
                        credit_cost: Some(1),
                        ..a
                    },
                );
            }
            if g.run.as_ref().unwrap().stolen_focus.is_some() {
                return breach_cards::pay_thule(g, a);
            }
            let id = g
                .run
                .as_ref()
                .unwrap()
                .focused(g)
                .ok_or("Missing funded access")?;
            return access(
                g,
                Action {
                    access_rig: g.rig.lampades,
                    access: Some(if card(id).kind == Kind::Agenda {
                        "steal"
                    } else {
                        "trash"
                    }),
                    ..a
                },
            );
        }
        (Phase::SelectAccess, "choice") => {
            let r = g.run.as_ref().unwrap();
            let index = if let Some((_, _, slot)) = a.site {
                r.roots
                    .iter()
                    .position(|&i| i == slot)
                    .ok_or("Invalid root selection")?
            } else if let Some(slot) = a.archives {
                r.roots.len()
                    + r.remaining
                        .iter()
                        .position(|&i| i == slot)
                        .ok_or("Invalid Archives selection")?
            } else {
                r.roots.len() + r.remaining.len()
            };
            choose(g, index)?;
        }
        (Phase::Access, "choice") => return access(g, a),
        (Phase::Jack, "jack-out") => finish(g),
        (Phase::Jack, "continue") => crate::approach::inward(g)?,
        (Phase::Initiation | Phase::Movement | Phase::ApproachServer, "continue") => {
            g.side = g.side.other();
            g.passed = !g.passed;
            if !g.passed && !finish_if_vanished(g) {
                if crate::corp::score_ice::restart(g) {
                    return Ok(());
                }
                g.side = Side::Runner;
                match g.phase {
                    Phase::Initiation => crate::approach::start(g),
                    Phase::Movement => g.phase = Phase::Jack,
                    _ => before_approach(g)?,
                }
            }
        }
        _ => return Err("Illegal run action"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game};

    fn pick(g: &mut Game, f: impl Fn(&Action) -> bool) {
        let mut rows = Vec::new();
        g.actions(&mut rows);
        let action = *rows
            .iter()
            .find(|a| f(a))
            .unwrap_or_else(|| panic!("Missing {:?} action: {rows:?}", g.phase));
        g.apply(action).unwrap();
    }

    #[test]
    fn cupellation_moves_luana_after_payment_and_returns_only_active_publicity_once() {
        for (rezzed, blank, returned) in [(true, false, 2), (false, false, 0), (true, true, 0)] {
            let mut g = test_game(Side::Corp, &["luana_campos"], 3, 10);
            g.identities[0] = id("editorial_division_ad_nihilum").unwrap();
            pick(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
            let source = &mut g.servers.sites[3].root[0];
            source.rezzed = rezzed;
            source.extra.hosted_bad_pub = 2;
            let luana = source.id;
            g.bad_pub = 1;
            g.side = Side::Runner;
            g.active = Side::Runner;
            crate::rig::place(&mut g, id("cupellation").unwrap(), 0, None).unwrap();
            g.credits[1] = 1;
            g.run = Some(Run {
                server: "remote1",
                roots: vec![0],
                fire: blank.then(|| (id("light_the_fire").unwrap(), None)),
                ..Default::default()
            });
            begin_access(&mut g).unwrap();
            pick(&mut g, |a| a.purpose == Some("host"));
            assert_eq!((g.credits[1], g.bad_pub), (0, 1 + returned));
            assert!(g.run.is_none() && g.discard[0].is_empty());
            assert_eq!(g.rig.pieces[0].cupellation, Some(luana));
            crate::rig::trash_source(&mut g, 0);
            assert_eq!(g.discard[0], [luana]);
            assert_eq!(g.bad_pub, 1 + returned);
            // Returning counters never consumes Editorial's first gain.
            assert!(crate::identity::editorial::bad_pub(&mut g));
        }
    }

    #[test]
    fn stavka_sacrificing_pending_tucana_retires_its_access_before_ob() {
        let mut g = test_game(Side::Corp, &["tucana", "azef_protocol", "palisade"], 3, 18);
        for server in ["new", "remote1", "remote1"] {
            g.phase = Phase::Action;
            pick(&mut g, |a| a.hand == Some(0) && a.server == Some(server));
            if g.phase == Phase::Replace {
                pick(&mut g, |a| a.mode == Some("decline"));
            }
        }
        g.servers.sites[3].root[0].rezzed = true;
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.identities[1] = id("tao_salonga_telepresence_magician").unwrap();
        let grid = id("tranquility_home_grid").unwrap();
        g.deal.corp.deck = vec![id("stavka").unwrap(), grid];
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.phase = Phase::ApproachServer;
        g.run = Some(Run {
            server: "remote1",
            ..Run::default()
        });
        breach(&mut g).unwrap();
        pick(&mut g, |a| a.site == Some(("remote1", false, 1)));
        pick(&mut g, |a| a.access == Some("steal"));
        pick(&mut g, |a| a.answer == Some(true));
        pick(&mut g, |a| a.stack_slot == Some(0));
        pick(&mut g, |a| a.server == Some("hq"));
        pick(&mut g, |a| a.contribution == Some(0));
        assert_eq!(g.run.as_ref().unwrap().roots, [0]);
        pick(&mut g, |a| a.id == id("tucana").ok());
        let run = g.run.as_ref().unwrap();
        assert!(run.roots.is_empty());
        assert_eq!((run.index, run.total), (1, 2));
        for install in [false, true] {
            let mut b = g.clone();
            pick(&mut b, |a| a.answer == Some(install));
            if install {
                pick(&mut b, |a| a.id == Some(grid));
                pick(&mut b, |a| a.server == Some("new"));
            }
            assert!(b.run.is_none());
            assert_eq!((b.side, b.phase), (Side::Runner, Phase::Response));
        }
    }

    #[test]
    fn argus_order_preserves_earth_station_face_through_damage_reactions() {
        let mut g = test_game(Side::Corp, &["palisade", "hedge_fund"], 3, 10);
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("hq"));
        g.identities[0] = id("earth_station_sea_headquarters").unwrap();
        g.identity.flipped = true;
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::ApproachServer;
        g.deal.runner.hand = vec![
            id("steelskin_scarring").unwrap(),
            id("sure_gamble").unwrap(),
        ];
        g.servers.removed.push(id("petty_cash").unwrap());
        g.delayed.lockdown = id("argus_crackdown").ok();
        g.run = Some(Run {
            server: "hq",
            ..Run::default()
        });
        breach(&mut g).unwrap();
        let mut order = Vec::new();
        g.actions(&mut order);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].id, Some(g.identities[0]));
        assert_eq!(order[1].corp_other, Some(1));
        for a in order {
            let mut branch = g.clone();
            assert_eq!(a.trigger, Some("success"));
            branch.apply(a).unwrap();
            assert_eq!(branch.phase, Phase::Damage);
            assert_eq!(branch.identity.flipped, a.corp_other.is_some());
            pick(&mut branch, |a| a.answer == Some(true));
            assert_eq!(branch.discard[1].len(), 2);
            assert!(!branch.identity.flipped);
            assert!(!crate::reactions::resolving(&branch, "success"));
            assert_eq!(branch.phase, Phase::Access);
        }
    }

    #[test]
    fn argus_damage_waits_for_steelskin_then_resumes_the_pending_quest_and_breach() {
        let mut g = test_game(Side::Corp, &["daily_quest", "palisade"], 3, 10);
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        g.phase = Phase::Action;
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("remote1"));
        g.servers.sites[3].root[0].rezzed = true;
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::ApproachServer;
        g.deal.runner.hand = vec![
            id("steelskin_scarring").unwrap(),
            id("sure_gamble").unwrap(),
        ];
        g.delayed.lockdown = Some(id("argus_crackdown").unwrap());
        g.run = Some(Run {
            server: "remote1",
            ..Run::default()
        });
        let before = g.credits[1];
        breach(&mut g).unwrap();
        for quest_first in [false, true] {
            let mut b = g.clone();
            pick(&mut b, |a| {
                a.trigger == Some("success") && a.site.is_some() == quest_first
            });
            assert_eq!(b.phase, Phase::Damage);
            assert_eq!(b.damage.as_ref().unwrap().run_phase(), "success");
            assert_eq!(b.credits[1], before + if quest_first { 2 } else { 0 });
            assert!(b.deal.runner.hand.is_empty());
            pick(&mut b, |a| a.answer == Some(true));
            assert_eq!(b.discard[1].len(), 2);
            assert_eq!(b.deal.runner.hand.len(), 2);
            assert_eq!(b.credits[1], before + 2);
            assert_eq!(b.phase, Phase::Access);
            assert_eq!(b.run.as_ref().unwrap().focused(&b), id("daily_quest").ok());
        }
    }

    #[test]
    fn basalt_recovery_reopens_an_unspent_hq_access_but_never_adds_one() {
        let spire = id("the_basalt_spire").unwrap();
        let recovered = id("the_holo_man").unwrap();
        for budget in [1, 2, 3] {
            let mut g = test_game(Side::Runner, &[], 3, 5);
            g.deal.corp.hand = vec![spire];
            g.archive(recovered, true);
            g.run = Some(Run {
                server: "hq",
                central: budget,
                ..Run::default()
            });
            g.samples = Some(Vec::new());
            begin_access(&mut g).unwrap();
            assert_eq!(g.run.as_ref().unwrap().total, 1);
            pick(&mut g, |a| a.access == Some("steal"));
            pick(&mut g, |a| a.answer == Some(true));
            pick(&mut g, |a| a.archives == Some(0));
            if budget > 1 {
                let r = g.run.as_ref().unwrap();
                assert_eq!((r.index, r.total, r.focused(&g)), (2, 2, Some(recovered)));
                pick(&mut g, |a| a.access == Some("leave"));
            }
            assert!(g.run.is_none());
            assert_eq!(g.samples.unwrap(), vec![1; budget.min(2)]);
            assert_eq!(g.deal.corp.hand, [recovered]);
        }
    }

    #[test]
    fn nanisivik_turns_up_only_the_selected_ice_and_fires_a_single_row() {
        let mut g = test_game(Side::Corp, &["nanisivik_grid", "hedge_fund"], 3, 12);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
        g.servers.sites[0].root[0].rezzed = true;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.credits[1] = 5;
        g.phase = Phase::ApproachServer;
        g.run = Some(Run {
            server: "hq",
            ..Default::default()
        });
        g.archive(id("palisade").unwrap(), true);
        g.archive(id("hedge_fund").unwrap(), false);
        let mut empty = g.clone();
        breach(&mut empty).unwrap();
        assert!(empty.run.as_ref().unwrap().successful);
        g.archive(id("whitespace").unwrap(), false);
        breach(&mut g).unwrap();
        let mut rows = vec![];
        g.actions(&mut rows);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].archives, Some(2));
        let mut decline = g.clone();
        pick(&mut decline, |a| a.mode == Some("decline"));
        assert_eq!(decline.archives_public, [true, false, false]);
        assert!(decline.run.as_ref().unwrap().successful);
        pick(&mut g, |a| a.archives == Some(2));
        assert_eq!(g.archives_public, [true, false, true]);
        let mut end = g.clone();
        pick(&mut end, |a| {
            a.purpose == Some("fireSub") && a.contribution == Some(1)
        });
        assert!(end.run.is_none());
        assert_eq!(end.credits[1], 5);
        pick(&mut g, |a| a.contribution == Some(0));
        assert_eq!(g.credits[1], 2);
        assert!(g.run.as_ref().unwrap().successful);
        assert_eq!(g.discard[0].len(), 3);
    }

    #[test]
    fn nanisivik_reveal_tracks_only_the_selected_copy_through_subroutine_choices() {
        use crate::tensor::focus::Source;
        let mut g = test_game(Side::Corp, &["nanisivik_grid", "hedge_fund"], 3, 12);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
        g.servers.sites[0].root[0].rezzed = true;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.credits[1] = 5;
        crate::rig::place(&mut g, id("marjanah").unwrap(), 0, None).unwrap();
        g.phase = Phase::ApproachServer;
        g.run = Some(Run {
            server: "hq",
            ..Default::default()
        });
        let ice = id("event_horizon").unwrap();
        for seen in [true, false, true] {
            g.archive(ice, seen);
        }
        breach(&mut g).unwrap();
        pick(&mut g, |a| a.archives == Some(1));
        let focus = |g: &Game| g.servers.prompt.unwrap().focus_source(g);
        assert_eq!(focus(&g), Some(Source::Archive(1)));
        pick(&mut g, |a| a.contribution == Some(0));
        assert_eq!(g.side, Side::Runner);
        assert_eq!(focus(&g), Some(Source::Archive(1)));
        pick(&mut g, |a| a.mode == Some("resolve"));
        assert_eq!(g.side, Side::Corp);
        assert_eq!(focus(&g), Some(Source::Archive(1)));
        let mut shifted = g.clone();
        for expected in [Some(Source::Archive(0)), None] {
            shifted
                .reactions
                .remove_archive(&mut shifted.archives_public, shifted.run.as_mut(), 0);
            shifted.discard[0].remove(0);
            assert_eq!(focus(&shifted), expected);
        }
        pick(&mut g, |a| a.rig == Some(0));
        assert_eq!(g.discard[1], [id("marjanah").unwrap()]);
        assert!(g.run.as_ref().unwrap().successful);
        assert_eq!(crate::reactions::target_archive(&g, ice), None);
    }

    #[test]
    fn nanisivik_retrashes_only_the_revealed_envelopment_before_breach() {
        let mut g = test_game(Side::Corp, &["nanisivik_grid", "hedge_fund"], 3, 12);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
        g.servers.sites[0].root[0].rezzed = true;
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        let ice = id("envelopment").unwrap();
        let hedge = id("hedge_fund").unwrap();
        g.archive(ice, false);
        g.archive(hedge, false);
        g.archive(ice, false);
        g.servers.added_archives = None;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.phase = Phase::ApproachServer;
        g.run = Some(Run {
            server: "hq",
            ..Default::default()
        });
        breach(&mut g).unwrap();
        pick(&mut g, |a| a.archives == Some(0));
        assert_eq!(g.archives_public, [true, false, false]);
        pick(&mut g, |a| {
            a.purpose == Some("fireSub") && a.contribution == Some(0)
        });
        assert_eq!(g.discard[0], [hedge, ice, ice]);
        assert_eq!(g.archives_public, [false, false, true]);
        assert_eq!(g.servers.added_archives, Some(g.serial));
        let run = g.run.as_ref().unwrap();
        assert!(run.successful && run.fired_subroutine);
        assert!(g.identity.ob.is_none());
    }

    #[test]
    fn adrian_only_follows_the_accessed_root_to_its_new_archives_slot() {
        let adrian = id("adrian_seis").unwrap();
        let mut g = test_game(Side::Corp, &["adrian_seis"], 3, 10);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("archives"));
        g.servers.get_mut(("archives", false, 0)).unwrap().rezzed = true;
        g.archive(adrian, false);
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::ApproachServer;
        g.run = Some(Run {
            server: "archives",
            ..Run::default()
        });
        breach(&mut g).unwrap();
        pick(&mut g, |a| a.contribution == Some(1));
        // On a tie the installed copy is skipped. The earlier discard is legal.
        let mut tied = g.clone();
        pick(&mut tied, |a| a.contribution == Some(1));
        let r = tied.run.as_ref().unwrap();
        assert_eq!((r.root, r.slot, r.total), (false, Some(0), 1));
        pick(&mut tied, |a| a.access == Some("leave"));
        assert!(tied.run.is_none());

        pick(&mut g, |a| a.contribution == Some(0));
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.root, r.slot, r.total), (true, Some(0), 1));
        let mut leave = g.clone();
        pick(&mut leave, |a| a.access == Some("leave"));
        assert!(leave.run.is_none());

        pick(&mut g, |a| a.access == Some("trash"));
        assert_eq!(g.discard[0], [adrian, adrian]);
        assert_eq!(g.phase, Phase::Access);
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.root, r.slot, r.index, r.total), (false, Some(1), 2, 2));
        pick(&mut g, |a| a.access == Some("leave"));
        assert!(g.run.is_none());
    }

    #[test]
    fn adrian_restricts_the_replacement_breach_even_with_an_rd_root() {
        for (resource, attacked) in [
            ("eru_ayase_pessoa", "archives"),
            ("beatriz_friere_gonzalez", "hq"),
        ] {
            let mut g = test_game(Side::Corp, &["adrian_seis", "anoetic_void"], 3, 12);
            for server in [attacked, "rd"] {
                g.phase = Phase::Action;
                pick(&mut g, |a| a.hand == Some(0) && a.server == Some(server));
                g.servers.get_mut((server, false, 0)).unwrap().rezzed = true;
            }
            g.active = Side::Runner;
            g.side = Side::Runner;
            g.phase = Phase::Action;
            g.clicks[1] = 4;
            g.credits[1] = 12;
            g.deal.runner.hand = vec![id(resource).unwrap()];
            pick(&mut g, |a| a.kind == "play");
            for _ in 0..2 {
                pick(&mut g, |a| a.kind == "continue");
            }
            pick(&mut g, |a| a.kind == "ability");
            for _ in 0..7 {
                pick(&mut g, |a| a.kind == "continue");
            }
            pick(&mut g, |a| a.contribution == Some(1));
            let mut tied = g.clone();
            pick(&mut tied, |a| a.contribution == Some(1));
            assert_eq!(tied.phase, Phase::SelectAccess);
            pick(&mut tied, |a| a.site == Some(("rd", false, 0)));
            assert_eq!(
                tied.run.as_ref().unwrap().focused(&tied),
                id("anoetic_void").ok()
            );

            pick(&mut g, |a| a.contribution == Some(0));
            assert!(g.run.is_none());
            assert_eq!((g.phase, g.side), (Phase::Response, Side::Runner));
            assert!(!g.servers.get(("rd", false, 0)).unwrap().seen);
        }
    }

    #[test]
    fn pinhole_replaces_breach_even_when_adrian_excludes_all_other_roots() {
        let mut g = test_game(Side::Corp, &["manegarm_skunkworks"], 3, 12);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.phase = Phase::ApproachServer;
        g.resolving = Some(id("pinhole_threading").unwrap());
        g.run = Some(Run {
            server: "rd",
            successful: true,
            adrian: Some(true),
            ..Default::default()
        });
        let mut tied = g.clone();
        tied.run.as_mut().unwrap().adrian = Some(false);
        after_success(&mut tied).unwrap();
        assert_eq!(tied.phase, Phase::Effect);
        let mut rows = vec![];
        tied.actions(&mut rows);
        assert_eq!(rows[0].site, Some(("hq", false, 0)));
        after_success(&mut g).unwrap();
        assert!(g.run.is_none());
        assert!(!g.servers.sites[0].root[0].seen);
    }

    #[test]
    fn theft_search_uses_the_breached_pile_and_recounts_after_the_search() {
        let witch = id("witch_hunt").unwrap();
        let trail = id("public_trail").unwrap();
        for (server, target) in [("rd", "rd"), ("archives", "rd"), ("hq", "rd"), ("hq", "hq")] {
            let mut g = test_game(Side::Runner, &[], 4, 10);
            g.identities[0] = id("editorial_division_ad_nihilum").unwrap();
            g.deal.corp.hand.clear();
            g.deal.corp.deck = vec![trail];
            if target == "rd" {
                g.deal.corp.deck.insert(0, witch);
            } else {
                g.deal.corp.hand = vec![witch; 2];
            }
            g.run = Some(Run {
                server,
                breach_server: (server != target).then_some(target),
                successful: true,
                central: 2,
                ..Default::default()
            });
            begin_access(&mut g).unwrap();
            pick(&mut g, |a| a.access == Some("steal"));
            pick(&mut g, |a| a.answer == Some(true));
            assert_eq!(g.run.as_ref().unwrap().total, 2);
            g.samples = Some(vec![]);
            pick(&mut g, |a| a.id == Some(trail));
            assert!(g.deal.corp.deck.is_empty());
            assert_eq!(g.deal.corp.hand.last(), Some(&trail));
            if target == "rd" {
                assert!(g.run.is_none());
                assert!(g.samples.unwrap().is_empty());
            } else {
                let r = g.run.as_ref().unwrap();
                assert_eq!((r.index, r.total), (2, 2));
                assert_eq!(g.deal.corp.hand, [witch, trail]);
                // Both the remaining copy and the new arrival are eligible.
                assert_eq!(g.samples.unwrap(), [2]);
            }
        }
    }

    #[test]
    fn shuffle_without_a_search_target_reopens_rd_only_with_an_unused_access() {
        let hedge = id("hedge_fund").unwrap();
        for allowance in [2, 3] {
            let mut g = test_game(Side::Runner, &[], 4, 10);
            g.identities[0] = id("editorial_division_ad_nihilum").unwrap();
            g.deal.corp.deck = vec![hedge, id("witch_hunt").unwrap()];
            g.run = Some(Run {
                server: "rd",
                successful: true,
                central: allowance,
                ..Default::default()
            });
            begin_access(&mut g).unwrap();
            pick(&mut g, |a| a.access == Some("leave"));
            pick(&mut g, |a| a.access == Some("steal"));
            assert_eq!(g.run.as_ref().unwrap().total, 2);
            let mut declined = g.clone();
            pick(&mut declined, |a| a.answer == Some(false));
            assert!(declined.run.is_none());
            pick(&mut g, |a| a.answer == Some(true));
            if allowance == 3 {
                let r = g.run.as_ref().unwrap();
                assert_eq!((r.index, r.total, r.focused(&g)), (3, 3, Some(hedge)));
                pick(&mut g, |a| a.access == Some("leave"));
            }
            assert!(g.run.is_none());
        }
    }

    #[test]
    fn hq_changes_before_the_breach_do_not_spend_accesses() {
        let mut g = test_game(Side::Runner, &[], 4, 10);
        g.identities[1] = id("ryo_phoenix_ono_out_of_the_ashes").unwrap();
        crate::rig::place(&mut g, id("manuel_lattes_de_moura").unwrap(), 0, None).unwrap();
        g.tags = 1;
        g.deal.corp.hand = vec![id("hedge_fund").unwrap(); 2];
        g.run = Some(Run {
            server: "hq",
            fired_subroutine: true,
            ..Default::default()
        });
        // Drafter recovers a card during the encounter. Ryo can trash
        // that card or an older one before Manuel grants the extra access.
        g.deal.corp.hand.push(id("seamless_launch").unwrap());
        g.run.as_mut().unwrap().add_hidden_hq(2..3);
        g.phase = Phase::ApproachServer;
        breach(&mut g).unwrap();
        for slot in [2, 0] {
            let mut branch = g.clone();
            pick(&mut branch, |a| a.hand == Some(slot));
            let r = branch.run.as_ref().unwrap();
            assert_eq!((r.index, r.total, r.central), (1, 2, 1));
            let first = r.slot.unwrap();
            pick(&mut branch, |a| a.access == Some("leave"));
            let r = branch.run.as_ref().unwrap();
            assert_eq!((r.index, r.total, r.slot), (2, 2, Some(1 - first)));
        }
    }

    #[test]
    fn drawing_before_access_count_does_not_cap_a_later_rd_breach() {
        let mut g = test_game(Side::Runner, &[], 4, 10);
        let mut r = Run {
            server: "rd",
            central: 2,
            ..Default::default()
        };
        // Only one card remains after a draw. Another instruction adds
        // a card back to R&D before the first access.
        assert!(!r.central_draw(0..1));
        g.run = Some(r);
        g.deal.corp.deck = vec![id("hedge_fund").unwrap(); 2];
        begin_access(&mut g).unwrap();
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.index, r.total, r.central), (1, 2, 1));
    }

    #[test]
    fn ryo_pays_on_the_first_success_with_a_fired_subroutine_only() {
        let mut g = test_game(Side::Runner, &[], 4, 10);
        g.identities[1] = id("ryo_phoenix_ono_out_of_the_ashes").unwrap();
        let hedge = id("hedge_fund").unwrap();
        g.deal.corp.hand = vec![hedge; 2];
        for (fired, triggers) in [(false, false), (true, true), (true, false)] {
            g.run = Some(Run {
                server: "hq",
                fired_subroutine: fired,
                ..Default::default()
            });
            g.phase = Phase::ApproachServer;
            breach(&mut g).unwrap();
            assert_eq!(g.run.as_ref().unwrap().ryo_trash, triggers);
            if triggers {
                assert_eq!(g.side, Side::Corp);
                pick(&mut g, |a| a.hand == Some(1));
                assert_eq!(g.discard[0], [hedge]);
            }
        }
        assert_eq!(g.credits[1], 11);
    }

    #[test]
    fn server_toll_payment_preserves_approach_through_spending_reactions() {
        let mut g = test_game(
            Side::Corp,
            &["manegarm_skunkworks", "shackleton_grid"],
            3,
            12,
        );
        for _ in 0..2 {
            pick(&mut g, |a| a.hand == Some(0) && a.server == Some("hq"));
            if g.phase == Phase::Replace {
                pick(&mut g, |a| a.mode == Some("decline"));
            }
            for _ in 0..2 {
                pick(&mut g, |a| a.kind == "continue");
            }
        }
        for p in &mut g.servers.sites[0].root {
            p.rezzed = true;
        }
        g.identities[0] = id("gamenet_where_dreams_are_real").unwrap();
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::ApproachServer;
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 4];
        g.credits[1] = 5;
        g.run = Some(Run {
            server: "hq",
            credits: 1,
            publicity: 1,
            ..Default::default()
        });
        let corp = g.credits[0];
        breach(&mut g).unwrap();
        pick(&mut g, |a| a.mode == Some("pay"));
        assert_eq!(g.credits, [corp, 5]);
        pick(&mut g, |a| a.contribution == Some(1));
        assert_eq!(g.credits, [corp + 1, 1]);
        assert_eq!(g.side, Side::Corp);
        assert_eq!(g.rig.shackleton, Some(("hq", false, 1)));
        assert_eq!(run_phase(&g, g.run.as_ref().unwrap()), "approach-server");
        for accept in [false, true] {
            let mut branch = g.clone();
            pick(&mut branch, |a| a.answer == Some(accept));
            assert_eq!(branch.credits, [corp + 1, 1]);
            assert_eq!(branch.deal.runner.hand.len(), if accept { 0 } else { 4 });
            assert_eq!(branch.phase, Phase::SelectAccess);
            assert!(branch.run.as_ref().unwrap().successful);
        }
    }

    fn approach_hq(first_upgrade: &str, ice: bool) -> Game {
        let third = if ice { "ping" } else { "hedge_fund" };
        let mut g = test_game(
            Side::Corp,
            &[first_upgrade, "manegarm_skunkworks", third, "hedge_fund"],
            3,
            12,
        );
        for _ in 0..2 + usize::from(ice) {
            pick(&mut g, |a| a.hand == Some(0) && a.server == Some("hq"));
            if g.phase == Phase::Replace {
                pick(&mut g, |a| a.mode == Some("decline"));
            }
            pick(&mut g, |a| a.kind == "continue");
            pick(&mut g, |a| a.kind == "continue");
        }
        for p in &mut g.servers.sites[0].root {
            p.rezzed = true;
        }
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.clicks[1] = 3;
        g.phase = Phase::ApproachServer;
        g.run = Some(Run {
            server: "hq",
            ..Default::default()
        });
        g
    }

    #[test]
    fn returning_outside_closes_only_the_current_server_approach_in_modern_games() {
        for modern in [false, true] {
            for ice in [false, true] {
                let mut g = approach_hq("letheia_nisei", ice);
                g.menu_pool = modern.then_some(crate::menu_pool::Pool::Open);
                g.credits[1] = 30;
                breach(&mut g).unwrap();
                pick(&mut g, |a| {
                    a.trigger == Some("approachServer") && a.site == Some(("hq", false, 0))
                });
                for bid in [0, 1] {
                    pick(&mut g, |a| a.contribution == Some(bid));
                }
                pick(&mut g, |a| a.answer == Some(true));
                pick(&mut g, |a| {
                    a.purpose == Some("jackOut") && a.answer == Some(false)
                });
                assert_eq!(g.run.as_ref().unwrap().position, usize::from(ice));
                if ice {
                    if !modern {
                        assert_eq!(g.phase, Phase::Toll);
                        pick(&mut g, |a| a.mode == Some("pay"));
                    }
                    // Leave Ping unrezzed, move inward and approach HQ again.
                    for phase in [
                        Phase::ApproachIce,
                        Phase::Movement,
                        Phase::Jack,
                        Phase::ApproachServer,
                    ] {
                        assert_eq!((g.side, g.phase), (Side::Runner, phase));
                        pick(&mut g, |a| a.kind == "continue");
                        if phase != Phase::Jack {
                            pick(&mut g, |a| a.kind == "continue");
                        }
                    }
                }
                assert_eq!((g.side, g.phase), (Side::Runner, Phase::Toll));
                assert_eq!(g.run.as_ref().unwrap().position, 0);
                pick(&mut g, |a| a.mode == Some("pay"));
                assert_eq!(g.credits[1], if ice && !modern { 19 } else { 24 });
                assert!(g.run.as_ref().unwrap().successful);
            }
        }
    }

    #[test]
    fn corp_orders_server_tolls_before_checking_the_optional_price() {
        let mut g = approach_hq("anoetic_void", false);
        let mut poor = g.clone();
        poor.credits[0] = 1;
        breach(&mut poor).unwrap();
        assert_eq!((poor.side, poor.phase), (Side::Corp, Phase::Toll));
        pick(&mut poor, |a| a.site == Some(("hq", false, 0)));
        assert_eq!((poor.side, poor.phase), (Side::Runner, Phase::Toll));
        pick(&mut poor, |a| a.mode == Some("end"));
        assert!(poor.run.is_none());

        breach(&mut g).unwrap();
        pick(&mut g, |a| {
            a.trigger == Some("approachServer") && a.site == Some(("hq", false, 1))
        });
        pick(&mut g, |a| a.mode == Some("click"));
        assert_eq!(
            (g.clicks[1], g.side, g.phase),
            (1, Side::Corp, Phase::RootChoice)
        );
        assert_eq!(g.servers.prompt.unwrap().resume, Phase::ApproachServer);
        pick(&mut g, |a| a.answer == Some(false));
        assert!(g.run.as_ref().unwrap().successful);
    }

    #[test]
    fn daniela_moves_grip_in_sample_order_and_persists_only_after_a_paid_trash() {
        let mut g = test_game(Side::Corp, &["daniela_jorge_inacio"], 3, 12);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
        g.servers.sites[0].root[0].rezzed = true;
        g.credits[1] = 5;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.deal.corp.hand = vec![id("offworld_office").unwrap()];
        g.deal.runner.hand = ["sure_gamble", "cleaver", "carmen", "unity"]
            .map(|s| id(s).unwrap())
            .to_vec();
        let mut chance = g.deal.chance.clone();
        let mut grip = g.deal.runner.hand.clone();
        let bottom: Vec<_> = (1..=4)
            .rev()
            .map(|n| {
                if n == 2 {
                    chance.random(1); // The single remaining HQ target is sampled too.
                }
                grip.remove(chance.random(n))
            })
            .collect();
        g.run = Some(Run {
            server: "hq",
            central: 1,
            roots: vec![0],
            ..Default::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.site.is_some());
        let mut short = g.clone();
        short.deal.runner.hand.truncate(1);
        let mut options = vec![];
        short.actions(&mut options);
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].access, Some("leave"));
        pick(&mut short, |a| a.access == Some("leave"));
        options.clear();
        short.actions(&mut options);
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].access, Some("leave"));
        let mut unrezzed = g.clone();
        unrezzed.servers.sites[0].root[0].rezzed = false;
        pick(&mut unrezzed, |a| a.access == Some("trash"));
        pick(&mut unrezzed, |a| a.access == Some("steal"));
        assert_eq!(unrezzed.deal.runner.hand.len(), 4);
        pick(&mut g, |a| a.access == Some("trash"));
        assert_eq!(g.deal.runner.hand.len(), 2);
        assert!(g.deal.runner.deck.ends_with(&bottom[..2]));
        assert_eq!(g.credits[1], 3);
        let mut declined = g.clone();
        pick(&mut declined, |a| a.access == Some("leave"));
        assert_eq!(declined.deal.runner.hand.len(), 2);
        pick(&mut g, |a| a.access == Some("steal"));
        assert!(g.deal.runner.hand.is_empty());
        assert!(g.deal.runner.deck.ends_with(&bottom));
    }

    #[test]
    fn only_a_rezzed_tucana_persists_for_the_next_access_in_its_server() {
        for rezzed in [false, true] {
            let mut g = test_game(Side::Corp, &["tucana", "slash_and_burn_agriculture"], 3, 12);
            pick(&mut g, |a| {
                a.kind == "play" && a.server == Some("new") && a.hand == Some(0)
            });
            g.phase = Phase::Action;
            pick(&mut g, |a| a.kind == "play" && a.server == Some("remote1"));
            pick(&mut g, |a| a.mode == Some("decline"));
            assert_eq!(g.servers.sites[3].root.len(), 2);
            g.servers.sites[3].root[0].rezzed = rezzed;
            g.credits[1] = 5;
            g.side = Side::Runner;
            g.active = Side::Runner;
            g.run = Some(Run {
                server: "remote1",
                root: true,
                roots: vec![1],
                index: 1,
                total: 2,
                slot: Some(0),
                successful: true,
                ..Default::default()
            });
            g.phase = Phase::Access;
            if rezzed {
                let mut b = g.clone();
                b.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
                let before = b.identity.power;
                pick(&mut b, |a| a.access == Some("trash"));
                assert_eq!(b.identity.power, before + 1);
                pick(&mut b, |a| a.access == Some("steal"));
                assert_eq!(crate::corp::agendas::focus(&b)["id"], "tucana");
                pick(&mut b, |a| a.answer == Some(false));
                assert_eq!(b.identity.power, before + 1);
                assert!(b.run.is_none());
            }
            pick(&mut g, |a| a.access == Some("trash"));
            assert_eq!(
                g.run.as_ref().unwrap().persistent.len(),
                usize::from(rezzed)
            );
            assert!(!crate::servers::roots::active(&g, Some("hq"), "tucana"));
            pick(&mut g, |a| a.access == Some("steal"));
            if rezzed {
                assert_eq!((g.phase, g.side), (Phase::Agenda, Side::Corp));
                let focus = crate::corp::agendas::focus(&g);
                assert_eq!(focus["id"], "tucana");
                assert_eq!(focus["rezzed"], true);
                pick(&mut g, |a| a.answer == Some(false));
            }
            assert!(g.run.is_none());
            assert!(!crate::servers::roots::active(
                &g,
                Some("remote1"),
                "tucana"
            ));
        }
    }

    #[test]
    fn shackleton_interrupts_once_after_funding_before_the_grid_is_trashed() {
        let mut g = test_game(Side::Corp, &["shackleton_grid"], 3, 12);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
        g.servers.sites[0].root[0].rezzed = true;
        g.credits[1] = 1;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.run = Some(Run {
            server: "hq",
            credits: 2,
            publicity: 2,
            root: true,
            index: 1,
            total: 1,
            slot: Some(0),
            ..Default::default()
        });
        g.phase = Phase::Access;
        pick(&mut g, |a| a.access == Some("trash"));
        assert_eq!(
            (g.phase, g.side, g.credits[1]),
            (Phase::Funding, Side::Corp, 0)
        );
        assert_eq!(g.servers.sites[0].root.len(), 1);
        let mut lethal = g.clone();
        lethal.deal.runner.hand.clear();
        pick(&mut lethal, |a| a.answer == Some(true));
        assert_eq!(lethal.winner, Some(Side::Corp));
        assert_eq!(lethal.servers.sites[0].root.len(), 1);
        pick(&mut g, |a| a.answer == Some(false));
        assert_eq!(g.credits[1], 0);
        assert_eq!(g.discard[0], [id("shackleton_grid").unwrap()]);
    }

    #[test]
    fn reality_draw_rebases_both_current_and_future_accesses_by_copy() {
        for slot in [0, 2] {
            let mut g = test_game(Side::Runner, &[], 3, 10);
            g.identities[0] = id("nbn_reality_plus").unwrap();
            let trap = id("behold").unwrap();
            let ice = id("ping").unwrap();
            g.deal.corp.deck = vec![ice; 5];
            g.deal.corp.deck[slot] = trap;
            g.credits[0] = 4;
            g.run = Some(Run {
                server: "rd",
                central: slot + 2,
                ..Default::default()
            });
            begin_access(&mut g).unwrap();
            for _ in 0..slot {
                pick(&mut g, |a| a.access == Some("leave"));
            }
            pick(&mut g, |a| a.answer == Some(true));
            pick(&mut g, |a| a.mode == Some("draw"));
            if slot == 2 {
                assert_eq!(g.run.as_ref().unwrap().focused(&g), Some(trap));
                pick(&mut g, |a| a.access == Some("leave"));
            }
            let r = g.run.as_ref().unwrap();
            assert_eq!(r.focused(&g), Some(ice));
            assert_eq!(r.slot, Some(usize::from(slot == 2)));
            assert_eq!(r.index, r.total);
        }
    }

    #[test]
    fn gourmand_draws_after_both_plaza_and_epiphany_but_before_access_rewards() {
        let mut g = test_game(Side::Runner, &["gourmand", "audrey_v2"], 4, 12);
        g.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
        g.identities[1] = id("rene_loup_arcemont_party_animal").unwrap();
        pick(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.kind == "play");
        pick(&mut g, |a| a.mode == Some("decline"));
        g.deal.corp.hand = vec![id("public_access_plaza").unwrap()];
        g.deal.runner.deck = vec![id("sure_gamble").unwrap(), id("devil_charm").unwrap()];
        g.run = Some(Run {
            server: "hq",
            central: 1,
            ..Default::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.access_rig == Some(0));
        assert_eq!((g.phase, g.side), (Phase::AccessChoice, Side::Corp));
        assert!(crate::reactions::ordering(&g));
        assert!(g.deal.runner.hand.is_empty());
        assert_eq!(g.deal.runner.deck.len(), 2);
        for plaza_first in [false, true] {
            let mut branch = g.clone();
            pick(&mut branch, |a| {
                a.trigger == Some("trash") && a.archives.is_some() == plaza_first
            });
            assert_eq!(branch.identity.power, 1);
            assert_eq!(branch.deal.runner.hand, [id("sure_gamble").unwrap()]);
            pick(&mut branch, |a| {
                a.trigger == Some("accessTrash") && a.rig == Some(0)
            });
            assert_eq!(branch.deal.runner.hand, g.deal.runner.deck);
            assert!(branch.run.is_none());
        }
    }

    #[test]
    fn ordinary_trash_finishes_before_audrey_and_loup_order_access_rewards() {
        let mut g = test_game(Side::Runner, &["audrey_v2"], 4, 12);
        g.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
        g.identities[1] = id("rene_loup_arcemont_party_animal").unwrap();
        pick(&mut g, |a| a.kind == "play");
        g.deal.corp.hand = vec![id("public_access_plaza").unwrap()];
        g.run = Some(Run {
            server: "hq",
            central: 1,
            ..Default::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.access == Some("trash"));
        assert_eq!(g.side, Side::Corp);
        assert_eq!(g.rig.pieces[0].virus, None);
        assert_eq!(g.identity.power, 0);
        assert!(g.deal.runner.hand.is_empty());
        for plaza_first in [false, true] {
            let mut branch = g.clone();
            pick(&mut branch, |a| {
                a.trigger == Some("trash") && a.archives.is_some() == plaza_first
            });
            assert_eq!(branch.side, Side::Runner);
            assert_eq!(branch.identity.power, 1);
            assert_eq!(branch.rig.pieces[0].virus, None);
            assert!(branch.deal.runner.hand.is_empty());
            pick(&mut branch, |a| {
                a.trigger == Some("accessTrash") && a.rig == Some(0)
            });
            assert_eq!(branch.rig.pieces[0].virus, Some(1));
            assert_eq!(branch.deal.runner.hand.len(), 1);
            assert!(branch.run.is_none());
        }
    }

    #[test]
    fn gamenet_counts_only_the_credit_option_of_a_server_toll() {
        let mut g = test_game(Side::Corp, &["manegarm_skunkworks"], 3, 5);
        pick(&mut g, |a| {
            a.hand == Some(0) && a.server == Some("archives")
        });
        g.servers.sites[2].root[0].rezzed = true;
        g.identities[0] = id("gamenet_where_dreams_are_real").unwrap();
        let corp = g.credits[0];
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.clicks[1] = 4;
        g.phase = Phase::ApproachServer;
        g.run = Some(Run {
            server: "archives",
            credits: 1,
            publicity: 1,
            ..Default::default()
        });
        breach(&mut g).unwrap();
        let mut click = g.clone();
        pick(&mut click, |a| a.mode == Some("click"));
        assert_eq!(click.credits, [corp, 5]);
        pick(&mut g, |a| a.mode == Some("pay"));
        assert_eq!(g.credits, [corp, 5]);
        pick(&mut g, |a| a.contribution == Some(1));
        assert_eq!(g.credits, [corp + 1, 1]);
    }

    #[test]
    fn unaffordable_chastushka_names_the_event_and_skips_sabotage() {
        let mut g = test_game(Side::Runner, &["chastushka"], 4, 3);
        g.identities[0] = id("earth_station_sea_headquarters").unwrap();
        pick(&mut g, |a| a.kind == "play");
        assert_eq!(g.credits[1], 0);
        assert_eq!(crate::effects::focus(&g)["id"], "chastushka");
        pick(&mut g, |a| a.kind == "choice" && a.answer.is_none());
        assert!(g.run.is_none());
        assert!(g.discard[0].is_empty());
        assert_eq!(g.discard[1], [id("chastushka").unwrap()]);
    }

    #[test]
    fn a_run_event_is_spent_before_the_optional_earth_station_toll() {
        let mut g = test_game(Side::Runner, &["transfer_of_wealth"], 4, 5);
        g.identities[0] = id("earth_station_sea_headquarters").unwrap();
        pick(&mut g, |a| a.kind == "play");
        assert_eq!((g.phase, g.clicks[1], g.credits[1]), (Phase::Effect, 3, 5));
        let mut refuse = g.clone();
        pick(&mut refuse, |a| a.answer == Some(false));
        assert!(refuse.run.is_none());
        assert_eq!(refuse.discard[1], [id("transfer_of_wealth").unwrap()]);
        assert_eq!(
            (refuse.phase, refuse.clicks[1], refuse.credits[1]),
            (Phase::Response, 3, 5)
        );
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.run.as_ref().unwrap().server, "hq");
        assert_eq!(
            (g.phase, g.clicks[1], g.credits[1]),
            (Phase::Initiation, 3, 4)
        );
    }

    #[test]
    fn tags_at_run_end_resolve_connection_before_reality_and_do_not_retrigger() {
        let mut g = test_game(Side::Corp, &["amaze_amusements"], 3, 10);
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("hq"));
        g.servers.sites[0].root[0].rezzed = true;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.deal.runner.hand = vec![id("friend_of_a_friend").unwrap()];
        g.credits[1] = 2;
        g.identities[0] = id("nbn_reality_plus").unwrap();
        g.identities[1] = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        g.run = Some(Run {
            server: "hq",
            stolen: true,
            ..Default::default()
        });
        finish(&mut g);
        assert_eq!(
            (g.tags, g.side, g.phase),
            (2, Side::Runner, Phase::RigChoice)
        );
        pick(&mut g, |a| a.hand == Some(0));
        assert_eq!(
            (g.credits[1], g.side, g.phase),
            (1, Side::Corp, Phase::Identity)
        );
        assert_eq!(crate::identity::run_phase(&g), "run-end");
        pick(&mut g, |a| a.mode == Some("draw"));
        assert!(g.run.is_none());
        assert_eq!(
            (g.tags, g.side, g.phase),
            (2, Side::Runner, Phase::Response)
        );
    }

    #[test]
    fn archives_root_trash_preserves_access_total_through_runner_order() {
        let mut g = test_game(Side::Corp, &["mahkota_langit_grid"], 3, 5);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("archives"));
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.identities[1] = id("rene_loup_arcemont_party_animal").unwrap();
        g.deal.runner.hand = vec![id("audrey_v2").unwrap()];
        g.clicks[1] = 4;
        g.credits[1] = 5;
        pick(&mut g, |a| a.kind == "play");
        g.run = Some(Run {
            server: "archives",
            roots: vec![0],
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.access == Some("trash"));
        assert_eq!(g.run.as_ref().unwrap().total, 1);
        pick(&mut g, |a| {
            a.trigger == Some("accessTrash") && a.rig.is_some()
        });
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.index, r.total, r.root), (2, 2, false));
        assert_eq!(r.focused(&g), id("mahkota_langit_grid").ok());
    }

    #[test]
    fn archives_poetri_replacement_waits_for_send_a_message_to_finish() {
        let mut g = test_game(Side::Corp, &["whitespace", "palisade"], 3, 5);
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("hq"));
        g.active = Side::Runner;
        g.side = Side::Runner;
        let poetri = id("poetri_luxury_brands_all_the_rage").unwrap();
        g.identities[0] = poetri;
        g.archive(id("send_a_message").unwrap(), true);
        g.run = Some(Run {
            server: "archives",
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.access == Some("steal"));
        pick(&mut g, |a| a.id == Some(poetri));
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.server == Some("hq"));
        pick(&mut g, |a| a.site == Some(("hq", true, 0)));
        assert_eq!(g.run.as_ref().unwrap().total, 1);
        pick(&mut g, |a| a.site == Some(("hq", true, 0)));
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.index, r.total), (2, 2));
        assert_eq!(r.focused(&g), id("whitespace").ok());
        assert!(g.servers.sites[0].ice[0].rezzed);
    }

    #[test]
    fn archives_ablative_install_preserves_total_until_poetri_decides() {
        let mut g = test_game(Side::Corp, &["ablative_barrier", "whitespace"], 3, 5);
        pick(&mut g, |a| {
            a.hand == Some(0) && a.server == Some("archives")
        });
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.identities[0] = id("poetri_luxury_brands_all_the_rage").unwrap();
        g.archive(id("send_a_message").unwrap(), true);
        g.archive(id("palisade").unwrap(), true);
        g.run = Some(Run {
            server: "archives",
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.archives == Some(0));
        pick(&mut g, |a| a.access == Some("steal"));
        pick(&mut g, |a| a.runner_score == Some(0));
        pick(&mut g, |a| a.site == Some(("archives", true, 0)));
        pick(&mut g, |a| a.archives == Some(0));
        pick(&mut g, |a| a.server == Some("hq"));
        let r = g.run.as_ref().unwrap();
        assert!(r.remaining.is_empty());
        assert_eq!((r.index, r.total), (1, 2));
        pick(&mut g, |a| a.mode == Some("decline"));
        assert!(g.run.is_none());
    }

    #[test]
    fn esa_sabotage_recounts_archives_after_the_last_damage_reaction() {
        let mut g = test_game(Side::Runner, &["steelskin_scarring"], 4, 0);
        g.identities = [
            id("thule_subsea_safety_below").unwrap(),
            id("esa_afontov_eco_insurrectionist").unwrap(),
        ];
        g.deal.corp.hand = vec![id("seamless_launch").unwrap()];
        g.archive(id("salvo_testing").unwrap(), false);
        g.archive(id("hedge_fund").unwrap(), false);
        pick(&mut g, |a| a.kind == "run" && a.server == Some("archives"));
        for _ in 0..7 {
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.archives == Some(0));
        pick(&mut g, |a| a.access == Some("steal"));
        pick(&mut g, |a| a.trigger == Some("damage"));
        pick(&mut g, |a| a.answer == Some(true));
        for from_hand in [false, true] {
            let mut branch = g.clone();
            pick(&mut branch, |a| {
                if from_hand {
                    a.hand == Some(0)
                } else {
                    a.mode == Some("decline")
                }
            });
            let r = branch.run.as_ref().unwrap();
            assert_eq!(branch.phase, Phase::Damage);
            assert_eq!((r.index, r.total), (1, 2));
            assert_eq!(branch.archives_public, [true, false, false]);
            // Steelskin resolves before the next card is selected.
            pick(&mut branch, |a| a.answer == Some(false));
            pick(&mut branch, |a| a.archives == Some(1));
            let r = branch.run.as_ref().unwrap();
            assert_eq!((r.index, r.total), (2, 4));
            assert_eq!(r.focused(&branch), Some(branch.discard[0][1]));
        }
    }

    #[test]
    fn archives_recovery_reduces_the_pending_total() {
        let mut g = test_game(Side::Runner, &[], 4, 2);
        let spire = id("the_basalt_spire").unwrap();
        let wage = id("wage_workers").unwrap();
        let next = id("svyatogor_excavator").unwrap();
        for card in [spire, wage, next] {
            g.archive(card, false);
        }
        pick(&mut g, |a| a.kind == "run" && a.server == Some("archives"));
        for _ in 0..7 {
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.archives == Some(0));
        pick(&mut g, |a| a.access == Some("steal"));
        pick(&mut g, |a| a.answer == Some(true));
        pick(&mut g, |a| a.archives == Some(0));
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.index, r.total, r.focused(&g)), (2, 2, Some(next)));
        assert_eq!(g.deal.corp.hand.last(), Some(&wage));
    }
}
