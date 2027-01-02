//! Narrow, seat-limited decision inputs. Observations contain visible handles,
//! never engine UIDs or references back into hidden zones. Like a legal menu,
//! each is valid only for the revision at which it was captured.
use crate::{Action, Game, PrintId, Side};
mod board;
mod declarations;
pub(crate) mod events;
mod limits;
pub use events::{HqChange, HqChanges, RunEvent};
pub use limits::turn_limits;
mod offers;
pub mod row;
#[cfg(test)]
mod tests;
mod wire;
pub use crate::bonus::TrashSite;
pub use crate::terms::{AccessKind, OfferKind, PickPurpose, RowAction};
pub use row::Consequence;
pub mod simulation;
pub use trace7_heist::{
    Contact as HeistContact, Ice as HeistIce, Job as HeistJob, opponent::Plan as HeistPlan,
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InstalledSystems {
    pub owned: [Vec<trace7_heist::System>; 2],
    pub spent: Vec<trace7_heist::System>,
    pub probe: Option<PrintId>,
    pub tracks_centrals: bool,
}

/// Public objective of the current raid. This omits all hidden route and
/// preparation data, including opponents' loadouts and deck registrations.
#[derive(Clone, Debug, PartialEq)]
pub struct Raid {
    pub job: HeistJob,
    pub progress: u8,
    pub edition: u8,
    pub targets: Vec<String>,
    pub pushing: bool,
    pub contract: Option<HeistContact>,
    pub system_target: Option<crate::heist::SystemTarget>,
    pub project: Option<crate::heist::Status>,
    /// Earned R&D intel. Hidden guard assignments never enter the policy.
    pub ice: Option<HeistIce>,
    /// Only the plan known from a dossier or prior scouting.
    pub plan: Option<HeistPlan>,
    /// Installed systems with their allowance still available.
    pub boons: Vec<trace7_cards::heist::Boon>,
    /// Installed systems, including spent allowances.
    pub systems: InstalledSystems,
    pub express_server: Option<String>,
    pub repeat_targets: Vec<&'static str>,
    pub probe_installed: bool,
}

impl Raid {
    fn observe(g: &Game, seat: Side) -> Option<Self> {
        let view = g.heist_view(seat == Side::Runner)?;
        let systems = view.systems;
        let boons = systems
            .runner
            .iter()
            .copied()
            .filter(|key| !systems.used.contains(key))
            .map(|key| trace7_cards::heist::design(key).boon)
            .collect();
        Some(Self {
            job: view.job,
            progress: view.progress,
            edition: view.edition,
            targets: view.targets.into_iter().map(str::to_owned).collect(),
            pushing: view.pushing,
            contract: view.contract,
            system_target: view.system_target,
            project: view.project,
            ice: view.ice,
            plan: view.plan,
            boons,
            systems: InstalledSystems {
                owned: [systems.corp, systems.runner],
                spent: systems.used,
                probe: systems.probe.as_ref().map(|p| p.id),
                tracks_centrals: view.central_runs.is_some(),
            },
            express_server: systems.express_server.map(str::to_owned),
            repeat_targets: systems.repeat_targets.unwrap_or_default(),
            probe_installed: systems.probe.is_some_and(|p| p.installed),
        })
    }
}

/// Only the shared scope is public. A solo match may combine two private
/// registration formats into one larger naming and defense pool.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PublicPool {
    pub version: u8,
    pub format: Option<String>,
    /// Before identity modifiers and per-seat Heist victory conditions.
    pub base_goal: i16,
}

impl PublicPool {
    pub const fn current_solo() -> Self {
        Self {
            version: trace7_catalog::CURRENT_CARD_POOL,
            format: None,
            base_goal: 7,
        }
    }

    fn observe(g: &Game) -> Self {
        // The deal already validated the scope. Collect only its pin here,
        // without acquiring the catalog cache lock on every decision.
        let [corp, runner] = &g.formats;
        Self {
            version: g.pool_version,
            format: if g.announced {
                Some(corp.clone())
            } else {
                trace7_catalog::solo_card_format(corp, runner)
            },
            base_goal: g.goal,
        }
    }
}

#[derive(Clone, PartialEq, serde::Serialize)]
pub struct Observation {
    pub pool: PublicPool,
    pub restrictions: Vec<simulation::Restriction>,
    /// Current actor's progress when opening a hypothetical action.
    /// Never part of the policy wire or a stored game.
    #[serde(skip)]
    pub continuation: Option<Box<simulation::Continuation>>,
    #[serde(serialize_with = "wire::standard")]
    pub heist: Option<Raid>,
    #[serde(serialize_with = "wire::standard")]
    pub mission: Option<crate::mission::MissionView>,
    pub ordering: bool,
    /// Only the active faceup lockdown applies. The public off-board list
    /// also includes removed copies. Keep the v1 policy wire unchanged.
    #[serde(skip)]
    pub active_lockdown: Option<PrintId>,
    pub access_server: Option<String>,
    /// Only a disclosed, open access has an origin. The card's new
    /// location during a reaction does not identify where it was accessed.
    /// Keep the v1 policy encoding and historical positions unchanged.
    #[serde(skip)]
    pub access_origin: Option<AccessOrigin>,
    pub access_index: usize,
    pub access_total: Option<usize>,
    pub run_bottom_access: bool,
    /// A destination or toll awaiting the Runner. The previous run may
    /// still be visible when its result enables this follow-up.
    pub pending_run: Option<trace7_cards::Run>,
    /// Runner-only forecast during a cost reaction. Keep the actual ice
    /// strength, legal menu and saved loop-detection hashes unchanged.
    #[serde(skip)]
    pub pending_weakening: i64,
    pub run_events: Vec<RunEvent>,
    pub run_event_count: u64,
    pub corp_shuffles: u64,
    /// Public total of cards drawn after setup, without names or order.
    pub corp_draws: u64,
    pub hq_changes: HqChanges,
    pub stack: StackObservation,
    pub psi_result: Option<(u32, PrintId, [u8; 2])>,
    pub reveals: Vec<Card>,
    pub side: Side,
    pub active: Side,
    pub turn: u32,
    pub phase: &'static str,
    pub window: Option<&'static str>,
    pub corp: Player,
    pub runner: Player,
    /// Public damage attempts this turn, including fully prevented hits.
    pub damage_attempts: u8,
    /// Only the acting player's hand. Other hands contribute a count only.
    pub hand: Vec<Card>,
    pub servers: Vec<Server>,
    pub rig: Vec<Card>,
    pub central_runs: Vec<String>,
    pub focus: Option<Card>,
    pub accessing: Option<Card>,
    /// Visible copy about to be accessed, before any replacement resolves.
    pub before_archive: Option<PrintId>,
    pub run: Option<Run>,
    pub offers: Vec<Offer>,
    pub trace: Option<Trace>,
    pub psi: Option<Psi>,
    pub suggested_funding: Option<i64>,
}

