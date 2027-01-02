//! A decision carries the facts needed by either player's next effect.
//! The active seat determines disclosure, never whose occurrences count.
//! Balances come from the seat view. A displayed limit can describe a
//! shared occurrence, and a spent source need not display any limit.
use super::*;
use crate::corp::history::{Repeat, Spend};
use crate::run::Visits;

/// The same projection is used for admission and restoration. An additional
/// grant or restriction, including one introduced later, must be modelled
/// here before a decision carrying it can be simulated.
fn effects(p: &Passage, serial: u32) -> (crate::turns::TurnEffects, crate::runner::TurnEffects) {
    (
        crate::turns::TurnEffects {
            central_extra_access: p.turn_pile_access,
            ..Default::default()
        },
        crate::runner::TurnEffects {
            outer_ice_block: p.outer_ice_block.then_some(serial),
            ..Default::default()
        },
    )
}

/// Effects with an outstanding instruction or a commitment to particular
/// copies need their original owner. The seat projection cannot supply that
/// binding. Do not speculate about the answer or replay the source card.
fn outstanding(g: &Game) -> bool {
    let r = &g.runner_state;
    g.waiting_for_answer()
        || !g.queue.is_empty()
        // Resolving cards, including active currents, cannot be rebuilt
        // by treating the visible off-board pile as removed cards.
        || !g.corp.resolving.is_empty()
        || !g.runner.resolving.is_empty()
        || !g.staged_archives.is_empty()
        || !g.deferred_derezzes.is_empty()
        || !g.chosen_servers.is_empty()
        || !g.rez_marks.is_empty()
        || !g.ice_types.is_empty()
        || !g.named_cards.is_empty()
        || g.chosen_type.is_some()
        || g.secret_face.is_some()
        || !g.protected_titles.is_empty()
        || !g.blocked_breaks.is_empty()
        // A source that changed zones cannot be rebound by its new handle.
        || g.declared_suppressions().count() != r.temporary_blanks.len()
        || !r.delayed.is_empty()
        || r.bottom_after_draw.is_some()
        || !r.held_install.is_empty()
        || !r.reserved.is_empty()
        || r.aside.is_some()
        || !r.muted.is_empty()
        || !r.staged_heap.is_empty()
        || !r.tag_windows.is_empty()
        || r.program_leases().next().is_some()
        || !r.designated.is_empty()
        || !r.declarations.is_empty()
        || !r.server_uses.is_empty()
        || !r.access_removals.is_empty()
        || !r.remove_on_access.is_empty()
        || r.next_ice_tax.is_some()
        || r.required_trash.is_some()
        || r.tag_shield.is_some()
        || r.prevent_damage
        || r.extra_turns > 0
        || r.install_discount() != 0
        || r.free_install()
}

// Both TurnFacts records and Piece are exhaustively destructured. Adding a field
// requires deciding how it survives a deal. A stamp within one turn is
// simply an occurrence, independent of the new game's serial. Fields
// with their own representation or lifetime are classified at each call.
macro_rules! progress {
    ($name:ident, $record:path, { $($fact:ident: $ty:ty),* $(,)? },
        current [$($stamp:ident),* $(,)?], dated [$($date:ident),* $(,)?],
        seat [$($seat:ident),* $(,)?],
        bound [$($bound:ident),* $(,)?], settled [$($settled:ident),* $(,)?]) => {
        #[derive(Clone, Default, PartialEq)]
        struct $name {
            $($fact: $ty,)*
            $($stamp: bool,)*
            $($date: bool,)*
        }
        impl $name {
            fn observe(record: &$record, now: u32) -> Self {
                let $record {
                    $($fact,)* $($stamp,)* $($date,)*
                    $($seat: _,)* $($bound: _,)* $($settled: _,)*
                } = record;
                Self {
                    $($fact: $fact.clone(),)*
                    $($stamp: *$stamp == Some(now),)*
                    $($date: *$date == now,)*
                }
            }
            fn restore(&self, target: &mut $record, now: u32) {
                $(target.$fact.clone_from(&self.$fact);)*
                $(target.$stamp = self.$stamp.then_some(now);)*
                $(if self.$date { target.$date = now; })*
            }
        }
    };
}

