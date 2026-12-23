//! A run is a sequence of paid windows separated by rule instructions.
//! Persist the active instruction and its inputs, never a previously computed
//! menu. Other effects may move cards while an instruction is suspended.

use crate::{Action, Game, Kind, Phase, Piece, Result, Side, Uid, definition};
use serde::{Deserialize, Serialize};
use trace7_cards::{Effect, Event, effects};

mod visits;
pub use visits::Visits;
mod batch;
mod delayed;
mod forced;
pub(crate) use forced::{encounter_copy, encounter_ice, fire_captured, fire_external};
pub(crate) mod alternatives;
pub(crate) mod at_pass;
mod copying;
pub(crate) use batch::Batch;
pub(crate) mod archive_host;
mod archives;
mod breach;
pub use archives::{ArchiveOffer, ArchiveTool};
pub(crate) mod replacement;
pub(crate) use breach::aside;
pub(crate) use breach::trash_after_payment;
pub(crate) use breach::{hq_candidates, select_hq};
mod breakers;
pub(crate) use breakers::report_break;
pub mod interface;
pub(crate) use breakers::apply_boost as boost;

/// Stable public menu order, shared with the card-pool manifest (v5+).
pub(crate) const ICE_TYPES: &[&str] = &[
    "barrier",
    "code gate",
    "sentry",
    "bioroid",
    "ap",
    "destroyer",
    "observer",
    "harmonic",
    "mythic",
    "trap",
    "tracer",
    "advertisement",
    "ambush",
    "deep net",
    "deflector",
    "expendable",
    "grail",
    "liability",
    "morph",
    "next",
    "psi",
];

fn bypass_encounter(g: &mut Game, target: Uid) -> Result<()> {
    let run = current(g)?;
    run.bypassed = Some(target);
    run.open(Window::Displaced);
    delayed::end_encounter(g)?;
    crate::runner::bypassed(g)
}

impl Game {
    /// Reconstruct the same public choices for every versioned game, including replays.
    pub(crate) fn secondary_subtypes(&self) -> Vec<&'static str> {
        let Ok(pool) =
            trace7_catalog::Scope::solo(self.pool_version, &self.formats[0], &self.formats[1])
        else {
            return Vec::new();
        };
        pool.subtypes()
            .iter()
            .copied()
            .filter(|name| !matches!(*name, "barrier" | "sentry" | "code gate"))
            .collect()
    }

    pub fn ice_has_type(&self, ice: &Piece, subtype: &str) -> bool {
        let mut printed = ice.id.card().has_subtype(subtype)
            || (ice.rezzed
                && self.ice_types.iter().any(|&(source, mask)| {
                    source == ice.uid
                        && trace7_cards::ice::declared_types(mask).any(|kind| kind == subtype)
                }));
        if ice.rezzed
            && let Some(d) = definition(ice.id)
        {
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
            || (matches!(subtype,"barrier"|"sentry"|"code gate") && self.runner_state.primary_types.contains(&ice.uid))
            || self.runner_state.painted.iter().any(|(uid,class)|*uid==ice.uid&&class.subtype()==Some(subtype))
            || self.rig.iter().chain(&self.hosted).any(|p| {
                p.faceup && p.host == Some(ice.uid) && definition(p.id).is_some_and(|d| {
                    d.modifiers.iter().any(|m| matches!(m,
                        trace7_cards::Modifier::HostGrantsSubtype(class) if class.subtype()==Some(subtype)
                    ))
                })
            })
            || self.run.as_ref().is_some_and(|run| {
                run.run_types.iter().any(|(uid, name)| ice.uid == *uid && name == subtype)
                || run.added_types.iter().any(|&(_, uid, index)| {
                    ice.uid == uid && ICE_TYPES.get(usize::from(index)).copied() == Some(subtype)
                })
            })
    }
}

mod encounter;
pub(crate) use encounter::Assignment;
mod events;
pub(crate) mod fees;
pub(crate) mod granted;
mod grants;
pub use granted::Grant;
pub(crate) use grants::grant;
mod limits;
mod preview;
pub use limits::BreakLimits;
pub(crate) mod reroute;
pub(crate) use reroute::{reapproach, redirect_encounter, redirect_outside};
mod routes;
pub(crate) use routes::can_bypass;
mod strength;
mod targets;
pub(crate) use targets::{install as install_ice, lease_inward};
#[cfg(test)]
mod tests;
mod toll;
pub use breach::{StealQuote, access_visible, finish_access};
pub(crate) use breach::{complete_steal, pay_printed};
pub(crate) use breach::{needs_access_credits, viewed_access};
pub(crate) use breakers::{BreakPlan, break_plan, resume_virus_ability, select, tool_plan};
pub use breakers::{breaker, pump_options};
pub(crate) use encounter::after_damage;
pub(crate) use encounter::fire_printed;
pub use encounter::live_subroutines;
pub(crate) use events::finish;
use events::{resolve, success};
pub(crate) use routes::bypass_price;
pub use routes::{extra_access, passed_count, remaining, stealth_cost};
pub(super) use routes::{may_steal, root_at_risk};
pub(crate) use strength::Context as IceContext;
pub use strength::strength;
pub(crate) use strength::{Source as StrengthSource, with_sources};
pub use toll::early;
pub(crate) use toll::{advanced_toll, approach_offers};
pub(crate) use toll::{ice_preview, next as continue_approach};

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
    AdditionalAccess,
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
    RootFee { uid: Uid, price: i16 },
}

