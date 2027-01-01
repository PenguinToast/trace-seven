//! A run is a sequence of paid windows separated by rule instructions.
//! Persist the active instruction and its inputs, never a previously computed
//! menu. Other effects may move cards while an instruction is suspended.

use crate::resolution::Boundary;
use crate::triggers::CorpInstruction;
use crate::{Action, Game, Kind, Phase, Piece, Result, Side, Uid, definition};
use serde::{Deserialize, Serialize};
use trace7_cards::{Effect, Event};

mod subtypes;
mod visits;
pub use visits::Visits;
mod automation;
mod movement;
pub(crate) use automation::{offers, prepare_offer};
pub use movement::{Movement, MovementChoice};
mod batch;
pub use batch::ResumeBreak;
pub(crate) use batch::{click_break_count, granted_break_terms};
pub use breakers::{BoostDuration, BoostOwner, BreakResolution, PaidActivation, PumpProfile};
pub(crate) use breakers::{BreakFee, StrengthGrant, TurnPump};
mod delayed;
mod forced;
pub(crate) use forced::{encounter_copy, encounter_ice, fire_captured, fire_external};
pub(crate) mod alternatives;
pub(crate) mod at_pass;
pub mod cascade;
mod copying;
pub(crate) use batch::Batch;
pub(crate) use copying::can_copy_stop;
pub(crate) mod archive_host;
mod archives;
mod breach;
pub use breach::BreachContinuation;
pub mod instructions;
pub(crate) use archives::Declines;
pub use archives::{ArchiveOffer, ArchiveTool};
pub mod replacement;
pub(crate) use breach::request::BreachRequest;
pub(crate) use breach::{AccessGrant, aside};
pub(crate) use breach::{hq_candidates, select_hq};
pub(crate) use breach::{
    leave_access, remove_access, resolve_access, trash_after_payment, trash_with_tool,
};
mod breakers;
pub(crate) use breakers::{confirm_break, report_break};
pub mod interface;
#[cfg(test)]
pub(crate) use breakers::apply_boost as boost;

use trace7_catalog::ICE_TYPES;

/// Record a bypass before pass and encounter-end reactions can hide
/// or trash the ice. No face or handle is sent for an unrevealed target.
/// The result owns its exact debit. Other reactions can resolve between
/// the payment and the bypass without acquiring the funding receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BypassCharge {
    Power(u8),
    Credits {
        first: crate::EventId,
        amount: u16,
        stealth: bool,
    },
}

fn record_bypass(
    g: &mut Game,
    target: Uid,
    payment: Option<BypassCharge>,
) -> Option<crate::EventRef> {
    let ice = crate::Source::from(g.piece(target)?);
    let public = g.public_piece(target).is_some();
    g.record_occurrence(crate::Occurrence::Bypassed {
        ice,
        public,
        payment,
    })
}

fn bypass_encounter(g: &mut Game, target: Uid, payment: Option<BypassCharge>) -> Result<()> {
    let run = current(g)?;
    run.bypassed = Some(target);
    run.open(Window::Displaced);
    notify_bypass(g, target, payment)
}

/// A bypass can remove or derez the ice. Collect encounter-end reactions
/// only after all bypass choices and their payments have finished.
fn notify_bypass(g: &mut Game, ice: Uid, payment: Option<BypassCharge>) -> Result<()> {
    let bypass = record_bypass(g, ice, payment);
    g.during_event(bypass, |g| {
        g.queue.push(crate::effects::Task::FinishBypass {
            ice,
            encounter: active(g)?.encounter_owner(),
        });
        crate::runner::bypassed(g)
    })
}

pub(crate) fn finish_bypass(g: &mut Game, ice: Uid, encounter: EncounterOwner) -> Result<()> {
    let Some(r) = g
        .run
        .as_ref()
        .filter(|r| r.ice == Some(ice) && r.bypassed == Some(ice) && encounter.is_current(g))
    else {
        return Ok(());
    };
    match r.phase {
        Window::Bypass => {
            encounter::movement(g, Some(at_pass::Passage::Encountered(ice)))?;
        }
        Window::Displaced => (),
        _ => return Ok(()),
    }
    delayed::end_encounter(g)
}

impl Game {
    /// Encounter choices are pinned to the pool of the original deal.
    pub fn ice_subtypes(&self) -> &'static [&'static str] {
        self.pool_scope()
            .map(|pool| pool.ice_subtypes())
            .unwrap_or_default()
    }

    /// Reconstruct the same public choices for every versioned game, including replays.
    pub fn secondary_subtypes(&self) -> Vec<&'static str> {
        let Ok(pool) = self.pool_scope() else {
            return Vec::new();
        };
        pool.subtypes()
            .iter()
            .copied()
            .filter(|name| !matches!(*name, "barrier" | "sentry" | "code gate"))
            .collect()
    }

    /// Mechanical text may have been copied onto another physical piece.
    /// Public handles, paid costs and trigger ownership stay on that piece.
    pub fn instruction_print(&self, source: Uid) -> Option<trace7_catalog::PrintId> {
        if let Some((uid, id)) = self.run.as_ref().and_then(|r| r.copied_rule)
            && uid == source
        {
            return Some(id);
        }
        self.piece(source).map(|p| self.ability_print(p))
    }

    /// The active instruction supplies its own terms, including choices
    /// reached after a trace, payment or restore. Read counters, location
    /// and restrictions on the physical source separately.
    pub fn instruction_text(&self, source: Uid) -> Option<&'static trace7_cards::Definition> {
        definition(self.instruction_print(source)?)
    }

    pub fn ice_has_type(&self, ice: &Piece, subtype: &str) -> bool {
        let mut printed = ice.id.card().has_subtype(subtype)
            || (ice.rezzed
                && self.ice_types.iter().any(|&(source, mask)| {
                    source == ice.uid
                        && trace7_cards::ice::declared_types(mask).any(|kind| kind == subtype)
                }));
        if let Some(d) = self.rezzed_text(ice) {
            for modifier in d.modifiers {
                // Mirroring effects do not contribute their own derived
                // types to one another, including across different editions.
                if *modifier == trace7_cards::Modifier::MirrorIceSubtypes
                    && self.servers.iter().flat_map(|s| &s.ice).any(|p| {
                        p.rezzed
                            && p.id != ice.id
                            && !definition(p.id)
                                .is_some_and(|other| other.modifiers.contains(modifier))
                            && self.ice_has_type(p, subtype)
                    })
                {
                    return true;
                }
                if let trace7_cards::Modifier::OddSubtype { from, to } = *modifier
                    && (subtype == from || subtype == to)
                    && self.advancement(ice) % 2 != 0
                {
                    printed = subtype == to;
                }
            }
        }
        printed
            || (matches!(subtype,"barrier"|"sentry"|"code gate") && self.runner_state.turn_effects.primary_types.contains(&ice.uid))
            || self.runner_state.turn_effects.painted.iter().any(|(uid,class)|*uid==ice.uid&&class.subtype()==Some(subtype))
            || self.rig.iter().chain(&self.hosted).any(|p| {
                p.faceup && p.host == Some(ice.uid) && self.live_text(p).is_some_and(|d| {
                    d.modifiers.iter().any(|m| matches!(m,
                        trace7_cards::Modifier::HostGrantsSubtype(class) if class.subtype()==Some(subtype)
                    ))
                })
            })
            || self.run.as_ref().is_some_and(|run| {
                run.run_effects().run_types.iter().any(|(uid, name)| ice.uid == *uid && name == subtype)
                || run.added_types.iter().any(|(_, uid, name)| ice.uid == *uid && name.as_ref() == subtype)
            })
    }
}

mod encounter;
pub(crate) use encounter::Assignment;
pub(crate) use encounter::{firing_options, rank_subroutine};
mod events;
pub mod fees;
pub mod granted;
mod grants;
pub use granted::Grant;
pub(crate) use grants::{grant, grant_from, inherit};
mod limits;
mod preview;
pub use limits::{BreakLimits, BreakLock};
pub(crate) mod reroute;
pub(crate) use reroute::redirect_outside;
mod routes;
pub(crate) use routes::can_bypass;
pub(crate) use routes::{resolve_paid_bypass, resume_bypasses};
mod strength;
mod targets;
pub(crate) use targets::{install as install_ice, lease_inward};
#[cfg(test)]
mod tests;
mod toll;
pub use crate::installation::InstallationRef;
pub(crate) use breach::needs_access_credits;
pub use breach::prior::{AccessResult, PriorAccess, Restriction};
pub(crate) use breach::prior::{averted as access_averted, trashed as access_trashed};
pub use breach::viewed_access;
pub use breach::{
    AccessDecision, AccessScope, StealBlock, StealCost, StealLimits, StealQuote, StealWindow,
    TrashMethod, UnpaidStealCost, access_visible, finish_access,
};
pub(crate) use breach::{
    StealPart, collect_access_trash, complete_steal, continue_access, pay_printed,
};
pub use breakers::{BreakConditions, breaker, pump_options};
pub use breakers::{BreakPlan, break_plan, tool_plan};
pub(crate) use breakers::{PaidInteraction, plan_with_pump, select};
pub(crate) use encounter::fire_printed;
pub use encounter::{AfterHit, RowChoice, RowOperation};
pub(crate) use encounter::{after_damage, damage_outcome, refresh_rows};
pub use encounter::{displayed_layout, displayed_subroutines, live_subroutines, row_matcher};
pub use events::RunStop;
pub(crate) use events::{finish, finish_by, finish_jack, open_run_end};
use events::{resolve, success};
pub use grants::RowOrigin;
pub(crate) use routes::bypass_price;
pub(super) use routes::{approach_target, may_access, may_steal, root_at_risk};
pub use routes::{extra_access, passed_count, remaining, stealth_cost};
pub(crate) use strength::Context as IceContext;
pub(crate) use strength::observed_strength;
pub use strength::{Source as StrengthSource, with_sources};
pub use strength::{strength, strength_for_piles};
pub use toll::advanced_toll;
pub(crate) use toll::approach_offers;
pub use toll::ice_preview;
pub(crate) use toll::next as continue_approach;
pub use toll::{ApproachAnswer, early};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Window {
    Initiation,
    ApproachIce,
    EncounterIce,
    Displaced,
    Movement,
    JackOut,
    Inward,
    ApproachServer,
    Redirect,
    Bypass,
    AccessCost,
    OtherRoot,
    ApproachOrder,
    ApproachCost,
    CorpToll,
    CostCards,
    TrashProgram,
    SelectTrash,
    Pick(trace7_cards::ice::Pick),
    CopyIce(trace7_cards::ice::CopyScope),
    CopyRow,
    Install,
    InstallAt,
    Enter,
    Break,
    Fire,
    LeaveEncounter,
    IceToll,
    EncounterToll,
    CorpContinue,
    PayOrTrash,
    AvoidTag,
    LeaveIce,
    JackOutOrDamage(u8),
    InwardInstall,
    SufferDamage,
    Success,
    Breach,
    SelectAccess,
    Access,
    GripCost,
    RunEnd,
    RootFee {
        uid: Uid,
        price: i16,
    },
    /// The approached ice left play. Keep the original paid window open
    /// until both players pass, without starting an encounter.
    DisplacedApproach,
}

/// Rules phases group instructions by the lifetime of the actual encounter.
/// Paid priority is a separate question. For example, a displaced ice leaves
/// its original paid window open, but no longer supplies encounter effects.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Initiation,
    ApproachIce,
    Encounter,
    Movement,
    ApproachServer,
    Success,
    Breach,
    RunEnd,
}

use crate::priority::PaidWindow;