/// Owner-only summary of distinct click actions. The engine also counts
/// physical abilities, but their private identity is not needed here.
#[derive(
    Clone, Copy, Debug, Default, Hash, PartialEq, Eq, serde::Serialize, serde::Deserialize,
)]
pub struct DistinctActions {
    pub count: usize,
    pub credit: bool,
    pub draw: bool,
    pub install: bool,
    pub advance: bool,
    pub operation: bool,
    pub restricted: bool,
}

/// A public current can extend the first increase of the turn. The
/// award, once claimed, belongs only to its recipients in that run.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq)]
pub enum FirstBoost {
    #[default]
    Absent,
    Available,
    Used,
}

/// A run in progress has already paid the appropriate start costs.
/// Surcharges here are priced for the next run on each server.
#[derive(Clone, Default, Debug, Hash, PartialEq, serde::Serialize)]
pub struct Passage {
    #[serde(skip)]
    pub first_boost: FirstBoost,
    /// The first HQ breach is spent on access, independently of runs begun
    /// or declared successful. Used for newly installed bonuses as well.
    pub breached_hq: bool,
    /// Public history used by native projections, including for late installs.
    #[serde(skip)]
    pub trashed_own: bool,
    #[serde(skip)]
    pub trashed_corp: bool,
    #[serde(skip)]
    pub first_action_run: bool,
    #[serde(skip)]
    pub(crate) outside_trash_cost: i16,
    /// Resolved public grants on either HQ or R&D. No card identities.
    pub next_pile_access: usize,
    pub turn_pile_access: u16,
    /// Subtypes whose printed paid abilities are locked this turn.
    pub printed_ice_locks: Vec<&'static str>,
    pub ice_rezzed: bool,
    pub outer_ice_block: bool,
    pub ice_modifiers: Vec<IceModifier>,
    pub encounters: u16,
    pub click_gains: u8,
    /// Whether the Runner has already lost or spent a click during a run this turn.
    pub lost_click_in_run: bool,
    pub charges: Vec<RunCharge>,
}

/// Quote a candidate print without exposing the actual defender.
/// Only a public source and its current area of influence are retained.
#[derive(Clone, Debug, Hash, PartialEq, serde::Serialize)]
pub struct IceModifier {
    pub source: String,
    pub server: Option<String>,
    pub term: trace7_cards::rez::IceAdjustment,
}

#[derive(Clone, Debug, Hash, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RunCharge {
    pub server: String,
    pub credits: i64,
    pub clicks: i64,
    pub first_run: i64,
    pub first_basic: i64,
}

pub use crate::run::{AccessOrigin, AccessScope, StealLimits};

#[derive(Clone, Default, Debug, Hash, PartialEq, serde::Serialize)]
pub struct Player {
    /// Public terms that carry across layer projections and repeat runs.
    pub passage: Passage,
    /// The Runner can plan an action currently out of reach without
    /// guessing at the identity's active face or earlier turn rewards.
    pub remove_tag_price: Option<i64>,
    pub trash_resource_price: Option<i64>,
    pub basic_draw_rewards: [i64; 2],
    /// Remaining turn allowance independent of the current stack size.
    pub draw_limit: Option<usize>,
    pub trashable_access: bool,
    pub face: u8,
    pub identity: Option<PrintId>,
    /// Opaque physical copy. Identity offers use the same target key as
    /// installed abilities and may refer to a different face on this copy.
    pub identity_handle: String,
    pub identity_held: Box<[Card]>,
    /// Current public balances, including partially spent recurring credits.
    pub identity_counters: Counters,
    /// Visible per-turn uses in the order printed on the identity.
    pub identity_used: Vec<bool>,
    /// Has the Runner entered an encounter during this turn?
    pub encountered: bool,
    /// Extra copies received at setup, for the owner's card counts.
    pub opening_extras: Vec<PrintId>,
    pub distinct_actions: Option<DistinctActions>,
    /// Public use of the identity's first-net selection this turn.
    pub net_selection_used: bool,
    /// The announced incoming damage while a replacement is offered.
    pub pending_net: usize,
    pub scored: Vec<Card>,
    /// Active public replacements usable only for mandatory additional costs.
    pub forfeit_substitutes: usize,
    pub other: Vec<Card>,
    pub visible_hand: Vec<Card>,
    pub limit: i64,
    pub link: i64,
    pub core: u8,
    pub scored_this_turn: i64,
    /// Public prerequisite for responses to the previous Runner turn.
    pub last_successful_run: bool,
    /// Public evidence of a launch during this Runner turn, even after an exit.
    pub ran_this_turn: bool,
    /// At least one successful run so far, including remotes.
    pub successful_run: bool,
    /// Public play conditions and accounts, independent of any hidden grip.
    /// The v1 policy wire format carries only the signed cost modifier.
    #[serde(
        rename = "event_adjustment",
        serialize_with = "crate::runner::RunnerPrices::policy_adjustment"
    )]
    pub prices: crate::runner::RunnerPrices,
    /// Corp-only turn history for advancement costs that depend on
    /// any installation from HQ, including installations of other cards.
    pub installed_hq: bool,
    /// Corp-only first-install history, even if that copy has left play.
    pub installed_any: bool,
    pub stolen_last_turn: i64,
    /// Remote names announced on successful steals, without card or slot data.
    pub stolen_from: Vec<String>,
    pub steal_limits: StealLimits,
    /// The public, active identity. Blanked text grants no printed benefits.
    pub active_identity: Option<PrintId>,
    /// Effective public Current, never a removed or set-aside copy.
    pub active_current: Option<PrintId>,
    pub credits: i64,
    pub clicks: i64,
    pub points: i64,
    pub goal: i64,
    /// The live restriction affects whether the score ends the game, never
    /// the public threshold or the number of points earned.
    #[serde(skip)]
    pub point_win_blocked: bool,
    /// Physical counters available for removal and costs.
    pub tags: i64,
    pub additional_tags: i64,
    pub always_tagged: bool,
    pub bad_pub: i64,
    pub memory: i64,
    pub max_memory: i64,
    /// Fixed public contributions outside the projected rig. Keep the
    /// serialized policy contract on the live ordinary totals.
    #[serde(skip)]
    pub memory_supply: crate::runner::memory::Supply,
    pub deck: i64,
    pub hand_size: usize,
    pub discard: Vec<Card>,
}

