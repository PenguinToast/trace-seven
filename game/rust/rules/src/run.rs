//! A run is a sequence of paid windows separated by rule instructions.
//! Persist the active instruction and its inputs, never a previously computed
//! menu. Other effects may move cards while an instruction is suspended.

use crate::{Action, Game, Kind, Phase, Piece, Result, Side, Uid, definition};
use serde::{Deserialize, Serialize};
use trace7_cards::{Effect, Event, effects};

mod visits;
pub use visits::Visits;
mod batch;
pub(crate) use batch::Batch;
mod breach;
pub(crate) use breach::aside;
pub(crate) use breach::trash_with_virus;
mod breakers;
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

impl Game {
    pub fn ice_has_type(&self, ice: &Piece, subtype: &str) -> bool {
        ice.id.card().has_subtype(subtype)
            || self.run.as_ref().is_some_and(|run| {
                run.added_types.iter().any(|&(_, uid, index)| {
                    ice.uid == uid && ICE_TYPES.get(usize::from(index)).copied() == Some(subtype)
                })
            })
    }
}

mod encounter;
pub(crate) use encounter::Assignment;
mod events;
pub(crate) mod fees;
mod grants;
pub(crate) use grants::grant;
mod limits;
pub use limits::BreakLimits;
mod routes;
pub(crate) use routes::can_bypass;
mod strength;
mod targets;
#[cfg(test)]
mod tests;
mod toll;
pub use breach::{StealQuote, access_visible, finish_access};
pub(crate) use breach::{complete_steal, pay_printed};
pub(crate) use breach::{needs_access_credits, viewed_access};
pub(crate) use breakers::{BreakPlan, break_plan, resume_virus_ability, select};
pub use breakers::{breaker, pump_options};
pub(crate) use encounter::after_damage;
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
pub(crate) use toll::ice_preview;
pub(crate) use toll::{advanced_toll, approach_offers};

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
    Install,
    InstallAt,
    Enter,
    Break,
    Fire,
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
            Breach | SelectAccess | Access | GripCost | AdditionalAccess | OtherRoot => "breach",
            RunEnd => "run-end",
            _ => "encounter-ice",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    Redirect(trace7_cards::Target),
    FullBreak { uid: Uid, cost: i16, boost: i16 },
    Pump { uid: Uid, cost: i16, amount: i16 },
    Break { uid: Uid, cost: i16, count: u8 },
    Alternate { uid: Uid, cost: i16 },
    ClickBreak(u8),
    CreditBreak(i16),
    TakeDamage(u8),
    CoreDamage(trace7_cards::ice::CoreOffer),
    Mill(u8),
    TrashOwn,
    TrashToDraw { uid: Uid, count: u8 },
    Sub(usize),
    Done,
    JackOut,
    Resolve(trace7_cards::ice::Penalty),
    Pay(i16),
    Spend(u8),
    TakeTags(u8),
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
    TrashWithGrip { uid: Uid, count: u8 },
    TrashWithVirus(Uid),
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
    pub server: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) breach_target: Option<trace7_cards::Central>,
    pub source: Option<Uid>,
    pub position: usize,
    pub phase: Window,
    pub credits: i16,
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
    pub total: usize,
    pub seen_hq: Vec<Uid>,
    pub stolen: bool,
    pub focus: Option<Uid>,
    pub locked: bool,
    pub(crate) no_jack_out: bool,
    jack_until_encounter: bool,
    pub(crate) no_spend: bool,
    pub ice_strength: Vec<(Uid, i16)>,
    pub card_types: Vec<(Uid, Kind)>,
    #[serde(default)]
    pub passed_tag: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub passed_removal: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub encounters: u16,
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
    toll: Option<toll::Payment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    early: Option<(Uid, toll::Answer)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    grip: Option<breach::Payment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) trash: Option<trace7_cards::ice::Trash>,
    trash_limit_reached: bool,
    pub(crate) install_source: trace7_cards::ice::InstallFrom,
    pub(crate) installing: Option<Uid>,
    spec: trace7_cards::Run,
    boosts: Vec<(Uid, i16)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) added_types: Vec<(Uid, Uid, u8)>,
    weakened: i16,
    breaking: Option<breakers::Selection>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) breaks: breakers::History,
    pub(crate) trash_on_end: Vec<Uid>,
    #[serde(default)]
    pub(crate) encounter_prevented: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    deferred: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) activated: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    passed_ice: Vec<Uid>,
    #[serde(default)]
    pub stealth: i16,
    #[serde(default)]
    pub passed: usize,
    #[serde(default)]
    broke_subroutine: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) resolved_subroutine: bool,
    pub(crate) clicks_to_break: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) full_break_triggered: bool,
    #[serde(default)]
    pub bypassed: Option<Uid>,
    #[serde(default)]
    pub single_access: bool,
    /// A breach observer matched at entry. A steal or access trash cancels it.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    clean_breach: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) breached_target: bool,
    /// A cap on the whole breach leaves both central and root choices open.
    pub access_limit: Option<usize>,
    choices: Vec<Choice>,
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
    corp_end: Vec<Trigger>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    grants: Vec<grants::Grant>,
    copies: u16,
    next_copies: u16,
    remaining: usize,
    visited: Vec<Uid>,
}