impl Window {
    fn stage(self) -> Stage {
        use Window::*;
        match self {
            Initiation => Stage::Initiation,
            ApproachIce => Stage::ApproachIce,
            Movement | JackOut | Inward | Displaced | DisplacedApproach => Stage::Movement,
            Redirect | ApproachServer | ApproachOrder | ApproachCost | CorpToll | CostCards => {
                Stage::ApproachServer
            }
            Success | AccessCost => Stage::Success,
            Breach | SelectAccess | Access | GripCost | RootFee { .. } | OtherRoot => Stage::Breach,
            RunEnd => Stage::RunEnd,
            EncounterIce | Bypass | TrashProgram | SelectTrash | Pick(_) | CopyIce(_) | CopyRow
            | Install | InstallAt | Enter | Break | Fire | LeaveEncounter | IceToll
            | EncounterToll | CorpContinue | PayOrTrash | AvoidTag | LeaveIce
            | JackOutOrDamage(_) | InwardInstall | SufferDamage => Stage::Encounter,
        }
    }

    fn resolving_encounter(self) -> bool {
        self.stage() == Stage::Encounter && self != Self::LeaveEncounter
    }

    pub fn decision(self) -> &'static str {
        match self {
            Self::Access => "access",
            Self::JackOut | Self::Inward => PaidWindow::Movement.key(),
            _ => self.paid().map_or("choice", PaidWindow::key),
        }
    }

    /// A paid opportunity retains its original timing even if its target
    /// has gone. The inward and jack-out decisions both display as movement,
    /// but only the former offers a paid window.
    pub fn paid(self) -> Option<PaidWindow> {
        use Window::*;
        Some(match self {
            Initiation => PaidWindow::Initiation,
            ApproachIce | DisplacedApproach => PaidWindow::ApproachIce,
            EncounterIce | Displaced => PaidWindow::EncounterIce,
            Movement => PaidWindow::Movement,
            Inward => PaidWindow::Inward,
            ApproachServer => PaidWindow::ApproachServer,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self.stage() {
            Stage::Initiation => PaidWindow::Initiation.key(),
            Stage::ApproachIce => PaidWindow::ApproachIce.key(),
            Stage::Encounter => PaidWindow::EncounterIce.key(),
            Stage::Movement => PaidWindow::Movement.key(),
            Stage::ApproachServer => PaidWindow::ApproachServer.key(),
            Stage::Success => "success",
            Stage::Breach => "breach",
            Stage::RunEnd => "run-end",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    Redirect(trace7_cards::Target),
    FullBreak {
        uid: Uid,
        cost: i16,
        boost: i16,
    },
    Pump {
        uid: Uid,
        cost: i16,
        amount: i16,
    },
    Break {
        uid: Uid,
        cost: i16,
        count: trace7_cards::ice::BreakLimit,
    },
    Alternate {
        uid: Uid,
        cost: i16,
    },
    Interface(Uid),
    Granted {
        uid: Uid,
        from: Uid,
        grant: Grant,
    },
    PerRow {
        uid: Uid,
        index: usize,
        count: usize,
        cost: i16,
    },
    BypassPower,
    BypassRemove,
    BypassDecline,
    SkipBypasses(Uid),
    KeepSub {
        uid: Uid,
        except: usize,
    },
    ClickBreak(u8),
    CreditBreak(i16),
    GripBreak,
    TakeDamage(u8),
    CoreDamage(trace7_cards::ice::CoreOffer),
    Mill(u8),
    TrashOwn,
    TrashToDraw {
        uid: Uid,
        count: u8,
    },
    Sub(usize),
    Alternative(trace7_cards::ice::Alternative),
    Done,
    JackOut,
    Resolve(trace7_cards::ice::Penalty),
    Pay(i16),
    Spend(u8),
    TakeTags(u8),
    AcceptTag(u8),
    EndRun,
    InstallIce(Uid),
    TrashProgram,
    Decline,
    Root(Uid),
    Archives(Uid),
    Central,
    Leave,
    Steal,
    Trash(i16),
    TrashWithGrip {
        uid: Uid,
        count: u8,
    },
    RemoveAccess {
        uid: Uid,
        cost: i16,
    },
    TrashWithVirus(Uid),
    HostAccess {
        uid: Uid,
        cost: i16,
    },
    SkipFaceup(Uid),
    TrashWithStealth {
        uid: Uid,
        cost: i16,
    },
    FreeTrash(Uid),
    Order(Uid),
    OrderPart(Uid, crate::InstructionId),
    /// Choose the exception for an activation whose cost is already paid.
    KeepPaid(usize),
}

/// One physical subroutine in one encounter. Never recycled, even when a
/// source stops granting an instruction and then starts granting it again.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct RowId(pub(crate) u64);

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Sub {
    id: RowId,
    origin: grants::RowOrigin,
    /// Higher ranks resolve first. Zero retains ordinary printed order.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) fire_rank: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement: Option<crate::PrintId>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub granted: bool,
    pub broken: bool,
    pub fired: bool,
    /// Prevention at the instant this instruction was broken or fired.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) no_end: bool,
    pub by: Option<Uid>,
    /// Keep physical attribution even when this installation leaves before
    /// the remaining rows are broken. A reinstall cannot inherit its work.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    retired_breaker: bool,
}

impl Sub {
    pub(crate) fn broken_by(&self, uid: Uid) -> bool {
        self.broken && !self.retired_breaker && self.by == Some(uid)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Trigger {
    binding: crate::triggers::Binding,
    uid: Uid,
    event: RunEvent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    upgrade_handle: Option<u64>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
enum RunEvent {
    Emit(Event),
    Source,
    Trash(Uid),
    Income(i16),
    BottomRd(Uid),
    BuyAccess(i16),
    FollowUp,
    RunBypass,
    EncounterReaction(Event),
    EncounterPrefix,
    EncounterSubtype(trace7_cards::Class),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Run {
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) owner: RunOwner,
    /// Keep the initiating occurrence distinct from subsequent click actions,
    /// even if a nested breach temporarily suspends the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) started: Option<crate::EventRef>,
    /// A run-end trigger can start another run before the remaining
    /// reactions, including the Corp's, have finished.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    suspended: Option<Box<Run>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    interrupted: Option<Interrupted>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    forced: Vec<forced::Outer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    external: Vec<forced::Firing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    copied_rule: Option<(Uid, trace7_catalog::PrintId)>,
    pub server: String,
    pub source: Option<Uid>,
    pub position: usize,
    pub phase: Window,
    pub credits: i16,
    /// An exchanged installation occupies the slot but was never encountered.
    /// Reveal it as the passed ice only once encounter priority has ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement_ice: Option<crate::Source>,
    pub successful: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) rezzed_on_approach: Vec<Uid>,
    pub focus: Option<Uid>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub prevented_stop: bool,
    #[serde(default)]
    pub passed_tag: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub passed_removal: bool,
    #[serde(default)]
    pub(crate) passed_setup: bool,
    /// Only legacy borrowed windows counted encounters from one again.
    /// Preserve their signed local IDs while indexing attack effects.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    legacy_encounter_base: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_ice: Option<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) prepaid_bypass: Option<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore_ice: Option<Uid>,
    #[serde(default)]
    manual: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) moving: Option<MovementChoice>,
    /// A paid ability can remove the attacked remote while the window is
    /// suspended for payment or targets. Only an already open window survives.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    in_priority: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    redirecting: Option<reroute::Arrival>,
    toll: Option<toll::Payment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    early: Option<ApproachAnswer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) approach_pass: Option<Box<crate::priority::IcePass>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trash: Option<trace7_cards::ice::Trash>,
    pub install_source: trace7_cards::ice::InstallFrom,
    pub installing: Option<Uid>,
    pub(crate) spec: trace7_cards::Run,
    breaking: Option<breakers::Selection>,
    #[serde(flatten)]
    pub(crate) active: Frame,
    #[serde(flatten)]
    pub breach: BreachState,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub approached_servers: Vec<String>,
    #[serde(default)]
    pub stealth: i16,
    #[serde(default)]
    pub passed: usize,
    #[serde(default)]
    pub(crate) approached_ice: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    #[serde(rename = "breached_target")]
    reached_by_breach: bool,
    choices: Vec<Choice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    toll_resume: Option<(Window, Side)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    corp_end: Vec<Trigger>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    claimed_pass: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bypass_once: Option<Uid>,
    /// The first approached unrezzed copy, even if later moved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    first_unrezzed: Option<(Option<Uid>, i16)>,
}

/// Cursor and decisions for this breach or direct access. A child window
/// starts empty, even when it breaches the very same server.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BreachState {
    /// Redirected breaches can suspend across multiple access prompts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "breach_owner")]
    pub(crate) owner: Option<crate::EventRef>,
    /// The publicly committed copy survives spending its last counter,
    /// including in a simulation that does not allocate journal entries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "breach_source")]
    source: Option<crate::Source>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "breach_target")]
    pub target: Option<trace7_cards::Central>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "active_breach")]
    active: Option<breach::Active>,
    /// Compatibility snapshot for readers that applied the restriction
    /// per breach. Current decisions use the attack's live access limiter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    one_other: Option<(Uid, crate::PrintId)>,
    pub access: Option<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_access: Option<Box<PriorAccess>>,
    pub index: usize,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) hq_accessed: usize,
    pub total: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_hq: Option<Uid>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) prevent_steal: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    grip: Option<breach::Payment>,
    #[serde(default)]
    pub single_access: bool,
    /// A replacement can buy a bounded sequence of individual accesses.
    /// This budget is shared by central cards and roots, unlike multiaccess.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct_accesses: Option<u16>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub replaced: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "breach_choices")]
    pub choices: Vec<Uid>,
    /// Physical grip copies present when success was declared. A later
    /// draw or return to grip cannot open a replacement for this breach.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    grip_replacements: Vec<u64>,
    /// The ongoing breach has had no steals or Runner trashes of accessed cards.
    /// The active observers are determined when the breach finishes.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    #[serde(rename = "clean_breach")]
    clean: bool,
    /// Per-breach commitments survive removal of their source. Count actual
    /// accesses, including accessed root upgrades, instead of quoted quota.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "breach_income")]
    income: Vec<(Uid, usize, i16)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) declines: Vec<(crate::PrintId, Uid)>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    continuing_picks: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub access_only: Vec<Uid>,
    remaining: usize,
    visited: Vec<(Uid, breach::Area)>,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        serialize_with = "archive_host::save_uses"
    )]
    pub(crate) archive_uses: Vec<crate::installation::CardBinding>,
}