impl Window {
    pub fn decision(self) -> &'static str {
        match self {
            Self::Access => "access",
            Self::JackOut => "movement",
            Self::Displaced => "encounter-ice",
            w if w.paid().is_some() => w.name(),
            _ => "choice",
        }
    }

    pub fn paid(self) -> Option<&'static str> {
        use Window::*;
        Some(match self {
            Initiation => "initiation",
            ApproachIce => "approach-ice",
            EncounterIce | Displaced => "encounter-ice",
            Movement => "movement",
            Inward => "inward",
            ApproachServer => "approach-server",
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        use Window::*;
        match self {
            Initiation => "initiation",
            ApproachIce => "approach-ice",
            Movement | JackOut | Inward | Displaced => "movement",
            Redirect | ApproachServer | ApproachOrder | ApproachCost | CorpToll | CostCards => {
                "approach-server"
            }
            Success | AccessCost => "success",
            Breach
            | SelectAccess
            | Access
            | GripCost
            | RootFee { .. }
            | AdditionalAccess
            | OtherRoot => "breach",
            RunEnd => "run-end",
            _ => "encounter-ice",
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
        count: u8,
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
        count: u8,
        cost: i16,
    },
    BypassPower,
    BypassRemove,
    BypassDecline,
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
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Sub {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement: Option<crate::PrintId>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub granted: bool,
    pub broken: bool,
    pub fired: bool,
    pub by: Option<Uid>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Trigger {
    uid: Uid,
    event: RunEvent,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
enum RunEvent {
    Emit(Event),
    Source,
    Trash,
    Income(i16),
    BuyAccess(i16),
    FollowUp,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Run {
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
    #[serde(default, skip_serializing_if = "crate::is_default")]
    encounter_index: u16,
    /// Keyed by encounter, not ice. Nested encounters restore the outer
    /// protection but revisiting the same physical ice does not.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    no_end: Vec<u16>,
    pub server: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) breach_target: Option<trace7_cards::Central>,
    pub source: Option<Uid>,
    pub position: usize,
    pub phase: Window,
    pub credits: i16,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) breaker_tax: i16,
    // Retain the physical source through forfeiture and subsequent activations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) grip_fee: Option<(Uid, u8)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) stack_exit: Vec<Uid>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) click_lost: u8,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) derezzed_ice: bool,
    pub ice: Option<Uid>,
    pub successful: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) prevent_success: bool,
    /// Capture at breach. Moving or trashing the source during an access
    /// cannot expand this breach, and only the physical source is exempt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) one_other: Option<(Uid, crate::PrintId)>,
    pub subs: Vec<Sub>,
    pub access: Option<Uid>,
    pub index: usize,
    /// Accessing an upgrade in the root does not count as seeing a card
    /// from the deck. This survives multiple breaches on the same run.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) rd_accessed: usize,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) hq_accessed: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) rezzed_on_approach: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) trash_next_access: Option<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) predictions: Vec<(Uid, i16)>,
    pub total: usize,
    /// Successful psi effects change who selects each hidden HQ access.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) hq_selector: Option<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    first_hq: Option<Uid>,
    pub seen_hq: Vec<Uid>,
    pub stolen: bool,
    pub focus: Option<Uid>,
    pub locked: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) prevent_steal: bool,
    pub(crate) no_jack_out: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) no_install: bool,
    jack_until_encounter: bool,
    pub(crate) no_spend: bool,
    pub ice_strength: Vec<(Uid, i16)>,
    /// Public source handle and print at resolution, current target and strength.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) ice_boosts: Vec<(String, crate::PrintId, Uid, i16)>,
    pub card_types: Vec<(Uid, Kind)>,
    #[serde(default)]
    pub passed_tag: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub passed_removal: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub encounters: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_encountered: Option<Uid>,
    /// A removed ice may still have just finished an advanced encounter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) advanced_before_removal: Option<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) assigned: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) ice_rezzes_left: Option<u8>,
    /// An attempted tag, even when the first tag was avoided entirely.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) tag_attempted: bool,
    #[serde(default)]
    manual: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    moving: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    redirecting: Option<reroute::Arrival>,
    toll: Option<toll::Payment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    early: Option<(Uid, toll::Answer)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) approach_pass: Option<Box<crate::priority::IcePass>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    grip: Option<breach::Payment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) trash: Option<trace7_cards::ice::Trash>,
    trash_limit_reached: bool,
    pub(crate) install_source: trace7_cards::ice::InstallFrom,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    leased: Vec<(crate::Source, crate::Source)>,
    pub(crate) installing: Option<Uid>,
    spec: trace7_cards::Run,
    boosts: Vec<(Uid, i16)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) retained_boosts: Vec<(Uid, i16)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) added_types: Vec<(Uid, Uid, u8)>,
    /// Unlike encounter-only grants, these persist across movement and redirects.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) run_types: Vec<(Uid, String)>,
    #[serde(default)]
    zero_intrinsic: bool,
    weakened: i16,
    breaking: Option<breakers::Selection>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) breaks: breakers::History,
    pub(crate) trash_on_end: Vec<Uid>,
    #[serde(default)]
    pub(crate) encounter_prevented: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) deferred: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    on_success: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    following: Vec<delayed::Encounter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) activated: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) used_breakers: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    passed_ice: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) approached_servers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) rezzed_ice: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) broken_ice: Vec<Uid>,
    #[serde(default)]
    pub(crate) spent_stealth: bool,
    #[serde(default)]
    pub stealth: i16,
    #[serde(default)]
    pub passed: usize,
    #[serde(default)]
    approached_ice: bool,
    #[serde(default)]
    broke_subroutine: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) resolved_subroutine: bool,
    pub(crate) clicks_to_break: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) disabled_programs: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) disabled: Vec<Uid>,
    // Some cards can still use their other abilities, including pumps.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) cannot_break: Vec<Uid>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) printed_protected: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) matching_stack: u8,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) prevent_breach: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) printed_limits: Vec<(Uid, u8)>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) full_break_triggered: bool,
    #[serde(default)]
    pub bypassed: Option<Uid>,
    #[serde(default)]
    pub single_access: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) replaced: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) breach_choices: Vec<Uid>,
    /// A breach observer matched at entry. A steal or access trash cancels it.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    clean_breach: bool,
    /// Per-breach commitments survive removal of their source. Count actual
    /// accesses, including accessed root upgrades, instead of quoted quota.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    breach_income: Vec<(Uid, usize, i16)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    server_strength: Vec<(String, i16)>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) breached_target: bool,
    /// A cap on the whole breach leaves both central and root choices open.
    pub access_limit: Option<usize>,
    #[serde(default)]
    pub(crate) access_penalty: usize,
    #[serde(default)]
    pub(crate) asset_trash_tax: i16,
    choices: Vec<Choice>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) declines: Vec<(crate::PrintId, Uid)>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    continuing_picks: bool,
    pending: Vec<Trigger>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) schedule: Option<crate::triggers::Schedule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) access_only: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    toll_resume: Option<(Window, Side)>,
    persistent: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) lingering: Vec<(String, crate::PrintId)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) persistent_trash: Vec<(String, Uid)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    corp_end: Vec<Trigger>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    grants: Vec<grants::Grant>,
    copies: u16,
    global_prefixes: usize,
    next_copies: u16,
    // A run can change target. A chosen access bonus follows the
    // breached server, regardless of where the run started.
    #[serde(default)]
    pub(crate) central_access: [u16; 2],
    remaining: usize,
    visited: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    archive_uses: Vec<Uid>,
}