impl Observation {
    /// An ordinary, indexed access can contribute to the observed top of
    /// R&D. Its index counts the entire breach, including root cards.
    pub fn indexed_rd(&self) -> bool {
        self.access_origin
            .is_some_and(|o| o.indexed_rd(self.access_total, self.run_bottom_access))
    }

    /// Walk every installed copy once, including hosted programs and Corp
    /// installs. A holding or a condition is not an installed card. Keep
    /// the seat's masks intact, even for children of a known card.
    pub fn installed_cards(&self) -> impl DoubleEndedIterator<Item = &Card> + Clone {
        self.server_rows()
            .chain(&self.rig)
            .flat_map(|card| card.installed_tree(None))
    }

    fn server_rows(&self) -> impl DoubleEndedIterator<Item = &Card> + Clone {
        self.servers.iter().flat_map(Server::rows)
    }

    /// The public attachment of this installation. Use its observer's
    /// host print to constrain a hidden candidate, never the live card.
    pub fn hosted_installation(&self, card: &Card) -> Option<simulation::Attachment<'_>> {
        card.hosted_side?;
        self.attachments()
            .find(|a| a.installed && a.card.uid == card.uid)
    }

    /// Card kind and protecting position differ for hosted ice. Skip
    /// targets whose ice status the viewer cannot establish.
    pub fn corp_targets<'a>(&'a self, site: &'a Server) -> impl Iterator<Item = (&'a Card, bool)> {
        use crate::Kind;
        site.ice
            .iter()
            .map(|p| (p, true))
            .chain(site.root_contents().filter_map(|p| {
                let ice = if let Some(id) = p.id.or(p.seen_id) {
                    id.card().kind == Kind::Ice
                } else if p.hosted_side.is_some() {
                    let a = self.hosted_installation(p)?;
                    if a.permits_corp_kind(Kind::Ice) && a.permits_corp_kind(Kind::Asset) {
                        return None;
                    }
                    a.permits_corp_kind(Kind::Ice)
                } else {
                    false
                };
                Some((p, ice))
            }))
    }

    /// Count observable ice for a proposed rez. A hidden installation
    /// on a known ice-only host identifies its kind, never its print.
    pub fn other_unrezzed_ice(&self, except: &str) -> usize {
        self.servers
            .iter()
            .flat_map(|s| self.corp_targets(s))
            .filter(|(p, ice)| *ice && !p.rezzed && p.uid != except)
            .count()
    }

    /// Installed Runner cards that retain their printed types, even if
    /// blanked. Keep the historical rig-first order. A program may be
    /// attached to ice that is itself hosted on a Corp installation.
    pub fn faceup_rig(&self, removed: Option<&str>) -> impl Iterator<Item = &Card> + Clone {
        self.rig
            .iter()
            .chain(self.server_rows().filter(|p| !p.hosted.is_empty()))
            .flat_map(move |card| card.installed_tree(removed))
            .filter(|p| p.faceup_runner_install())
    }

    pub fn damage_attempted(&self, kind: trace7_cards::behavior::Damage) -> bool {
        self.damage_attempts & crate::prevention::attempt_bit(kind) != 0
    }

    /// Only public counters and point history enter printed damage and tag
    /// instructions. A planned move changes physical tags, not modifiers.
    pub fn combat_facts(&self, physical: i64) -> trace7_cards::combat::Facts {
        let tags = self.runner.tags_with(physical);
        trace7_cards::combat::Facts {
            effective_tags: tags.effective,
            tagged: tags.tagged,
            scored: self.corp.scored_this_turn as i16,
            stolen: self.runner.stolen_last_turn as i16,
        }
    }
}

/// Carry the same visible restriction into projected scoring windows.
/// A forecast that removes the restriction needs a new position.
#[derive(Clone, Copy, Debug)]
pub struct PointGoal {
    pub target: i64,
    pub blocked: bool,
}

impl PointGoal {
    pub fn wins(self, total: i64) -> bool {
        total >= self.target && !self.blocked
    }
}

impl Player {
    pub fn point_goal(&self) -> PointGoal {
        PointGoal {
            target: self.goal,
            blocked: self.point_win_blocked,
        }
    }

    pub fn stop_payment(&self) -> Option<trace7_cards::selection::SitePayment> {
        crate::definition(self.active_identity?)?
            .ai
            .iter()
            .find_map(|hint| match *hint {
                trace7_cards::ai::Hint::TrashToStop(cost) => Some(cost),
                _ => None,
            })
    }

    pub fn forfeitable_agendas(&self) -> impl Iterator<Item = &Card> {
        self.scored.iter().filter(|p| {
            p.id.is_some_and(|id| trace7_cards::behavior::Scoring::for_print(id).forfeitable)
        })
    }