/// Effects and facts shared by every window of one attack. Standalone
/// encounters and accesses have their own isolated lifetime.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RunEffects {
    #[serde(skip)]
    history: breakers::History,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) prevent_success: bool,
    /// A paid effect can suppress success several priority windows later.
    /// This is separate from the original run that owns a subsequent steal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) suppressor: Option<crate::EventRef>,
    pub(crate) locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lock_source: Option<crate::PrintId>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) breaker_tax: i16,
    // Retain the physical source through forfeiture and subsequent activations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grip_fee: Option<(Uid, u8)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) stack_exit: Vec<Uid>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) click_lost: u8,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) derezzed_ice: bool,
    /// Successful psi effects change who selects each hidden HQ access.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) hq_selector: Option<Uid>,
    /// Actual accesses during the run, including direct or nested accesses.
    /// The local breach index can advance even if an access fee goes unpaid.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) actual_accesses: usize,
    /// Extra breaches do not advance the attack to the success phase.
    /// The destination of the attack can still change before run end.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    extra_breaches: Vec<String>,
    /// The limiting upgrade itself is exempt. A direct access can finish
    /// before the first breach, which has its own independent seen cards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    only_accessed_upgrade: Option<crate::Source>,
    /// Accessing an upgrade in the root does not count as seeing a card
    /// from the deck. This survives multiple breaches on the same run.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) rd_accessed: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) trash_next_access: Option<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) predictions: Vec<(Uid, i16)>,
    pub stolen: bool,
    pub(crate) no_jack_out: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub stopped_once: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) first_corp_net: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) no_install: bool,
    jack_until_encounter: bool,
    pub no_spend: bool,
    pub ice_strength: Vec<(Uid, i16)>,
    /// A public activated ability may remove its own source. Its effect and
    /// action handle are still relevant when the adjustment expires.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lasting_strength: Vec<(crate::Source, crate::Origin, i16)>,
    /// Public source handle and print at resolution, current target and strength.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ice_boosts: Vec<(String, crate::PrintId, Uid, i16)>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub encounters: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_encountered: Option<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) archived_copies: Option<Vec<trace7_catalog::PrintId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) ice_rezzes_left: Option<u8>,
    /// An attempted tag, even when the first tag was avoided entirely.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) tag_attempted: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    leased: Vec<(crate::Source, crate::Source)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) retained_boosts: Vec<(Uid, i16)>,
    /// Unlike encounter-only grants, these persist across movement and redirects.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) run_types: Vec<(Uid, String)>,
    trash_on_end: Vec<events::DelayedTrash>,
    /// Program instances tracked by the initiating card, for its own run-end trigger.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) marked_programs: Vec<Uid>,
    /// One instruction per activation, independent of the source installation.
    #[serde(rename = "deferred", default, skip_serializing_if = "Vec::is_empty")]
    successful_end: Vec<Uid>,
    /// A delayed move remains pending if the ability's source leaves play.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) deferred_rd: Vec<(Uid, Uid)>,
    #[serde(flatten)]
    on_success: delayed::Successes,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    following: Vec<delayed::Encounter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    activated: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) used_breakers: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    passed_ice: Vec<InstallationRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) rezzed_ice: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    broken_ice: Vec<InstallationRef>,
    #[serde(default)]
    pub(crate) spent_stealth: bool,
    #[serde(default)]
    pub(crate) broke_subroutine: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) resolved_subroutine: bool,
    pub(crate) clicks_to_break: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) disabled_programs: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) disabled: Vec<Uid>,
    // Some cards can still use their other abilities, including pumps.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub break_locks: Vec<BreakLock>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) prevent_breach: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) printed_limits: Vec<(Uid, u8)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    server_strength: Vec<(String, i16)>,
    /// A ceiling on actual accesses across the attack, including direct
    /// accesses. The access cursor can advance without an access occurring.
    pub access_limit: Option<usize>,
    /// Reduction granted to each breach that begins after this effect.
    #[serde(default)]
    pub(crate) access_penalty: usize,
    #[serde(default)]
    pub(crate) asset_trash_tax: i16,
    /// Original site and physical source at access. Only the printed
    /// persistent modifiers and reactions survive removal from play.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) lingering: Vec<(String, crate::Source)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub protected_prints: Vec<(crate::PrintId, crate::Source)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub free_steals: Vec<(crate::PrintId, crate::Source)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    grants: Vec<grants::Grant>,
    next_copies: u16,
    // A run can change target. A chosen access bonus follows the
    // breached server, regardless of where the run started.
    #[serde(default)]
    central_access: [u16; 2],
    #[serde(default, skip_serializing_if = "crate::is_default")]
    claimed_nonagenda: bool,
}

use encounter_save::Frame;
mod encounter_save;
mod full_break;

/// A forced encounter borrows the run and has its own rows, trigger cursor,
/// permissions and temporary effects. The same value lives in an outer
/// frame until that encounter returns.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EncounterState {
    pub ice: Option<Uid>,
    pending: Vec<Trigger>,
    /// A bypass prompt or either seat's reaction order can suspend the
    /// encounter, success or run-end event that opened the group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trigger_parent: Option<crate::EventRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) schedule: Option<crate::triggers::Schedule>,
    pub subs: Vec<Sub>,
    copies: u16,
    #[serde(default)]
    pub bypassed: Option<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assigned: Vec<Uid>,
    /// The source as it was when it paid. A nested encounter temporarily
    /// suspends this protection along with the rest of the encounter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    no_end: Option<crate::Source>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added_types: Vec<(crate::Source, Uid, std::borrow::Cow<'static, str>)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub card_types: Vec<(Uid, Kind)>,
    pub(crate) boosts: Vec<(Uid, i16)>,
    #[serde(default)]
    zero_intrinsic: bool,
    weakened: i16,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) printed_protected: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) matching_stack: u8,
    #[serde(flatten)]
    full_break: full_break::FullBreak,
    /// A removed ice may still have just finished an advanced encounter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) advanced_before_removal: Option<Uid>,
    /// Physical firing sources which have spent their encounter allowance.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    spent_trash: Vec<Uid>,
    #[serde(default)]
    pub(crate) encounter_prevented: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    encounter_index: u16,
    #[serde(skip)]
    allowances: breakers::Allowances,
}

// Keep the public run view on its current encounter. Operations that switch
// encounters always move the owned field explicitly.
impl std::ops::Deref for Run {
    type Target = EncounterState;

    fn deref(&self) -> &Self::Target {
        &self.active.current
    }
}

impl std::ops::DerefMut for Run {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.active.current
    }
}

impl Run {
    pub fn row_id(&self, index: usize) -> Option<RowId> {
        self.subs.get(index).map(|sub| sub.id)
    }

    pub fn row_index(&self, id: RowId) -> Option<usize> {
        self.subs.iter().position(|sub| sub.id == id)
    }

    pub(crate) fn replace_ice(
        &mut self,
        old: crate::Source,
        new: crate::Source,
        servers: &[crate::Server],
    ) {
        let (phase, ice) = self.traversal();
        if (ice == Some(old.uid) || self.replacement_ice == Some(old))
            && matches!(
                phase,
                Window::ApproachIce | Window::EncounterIce | Window::Displaced | Window::Movement
            )
        {
            self.replacement_ice = Some(new);
            self.apply_replacement(servers);
        }
    }

    /// The replacement belongs to the occupied slot. A nested encounter
    /// must finish its own rows before the slot can change the window.
    fn active_replacement(&self) -> Option<crate::Source> {
        self.replacement_ice.filter(|_| self.forced.is_empty())
    }

    fn apply_replacement(&mut self, servers: &[crate::Server]) {
        if self.active_replacement().is_none() {
            return;
        }
        match self.phase {
            Window::ApproachIce => {
                // A forced encounter can outlast even the incoming
                // installation. Follow it only while it holds the slot.
                self.ice = self.replacement_at_slot(servers).map(|p| p.uid);
                self.replacement_ice = None;
            }
            Window::EncounterIce | Window::Displaced | Window::Movement => {
                self.ice = None;
                self.record_broken_rows();
                self.subs.clear();
                if self.phase != Window::Movement {
                    self.open(Window::Displaced);
                }
            }
            _ => {}
        }
    }

    pub fn ice_ahead(&self, game: &Game) -> usize {
        self.position
            .saturating_sub(usize::from(self.traversing_past_ice()))
            .min(game.server(&self.server).map_or(0, |site| site.ice.len()))
    }

    /// A swap may need to identify the copy returned to HQ. Keep that
    /// link until it becomes a new installation.
    pub fn has_passed_ice(&self, uid: Uid) -> bool {
        self.run_effects()
            .passed_ice
            .iter()
            .any(|reference| reference.uid() == Some(uid))
    }

    /// A run earns this fact once per installation, even if the ice is
    /// met repeatedly or never passed. The protecting server stays live.
    pub(crate) fn record_full_break(&mut self, ice: Uid) {
        if !self.fully_broke(ice) {
            self.run_effects_mut()
                .broken_ice
                .push(InstallationRef::bind(ice));
        }
    }

    pub(crate) fn fully_broke(&self, ice: Uid) -> bool {
        self.run_effects()
            .broken_ice
            .iter()
            .any(|p| p.uid() == Some(ice))
    }

    /// Keep a run event's play distinct from a later activation of the
    /// same card, even after a nested run or a saved decision.
    pub fn initiating_play(&self) -> Option<crate::Origin> {
        let origin = self.started?.origin;
        matches!(origin.cause, crate::Cause::Play(card) if Some(card.uid) == self.source)
            .then_some(origin)
    }

    pub(crate) fn starts(&self) -> impl Iterator<Item = crate::Receipt> + '_ {
        std::iter::successors(Some(self), |r| r.suspended.as_deref()).flat_map(|r| {
            r.started
                .into_iter()
                .chain(r.breach.owner)
                .chain(r.active.owned().and_then(|effects| effects.suppressor))
                .chain(r.trigger_parent)
                .chain(
                    r.forced
                        .iter()
                        .filter_map(|outer| outer.encounter.trigger_parent),
                )
                .flat_map(crate::EventRef::receipts)
                .chain(r.break_selections().flat_map(breakers::Selection::receipts))
                .chain(
                    r.active
                        .owned()
                        .into_iter()
                        .flat_map(|effects| &effects.trash_on_end)
                        .filter_map(|t| t.origin.map(|o| crate::Receipt::Invocation(o.invocation))),
                )
                .chain(
                    r.interrupted
                        .as_ref()
                        .and_then(|i| i.access_scope.as_ref())
                        .into_iter()
                        .flat_map(crate::activity::Scope::receipts),
                )
        })
    }

    pub fn exit_programs(&self, g: &Game) -> usize {
        g.server(&self.server)
            .into_iter()
            .flat_map(|site| &site.root)
            .filter(|p| p.rezzed && g.matches_trigger(p, crate::Event::JackOutPayment))
            .count()
    }
    pub(crate) fn can_afford_exit(&self, g: &Game) -> bool {
        self.run_effects()
            .grip_fee
            .is_none_or(|(_, n)| usize::from(n) <= g.runner.hand.len())
            && self.exit_programs(g)
                <= g.rig
                    .iter()
                    .filter(|p| p.faceup && p.id.card().kind == crate::Kind::Program)
                    .count()
            && self.run_effects().stack_exit.len() <= g.rig.len()
    }

    pub(crate) fn jack_locked(&self) -> bool {
        self.run_effects().no_jack_out || self.run_effects().jack_until_encounter
    }

    /// The initiating ability already resolved. Its run instructions last
    /// through this run, even when the printed source leaves play or is
    /// blanked. Only reads of an installation's resources need the rig.
    fn instruction_source<'a>(&self, g: &'a Game) -> Option<&'a Piece> {
        g.piece(self.source?)
    }

    /// These effects address counters or credits on the original installation.
    /// Retire that binding on uninstall, even if the same card returns.
    fn uses_installation(&self) -> bool {
        self.spec.extra_access == trace7_cards::Access::Virus || self.spec.take_on_success > 0
    }

    /// Public run budget, including credits on the event making this run.
    /// The account checks still determine which credits can pay each cost.
    pub fn displayed_credits(&self, g: &Game) -> i16 {
        if self.phase == Window::RunEnd || self.is_interruption() {
            return self.credits;
        }
        let event = self
            .funded_event(g)
            .or_else(|| g.locked_pool_event().filter(|p| Some(p.uid) == self.source));
        self.credits.saturating_add(event.map_or(0, |p| p.credits))
    }

    /// The instruction actually starting this run can have a computed
    /// amount. Keep the source address even once its balance reaches zero.
    pub(crate) fn credit_source(&self) -> Option<Uid> {
        self.source
            .filter(|_| self.spec.credits > 0 && self.phase != Window::RunEnd)
    }

    /// An event's credits are hosted on the public source. Bad publicity
    /// is a separate account and is spent first by automatic payments.
    pub fn funded_event<'a>(&self, g: &'a Game) -> Option<&'a Piece> {
        let source = self.credit_source()?;
        g.runner
            .resolving
            .iter()
            .find(|p| p.uid == source && p.credits > 0)
    }

    /// Another run started by a different run-end trigger cannot borrow
    /// the initiating card's costs, bypass, or reward.
    pub(crate) fn continuation(
        &self,
        source: Option<Uid>,
        target: trace7_cards::Target,
    ) -> Option<trace7_cards::FollowUp> {
        self.spec.follow_up.filter(|next| {
            self.phase == Window::RunEnd
                && source.is_some()
                && self.source == source
                && next.target() == target
        })
    }

    // A direct transfer to the score area has no intervening trash
    // checkpoint. The first movement offer precedes the remote disappearing.
    // Later passes in that paid window must not reopen the offer.
    fn leaving_scored_ice(&self, g: &Game) -> bool {
        matches!(
            self.phase,
            Window::Fire | Window::LeaveEncounter | Window::Movement
        ) && !self.in_priority
            && self.ice.is_some_and(|uid| g.score_owner(uid).is_some())
    }

    fn open(&mut self, phase: Window) {
        if phase != Window::Movement && !self.borrowing_movement() {
            self.moving = None;
        }
        // Selecting rows suspends the current paid window. A reaction to
        // the break can remove the ice before priority returns to the
        // Runner. Keep the existing window open without creating one for
        // effects that broke rows before encounter priority began.
        if !matches!(
            (self.phase, phase),
            (_, Window::Displaced | Window::DisplacedApproach)
                | (Window::EncounterIce, Window::Break)
                | (Window::Break, Window::EncounterIce)
        ) {
            self.in_priority = false;
        }
        if phase != Window::ApproachIce {
            self.approach_pass = None;
        }
        self.phase = phase;
        self.focus = None;
        self.choices.clear();
    }

    fn ask(&mut self, phase: Window, source: Uid, options: impl IntoIterator<Item = Choice>) {
        self.open(phase);
        self.focus = Some(source);
        self.choices.extend(options);
    }
}