progress!(Turn, crate::turns::TurnFacts, {
    acted: bool, scored: bool, stole: bool, stolen_points: i16, stolen_outside_archives: bool,
    purged: bool, traced: bool, received_tag: bool, removed_tag: bool,
    scored_older_agenda: bool, agenda_op_credit: bool, corp_income: bool,
    installed_ice: bool, installed_hosted: bool, installed_roots: Vec<String>,
    advanced_roots: Vec<String>, drew_corp: bool, operation_played: bool,
    operation_window: bool, added_archives: bool, play_rewards: Vec<PrintId>,
    ran: Visits, successful: Visits, breached: Vec<String>,
}, current [corp_revealed, played_double, played_mandate], dated [],
seat [installed_hq, scored_points, trashed_corp],
bound [repeats, repeat_spend, distinct_action_from],
settled [
    // The originating action has settled. Neither a first action nor a
    // particular draw or Archives flip is still resolving in this window.
    first_action_open, draw_batch, archives_revealed,
]);

progress!(RunnerTurn, crate::runner::TurnFacts, {
    damage_hits: u8, damage_points: u16, tag_attempts: u8, click_losses: u8,
    basic_run: bool, encounter_count: u16, increased_breaker: bool, basic_draws: u8,
    drawn: u16, event_played: bool, event_trashed: bool, installed_virus: bool,
    installed_spend: bool, trashed_program: bool, trashed_installed: bool,
    mark_success: bool, mark_run_ended: bool, subroutine_success: bool,
}, current [
    first_click_spent, damaged_by_corp, suffered_meat, first_core, tag_escape,
    drew, draw_turn, first_draw_resolved, played_run, installed_hardware, installed_program,
    resource_action, weak_break, broke_outer, fully_broken, outer_broken,
    equipment_trashed, empty_pool, grip_program, companion, derezzed_ice,
    central_access_trash, first_faction_trash, trashed_installed_corp,
], dated [], seat [
    suffered_net, damage_attempts, trashed_own, mark, run_clicks,
    operation_access, trashable_access, hardware_during_run,
], bound [equipped, gained_virus, last_passed, rezzed_ice, first_trash], settled []);

/// An event on the previous turn is different from the last turn of a
/// particular player. Extra turns can change the serial of a sampled game.
#[derive(Clone, Copy, PartialEq)]
enum When {
    Previous,
    Now,
    Next,
}

impl When {
    fn relative(turn: Option<u32>, serial: u32) -> Option<Self> {
        let turn = turn?;
        match turn.abs_diff(serial) {
            0 => Some(Self::Now),
            1 if turn < serial => Some(Self::Previous),
            1 => Some(Self::Next),
            _ => None,
        }
    }