    /// A discount or an effect that requires an actual forfeiture must use
    /// `forfeitable_agendas` instead.
    pub fn forfeit_cost_capacity(&self) -> usize {
        self.forfeitable_agendas().count() + self.forfeit_substitutes
    }
}

#[derive(Clone, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Trace {
    pub runner_first: bool,
    /// A visible operation can only affect an absent installed target.
    pub empty_stake: bool,
    /// The visible instruction stakes only one preventable tag.
    pub single_tag: bool,
    /// An extra effect fires at this paid strength even on a failed trace.
    pub repeat_at: Option<i64>,
    pub restrict_access: bool,
    pub base: i64,
    pub link: i64,
    pub corp: Option<i64>,
    pub runner: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Psi {
    pub id: PrintId,
    pub uid: String,
    pub copied_from: Option<PrintId>,
    pub pool_locked: bool,
    pub available: [i64; 2],
    pub limit: i64,
    /// Installed cards already required to jack out during this run.
    pub exit_returns: usize,
}

#[derive(Clone, Default, Debug, Hash, PartialEq, serde::Serialize)]
pub struct Server {
    /// Revealed upgrades whose effect survives access trash until this run ends.
    pub lingering: Vec<PrintId>,
    pub marked: bool,
    pub id: String,
    pub ice: Vec<Card>,
    pub root: Vec<Card>,
}

impl Server {
    /// Occupancy, authored positions and projections which move an entire
    /// subtree use the direct slots. An access sees all root contents.
    pub fn root_slots(&self) -> &[Card] {
        &self.root
    }

    fn root_entry_mut(&mut self, uid: &str) -> Option<(&mut Vec<Card>, usize)> {
        fn find<'a>(cards: &'a mut Vec<Card>, uid: &str) -> Option<(&'a mut Vec<Card>, usize)> {
            if let Some(index) = cards.iter().position(|p| p.uid == uid) {
                return Some((cards, index));
            }
            cards.iter_mut().find_map(|p| find(&mut p.hosted, uid))
        }
        if uid.is_empty() || !self.root_contents().any(|p| p.uid == uid) {
            return None;
        }
        find(&mut self.root, uid)
    }

    /// Change an installed counter in a forecast without conflating
    /// an attachment with the host's position in the root.
    pub fn root_installation_mut(&mut self, uid: &str) -> Option<&mut Card> {
        let (cards, index) = self.root_entry_mut(uid)?;
        cards.get_mut(index)
    }

    /// Remove precisely this installation and its children when pricing
    /// a hypothetical withdrawal or trash. A child need not occupy a slot.
    pub fn remove_root_installation(&mut self, uid: &str) -> bool {
        let Some((cards, index)) = self.root_entry_mut(uid) else {
            return false;
        };
        cards.remove(index);
        true
    }

    /// Top-level entries only, in the same order as the board-wide traversal.
    pub fn rows(&self) -> impl DoubleEndedIterator<Item = &Card> + Clone {
        self.ice.iter().chain(&self.root)
    }

    /// Root membership follows the hosted installation tree. Only its
    /// top level supplies visible root slots.
    pub fn root_contents(&self) -> impl DoubleEndedIterator<Item = &Card> + Clone {
        self.root_slots().iter().flat_map(Card::corp_subtree)
    }

    /// All Corp installations here, including hosted ice that does not
    /// protect this server. Runner attachments never supply Corp effects.
    pub fn corp_installations(&self) -> impl DoubleEndedIterator<Item = &Card> + Clone {
        self.installations()
            .filter(|p| p.hosted_side != Some(Side::Runner))
    }

    /// Installed children contribute ongoing effects at this site even
    /// though only their ancestors occupy a server slot.
    pub(crate) fn installations(&self) -> impl DoubleEndedIterator<Item = &Card> + Clone {
        self.rows().flat_map(|p| p.installed_tree(None))
    }

    pub(crate) fn rezzed_non_ice(&self) -> impl Iterator<Item = &Card> {
        self.installations()
            .filter(|p| p.rezzed && p.id.is_some_and(|id| id.card().kind != crate::Kind::Ice))
    }

    /// A program can be on this server through a hosted piece of ice.
    /// Only the direct ice row counts for protection.
    pub fn has_installation(&self, uid: &str) -> bool {
        !uid.is_empty() && self.installations().any(|p| p.uid == uid)
    }
}

/// Strength before entering an encounter and the remaining change at entry.
/// An observation made inside the encounter already includes that change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrengthQuote {
    pub current: i64,
    pub encounter_delta: i64,
}

impl StrengthQuote {
    pub fn encountered(self) -> i64 {
        self.current + self.encounter_delta
    }
}

/// A faceup card remains in play independently of whether this viewer
/// knows the identity of its physical copy. Rezzed cards are faceup.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Orientation {
    Faceup,
    Facedown,
}

/// Active Corp only. Zero means this action already reached its threshold.
#[derive(Clone, Copy, Debug, Hash, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RefundWindow {
    pub advance: u8,
    pub install: u8,
}

/// Corp-only terms for protecting Archives at a future paid window.
/// The forecast must still account for R&D depletion and shared funds.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ArchiveRecovery {
    pub slots: u8,
    pub rez: i16,
    pub draws: usize,
}