mod lifetime;
mod owner;
pub use owner::EncounterOwner;
pub use owner::RunOwner;
pub(crate) use owner::queued_run;

fn active(g: &Game) -> Result<&Run> {
    g.run.as_ref().ok_or("Missing run")
}
pub(crate) fn jack_out(g: &mut Game) -> Result<()> {
    if !active(g)?.can_afford_exit(g) {
        return Err("Not enough cards in the grip");
    }
    g.queue.push(crate::effects::Task::CheckJackOut);
    g.scored_reactions(crate::Event::JackOutAttempt, false)
}

pub(crate) fn check_jack_out(g: &mut Game) -> Result<()> {
    if active(g)?.jack_locked() {
        // A prevented jack out resumes the suspended run. It does not
        // count as the Runner voluntarily taking the other offered cost.
        return match active(g)?.phase {
            Window::ApproachIce | Window::EncounterIce | Window::Success => Ok(()),
            Window::JackOut => apply(g, Action::Continue),
            Window::LeaveIce => apply(g, Action::Answer(false)),
            Window::JackOutOrDamage(_) => encounter::continue_firing(g),
            // A card can also offer the exit during a forced encounter
            // where its instruction to move had no effect.
            Window::Fire | Window::LeaveEncounter => Ok(()),
            _ if active(g)?.redirecting.is_some() => Ok(()),
            _ => Err("Unexpected jack out"),
        };
    }
    g.queue.push(crate::effects::Task::PayJackOut);
    if let Some((source, n)) = active(g)?.run_effects().grip_fee {
        g.effects(
            Side::Corp,
            source,
            &[Effect::RunnerPile(
                trace7_cards::selection::RunnerPile::RunToll(usize::from(n)),
            )],
        )?;
    }
    g.trigger_attacked_roots(crate::Event::JackOutPayment)
}

pub(crate) fn complete_jack_out(g: &mut Game) -> Result<()> {
    if let Some(source) = current(g)?.run_effects().stack_exit.first().copied() {
        // A previous mandatory return can also have removed hosted cards.
        if g.rig.is_empty() {
            return Ok(());
        }
        return g.ask(
            Side::Runner,
            Side::Corp,
            source,
            Effect::Corp(trace7_cards::CorpEffect::Orders(
                trace7_cards::Orders::ReturnForExit,
            )),
        );
    }
    // Allow damage and its prevention choices to finish before triggering
    // the end of this run, preserving the live run in a saved prompt.
    g.queue.push(crate::effects::Task::CompleteJackOut);
    g.scored_reactions(crate::Event::JackedOut, false)?;
    crate::runner::notify(g, crate::Event::JackedOut)
}

fn current(g: &mut Game) -> Result<&mut Run> {
    g.run.as_mut().ok_or("Missing run")
}
pub fn central(server: &str) -> bool {
    matches!(server, "hq" | "rd" | "archives")
}

/// A preference update only takes effect for a newly issued priority
/// window. The active menu must stay stable across reconnects.
pub fn configure(g: &mut Game, manual: [bool; 2]) {
    g.manual_windows = manual;
    g.start_smart = None;
    g.encounter_smart = None;
    g.run_timing = None;
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Timing {
    movement: bool,
    approach_server: [bool; 2],
}

/// Effective per-window overrides, including temporarily held priority.
/// The active decision retains its original mode until resolved.
pub fn set_smart(g: &mut Game, movement: bool, approach_server: [bool; 2]) {
    g.run_timing = Some(Timing {
        movement,
        approach_server,
    });
}

pub fn combined_movement(g: &Game) -> bool {
    g.phase == Phase::Run
        && g.side == Side::Runner
        && g.funding.is_none()
        && g.prevention.is_none()
        && g.run.as_ref().is_some_and(|r| {
            r.phase == Window::Movement
                && !r.displaced()
                && !r.manual
                && (g.server(&r.server).is_some() || r.leaving_scored_ice(g))
        })
}

fn confirm_initiation(
    g: &mut Game,
    server: &str,
    source: Uid,
    spec: trace7_cards::Run,
) -> Result<()> {
    crate::runner::ask(
        g,
        crate::runner::Pending::RunToll {
            source,
            server: server.to_owned(),
            spec,
        },
    )
}

pub fn start(
    g: &mut Game,
    server: &str,
    source: Option<Uid>,
    spec: trace7_cards::Run,
) -> Result<()> {
    let continuation = g
        .run
        .as_ref()
        .and_then(|r| r.continuation(source, spec.target));
    if let Some(r) = &g.run
        && !(r.phase == Window::RunEnd
            && (source.is_some_and(|uid| {
                crate::runner::active(g).any(|p| {
                    p.uid == uid
                        && p.used == Some(g.serial)
                        && g.matches_trigger(p, Event::SuccessfulRunEnded)
                })
            }) || source
                .is_some_and(|uid| g.runner.resolving.iter().any(|p| p.uid == uid && p.created))
                || continuation.is_some()))
    {
        return Err("Already running");
    }
    let position = g.server(server).ok_or("Missing server")?.ice.len();
    if let Some(next) = continuation {
        if !g.follow_up_targets(next).any(|id| id == server) {
            return Err("Invalid follow-up destination");
        }
        if next.initiation == trace7_cards::Initiation::Free {
            return begin(g, server, position, source, spec);
        }
    } else if !crate::runner::targets(g, spec.target).any(|id| id == server) {
        // A card can name a destination without going through the server
        // picker (the mark, a designated server or the site of chosen ice).
        // Accept that instruction only for a printed target. A prohibition
        // still stops the run before any initiation costs are charged.
        if let Some(source) = source
            && g.prohibited_runs(spec.target).any(|(id, _)| id == server)
        {
            return confirm_initiation(g, server, source, spec);
        }
        return Err("Invalid run target");
    }
    let Some(uid) = source else {
        if g.funding.is_none() {
            g.start_rule(crate::Rule::Run);
        }
        return pay_initiation(g, server, source, spec);
    };
    let site = g.server(server).ok_or("Missing server")?;
    let fee = fees::quote(g, site);
    // Selecting the destination loads the event even when a separate
    // initiation decision still has to be made. Spending from the bank
    // requires an active run, as enforced by pay::accounts.
    // On an uninterrupted start the deposit is recorded on RunStarted.
    if let Some(uid) = event_bank(g, source, spec.credits)
        && (!fee.free() || fees::score_toll(g, site).is_some())
    {
        g.fund_run_event(uid, spec.credits, None)?;
    }
    if !fee.free() {
        return confirm_initiation(g, server, uid, spec);
    }
    enter(g, server, position, source, spec)
}

/// A destination and its initiator are committed before the first debit.
/// Observers may change protection or make that destination impossible.
/// Only the remaining instruction resumes, never the price or the choice.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PaidInitiation {
    caller: Option<RunOwner>,
    server: String,
    source: Option<Uid>,
    spec: trace7_cards::Run,
}

impl PaidInitiation {
    pub(crate) fn resume(self, g: &mut Game) -> Result<()> {
        if RunOwner::current(g) != self.caller {
            return Ok(());
        }
        let Some(site) = g
            .server(&self.server)
            .filter(|s| fees::prohibition(g, s).is_none())
        else {
            // A follow-up stays inside the outer run-end window. A lost
            // site is neither an unsuccessful run nor a refused payment.
            if self.caller.is_some() {
                g.phase = Phase::Run;
                g.side = Side::Runner;
                return Ok(());
            }
            return g.after_action();
        };
        enter(g, &self.server, site.ice.len(), self.source, self.spec)
    }
}

pub(crate) fn pay_initiation(
    g: &mut Game,
    server: &str,
    source: Option<Uid>,
    spec: trace7_cards::Run,
) -> Result<()> {
    let site = g.server(server).ok_or("Missing server")?;
    let fee = if source.is_none() {
        fees::basic(g, site)
    } else {
        fees::quote(g, site)
    };
    if fee.free() {
        return enter(g, server, site.ice.len(), source, spec);
    }
    let paid = PaidInitiation {
        caller: RunOwner::current(g),
        server: server.to_owned(),
        source,
        spec,
    };
    let checkpoint = fee.pay(g, server, source.is_none())?;
    checkpoint.finish(g, paid, PaidInitiation::resume, |paid| {
        crate::effects::Task::PaidInitiation(Box::new(paid))
    })
}

/// A standalone breach owns a separate access window and resumes the interrupted
/// action or run only after all access reactions have completed.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Interrupted {
    phase: Phase,
    side: Side,
    passed: bool,
    pending: Boundary,
    /// A nested breach belongs to its initiating instruction, even if
    /// an intervening access or paid window replaced the current scope.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    access_scope: Option<crate::activity::Scope>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    during_run: bool,
    skip_root: bool,
}

impl Run {
    pub fn forced_encounter(&self) -> bool {
        !self.forced.is_empty()
    }

    /// The redirect belongs to traversal. A forced encounter keeps its own
    /// ice and paid window until it returns, even on the very same ice.
    fn traversal_redirect(&self) -> Option<reroute::Arrival> {
        if self.forced_encounter() {
            None
        } else {
            self.redirecting
        }
    }

    pub(crate) fn attacked_server(&self) -> Option<&str> {
        Some(&self.attack()?.server)
    }

    /// CR 9.12.5. The original server stays fixed and the creating attack
    /// owns the effect through its end reactions. A borrowed access can
    /// use it. An unrelated access or a follow-up attack cannot.
    pub fn persistent_upgrades(&self) -> &[(String, crate::Source)] {
        self.attack().map_or(&[], |r| &r.run_effects().lingering)
    }

    /// Keep the source of the latest public restriction for this print.
    pub fn protect_print(&mut self, print: crate::PrintId, source: crate::Source) {
        let titles = &mut self.run_effects_mut().protected_prints;
        titles.retain(|&(id, _)| id != print);
        titles.push((print, source));
    }

    pub fn prevent_spending(&mut self) {
        self.run_effects_mut().no_spend = true;
    }

    /// Only a nested breach borrowing this attack inherits title protection.
    /// An unrelated access can have a suspended attack of its own.
    pub(crate) fn copy_protections(
        &self,
    ) -> impl Iterator<Item = &(crate::PrintId, crate::Source)> {
        self.run_effects().protected_prints.iter()
    }

    pub fn steal_locked(&self) -> bool {
        self.run_effects().locked
    }

    /// A use is spent by the installation, once across the attack.
    /// Installation departure removes the mark from every parked owner.
    pub fn used_this_run(&self, uid: Uid) -> bool {
        self.run_effects().activated.contains(&uid)
    }

    pub(crate) fn mark_used(&mut self, uid: Uid) {
        self.run_effects_mut().activated.push(uid);
    }

    pub fn displayed(&self) -> &Self {
        self.effect_owner()
    }

    /// A nested breach retains the original attack's server and funds.
    /// Its own forced encounter takes over the ice and rows until it ends.
    pub fn displayed_encounter(&self) -> &Self {
        if !self.forced_encounter()
            && self.borrows_attack()
            && let Some(outer) = self.suspended.as_deref()
        {
            return outer.displayed_encounter();
        }
        self
    }