    fn serial(self, now: u32) -> u32 {
        // Deal::open requires 1 <= serial <= u32::MAX - 2.
        match self {
            Self::Previous => now - 1,
            Self::Now => now,
            Self::Next => now + 1,
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct Continuation {
    last_runner: crate::LastRunnerTurn,
    last_corp_score: bool,
    failed_run: Option<When>,
    accessed: Option<When>,
    resource: Option<When>,
    access_trash: Option<When>,
    advancement_blocked: Option<When>,
    hand_penalty: i16,
    next_turn_hand_penalty: i16,
    central_pending: bool,
    next_clicks: i16,
    // Total clicks granted and the loss that follows the start window
    // are separate events. Loss prevention observes the latter.
    start_loss: [u8; 2],
    turn: Turn,
    runner: RunnerTurn,
    damage_window: bool,
    first_trash: bool,
    ice_rezzed: bool,
    // Events retain their order. A copy's own progress is independent of
    // the order in which the speculative layout placed hosts and children.
    copies: Vec<(CopyFact, String)>,
    progress: BTreeMap<String, CopyProgress>,
    actor: Actor,
}

impl Observation {
    /// A commitment is public, but the selected destination is not.
    pub fn unrevealed_centrals(&self) -> &'static [trace7_cards::Central] {
        if self
            .continuation
            .as_ref()
            .is_some_and(|c| c.central_pending)
        {
            &crate::corp_extra::orders::SECRET_CENTRALS
        } else {
            &[]
        }
    }
}

#[derive(Clone, PartialEq)]
enum Actor {
    Corp(CorpActions),
    Runner {
        operation_access: bool,
        hardware_during_run: bool,
    },
}

#[derive(Clone, PartialEq)]
struct CorpActions {
    repeats: Vec<Repeat<String>>,
    spend: Vec<Spend<String>>,
    restricted_by: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum CopyFact {
    Prefix,
    SpentMark,
    Rezzed,
    Passed,
    Equipped,
    GainedVirus,
    Trashed,
    RunResponse,
    Locked(ScoreScope),
}

impl CopyFact {
    fn restore(self, g: &mut Game, uid: crate::Uid) -> Option<()> {
        let r = &mut g.runner_state.this_turn;
        match self {
            Self::Prefix => g.register_prefix(uid, g.piece(uid)?.id),
            Self::SpentMark => g.runner_state.marked_ice.push((uid, None)),
            Self::Rezzed => r.rezzed_ice.record(uid),
            Self::Passed => r.last_passed.push(uid),
            Self::Equipped => r.equipped.push(uid),
            Self::GainedVirus => r.gained_virus.push(uid),
            Self::Trashed => r.first_trash.as_mut()?.1.push(uid),
            Self::RunResponse => g.runner_state.run_responses.push(uid),
            Self::Locked(scope) => g.score_locks.push(crate::ScoreLock {
                target: Some(uid),
                declaration: None,
                scope,
            }),
        }
        Some(())
    }
}

// A spend survives until replenishment. Use, scoring, installation and
// both kinds of advancement mark the current turn in a fresh deal.
// Identity and attachment bindings are supplied by the new inventory.
progress!(CopyProgress, crate::Piece, {
    credit_spent: i16, publicity: i16, scored_advancement: i16, scored_excess: i16,
    runner_seen: bool,
}, current [used, first_advanced, scored_turn], dated [installed, advanced],
seat [face, rezzed, faceup, score_value, advancement, agenda, credits, power, virus],
bound [uid, handle, id, incarnation, created, host, condition, hosted_points],
settled [empty]); // A zero-counter reminder has no rules effect.

impl CopyProgress {
    fn board(g: &Game) -> BTreeMap<String, Self> {
        // Only board occurrences carry over. A public install or advance
        // belongs to the sleeve even face down. Using a source, paying from
        // its bank and scoring are public events even after a later derez.
        // No private piles, stored copies or printed predicates participate.
        [&g.corp.identity, &g.runner.identity]
            .into_iter()
            .chain(g.installed())
            .chain(&g.corp.scored)
            .chain(&g.runner.scored)
            .chain(g.hosted.iter().filter(|p| p.is_condition()))
            .filter_map(|p| {
                let mut progress = Self::observe(p, g.serial);
                // The Corp sees its own print regardless of what the Runner
                // remembers. Carry only the live fact, never a private print.
                progress.runner_seen = p.remembered_by_runner();
                (progress != Self::default()).then(|| (g.handle(p), progress))
            })
            .collect()
    }
}

impl Continuation {
    fn copies(g: &Game) -> Option<Vec<(CopyFact, String)>> {
        let r = &g.runner_state.this_turn;
        let mut copies = Vec::new();
        // Activation order spans both rezzes and conditions. A derezzed
        // ice may show neither ordering until its next rez. Retain only
        // public sources and leave unstamped setup cards unstamped.
        for &uid in &g.prefix_order {
            let source = g
                .piece(uid)
                .filter(|p| p.rezzed || p.faceup && p.is_condition())?;
            copies.push((CopyFact::Prefix, g.handle(source)));
        }
        // Live targets have a public link on the board. Without that
        // link the distinction between a spent and a never-given mark
        // still changes which ice can be broken in a future encounter.
        for p in &g.rig {
            if g.runner_state.ice_mark(p.uid) == crate::runner::IceMark::Spent {
                copies.push((CopyFact::SpentMark, g.handle(p)));
            }
        }
        for (event, ids) in [
            (CopyFact::Rezzed, r.rezzed_ice.known()),
            (CopyFact::Passed, &r.last_passed),
            (CopyFact::Equipped, &r.equipped),
            (CopyFact::GainedVirus, &r.gained_virus),
            (CopyFact::RunResponse, &g.runner_state.run_responses),
        ] {
            for &id in ids {
                let p = g.installed().find(|p| p.uid == id)?;
                copies.push((event, g.handle(p)));
            }
        }
        if let Some((serial, ids)) = &r.first_trash
            && *serial == g.serial
        {
            for &id in ids {
                // A rotated or hidden card is not a recoverable heap target.
                let p = g.runner.discard.iter().find(|p| p.uid == id)?;
                copies.push((CopyFact::Trashed, g.handle(p)));
            }
        }
        // The public declaration expires at the change of turn. The
        // restriction can remain on that installation until mandatory draw.
        // Active declarations already have an owner in v.restrictions.
        for lock in g.score_locks.iter().filter(|l| l.declaration.is_none()) {
            let uid = lock.target?;
            let p = g.installed().find(|p| p.uid == uid)?;
            copies.push((CopyFact::Locked(lock.scope), g.handle(p)));
        }
        Some(copies)
    }

    pub(super) fn in_deal(&self, copies: &Addresses) -> Option<Self> {
        let bind = |h: &String| copies.get(h).cloned();
        let mut out = self.clone();
        if let Actor::Corp(c) = &mut out.actor {
            for action in &mut c.repeats {
                *action = action.rebind(bind)?;
            }
            for spend in &mut c.spend {
                *spend = spend.rebind(bind)?;
            }
            if let Some(id) = &mut c.restricted_by {
                *id = bind(id)?;
            }
        }
        for (_, id) in &mut out.copies {
            *id = bind(id)?;
        }
        out.progress = out
            .progress
            .into_iter()
            .map(|(id, p)| Some((bind(&id)?, p)))
            .collect::<Option<_>>()?;
        Some(out)
    }

    pub(in crate::observation) fn observe(
        g: &Game,
        seat: Side,
        passage: &Passage,
    ) -> Option<Box<Self>> {
        if seat != g.active || g.phase != crate::Phase::Action || g.run.is_some() || outstanding(g)
        {
            return None;
        }
        let (turn, runner) = effects(passage, g.serial);
        if turn != g.turn_effects || runner != g.runner_state.turn_effects {
            return None;
        }
        let central_pending = g.secret_server.is_some();
        if central_pending
            && (seat != Side::Runner
                || !matches!(
                    crate::definition(g.corp.identity.id).and_then(|d| d.order_rule),
                    Some(trace7_cards::orders::Rule::SecretCentral { .. })
                ))
        {
            return None;
        }
        let t = &g.this_turn;
        let state = &g.runner_state;
        let r = &g.runner_state.this_turn;
        let now = Some(g.serial);
        // A second forced access can still care about a privately seen
        // operation. Decline on the public occurrence, never its result.
        if seat == Corp && (g.accessed_turn == now || !t.ran.is_empty()) {
            return None;
        }
        let expose = |h: &u64| Some(g.public_handle(*h));
        let actor = match seat {
            Corp => Actor::Corp(CorpActions {
                repeats: t
                    .repeats
                    .iter()
                    .flatten()
                    .map(|a| a.rebind(expose))
                    .collect::<Option<_>>()?,
                spend: t
                    .repeat_spend
                    .iter()
                    .map(|s| s.rebind(expose))
                    .collect::<Option<_>>()?,
                restricted_by: t.distinct_action_from.map(|p| g.public_handle(p.handle)),
            }),
            Side::Runner => Actor::Runner {
                operation_access: r.operation_access == now,
                hardware_during_run: r.hardware_during_run == now,
            },
        };
        let when = |stamp| When::relative(stamp, g.serial);
        Some(Box::new(Self {
            last_runner: g.last_runner.clone(),
            last_corp_score: state.last_corp_score,
            failed_run: when(g.failed_run),
            accessed: when(g.accessed_turn),
            resource: when(state.installed_resource),
            access_trash: when(state.access_trash),
            advancement_blocked: when(g.advancement_blocked),
            hand_penalty: state.hand_penalty,
            next_turn_hand_penalty: state.next_turn_hand_penalty,
            central_pending,
            next_clicks: g.next_clicks,
            start_loss: [g.corp.start_loss, g.runner.start_loss],
            turn: Turn::observe(t, g.serial),
            runner: RunnerTurn::observe(r, g.serial),
            damage_window: state.damage_window,
            first_trash: r.first_trash.as_ref().is_some_and(|(n, _)| *n == g.serial),
            ice_rezzed: r.rezzed_ice.any(),
            copies: Self::copies(g)?,
            progress: CopyProgress::board(g),
            actor,
        }))
    }

    pub(super) fn restore(
        &self,
        g: &mut Game,
        v: &Observation,
        copies: &BTreeMap<String, Source>,
    ) -> Option<()> {
        let t = &mut g.this_turn;
        let state = &mut g.runner_state;
        let r = &mut state.this_turn;
        let serial = g.serial;
        self.turn.restore(t, serial);
        self.runner.restore(r, serial);
        (g.turn_effects, state.turn_effects) = effects(&v.runner.passage, serial);
        let stamp = |when: When| when.serial(serial);
        g.failed_run = self.failed_run.map(stamp);
        g.accessed_turn = self.accessed.map(stamp);
        state.installed_resource = self.resource.map(stamp);
        state.access_trash = self.access_trash.map(stamp);
        g.advancement_blocked = self.advancement_blocked.map(stamp);
        g.last_runner.clone_from(&self.last_runner);
        state.last_corp_score = self.last_corp_score;
        state.hand_penalty = self.hand_penalty;
        state.next_turn_hand_penalty = self.next_turn_hand_penalty;
        state.damage_window = self.damage_window;
        g.next_clicks = self.next_clicks;
        [g.corp.start_loss, g.runner.start_loss] = self.start_loss;
        t.scored_points = v.corp.scored_this_turn.try_into().ok()?;
        t.trashed_corp = v.runner.passage.trashed_corp;
        r.suffered_net = v.corp.net_selection_used.then_some(serial);
        r.damage_attempts = v.damage_attempts;
        r.trashed_own = v.runner.passage.trashed_own.then_some(serial);
        r.first_trash = self.first_trash.then(|| (serial, Vec::new()));
        r.rezzed_ice.include_prior(self.ice_rezzed);
        match &self.actor {
            Actor::Corp(c) if v.side == Corp => {
                // Costs already spent belong to each observing installation.
                // An expired source cannot be rebound by a matching print.
                let bind = |id: &String| Some(copies.get(id)?.handle);
                if !c.repeats.is_empty() {
                    t.repeats = Some(
                        c.repeats
                            .iter()
                            .map(|a| a.rebind(bind))
                            .collect::<Option<_>>()?,
                    );
                }
                t.repeat_spend = c
                    .spend
                    .iter()
                    .map(|s| s.rebind(bind))
                    .collect::<Option<_>>()?;
                if let Some(source) = &c.restricted_by {
                    t.distinct_action_from = Some(*copies.get(source)?);
                }
                // The HQ origin only governs a Corp click action. It
                // expires before that action can occur on another turn.
                t.installed_hq = v.corp.installed_hq;
            }
            Actor::Runner {
                operation_access,
                hardware_during_run,
            } if v.side == Side::Runner => {
                r.operation_access = operation_access.then_some(serial);
                r.hardware_during_run = hardware_during_run.then_some(serial);
                r.trashable_access = v.runner.trashable_access.then_some(serial);
                if v.runner.passage.click_gains > 0 {
                    r.run_clicks = Some((serial, v.runner.passage.click_gains));
                }
                state.lost_click_in_run = v.runner.passage.lost_click_in_run.then_some(serial);
            }
            _ => return None,
        }
        for (event, id) in &self.copies {
            event.restore(g, copies.get(id)?.uid)?;
        }
        for (id, progress) in &self.progress {
            progress.restore(g.piece_mut(copies.get(id)?.uid)?, serial);
        }
        Some(())
    }
}