#[derive(Clone, Default, Debug, Hash, PartialEq, serde::Serialize)]
pub struct Card {
    /// Visible text borrowed by an installation. Its physical print and
    /// counters stay on the owner. The v1 policy still uses physical prints.
    #[serde(skip)]
    pub borrowed_print: Option<PrintId>,
    pub archive_recovery: Option<ArchiveRecovery>,
    pub refund: Option<RefundWindow>,
    pub used: Vec<bool>,
    /// This installed breaker's public subtype change was used this turn.
    pub encounter_subtype_spent: bool,
    pub rez_cost: Option<i64>,
    /// Current access fee for an identifiable installed Corp card. Hidden
    /// slots cannot disclose a price or the existence of a trash option.
    pub trash_cost: Option<i16>,
    pub trash_blocked: bool,
    /// Minimum grip payment of a ready installed zero-credit trash tool.
    pub access_tool_grip: Option<u8>,
    pub cannot_score: bool,
    /// The underlying override is needed to reconstruct a simulated copy.
    pub score_value: Option<i16>,
    /// Effective contribution to the current score, including active modifiers.
    pub score_points: Option<i16>,
    /// The sleeve of a hosted card, independent of control of its host.
    pub hosted_side: Option<Side>,
    pub hosted_condition: Option<crate::visibility::HostedCondition>,
    pub id: Option<PrintId>,
    /// Known from a previous exposure. Suppressed by a rotated handle.
    pub seen_id: Option<PrintId>,
    pub uid: String,
    pub rezzed: bool,
    /// Present on installed and held cards. An owner may inspect their own
    /// facedown installs without gaining any of their printed abilities.
    pub orientation: Option<Orientation>,
    /// Archives eligibility depends on orientation. Its owner can see
    /// both kinds of card, so knowledge of the print is insufficient.
    pub facedown_in_archives: bool,
    pub installed_this_turn: bool,
    /// A live delayed effect returns this installation to the Runner stack.
    pub returns_to_stack: bool,
    /// This installation is scheduled for removal after discard.
    pub expires_after_discard: bool,
    /// Currently usable stealth credits, limited to this installed breaker.
    pub stealth: i64,
    /// Stealth available at the approach that this installation can initiate.
    pub redirect_funding: crate::pay::RedirectFunding,
    /// Paid central bonuses and the installed accounts available on arrival.
    pub access_funding: Box<[crate::pay::AccessFunding]>,
    pub suppressed: bool,
    /// Public assignment on a visible installed card, including when
    /// there was only one legal target and no decision was needed.
    pub marked_ice: Option<String>,
    /// Public choice made when this physical program was installed.
    pub declared: Option<trace7_cards::Class>,
    /// Public server assignment made by a scored or installed card.
    pub marked_server: Option<String>,
    /// Server classes excluded by this revealed program's prior use.
    pub blocked_servers: Vec<&'static str>,
    /// Installed children only, in their physical row order.
    pub hosted: Vec<Card>,
    /// Cards placed on a host without being installed. A facedown back
    /// preserves the slot, but only an authorized seat gets the print.
    pub held: Box<[Card]>,
    /// Runner-only, inactive stored cards eligible to be installed
    /// from this host and their quoted prices. These are not in the rig.
    pub stored: Vec<(PrintId, i16)>,
    /// Inactive cards on this host, visible only to the controlling Runner.
    pub stored_count: usize,
    pub strength: Option<i64>,
    /// Change from public modifiers if this visible ice enters an encounter.
    pub encounter_delta: i64,
    /// Already included above, expires after this run or encounter.
    pub temporary_strength: i64,
    /// Native forecasts need to distinguish the part that expires before
    /// the next layer from the part that survives to the end of this run.
    #[serde(skip)]
    pub encounter_strength: i64,
    #[serde(skip)]
    pub turn_strength: i64,
    #[serde(skip)]
    pub pump_profile: Option<crate::run::PumpProfile>,
    pub advancement: Option<i64>,
    /// A visible agenda whose own text varies with the board, Corp only.
    pub variable_requirement: Option<crate::corp::AdvancementRequirement>,
    /// Public server effects on an ice slot. The slot can be facedown.
    pub virtual_advancement: i16,
    pub counters: Counters,
    /// Primary classes supplied by an encounter or a hypothetical breaker route.
    pub ice_types: Option<Vec<&'static str>>,
    /// Complete current subtypes for visible ice whose printed list changed.
    pub modified_ice_types: Option<Box<[String]>>,
    pub subs: Vec<Row>,
}

impl Card {
    /// Faceup operations attached as conditions on this installation.
    /// An operation in storage has no effect even if its face is public.
    pub fn operation_conditions(&self) -> impl Iterator<Item = &Card> + Clone {
        self.held.iter().filter(|p| {
            p.hosted_condition.is_some()
                && p.id
                    .is_some_and(|id| id.card().kind == crate::Kind::Operation)
        })
    }

    /// For evaluating an installation and its modifiers. Portable
    /// addresses use the physical installed and held rows instead.
    pub fn active_children(&self) -> impl Iterator<Item = &Card> + Clone {
        self.hosted.iter().chain(self.operation_conditions())
    }

    pub fn has_active_children(&self) -> bool {
        !self.hosted.is_empty() || self.operation_conditions().next().is_some()
    }

    pub fn stored_cards(&self) -> impl Iterator<Item = &Card> + Clone {
        self.held.iter().filter(|p| p.hosted_condition.is_none())
    }

    /// Active contribution per Runner score card from this installation.
    /// A remembered or stored copy supplies no deduction.
    pub fn runner_point_tax(&self) -> i64 {
        self.rezzed_text()
            .and_then(trace7_cards::Definition::runner_point_tax)
            .map_or(0, i64::from)
    }

    /// All installations lost by the Corp if this host leaves play.
    pub fn corp_subtree(&self) -> impl DoubleEndedIterator<Item = &Card> + Clone {
        self.installed_tree(None)
            .filter(|p| p.hosted_side != Some(Side::Runner))
    }