    /// Redirecting in an open paid window changes the attacked server
    /// immediately. Both players still get priority before the next approach.
    /// A forced encounter finishes before its redirect takes effect.
    fn redirected_window(&self) -> bool {
        self.in_priority
            && self.phase.paid().is_some()
            && matches!(self.traversal_redirect(), Some(reroute::Arrival::Approach))
    }

    /// A paid ability can invalidate the ice being approached or encountered
    /// without closing priority. Only ordinary movement abilities remain.
    pub(crate) fn displaced(&self) -> bool {
        matches!(self.phase, Window::Displaced | Window::DisplacedApproach)
            || self.redirected_window()
    }

    /// A nested breach changes the phase but retains the attacked server
    /// and position. A single access without a breach keeps the outer phase.
    pub fn displayed_phase(&self) -> Window {
        if self.displaced() {
            Window::Displaced
        } else if self.breach.single_access {
            self.displayed_encounter().current_window()
        } else if self.is_interruption() && self.phase != Window::EncounterToll {
            // The standalone firing still has an instruction to show.
            self.phase
        } else {
            self.current_window()
        }
    }

    pub fn is_deferred_rd(&self, target: Uid) -> bool {
        std::iter::successors(Some(self), |r| r.suspended.as_deref()).any(|r| {
            r.run_effects()
                .deferred_rd
                .iter()
                .any(|&(_, uid)| uid == target)
        })
    }

    pub fn remaining_access_limit(&self) -> Option<usize> {
        let attack = self.run_effects();
        attack
            .access_limit
            .map(|n| n.saturating_sub(attack.actual_accesses))
    }

    /// Whether the Runner is barred from starting another access.
    pub fn access_blocked(&self) -> bool {
        self.break_history().no_access || self.remaining_access_limit() == Some(0)
    }

    /// True for a separate access cursor, including one inside an attack.
    /// Use attack() to ask whether the Runner is actually on a run.
    pub fn is_interruption(&self) -> bool {
        self.interrupted.is_some()
    }

    pub(crate) fn entry_question(&self) -> Option<(EncounterOwner, Window, Option<Uid>)> {
        matches!(self.phase, Window::Enter | Window::EncounterToll).then_some((
            self.encounter_owner(),
            self.phase,
            self.focus,
        ))
    }

    pub(crate) fn awaiting_subroutine_choice(&self) -> bool {
        use Window::*;
        matches!(
            self.phase,
            TrashProgram
                | SelectTrash
                | CopyIce(_)
                | CopyRow
                | Pick(_)
                | Install
                | InwardInstall
                | InstallAt
                | CorpContinue
                | PayOrTrash
                | AvoidTag
                | LeaveIce
                | JackOutOrDamage(_)
                | SufferDamage
                | IceToll
        )
    }
}

impl Game {
    /// Once an active breach has captured a reduction, or an older
    /// window has translated its local encounter numbers, a rollback
    /// must preserve those facts rather than recalculate them.
    pub fn has_window_terms(&self) -> bool {
        std::iter::successors(self.run.as_ref(), |r| r.suspended.as_deref()).any(|run| {
            run.legacy_encounter_base != 0
                || !run.run_effects().extra_breaches.is_empty()
                || run
                    .breach
                    .active
                    .as_ref()
                    .is_some_and(|breach| breach.penalty.is_some() || !breach.delayed.is_empty())
        })
    }

    /// A nested access can borrow the attack that initiated it. A separate
    /// access, external firing or completed run grants no run-only benefits.
    pub fn active_run(&self) -> Option<&Run> {
        self.run
            .as_ref()?
            .attack()
            .filter(|r| r.phase != Window::RunEnd)
    }

    /// Authorize the exact same attack as the quote before following its
    /// suspended frames. A new run can suspend a completed one, so stop at
    /// the first real attack rather than the bottom of the stack.
    pub(crate) fn active_run_mut(&mut self) -> Option<&mut Run> {
        self.run
            .as_mut()?
            .attack_mut()
            .filter(|r| r.phase != Window::RunEnd)
    }
}

/// Construct a genuinely off-run window for isolated lifetime tests.
#[cfg(test)]
pub(crate) fn breach_server(
    g: &mut Game,
    server: trace7_cards::Central,
    skip_root: bool,
) -> Result<()> {
    if g.server(server.id()).is_none() {
        return Ok(());
    }
    interrupt(g, server.id(), skip_root, Relation::Standalone)?;
    g.record_reminder(crate::Occurrence::StandaloneBreach(server));
    breach::begin(g)
}

/// Only the first HQ slot is fixed by the choice. Later slots consult
/// the ordinary pool of unseen cards.
pub(crate) fn breach_hq_first(g: &mut Game, uid: Uid) -> Result<()> {
    interrupt(g, "hq", true, Relation::for_access(g))?;
    current(g)?.breach.first_hq = Some(uid);
    breach::begin(g)
}

/// A single direct access does not breach a server or inherit a run target.
pub(crate) fn access_random_hq(g: &mut Game) -> Result<()> {
    if !g.may_access_central() {
        return Ok(());
    }
    interrupt(g, "hq", true, Relation::for_access(g))?;
    let r = current(g)?;
    r.breach.single_access = true;
    r.breach.total = 1;
    r.breach.remaining = 1;
    breach::access(g, Choice::Central)
}

pub(crate) fn access_root(g: &mut Game, uid: Uid) -> Result<()> {
    if !g
        .servers
        .iter()
        .any(|s| s.root_cards().any(|p| p.uid == uid))
    {
        return Err("Missing root access target");
    }
    access_installed(g, uid)
}

pub(crate) fn access_installed(g: &mut Game, uid: Uid) -> Result<()> {
    if !g.may_access_installation(uid) {
        return Ok(());
    }
    let site = g
        .servers
        .iter()
        .find(|s| s.root.iter().chain(&s.ice).any(|p| p.uid == uid))
        .ok_or("Missing access target")?
        .id
        .clone();
    interrupt(g, &site, false, Relation::for_access(g))?;
    let r = current(g)?;
    r.breach.single_access = true;
    r.breach.total = 1;
    breach::access(g, Choice::Root(uid))
}

/// Open a raw child for isolated caller and save tests. Card instructions
/// must go through BreachRequest so simultaneous breaches are serialized.
#[cfg(test)]
pub(crate) fn additional_breach(g: &mut Game, server: &str) -> Result<()> {
    interrupt(g, server, true, Relation::SameAttack)?;
    breach::begin(g)
}

/// A return address does not imply inheritance. A standalone breach
/// can have a parked run, and a second attack can have a parked caller.
#[derive(Clone, Copy)]
enum Relation {
    Standalone,
    SameAttack,
}

impl Relation {
    fn for_access(g: &Game) -> Self {
        if g.active_run().is_some() {
            Self::SameAttack
        } else {
            Self::Standalone
        }
    }
}

enum Opening {
    Attack {
        position: usize,
        source: Option<Uid>,
        spec: trace7_cards::Run,
        credits: i16,
    },
    Interruption(Interrupted),
}

fn interrupt(g: &mut Game, server: &str, skip_root: bool, relation: Relation) -> Result<()> {
    let interrupted = Interrupted {
        phase: g.phase,
        side: g.side,
        passed: g.passed,
        pending: g.boundary(),
        access_scope: g.queue.suspend(),
        during_run: matches!(relation, Relation::SameAttack) && g.run.is_some(),
        skip_root,
    };
    open_window(g, server, Opening::Interruption(interrupted))
}

fn open_window(g: &mut Game, server: &str, opening: Opening) -> Result<()> {
    let (owner, interrupted, position, source, spec, credits) = match opening {
        Opening::Attack {
            position,
            source,
            spec,
            credits,
        } => {
            let owner = g.open_attack()?;
            g.this_turn.ran.push(server.to_owned());
            (owner, None, position, source, spec, credits)
        }
        Opening::Interruption(resume) => (
            g.open_interruption()?,
            Some(resume),
            0,
            None,
            trace7_cards::Run::ANY,
            0,
        ),
    };
    g.phase = Phase::Run;
    g.side = Side::Runner;
    g.passed = false;
    let suspended = g.run.take().map(Box::new);
    let effects = (!Interrupted::borrows(interrupted, suspended.as_deref())).then(|| RunEffects {
        no_jack_out: spec.no_jack_out,
        ice_rezzes_left: spec.ice_rez_limit,
        archived_copies: source
            .and_then(|uid| g.piece(uid))
            .and_then(|p| definition(p.id))
            .filter(|d| {
                d.modifiers
                    .contains(&trace7_cards::Modifier::RememberArchivedCopies)
            })
            .map(|_| Vec::new()),
        ..RunEffects::default()
    });
    g.run = Some(Run {
        owner,
        started: None,
        suspended,
        interrupted,
        forced: Vec::new(),
        external: Vec::new(),
        copied_rule: None,
        server: server.to_owned(),
        source,
        position,
        spec,
        phase: Window::Initiation,
        credits,
        replacement_ice: None,
        successful: false,
        rezzed_on_approach: Vec::new(),
        focus: None,
        prevented_stop: false,
        passed_tag: false,
        passed_removal: false,
        passed_setup: false,
        legacy_encounter_base: 0,
        retry_ice: None,
        prepaid_bypass: None,
        restore_ice: None,
        manual: true,
        moving: None,
        in_priority: false,
        redirecting: None,
        toll: None,
        early: None,
        approach_pass: None,
        trash: None,
        install_source: trace7_cards::ice::InstallFrom::Hq,
        installing: None,
        breaking: None,
        active: Frame::new(effects),
        breach: BreachState::default(),
        approached_servers: Vec::new(),
        stealth: 0,
        passed: 0,
        approached_ice: false,
        reached_by_breach: false,
        choices: Vec::new(),
        toll_resume: None,
        corp_end: Vec::new(),
        claimed_pass: false,
        bypass_once: None,
        first_unrezzed: None,
    });
    Ok(())
}

/// Consume the window and restore its exact caller once. Completed
/// attacks return to run-end work or the action cycle. Accesses and
/// firings restore the priority and pass that their instruction saved.
fn return_window(g: &mut Game) -> Result<()> {
    g.end_pump_run();
    let finished = g.run.take().ok_or("Missing run window")?;
    g.run = finished.suspended.map(|r| *r);
    match finished.interrupted {
        Some(resume) => {
            g.phase = resume.phase;
            g.side = resume.side;
            g.passed = resume.passed;
        }
        None if g.run.is_none() => g.after_action()?,
        None => g.side = Side::Runner,
    }
    Ok(())
}

pub(crate) fn enter(
    g: &mut Game,
    server: &str,
    position: usize,
    source: Option<Uid>,
    spec: trace7_cards::Run,
) -> Result<()> {
    if g.server(server)
        .is_some_and(|site| fees::prohibition(g, site).is_some())
    {
        return Err("Invalid run target");
    }
    if let Some(owner) = g.server(server).and_then(|site| fees::score_toll(g, site)) {
        return crate::runner::ask(
            g,
            crate::runner::Pending::ScoreToll {
                owner,
                source,
                spec,
                server: server.into(),
            },
        );
    }
    begin(g, server, position, source, spec)
}

fn event_bank(g: &Game, source: Option<Uid>, budget: i16) -> Option<Uid> {
    source.filter(|&uid| budget > 0 && g.runner.resolving.iter().any(|p| p.uid == uid))
}

