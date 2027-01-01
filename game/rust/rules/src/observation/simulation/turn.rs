//! The next action starts with the actor's existing progress. Basic
//! balances and public limits come from the ordinary seat view. Here we
//! keep the minimum evidence those aggregate totals cannot recover.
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
    g.this_turn.draw_batch.is_some()
        || !g.deferred_derezzes.is_empty()
        || !g.chosen_servers.is_empty()
        || !g.rez_marks.is_empty()
        || !g.ice_types.is_empty()
        || !g.named_cards.is_empty()
        || g.chosen_type.is_some()
        || g.secret_face.is_some()
        || !g.protected_titles.is_empty()
        || !g.blocked_breaks.is_empty()
        || !g.draw_replacements.is_empty()
        || !r.delayed.is_empty()
        || !r.expiring_installs.is_empty()
        || !r.return_programs.is_empty()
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

/// An identity can show that an event already happened this turn even
/// though that copy never used its own ability. Recreate per-copy marks
/// only when the visible rule actually names that copy.
pub(super) fn restore_uses(
    g: &mut Game,
    v: &Observation,
    copies: &BTreeMap<String, Source>,
) -> Option<()> {
    use trace7_cards::limits::Usage;
    let identities = [&v.corp, &v.runner].map(|p| (&p.identity_handle, &p.identity_used));
    let cards = v
        .installed_cards()
        .chain(&v.corp.scored)
        .chain(&v.runner.scored)
        .map(|c| (&c.uid, &c.used));
    for (handle, flags) in identities.into_iter().chain(cards) {
        if !flags.iter().any(|&used| used) {
            continue;
        }
        let uid = copies.get(handle)?.uid;
        let p = g.piece(uid)?;
        let mut activated = false;
        let mut advanced = false;
        let mut visible = limits::visible(g, p, v.side);
        for flag in flags {
            let (limit, _) = visible.next()?;
            if *flag {
                match limit.usage {
                    Usage::Source | Usage::InstalledSource | Usage::AgendaCounter => {
                        activated = true
                    }
                    Usage::FirstAdvancement => advanced = true,
                    _ => {}
                }
            }
        }
        drop(visible);
        let turn = g.serial;
        let copy = g.piece_mut(uid)?;
        copy.used = activated.then_some(turn);
        copy.first_advanced = advanced.then_some(turn);
    }
    Some(())
}

// Only scalar facts and actor-visible ordinals belong to the projection.
// State each mapping once for both directions. Turn stamps become a fact
// about the present turn so a fresh deal can use a different serial.
// Physical references are rebound separately below.
macro_rules! progress {
    ($name:ident, $($path:ident).+, { $($fact:ident: $ty:ty),* $(,)? }, [ $($stamp:ident),* $(,)? ]) => {
        #[derive(Clone, PartialEq)]
        struct $name {
            $($fact: $ty,)*
            $($stamp: bool,)*
        }
        impl $name {
            fn observe(g: &Game) -> Self {
                let source = &g.$($path).+;
                Self {
                    $($fact: source.$fact.clone(),)*
                    $($stamp: source.$stamp == Some(g.serial),)*
                }
            }
            fn restore(&self, g: &mut Game) {
                let target = &mut g.$($path).+;
                $(target.$fact.clone_from(&self.$fact);)*
                $(target.$stamp = self.$stamp.then_some(g.serial);)*
            }
        }
    };
}

progress!(Turn, this_turn, {
    acted: bool, scored: bool, stole: bool, stolen_points: i16, stolen_outside_archives: bool,
    purged: bool, traced: bool, received_tag: bool, removed_tag: bool,
    scored_older_agenda: bool, agenda_op_credit: bool, corp_income: bool,
}, [corp_revealed]);

progress!(Damage, runner_state.this_turn, {
    damage_hits: u8, damage_points: u16, tag_attempts: u8, click_losses: u8,
}, [first_click_spent, damaged_by_corp, suffered_meat, first_core, tag_escape]);

progress!(CorpProgress, this_turn, {
    installed_ice: bool, installed_hosted: bool, installed_roots: Vec<String>,
    advanced_roots: Vec<String>, drew_corp: bool, operation_played: bool,
    operation_window: bool, added_archives: bool, play_rewards: Vec<PrintId>,
}, [played_double, played_mandate]);

progress!(RunnerProgress, runner_state.this_turn, {
    basic_run: bool, encounter_count: u16, increased_breaker: bool, basic_draws: u8,
    drawn: u16, event_played: bool, event_trashed: bool, installed_virus: bool,
    installed_spend: bool, trashed_program: bool, trashed_installed: bool,
    mark_success: bool, mark_run_ended: bool, subroutine_success: bool,
}, [
    drew, draw_turn, first_draw_resolved, played_run, installed_hardware, installed_program,
    hardware_during_run, resource_action, weak_break, broke_outer, fully_broken, outer_broken,
    equipment_trashed, empty_pool, grip_program, companion, derezzed_ice, operation_access,
    central_access_trash, trashable_access, first_faction_trash, trashed_installed_corp,
]);