    /// Include the host itself. Server occupancy and protection use only
    /// the direct entries in root and ice, never this traversal.
    fn installed_tree(
        &self,
        removed: Option<&str>,
    ) -> impl DoubleEndedIterator<Item = &Card> + Clone {
        fn collect<'a>(host: &'a Card, removed: Option<&str>, children: &mut Vec<&'a Card>) {
            for child in &host.hosted {
                if removed != Some(&child.uid) {
                    children.push(child);
                    collect(child, removed, children);
                }
            }
        }
        let root = (removed != Some(&self.uid)).then_some(self);
        let mut children = Vec::new();
        if let Some(card) = root {
            collect(card, removed, &mut children);
        }
        root.into_iter().chain(children)
    }

    /// At the projected encounter a proposed rez has its visible text.
    /// For an effect before the rez, check rezzed_text instead.
    pub fn can_lower_in_encounter(&self) -> bool {
        !self
            .live_text()
            .is_some_and(|d| d.modifiers.contains(&trace7_cards::Modifier::CannotLower))
    }

    /// The donor is a separate installation. Both the effect and a
    /// possible payment must use the same visible set of active holders.
    pub fn virus_donor<'a>(&self, rig: impl Iterator<Item = &'a Card>) -> Option<&'a Card> {
        crate::runner::virus_donor(
            self.id?,
            rig.filter(|p| !p.suppressed && p.uid != self.uid && p.counters.virus > 0)
                .filter_map(|p| Some((p.id?, p))),
        )
    }

    /// For an installed card or a proposed faceup install (no orientation yet).
    /// Knowing a facedown card's print does not give it any printed types.
    pub fn faceup_runner_install(&self) -> bool {
        self.orientation != Some(Orientation::Facedown)
            && self
                .id
                .or(self.seen_id)
                .is_some_and(|id| id.card().side == Side::Runner)
    }

    pub fn current_ice_types(&self) -> impl Iterator<Item = &str> {
        let current = self.modified_ice_types.as_deref().unwrap_or_else(|| {
            self.id
                .or(self.seen_id)
                .map_or(&[], |id| id.card().subtypes.as_slice())
        });
        let primary: Option<&[&str]> = self.ice_types.as_deref();
        current
            .iter()
            .map(String::as_str)
            .filter(move |name| {
                primary.is_none() || !matches!(*name, "barrier" | "code gate" | "sentry")
            })
            .chain(primary.into_iter().flatten().copied())
    }

    pub fn ice_has_type(&self, subtype: &str) -> bool {
        self.current_ice_types().any(|name| name == subtype)
    }

    /// Ice text counts both kinds. Only counters.advancement can be spent.
    pub fn ice_advancement(&self) -> i16 {
        self.counters
            .advancement
            .clamp(0, i64::from(i16::MAX))
            .saturating_add(i64::from(self.virtual_advancement))
            .clamp(0, i64::from(i16::MAX)) as i16
    }
}

#[derive(Clone, Default, Debug, Hash, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Counters {
    pub agenda: i64,
    pub credit: i64,
    pub power: i64,
    pub virus: i64,
    pub advancement: i64,
}

#[derive(Clone, Default, Debug, Hash, PartialEq, serde::Serialize)]
pub struct Run {
    /// Resolved run effects only. Server modifiers stay on their installations.
    #[serde(skip)]
    pub breaker_tax: i16,
    #[serde(skip)]
    pub asset_trash_tax: i16,
    /// Public installation handles whose break abilities are disabled for this run.
    /// Their other abilities and hosted cards are still available.
    pub break_locks: Vec<String>,
    /// The resolved instruction can identify its source. Both share visibility.
    pub instruction: Option<trace7_cards::Run>,
    /// The currently approached ice was rezzed on this approach.
    pub rezzed_on_approach: bool,
    pub source: Option<PrintId>,
    pub source_handle: Option<String>,
    pub virus_access: Option<usize>,
    pub phase: &'static str,
    pub server: String,
    pub position: usize,
    pub temporary: bool,
    pub ice_ahead: usize,
    pub ice: Option<Card>,
    /// Paid public bonuses for HQ and R&D during this run.
    pub central_access: [u16; 2],
    pub no_access: bool,
    pub no_steal: bool,
    /// Public run effect. A neutral arrival stays neutral after an upgrade leaves.
    pub prevent_success: bool,
    /// Includes earlier encounters in this attack.
    pub broke_subroutine: bool,
    pub no_spend: bool,
    pub credits: i64,
}

#[derive(Clone, Default, Debug, Hash, PartialEq, serde::Serialize)]
pub struct Row {
    /// Visible instruction after grants and replacements.
    pub passage: row::Passage,
    pub granted: bool,
    /// Public preview, including conditional stops. In contrast, the
    /// tactical estimate in `effect` can rule out a dormant stop.
    pub displayed_end: bool,
    /// A pure click loss has no cost after the Runner's last click.
    pub loses_clicks: bool,
    pub broken: bool,
    pub fired: bool,
    #[serde(serialize_with = "wire::effect")]
    pub effect: Consequence,
}

/// A quote can only use cards that the acting Runner can identify.
/// Legality and funding are checked again after paying any sacrifice.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Recovery {
    pub card: String,
    pub credits: i64,
    pub memory: i64,
    pub hosts: Vec<String>,
}

/// The acting Corp can still identify the specific copies reserved for
/// the current batch. The R&D remainder never identifies a deck card.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Sabotage {
    PickHq(crate::resource::Losses),
    FinishFromRd {
        terms: crate::resource::Losses,
        picked: Vec<String>,
    },
}