impl Run {
    pub(crate) fn exit_programs(&self, g: &Game) -> usize {
        g.server(&self.server)
            .into_iter()
            .flat_map(|site| &site.root)
            .filter(|p| p.rezzed && g.matches_trigger(p, crate::Event::JackOutPayment))
            .count()
    }
    pub(crate) fn can_afford_exit(&self, g: &Game) -> bool {
        self.grip_fee
            .is_none_or(|(_, n)| usize::from(n) <= g.runner.hand.len())
            && self.exit_programs(g)
                <= g.rig
                    .iter()
                    .filter(|p| p.faceup && p.id.card().kind == crate::Kind::Program)
                    .count()
            && self.stack_exit.len() <= g.rig.len()
    }

    pub(crate) fn jack_locked(&self) -> bool {
        self.no_jack_out || self.jack_until_encounter
    }

    /// An event's credits are hosted on the public source. Bad publicity
    /// is a separate account and is spent first by automatic payments.
    pub(crate) fn funded_event<'a>(&self, g: &'a Game) -> Option<&'a Piece> {
        if self.spec.credits == 0 || self.phase == Window::RunEnd {
            return None;
        }
        let source = self.source?;
        g.runner
            .resolving
            .iter()
            .find(|p| p.uid == source && p.credits > 0)
    }

    pub(crate) fn follow_up_target(&self) -> Option<trace7_cards::Target> {
        self.spec.follow_up.map(trace7_cards::FollowUp::target)
    }

    fn open(&mut self, phase: Window) {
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
            _ if active(g)?.redirecting.is_some() => Ok(()),
            _ => Err("Unexpected jack out"),
        };
    }
    g.queue.push(crate::effects::Task::PayJackOut);
    if let Some((source, n)) = active(g)?.grip_fee {
        g.effects(
            Side::Corp,
            source,
            &[Effect::RunnerPile(
                trace7_cards::selection::RunnerPile::RunToll(n),
            )],
        )?;
    }
    g.trigger_attacked_roots(crate::Event::JackOutPayment)
}

pub(crate) fn complete_jack_out(g: &mut Game) -> Result<()> {
    if let Some(source) = current(g)?.stack_exit.first().copied() {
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
pub(crate) fn central(server: &str) -> bool {
    matches!(server, "hq" | "rd" | "archives")
}

/// A preference update only takes effect for a newly issued priority
/// window. The active menu must stay stable across reconnects.
pub fn configure(g: &mut Game, manual: [bool; 2]) {
    g.manual_windows = manual;
    g.start_smart = None;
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
        && g.run.as_ref().is_some_and(|r| {
            r.phase == Window::Movement && !r.manual && !r.jack_locked() && r.can_afford_exit(g)
        })
}

pub fn start(
    g: &mut Game,
    server: &str,
    source: Option<Uid>,
    spec: trace7_cards::Run,
) -> Result<()> {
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
                || r.source == source
                    && r.spec
                        .follow_up
                        .is_some_and(|next| next.target() == spec.target)))
    {
        return Err("Already running");
    }
    let position = g.server(server).ok_or("Missing server")?.ice.len();
    if !crate::runner::targets(g, spec.target).any(|id| id == server) {
        return Err("Invalid run target");
    }
    if source.is_none() && g.funding.is_none() {
        g.start_rule(crate::Rule::Run);
    }
    let site = g.server(server).ok_or("Missing server")?;
    let fee = if source.is_none() {
        fees::basic(g, site)
    } else {
        fees::quote(g, site)
    };
    if !fee.free() {
        if let Some(source) = source {
            return crate::runner::ask(
                g,
                crate::runner::Pending::RunToll {
                    source,
                    server: server.to_owned(),
                    spec,
                },
            );
        }
        fee.pay(g)?;
    }
    enter(g, server, position, source, spec)
}