pub(crate) fn begin(
    g: &mut Game,
    server: &str,
    position: usize,
    source: Option<Uid>,
    spec: trace7_cards::Run,
) -> Result<()> {
    if source.is_none() {
        g.runner_state.this_turn.basic_run = true;
    }
    let bad_publicity = g.effective_bad_pub();
    let mut credits = i16::from(bad_publicity);
    let bank = event_bank(g, source, spec.credits);
    if spec.credits > 0 && bank.is_none() {
        credits = credits
            .checked_add(spec.credits)
            .ok_or("Run credit limit")?;
    }
    let retry = g.run.as_ref().and_then(|prior| {
        prior
            .continuation(source, spec.target)
            .filter(|next| next.bypass_last)?;
        prior.run_effects().last_encountered
    });
    open_window(
        g,
        server,
        Opening::Attack {
            position,
            source,
            spec,
            credits,
        },
    )?;
    let window = current(g)?;
    window.retry_ice = retry;
    if let trace7_cards::Access::EachBreach(count) = window.spec.extra_access {
        window.grant_each_breach(server, count)?;
        window.spec.extra_access = trace7_cards::Access::None;
    }
    if let Some((uid, n)) = g.runner_state.next_ice_tax.take()
        && source == Some(uid)
    {
        current(g)?.first_unrezzed = Some((None, n));
    }
    if let Some((event, uid, amount)) = g.runner_state.turn_effects.next_boost.take()
        && source == Some(event)
        && g.boost_targets(true).any(|p| p.uid == uid)
    {
        g.grant_event_strength(&[uid], amount)?;
    }
    let started = g.record_run_event(crate::Occurrence::RunStarted {
        server: server.to_owned(),
        bad_publicity,
    });
    current(g)?.started = started;
    if let Some(uid) = bank {
        g.fund_run_event(uid, spec.credits, started)?;
    }
    g.resolved_by(started);
    g.during_event(started, start_reactions)
}

/// Run-start observers can install or remove protecting ice before
/// initiation priority opens. Later paid abilities no longer shift the runner.
pub(crate) fn set_initial_position(g: &mut Game) {
    let Some(r) = g.run.as_ref().filter(|r| r.phase == Window::Initiation) else {
        return;
    };
    let depth = g.server(&r.server).map_or(0, |site| site.ice.len());
    if let Some(r) = &mut g.run {
        r.position = depth;
    }
}

fn start_reactions(g: &mut Game) -> Result<()> {
    let start = g.boundary();
    crate::heist::systems::run_start(g)?;
    // The active player resolves their run-start effects before the
    // defender. Queue the defender first so a Runner choice can suspend.
    let first = g.this_turn.ran.len() == 1;
    let attacked = &g.run.as_ref().ok_or("Missing run")?.server;
    let first_archives = attacked == "archives"
        && g.this_turn
            .ran
            .servers()
            .iter()
            .filter(|s| *s == "archives")
            .count()
            == 1;
    let mut pending = Vec::new();
    for site in &g.servers {
        for card in site.root.iter().chain(&site.ice).filter(|p| p.rezzed) {
            if &site.id == attacked && g.matches_trigger(card, Event::RunStarted) {
                pending.push(CorpInstruction::new(card.uid, Event::RunStarted));
            } else if first_archives && g.matches_trigger(card, Event::FirstArchivesRun) {
                pending.push(CorpInstruction::new(card.uid, Event::FirstArchivesRun));
            } else if first && g.matches_trigger(card, Event::FirstRunStarted) {
                pending.push(CorpInstruction::new(card.uid, Event::FirstRunStarted));
            }
        }
    }
    if first {
        for card in g.corp_agenda_text() {
            if g.matches_trigger(card, Event::FirstRunStarted) {
                pending.push(CorpInstruction::new(card.uid, Event::FirstRunStarted));
            }
        }
    }
    pending.extend(
        g.corp_agenda_text()
            .chain(g.lockdown())
            .filter(|p| g.matches_trigger(p, Event::RunStarted))
            .map(|p| CorpInstruction::new(p.uid, Event::RunStarted)),
    );
    g.queue_instructions(Event::RunStarted, None, pending);
    crate::runner::run_start(g)?;
    if start.advanced(g) {
        start.defer(g, crate::effects::Task::SetRunPosition);
    }
    Ok(())
}

pub(crate) fn available(g: &Game) -> i16 {
    crate::pay::ordinary(g)
}

pub use crate::pay::debit as payment;

/// A group of ability queries against one immutable position. The physical
/// rig determines host suppression even when a seat sees a staged removal.
#[derive(Clone, Copy)]
pub(crate) struct Suppression<'a> {
    game: &'a Game,
    rig_hosts: bool,
}

impl<'a> Suppression<'a> {
    pub(crate) fn new(game: &'a Game) -> Self {
        Self {
            game,
            rig_hosts: game.rig.iter().any(|p| p.host.is_some()),
        }
    }

    pub(crate) fn has_hosts(self) -> bool {
        self.rig_hosts
    }

    pub(crate) fn suppressed(self, uid: Uid) -> bool {
        self.game.suppression_for(uid, self.rig_hosts)
    }
}

impl Game {
    /// Rehosting, trashing and undo all change this relationship. Never
    /// persist a copy of the SuppressHost flag on the affected card.
    pub fn silenced_by_host(&self, uid: Uid) -> bool {
        self.host_suppressor(uid).is_some()
    }

    pub fn host_suppressor(&self, uid: Uid) -> Option<&Piece> {
        self.rig.iter().find(|p| {
            p.host == Some(uid)
                && p.faceup
                && self.runner_modifier_active(p, trace7_cards::Modifier::SuppressHost)
                && !self.suppression_for(p.uid, false)
        })
    }

    pub(crate) fn ice_text(&self, p: &Piece) -> Option<trace7_cards::Ice> {
        let ice = definition(p.id)?.ice?;
        Some(if self.silenced_by_host(p.uid) {
            ice.printed_only()
        } else {
            ice
        })
    }

    /// The declaration survives the source leaving play. Removing the target
    /// clears its declaration, even if that same copy is installed again.
    pub fn temporary_suppression(&self, uid: Uid) -> Option<(crate::Source, u32)> {
        self.runner_state
            .temporary_blanks
            .iter()
            .rev()
            .find(|&&(_, target, until, _)| target == uid && self.serial <= until)
            .map(|&(source, _, until, _)| (source, until))
    }

    pub fn suppressed(&self, uid: Uid) -> bool {
        self.suppression_for(uid, true)
    }

    fn suppression_for(&self, uid: Uid, check_hosts: bool) -> bool {
        self.runner_state.muted.contains(&(uid, self.serial))
            || self.temporary_suppression(uid).is_some()
            || (check_hosts && (self.host_blanks_program(uid) || self.silenced_by_host(uid)))
            || self.suppressed_root(uid)
            || self.marked_by(uid, trace7_cards::Modifier::BlankMarked)
    }

    fn host_blanks_program(&self, uid: Uid) -> bool {
        let Some(program) = self.rig.iter().find(|p| p.uid == uid) else {
            return false;
        };
        let Some(host) = program.host else {
            return false;
        };
        self.piece(host).is_some_and(|p| {
            p.rezzed
                && definition(p.id).is_some_and(|d| {
                    d.modifiers
                        .contains(&trace7_cards::Modifier::SuppressHosted)
                })
        }) && !definition(program.id)
            .is_some_and(|d| d.modifiers.contains(&trace7_cards::Modifier::SuppressHost))
            && !self.silenced_by_host(host)
    }

    pub fn has_queued_answer(&self) -> bool {
        self.queued_start().is_some()
            || self.movement_queued(Side::Runner)
            || self.run.as_ref().is_some_and(Run::early_queued)
    }

    /// Only the owner of a queued answer has already committed priority.
    /// Interrupted answers remain visible reminders, not commitments.
    pub fn queued_answer_for(&self, seat: Side) -> bool {
        self.active == seat && self.queued_start().is_some()
            || self.movement_queued(seat)
            || self.approach_answer(seat).is_some_and(|a| !a.interrupted)
    }

    pub(crate) fn marked_by(&self, uid: Uid, modifier: trace7_cards::Modifier) -> bool {
        self.marker(uid, modifier).is_some()
    }

    fn marker(&self, uid: Uid, modifier: trace7_cards::Modifier) -> Option<&Piece> {
        self.rez_marks.iter().find_map(|&(source, target)| {
            if target != uid || self.suppressed_root(source) {
                return None;
            }
            self.piece(source).filter(|p| {
                p.rezzed && definition(p.id).is_some_and(|d| d.modifiers.contains(&modifier))
            })
        })
    }

    fn suppressed_root(&self, uid: Uid) -> bool {
        self.current_suppresses(uid) || self.run_suppresses(uid)
    }

    /// Losing abilities depends on the current root, not the original
    /// server or the cards installed when the run started.
    pub fn run_suppresses(&self, uid: Uid) -> bool {
        self.active_run().is_some_and(|r| {
            r.spec.suppress_root
                && self
                    .server(&r.server)
                    .is_some_and(|s| s.root.iter().any(|p| p.uid == uid))
        })
    }

    pub fn steal_fee(&self, p: &Piece) -> i16 {
        self.steal_taxes(p).fee()
    }

    fn steal_price(&self, base: i16, advancement: i16) -> i16 {
        self.steal_modifiers(advancement)
            .fold(base, |price, (_, tax)| price.saturating_add(tax))
    }

    /// One contributor per active card, even when both its flat and
    /// per-advancement modifiers apply to the accessed agenda.
    fn steal_modifiers(&self, advancement: i16) -> impl Iterator<Item = (&Piece, i16)> {
        self.servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|source| source.rezzed && !self.suppressed(source.uid))
            .chain(&self.corp.scored)
            .chain(self.current(Side::Corp))
            .chain(self.lockdown())
            .chain(crate::runner::active(self))
            .filter_map(move |p| {
                let tax = definition(self.ability_print(p))?
                    .global_steal_fee()
                    .amount(advancement);
                (tax != 0).then_some((p, tax))
            })
    }

    pub fn runner_trash_blocked(&self, p: &Piece) -> bool {
        self.immune_to_trash(p)
            || self.protected_on_access(p).is_some()
            || self.run.as_ref().is_some_and(|r| {
                // A title restriction can apply to a visible or currently
                // accessed card, never to a blind trash of hidden copies.
                r.steal_locked()
                    || ((p.rezzed || p.faceup || self.accessed_card() == Some(p.uid))
                        && r.copy_protections().any(|(id, _)| *id == p.id))
            })
            || self.rezzed_text(p).is_some_and(|d| {
                d.modifiers
                    .contains(&trace7_cards::Modifier::CannotRunnerTrash)
            })
    }

    /// The active run's resolved terms can differ from its printed source.
    pub fn ice_rez_tax(&self, ice: &Piece) -> i16 {
        self.ice_rez_tax_with(ice, |_, _| {}).0
    }

    /// Return adjustments to the ice's cost separately from additional
    /// mandatory payments. Discounts cannot absorb the latter.
    pub(crate) fn ice_rez_tax_with(
        &self,
        ice: &Piece,
        mut contribute: impl FnMut(Option<Uid>, i16),
    ) -> (i16, i32) {
        let attack = self.run.as_ref().and_then(Run::attack);
        let tax = attack.map_or(0, |r| r.spec.rez_tax);
        let extra = attack.map_or(0, |r| {
            r.first_unrezzed
                .filter(|(uid, _)| *uid == Some(ice.uid))
                .map_or(0, |(_, n)| n)
                + if r.spec.add_printed_rez {
                    ice.id.card().cost.unwrap_or(0)
                } else {
                    0
                }
        });
        let temporary = self
            .runner_state
            .turn_effects
            .extra_rez
            .iter()
            .filter(|&&(uid, turn, _)| uid == ice.uid && turn == self.serial)
            .map(|&(_, _, n)| n)
            .sum::<i16>();
        contribute(self.attack_source(), tax + extra);
        contribute(None, temporary);
        let mut additional = i32::from(extra) + i32::from(temporary);
        let adjustment = tax + self.rig_ice_rez_tax(ice, &mut additional, contribute);
        (adjustment, additional)
    }
}