/// Additional rules terms belonging only to this legal choice. Row numbers
/// always index the visible encounter. No engine handles cross this boundary.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Interaction {
    /// Offer visible to the seat paying for the additional effect.
    ThreatPurchase(trace7_cards::orders::ThreatOffer),
    /// Finish the current batch, keeping all existing picks. Zero means
    /// submitting no cards. No card identity or future outcome is exposed.
    CommitSelection {
        selected: usize,
    },
    /// One further HQ selection or commitment of the remaining R&D losses.
    Sabotage(Sabotage),
    /// Two immediate consequences offered to this seat. Keep the selected
    /// branch explicit so a mode name or its position cannot change the choice.
    Alternatives {
        selected: trace7_cards::combat::Impact,
        other: trace7_cards::combat::Impact,
    },
    /// The acting Corp knows the card being put in the server. A fresh
    /// access can present the same exchange again only for some choices.
    SwapOnAccess {
        can_repeat: bool,
    },
    /// Legal installation sites and quoted credit prices for this offered
    /// print. Recomputed after each install in a sequence.
    InstallSites(Vec<(String, i16)>),
    /// Public score-area handle of the agenda exchanged for this pick.
    ExchangeStolen(String),
    /// This installation needs memory. Each listed legal replacement is
    /// sufficient on its own, using the same calculation as the review.
    ReleaseProgram(Vec<String>),
    Recover {
        trade: bool,
        programs: Vec<Recovery>,
    },
    /// The active player's actual payment, including a possible waiver of
    /// the additional cost when playing through another card.
    RecoverAgenda(trace7_cards::orders::TagPayment),
    /// Public targets of an installed program's rehosting instruction.
    /// The initiating card can differ from the program being moved.
    MoveHost {
        program: PrintId,
        targets: Vec<String>,
    },
    /// Membership in the printed clauses of a public partition.
    EffectsGroup(u8),
    /// The offered program pays a virus cost from its own counters or the
    /// shared pool. Only the player choosing the physical payer sees this.
    VirusPayment {
        on_source: bool,
    },
    /// The held card is visible to this chooser only during the grouped search.
    Search {
        first: Option<PrintId>,
    },
    /// The number increases both strength and the maximum rows. Fees
    /// increase the payment without increasing either benefit.
    CombinedPump {
        fee: i16,
    },
    ExtraBreak {
        eligible: Vec<usize>,
    },
    Bypass,
    Derez {
        effective: bool,
    },
    AccessCount,
    AccessFee,
    PaidAccess {
        server: trace7_cards::Central,
        /// Number of pile cards included without this purchase.
        covered: usize,
        /// Additional pile cards beyond the current public quota.
        extra: u8,
        /// Ordinary money left after the suggested payment.
        funds: i16,
    },
    GainCredits(i16),
    Draw(u8),
    /// Both answers quote the amount at stake. Accepting it is a
    /// separate choice, including outside a turn-start prompt.
    OptionalDraw(u8),
    OptionalSabotage(trace7_cards::economy::Sabotage),
    /// The actual selection instruction, including when another ice
    /// copied it. The public purpose alone does not distinguish costs.
    IcePick(trace7_cards::ice::Pick),
    /// Net counters placed on accepting a free optional reward.
    AddCounters(i16),
    /// Advancement is the effect even when the card's target menu
    /// supplies no optional pick purpose.
    PlaceAdvancement(u8),
    TrashForAccess {
        extra: i64,
    },
    /// This selection moves a card from HQ into R&D without a replacement draw.
    ShuffleFromHq,
}

/// What choosing this option would do, independent of its button label.
/// Monetary and click amounts use the same fields as paid actions.
#[derive(
    Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub enum Toll {
    Pay,
    Spend,
    LoseClicks(u8),
    LoseCredits(i16),
    Tags(u16),
    Damage(u8),
    MeatDamage(u16),
    CoreDamage(u8),
    Mill(u8),
    TrashCard,
    TrashProgram,
    EndRun,
}