impl Run {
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
    g.queue.push(crate::effects::Task::CheckJackOut);
    g.scored_reactions(crate::Event::JackOutAttempt, false)
}

pub(crate) fn check_jack_out(g: &mut Game) -> Result<()> {
    if active(g)?.jack_locked() {
        // A prevented jack out resumes the suspended run. It does not
        // count as the Runner voluntarily taking the other offered cost.
        return match active(g)?.phase {
            Window::ApproachIce => Ok(()),
            Window::JackOut => apply(g, Action::Continue),
            Window::LeaveIce => apply(g, Action::Answer(false)),
            Window::JackOutOrDamage(_) => encounter::continue_firing(g),
            _ => Err("Unexpected jack out"),
        };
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
        && g.run
            .as_ref()
            .is_some_and(|r| r.phase == Window::Movement && !r.manual && !r.jack_locked())
}

pub fn start(
    g: &mut Game,
    server: &str,
    source: Option<Uid>,
    spec: trace7_cards::Run,
) -> Result<()> {
    if let Some(r) = &g.run
        && !(r.phase == Window::RunEnd
            && r.source == source
            && r.spec
                .follow_up
                .is_some_and(|next| next.target() == spec.target))
    {
        return Err("Already running");
    }
    let position = g.server(server).ok_or("Missing server")?.ice.len();
    if !crate::runner::targets(g, spec.target).any(|id| id == server) {
        return Err("Invalid run target");
    }
    let fee = fees::quote(g, g.server(server).ok_or("Missing server")?);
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

pub(crate) fn enter(
    g: &mut Game,
    server: &str,
    position: usize,
    source: Option<Uid>,
    spec: trace7_cards::Run,
) -> Result<()> {
    let mut credits = i16::from(g.bad_pub);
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
    g.phase = Phase::Run;
    g.side = Side::Runner;
    g.passed = false;
    let suspended = g.run.take().map(Box::new);
    g.run = Some(Run {
        suspended,
        server: server.to_owned(),
        breach_target: None,
        source,
        position,
        spec,
        phase: Window::Initiation,
        credits,
        ice: None,
        successful: false,
        prevent_success: false,
        one_other: None,
        subs: Vec::new(),
        access: None,
        index: 0,
        total: 0,
        seen_hq: Vec::new(),
        stolen: false,
        focus: None,
        locked: false,
        no_jack_out: false,
        jack_until_encounter: false,
        no_spend: false,
        ice_strength: Vec::new(),
        card_types: Vec::new(),
        grants: Vec::new(),
        copies: 0,
        next_copies: 0,
        passed_tag: false,
        passed_removal: false,
        encounters: 0,
        assigned: Vec::new(),
        ice_rezzes_left: None,
        tag_attempted: false,
        manual: g.manual_windows[Side::Runner as usize],
        moving: None,
        toll: None,
        early: None,
        grip: None,
        trash: None,
        trash_limit_reached: false,
        install_source: trace7_cards::ice::InstallFrom::Hq,
        installing: None,
        boosts: Vec::new(),
        added_types: Vec::new(),
        weakened: 0,
        breaking: None,
        breaks: breakers::History::default(),
        trash_on_end: Vec::new(),
        encounter_prevented: false,
        deferred: Vec::new(),
        activated: Vec::new(),
        passed_ice: Vec::new(),
        stealth: 0,
        passed: 0,
        broke_subroutine: false,
        resolved_subroutine: false,
        clicks_to_break: false,
        full_break_triggered: false,
        bypassed: None,
        single_access: false,
        clean_breach: false,
        breached_target: false,
        access_limit: None,
        choices: Vec::new(),
        pending: Vec::new(),
        schedule: None,
        access_only: Vec::new(),
        toll_resume: None,
        persistent: Vec::new(),
        lingering: Vec::new(),
        corp_end: Vec::new(),
        remaining: 0,
        visited: Vec::new(),
    });
    crate::heist::systems::run_start(g)?;
    // The active player resolves their run-start effects before the
    // defender. Queue the defender first so a Runner choice can suspend.
    let first = g.ran.len() == 1;
    let attacked = &g.run.as_ref().ok_or("Missing run")?.server;
    let mut sources = Vec::new();
    let mut observers = Vec::new();
    for site in &g.servers {
        for card in site.root.iter().filter(|p| p.rezzed) {
            if &site.id == attacked && g.matches_trigger(card, Event::RunStarted) {
                sources.push(card.uid);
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
    g.order_triggers(Event::RunStarted, sources, observers)?;
    crate::runner::run_start(g)
}

pub(crate) fn available(g: &Game) -> i16 {
    crate::pay::ordinary(g)
}

pub use crate::pay::debit as payment;

impl Game {
    /// Losing abilities depends on the current root, not the original
    /// server or the cards installed when the run started.
    pub(crate) fn suppressed(&self, uid: Uid) -> bool {
        self.run.as_ref().is_some_and(|r| {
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
        self.run.as_ref().map_or(0, |r| r.spec.rez_tax) + self.rig_ice_rez_tax(ice)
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
        JackOut if run.jack_locked() => out.push(Action::Continue),
        JackOut => out.extend([Action::Continue, Encounter(Choice::JackOut)]),
        OtherRoot => routes::other_roots(g, run, out),
        LeaveIce | JackOutOrDamage(_) | CorpToll | AccessCost | Bypass | AdditionalAccess => {
            out.extend([Action::Answer(true), Action::Answer(false)])
        }
        CostCards => toll::options(g, run, out),
        Install | InstallAt | SelectTrash | Pick(_) => targets::options(g, run, out),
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
    if crate::pay::reserve(g, &a) {
        return Ok(());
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
            r.open(if uid.is_some() { ApproachIce } else { Movement });
            if let Some(ice) = uid {
                if toll::runner_approach(g, ice) {
                    g.queue.push(crate::effects::Task::ApproachCorp(ice));
                    crate::runner::notify_on(g, Event::ApproachUnrezzedIce, Some(ice))?;
                } else {
                    toll::approach_ice(g)?;
                }
            }
        }
        ApproachIce => encounter::enter(g)?,
        EncounterIce | Displaced => current(g)?.open(Fire),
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

pub fn effect(g: &mut Game, source: Uid, instruction: Effect) -> Result<()> {
    use Choice::*;
    if let Some(offer) = instruction.approach_offer() {
        return toll::offer(g, source, offer);
    }
    match instruction {
        Effect::LockAccess => current(g)?.locked = true,
        Effect::AccessOnlySource => current(g)?.access_only.push(source),
        Effect::IcePick(pick) => targets::pick(g, source, pick)?,
        Effect::SpendOr { clicks, penalty } => encounter::offer_clicks(g, source, clicks, penalty)?,
        Effect::Bypass => routes::pass_bypassed(g, source)?,
        Effect::PreventJackUntilEncounter => current(g)?.jack_until_encounter = true,
        Effect::PreventNextBreak => current(g)?.breaks.block_next = true,
        Effect::PreventJackOut => current(g)?.no_jack_out = true,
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
                return finish(g);
            }
            crate::pay::mandatory(g, cost)?;
        }
        Effect::EndUnlessTagged(_) if g.cannot_pay_tag() => return finish(g),
        Effect::EndUnlessTagged(n) => current(g)?.ask(Window::Enter, source, [EndRun, TakeTags(n)]),
        _ => return Err("Invalid run instruction"),
    }
    Ok(())
}

pub(crate) fn begin_breach(g: &mut Game) -> Result<()> {
    if let Some(run) = &g.run
        && run.phase == Window::Success
    {
        if g.server(&run.server).is_none() {
            return finish(g);
        }
        return breach::begin(g);
    }
    Ok(())
}

/// Called after the shared effect queue has drained. In particular, a steal
/// can open a Corp question before the Runner chooses their next access.
pub fn resume(g: &mut Game) -> Result<bool> {
    use Window::*;
    let manual = match (g.run_timing, active(g)?.phase) {
        (Some(timing), Movement) => !timing.movement,
        (Some(timing), ApproachServer) => !timing.approach_server[g.side as usize],
        _ => g.manual_windows[g.side as usize],
    };
    current(g)?.manual = manual;
    let r = active(g)?;
    // Destruction cancels a future breach, but simultaneous success
    // reactions have already matched and must finish in the chosen order.
    if !matches!(r.phase, Success | RunEnd) && g.server(&r.server).is_none() {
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
            sources.extend(
                g.corp
                    .scored
                    .iter()
                    .filter(|p| g.matches_trigger(p, Event::SuccessfulRun))
                    .map(|p| p.uid),
            );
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
        RunEnd => {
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