/// A standalone breach owns a separate access window and resumes the interrupted
/// action or run only after all access reactions have completed.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Interrupted {
    phase: Phase,
    side: Side,
    passed: bool,
    pending: usize,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    during_run: bool,
    skip_root: bool,
}

impl Run {
    pub fn forced_encounter(&self) -> bool {
        !self.forced.is_empty()
    }

    pub(crate) fn displayed(&self) -> &Self {
        if self.interrupted.is_some_and(|i| i.during_run) {
            self.suspended.as_deref().unwrap_or(self)
        } else {
            self
        }
    }

    pub fn off_run(&self) -> bool {
        self.interrupted.is_some()
    }

    pub(crate) fn waiting_on_access(&self, pending: usize) -> bool {
        self.interrupted
            .is_some_and(|resume| resume.pending >= pending)
            || self
                .forced
                .last()
                .is_some_and(|outer| outer.depth >= pending)
            || self
                .external
                .last()
                .is_some_and(|outer| outer.depth >= pending)
    }
}

pub(crate) fn breach_server(g: &mut Game, server: &str, skip_root: bool) -> Result<()> {
    if g.server(server).is_none() {
        return Ok(());
    }
    interrupt(g, server, skip_root, false)?;
    breach::begin(g)
}

/// Choosing one HQ card fixes only the first access. Further accesses
/// use the usual random order and respect the same set of seen cards.
pub(crate) fn breach_hq_first(g: &mut Game, uid: Uid) -> Result<()> {
    interrupt(g, "hq", true, true)?;
    current(g)?.first_hq = Some(uid);
    breach::begin(g)
}

/// A single direct access does not breach a server or inherit a run target.
pub(crate) fn access_root(g: &mut Game, uid: Uid) -> Result<()> {
    let site = g
        .servers
        .iter()
        .find(|s| s.root.iter().any(|p| p.uid == uid))
        .ok_or("Missing access target")?
        .id
        .clone();
    interrupt(g, &site, false, g.run.is_some())?;
    let r = current(g)?;
    r.single_access = true;
    r.total = 1;
    breach::access(g, Choice::Root(uid))
}

pub(crate) fn additional_breach(g: &mut Game, server: &str) -> Result<()> {
    interrupt(g, server, true, true)?;
    breach::begin(g)
}

fn interrupt(g: &mut Game, server: &str, skip_root: bool, during_run: bool) -> Result<()> {
    let interrupted = Interrupted {
        phase: g.phase,
        side: g.side,
        passed: g.passed,
        pending: g.queue.len(),
        during_run,
        skip_root,
    };
    open_window(g, server, 0, None, trace7_cards::Run::ANY, 0);
    current(g)?.interrupted = Some(interrupted);
    Ok(())
}

fn open_window(
    g: &mut Game,
    server: &str,
    position: usize,
    source: Option<Uid>,
    spec: trace7_cards::Run,
    credits: i16,
) {
    g.phase = Phase::Run;
    g.side = Side::Runner;
    g.passed = false;
    let suspended = g.run.take().map(Box::new);
    g.run = Some(Run {
        suspended,
        interrupted: None,
        forced: Vec::new(),
        external: Vec::new(),
        encounter_index: 0,
        no_end: Vec::new(),
        server: server.to_owned(),
        breach_target: None,
        source,
        position,
        spec,
        phase: Window::Initiation,
        credits,
        breaker_tax: 0,
        grip_fee: None,
        stack_exit: Vec::new(),
        click_lost: 0,
        derezzed_ice: false,
        ice: None,
        successful: false,
        prevent_success: false,
        one_other: None,
        subs: Vec::new(),
        access: None,
        index: 0,
        rd_accessed: 0,
        hq_accessed: 0,
        rezzed_on_approach: Vec::new(),
        trash_next_access: None,
        predictions: Vec::new(),
        total: 0,
        hq_selector: None,
        first_hq: None,
        seen_hq: Vec::new(),
        stolen: false,
        focus: None,
        locked: false,
        prevent_steal: false,
        no_jack_out: false,
        no_install: false,
        jack_until_encounter: false,
        no_spend: false,
        ice_strength: Vec::new(),
        ice_boosts: Vec::new(),
        card_types: Vec::new(),
        grants: Vec::new(),
        copies: 0,
        global_prefixes: 0,
        next_copies: 0,
        passed_tag: false,
        passed_removal: false,
        encounters: 0,
        last_encountered: None,
        advanced_before_removal: None,
        assigned: Vec::new(),
        ice_rezzes_left: spec.ice_rez_limit,
        tag_attempted: false,
        manual: g.manual_windows[Side::Runner as usize],
        moving: None,
        redirecting: None,
        toll: None,
        early: None,
        approach_pass: None,
        grip: None,
        trash: None,
        trash_limit_reached: false,
        install_source: trace7_cards::ice::InstallFrom::Hq,
        leased: Vec::new(),
        installing: None,
        boosts: Vec::new(),
        retained_boosts: Vec::new(),
        added_types: Vec::new(),
        run_types: Vec::new(),
        zero_intrinsic: false,
        weakened: 0,
        breaking: None,
        breaks: breakers::History::default(),
        trash_on_end: Vec::new(),
        encounter_prevented: false,
        deferred: Vec::new(),
        on_success: Vec::new(),
        following: Vec::new(),
        activated: Vec::new(),
        used_breakers: Vec::new(),
        passed_ice: Vec::new(),
        approached_servers: Vec::new(),
        rezzed_ice: Vec::new(),
        broken_ice: Vec::new(),
        spent_stealth: false,
        stealth: 0,
        passed: 0,
        approached_ice: false,
        broke_subroutine: false,
        resolved_subroutine: false,
        clicks_to_break: false,
        disabled_programs: false,
        disabled: Vec::new(),
        cannot_break: Vec::new(),
        printed_protected: false,
        matching_stack: 0,
        prevent_breach: false,
        printed_limits: Vec::new(),
        full_break_triggered: false,
        bypassed: None,
        single_access: false,
        replaced: false,
        breach_choices: Vec::new(),
        clean_breach: false,
        breach_income: Vec::new(),
        server_strength: Vec::new(),
        breached_target: false,
        access_limit: None,
        access_penalty: 0,
        asset_trash_tax: 0,
        choices: Vec::new(),
        declines: Vec::new(),
        continuing_picks: false,
        pending: Vec::new(),
        schedule: None,
        access_only: Vec::new(),
        toll_resume: None,
        persistent: Vec::new(),
        lingering: Vec::new(),
        persistent_trash: Vec::new(),
        corp_end: Vec::new(),
        central_access: [0; 2],
        remaining: 0,
        visited: Vec::new(),
        archive_uses: Vec::new(),
    });
}