impl Toll {
    fn damage(kind: trace7_cards::behavior::Damage, amount: u8) -> Self {
        use trace7_cards::behavior::Damage;
        match kind {
            Damage::Net => Self::Damage(amount),
            Damage::Core => Self::CoreDamage(amount),
            Damage::Meat => Self::MeatDamage(amount.into()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Steal {
    /// Net points on entry, before retaliation or later counter changes.
    pub points: i16,
    /// Cards required from grip, including net damage paid as a cost.
    pub cards: usize,
    pub corp_copies: usize,
    pub suppressed: bool,
}

/// Direct consequences and available follow-up choices of rezzing ice.
/// Subject handles and pending effect payloads stay inside the engine.
#[derive(Debug, Clone, Copy, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum IceRez {
    Tag(u16),
    Damage(u16),
    Gain(i16),
    LoseClicks(u8),
    Purge,
    MayTrashRunnerCard,
    MayTrashFromHq,
}

/// Terms of one offered rez, visible only to the acting Corp. No zone
/// pointer, callback, or unfiltered copy crosses the observation boundary.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rez {
    /// Credits already available on other cards for this purchase.
    pub funding: i16,
    /// Eligible reaction in the imminent window if this card is active.
    pub reaction: Option<trace7_cards::Event>,
    /// Eligible effects on the ice itself, before any encounter or bypass.
    pub ice: Vec<IceRez>,
    /// A first click and a basic credit action are distinct triggers.
    pub first_click_income: i16,
    /// An installed access can happen at a redirected destination.
    pub at_risk: bool,
    pub can_steal: bool,
    /// Printed damage that requires a rez, affordable after paying for it.
    pub access_damage: Option<trace7_cards::combat::RezzedDamage>,
    /// Total credit outlay for rezzing this support and the approached
    /// ice, if strictly cheaper than paying for the ice by itself.
    pub with_ice: Option<i64>,
}

/// Alternatives whose ordinary offer does not identify the destination,
/// payment source or exact benefit. All sources are visible handles.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub enum Alternative {
    CorpMode(&'static str),
    Memory {
        virus: i16,
        chess: i16,
        utility: i16,
    },
    IceSlot {
        server: String,
        position: usize,
    },
    Restrict(Option<&'static str>),
    Bottom(bool),
    Shuffle,
    Branch(bool),
    AccessTool {
        source: String,
        virus: bool,
    },
    KeepSub(usize),
    DeclineCopies {
        scope: crate::terms::DeclineScope,
        source: Option<String>,
    },
    /// Local to the otherwise identical anonymous offers in this decision.
    PrintCopy(usize),
}

/// A policy receives stable choice terms, independent of translated labels,
/// display grouping, signed keys, playbacks, or guessed action positions.
#[derive(Clone, Default, Debug, PartialEq, serde::Serialize)]
pub struct Offer {
    /// This one-credit allocation earns an unused installed reward in
    /// place of spending from the pool, without a known funding liability.
    pub funding_bonus: bool,
    /// Public payment and follow-up for this accepted breach replacement.
    #[serde(serialize_with = "wire::breach")]
    pub breach: Option<trace7_cards::selection::breach::Quote>,
    /// Typed public question of this exact card trigger. A focused face
    /// can also be the target of an unrelated reveal, toll or payment.
    pub question: Option<trace7_cards::TurnQuestion>,
    /// Prior uses this turn, for private Corp action-refund planning only.
    pub prior_actions: usize,
    /// Incremental loss at the next turn start from this Corp play.
    pub denied_runner_clicks: Option<u8>,
    pub card_pick: bool,
    /// The printed cost when ordering currently available preventions.
    pub prevention_cost: Option<trace7_cards::prevention::Cost>,
    /// This offer would retract a prior pick from the active batch.
    pub unselect: bool,
    pub trigger: bool,
    /// Distinguish instructions currently offered by one visible source.
    /// Never expose an occurrence counter from a private window.
    pub trigger_part: Option<(Option<trace7_cards::Event>, usize)>,
    /// Public grantor and optional print-scoped ability on that source.
    pub granted_by: Option<Box<(String, Option<usize>)>>,
    pub alternative: Option<Box<Alternative>>,
    pub deck_position: Option<usize>,
    pub kind: OfferKind,
    pub id: Option<PrintId>,
    pub card: Option<String>,
    pub server: Option<String>,
    pub mode: Option<String>,
    pub amount: Option<i64>,
    /// The acting player's own offer. Never contains a sealed stake
    /// belonging to the other seat, including during its guess.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contest: Option<crate::terms::Contest>,
    pub answer: Option<bool>,
    pub interaction: Option<Interaction>,
    pub pick_purpose: Option<PickPurpose>,
    pub access: Option<AccessKind>,
    pub access_source: bool,
    /// Optional tool activation versus the installed target's additional tax.
    pub trash_grip: u8,
    /// Cards drawn if this particular access tool trashes the target.
    pub trash_draw: u8,
    pub return_grip: u8,
    /// Minimum paid from the Runner's pool after eligible temporary credits.
    pub trash_pool_cost: Option<i64>,
    pub rez: Rez,
    pub trash_from_hq: usize,
    pub steal: Option<Steal>,
    pub toll: Option<Toll>,
    pub early_answer: bool,
    pub secondary: bool,
    pub play_warning: bool,
    pub empty_purge: bool,
    pub run_targets: Vec<String>,
    pub credit_cost: i64,
    pub click_cost: i64,
    /// Permanent print-scoped ID for a visible, directly offered ability.
    /// A grant sourced from another card has no ID on this print.
    pub ability_id: Option<usize>,
    /// A Current can carry another print's text without acquiring its ID.
    /// Keep the existing native selector and card handle on the physical card.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copied_ability: Option<(PrintId, usize)>,
    pub ability_mode: Option<&'static str>,
    pub dynamic_ability: Option<crate::terms::DynamicAbility>,
    pub ability_order: Option<u8>,
    pub auto_break: bool,
    pub break_quote: Option<Box<ObservedBreak>>,
    pub pump_strength: i64,
    /// Strength from completing the quoted pump and break sequence.
    #[serde(skip)]
    pub full_break_strength: i64,
    #[serde(skip)]
    pub boost_duration: Option<crate::run::BoostDuration>,
    pub counters_spent: i64,
    /// Subtype mask offered when an ice may gain a set of subtypes.
    pub ice_types: Option<u8>,
    /// What the actor is doing to the row, independent of the row's text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub_operation: Option<RowAction>,
    pub sub_index: Option<usize>,
    pub row: Row,
}

/// A seat can reason about the exact same rows and payment as the caller.
/// Only opaque encounter handles cross this boundary.
/// The public source already belongs to the containing offer.
pub type ObservedBreak = crate::terms::BreakQuote<(), String, String>;

impl Offer {
    /// The Runner may want to compare both outcomes, but only click_cost
    /// is a price that must be affordable before selecting the answer.
    pub fn click_impact(&self) -> i64 {
        self.click_cost
            + match self.toll {
                Some(Toll::LoseClicks(n)) => i64::from(n),
                _ => 0,
            }
    }

    /// A refusal for one card, one encounter or several simultaneous
    /// trashes never authorizes a policy to skip a different scope.
    pub fn decline_scope(&self) -> Option<crate::terms::DeclineScope> {
        match self.alternative.as_deref()? {
            Alternative::DeclineCopies { scope, .. } => Some(*scope),
            _ => None,
        }
    }

    /// Minimum ordinary pool spend, before any optional additional cost
    /// (such as forfeiting a scored agenda for a different price).
    pub fn rez_pool_cost(&self) -> i64 {
        (self.credit_cost - i64::from(self.rez.funding)).max(0)
    }

    pub fn advances_target(&self) -> bool {
        matches!(self.interaction, Some(Interaction::PlaceAdvancement(_)))
            || self.pick_purpose == Some(PickPurpose::Advance)
    }

    pub fn direct_ability(&self) -> Option<&'static trace7_cards::Ability> {
        let (print, index) = self
            .copied_ability
            .or_else(|| Some((self.id?, self.ability_id?)))?;
        crate::definition(print)?.ability(index)
    }

    /// Resolve an initiating action by its printed ability identity. A
    /// destination prompt instead uses the already resolved instruction.
    pub fn run_start(&self) -> Option<trace7_cards::RunStep> {
        match self.kind {
            OfferKind::Play => crate::definition(self.id?)?.play_runs().next(),
            OfferKind::Ability => self.direct_ability()?.runs().next(),
            _ => None,
        }
    }

    pub fn direct_break(&self) -> Option<&ObservedBreak> {
        self.break_quote
            .as_deref()
            .filter(|q| q.pump.is_none() && q.max > 0)
    }

    /// Portable instructions use a printed mode first, then the role of
    /// this activation. An ability with a follow-up break is still a pump.
    pub fn playback_ability_mode(&self) -> Option<&'static str> {
        use crate::terms::DynamicAbility;
        self.ability_mode.or_else(|| match self.dynamic_ability {
            Some(DynamicAbility::Pump) => Some("pump"),
            Some(DynamicAbility::Break) => Some("break"),
            None => self.direct_break().map(|_| "break"),
        })
    }
}

/// The ordered prefix that this seat actually learned. No physical handles,
/// unknown values or private cursor for the opposing player leave the game.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StackObservation {
    pub top: Vec<PrintId>,
    pub cursor: u64,
}