pub fn actions(g: &Game, out: &mut Vec<Action>) {
    use Action::Encounter;
    use Window::*;
    let Some(run) = &g.run else { return };
    if run.phase.paid().is_some() {
        if g.side == Side::Corp {
            g.corp_paid(out);
        } else if run.phase == EncounterIce && !run.displaced() {
            breakers::options(g, run, out);
        } else {
            crate::runner::paid(g, out);
        }
        out.push(Action::Continue);
        return;
    }
    match run.phase {
        // Losing the right to jack out does not skip the movement choice.
        JackOut if run.jack_locked() || !run.can_afford_exit(g) => out.push(Action::Continue),
        JackOut => out.extend([Action::Continue, Encounter(Choice::JackOut)]),
        OtherRoot => routes::other_roots(g, run, out),
        Bypass => routes::bypass_modes(g, run, out),
        LeaveIce | JackOutOrDamage(_) | CorpToll | AccessCost | RootFee { .. } => {
            out.extend([Action::Answer(true), Action::Answer(false)])
        }
        CostCards => toll::options(g, run, out),
        Install | InstallAt | SelectTrash | Pick(_) => targets::options(g, run, out),
        CopyIce(_) | CopyRow => copying::options(g, run, out),
        Break => breakers::rows(g, run, out),
        SelectAccess | Access | GripCost => breach::options(g, run, out),
        // Older saves can have a bid or another decision over the toll.
        // Keep the original terms and order, but only offer payable costs.
        Enter | EncounterToll | IceToll => out.extend(
            run.choices
                .iter()
                .copied()
                .filter(|&choice| encounter::payable(g, choice))
                .map(Encounter),
        ),
        Success | RunEnd | ApproachOrder => {
            out.extend(run.pending.iter().map(|t| Encounter(t.order())))
        }
        _ => out.extend(run.choices.iter().copied().map(Encounter)),
    }
}

pub fn apply(g: &mut Game, a: Action) -> Result<()> {
    apply_with_break(g, a, None)
}

pub(crate) fn apply_with_break(g: &mut Game, a: Action, plan: Option<&mut Batch>) -> Result<()> {
    use Action::Encounter;
    use Window::*;
    // Pumps and granted abilities may be used in an ordinary paid window,
    // including before a run exists. Only an actual run can own priority.
    if let Some(run) = g.run.as_ref()
        && run.phase.paid().is_some()
    {
        current(g)?.in_priority = true;
    }
    if matches!(a, Encounter(Choice::FullBreak { .. })) {
        return batch::full_break(g, &a);
    }
    // Start the actual activation after expanding a full break. A funding
    // response re-enters here with the original activation still in flight.
    if g.funding.is_none() {
        match a {
            Encounter(
                Choice::Granted { uid, .. }
                | Choice::Pump { uid, .. }
                | Choice::Break { uid, .. }
                | Choice::Alternate { uid, .. }
                | Choice::Interface(uid)
                | Choice::PerRow { uid, .. }
                | Choice::KeepSub { uid, .. }
                | Choice::TrashToDraw { uid, .. }
                | Choice::RemoveAccess { uid, .. }
                | Choice::TrashWithStealth { uid, .. }
                | Choice::TrashWithGrip { uid, .. }
                | Choice::FreeTrash(uid)
                | Choice::TrashWithVirus(uid),
            ) => {
                g.record_program_use(uid);
                g.used_hardware(uid)?;
                g.start_card(uid);
            }
            Action::Ability { uid, .. } => g.record_program_use(uid),
            Encounter(Choice::ClickBreak(_) | Choice::CreditBreak(_) | Choice::GripBreak) => {
                let uid = active(g)?.ice.ok_or("Missing ice")?;
                g.start_card(uid);
            }
            Action::Answer(true) | Encounter(Choice::BypassPower | Choice::BypassRemove)
                if active(g)?.phase == Bypass =>
            {
                let uid = active(g)?.focus.ok_or("Missing bypass source")?;
                g.record_program_use(uid);
                g.used_hardware(uid)?;
                g.start_card(uid);
            }
            Encounter(Choice::JackOut) if active(g)?.phase == JackOut => {
                g.start_rule(crate::Rule::Run);
            }
            _ => {}
        }
        if let Some(batch) = plan {
            batch.record_activation(g);
        }
    }
    if crate::pay::reserve(g, &a)? {
        return Ok(());
    }
    if a != Action::Continue
        && let Some(run) = &mut g.run
    {
        run.approach_pass = None;
    }
    if let Encounter(Choice::Granted { uid, from, grant }) = a {
        return granted::activate(g, uid, from, grant);
    }
    if let Encounter(Choice::Pump { uid, cost, amount }) = a {
        return breakers::pump(g, uid, cost, amount);
    }
    let phase = active(g)?.phase;
    if phase.paid().is_some() {
        if a == Action::Continue {
            if g.passed {
                g.passed = false;
                g.side = Side::Runner;
                g.runner_state.damage_window = false;
                return advance(g, phase);
            }
            g.passed = true;
            g.side = g.side.other();
            return Ok(());
        }
        g.passed = false;
        if let Action::Rez { uid, cost } = a {
            return g.begin_rez(uid, cost);
        }
        if g.side == Side::Corp
            && let Action::Ability { uid, index } = a
        {
            return crate::corp_extra::paid(g, uid, index);
        }
        if g.side == Side::Runner
            && let Action::Ability { uid, index } = a
            && crate::runner::is_paid(g, uid, index)
        {
            return crate::runner::resolve_paid(g, uid, index);
        }
    }
    match (phase, a) {
        (Redirect | AccessCost | Bypass | OtherRoot, a) => routes::apply(g, a),
        (CopyIce(_) | CopyRow, a) => copying::apply(g, a),
        (JackOut, Action::Continue) => {
            let run = current(g)?;
            run.ice = None;
            run.bypassed = None;
            run.full_break = Default::default();
            run.replacement_ice = None;
            run.subs.clear();
            run.position = run.position.saturating_sub(1);
            run.open(if run.position > 0 {
                Inward
            } else {
                ApproachServer
            });
            Ok(())
        }
        (JackOut, Encounter(Choice::JackOut)) => jack_out(g),
        (ApproachCost | ApproachOrder | CorpToll | CostCards, a) => toll::apply(g, a),
        (RootFee { uid, price }, Action::Answer(yes)) => breach::pay_access(g, uid, price, yes),
        (SelectAccess | Access, Encounter(choice)) => breach::apply(g, choice),
        (GripCost, Action::Select(uid)) => breach::select(g, uid),
        (Success | RunEnd, Encounter(choice @ (Choice::Order(_) | Choice::OrderPart(..)))) => {
            resolve(g, choice)
        }
        (EncounterIce | Break, a) => breakers::apply(g, a),
        (TrashProgram | SelectTrash | InwardInstall | Pick(_) | Install | InstallAt, a) => {
            targets::apply(g, a)
        }
        (_, a) => encounter::apply(g, a),
    }
}

impl Run {
    /// Movement changes the same board for every suspended access and run,
    /// even when the current window does not borrow its parent's attack.
    pub(crate) fn including_suspended(&mut self, mut update: impl FnMut(&mut Run)) {
        let mut run = self;
        loop {
            update(run);
            let Some(parent) = run.suspended.as_deref_mut() else {
                break;
            };
            run = parent;
        }
    }

    /// An ice leaving inward of the Runner shifts their position immediately,
    /// before any reaction can inspect the server or install another ice.
    /// Movement consumes the current slot even if its ice has left play.
    pub(crate) fn ice_removed_at(&mut self, server: &str, index: usize) {
        self.including_suspended(|r| {
            if r.server == server && index < r.position.saturating_sub(1) {
                r.position -= 1;
            }
        });
    }

    pub(crate) fn ice_inserted_at(&mut self, server: &str, index: usize) {
        self.including_suspended(|r| {
            if r.server == server && index < r.position {
                r.position += 1;
            }
        });
    }
}

/// The Runner can leave the run before Corp approach reactions resolve.
pub(crate) fn approach_corp(g: &mut Game, ice: Uid) -> Result<()> {
    if g.run
        .as_ref()
        .is_some_and(|r| r.phase == Window::ApproachIce && r.ice == Some(ice))
    {
        toll::approach_ice(g)?;
    }
    Ok(())
}

fn advance(g: &mut Game, phase: Window) -> Result<()> {
    use Window::*;
    // A redirect during priority waits for both passes. Close priority
    // before running arrival reactions: they can redirect in turn while
    // the old phase is still visible to a pending choice.
    let r = current(g)?;
    let redirected = r.redirected_window();
    r.in_priority = false;
    if redirected {
        // Leave the old ice and phase available for encounter-end reactions.
        // The common resume path will continue at the new destination.
        return Ok(());
    }
    // CR 4.6.8e. The two passes close the window, not a movement
    // instruction, approach or jack-out against a nonexistent server.
    let r = active(g)?;
    if !r.is_interruption() && g.server(&r.server).is_none() {
        return finish(g);
    }
    match phase {
        Initiation | Inward => {
            let r = active(g)?;
            let uid = r
                .position
                .checked_sub(1)
                .and_then(|i| g.server(&r.server)?.ice.get(i))
                .map(|p| p.uid);
            let r = current(g)?;
            r.ice = uid;
            r.approached_ice |= uid.is_some();
            r.open(if uid.is_some() { ApproachIce } else { Movement });
            if let Some(ice) = uid {
                if let Some(objective) = &mut g.objective {
                    objective.approach += 1;
                }
                if let Some((None, n)) = active(g)?.first_unrezzed
                    && g.piece(ice).is_some_and(|p| !p.rezzed)
                {
                    current(g)?.first_unrezzed = Some((Some(ice), n));
                }
                if let Some(event) = toll::runner_approach(g, ice) {
                    g.queue.push(crate::effects::Task::ApproachCorp(ice));
                    crate::runner::notify_on(g, event, Some(ice))?;
                } else {
                    toll::approach_ice(g)?;
                }
            } else if active(g)?.position == 0 {
                g.trigger_attacked_roots(Event::PassedAllIceHere)?;
            }
        }
        ApproachIce => {
            // Passing priority ends the last paid ability (often the rez).
            // A forced encounter instead keeps its initiating effect.
            g.start_rule(crate::Rule::Run);
            encounter::enter(g)?;
        }
        // An empty position consumes no encounter and passes no ice. The
        // movement choice will still step inward from the original slot.
        DisplacedApproach => encounter::movement(g, None)?,
        Displaced if active(g)?.active_replacement().is_some() => {
            current(g)?.open(LeaveEncounter);
        }
        EncounterIce | Displaced => current(g)?.open(Fire),
        Movement => {
            let r = current(g)?;
            let movement = r.moving.take();
            r.open(JackOut);
            if let Some(MovementChoice::Queued { choice }) = movement {
                // An early answer cannot override a newly unaffordable exit.
                let answer = choice.action();
                let mut legal = Vec::new();
                actions(g, &mut legal);
                if legal.contains(&answer) {
                    g.queue.answer_committed = true;
                    return apply(g, answer);
                }
            }
        }
        ApproachServer => routes::approach(g)?,
        _ => return Err("Not a paid window"),
    }
    Ok(())
}

impl Run {
    pub fn subroutine_end_prevention(&self) -> Option<(crate::Source, Uid)> {
        Some((self.no_end?, self.ice?))
    }

    pub fn subroutine_end_prevented(&self) -> bool {
        self.subroutine_end_prevention().is_some()
    }

    pub fn row_end_prevented(&self, slot: Option<usize>) -> bool {
        match slot.and_then(|i| self.subs.get(i)) {
            Some(row) if row.broken || row.fired => row.no_end,
            _ => self.subroutine_end_prevented(),
        }
    }
}

impl Game {
    pub(crate) fn attacked_root_size(&self) -> usize {
        self.run
            .as_ref()
            .and_then(Run::attack)
            .and_then(|r| self.server(&r.server))
            .map_or(0, |site| site.root_cards().count())
    }
}