pub(crate) fn enter(
    g: &mut Game,
    server: &str,
    position: usize,
    source: Option<Uid>,
    spec: trace7_cards::Run,
) -> Result<()> {
    if g.server(server)
        .is_some_and(|site| fees::restricted(g, site))
    {
        return Err("Run on HQ successfully first.");
    }
    if source.is_none() {
        g.runner_state.basic_run = true;
    }
    let mut credits = i16::from(g.effective_bad_pub());
    if spec.credits > 0 {
        if let Some(event) = g
            .runner
            .resolving
            .iter_mut()
            .find(|p| Some(p.uid) == source)
        {
            event.credits = spec.credits;
        } else {
            credits = credits
                .checked_add(spec.credits)
                .ok_or("Run credit limit")?;
        }
    }
    g.ran.push(server.to_owned());
    open_window(g, server, position, source, spec, credits);
    if let Some((event, uid, amount)) = g.runner_state.next_boost.take()
        && source == Some(event)
        && g.boost_targets(true).any(|p| p.uid == uid)
    {
        current(g)?.breaks.strengthen_event(uid, amount)?;
    }
    if g.activity.is_some() {
        g.record_occurrence(crate::Occurrence::RunStarted(server.to_owned()));
    }
    crate::heist::systems::run_start(g)?;
    // The active player resolves their run-start effects before the
    // defender. Queue the defender first so a Runner choice can suspend.
    let first = g.ran.len() == 1;
    let attacked = &g.run.as_ref().ok_or("Missing run")?.server;
    let first_archives =
        attacked == "archives" && g.ran.servers().iter().filter(|s| *s == "archives").count() == 1;
    let mut sources = Vec::new();
    let mut observers = Vec::new();
    for site in &g.servers {
        for card in site.root.iter().chain(&site.ice).filter(|p| p.rezzed) {
            if &site.id == attacked && g.matches_trigger(card, Event::RunStarted) {
                sources.push(card.uid);
            } else if first_archives && g.matches_trigger(card, Event::FirstArchivesRun) {
                sources.push(card.uid);
                observers.push((card.uid, Event::FirstArchivesRun));
            } else if first && g.matches_trigger(card, Event::FirstRunStarted) {
                sources.push(card.uid);
                observers.push((card.uid, Event::FirstRunStarted));
            }
        }
    }
    if first {
        for card in &g.corp.scored {
            if g.matches_trigger(card, Event::FirstRunStarted) {
                sources.push(card.uid);
                observers.push((card.uid, Event::FirstRunStarted));
            }
        }
    }
    sources.extend(
        g.corp
            .scored
            .iter()
            .chain(g.lockdown())
            .filter(|p| g.matches_trigger(p, Event::RunStarted))
            .map(|p| p.uid),
    );
    g.order_triggers(Event::RunStarted, sources, observers)?;
    crate::runner::run_start(g)
}

pub(crate) fn available(g: &Game) -> i16 {
    crate::pay::ordinary(g)
}

pub use crate::pay::debit as payment;