#[derive(Clone, PartialEq)]
pub struct Continuation {
    previous: crate::LastRunnerTurn,
    central_pending: bool,
    next_clicks: i16,
    turn: Turn,
    damage: Damage,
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
    Runner(RunnerActions),
}

#[derive(Clone, PartialEq)]
struct CorpActions {
    progress: CorpProgress,
    repeats: Vec<Repeat<String>>,
    spend: Vec<Spend<String>>,
    restricted_by: Option<String>,
}

#[derive(Clone, PartialEq)]
struct RunnerActions {
    progress: RunnerProgress,
    ran: Visits,
    successful: Visits,
    breached: Vec<String>,
    resource: bool,
    access_trash: bool,
    first_trash: bool,
    copies: Vec<(Use, String)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Use {
    Rezzed,
    Passed,
    Equipped,
    GainedVirus,
    Trashed,
}

impl RunnerActions {
    fn copies(g: &Game) -> Option<Vec<(Use, String)>> {
        let r = &g.runner_state.this_turn;
        let mut copies = Vec::new();
        for (event, ids) in [
            (Use::Rezzed, r.rezzed_ice.known()),
            (Use::Passed, &r.last_passed),
            (Use::Equipped, &r.equipped),
            (Use::GainedVirus, &r.gained_virus),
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
                copies.push((Use::Trashed, g.handle(p)));
            }
        }
        Some(copies)
    }
}

impl Continuation {
    pub(super) fn in_deal(&self, copies: &Addresses) -> Option<Self> {
        let bind = |h: &String| copies.get(h).cloned();
        let mut out = self.clone();
        match &mut out.actor {
            Actor::Corp(c) => {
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
            Actor::Runner(r) => {
                for (_, id) in &mut r.copies {
                    *id = bind(id)?;
                }
            }
        }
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
        let r = &g.runner_state.this_turn;
        let now = Some(g.serial);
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
                progress: CorpProgress::observe(g),
            }),
            Side::Runner => Actor::Runner(RunnerActions {
                ran: t.ran.clone(),
                successful: t.successful.clone(),
                breached: t.breached.clone(),
                progress: RunnerProgress::observe(g),
                resource: g.runner_state.installed_resource == now,
                access_trash: g.runner_state.access_trash == now,
                first_trash: r.first_trash.as_ref().is_some_and(|(n, _)| *n == g.serial),
                copies: RunnerActions::copies(g)?,
            }),
        };
        Some(Box::new(Self {
            previous: g.last_runner.clone(),
            central_pending,
            next_clicks: g.next_clicks,
            turn: Turn::observe(g),
            damage: Damage::observe(g),
            actor,
        }))
    }

    pub(super) fn restore(
        &self,
        g: &mut Game,
        v: &Observation,
        copies: &BTreeMap<String, Source>,
    ) -> Option<()> {
        self.turn.restore(g);
        self.damage.restore(g);
        match &self.actor {
            Actor::Corp(c) if v.side == Corp => c.progress.restore(g),
            Actor::Runner(a) if v.side == Side::Runner => a.progress.restore(g),
            _ => return None,
        }
        let t = &mut g.this_turn;
        let r = &mut g.runner_state.this_turn;
        let serial = g.serial;
        (g.turn_effects, g.runner_state.turn_effects) = effects(&v.runner.passage, serial);
        g.last_runner.clone_from(&self.previous);
        g.next_clicks = self.next_clicks;
        t.scored_points = v.corp.scored_this_turn.try_into().ok()?;
        t.trashed_corp = v.runner.passage.trashed_corp;
        r.suffered_net = v.corp.net_selection_used.then_some(serial);
        r.damage_attempts = v.damage_attempts;
        r.trashed_own = v.runner.passage.trashed_own.then_some(serial);
        match &self.actor {
            Actor::Corp(c) => {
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
                t.installed_hq = v.corp.installed_hq;
            }
            Actor::Runner(a) => {
                t.ran.clone_from(&a.ran);
                t.successful.clone_from(&a.successful);
                t.breached.clone_from(&a.breached);
                g.runner_state.installed_resource = a.resource.then_some(serial);
                g.runner_state.access_trash = a.access_trash.then_some(serial);
                r.first_trash = a.first_trash.then(|| (serial, Vec::new()));
                for (event, id) in &a.copies {
                    let uid = copies.get(id)?.uid;
                    match event {
                        Use::Rezzed => r.rezzed_ice.record(uid),
                        Use::Passed => r.last_passed.push(uid),
                        Use::Equipped => r.equipped.push(uid),
                        Use::GainedVirus => r.gained_virus.push(uid),
                        Use::Trashed => r.first_trash.as_mut()?.1.push(uid),
                    }
                }
                r.rezzed_ice.include_prior(v.runner.passage.ice_rezzed);
                if v.runner.passage.click_gains > 0 {
                    r.run_clicks = Some((serial, v.runner.passage.click_gains));
                }
                g.runner_state.lost_click_in_run =
                    v.runner.passage.lost_click_in_run.then_some(serial);
            }
        }
        Some(())
    }
}