/// A Corp attempt creates a single simultaneous interruption window. Capture
/// first-attempt reactions before consuming that opportunity, even when a
/// different instruction prevents the stop. Jacking out bypasses this path.
pub(crate) fn end_from_card(g: &mut Game, source: Uid) -> Result<()> {
    use crate::runner::{self, Trigger};
    let r = active(g)?;
    if r.ice == Some(source) && r.phase == Window::Fire && r.subroutine_end_prevented() {
        return Ok(());
    }
    // Off-run instructions may end a forced encounter, but no actual run
    // is ending and there is no run stop to prevent.
    if g.active_run().is_none()
        || g.piece(source)
            .is_some_and(|p| p.id.card().side == Side::Runner)
    {
        return finish_by(g, source);
    }
    let mut pending: Vec<_> = runner::active(g)
        .filter_map(|p| Trigger::new(g, p, Event::WouldEndRun, None))
        .collect();
    if let Some(p) = r.effect_owner().instruction_source(g)
        && !pending.iter().any(|e| e.source == p.uid)
    {
        pending.extend(Trigger::new(g, p, Event::WouldEndRun, None));
    }
    current(g)?.run_effects_mut().stopped_once = true;
    if pending.is_empty() {
        return finish_by(g, source);
    }
    let stop = crate::prevention::interrupt::Stop::new(g, source);
    g.queue.push(crate::effects::Task::ForcedStop(stop));
    runner::queue_observers(g, pending)
}

fn lock_access(g: &mut Game, source: Uid) -> Result<()> {
    let print = g.piece(source).map(|p| p.id);
    let run = current(g)?.run_effects_mut();
    run.locked = true;
    run.lock_source = print;
    Ok(())
}

pub fn effect(g: &mut Game, source: Uid, instruction: Effect) -> Result<()> {
    use Choice::*;
    if let Some(offer) = instruction.approach_offer() {
        return toll::offer(g, source, offer);
    }
    match instruction {
        Effect::LockAccess => lock_access(g, source)?,
        Effect::AccessOnlySource => current(g)?.breach.access_only.push(source),
        Effect::SkipAccessSource => current(g)?
            .breach
            .visited
            .push((source, breach::Area::Skipped)),
        Effect::StrengthenAttackedServer(n) => {
            let server = active(g)?.effect_owner().server.clone();
            let run = current(g)?.run_effects_mut();
            if let Some((_, bonus)) = run.server_strength.iter_mut().find(|(id, _)| *id == server) {
                *bonus += n;
            } else {
                run.server_strength.push((server, n));
            }
        }
        Effect::IcePick(pick) => targets::pick(g, source, pick)?,
        Effect::IceTrash(rule) => targets::trash(g, source, rule)?,
        Effect::SpendOr { clicks, penalty } => encounter::offer_clicks(g, source, clicks, penalty)?,
        Effect::Bypass => routes::pass_bypassed(g, source)?,
        Effect::ZeroEncounterStrength => {
            // The intrinsic value remains zero as variable printed strength
            // changes. Snapshot only the existing temporary adjustments.
            let uid = active(g)?.ice.ok_or("Missing encountered ice")?;
            let mut temporary = 0i16;
            let ice = g.piece(uid).ok_or("Missing encountered ice")?;
            strength::with_sources(g, ice, |kind, amount| {
                if matches!(kind, strength::Source::Run | strength::Source::Turn) {
                    temporary = temporary.saturating_add(amount);
                }
            });
            let run = current(g)?;
            run.zero_intrinsic = true;
            run.weakened = temporary;
        }
        Effect::BypassEncounter => {
            if let Some(ice) = active(g)?.ice
                && routes::can_bypass(g, ice)
            {
                bypass_encounter(g, ice, None)?;
            }
        }
        Effect::PreventJackUntilEncounter => {
            current(g)?.run_effects_mut().jack_until_encounter = true
        }
        Effect::PreventNextBreak => current(g)?.break_history_mut().block_next = true,
        Effect::PreventJackOut => current(g)?.run_effects_mut().no_jack_out = true,
        Effect::PreventInstall => current(g)?.run_effects_mut().no_install = true,
        Effect::ReduceBreach(n) => current(g)?.run_effects_mut().access_penalty += usize::from(n),
        Effect::AtRunSuccess => delayed::at_success(g, source)?,
        Effect::OnNextEncounter { strength } => delayed::mark_next(g, source, strength)?,

        Effect::RunAssetTrashTax(n) => {
            if let Some(run) = g.active_run_mut() {
                run.run_effects_mut().asset_trash_tax += n;
            }
        }
        Effect::LoseClicksOrEnd(n) => {
            if g.runner.clicks < n {
                return end_from_card(g, source);
            }
            g.lose_clicks(Side::Runner, n)?;
        }
        Effect::LimitRunAccess(n) => {
            let run = current(g)?.run_effects_mut();
            let count = usize::from(n);
            run.access_limit = Some(run.access_limit.map_or(count, |limit| limit.min(count)));
        }
        Effect::PreventRunSpending => {
            if let Some(run) = g.active_run_mut() {
                run.prevent_spending();
            }
        }
        Effect::PayOr { credits, penalty } => {
            encounter::offer_payment(g, source, credits, penalty)?;
        }
        Effect::PayIfAbleOrEndRun(cost) => {
            if crate::pay::ordinary(g) < cost {
                return end_from_card(g, source);
            }
            crate::pay::mandatory(g, cost)?;
        }
        Effect::EndUnlessTagged(_) if g.cannot_pay_tag() => return end_from_card(g, source),
        Effect::TakeTagOrEnd(n) => current(g)?.ask(Window::Enter, source, [EndRun, AcceptTag(n)]),
        Effect::EndUnlessTagged(n) => current(g)?.ask(Window::Enter, source, [EndRun, TakeTags(n)]),
        _ => return Err("Invalid run instruction"),
    }
    Ok(())
}

pub(crate) fn begin_breach(g: &mut Game) -> Result<()> {
    if let Some(run) = &g.run
        && run.phase == Window::Success
    {
        if run.run_effects().prevent_breach || g.server(&run.server).is_none() {
            return finish(g);
        }
        if !replacement::offer(g)? {
            return breach::begin(g);
        }
    }
    Ok(())
}

/// Called after the shared effect queue has drained. In particular, a steal
/// can open a Corp question before the Runner chooses their next access.
pub fn resume(g: &mut Game) -> Result<bool> {
    use Window::*;
    if active(g)?.phase == Fire {
        cascade::resume(g);
        current(g)?.copied_rule = None;
        // A copied instruction can redirect the run from a paid ability.
        // Restore its actual window before deciding whether priority is over.
        if forced::resume_external(g)? {
            return Ok(true);
        }
    }
    if active(g)?.traversal_redirect().is_some() && active(g)?.phase != RunEnd {
        if active(g)?.redirected_window() {
            automation::pin(g)?;
            return Ok(false);
        }
        cascade::finish_run(g, false);
        current(g)?.external.clear();
        reroute::continue_outside(g)?;
        return Ok(true);
    }
    automation::pin(g)?;
    if matches!(active(g)?.phase, EncounterIce | Fire) {
        encounter::refresh_rows(g)?;
    }
    // CR 6.5.7. Only check after the encounter instructions have settled
    // and the current rows have been refreshed. An ice can enter the paid
    // window with no rows, or lose its last unbroken row during the window.
    if active(g)?.phase == EncounterIce && crate::resource::full_break(g, None)? {
        return Ok(true);
    }
    let r = active(g)?;
    // A vanished server ends the run after any open paid window closes.
    if !matches!(r.phase, Success | RunEnd)
        && g.server(&r.server).is_none()
        && !(r.in_priority && r.phase.paid().is_some() && !r.is_interruption())
        && !r.leaving_scored_ice(g)
    {
        finish(g)?;
        return Ok(true);
    }
    if matches!(r.phase, Success | RunEnd) {
        events::reconcile_pending(g)?;
        if let Some(choice) = events::scheduled(g) {
            resolve(g, choice)?;
            return Ok(true);
        }
    }
    let r = active(g)?;
    match r.phase {
        ApproachIce if r.ice.is_none_or(|uid| !g.installed().any(|p| p.uid == uid)) => {
            current(g)?.open(DisplacedApproach);
        }
        EncounterIce if !r.ice.and_then(|id| g.piece(id)).is_some_and(|p| p.rezzed) => {
            current(g)?.open(Displaced);
        }
        Fire => encounter::fire(g)?,
        LeaveEncounter => encounter::leave(g)?,
        Success | RunEnd if r.pending.len() > 1 => return Ok(false),
        Success | RunEnd if !r.pending.is_empty() => resolve(g, r.pending[0].order())?,
        Success if g.server(&r.server).is_none() => finish(g)?,
        Success if !r.successful => begin_breach(g)?,
        Success => {
            // Corp triggers follow the Runner's success group and precede access.
            let mut pending = Vec::new();
            if g.matches_trigger(&g.corp.identity, Event::SuccessfulRun) {
                pending.push(CorpInstruction::new(
                    g.corp.identity.uid,
                    Event::SuccessfulRun,
                ));
            } else if central(&r.server)
                && g.matches_trigger(&g.corp.identity, Event::SuccessfulCentral)
            {
                pending.push(CorpInstruction::new(
                    g.corp.identity.uid,
                    Event::SuccessfulCentral,
                ));
            }
            if g.this_turn.successful.len() == 1
                && g.matches_trigger(&g.corp.identity, Event::FirstSuccessfulRun)
            {
                pending.push(CorpInstruction::new(
                    g.corp.identity.uid,
                    Event::FirstSuccessfulRun,
                ));
            }
            for site in &g.servers {
                let local = site.id == r.server;
                let event = if local {
                    Event::SuccessfulRun
                } else {
                    Event::SuccessfulRunElsewhere
                };
                for p in &site.root {
                    if !(p.rezzed || p.faceup && p.id.card().kind == Kind::Agenda) {
                        continue;
                    }
                    let matched = if g.matches_trigger(p, event) {
                        event
                    } else if r.server == "hq" && g.matches_trigger(p, Event::SuccessfulHq) {
                        Event::SuccessfulHq
                    } else if central(&r.server) && g.matches_trigger(p, Event::SuccessfulCentral) {
                        Event::SuccessfulCentral
                    } else {
                        continue;
                    };
                    pending.push(CorpInstruction::new(p.uid, matched));
                }
            }
            if r.server == "hq"
                && g.this_turn
                    .successful
                    .servers()
                    .iter()
                    .filter(|s| s.as_str() == "hq")
                    .count()
                    == 1
            {
                for p in g.corp_agenda_text() {
                    if g.matches_trigger(p, Event::FirstHqSuccess) {
                        pending.push(CorpInstruction::new(p.uid, Event::FirstHqSuccess));
                    }
                }
            }
            pending.extend(
                g.corp
                    .scored
                    .iter()
                    .chain(g.lockdown())
                    .filter(|p| g.matches_trigger(p, Event::SuccessfulRun))
                    .map(|p| CorpInstruction::new(p.uid, Event::SuccessfulRun)),
            );
            if let Some(p) = g.current(Side::Corp) {
                if g.matches_trigger(p, Event::SuccessfulRun) {
                    pending.push(CorpInstruction::new(p.uid, Event::SuccessfulRun));
                } else if g.this_turn.successful.len() == 1
                    && g.matches_trigger(p, Event::FirstSuccessfulRun)
                {
                    pending.push(CorpInstruction::new(p.uid, Event::FirstSuccessfulRun));
                }
            }
            pending.extend(current(g)?.run_effects_mut().on_success.take());
            let success = current(g)?.trigger_parent.take();
            g.queue.push(crate::effects::Task::begin_breach(g)?);
            g.during_event(success, |g| {
                g.queue_instructions(Event::SuccessfulRun, None, pending)
            });
        }
        Breach => breach::next(g)?,
        RunEnd if !r.corp_end.is_empty() => {
            let pending = std::mem::take(&mut current(g)?.corp_end);
            events::replace_pending(g, pending)?;
            g.side = Side::Corp;
        }
        RunEnd if !r.run_effects().leased.is_empty() => targets::release_inward(g)?,
        RunEnd => {
            g.runner_state.this_turn.last_passed = active(g)?
                .run_effects()
                .passed_ice
                .iter()
                .filter_map(|&reference| {
                    let uid = reference.uid()?;
                    g.installed().any(|p| p.uid == uid).then_some(uid)
                })
                .collect();
            return_window(g)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}