impl Game {
    /// Rehosting, trashing and undo all change this relationship. Never
    /// persist a copy of the SuppressHost flag on the affected card.
    pub(crate) fn silenced_by_host(&self, uid: Uid) -> bool {
        self.rig.iter().any(|p| {
            p.host == Some(uid)
                && p.faceup
                && definition(p.id)
                    .is_some_and(|d| d.modifiers.contains(&trace7_cards::Modifier::SuppressHost))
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

    /// Losing abilities depends on the current root, not the original
    /// server or the cards installed when the run started.
    pub(crate) fn suppressed(&self, uid: Uid) -> bool {
        self.runner_state.muted.contains(&(uid, self.serial))
            || self.silenced_by_host(uid)
            || self.suppressed_root(uid)
            || self.marked_by(uid, trace7_cards::Modifier::BlankMarked)
    }

    pub(crate) fn marked_by(&self, uid: Uid, modifier: trace7_cards::Modifier) -> bool {
        self.rez_marks.iter().any(|&(source, target)| {
            target == uid
                && !self.suppressed_root(source)
                && self.piece(source).is_some_and(|p| {
                    p.rezzed && definition(p.id).is_some_and(|d| d.modifiers.contains(&modifier))
                })
        })
    }

    fn suppressed_root(&self, uid: Uid) -> bool {
        self.current_suppresses(uid)
            || self.run.as_ref().is_some_and(|r| {
                r.spec.suppress_root
                    && r.phase != Window::RunEnd
                    && self
                        .server(&r.server)
                        .is_some_and(|s| s.root.iter().any(|p| p.uid == uid))
            })
    }

    pub fn steal_fee(&self, p: &Piece) -> i16 {
        self.steal_fee_with(p, self.steal_taxes(p).credits)
    }

    fn steal_fee_with(&self, p: &Piece, imposed: i16) -> i16 {
        let printed = if self.suppressed(p.uid) {
            0
        } else {
            trace7_cards::steal_fee(p.id)
        };
        self.steal_price(printed.saturating_add(imposed), p.advancement)
    }

    fn steal_price(&self, base: i16, advancement: i16) -> i16 {
        self.servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|source| source.rezzed && !self.suppressed(source.uid))
            .chain(&self.corp.scored)
            .chain(self.current(Side::Corp))
            .chain(self.lockdown())
            .chain(crate::runner::active(self))
            .filter_map(|source| definition(source.id))
            .flat_map(|d| d.modifiers)
            .fold(base, |price, modifier| match modifier {
                trace7_cards::Modifier::StealTaxPerAdvancement(n) => {
                    price.saturating_add(n.saturating_mul(advancement))
                }
                trace7_cards::Modifier::StealTax(n) => price.saturating_add(*n),
                _ => price,
            })
    }

    pub(crate) fn runner_trash_blocked(&self, p: &Piece) -> bool {
        p.immune_to_trash()
            || self.run.as_ref().is_some_and(|r| r.locked)
            || (p.rezzed
                && !self.suppressed(p.uid)
                && definition(p.id).is_some_and(|d| {
                    d.modifiers
                        .contains(&trace7_cards::Modifier::CannotRunnerTrash)
                }))
    }

    /// The active run's resolved terms can differ from its printed source.
    pub fn ice_rez_tax(&self, ice: &Piece) -> i16 {
        let tax = self.run.as_ref().map_or(0, |r| {
            r.spec.rez_tax
                + if r.spec.add_printed_rez {
                    ice.id.card().cost.unwrap_or(0)
                } else {
                    0
                }
        });
        let temporary = self
            .runner_state
            .extra_rez
            .iter()
            .filter(|&&(uid, turn, _)| uid == ice.uid && turn == self.serial)
            .map(|&(_, _, n)| n)
            .sum::<i16>();
        tax + self.rig_ice_rez_tax(ice) + temporary
    }
}

pub fn actions(g: &Game, out: &mut Vec<Action>) {
    use Action::Encounter;
    use Window::*;
    let Some(run) = &g.run else { return };
    if run.phase.paid().is_some() {
        if combined_movement(g) {
            out.extend([Action::Continue, Encounter(Choice::JackOut)]);
            crate::runner::paid(g, out);
            return;
        }
        if run.phase == ApproachServer {
            toll::previews(g, out);
        } else if ice_preview(g).is_some() {
            out.extend([Action::Answer(true), Action::Answer(false)]);
        }
        if g.side == Side::Corp {
            crate::corp_extra::paid_options(g, out);
            // The movement priority window before the jack-out choice and
            // the encounter itself allow paid abilities, but no rezzing.
            if !matches!(run.phase, Movement | EncounterIce | Displaced) {
                let ice = (run.phase == ApproachIce).then_some(run.ice).flatten();
                g.rez_options(out, ice);
            }
        } else if run.phase == EncounterIce {
            breakers::options(g, run, out);
            crate::runner::paid_abilities(g, out);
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
        Bypass if routes::bypass_modes(g, run, out) => (),
        LeaveIce
        | JackOutOrDamage(_)
        | CorpToll
        | AccessCost
        | RootFee { .. }
        | Bypass
        | AdditionalAccess => out.extend([Action::Answer(true), Action::Answer(false)]),
        CostCards => toll::options(g, run, out),
        Install | InstallAt | SelectTrash | Pick(_) => targets::options(g, run, out),
        CopyIce(_) | CopyRow => copying::options(g, run, out),
        Break => breakers::rows(g, run, out),
        SelectAccess | Access | GripCost => breach::options(g, run, out),
        Success | RunEnd | ApproachOrder => {
            out.extend(run.pending.iter().map(|t| Encounter(Choice::Order(t.uid))))
        }
        _ => out.extend(run.choices.iter().copied().map(Encounter)),
    }
}

pub fn apply(g: &mut Game, mut a: Action) -> Result<()> {
    use Action::Encounter;
    use Window::*;
    if combined_movement(g) && matches!(a, Action::Continue | Encounter(Choice::JackOut)) {
        current(g)?.moving = Some(a == Action::Continue);
        a = Action::Continue;
    }
    if g.run
        .as_ref()
        .is_some_and(|r| matches!(r.phase, ApproachServer | Initiation | Inward))
        && a != Action::Continue
    {
        // An early answer is just a pass until the opponent also passes.
        // Intervening paid or rez actions invalidate the original quote.
        current(g)?.early = None;
        if let Some(answer) = toll::Answer::from_action(&a) {
            let source = early(g).ok_or("Missing approach question")?;
            current(g)?.early = Some((source, answer));
            a = Action::Continue;
        }
    }
    if let Encounter(Choice::FullBreak { uid, .. }) = a
        && batch::split_full(g, uid)?
    {
        return Ok(());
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
                | Choice::FullBreak { uid, .. }
                | Choice::TrashToDraw { uid, .. }
                | Choice::TrashWithStealth { uid, .. }
                | Choice::TrashWithGrip { uid, .. }
                | Choice::FreeTrash(uid)
                | Choice::TrashWithVirus(uid),
            ) => g.start_card(uid),
            Encounter(Choice::ClickBreak(_) | Choice::CreditBreak(_) | Choice::GripBreak) => {
                let uid = active(g)?.ice.ok_or("Missing ice")?;
                g.start_card(uid);
            }
            Action::Answer(true) | Encounter(Choice::BypassPower | Choice::BypassRemove)
                if active(g)?.phase == Bypass =>
            {
                let uid = active(g)?.focus.ok_or("Missing bypass source")?;
                g.start_card(uid);
            }
            Encounter(Choice::JackOut) if active(g)?.phase == JackOut => {
                g.start_rule(crate::Rule::Run);
            }
            _ => {}
        }
    }
    if crate::pay::reserve(g, &a) {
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
            crate::priority::record_pass(g);
            if g.passed {
                g.passed = false;
                g.side = Side::Runner;
                return advance(g, phase);
            }
            g.passed = true;
            g.side = g.side.other();
            return Ok(());
        }
        g.passed = false;
        current(g)?.moving = None;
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
        (Redirect | AccessCost | AdditionalAccess | Bypass | OtherRoot, a) => routes::apply(g, a),
        (CopyIce(_) | CopyRow, a) => copying::apply(g, a),
        (JackOut, Action::Continue) => {
            let run = current(g)?;
            run.ice = None;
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
        (Success | RunEnd, Encounter(Choice::Order(uid))) => resolve(g, uid),
        (EncounterIce | Break, a) => breakers::apply(g, a),
        (TrashProgram | SelectTrash | InwardInstall | Pick(_) | Install | InstallAt, a) => {
            targets::apply(g, a)
        }
        (_, a) => encounter::apply(g, a),
    }
}

/// Adjust the inward cursor only when a still-unpassed piece of ice
/// leaves play as an ability cost. For the approached copy itself we
/// keep the slot until movement, which consumes it in the usual way.
pub(crate) fn before_paid_trash(g: &mut Game, uid: Uid) {
    let Some(r) = &mut g.run else { return };
    let Some(index) = g
        .servers
        .iter()
        .find(|s| s.id == r.server)
        .and_then(|s| s.ice.iter().position(|p| p.uid == uid))
    else {
        return;
    };
    if r.ice != Some(uid) && index < r.position {
        r.position -= 1;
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
        ApproachIce => encounter::enter(g)?,
        EncounterIce | Displaced => current(g)?.open(Fire),
        Movement if g.server(&active(g)?.server).is_none() => return finish(g),
        Movement => {
            let r = current(g)?;
            r.open(JackOut);
            if let Some(onward) = r.moving.take() {
                return apply(
                    g,
                    if onward {
                        Action::Continue
                    } else {
                        Action::Encounter(Choice::JackOut)
                    },
                );
            }
        }
        ApproachServer => routes::approach(g)?,
        _ => return Err("Not a paid window"),
    }
    Ok(())
}

impl Run {
    pub fn subroutine_end_prevented(&self) -> bool {
        self.no_end.contains(&self.active_encounter()) && self.ice.is_some()
    }
}

/// Only the encountered ice's own subroutines are affected. Jacking out,
/// other cards and an unprotected nested encounter can still end the run.
pub(crate) fn end_from_card(g: &mut Game, source: Uid) -> Result<()> {
    let r = active(g)?;
    if r.ice == Some(source) && r.phase == Window::Fire && r.subroutine_end_prevented() {
        Ok(())
    } else {
        finish(g)
    }
}

pub fn effect(g: &mut Game, source: Uid, instruction: Effect) -> Result<()> {
    use Choice::*;
    if let Some(offer) = instruction.approach_offer() {
        return toll::offer(g, source, offer);
    }
    match instruction {
        Effect::LockAccess => current(g)?.locked = true,
        Effect::AccessOnlySource => current(g)?.access_only.push(source),
        Effect::SkipAccessSource => current(g)?.visited.push(source),
        Effect::StrengthenAttackedServer(n) => {
            let run = current(g)?;
            if let Some((_, bonus)) = run
                .server_strength
                .iter_mut()
                .find(|(id, _)| *id == run.server)
            {
                *bonus += n;
            } else {
                run.server_strength.push((run.server.clone(), n));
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
                bypass_encounter(g, ice)?;
            }
        }
        Effect::PreventJackUntilEncounter => current(g)?.jack_until_encounter = true,
        Effect::PreventNextBreak => current(g)?.breaks.block_next = true,
        Effect::PreventJackOut => current(g)?.no_jack_out = true,
        Effect::PreventInstall => current(g)?.no_install = true,
        Effect::ReduceBreach(n) => current(g)?.access_penalty += usize::from(n),
        Effect::AtRunSuccess => current(g)?.on_success.push(source),
        Effect::OnNextEncounter { strength } => current(g)?.mark_next(source, strength)?,

        Effect::RunAssetTrashTax(n) => current(g)?.asset_trash_tax += n,
        Effect::LoseClicksOrEnd(n) => {
            if g.runner.clicks < n {
                return end_from_card(g, source);
            }
            g.lose_clicks(Side::Runner, n)?;
        }
        Effect::LimitRunAccess(n) => {
            let run = current(g)?;
            let count = usize::from(n);
            run.access_limit = Some(run.access_limit.map_or(count, |limit| limit.min(count)));
        }
        Effect::PreventRunSpending => current(g)?.no_spend = true,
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
        if run.prevent_breach || g.server(&run.server).is_none() {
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
    if active(g)?.redirecting.is_some()
        && active(g)?.phase != RunEnd
        && active(g)?.forced.is_empty()
    {
        current(g)?.external.clear();
        reroute::continue_outside(g)?;
        return Ok(true);
    }
    let manual = match (g.run_timing, active(g)?.phase) {
        (Some(timing), Movement) => !timing.movement,
        (Some(timing), ApproachServer) => !timing.approach_server[g.side as usize],
        _ => g.manual_windows[g.side as usize],
    };
    current(g)?.manual = manual;
    if active(g)?.phase == Fire && forced::resume_external(g)? {
        return Ok(true);
    }
    if matches!(active(g)?.phase, EncounterIce | Fire) {
        encounter::refresh_rows(g)?;
    }
    let r = active(g)?;
    // Trashing the last card destroys the remote at its trash checkpoint.
    // A transfer directly to the score area has no such checkpoint; finish
    // the encounter and its movement offer before ending the vanished run.
    if !matches!(r.phase, Success | RunEnd)
        && g.server(&r.server).is_none()
        && !(matches!(r.phase, Fire | LeaveEncounter | Movement)
            && r.ice.is_some_and(|uid| g.score_owner(uid).is_some()))
    {
        finish(g)?;
        return Ok(true);
    }
    if matches!(r.phase, Success | RunEnd)
        && let Some(uid) = events::scheduled(g)
    {
        resolve(g, uid)?;
        return Ok(true);
    }
    let r = active(g)?;
    match r.phase {
        EncounterIce if !r.ice.and_then(|id| g.piece(id)).is_some_and(|p| p.rezzed) => {
            current(g)?.open(Displaced);
        }
        Fire => encounter::fire(g)?,
        LeaveEncounter => encounter::leave(g)?,
        Success | RunEnd
            if r.pending.len() > 1
                && (manual || r.phase != Success || !events::automatic_success(g, r)) =>
        {
            return Ok(false);
        }
        Success | RunEnd if !r.pending.is_empty() => resolve(g, r.pending[0].uid)?,
        Success if g.server(&r.server).is_none() => finish(g)?,
        Success if !r.successful => begin_breach(g)?,
        Success => {
            // Corp triggers follow the Runner's success group and precede access.
            let mut sources = Vec::new();
            let mut observers = Vec::new();
            if g.matches_trigger(&g.corp.identity, Event::SuccessfulRun) {
                sources.push(g.corp.identity.uid);
            } else if central(&r.server)
                && g.matches_trigger(&g.corp.identity, Event::SuccessfulCentral)
            {
                sources.push(g.corp.identity.uid);
                observers.push((g.corp.identity.uid, Event::SuccessfulCentral));
            }
            if g.successful.len() == 1
                && g.matches_trigger(&g.corp.identity, Event::FirstSuccessfulRun)
            {
                sources.push(g.corp.identity.uid);
                observers.push((g.corp.identity.uid, Event::FirstSuccessfulRun));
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
                    sources.push(p.uid);
                    if matched != Event::SuccessfulRun {
                        observers.push((p.uid, matched));
                    }
                }
            }
            if r.server == "hq"
                && g.successful
                    .servers()
                    .iter()
                    .filter(|s| s.as_str() == "hq")
                    .count()
                    == 1
            {
                for p in &g.corp.scored {
                    if g.matches_trigger(p, Event::FirstHqSuccess) {
                        sources.push(p.uid);
                        observers.push((p.uid, Event::FirstHqSuccess));
                    }
                }
            }
            sources.extend(
                g.corp
                    .scored
                    .iter()
                    .chain(g.lockdown())
                    .filter(|p| g.matches_trigger(p, Event::SuccessfulRun))
                    .map(|p| p.uid),
            );
            if let Some(p) = g.current(Side::Corp) {
                if g.matches_trigger(p, Event::SuccessfulRun) {
                    sources.push(p.uid);
                } else if g.successful.len() == 1 && g.matches_trigger(p, Event::FirstSuccessfulRun)
                {
                    sources.push(p.uid);
                    observers.push((p.uid, Event::FirstSuccessfulRun));
                }
            }
            for &source in &r.on_success {
                sources.push(source);
                observers.push((source, Event::DelayedSuccess));
            }
            g.queue.push(crate::effects::Task::BeginBreach);
            g.order_triggers(Event::SuccessfulRun, sources, observers)?;
        }
        Breach => breach::next(g)?,
        RunEnd if !r.corp_end.is_empty() || (r.stolen && !r.persistent.is_empty()) => {
            let run = current(g)?;
            let mut pending = std::mem::take(&mut run.corp_end);
            if run.stolen {
                pending.extend(run.persistent.drain(..).map(|uid| Trigger {
                    uid,
                    event: RunEvent::Emit(Event::RunEndedWithSteal),
                }));
            }
            run.replace_pending(pending);
            g.side = Side::Corp;
        }
        RunEnd if !r.leased.is_empty() => targets::release_inward(g)?,
        RunEnd => {
            g.runner_state.last_passed = std::mem::take(&mut current(g)?.passed_ice);
            g.run = current(g)?.suspended.take().map(|r| *r);
            if g.run.is_none() {
                g.after_action()?;
            } else {
                g.side = Side::Runner;
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}
