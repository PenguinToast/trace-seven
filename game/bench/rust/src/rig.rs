//! Native Runner installations, click actions, triggers and paid windows.
use crate::catalog::{Kind, Side, card};
#[cfg(feature = "catalog-probe")]
use crate::catalog_probe::capacity::modifiers;
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use crate::run::InstalledSource;
use serde_json::{Value, json};

pub(crate) mod baker;
pub(crate) mod breach_tools;
mod challenge;
mod trash;
pub(crate) use trash::{event_trashed, resolve_removals, settle_trash};
mod turn;
mod upkeep;
pub(crate) use challenge::{Stop, outer_pass};
pub(crate) mod companions;
pub(crate) mod credits;
pub(crate) mod draw;
pub(crate) mod economy;
mod equipment;
pub(crate) mod fire;
pub(crate) mod heap;
pub(crate) mod hosts;
use hosts::remove_modifier;
mod install;
mod nested;
pub(crate) mod run_end;
mod run_success;
#[cfg(test)]
pub(crate) use nested::after_install as resume_paid_install;
pub(crate) use nested::{effect_memory, encounter_memory};
pub(crate) use run_success::success;
#[cfg(test)]
pub(crate) use run_success::test_success;
pub(crate) mod offers;
mod plan;
pub(crate) mod replacement;
pub(crate) mod resources;
mod safecracker;
pub(crate) mod spree;
pub(crate) mod tags;
pub(crate) mod untag;
mod window;
pub(crate) use draw::{bahia_draw, draw, draw_success, turn_end, vic};
pub(crate) use hosts::purge;
pub(crate) use turn::{action_end, runner_start};
#[cfg(test)]
pub(crate) use turn::{test_runner_start, test_turn_end};
pub(crate) mod programs;
pub use economy::event;
pub(crate) use economy::finish as finish_draw_event;
pub use equipment::{before_action, played};

#[derive(Clone, Debug)]
pub struct Installed {
    // Referee-only. Copies of one print can enter play on the same turn.
    pub(crate) instance: u32,
    pub id: CardId,
    pub host: Option<crate::servers::Site>,
    pub installed: u32,
    // Snapshot the fixed boost. Removing its source will not undo it.
    pub(crate) install_strength: i16,
    pub(crate) copies: u8,
    // Faceup cards held outside both the grip and the installed rig.
    pub(crate) extra_hosts: Vec<CardId>,
    pub(crate) flipped: u8,
    pub(crate) equipped: Option<u32>,
    pub credit: i16,
    pub advancement: u8,
    // A depleted advancement counter is visible even when its value is zero.
    pub(crate) spent_advancement: bool,
    pub virus: Option<u16>,
    pub power: Option<u16>,
    pub used: Option<u32>,
    pub(crate) cupellation: Option<CardId>,
    // Reference an installed ICE instance, never an address or a hidden print.
    pub(crate) boomerang: Option<u32>,
}

/// An installation, independent of its current slot or printed abilities.
/// Both matched sources and inert targets follow this copy through removals.
/// Only sources must still be active when their listener fires.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RigTarget(pub(crate) u32);

impl Installed {
    pub(crate) fn target(&self) -> RigTarget {
        RigTarget(self.instance)
    }
}

impl RigTarget {
    pub(crate) fn slot(self, g: &Game) -> Option<usize> {
        g.rig.pieces.iter().position(|p| p.target() == self)
    }
}

/// Keep the owner of the install through host, memory and payment prompts.
/// A successful-run ability does not belong to a run event that happens to
/// be resolving at the same time.
#[derive(Clone, Copy, Debug)]
enum InstallRequest {
    Click(usize),
    Event(CardId),
    Ability,
    Success,
}

#[derive(Clone, Debug)]
struct PendingProgram {
    id: CardId,
    credit: i16,
    resume: Phase,
    cost: i16,
    discount: i16,
    request: InstallRequest,
    host: Option<crate::servers::Site>,
    // The incoming card enters the play area before replacement costs.
    // Later removals belong after it, even during a paused payment.
    removed_before: usize,
    // Hold the original rig positions until all trash selections are complete.
    trash: Vec<usize>,
}

impl PendingProgram {
    fn fits(&self, rig: &Rig) -> bool {
        let freed: u8 = self
            .trash
            .iter()
            .filter_map(|&i| card(rig.pieces[i].id).memory)
            .sum();
        rig.memory() - freed + card(self.id).memory.unwrap_or(0) <= rig.max_memory()
    }

    fn eligible(&self, g: &Game, i: usize) -> bool {
        if card(g.rig.pieces[i].id).kind != Kind::Program
            || self.trash.contains(&i)
            || g.rig.nested.attaching == Some(i)
        {
            return false;
        }
        let available = credits::money(g, credits::Purpose::Install(self.id)) + self.discount;
        plan::affordable(
            g,
            self.id,
            available,
            g.rig.nested.attaching,
            &self.trash,
            Some(i),
        )
    }

    fn has_target(&self, g: &Game) -> bool {
        (0..g.rig.pieces.len()).any(|i| self.eligible(g, i))
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Charge {
    Optional,
    Trashed(Option<usize>),
}

#[derive(Default, Clone, Debug)]
pub struct Rig {
    #[cfg(feature = "catalog-probe")]
    pub(crate) identity_mu: u8,
    next_instance: u32,
    pub pieces: Vec<Installed>,
    muted: Vec<(usize, u32)>,
    pub(crate) funding: Option<credits::Allocation>,
    safecracker: Option<usize>,
    spree: Option<spree::Pending>,
    baker: Option<&'static str>,
    ability_payment: Option<(usize, credits::Activation)>,
    pub(crate) first_event: Option<u32>,
    pub(crate) first_event_trash: Option<u32>,
    pub(crate) fire_start: Option<(CardId, Option<usize>)>,
    pending_trash: Option<trash::Deferred>,
    pub(crate) hardware_in_run: Option<u32>,
    pub(crate) shackleton: Option<crate::servers::Site>,
    pub(crate) pending_break: Option<crate::breakers::PendingBreak>,
    pub(crate) break_window: Option<crate::breakers::BreakWindow>,
    offer: Option<offers::Offer>,
    tag: Option<tags::Pending>,
    arissana_used: Option<u32>,
    pub(crate) run_source: Option<usize>,
    pending_run: Option<PendingRun>,
    stargate: Option<usize>,
    tool: Option<breach_tools::Prompt>,
    last_purge: Option<u32>,
    pub(crate) run_click: Option<u32>,
    conduit_at_end: Option<usize>,
    pub(crate) lampades: Option<usize>,
    pub(crate) hosting_access: Option<usize>,
    installs: Vec<install::Frame>,
    upkeep: Option<usize>,
    window: Option<window::Choice>,
    // Runner-private event, valid until the next choice. The compact
    // pilot has no log channel and never sees these deck positions.
    pub(crate) inspected: [Option<CardId>; 2],
    pending: Option<PendingProgram>,
    grip_trash: Vec<usize>,
    first_program: Option<u32>,
    first_virus: Option<u32>,
    sabotage_picks: Vec<usize>,
    first_hardware: Option<u32>,
    first_grip: Option<u32>,
    pub(crate) carnivore: Option<(usize, Option<usize>)>,
    buffer: Option<(CardId, Phase)>,
    trashed_program: Option<u32>,
    trashed_own: Option<u32>,
    basic_draw: Option<u32>,
    first_run_event: Option<u32>,
    first_run: Option<u32>,
    pub(crate) first_encounter: Option<u32>,
    first_rd_run: Option<u32>,
    challenge: Option<challenge::Choice>,
    pending_stop: Option<Stop>,
    upkeep_choice: Option<upkeep::Choice>,
    pub(crate) ice_rez: Option<u32>,
    pub(crate) stolen_at: Option<u32>,
    pub(crate) next_main: usize,
    pub(crate) first_hq_breach: Option<u32>,
    pub(crate) charge: Option<(CardId, Phase, Charge)>,
    hosting: Option<usize>,
    rehost: Option<usize>,
    drawing: Option<draw::Selection>,
    audrey: Option<(usize, Phase)>,
    madani: Vec<CardId>,
    pub(crate) bling: Vec<CardId>,
    pub(crate) nested: nested::State,
    az_discount: Option<u32>,
    companion: Option<u32>,
    first_success: Option<u32>,
    ryo_at: Option<u32>,
    pub(crate) outer_broken: Option<u32>,
    pub(crate) weak_broken: Option<u32>,
    mark_ended: Option<u32>,
    mark_success: Option<u32>,
    first_trash: Option<u32>,
    spent_installed: Option<u32>,
    first_resource: Option<u32>,
    // The first resource action can install (or trash) Juli before its
    // action trigger. Look up the live listener only when the action ends.
    pending_resource: bool,
    first_root: Option<u32>,
    shelter_pending: bool,
    // Bankhar marks a public server on the current turn, never a hidden ice.
    pub(crate) bankhar: Option<(u32, &'static str)>,
    resource_choice: Option<usize>,
    untag: Option<untag::Removal>,
    pub successful_centrals: u8,
    attempted_centrals: u8,
    fresh_centrals: u8,
    pub stole: bool,
    pub trashed: bool,
}

const HQ: u8 = 1;
const RD: u8 = 2;
const ARCHIVES: u8 = 4;
const ALL: u8 = HQ | RD | ARCHIVES;

fn central(server: &str) -> u8 {
    match server {
        "hq" => HQ,
        "rd" => RD,
        "archives" => ARCHIVES,
        _ => 0,
    }
}

/// A committed ability survives losing its installation during payment.
/// Only run_source grants "this run" effects to a live piece.
#[derive(Clone, Copy, Debug)]
struct PendingRun {
    server: &'static str,
    source: InstalledSource,
    cost: RunCost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunCost {
    Tag,
    Toll,
}

impl Rig {
    pub(crate) fn paying_run_tag(&self) -> bool {
        self.pending_run.is_some_and(|r| r.cost == RunCost::Tag)
    }

    fn toll(&self) -> Option<PendingRun> {
        self.pending_run.filter(|r| r.cost == RunCost::Toll)
    }

    fn detached_toll(&self) -> Option<InstalledSource> {
        self.toll()
            .filter(|_| self.run_source.is_none())
            .map(|r| r.source)
    }

    pub fn note_run(&mut self, server: &str) {
        // Red Team remembers the legal targets at initiation, before any redirect.
        self.fresh_centrals = ALL & !self.attempted_centrals;
        self.attempted_centrals |= central(server);
    }

    /// Only a run initiated by the specific copy of Conduit gets extra accesses.
    pub fn bonus_access(&self) -> usize {
        self.run_source
            .map(|i| &self.pieces[i])
            .filter(|p| card(p.id).id == "conduit")
            .and_then(|p| p.virus)
            .unwrap_or(0) as usize
    }

    pub fn all_centrals(&self) -> bool {
        self.successful_centrals == ALL
    }

    pub fn hq_success(&self) -> bool {
        self.successful_centrals & HQ != 0
    }

    pub fn purge(&mut self) {
        for p in &mut self.pieces {
            if p.virus.is_some() {
                p.virus = Some(0);
            }
        }
    }

    pub fn memory(&self) -> u8 {
        self.pieces.iter().filter_map(|p| card(p.id).memory).sum()
    }

    pub(crate) fn muted(&self, slot: usize, serial: u32) -> bool {
        self.muted
            .iter()
            .any(|&(i, end)| slot == i && end >= serial)
    }

    /// Active text only. Muting leaves the physical card, its type, hosted
    /// cards, and counters in play, so never use this to enumerate targets.
    pub(crate) fn active(&self, serial: u32) -> impl Iterator<Item = (usize, &Installed)> {
        self.pieces
            .iter()
            .enumerate()
            .filter(move |&(i, _)| !self.muted(i, serial))
    }

    pub(crate) fn active_count(&self, serial: u32, name: &str) -> usize {
        self.active(serial)
            .filter(|(_, p)| card(p.id).id == name)
            .count()
    }

    pub fn hand_limit(&self, serial: u32) -> usize {
        5 + self
            .active(serial)
            .map(|(slot, p)| match card(p.id).id.as_str() {
                "hackerspace"
                    if ["companion", "connection"].iter().all(|t| {
                        self.nested
                            .children(slot)
                            .any(|i| programs::matches(self.pieces[i].id, t))
                    }) =>
                {
                    2
                }
                "t400_memory_diamond" | "supercorridor" => 1,
                "marrow" => 3,
                "hippocampic_mechanocytes" => p.power.unwrap_or(0) as usize,
                #[cfg(feature = "catalog-probe")]
                _ => modifiers(p.id).map_or(0, |m| m.rig_hand()),
                #[cfg(not(feature = "catalog-probe"))]
                _ => 0,
            })
            .sum::<usize>()
    }

    pub fn base_clicks(&self) -> u8 {
        4 + u8::from(
            self.pieces
                .iter()
                .any(|p| card(p.id).id == "basilar_synthgland_2kvj"),
        )
    }

    pub fn max_memory(&self) -> u8 {
        let base = 4;
        #[cfg(feature = "catalog-probe")]
        let base = base + self.identity_mu;
        base + self
            .pieces
            .iter()
            .map(|p| equipment::memory(p.id))
            .sum::<u8>()
    }

    pub fn has_kind(&self, kind: Kind) -> bool {
        self.pieces.iter().any(|p| card(p.id).kind == kind)
    }

    pub fn program_id(&self) -> Option<CardId> {
        self.pending.as_ref().map(|p| p.id)
    }

    /// Faceup, uninstalled cards shown beneath their host in the acting view.
    pub(crate) fn faceup_hosted<'a>(&'a self, host: &'a Installed) -> &'a [CardId] {
        if !self.bling.is_empty() && card(host.id).id == "bling" {
            &self.bling
        } else if !self.madani.is_empty() && card(host.id).id == "madani" {
            &self.madani
        } else if !host.extra_hosts.is_empty() {
            &host.extra_hosts
        } else {
            host.cupellation.as_slice()
        }
    }

    pub(crate) fn pending_host(&self) -> Option<(CardId, crate::servers::Site)> {
        self.pending
            .as_ref()
            .and_then(|p| p.host.map(|h| (p.id, h)))
    }

    pub(crate) fn removed_before_install(&self) -> Option<usize> {
        self.pending.as_ref().map(|p| p.removed_before)
    }

    pub(crate) fn other_program(&self) -> Option<CardId> {
        self.pending
            .as_ref()
            .filter(|p| p.host.is_none() && self.nested.attaching.is_none())
            .map(|p| p.id)
    }

    pub fn program_focus(&self) -> Value {
        self.program_id()
            .map_or(Value::Null, |id| json!({"id":card(id).id}))
    }

    pub fn projection(&self) -> Value {
        self.pieces
            .iter()
            .map(|p| {
                let c = card(p.id);
                let mut row = json!({"id": c.id});
                if let Some(strength) = c.strength {
                    row["strength"] = json!(strength);
                }
                // The engine retains a zero counter after withdrawing the last credit.
                if p.credit > 0
                    || c.id == "penumbral_toolkit"
                    || credits::recurring(&c.id).is_some()
                    || (p.used.is_some()
                        && matches!(
                            c.id.as_str(),
                            "pennyshaver"
                                | "smartware_distributor"
                                | "telework_contract"
                                | "mystic_maemi"
                                | "trickster_taka"
                                | "paladin_poemu"
                                | "fencer_fueno"
                                | "touchstone"
                                | "methuselah"
                                | "debbie_downtown_moreira"
                                | "urban_art_vernissage"
                        ))
                {
                    row["counters"] = json!({"credit": p.credit});
                }
                if let Some(virus) = p.virus {
                    row["counters"]["virus"] = json!(virus);
                }
                if let Some(power) = p.power {
                    row["counters"]["power"] = json!(power);
                }
                if p.advancement > 0 || p.spent_advancement {
                    row["counters"]["advancement"] = json!(p.advancement);
                }
                if p.copies > 0 {
                    row["hosted"] = Value::Array(
                        (0..p.copies)
                            .map(|i| {
                                if i < p.flipped {
                                    json!({"id":c.id,"facedown":true})
                                } else {
                                    json!({"id":c.id})
                                }
                            })
                            .collect(),
                    );
                }
                let cards = self.faceup_hosted(p);
                if !cards.is_empty() {
                    row["hosted"] =
                        Value::Array(cards.iter().map(|&id| json!({"id":card(id).id})).collect());
                }
                row
            })
            .collect()
    }

    /// Hosted agendas remain faceup. Their current advancement requirement
    /// can depend on the Runner's grip, tags or core damage.
    pub(crate) fn visible_rig(&self, game: &Game) -> Value {
        let mut rows = self.projection();
        for (slot, host) in self.pieces.iter().enumerate() {
            for (j, &id) in self.faceup_hosted(host).iter().enumerate() {
                if let Some(n) = crate::servers::requirement(game, id) {
                    rows[slot]["hosted"][j]["advancement"] = json!(n);
                }
            }
        }
        rows
    }

    pub fn limit_used(&self, p: &Installed, serial: u32) -> bool {
        match card(p.id).id.as_str() {
            "telework_contract"
            | "abaasy"
            | "bukhgalter"
            | "makler"
            | "orca"
            | "baker"
            | "stargate"
            | "cordyceps"
            | "pelangi"
            | "eru_ayase_pessoa"
            | "madani"
            | "paules_cafe"
            | "carnivore"
            | "the_artist"
            | "hannah_wheels_pilintra" => p.used == Some(serial),
            "buffer_drive" => self.first_grip == Some(serial),
            "swift" => self.first_run_event == Some(serial),
            "knickknack_obrian" => self.first_run == Some(serial),
            "pan_weave" | "detente" => self.hq_success(),
            "zenit_chip_jz_2mj" => self.successful_centrals != 0,
            "dzmz_optimizer" | "lilypad" => self.first_program == Some(serial),
            "masterwork_v37" => self.first_hardware == Some(serial),
            "verbal_plasticity" => self.basic_draw == Some(serial),
            "keiko" => self.companion == Some(serial),
            "touchstone" => self.first_event == Some(serial),
            "aniccam" => self.first_event_trash == Some(serial),
            "the_back" => self.hardware_in_run == Some(serial),
            "dreamnet" | "nga" | "world_tree" => self.first_success == Some(serial),
            "info_bounty" => self.mark_ended == Some(serial),
            "virtuoso" => self.mark_success == Some(serial),
            "sipa" => self.outer_broken == Some(serial),
            "the_tungsten_tailor" => self.weak_broken == Some(serial),
            "cacophony" => self.first_trash == Some(serial) || self.stolen_at == Some(serial),
            "avgustina_ivanovskaya" | "the_nihilist" => self.first_virus == Some(serial),
            "solidarity_badge" | "demolisher" => self.first_trash == Some(serial),
            "juli_moreira_lee" => self.first_resource == Some(serial),
            "lago_paranoa_shelter" => self.first_root == Some(serial),
            _ => false,
        }
    }
}

const RUNNER: usize = Side::Runner as usize;

pub(crate) fn run_start(
    g: &mut Game,
    window: &mut crate::reactions::Window,
) -> Result<(), &'static str> {
    use crate::reactions::{RunStart::*, Source, triggers};

    // Capture occurrences before either side resolves an effect. An earlier
    // trigger can add a charge target, draw hardware or remove a listener.
    let first = g.rig.first_run.replace(g.serial) != Some(g.serial);
    if g.run.as_ref().is_some_and(|r| r.server == "rd")
        && g.rig.first_rd_run.replace(g.serial) != Some(g.serial)
        && triggers(g.identities[RUNNER]).run_start == Some(Padma)
    {
        window.push(Source::identity(g, Side::Runner), "runStart", |g, _| {
            if g.rig.pieces.iter().any(|p| p.power.unwrap_or(0) > 0) {
                g.rig.charge = Some((g.identities[RUNNER], Phase::Initiation, Charge::Optional));
                g.phase = Phase::RigChoice;
            }
            Ok(())
        });
    }
    for (i, p) in g.rig.active(g.serial) {
        let listen = match triggers(p.id).run_start {
            Some(SideHustle | Masterwork | Methuselah) => true,
            Some(Knickknack | QLoop) => first,
            Some(_) => return Err("Unexpected installed Runner runStart listener"),
            None => false,
        };
        if listen {
            window.push(Source::rig(g, i)?, "runStart", run_start_ability);
        }
    }
    if g.resolving
        .is_some_and(|id| triggers(id).run_start == Some(WindowOfOpportunity))
    {
        window.push(Source::event(g)?, "runStart", |g, _| {
            window::start(g);
            Ok(())
        });
    }
    Ok(())
}

fn run_start_ability(g: &mut Game, a: Action) -> Result<(), &'static str> {
    use crate::reactions::{RunStart::*, triggers};
    let i = a.rig.ok_or("Missing run-start installation")?;
    let p = &mut g.rig.pieces[i];
    match triggers(p.id).run_start {
        Some(QLoop) => upkeep::preview(g, i),
        Some(Knickknack) => nested::knickknack(g, i),
        Some(Methuselah) => {
            if g.deal
                .runner
                .hand
                .iter()
                .any(|&id| card(id).kind == Kind::Hardware)
            {
                g.rig.resource_choice = Some(i);
                g.phase = Phase::RigChoice;
            }
        }
        Some(Masterwork) => offers::masterwork(g, i),
        Some(SideHustle) => {
            p.credit += 1;
            if p.credit >= 6 {
                g.credits[RUNNER] += p.credit;
                trash_source(g, i);
                return draw::run_start(g);
            }
        }
        _ => return Err("Unknown run-start listener"),
    }
    Ok(())
}

fn az_applies(g: &Game, id: CardId) -> bool {
    let c = card(id);
    card(g.identities[RUNNER]).id == "az_mccaffrey_mechanical_prodigy"
        && (c.kind == Kind::Hardware || c.subtypes.iter().any(|s| s == "job" || s == "connection"))
}

pub fn price(g: &Game, id: CardId) -> i16 {
    install_price(g, id, true)
}

/// Apply event discounts consistently to the hand menu and actual payment.
pub(crate) fn event_price(g: &Game, id: CardId) -> Option<i16> {
    let c = card(id);
    let mut price = c.cost?;
    if c.id == "tailgate" {
        price -= g.servers.iter().next().unwrap().ice.len() as i16;
    }
    if g.rig.pieces.iter().any(|p| card(p.id).id == "ghosttongue") {
        price -= 1;
    }
    Some(price.max(0))
}

fn install_price(g: &Game, id: CardId, count_breakers: bool) -> i16 {
    let c = card(id);
    let mut cost = c.cost.unwrap_or(0);
    // Success flags also serve Public Trail and Digital Rights Management
    // next turn. Neither install discount lasts that long.
    let success_this_turn = g.active == Side::Runner && g.success;
    if c.id == "penumbral_toolkit" && success_this_turn && g.rig.hq_success() {
        cost -= 2;
    }
    if c.kind == Kind::Program {
        if c.id == "carmen" && success_this_turn {
            cost -= 2;
        }
        for p in &g.rig.pieces {
            let installed = card(p.id);
            if installed.id == "dzmz_optimizer" && g.rig.first_program != Some(g.serial) {
                cost -= 1;
            }
            if count_breakers
                && c.id == "principia"
                && installed.subtypes.iter().any(|s| s == "icebreaker")
            {
                cost -= 1;
            }
        }
    } else if g.rig.az_discount != Some(g.serial)
        && az_applies(g, id)
        && !crate::identity::text(g, Side::Runner).is_empty()
    {
        cost -= 1;
    }
    cost.max(0)
}

// Mirror searchAndInstall for both events and installed programs. Only
// the private slot distinguishes duplicate prints. Skipping "Shuffle only"
// would disclose the absence of a legal target and advance chance too soon.
pub(crate) fn private_install(out: &mut Vec<Action>) {
    out.sort_by_key(crate::menu::search_key);
    out.push(Action {
        kind: "choice",
        mode: Some("decline"),
        purpose: Some("install"),
        ..Default::default()
    });
}

pub fn can_install(g: &Game, id: CardId) -> bool {
    can_pay_install(g, id, credits::money(g, credits::Purpose::Install(id)))
}

pub fn can_install_discount(g: &Game, id: CardId, discount: i16) -> bool {
    discount >= 0
        && matches!(
            card(id).kind,
            Kind::Resource | Kind::Hardware | Kind::Program
        )
        && can_pay_install(
            g,
            id,
            credits::money(g, credits::Purpose::Install(id)) + discount,
        )
}

fn hackerspace(g: &Game, id: CardId) -> impl Iterator<Item = usize> + '_ {
    let eligible = card(id).unique
        && card(id).kind == Kind::Resource
        && (programs::matches(id, "connection") || programs::matches(id, "companion"));
    g.rig.pieces.iter().enumerate().filter_map(move |(i, p)| {
        (eligible && card(p.id).id == "hackerspace" && !muted(g, i)).then_some(i)
    })
}

fn can_pay_install(g: &Game, id: CardId, available: i16) -> bool {
    if card(id).id == "time_bomb" && (g.active != Side::Runner || g.rig.successful_centrals == 0) {
        return false;
    }
    plan::affordable(
        g,
        id,
        available + i16::from(hackerspace(g, id).next().is_some()),
        g.rig.nested.attaching,
        &[],
        None,
    )
}

pub fn install(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = a.hand.ok_or("Missing Runner install slot")?;
    let id = *g
        .deal
        .runner
        .hand
        .get(slot)
        .ok_or("Bad Runner install slot")?;
    if g.side != Side::Runner
        || a.kind != "play"
        || a.id != Some(id)
        || a.server.is_some()
        || g.rig.pending.is_some()
    {
        return Err("Invalid Runner install");
    }
    let cost = price(g, id);
    if g.clicks[RUNNER] == 0 || !can_install(g, id) || a.credit_cost != Some(cost) {
        return Err("Unaffordable or stale Runner install");
    }
    begin_install(g, id, InstallRequest::Click(slot), 0)
}

/// The caller has removed this card from grip/heap, but the event stays
/// resolving through any program replacement choices.
pub fn install_from_effect(g: &mut Game, id: CardId, discount: i16) -> Result<(), &'static str> {
    let event = g.resolving.ok_or("Missing Runner install event")?;
    if g.rig.pending.is_some() || g.side != Side::Runner || !can_install_discount(g, id, discount) {
        return Err("Invalid discounted Runner install");
    }
    begin_install(g, id, InstallRequest::Event(event), discount)
}

fn begin_install(
    g: &mut Game,
    id: CardId,
    request: InstallRequest,
    discount: i16,
) -> Result<(), &'static str> {
    let c = card(id);
    let credit = match c.id.as_str() {
        name if let Some(n) = credits::recurring(name) => n,
        "debbie_downtown_moreira" => {
            if g.points.iter().any(|&n| n >= 4) {
                2
            } else {
                0
            }
        }
        "penumbral_toolkit" => 4,
        "touchstone" | "the_back" => 0,
        "fencer_fueno" => 0,
        "telework_contract" => 9,
        "red_team" => 12,
        "daily_casts" => 8,
        "open_market" => 6,
        "side_hustle" => 1,
        "docklands_pass"
        | "aniccam"
        | "rotary"
        | "world_tree"
        | "cataloguer"
        | "heliamphora"
        | "light_the_fire"
        | "t400_memory_diamond"
        | "dr_nuka_vrolyck"
        | "fermenter"
        | "gourmand"
        | "rezeki"
        | "coalescence"
        | "self_modifying_code"
        | "simulchip"
        | "gachapon"
        | "paules_cafe"
        | "the_wizards_chest"
        | "the_twinning"
        | "pennyshaver"
        | "keiko"
        | "dreamnet"
        | "friend_of_a_friend"
        | "rent_rioters"
        | "solidarity_badge"
        | "valentina_ferreira_carvalho"
        | "time_bomb"
        | "juli_moreira_lee"
        | "airbladex_jsrf_ed"
        | "smartware_distributor"
        | "verbal_plasticity"
        | "dzmz_optimizer"
        | "leech"
        | "alarm_clock"
        | "amanuensis"
        | "audrey_v2"
        | "arruaceiras_crew"
        | "avgustina_ivanovskaya"
        | "the_nihilist"
        | "asmund_pudlat"
        | "urban_art_vernissage"
        | "jeitinho"
        | "underdome_irregulars"
        | "cacophony"
        | "baker"
        | "basilar_synthgland_2kvj"
        | "backstitching"
        | "climactic_showdown"
        | "baklan_bochkin"
        | "flip_switch"
        | "lucky_charm"
        | "banner"
        | "pressure_spike"
        | "info_bounty"
        | "sipa"
        | "stick_and_poke"
        | "gamedragon_pro"
        | "the_tungsten_tailor"
        | "matryoshka"
        | "the_artist"
        | "lobisomem"
        | "utae"
        | "orca"
        | "boi_tata"
        | "beatriz_friere_gonzalez"
        | "demolisher"
        | "borrowed_goods"
        | "cybertrooper_talut"
        | "maglectric_rapid_748_mod"
        | "bling"
        | "capybara"
        | "cookbook"
        | "cordyceps"
        | "cupellation"
        | "daeg_first_net_cat"
        | "detente"
        | "devadatta_drone"
        | "devil_charm"
        | "endurance"
        | "environmental_testing"
        | "fransofia_ward"
        | "eru_ayase_pessoa"
        | "hannah_wheels_pilintra"
        | "hermes"
        | "hippocampic_mechanocytes"
        | "k2cp_turbine"
        | "knickknack_obrian"
        | "laser_pointer"
        | "lilypad"
        | "madani"
        | "malandragem"
        | "manuel_lattes_de_moura"
        | "marrow"
        | "methuselah"
        | "mu_safecracker"
        | "muse"
        | "mystic_maemi"
        | "nga"
        | "no_free_lunch"
        | "paladin_poemu"
        | "pan_weave"
        | "pantograph"
        | "pelangi"
        | "poison_vial"
        | "prognostic_q_loop"
        | "read_write_share"
        | "pretty_mary_da_silva"
        | "stoneship_chart_room"
        | "stargate"
        | "supercorridor"
        | "the_class_act"
        | "swift"
        | "trickster_taka"
        | "tsakhia_bankhar_gantulga"
        | "virtuoso"
        | "wake_implant_v2a_jrj"
        | "whistleblower"
        | "zenit_chip_jz_2mj"
        | "boomerang"
        | "amelia_earhart"
        | "ghosttongue"
        | "lago_paranoa_shelter"
        | "word_on_the_street"
        | "nurse_hanh"
        | "masterwork_v37"
        | "buffer_drive"
        | "carnivore"
        | "lampades"
        | "hackerspace"
        | "conduit" => 0,
        #[cfg(feature = "catalog-probe")]
        _ if modifiers(id).is_some() => 0,
        _ if hosts::required(id) => 0,
        _ if programs::interface(g, id).is_some() => 0,
        _ => return Err("Unimplemented Runner install"),
    };
    let cost = (price(g, id) - discount).max(0);
    if c.id == "time_bomb" && (g.active != Side::Runner || g.rig.successful_centrals == 0) {
        return Err("Time Bomb requires a successful central run");
    }
    if let InstallRequest::Click(i) = request {
        g.deal.runner.hand.remove(i);
        g.clicks[RUNNER] -= 1;
    }
    // Even with enough free MU, manual timing offers the opportunity to
    // trash installed programs. Only the click is paid before that decision.
    let pending = PendingProgram {
        id,
        credit,
        resume: g.phase,
        cost,
        discount,
        request,
        removed_before: g.servers.removed.len(),
        host: None,
        trash: Vec::new(),
    };
    if hackerspace(g, id).next().is_some() {
        let mut pending = pending;
        if pending.resume == Phase::Action {
            pending.resume = Phase::Response;
        }
        g.rig.pending = Some(pending);
        g.phase = Phase::Program;
    } else if c.kind == Kind::Program && (hosts::required(id) || pending.has_target(g)) {
        if g.run.is_some()
            && g.rig.offer.is_none()
            && g.rig.installs.is_empty()
            && g.rig.nested.resume().is_none()
            && !event_install(g)
            && !matches!(request, InstallRequest::Success)
            && !g
                .resolving
                .is_some_and(|id| card(id).id == "privileged_access")
        {
            return Err("Unsupported mid-run program replacement");
        }
        g.rig.pending = Some(pending);
        g.phase = Phase::Program;
    } else {
        return fund_install(g, pending, None);
    }
    Ok(())
}

fn valentina_live(g: &Game) -> bool {
    g.active == Side::Runner && g.points.iter().any(|&n| n >= 3)
}

fn event_install(g: &Game) -> bool {
    g.resolving.is_some_and(|id| {
        matches!(
            card(id).id.as_str(),
            "bahia_bands" | "illumination" | "into_the_depths"
        )
    })
}

fn fund_install(g: &mut Game, pending: PendingProgram, n: Option<i16>) -> Result<(), &'static str> {
    let receipts = credits::allocate(g, credits::Purpose::Install(pending.id), pending.cost, n)?;
    if receipts.as_ref().is_some_and(credits::Receipts::is_empty) {
        return finish_paid_install(g, pending);
    }
    // An allocation or an order prompt bypasses the regular end-of-action
    // transition. The card enters play only after the payment resolves.
    let mut pending = pending;
    if pending.resume == Phase::Action {
        pending.resume = Phase::Response;
    }
    g.rig.pending = Some(pending);
    g.phase = Phase::Program;
    if let Some(receipts) = receipts {
        return receipts.then(g, Phase::Program, |g| {
            let pending = g.rig.pending.take().ok_or("Missing paid install")?;
            // The last payment listener (or its damage) can belong to the Corp.
            g.side = Side::Runner;
            finish_paid_install(g, pending)
        });
    }
    Ok(())
}

fn finish_paid_install(g: &mut Game, pending: PendingProgram) -> Result<(), &'static str> {
    g.phase = pending.resume;
    place_paid(g, pending.id, pending.credit, pending.host)?;
    install::paid(g, pending.id, pending.cost, pending.request)
}

fn finish_event(g: &mut Game) -> Result<(), &'static str> {
    if g.winner.is_none() {
        if let Some(name) = g.resolving.map(|id| card(id).id.as_str())
            && matches!(
                name,
                "beta_build" | "window_of_opportunity" | "spark_of_inspiration"
            )
        {
            crate::effects::after_setup(g, name);
            return Ok(());
        }
        if g.resolving.is_some_and(|id| card(id).id == "scrounge") {
            crate::effects::after_scrounge(g);
            return Ok(());
        }
        if g.resolving
            .is_some_and(|id| card(id).id == "privileged_access")
        {
            return crate::effects::next_privileged(g);
        }
        if g.resolving.is_some_and(|id| card(id).id == "rigging_up") {
            crate::effects::after_rigging(g);
            return Ok(());
        }
        if g.run.is_some() {
            crate::run::finish(g);
        } else {
            crate::effects::finish(g);
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn place(
    g: &mut Game,
    id: CardId,
    credit: i16,
    host: Option<crate::servers::Site>,
) -> Result<(), &'static str> {
    let paid = price(g, id);
    place_paid(g, id, credit, host)?;
    install::fixture(g, id, paid)
}

// Installed effects change the current encounter's cached bonus as well as
// the value computed from the board outside the encounter. Preserve other
// adjustments such as temporary reductions or run-long strength bonuses.
fn adjust_encounter(g: &mut Game, id: CardId, change: i16) {
    let Some(e) = g.run.as_ref().and_then(|r| r.encounter.as_ref()) else {
        return;
    };
    let c = card(id);
    if c.id == "the_tungsten_tailor"
        || (card(e.ice).id == "hagen"
            && c.subtypes.iter().any(|s| s == "icebreaker")
            && !hosts::attached(g, e.site, "hush"))
    {
        g.run.as_mut().unwrap().encounter.as_mut().unwrap().bonus -= change;
    }
}

fn place_paid(
    g: &mut Game,
    id: CardId,
    credit: i16,
    host: Option<crate::servers::Site>,
) -> Result<(), &'static str> {
    let c = card(id);
    adjust_encounter(g, id, 1);
    g.rig.next_instance += 1;
    g.rig.pieces.push(Installed {
        instance: g.rig.next_instance,
        id,
        host,
        installed: g.serial,
        install_strength: 0,
        copies: 0,
        extra_hosts: vec![],
        flipped: 0,
        equipped: None,
        credit,
        advancement: 0,
        spent_advancement: false,
        virus: match c.id.as_str() {
            "fermenter" | "botulus" | "tranquilizer" => Some(1),
            "hantu" | "cordyceps" | "pelangi" => Some(2),
            _ => None,
        },
        power: match c.id.as_str() {
            "hyperbaric" | "time_bomb" | "lobisomem" => Some(1),
            "hippocampic_mechanocytes" | "cataloguer" => Some(2),
            "dr_nuka_vrolyck" | "coalescence" | "devadatta_drone" | "malandragem" => Some(2),
            "endurance" | "nga" | "poison_vial" | "airbladex_jsrf_ed" | "lampades" => Some(3),
            "propeller" | "juli_moreira_lee" => Some(4),
            "revolver" => Some(6),
            _ => None,
        },
        used: None,
        cupellation: None,
        boomerang: None,
    });
    // The current encounter caches host modifiers on entry. A program
    // installed during that window can also weaken a different layer.
    hosts::apply_modifier(g, g.rig.pieces.len() - 1);
    g.rig.nested.installed(g.rig.pieces.len() - 1);
    if crate::reactions::triggers(id).on_before_draw.is_some() {
        g.deal.class_act = true;
    }
    Ok(())
}

fn decline() -> Action {
    Action {
        kind: "choice",
        mode: Some("decline"),
        purpose: Some("replace"),
        ..Action::default()
    }
}

fn select(i: usize, p: &Installed) -> Action {
    Action {
        kind: "select",
        id: Some(p.id),
        rig: Some(i),
        purpose: Some("replace"),
        ..Action::default()
    }
}

pub fn replacements(g: &Game, out: &mut Vec<Action>) {
    if g.rig.shackleton.is_some() {
        return crate::run::yes_no(out);
    }
    if g.rig.funding.is_some() {
        out.extend(credits::choices(g).map(|n| Action {
            kind: "choice",
            contribution: Some(n),
            ..Default::default()
        }));
        return;
    }
    let Some(pending) = &g.rig.pending else {
        return;
    };
    if card(pending.id).kind == Kind::Resource {
        for i in hackerspace(g, pending.id) {
            out.push(Action {
                purpose: Some("host"),
                ..select(i, &g.rig.pieces[i])
            });
        }
        if pending.cost <= credits::money(g, credits::Purpose::Install(pending.id)) {
            out.push(Action {
                purpose: Some("host"),
                ..decline()
            });
        }
        return;
    }
    if pending.host.is_none() && hosts::required(pending.id) {
        return hosts::options(g, None, out);
    }
    for (i, p) in g.rig.pieces.iter().enumerate() {
        if pending.eligible(g, i) {
            out.push(select(i, p));
        }
    }
    if pending.fits(&g.rig) {
        out.push(decline());
    }
}

pub fn replace(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if g.rig.shackleton.is_some() {
        return credits::resolve_outside(g, a);
    }
    if g.rig.funding.is_some() {
        let mut menu = Vec::new();
        replacements(g, &mut menu);
        if !menu.contains(&a) {
            return Err("Invalid install contribution");
        }
        let pending = g.rig.pending.take().ok_or("Missing pending install")?;
        return fund_install(g, pending, a.contribution);
    }
    let pending = g.rig.pending.as_ref().ok_or("Missing program install")?;
    if card(pending.id).kind == Kind::Resource {
        let mut actions = vec![];
        replacements(g, &mut actions);
        if !actions.contains(&a) {
            return Err("Invalid resource installation host");
        }
        let mut pending = g.rig.pending.take().unwrap();
        if let Some(i) = a.rig {
            g.rig.nested.attaching = Some(i);
            pending.cost = (pending.cost - 1).max(0);
        }
        return fund_install(g, pending, None);
    }
    if pending.host.is_none() && hosts::required(pending.id) {
        let host = hosts::target(g, None, a)?;
        g.rig.pending.as_mut().unwrap().host = Some(host);
        if g.rig.pending.as_ref().unwrap().has_target(g) {
            return Ok(());
        }
    } else if let Some(i) = a.rig {
        let p = g.rig.pieces.get(i).ok_or("Missing program")?;
        if !pending.eligible(g, i) || a != select(i, p) {
            return Err("Invalid program replacement");
        }
        let pending = g.rig.pending.as_mut().unwrap();
        pending.trash.push(i);
        if g.rig.pending.as_ref().unwrap().has_target(g) {
            return Ok(());
        }
    } else if a != decline() || !pending.fits(&g.rig) {
        return Err("Invalid program replacement");
    }

    // The incoming card remains set aside and unpaid until the selected
    // programs and all their hosted cards have finished leaving play.
    let mut selected = std::mem::take(&mut g.rig.pending.as_mut().unwrap().trash);
    if selected.is_empty() {
        return pay_replacement(g);
    }
    trash_programs(g, &mut selected);
    trash::after_removals(g, pay_replacement)
}

fn pay_replacement(g: &mut Game) -> Result<(), &'static str> {
    let mut pending = g.rig.pending.take().ok_or("Missing program after trash")?;
    if card(pending.id).id == "principia" {
        pending.cost = (price(g, pending.id) - pending.discount).max(0);
    }
    pending.resume = Phase::Response;
    fund_install(g, pending, None)
}

// Only explicit targets count toward the memory requirement. Their
// hosted descendants follow the chosen cards into the heap, once each.
fn trash_programs(g: &mut Game, selected: &mut Vec<usize>) {
    remove_batch(g, selected);
}

fn remove_batch(g: &mut Game, selected: &mut Vec<usize>) {
    for &i in selected.iter() {
        remove_modifier(g, i);
    }
    trash_trees(g, selected);
}

// Match.trashBatch starts with every direct target and extends that set
// in host order. For each host, installed children precede held cards.
// Keep the original slots intact until all destinations have been written.
fn trash_trees(g: &mut Game, selected: &mut Vec<usize>) {
    for &i in selected.iter() {
        trash_destination(g, i);
    }
    let mut k = 0;
    while k < selected.len() {
        let i = selected[k];
        let start = selected.len();
        for child in g.rig.nested.children(i) {
            if !selected.contains(&child) {
                selected.push(child);
            }
        }
        for &child in &selected[start..] {
            remove_modifier(g, child);
            trash_destination(g, child);
        }
        release_contents(g, i);
        k += 1;
    }
    selected.sort_unstable();
    g.rig.nested.unlink_batch(selected);
    for &i in selected.iter().rev() {
        detach(g, i);
    }
}

/// Access abilities are offered in installation order, after paying the trash price.
pub fn access_abilities(g: &Game, out: &mut Vec<Action>) {
    let Some(r) = &g.run else { return };
    let Some(target) = r.focused(g).map(card) else {
        return;
    };
    let grip = r.trash_grip(g);
    let can_pay = g.deal.runner.hand.len() >= grip;
    for (i, source) in g.rig.pieces.iter().enumerate() {
        let choice = Action {
            kind: "choice",
            access_rig: Some(i),
            ..Action::default()
        };
        match card(source.id).id.as_str() {
            "carnivore"
                if (r.root || r.access_server() != "archives")
                    && source.used != Some(g.serial)
                    && g.deal.runner.hand.len() >= 2 + grip =>
            {
                out.push(Action {
                    access: Some("trash"),
                    ..choice
                });
            }
            _ if target.kind == Kind::Agenda => {}
            "lampades"
                if can_pay
                    && (r.root || r.access_server() != "archives")
                    && source.power.unwrap_or(0) > 0
                    && target.cost.is_some_and(|cost| {
                        credits::money(g, credits::Purpose::StealthProgram) >= cost
                    }) =>
            {
                out.push(Action {
                    access: Some("trash"),
                    credit_cost: target.cost,
                    ..choice
                })
            }
            "gourmand" if can_pay && (r.root || r.access_server() != "archives") => {
                out.push(Action {
                    access: Some("trash"),
                    ..choice
                })
            }
            "cupellation"
                if source.cupellation.is_none()
                    && credits::money(g, credits::Purpose::Ability) > 0 =>
            {
                out.push(Action {
                    access: Some("ability"),
                    purpose: Some("host"),
                    credit_cost: Some(1),
                    ..choice
                })
            }
            _ => {}
        }
    }
    if (r.root || r.access_server() != "archives")
        && g.deal.runner.hand.len() > grip
        && g.resolving
            .is_some_and(|id| card(id).id == "eye_for_an_eye")
    {
        out.push(Action {
            kind: "choice",
            access: Some("trash"),
            access_event: true,
            ..Default::default()
        });
    }
}

/// Suppress the installed copy, not its printed title. First-use flags
/// still record each occurrence before collecting active listeners.
pub(crate) fn mute(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    let p = g.rig.pieces.get(slot).ok_or("Missing Klevetnik target")?;
    if card(p.id).kind != Kind::Resource {
        return Err("Invalid Klevetnik target");
    }
    let until = g.serial + if g.active == Side::Runner { 1 } else { 2 };
    g.rig.muted.retain(|&(i, end)| i != slot && end >= g.serial);
    g.rig.muted.push((slot, until));
    draw::refresh(g);
    g.credits[RUNNER] += 2;
    Ok(())
}

pub(crate) fn muted(g: &Game, slot: usize) -> bool {
    g.rig.muted(slot, g.serial)
}

/// Rotary is installed on the opposing side. The Corp can pay the
/// printed trash cost only while the Runner has a tag. Détente is usable by either side.
pub(crate) fn corp_abilities(g: &Game, out: &mut Vec<Action>) {
    for (i, p) in g.rig.pieces.iter().enumerate() {
        let allowed = match card(p.id).id.as_str() {
            "rotary" => g.tags > 0 && g.credits[0] >= 2,
            "detente" => p.extra_hosts.len() >= 2 && !muted(g, i),
            _ => false,
        };
        if allowed {
            out.push(Action {
                kind: "ability",
                rig: Some(i),
                id: Some(p.id),
                ..Default::default()
            });
        }
    }
}

pub(crate) fn use_detente(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let i = a.rig.ok_or("Missing Detente")?;
    if g.rig
        .pieces
        .get(i)
        .is_none_or(|p| Some(p.id) != a.id || p.extra_hosts.len() < 2)
        || muted(g, i)
    {
        return Err("Invalid Detente return");
    }
    g.clicks[g.side as usize] -= 1;
    g.rig.challenge = Some(challenge::Choice::Return(i, None));
    g.phase = Phase::RigChoice;
    Ok(())
}

pub(crate) fn trash_rotary(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = a.rig.ok_or("Missing Rotary")?;
    if g.side != Side::Corp
        || g.tags == 0
        || g.credits[0] < 2
        || g.clicks[0] == 0
        || g.rig
            .pieces
            .get(slot)
            .is_none_or(|p| Some(p.id) != a.id || card(p.id).id != "rotary")
    {
        return Err("Invalid Rotary ability");
    }
    g.credits[0] -= 2;
    g.clicks[0] -= 1;
    crate::servers::roots::corp_trash(g, slot)?;
    if g.rig.memory() > g.rig.max_memory() {
        nested::corp_memory(g)?;
    }
    Ok(())
}

// needRemote checks existence at activation. Only chooseRunServer
// checks prohibitions, after the Runner pays the ability's costs.
fn has_remote(servers: &crate::servers::Servers) -> bool {
    servers.iter().any(|s| s.id.starts_with("remote"))
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    if g.side != Side::Runner || g.clicks[RUNNER] == 0 {
        return;
    }
    for (index, p) in g.rig.pieces.iter().enumerate() {
        if muted(g, index) {
            continue;
        }
        let action = Action {
            kind: "ability",
            id: Some(p.id),
            rig: Some(index),
            ..Action::default()
        };
        let available = match card(p.id).id.as_str() {
            "light_the_fire" => {
                if has_remote(&g.servers) {
                    out.push(Action {
                        dynamic: Some("resource-action"),
                        ..action
                    });
                }
                continue;
            }
            "debbie_downtown_moreira" | "the_back" => {
                out.push(Action {
                    dynamic: Some("resource-action"),
                    ..action
                });
                continue;
            }
            "detente" => p.extra_hosts.len() >= 2,
            "hush" => g.servers.ice_count() > 1,
            "hannah_wheels_pilintra" => {
                if p.used != Some(g.serial) && has_remote(&g.servers) {
                    out.push(Action {
                        ability_mode: Some("run"),
                        dynamic: Some("resource-action"),
                        ..action
                    });
                }
                out.push(Action {
                    ability_mode: Some("extra-clicks"),
                    dynamic: Some("resource-action"),
                    ..action
                });
                continue;
            }
            "eru_ayase_pessoa" => {
                if p.used != Some(g.serial) {
                    out.push(Action {
                        dynamic: Some("resource-action"),
                        ..action
                    });
                }
                continue;
            }
            "beatriz_friere_gonzalez" => {
                if g.clicks[RUNNER] >= 2 {
                    out.push(Action {
                        dynamic: Some("resource-action"),
                        click_cost: Some(2),
                        ..action
                    });
                }
                continue;
            }
            "baker" | "stargate" => p.used != Some(g.serial),
            "paules_cafe" => {
                if g.deal.runner.hand.iter().any(|&id| nested::equipment(id)) {
                    out.push(Action {
                        ability_mode: Some("host"),
                        dynamic: Some("resource-action"),
                        ..action
                    });
                }
                continue;
            }
            "madani" => {
                if equipment::program_in_grip(g) {
                    out.push(Action {
                        ability_mode: Some("host"),
                        ..action
                    });
                }
                continue;
            }
            "dr_nuka_vrolyck" => {
                if p.power.unwrap_or(0) > 0 {
                    out.push(Action {
                        dynamic: Some("resource-action"),
                        ..action
                    });
                }
                continue;
            }
            "friend_of_a_friend" => {
                for mode in ["remove-tag", "take-tag"] {
                    if mode == "take-tag" && g.tags > 0 {
                        break;
                    }
                    out.push(Action {
                        ability_mode: Some(mode),
                        dynamic: Some("resource-action"),
                        ..action
                    });
                }
                continue;
            }
            "rent_rioters" => {
                if g.clicks[RUNNER] >= 3 {
                    out.push(Action {
                        dynamic: Some("resource-action"),
                        ..action
                    });
                }
                continue;
            }
            "the_artist" => {
                if p.used != Some(g.serial) {
                    out.push(Action {
                        ability_mode: Some("gain"),
                        dynamic: Some("resource-action"),
                        ..action
                    });
                }
                if p.equipped != Some(g.serial)
                    && g.deal
                        .runner
                        .hand
                        .iter()
                        .any(|&id| offers::artist_equipment(g, id))
                {
                    out.push(Action {
                        ability_mode: Some("install"),
                        dynamic: Some("resource-action"),
                        ..action
                    });
                }
                continue;
            }
            "matryoshka" => g.deal.runner.hand.contains(&p.id),
            "cataloguer" => g.rig.successful_centrals & RD != 0 && p.power.unwrap_or(0) > 0,
            "telework_contract" => p.used != Some(g.serial),
            "red_team" => g.rig.attempted_centrals != ALL,
            "smartware_distributor" | "pennyshaver" | "conduit" | "fermenter" => true,
            _ => false,
        };
        if available {
            out.push(action);
        }
    }
}

// In manual timing, a Runner may spend credits to boost a breaker even
// outside an encounter. These actions precede the priority pass, in rig order.
pub(crate) fn pump(g: &Game, slot: usize, p: &Installed) -> Option<Action> {
    let base = Action {
        kind: "ability",
        id: Some(p.id),
        rig: Some(slot),
        dynamic: Some("pump"),
        ..Action::default()
    };
    if let Some(n) = programs::pump_counters(p) {
        return (n > 0).then_some(base);
    }
    if let Some(change) = programs::stealth_change(p.id) {
        if change < 0 {
            if g.phase != Phase::EncounterIce || g.run.as_ref()?.redirected {
                return None;
            }
            let ice = g.run.as_ref()?.encounter.as_ref()?.ice;
            if !programs::ice_type(g, ice, "barrier") {
                return None;
            }
        }
        return (credits::money(g, credits::Purpose::StealthProgram) >= 1).then_some(Action {
            credit_cost: Some(1),
            ..base
        });
    }
    let price = crate::breakers::pump_price(g, p.id)?;
    let available = credits::money(g, credits::Purpose::Ability);
    (available >= price).then_some(Action {
        credit_cost: Some(price),
        ..base
    })
}

// Identity abilities precede abilities on the rig.
pub fn arissana(g: &Game, out: &mut Vec<Action>) {
    let id = g.identities[RUNNER];
    if g.run.is_some()
        && g.side == Side::Runner
        && g.phase.window().is_some()
        && card(id).id == "arissana_rocha_nahu_street_artist"
        && g.rig.arissana_used != Some(g.serial)
        && g.hand(Side::Runner)
            .iter()
            .any(|&p| card(p).kind == Kind::Program && can_install(g, p))
    {
        out.push(Action {
            kind: "ability",
            id: Some(id),
            ..Action::default()
        });
    }
}

pub fn priority(g: &Game, out: &mut Vec<Action>) {
    if g.side != Side::Runner || g.phase.window().is_none() {
        return;
    }
    arissana(g, out);
    for (i, p) in g.rig.pieces.iter().enumerate() {
        if card(p.id).id != "pressure_spike" {
            out.extend(paid_abilities(g, i, p));
        }
    }
    out.extend(spree::ability(g));
    for (i, p) in g.rig.pieces.iter().enumerate() {
        if let Some(a) = pump(g, i, p) {
            out.push(a);
            // outsidePumps emits the printed quote, then this breaker's
            // alternate pump. Inside encounters the paid ability comes first.
            if card(p.id).id == "pressure_spike" {
                out.extend(paid_abilities(g, i, p));
            }
        }
    }
}

pub(crate) fn paid_abilities(g: &Game, slot: usize, p: &Installed) -> impl Iterator<Item = Action> {
    let mut mode = None;
    let mut extra = None;
    let mut base = Action {
        kind: "ability",
        id: Some(p.id),
        rig: Some(slot),
        ..Action::default()
    };
    let purpose = credits::Purpose::activation(p.id);
    let ability_pool = credits::money(g, purpose);
    let encountering = g.phase == Phase::EncounterIce
        && g.run
            .as_ref()
            .is_some_and(|r| !r.redirected && r.encounter.is_some());
    let legal = match card(p.id).id.as_str() {
        _ if muted(g, slot) => false,
        "banner" => {
            encountering
                && ability_pool >= 2
                && g.run
                    .as_ref()
                    .and_then(|r| r.encounter.as_ref())
                    .is_some_and(|e| {
                        !e.no_end
                            && programs::ice_type(g, e.ice, "barrier")
                            && crate::breakers::strength(g, slot) >= crate::encounter::strength(e)
                    })
        }
        "pressure_spike" => {
            base.dynamic = Some("pump");
            base.credit_cost = Some(2);
            mode = Some("threat-pump");
            g.run.is_some()
                && p.used.is_none()
                && g.points.iter().any(|&v| v >= 4)
                && ability_pool >= 2
        }
        "audrey_v2" => {
            base.dynamic = Some("pump");
            !g.deal.runner.hand.is_empty()
        }
        "hyperbaric" => {
            base.dynamic = Some("pump");
            base.credit_cost = Some(2);
            ability_pool >= 2
        }
        "pelangi" => encountering && p.used != Some(g.serial) && p.virus.unwrap_or(0) > 0,
        "madani" => {
            mode = Some("install");
            p.used != Some(g.serial) && g.rig.madani.iter().any(|&id| can_install(g, id))
        }
        "prognostic_q_loop" => {
            p.used != Some(g.serial) && ability_pool >= 1 && !g.deal.runner.deck.is_empty()
        }
        "baklan_bochkin" => encountering,
        "flip_switch" if g.active == Side::Runner => {
            mode = Some("jack-out");
            if g.tags > 0 {
                extra = Some(Action {
                    ability_mode: Some("remove-tag"),
                    ..base
                });
            }
            g.run.is_some()
        }
        "no_free_lunch" => {
            mode = Some("gain");
            if g.tags > 0 {
                extra = Some(Action {
                    ability_mode: Some("remove-tag"),
                    ..base
                });
            }
            true
        }
        "stoneship_chart_room" => {
            mode = Some("draw");
            if g.rig
                .pieces
                .iter()
                .any(|target| target.power.unwrap_or(0) > 0)
            {
                extra = Some(Action {
                    ability_mode: Some("charge"),
                    ..base
                });
            }
            true
        }
        "coalescence" => g.active == Side::Runner && p.power.unwrap_or(0) > 0,
        "self_modifying_code" => !g.deal.runner.deck.is_empty() && ability_pool >= 2,
        // Last-turn successes persist through the next Runner start window.
        // The Chest requires all three on the current turn.
        "the_wizards_chest" => g.rig.first_success == Some(g.serial) && g.rig.all_centrals(),
        "paules_cafe" => {
            mode = Some("install");
            ability_pool >= 1 && !p.extra_hosts.is_empty()
        }
        "gachapon" => !g.deal.runner.deck.is_empty(),
        "buffer_drive" => !g.discard[RUNNER].is_empty(),
        "read_write_share" => !g.rig.nested.held(slot).is_empty(),
        "simulchip" => g.rig.trashed_program == Some(g.serial) || g.rig.has_kind(Kind::Program),
        _ => false,
    };
    legal
        .then_some(Action {
            ability_mode: mode,
            ..base
        })
        .into_iter()
        .chain(extra)
}

pub fn pay(g: &mut Game, a: Action) -> Result<(), &'static str> {
    use credits::{Ability, Activation};
    let slot = a.rig.ok_or("Missing paid ability slot")?;
    let p = g.rig.pieces.get(slot).ok_or("Invalid paid ability slot")?;
    if g.side != Side::Runner || g.phase.window().is_none() {
        return Err("Wrong Runner paid window");
    }
    if paid_abilities(g, slot, p).any(|x| x == a) {
        match card(p.id).id.as_str() {
            "banner" | "pressure_spike" => return crate::breakers::special(g, slot),
            "audrey_v2" => {
                g.rig.audrey = Some((slot, g.phase));
                g.phase = Phase::RigChoice;
                return Ok(());
            }
            "hyperbaric" => return Activation::begin(g, slot, Ability::Power),
            "self_modifying_code" => return Activation::begin(g, slot, Ability::Search),
            "madani" | "gachapon" | "the_wizards_chest" | "paules_cafe" => {
                return nested::paid(g, slot);
            }
            "buffer_drive" => return heap::activate(g, slot),
            "flip_switch" | "baklan_bochkin" => return challenge::pay(g, slot, a),
            "read_write_share" => {
                nested::shuffle_hosted(g, slot);
                return Ok(());
            }
            "pelangi" => {
                let p = &mut g.rig.pieces[slot];
                p.used = Some(g.serial);
                *p.virus.as_mut().unwrap() -= 1;
                g.rig.pending_break = Some(crate::breakers::PendingBreak::Pelangi(slot));
                g.phase = Phase::Break;
                return Ok(());
            }
            "prognostic_q_loop" => {
                g.rig.pieces[slot].used = Some(g.serial);
                return Activation::begin(g, slot, Ability::Reveal);
            }
            "stoneship_chart_room" if a.ability_mode == Some("charge") => {
                let (id, resume) = (p.id, g.phase);
                let heap = trash_for_prompt(g, slot);
                g.rig.charge = Some((id, resume, Charge::Trashed(heap)));
                g.phase = Phase::RigChoice;
                return Ok(());
            }
            "stoneship_chart_room" | "no_free_lunch" => {
                match a.ability_mode {
                    Some("gain") => g.credits[RUNNER] += 3,
                    Some("remove-tag") => {
                        g.tags -= 1;
                        trash_source(g, slot);
                        return untag::resolve(g, untag::Resume::Window(g.phase));
                    }
                    Some("draw") => {
                        trash_source(g, slot);
                        let next = if g.phase == Phase::Action {
                            Phase::Response
                        } else {
                            g.phase
                        };
                        if !draw::interrupt(g, 2, draw::Resume::Window(next))? {
                            g.deal.draw(false, 2)?;
                        }
                        return Ok(());
                    }
                    _ => unreachable!(),
                }
                trash_source(g, slot);
                return Ok(());
            }
            _ => {}
        }
        if card(p.id).id == "simulchip" {
            offers::simulchip(g, slot);
            return Ok(());
        }
        if card(p.id).id != "coalescence" {
            return Err("Unsupported paid stack install");
        }
        *g.rig.pieces[slot].power.as_mut().unwrap() -= 1;
        g.credits[RUNNER] += 2;
        return Ok(());
    }
    if pump(g, slot, p) != Some(a) {
        return Err("Unsupported or unaffordable Runner paid ability");
    }
    if programs::pump_counters(p).is_some() {
        programs::spend_pump_counters(&mut g.rig.pieces[slot], 1);
    } else {
        crate::breakers::outside_pump(g, slot)?;
    }
    Ok(())
}

pub fn activate(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if a.rig.is_some_and(|i| muted(g, i)) {
        return Err("Resource suppressed by Klevetnik");
    }
    let resource = a.id.is_some_and(|id| card(id).kind == Kind::Resource);
    let first = resource && g.rig.first_resource.replace(g.serial) != Some(g.serial);
    let untag = g.tags > 0 && matches!(a.ability_mode, Some("extra-clicks" | "remove-tag"));
    activate_source(g, a)?;
    g.rig.pending_resource = first;
    if untag {
        return untag::resolve(g, untag::Resume::Window(Phase::Response));
    }
    Ok(())
}

pub(crate) fn after_resource_action(g: &mut Game) -> Result<(), &'static str> {
    use crate::reactions::{self, ActionListener, Source, Window, triggers};
    if g.phase != Phase::Response
        || g.run.is_some()
        || g.resolving.is_some()
        || !std::mem::take(&mut g.rig.pending_resource)
    {
        return Ok(());
    }
    let mut w = Window::nested(g, "action", Phase::Trigger, |_| Ok(()));
    for (i, p) in g.rig.active(g.serial) {
        if triggers(p.id).on_action == Some(ActionListener::Juli) && p.power.unwrap_or(0) > 0 {
            w.push(Source::rig(g, i)?, "action", |g, a| {
                let i = a.rig.ok_or("Missing Juli source")?;
                g.clicks[RUNNER] += 1;
                let n = g.rig.pieces[i].power.as_mut().unwrap();
                *n -= 1;
                if *n == 0 {
                    trash_source(g, i);
                }
                reactions::resume(g)
            });
        }
    }
    if w.is_empty() {
        return Ok(());
    }
    w.start(g)
}

fn activate_source(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = a.rig.ok_or("Missing rig slot")?;
    let p = g.rig.pieces.get_mut(slot).ok_or("Bad rig slot")?;
    if g.side != Side::Runner || g.clicks[RUNNER] == 0 || a.kind != "ability" || a.id != Some(p.id)
    {
        return Err("Invalid Runner ability");
    }
    let mut trash = false;
    match card(p.id).id.as_str() {
        "cataloguer" => return breach_tools::standalone(g, slot),
        "light_the_fire" => return fire::activate(g, slot),
        "matryoshka" => {
            let i = g
                .deal
                .runner
                .hand
                .iter()
                .position(|&id| id == p.id)
                .ok_or("Missing Matryoshka copy")?;
            g.deal.runner.hand.remove(i);
            p.copies += 1;
            g.clicks[RUNNER] -= 1;
            return Ok(());
        }
        "the_artist" if a.ability_mode == Some("gain") && p.used != Some(g.serial) => {
            g.credits[RUNNER] += 2;
        }
        "the_artist" if a.ability_mode == Some("install") && p.equipped != Some(g.serial) => {
            p.equipped = Some(g.serial);
            g.clicks[RUNNER] -= 1;
            return offers::artist(g, slot);
        }
        "hush" if g.servers.ice_count() > 1 => {
            g.clicks[RUNNER] -= 1;
            g.rig.rehost = Some(slot);
            g.phase = Phase::RigChoice;
            return Ok(());
        }
        "hannah_wheels_pilintra" if a.dynamic == Some("resource-action") => {
            if a.ability_mode == Some("run") {
                if p.used == Some(g.serial) || !has_remote(&g.servers) {
                    return Err("Hannah needs an unused activation and a remote");
                }
                // Spend and refund the click before the server menu. Choosing
                // the only remote still prompts in manual timing.
                p.used = Some(g.serial);
                g.rig.run_source = Some(slot);
                g.phase = Phase::RigChoice;
                return Ok(());
            }
            if a.ability_mode != Some("extra-clicks") {
                return Err("Invalid Hannah ability");
            }
            g.clicks[RUNNER] += 1;
            g.tags = g.tags.saturating_sub(1);
            trash_source(g, slot);
            return Ok(());
        }
        "beatriz_friere_gonzalez" if g.clicks[RUNNER] >= 2 => {
            g.rig.run_source = Some(slot);
            g.clicks[RUNNER] -= 2;
            return request_run(g, "hq");
        }
        "baker" | "stargate" | "eru_ayase_pessoa" if p.used != Some(g.serial) => {
            let name = card(p.id).id.as_str();
            p.used = Some(g.serial);
            g.rig.run_source = Some(slot);
            g.clicks[RUNNER] -= 1;
            if name == "eru_ayase_pessoa" {
                g.rig.pending_run = Some(PendingRun {
                    server: "archives",
                    source: InstalledSource::from(&*p),
                    cost: RunCost::Tag,
                });
                if crate::identity::take_tag(g)? {
                    return Ok(());
                }
                return run_after_tag(g);
            }
            let server = if name == "stargate" { "rd" } else { "archives" };
            return request_run(g, server);
        }
        "paules_cafe" if a.ability_mode == Some("host") => {
            g.clicks[RUNNER] -= 1;
            nested::cafe(g, slot);
            return Ok(());
        }
        "madani" if a.ability_mode == Some("host") => {
            if !equipment::program_in_grip(g) {
                return Err("No program to host on Madani");
            }
            g.clicks[RUNNER] -= 1;
            g.rig.hosting = Some(slot);
            g.phase = Phase::RigChoice;
            return Ok(());
        }
        "dr_nuka_vrolyck" if a.dynamic == Some("resource-action") => {
            let power = p.power.as_mut().ok_or("Missing Dr. Nuka power counters")?;
            if *power == 0 {
                return Err("Dr. Nuka has no remaining power");
            }
            *power -= 1;
            if *power == 0 {
                trash_source(g, slot);
            }
            g.clicks[RUNNER] -= 1;
            return draw(g, 3, false);
        }
        "fermenter" => {
            g.credits[RUNNER] += 2 * p.virus.unwrap_or(0) as i16;
            trash = true;
        }
        "friend_of_a_friend" if a.dynamic == Some("resource-action") => {
            match a.ability_mode {
                Some("remove-tag") => {
                    g.credits[RUNNER] += 5;
                    g.tags = g.tags.saturating_sub(1);
                }
                Some("take-tag") if g.tags == 0 => {
                    g.credits[RUNNER] += 9;
                    crate::identity::take_tag(g)?;
                    g.clicks[RUNNER] -= 1;
                    trash_source(g, slot);
                    return Ok(());
                }
                _ => return Err("Invalid Friend of a Friend mode"),
            }
            trash = true;
        }
        "the_back" if a.dynamic == Some("resource-action") => {
            let count = usize::from(p.power.unwrap_or(0)) * 2;
            g.clicks[RUNNER] -= 1;
            let id = remove_source(g, slot);
            g.servers.removed.push(id);
            nested::recover(g, count);
            return Ok(());
        }
        "rent_rioters" if g.clicks[RUNNER] >= 3 && a.dynamic == Some("resource-action") => {
            g.clicks[RUNNER] -= 2;
            g.credits[RUNNER] += 9;
            trash = true;
        }
        "telework_contract" => {
            if p.used == Some(g.serial) {
                return Err("Telework Contract already used");
            }
            let gain = p.credit.min(3);
            p.credit -= gain;
            g.credits[RUNNER] += gain;
            trash = p.credit == 0;
        }
        "smartware_distributor" => p.credit += 3,
        "pennyshaver" => {
            g.credits[RUNNER] += p.credit + 1;
            p.credit = 0;
        }
        "red_team" | "debbie_downtown_moreira" => {
            if card(p.id).id == "red_team" && g.rig.attempted_centrals == ALL {
                return Err("No unattempted central server");
            }
            g.rig.run_source = Some(slot);
            g.clicks[RUNNER] -= 1;
            g.phase = Phase::RigChoice;
            return Ok(());
        }
        "conduit" => {
            // A Side Hustle payout can remove an earlier rig slot at run start.
            g.rig.run_source = Some(slot);
            g.clicks[RUNNER] -= 1;
            return request_run(g, "rd");
        }
        _ => return Err("Unsupported Runner ability"),
    }
    p.used = Some(g.serial);
    g.clicks[RUNNER] -= 1;
    if trash {
        trash_source(g, slot);
    }
    Ok(())
}

fn choice_slot(g: &Game) -> Option<usize> {
    if g.phase != Phase::RigChoice {
        return None;
    }
    if let Some(slot) = g.rig.stargate {
        return Some(slot);
    }
    if let Some(slot) = g.rig.upkeep {
        return Some(slot);
    }
    if let Some(tag) = g.rig.tag {
        return tag.focus();
    }
    if let Some(p) = g.rig.drawing {
        return Some(p.slot);
    }
    if let Some((slot, _)) = g.rig.audrey {
        return Some(slot);
    }
    if g.run.is_some() {
        g.rig.conduit_at_end
    } else {
        g.rig.rehost.or(g.rig.hosting).or(g.rig.run_source)
    }
}

// A charge prompt belongs to the listener, not the pieces the Runner can
// select. Use its installation instance, even after another piece moved.
fn charge_slot(g: &Game, id: CardId) -> Option<usize> {
    crate::reactions::running_rig(g).filter(|&i| g.rig.pieces[i].id == id)
}

/// Only return the actual owner of the active prompt. In particular an
/// interrupted ability can still hold its old slot below a funding question.
pub(crate) fn focus_source(g: &Game) -> Option<crate::tensor::focus::Source> {
    use crate::tensor::focus::Source;
    let r = &g.rig;
    if r.window.is_some() {
        return Some(Source::Playing);
    }
    if let Some(i) = untag::prompt(g) {
        return Some(Source::Rig(i));
    }
    if let Some(tool) = &r.tool {
        if matches!(tool, breach_tools::Prompt::Search { slot: None, .. }) {
            return crate::reactions::running_source(g);
        }
        if let breach_tools::Prompt::Arrange {
            owner: breach_tools::Owner::Trashed(i),
            ..
        } = tool
        {
            return i.map(Source::Heap);
        }
        return tool.slot().map(Source::Rig);
    }
    if let Some(q) = r.upkeep_choice {
        return q.slot().map(Source::Rig);
    }
    if let Some(q) = r.challenge {
        return match q {
            challenge::Choice::Shred(..) => Some(Source::Playing),
            challenge::Choice::Sacrifice(..) => Some(Source::RunnerRemoved),
            // The derez target is chosen after trashing the listener. The
            // success frame follows that exact copy into the heap.
            challenge::Choice::Derez(_) => crate::reactions::running_source(g),
            challenge::Choice::Groove(_) => {
                crate::reactions::running_delayed_heap(g).map(Source::Heap)
            }
            _ => q.slot().map(Source::Rig),
        };
    }
    if r.buffer.is_some() {
        return Some(Source::RunnerRemoved);
    }
    if let Some(i) = r.resource_choice {
        return Some(Source::Rig(i));
    }
    if let Some((slot, paid)) = r.ability_payment {
        return credits::focus_source(g, paid.focus(slot).map(Source::Rig));
    }
    if r.safecracker.is_some() || r.baker.is_some() {
        let target = r
            .safecracker
            .or_else(|| crate::reactions::running_rig(g))
            .map(Source::Rig)
            .or_else(|| crate::reactions::running_delayed_heap(g).map(Source::Heap));
        return if r.funding.is_some() {
            credits::focus_source(g, target)
        } else {
            target
        };
    }
    if r.nested.active() {
        return r.nested.focus_source(g);
    }
    if let Some(offer) = r.offer
        && r.drawing.is_none()
    {
        return offer.focus_source(g);
    }
    if let Some((id, _, charge)) = r.charge {
        return match charge {
            Charge::Optional => charge_slot(g, id).map(Source::Rig),
            Charge::Trashed(heap) => heap.map(Source::Heap),
        };
    }
    if economy::pending(g).is_some() {
        return Some(Source::Playing);
    }
    if let Some(origin) = r.detached_toll() {
        return origin.heap.map(Source::Heap);
    }
    choice_slot(g).map(Source::Rig)
}

pub fn focus_id(g: &Game) -> Option<CardId> {
    if let Some(window) = g.rig.window {
        return window.focus(g);
    }
    if g.run.as_ref().is_some_and(|r| r.ryo_trash) {
        return Some(g.identities[RUNNER]);
    }
    if let Some(i) = untag::prompt(g) {
        return Some(g.rig.pieces[i].id);
    }
    if let Some(tool) = &g.rig.tool {
        return tool.id(g);
    }
    if let Some(q) = g.rig.upkeep_choice {
        return q.slot().map(|i| g.rig.pieces[i].id);
    }
    if let Some(choice) = g.rig.challenge {
        return choice.id(g);
    }
    if let Some((id, _)) = g.rig.buffer {
        return Some(id);
    }
    if let Some(i) = g.rig.resource_choice {
        return Some(g.rig.pieces[i].id);
    }
    if let Some((slot, paid)) = g.rig.ability_payment {
        return credits::focus_id(g, paid.focus(slot).map(|i| g.rig.pieces[i].id));
    }
    if let Some(id) = g.rig.safecracker.map(|i| g.rig.pieces[i].id).or_else(|| {
        g.rig
            .baker
            .and(g.run.as_ref()?.approach_source)
            .map(|s| s.id)
    }) {
        return if g.rig.funding.is_some() {
            credits::focus_id(g, id)
        } else {
            Some(id)
        };
    }
    if g.rig.nested.active() {
        return nested::focus_id(g);
    }
    if let Some(offer) = g.rig.offer
        && g.rig.drawing.is_none()
        && g.phase == Phase::RigChoice
    {
        return Some(offer.source);
    }
    if let Some((id, _, _)) = g.rig.charge {
        return Some(id);
    }
    economy::pending(g)
        .or_else(|| g.rig.detached_toll().map(|s| s.id))
        .or_else(|| choice_slot(g).map(|i| g.rig.pieces[i].id))
}

pub fn focus(g: &Game) -> Value {
    if let Some(window) = g.rig.window {
        return window
            .focus(g)
            .map_or(Value::Null, |id| json!({"id":card(id).id}));
    }
    if g.run.as_ref().is_some_and(|r| r.ryo_trash) {
        return json!({"id":card(g.identities[RUNNER]).id});
    }
    if let Some(i) = untag::prompt(g) {
        return credits::installed_focus(g, i);
    }
    if let Some(tool) = &g.rig.tool {
        return tool.focus(g);
    }
    if let Some(q) = g.rig.upkeep_choice {
        return q
            .slot()
            .map_or(Value::Null, |i| g.rig.projection()[i].take());
    }
    if let Some(choice) = g.rig.challenge {
        return choice.focus(g);
    }
    if let Some((id, _)) = g.rig.buffer {
        return json!({"id":card(id).id});
    }
    if let Some(i) = g.rig.resource_choice {
        return credits::installed_focus(g, i);
    }
    if let Some((slot, paid)) = g.rig.ability_payment {
        return credits::focus(g, || {
            paid.focus(slot)
                .map_or(Value::Null, |i| credits::installed_focus(g, i))
        });
    }
    if g.rig.safecracker.is_some() || g.rig.baker.is_some() {
        let target = || {
            if let Some(i) = g
                .rig
                .safecracker
                .or_else(|| crate::reactions::running_rig(g))
            {
                credits::installed_focus(g, i)
            } else {
                focus_id(g).map_or(Value::Null, |id| json!({"id":card(id).id}))
            }
        };
        return if g.rig.funding.is_some() {
            credits::focus(g, target)
        } else {
            target()
        };
    }
    if g.rig.nested.active() {
        return nested::focus(g);
    }
    if let Some(offer) = g.rig.offer
        && g.rig.drawing.is_none()
    {
        return offer.focus(g);
    }
    if let Some((id, _, charge)) = g.rig.charge {
        if matches!(charge, Charge::Optional)
            && let Some(i) = charge_slot(g, id)
        {
            return credits::installed_focus(g, i);
        }
        return json!({"id":card(id).id});
    }
    if let Some(id) = economy::pending(g) {
        return json!({"id":card(id).id});
    }
    if let Some(origin) = g.rig.detached_toll() {
        return json!({"id":card(origin.id).id});
    }
    choice_slot(g).map_or(Value::Null, |i| credits::installed_focus(g, i))
}

pub(crate) fn available_central(g: &Game, server: &str) -> bool {
    let bit = central(server);
    bit != 0 && g.rig.attempted_centrals & bit == 0
}

pub fn choices(g: &Game, out: &mut Vec<Action>) {
    if let Some(pending) = g.rig.spree {
        return pending.choices(g, out);
    }
    if let Some(window) = g.rig.window {
        return window.choices(g, out);
    }
    if g.run.as_ref().is_some_and(|r| r.ryo_trash) {
        out.extend(g.deal.corp.hand.iter().enumerate().map(|(i, &id)| Action {
            kind: "select",
            id: Some(id),
            hand: Some(i),
            purpose: Some("trash"),
            ..Default::default()
        }));
        return;
    }
    if untag::prompt(g).is_some() {
        return untag::choices(out);
    }
    if g.rig.fire_start.is_some() {
        return resource_server_choices(g, out);
    }
    if let Some(tool) = &g.rig.tool {
        return tool.choices(g, out);
    }
    if let Some(q) = g.rig.upkeep_choice {
        return q.options(g, out);
    }
    if let Some(choice) = g.rig.challenge {
        return choice.options(g, out);
    }
    if g.rig.stargate.is_some() {
        out.extend(replacement::prints(g));
        return;
    }
    if g.rig.buffer.is_some() {
        return heap::options(g, None, out);
    }
    if let Some(i) = g.rig.resource_choice {
        return resources::choices(g, i, out);
    }
    if g.rig.ability_payment.is_some() {
        out.extend(credits::choices(g).map(|n| Action {
            kind: "choice",
            contribution: Some(n),
            ..Default::default()
        }));
        return;
    }
    if g.rig.baker.is_some() {
        return baker::choices(g, out);
    }
    if g.rig.safecracker.is_some() {
        return safecracker::choices(g, out);
    }
    if let Some(slot) = g.rig.upkeep {
        return companions::options(g, slot, out);
    }
    if g.rig.nested.active() {
        return nested::options(g, out);
    }
    if let Some(p) = g.rig.drawing {
        return p.options(g, out);
    }
    if let Some(offer) = g.rig.offer {
        return offer.options(g, out);
    }
    if let Some(tag) = g.rig.tag {
        return tag.options(g, out);
    }
    if let Some((_, _, charge)) = g.rig.charge {
        for (i, p) in g
            .rig
            .pieces
            .iter()
            .enumerate()
            .filter(|(_, p)| p.power.unwrap_or(0) > 0)
        {
            out.push(Action {
                kind: "select",
                id: Some(p.id),
                rig: Some(i),
                ..Action::default()
            });
        }
        if matches!(charge, Charge::Optional) {
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                ..Action::default()
            });
        }
        return;
    }
    if let Some(i) = g.rig.rehost {
        return hosts::options(g, g.rig.pieces[i].host, out);
    }
    if g.rig.audrey.is_some() {
        for (i, &id) in g.deal.runner.hand.iter().enumerate() {
            out.push(Action {
                kind: "select",
                id: Some(id),
                hand: Some(i),
                purpose: Some("trash"),
                ..Action::default()
            });
        }
        return;
    }
    if g.rig.hosting.is_some() {
        return equipment::host_options(g, out);
    }
    if let Some(id) = economy::pending(g) {
        return economy::options(g, id, out);
    }
    let choice = Action {
        kind: "choice",
        ..Action::default()
    };
    if let Some(toll) = g.rig.toll()
        && !can_pay_resource_toll(g, toll.server)
    {
        out.push(choice);
    } else if g.run.is_some() || g.rig.toll().is_some() {
        out.extend([true, false].map(|yes| Action {
            answer: Some(yes),
            ..choice
        }));
    } else {
        resource_server_choices(g, out);
    }
}

fn resource_server_choices(g: &Game, out: &mut Vec<Action>) {
    let start = out.len();
    for server in resource_targets(g) {
        out.push(Action {
            kind: "choice",
            mode: Some(server),
            purpose: Some("run"),
            ..Action::default()
        });
    }
    // chooseRunServer supplies a single continuation when every
    // destination is prohibited. No run or run-end event occurs.
    if out.len() == start && (g.rig.run_source.is_some() || g.rig.fire_start.is_some()) {
        out.push(Action {
            kind: "choice",
            ..Action::default()
        });
    }
}

// Both fixed and chosen destinations use makeRun with a source in TS.
// The ability's clicks (and any tag) are spent even if the toll is declined.
fn request_run(g: &mut Game, server: &'static str) -> Result<(), &'static str> {
    let slot = g.rig.run_source.ok_or("Missing installed run source")?;
    offer_run(g, server, InstalledSource::from(&g.rig.pieces[slot]))
}

pub(crate) fn run_after_tag(g: &mut Game) -> Result<(), &'static str> {
    if !g.rig.paying_run_tag() || g.run.is_some() {
        return Err("Missing pending run after tag");
    }
    let pending = g.rig.pending_run.take().unwrap();
    g.side = Side::Runner;
    g.rig.run_source = pending.source.target.slot(g);
    offer_run(g, pending.server, pending.source)
}

fn offer_run(
    g: &mut Game,
    server: &'static str,
    source: InstalledSource,
) -> Result<(), &'static str> {
    if !crate::servers::roots::can_run(g, server) || g.rig.pending_run.is_some() {
        return Err("Invalid installed run request");
    }
    if crate::identity::run_cost(g, server) > 0 {
        g.rig.pending_run = Some(PendingRun {
            server,
            source,
            cost: RunCost::Toll,
        });
        g.phase = Phase::RigChoice;
        return Ok(());
    }
    crate::run::accepted_toll(g, server)
}

fn can_pay_resource_toll(g: &Game, server: &str) -> bool {
    g.credits[RUNNER] >= crate::identity::run_cost(g, server)
        && g.clicks[RUNNER] >= crate::servers::roots::run_clicks(g, server)
}

fn resource_targets(g: &Game) -> impl Iterator<Item = &'static str> + '_ {
    g.servers
        .iter()
        .map(|s| s.id)
        .filter(|s| resource_target(g, s))
}

fn resource_target(g: &Game, server: &str) -> bool {
    if !crate::servers::roots::can_run(g, server) {
        return false;
    }
    if g.rig.fire_start.is_some() {
        return server.starts_with("remote");
    }
    match g
        .rig
        .run_source
        .map(|i| card(g.rig.pieces[i].id).id.as_str())
    {
        Some("hannah_wheels_pilintra") => server.starts_with("remote"),
        // A toll is optional after committing the resource action. Only a
        // prohibition removes the server from the first choice.
        Some("debbie_downtown_moreira") => true,
        _ => available_central(g, server),
    }
}

pub(crate) fn audrey_paid(g: &mut Game) -> Result<(), &'static str> {
    let (slot, resume) = g.rig.audrey.take().ok_or("Missing Audrey activation")?;
    // A paid window can still have a run, or even a just-passed ICE.
    // Only the currently active encounter retains this strength change.
    if resume == Phase::EncounterIce
        && g.run
            .as_ref()
            .is_some_and(|r| !r.redirected && r.encounter.is_some())
    {
        if g.rig
            .pieces
            .get(slot)
            .is_none_or(|p| card(p.id).id != "audrey_v2")
        {
            return Err("Missing Audrey after grip trash");
        }
        crate::breakers::boost(g, slot, 3);
    }
    g.side = Side::Runner;
    g.phase = resume;
    Ok(())
}

pub fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if let Some(pending) = g.rig.spree {
        return pending.resolve(g, a);
    }
    if let Some(window) = g.rig.window {
        return window.resolve(g, a);
    }
    if g.run.as_ref().is_some_and(|r| r.ryo_trash) {
        let mut menu = Vec::new();
        choices(g, &mut menu);
        if g.side != Side::Corp || !menu.contains(&a) {
            return Err("Invalid Ryo HQ trash");
        }
        return crate::reactions::hq::trash(g, &[a.hand.unwrap()], false, |g| {
            g.run.as_mut().unwrap().ryo_trash = false;
            g.phase = Phase::Trigger;
            g.side = Side::Runner;
            resume_triggers(g)
        });
    }
    if untag::prompt(g).is_some()
        && let Some(q) = g.rig.untag.take()
    {
        return q.apply(g, a);
    }
    if g.rig.fire_start.is_some() {
        return select_resource_server(g, a);
    }
    if let Some(tool) = g.rig.tool.take() {
        return tool.apply(g, a);
    }
    if let Some(q) = g.rig.upkeep_choice.take() {
        return q.resolve(g, a);
    }
    if let Some(choice) = g.rig.challenge {
        return choice.resolve(g, a);
    }
    if g.rig.stargate.is_some() {
        return replacement::trash(g, a);
    }
    if g.rig.buffer.is_some() {
        return heap::recover(g, None, a);
    }
    if let Some(i) = g.rig.resource_choice {
        return resources::resolve(g, i, a);
    }
    if let Some((slot, paid)) = g.rig.ability_payment {
        if a.kind != "choice" || a.contribution.is_none() {
            return Err("Invalid ability payment");
        }
        return paid.pay(g, slot, a.contribution);
    }
    if g.rig.baker.is_some() {
        return baker::resolve(g, a);
    }
    if g.rig.safecracker.is_some() {
        return safecracker::resolve(g, a);
    }
    if let Some(slot) = g.rig.upkeep {
        return companions::resolve(g, slot, a);
    }
    if g.rig.nested.active() {
        return nested::resolve(g, a);
    }
    if let Some(p) = g.rig.drawing {
        return p.resolve(g, a);
    }
    if let Some(offer) = g.rig.offer {
        return offer.resolve(g, a);
    }
    if let Some(tag) = g.rig.tag {
        return tag.resolve(g, a);
    }
    if let Some((_, resume, _)) = g.rig.charge {
        let mut legal = Vec::new();
        choices(g, &mut legal);
        if !legal.contains(&a) {
            return Err("Invalid Runner charge choice");
        }
        if let Some(i) = a.rig {
            add_power(g, i)?;
        }
        g.rig.charge = None;
        g.phase = resume;
        if resume == Phase::EncounterIce && g.rig.break_window.is_some() {
            return crate::reactions::resume(g);
        }
        if resume == Phase::Access && crate::reactions::resolving(g, "steal") {
            return crate::reactions::resume(g);
        }
        if resume == Phase::Trigger {
            return resume_triggers(g);
        }
        return Ok(());
    }
    if let Some(i) = g.rig.rehost {
        let p = &g.rig.pieces[i];
        let site = hosts::target(g, p.host, a)?;
        hosts::rehost(g, i, site)?;
        g.rig.rehost = None;
        g.phase = Phase::Response;
        return Ok(());
    }
    if let Some((_, resume)) = g.rig.audrey {
        let i = a.hand.ok_or("Missing Audrey pump cost")?;
        let id = *g
            .deal
            .runner
            .hand
            .get(i)
            .ok_or("Invalid Audrey pump cost")?;
        if a.kind != "select" || a.purpose != Some("trash") || a.id != Some(id) {
            return Err("Invalid Audrey grip selection");
        }
        let heap = g.discard[RUNNER].len();
        g.discard[RUNNER].push(g.deal.runner.hand.remove(i));
        // Trash reactions inherit the public timing of the cost prompt.
        // The original paid window in rig.audrey still owns priority.
        let phase = if vacated_paid_window(g, resume.name()) {
            Phase::Movement
        } else {
            resume
        };
        if crate::encounter::reactions::grip_trash(
            g,
            heap,
            crate::encounter::Resume::Audrey(phase),
        )? {
            return Ok(());
        }
        return audrey_paid(g);
    }
    if g.rig.hosting.is_some() {
        return equipment::host(g, a);
    }
    if let Some(id) = economy::pending(g) {
        return economy::resolve(g, id, a);
    }
    if g.side != Side::Runner || a.kind != "choice" {
        return Err("Invalid Runner rig choice");
    }
    if let Some(PendingRun { server, .. }) = g.rig.toll() {
        if a.mode.is_some()
            || a.purpose.is_some()
            || can_pay_resource_toll(g, server) != a.answer.is_some()
        {
            return Err("Invalid resource run toll decision");
        }
        g.rig.pending_run = None;
        if a.answer != Some(true) {
            g.rig.run_source = None;
            g.phase = Phase::Response;
            return Ok(());
        }
        return crate::run::accepted_toll(g, server);
    }
    let i = choice_slot(g).ok_or("Missing Runner rig choice")?;
    if g.run.is_some() {
        if a.answer.ok_or("Missing Conduit response")? {
            *g.rig.pieces[i].virus.get_or_insert(0) += 1;
        }
        g.rig.conduit_at_end = None;
        crate::run::finish(g);
        return Ok(());
    }
    select_resource_server(g, a)
}

fn select_resource_server(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if a == (Action {
        kind: "choice",
        ..Action::default()
    }) && (g.rig.run_source.is_some() || g.rig.fire_start.is_some())
        && resource_targets(g).next().is_none()
    {
        g.rig.run_source = None;
        g.rig.fire_start = None;
        g.phase = Phase::Response;
        return Ok(());
    }
    let server = a.mode.ok_or("Missing resource run target")?;
    if a.kind != "choice" || a.purpose != Some("run") || !resource_targets(g).any(|s| s == server) {
        return Err("Invalid resource run target");
    }
    if g.rig.fire_start.is_some() {
        return crate::run::initiate(
            g,
            Action {
                kind: "run",
                server: Some(server),
                ..Default::default()
            },
        );
    }
    request_run(g, server)
}

pub(crate) fn trash_boomerang(g: &mut Game, i: usize) -> Option<usize> {
    let id = g.rig.pieces[i].id;
    let heap = trash_for_prompt(g, i);
    g.run
        .as_mut()
        .unwrap()
        .deferred
        .push(run_end::Deferred::ReturnCopy(id, heap));
    heap
}

pub(crate) fn remove_heap(g: &mut Game, i: usize) -> CardId {
    g.reactions.heap_removed(i);
    let rebase = |slot: &mut Option<usize>| {
        *slot = slot.and_then(|n| (n != i).then(|| n - usize::from(n > i)));
    };
    if let Some(offer) = &mut g.rig.offer
        && let Some(slot) = offer.heap_source()
    {
        rebase(slot);
    }
    rebase(&mut g.rig.nested.gacha_heap);
    if let Some(pending) = &mut g.rig.pending_run {
        rebase(&mut pending.source.heap);
    }
    if let Some((_, _, Charge::Trashed(heap))) = &mut g.rig.charge {
        rebase(heap);
    }
    if let Some(crate::breakers::PendingBreak::Select { heap, .. }) = &mut g.rig.pending_break {
        rebase(heap);
    }
    if let Some(breach_tools::Prompt::Arrange {
        owner: breach_tools::Owner::Trashed(slot),
        ..
    }) = &mut g.rig.tool
    {
        rebase(slot);
    }
    if let Some((_, slot)) = &mut g.rig.fire_start {
        rebase(slot);
    }
    if let Some((_, slot)) = &mut g.delayed.groove {
        rebase(slot);
    }
    let mut run = g.run.as_mut();
    while let Some(r) = run {
        if let Some(source) = &mut r.approach_source {
            rebase(&mut source.heap);
        }
        if let Some((_, slot)) = &mut r.fire {
            rebase(slot);
        }
        for source in &mut r.deferred {
            if let run_end::Deferred::ReturnCopy(_, slot) = source {
                rebase(slot);
            }
        }
        run = r.suspended.as_deref_mut();
    }
    g.discard[RUNNER].remove(i)
}

pub(crate) fn trash_source(g: &mut Game, i: usize) {
    trash_for_prompt(g, i);
}

// A paid program or hardware ability can keep its source as the focus of
// several prompts. The host enters the heap before any attached copies.
pub(crate) fn trash_for_prompt(g: &mut Game, i: usize) -> Option<usize> {
    let slot = g.discard[RUNNER].len();
    trash_destination(g, i);
    let entered = (g.discard[RUNNER].len() > slot).then_some(slot);
    let id = remove_source(g, i);
    if card(id).kind == Kind::Hardware {
        trash::hardware(g, slot);
    }
    entered
}

/// Runner-selected trash during an encounter can change the current ice's
/// strength before the next subroutine resolves.
pub(crate) fn runner_trash(g: &mut Game, i: usize) {
    trash_source(g, i);
}

/// A Corp trash and a return to the stack do not discount Boi-Tatá.
pub(crate) fn lose_to_corp(g: &mut Game, i: usize) {
    forced_trash(g, i);
}

/// Move the direct targets before their hosted descendants. This uses the
/// same batch ordering as a memory replacement, but never a Runner cost.
pub(crate) fn lose_batch_to_corp(g: &mut Game, mut slots: Vec<usize>) {
    let own = g.rig.trashed_own;
    remove_batch(g, &mut slots);
    g.rig.trashed_own = own;
}

fn forced_trash(g: &mut Game, i: usize) {
    let own = g.rig.trashed_own;
    // Corp and game trash do not trigger Hiram or count toward Boi-Tatá.
    trash_destination(g, i);
    remove_source(g, i);
    g.rig.trashed_own = own;
}

fn trash_destination(g: &mut Game, i: usize) {
    g.rig.trashed_own = Some(g.serial);
    let id = g.rig.pieces[i].id;
    if card(id).kind == Kind::Program {
        g.rig.trashed_program = Some(g.serial);
    }
    if card(id).id == "nanuq" {
        g.servers.removed.push(id);
    } else {
        let target = g.rig.pieces[i].target();
        let slot = g.discard[RUNNER].len();
        g.reactions.selected_rig_to_heap(target, slot);
        if let Some(pending) = &mut g.rig.pending_run
            && pending.source.target == target
        {
            pending.source.heap = Some(slot);
        }
        // The approach listener is matched later, even if a nested run
        // displaces this one while its source is trashed.
        let mut run = g.run.as_mut();
        while let Some(r) = run {
            if let Some(source) = &mut r.approach_source
                && source.target == target
            {
                source.heap = Some(slot);
            }
            run = r.suspended.as_deref_mut();
        }
        g.discard[RUNNER].push(id);
    }
}

/// Like placePower, test the target after incrementing. Environmental
/// Testing only listens to itself, including charges outside installation.
pub(crate) fn add_power(g: &mut Game, i: usize) -> Result<(), &'static str> {
    let p = &mut g.rig.pieces[i];
    let power = p.power.get_or_insert(0);
    *power = power.checked_add(1).ok_or("Power overflow")?;
    let id = p.id;
    if *power >= 4 && card(id).id == "environmental_testing" && !muted(g, i) {
        crate::reactions::immediate(g, "powerAdded", id);
        trash_source(g, i);
        g.credits[RUNNER] += 9;
    }
    Ok(())
}

fn hosted_this_breach(g: &Game, i: usize) -> bool {
    g.run
        .as_ref()
        .is_some_and(|r| r.hosted_from_archives.contains(&i))
}

// Keep uninstalled contents in their host's order. They do not consume
// memory or count as trashed installed programs.
fn release_contents(g: &mut Game, i: usize) {
    let visited = hosted_this_breach(g, i);
    let p = &mut g.rig.pieces[i];
    let named = match card(p.id).id.as_str() {
        "madani" => std::mem::take(&mut g.rig.madani),
        "bling" => std::mem::take(&mut g.rig.bling),
        _ => Vec::new(),
    };
    let children = std::iter::repeat_n(p.id, usize::from(std::mem::take(&mut p.copies)))
        .chain(g.rig.nested.take(i))
        .chain(std::mem::take(&mut p.extra_hosts))
        .chain(p.cupellation.take())
        .chain(named);
    let first = g.discard[0].len();
    for child in children {
        if card(child).side.is_corp() {
            g.archive(child, true);
        } else {
            g.discard[RUNNER].push(child);
            if card(child).kind == Kind::Event {
                event_trashed(g);
            }
        }
    }
    if let Some(r) = &mut g.run
        && g.discard[0].len() > first
    {
        // Heliamphora can add only one card per breach and Cupellation
        // holds only one. Only that last copy can have been visited here.
        r.add_archives(first..g.discard[0].len() - usize::from(visited));
    }
}

pub(crate) fn remove_source(g: &mut Game, mut i: usize) -> CardId {
    // All single removals, including costs paid during an encounter,
    // end this copy's strength effect before the next menu. Batch trash
    // handles modifiers separately, in the ice's original coordinates.
    remove_modifier(g, i);
    if g.rig.nested.child(i).is_some() {
        // A later rehost can put a grandchild before the original host.
        let target = g.rig.pieces[i].target();
        let children = g.rig.nested.children(i).collect();
        lose_batch_to_corp(g, children);
        i = target.slot(g).expect("Host outlives attached cards");
    }
    release_contents(g, i);
    detach(g, i)
}

fn detach(g: &mut Game, i: usize) -> CardId {
    if let Some(r) = &mut g.run {
        if i < r.displaced_boosts.len() {
            r.displaced_boosts.remove(i);
        }
        let rebase = |slot: &mut usize| {
            if *slot == i {
                return false;
            }
            if *slot > i {
                *slot -= 1;
            }
            true
        };
        r.no_break.retain_mut(rebase);
        r.hosted_from_archives.retain_mut(rebase);
    }
    hosts::leaving(g, i);
    let piece = g.rig.pieces.remove(i);
    if card(piece.id).id == "gamedragon_pro"
        && let Some(r) = &mut g.run
    {
        r.retained_boost = 0;
    }
    adjust_encounter(g, piece.id, -1);
    g.rig.nested.remove(i);
    let id = piece.id;
    if card(id).id == resources::BANKHAR {
        g.rig.bankhar = None;
    }
    // Later choices must refer to the same physical copies.
    let remaining = |source: usize| (source != i).then(|| source - usize::from(source > i));
    g.rig.muted.retain_mut(|(slot, _)| {
        let Some(n) = remaining(*slot) else {
            return false;
        };
        *slot = n;
        true
    });
    if crate::reactions::triggers(id).on_before_draw.is_some() {
        draw::refresh(g);
    }
    g.rig.run_source = g.rig.run_source.and_then(remaining);
    g.rig.lampades = g.rig.lampades.and_then(remaining);
    g.rig.hosting_access = g.rig.hosting_access.and_then(remaining);
    if let Some(e) = g.run.as_mut().and_then(|r| r.encounter.as_mut())
        && i < e.boosts.len()
    {
        e.boosts.remove(i);
    }
    id
}

/// Record every basic draw, even those before Verbal Plasticity is installed.
pub fn basic_draw(g: &mut Game) -> usize {
    let first = g.rig.basic_draw.replace(g.serial) != Some(g.serial);
    1 + usize::from(
        first
            && g.rig
                .pieces
                .iter()
                .enumerate()
                .any(|(i, p)| card(p.id).id == "verbal_plasticity" && !muted(g, i)),
    )
}

pub(crate) fn install_phase(g: &Game) -> Option<&'static str> {
    g.rig.installs.last().map(|frame| frame.phase)
}

/// Paid prompts resume their original window even when the run has moved
/// past its ice. An install and its child prompts retain the parent's timing.
pub(crate) fn vacated_paid_window(g: &Game, phase: &str) -> bool {
    let vacant = match phase {
        "approach-ice" => crate::approach::vacant(g),
        "encounter-ice" => g.run.as_ref().is_some_and(|r| r.encounter.is_none()),
        _ => false,
    };
    vacant
        && install_phase(g) != Some(phase)
        && !crate::reactions::install_parent(g).is_some_and(|p| p.run_phase() == phase)
}

pub fn choice_phase(g: &Game) -> &'static str {
    if let Some(stop) = g.rig.pending_stop {
        return stop.phase();
    }
    if let Some(phase) = install_phase(g) {
        return phase;
    }
    if let Some(pending) = g.rig.spree {
        return pending.resume.name();
    }
    if g.run.as_ref().is_some_and(|r| r.ryo_trash) {
        return "success";
    }
    if let Some(parent) = crate::reactions::install_parent(g) {
        return parent.run_phase();
    }
    if let Some(q) = &g.rig.untag {
        return q.phase();
    }
    if let Some(tool) = &g.rig.tool {
        return tool.phase();
    }
    if g.rig
        .pending
        .as_ref()
        .is_some_and(|p| matches!(p.request, InstallRequest::Success))
        || g.rig.nested.search_memory()
    {
        return "success";
    }
    if let Some(q) = g.rig.upkeep_choice {
        return q.phase();
    }
    if let Some(choice) = g.rig.challenge {
        return choice.phase();
    }
    if crate::reactions::resolving(g, "runStart") {
        return "initiation";
    }
    if g.rig.stargate.is_some() {
        return "success";
    }
    if let Some((_, resume)) = g.rig.buffer {
        return resume.name();
    }
    if let Some(selection) = g.rig.drawing {
        if g.run.as_ref().is_some_and(|r| r.ended) {
            return "run-end";
        }
        // A cost can interrupt a paid ability with a trash-triggered draw.
        // The draw owns the prompt, the original offer owns the run timing.
        if let Some(offer) = g.rig.offer
            && crate::reactions::resolving(g, "trash")
        {
            return offer.run_phase();
        }
        return draw::run_phase(g, selection);
    }
    if crate::reactions::resolving(g, "steal") {
        return "breach";
    }
    if let Some((_, resume)) = g.rig.audrey {
        return resume.name();
    }
    if let Some((_, paid)) = g.rig.ability_payment {
        return paid.phase.name();
    }
    if g.rig.baker.is_some() {
        return "approach-server";
    }
    if g.rig.safecracker.is_some() {
        return "success";
    }
    if (g.phase == Phase::Program || g.rig.nested.active())
        && g.rig.offer.is_none()
        && g.rig.nested.resume().is_none()
        && (event_install(g)
            || g.resolving
                .is_some_and(|id| card(id).id == "privileged_access"))
    {
        return "success";
    }
    if let Some(resume) = g.rig.nested.resume() {
        return resume.name();
    }
    if crate::reactions::current(g, "tag")
        && matches!(
            g.effect.success_tag,
            Some(crate::effects::SuccessTag::Privileged)
        )
    {
        return "success";
    }
    if let Some(tag) = g.rig.tag {
        return tag.phase(g);
    }
    if let Some(offer) = g.rig.offer {
        return offer.run_phase();
    }
    g.rig
        .charge
        .map_or("run-end", |(_, resume, _)| resume.name())
}

pub fn trigger_phase(g: &Game) -> &'static str {
    if let Some(window) = crate::reactions::interrupted_phase(g) {
        window.name()
    } else if !g.rig.installs.is_empty() {
        choice_phase(g)
    } else if crate::reactions::current(g, "success") {
        "success"
    } else if g.run.as_ref().is_some_and(|r| r.ended) {
        "run-end"
    } else if crate::reactions::resolving(g, "runStart") {
        "initiation"
    } else if crate::reactions::resolving(g, "steal") {
        "breach"
    } else {
        "success"
    }
}

pub(crate) fn resume_triggers(g: &mut Game) -> Result<(), &'static str> {
    use crate::reactions::{current, resume};

    if current(g, "install") {
        return install::resume(g);
    }
    if current(g, "success") {
        if !g.run.as_ref().is_some_and(|r| r.successful) {
            return Err("Missing successful run");
        }
    } else if !["turnStart", "turnEnd", "actionEnd", "score"]
        .iter()
        .any(|event| current(g, event))
    {
        return Err("Missing Runner reaction window");
    }
    g.phase = Phase::Trigger;
    g.side = Side::Runner;
    resume(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::game::Phase;

    fn game(grip: &[&str]) -> Game {
        crate::menu::test_game(Side::Runner, grip, 4, 20)
    }

    fn action(g: &Game, kind: &str) -> Action {
        let mut actions = Vec::new();
        g.actions(&mut actions);
        actions.into_iter().find(|a| a.kind == kind).unwrap()
    }

    fn play(g: &mut Game, kind: &str) {
        g.apply(action(g, kind)).unwrap();
        assert_eq!(g.phase, Phase::Response);
        for _ in 0..2 {
            g.apply(action(g, "continue")).unwrap();
        }
        assert_eq!(g.phase, Phase::Action);
    }

    #[test]
    fn talut_orders_power_and_strength_but_not_a_static_modifier() {
        for (name, power) in [("revolver", 6), ("propeller", 4)] {
            let mut g = game(&["cybertrooper_talut", name]);
            play(&mut g, "play");
            g.apply(action(&g, "play")).unwrap();
            let base = card(id(name).unwrap()).strength.unwrap();
            assert_eq!(crate::breakers::strength(&g, 1), base);
            assert_eq!(g.rig.pieces[1].power, None);
            let mut menu = vec![];
            g.actions(&mut menu);
            assert_eq!(menu.len(), 2);
            for (order, i) in menu.into_iter().zip([1, 0]) {
                assert_eq!((order.trigger, order.rig), (Some("install"), Some(i)));
                let mut branch = g.clone();
                branch.apply(order).unwrap();
                assert_eq!(branch.phase, Phase::Response);
                assert_eq!(branch.rig.pieces[1].power, Some(power));
                assert_eq!(crate::breakers::strength(&branch, 1), base + 2);
                branch.serial += 1;
                assert_eq!(crate::breakers::strength(&branch, 1), base);
            }
        }
        for (name, boost) in [("gauss", 5), ("mayfly", 0)] {
            let mut g = game(&["cybertrooper_talut", name]);
            play(&mut g, "play");
            play(&mut g, "play");
            let base = card(id(name).unwrap()).strength.unwrap();
            assert_eq!(crate::breakers::strength(&g, 1), base + boost);
        }
    }

    #[test]
    fn wizards_chest_does_not_reuse_central_runs_in_either_start_window() {
        let mut g = game(&["the_wizards_chest"]);
        g.apply(action(&g, "play")).unwrap();
        g.rig.successful_centrals = ALL;
        g.rig.first_success = Some(g.serial);
        assert_eq!(action(&g, "ability").rig, Some(0));
        for side in [Side::Corp, Side::Runner] {
            g.serial += 1;
            g.active = side;
            g.side = Side::Runner;
            g.phase = Phase::Start;
            let mut menu = vec![];
            g.actions(&mut menu);
            assert!(!menu.iter().any(|a| a.kind == "ability"));
        }
    }

    #[test]
    fn hermes_preserves_the_current_access_total_during_steal_reactions() {
        let mut g = game(&["hermes"]);
        play(&mut g, "play");
        g.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
        g.servers.sites[1].root.push(crate::servers::Installed {
            id: id("the_holo_man").unwrap(),
            instance: 4,
            faceup_agenda: false,
            rezzed: false,
            advancement: 0,
            credit: 0,
            power: 0,
            extra: Default::default(),
            serial: 1,
            seen: false,
        });
        g.deal.corp.deck = vec![id("oracle_thinktank").unwrap()];
        g.run = Some(crate::run::Run::default());
        let run = g.run.as_mut().unwrap();
        run.server = "rd";
        run.roots = vec![0];
        run.central = 1;
        crate::run::begin_access(&mut g).unwrap();
        let mut options = Vec::new();
        g.actions(&mut options);
        let central = options.into_iter().find(|a| a.site.is_none()).unwrap();
        g.apply(central).unwrap();
        let mut choices = Vec::new();
        g.actions(&mut choices);
        g.apply(
            choices
                .into_iter()
                .find(|a| a.access == Some("steal"))
                .unwrap(),
        )
        .unwrap();
        g.apply(action(&g, "select")).unwrap();
        let r = g.run.as_ref().unwrap();
        assert!(r.roots.is_empty());
        assert_eq!((r.index, r.total, g.side), (1, 2, Side::Corp));
    }

    #[test]
    fn bahia_installs_hermes_using_az_once_then_resumes_access() {
        let mut g = game(&["bahia_bands", "hermes", "simulchip"]);
        g.identities[RUNNER] = id("az_mccaffrey_mechanical_prodigy").unwrap();
        g.apply(action(&g, "play")).unwrap();
        g.apply(action(&g, "choice")).unwrap();
        for _ in 0..7 {
            g.apply(action(&g, "continue")).unwrap();
        }
        for mode in ["draw-2-cards", "install-at-a-1-credit-discount"] {
            let a = action(&g, "choice");
            assert_eq!(a.mode, Some(mode));
            g.apply(a).unwrap();
        }
        let select = action(&g, "select");
        assert_eq!(select.id, Some(id("hermes").unwrap()));
        assert_eq!(select.credit_cost, Some(0));
        g.apply(select).unwrap();
        assert_eq!(g.rig.pieces[0].id, id("hermes").unwrap());
        assert_eq!(g.rig.az_discount, Some(g.serial));
        assert_eq!(price(&g, id("simulchip").unwrap()), 1);
        assert_eq!(g.phase, Phase::Access);
    }

    #[test]
    fn detente_returns_distinct_copies_in_selection_order_then_runner_can_access() {
        for side in [Side::Runner, Side::Corp] {
            let mut g = game(&["detente"]);
            play(&mut g, "play");
            g.side = side;
            g.active = side;
            g.clicks[side as usize] = 2;
            g.deal.corp.hand.clear();
            let operation = id("hedge_fund").unwrap();
            let ice = id("ping").unwrap();
            g.rig.pieces[0].extra_hosts = vec![operation, operation, ice];
            g.apply(action(&g, "ability")).unwrap();
            assert_eq!(g.clicks[side as usize], 1);
            for j in [2, 0] {
                assert_eq!(g.side, side);
                let mut menu = vec![];
                g.actions(&mut menu);
                if j == 0 {
                    assert!(menu.iter().all(|a| a.rig_hosted != Some(2)));
                }
                g.apply(*menu.iter().find(|a| a.rig_hosted == Some(j)).unwrap())
                    .unwrap();
            }
            assert_eq!(g.rig.pieces[0].extra_hosts, [operation]);
            assert_eq!(g.deal.corp.hand, [ice, operation]);
            assert_eq!(g.side, Side::Runner);
            for yes in [true, false] {
                let mut fork = g.clone();
                let mut menu = vec![];
                fork.actions(&mut menu);
                fork.apply(*menu.iter().find(|a| a.answer == Some(yes)).unwrap())
                    .unwrap();
                if yes {
                    assert_eq!(fork.phase, Phase::Access);
                    assert!(fork.visible_hand(Side::Corp).all(|id| id.is_none()));
                    fork.apply(action(&fork, "choice")).unwrap();
                }
                assert_eq!((fork.side, fork.phase), (side, Phase::Response));
                assert!(fork.run.is_none());
                assert!(!fork.rig.hq_success());
            }
        }
    }

    #[test]
    fn methuselah_trashes_only_hardware_and_credits_remain_run_only() {
        let mut g = game(&["methuselah", "sure_gamble", "swift"]);
        play(&mut g, "play");
        g.apply(action(&g, "run")).unwrap();
        let mut menu = vec![];
        g.actions(&mut menu);
        assert_eq!(menu.len(), 2);
        assert_eq!((menu[0].hand, menu[0].purpose), (Some(1), Some("trash")));
        assert_eq!(menu[1].mode, Some("decline"));
        let mut decline = g.clone();
        decline.apply(menu[1]).unwrap();
        assert_eq!(decline.phase, Phase::Initiation);
        assert!(decline.discard[1].is_empty());
        g.apply(menu[0]).unwrap();
        assert_eq!(g.phase, Phase::Initiation);
        assert_eq!(g.discard[1], [id("swift").unwrap()]);
        assert_eq!(credits::installed(&g, credits::Purpose::Other), 2);
        g.run.as_mut().unwrap().ended = true;
        assert_eq!(credits::installed(&g, credits::Purpose::Other), 0);
        assert_eq!(g.rig.pieces[0].credit, 2);
    }

    #[test]
    fn masterwork_draws_once_and_can_install_hardware_during_initiation() {
        let mut g = game(&["masterwork_v37", "t400_memory_diamond", "sure_gamble"]);
        let gamble = id("sure_gamble").unwrap();
        g.deal.runner.deck = vec![gamble; 3];
        play(&mut g, "play");
        assert_eq!(g.deal.runner.deck.len(), 2);
        assert!(g.rig.limit_used(&g.rig.pieces[0], g.serial));
        let fee = price(&g, id("t400_memory_diamond").unwrap()) + 1;
        g.credits[1] = fee;
        g.rig.pieces[0].advancement = 2;
        g.apply(action(&g, "run")).unwrap();
        assert_eq!(
            focus(&g),
            json!({"id":"masterwork_v37","counters":{"advancement":2}})
        );
        let mut menu = Vec::new();
        g.actions(&mut menu);
        assert_eq!(menu.len(), 2);
        assert_eq!((menu[0].hand, menu[0].credit_cost), (Some(0), Some(fee)));
        assert_eq!(menu[1].mode, Some("decline"));
        let mut decline = g.clone();
        decline.apply(menu[1]).unwrap();
        assert_eq!(
            (decline.phase, decline.credits[1]),
            (Phase::Initiation, fee)
        );
        g.apply(menu[0]).unwrap();
        assert_eq!((g.phase, g.credits[1]), (Phase::Initiation, 0));
        assert_eq!(g.deal.runner.deck.len(), 2);
        assert_eq!(g.rig.pieces.len(), 2);
    }

    #[test]
    fn shackleton_interrupts_a_paid_install_before_the_card_enters_play() {
        let mut g = crate::menu::test_game(Side::Corp, &["shackleton_grid"], 3, 12);
        let on_archives = |g: &Game| {
            let mut menu = vec![];
            g.actions(&mut menu);
            menu.into_iter()
                .find(|a| a.server == Some("archives"))
                .unwrap()
        };
        g.apply(on_archives(&g)).unwrap();
        g.servers.sites[2].root[0].rezzed = true;
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[RUNNER] = 4;
        g.credits[RUNNER] = 20;
        let gamble = id("sure_gamble").unwrap();
        let hardware = id("t400_memory_diamond").unwrap();
        g.deal.runner.hand = vec![id("masterwork_v37").unwrap(), hardware, gamble, gamble];
        g.deal.runner.deck = vec![gamble; 3];
        play(&mut g, "play");
        g.bad_pub = 1;
        g.apply(on_archives(&g)).unwrap();
        let select = action(&g, "select");
        let balance = g.credits[RUNNER] - select.credit_cost.unwrap() + 1;
        g.apply(select).unwrap();
        let mut menu = vec![];
        g.actions(&mut menu);
        g.apply(
            menu.into_iter()
                .find(|a| a.contribution == Some(1))
                .unwrap(),
        )
        .unwrap();
        let timing = |g: &Game| crate::tensor::run_phase(g, g.run.as_ref().unwrap());
        assert_eq!((g.side, timing(&g)), (Side::Corp, "initiation"));
        assert_eq!(g.credits[RUNNER], balance);
        assert_eq!(g.deal.runner.hand, [gamble; 3]);
        assert_eq!(g.rig.program_id(), Some(hardware));
        assert_eq!(g.rig.pieces.len(), 1);
        let mut answers = vec![];
        g.actions(&mut answers);
        assert_eq!(
            answers.iter().map(|a| a.answer).collect::<Vec<_>>(),
            [Some(true), Some(false)]
        );
        let mut lethal = g.clone();
        lethal.apply(answers[0]).unwrap();
        assert_eq!(
            (lethal.reason, timing(&lethal)),
            (Some("flatline"), "initiation")
        );
        assert_eq!(lethal.rig.pieces.len(), 1);

        for accept in [false, true] {
            let mut branch = g.clone();
            if accept {
                // With four cards the Runner survives and Strike Fund interrupts.
                branch.deal.runner.hand.push(id("strike_fund").unwrap());
                branch.apply(answers[0]).unwrap();
                assert_eq!(
                    (branch.phase, timing(&branch)),
                    (Phase::Damage, "initiation")
                );
                assert_eq!(branch.rig.program_id(), Some(hardware));
                branch.apply(action(&branch, "choice")).unwrap();
            } else {
                branch.apply(answers[1]).unwrap();
            }
            assert_eq!(
                (branch.side, branch.phase),
                (Side::Runner, Phase::Initiation)
            );
            assert_eq!(
                branch.servers.sites[2].root[0].extra.shackleton,
                accept.then_some(g.serial)
            );
            assert_eq!(
                branch.credits[RUNNER],
                if accept { balance + 2 } else { balance }
            );
            assert_eq!(branch.rig.program_id(), None);
            assert_eq!(branch.rig.pieces.len(), 2);
            assert_eq!(branch.rig.pieces[1].id, hardware);
        }
    }

    #[test]
    fn run_start_padma_checks_for_power_after_the_chosen_masterwork_install() {
        let mut start = game(&["masterwork_v37", "endurance"]);
        let padma = id("captain_padma_isbister_intrepid_explorer").unwrap();
        start.identities[1] = padma;
        start.deal.runner.deck = vec![id("sure_gamble").unwrap(); 3];
        play(&mut start, "play");
        let mut menu = vec![];
        start.actions(&mut menu);
        start
            .apply(*menu.iter().find(|a| a.server == Some("rd")).unwrap())
            .unwrap();
        start.actions(&mut menu);
        assert_eq!(menu.len(), 2);
        assert_eq!((menu[0].id, menu[0].rig), (Some(padma), None));
        assert_eq!(menu[1].rig, Some(0));
        assert!(menu.iter().all(|a| a.trigger == Some("runStart")));

        for (first, expected) in [(menu[0], 3), (menu[1], 4)] {
            let mut g = start.clone();
            g.apply(first).unwrap();
            let install = action(&g, "select");
            assert_eq!(install.hand, Some(0));
            g.apply(install).unwrap();
            if first.rig.is_some() {
                assert_eq!(choice_phase(&g), "initiation");
                let charge = action(&g, "select");
                assert_eq!(charge.rig, Some(0));
                g.apply(charge).unwrap();
            }
            assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
            assert_eq!(g.rig.pieces[0].id, id("endurance").unwrap());
            assert_eq!(g.rig.pieces[0].power, Some(expected));
            assert!(!crate::reactions::resolving(&g, "runStart"));
        }
    }

    #[test]
    fn run_start_side_hustle_waits_for_class_act_before_the_other_copy() {
        let mut g = game(&["side_hustle", "the_class_act", "side_hustle"]);
        for _ in 0..3 {
            play(&mut g, "play");
        }
        g.deal.runner.deck = vec![id("sure_gamble").unwrap(), id("cleaver").unwrap()];
        g.rig.pieces[0].credit = 5;
        let credits = g.credits[1];
        g.apply(action(&g, "run")).unwrap();
        let first = action(&g, "choice");
        assert_eq!(first.rig, Some(0));
        g.apply(first).unwrap();
        assert_eq!(g.phase, Phase::RigChoice);
        assert_eq!(focus_id(&g), id("the_class_act").ok());
        assert_eq!(g.credits[1], credits + 6);
        assert_eq!(g.rig.pieces[1].credit, 1);
        assert!(g.deal.runner.hand.is_empty());
        let bottom = action(&g, "select");
        assert_eq!(bottom.deck_position, Some(2));
        g.apply(bottom).unwrap();
        assert_eq!(g.deal.runner.hand, [id("sure_gamble").unwrap()]);
        assert_eq!(g.deal.runner.deck, [id("cleaver").unwrap()]);
        assert_eq!(g.rig.pieces[1].credit, 2);
        assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
        assert!(!crate::reactions::resolving(&g, "runStart"));
    }

    #[test]
    fn knickknack_resumes_run_start_after_memory_and_first_draw() {
        for crowded in [false, true] {
            let mut g = game(&[]);
            for name in ["knickknack_obrian", "supercorridor", "the_class_act"] {
                place(&mut g, id(name).unwrap(), 0, None).unwrap();
            }
            place(&mut g, id("side_hustle").unwrap(), 1, None).unwrap();
            if crowded {
                for name in ["stargate", "leech", "stargate"] {
                    place(&mut g, id(name).unwrap(), 0, None).unwrap();
                }
            }
            let top = id("sure_gamble").unwrap();
            let bottom = id("cleaver").unwrap();
            g.deal.runner.deck = vec![top, bottom];
            let credits = g.credits[RUNNER];
            let gain = card(id("supercorridor").unwrap()).cost.unwrap();
            g.apply(action(&g, "run")).unwrap();
            let first = action(&g, "choice");
            assert_eq!(first.rig, Some(0));
            g.apply(first).unwrap();
            let trash = action(&g, "select");
            assert_eq!(trash.rig, Some(1));
            g.apply(trash).unwrap();
            if crowded {
                assert_eq!(g.credits[RUNNER], credits);
                let release = action(&g, "select");
                assert_eq!(release.purpose, Some("trash"));
                g.apply(release).unwrap();
                assert!(g.rig.memory() <= g.rig.max_memory());
            }
            assert_eq!(focus_id(&g), id("the_class_act").ok());
            assert!(g.deal.runner.hand.is_empty());
            assert_eq!(g.credits[RUNNER], credits + gain);
            assert_eq!(g.rig.pieces[2].credit, 1);
            g.apply(action(&g, "select")).unwrap();
            assert_eq!(g.deal.runner.hand, [top]);
            assert_eq!(g.deal.runner.deck, [bottom]);
            assert_eq!(g.credits[RUNNER], credits + gain);
            assert_eq!(g.rig.pieces[2].credit, 2);
            assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
            assert!(!crate::reactions::resolving(&g, "runStart"));
        }
    }

    #[test]
    fn run_start_removes_knickknacks_trashed_listener_before_the_next_order() {
        let mut g = game(&["knickknack_obrian", "side_hustle", "side_hustle"]);
        for _ in 0..3 {
            play(&mut g, "play");
        }
        g.apply(action(&g, "run")).unwrap();
        let first = action(&g, "choice");
        assert_eq!(first.rig, Some(0));
        g.apply(first).unwrap();
        let trash = action(&g, "select");
        assert_eq!(trash.rig, Some(1));
        g.apply(trash).unwrap();
        assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
        assert_eq!(g.discard[1], [id("side_hustle").unwrap()]);
        assert_eq!(g.rig.pieces[1].credit, 2);
    }

    #[test]
    fn replacing_masterwork_removes_its_first_hardware_listener() {
        let mut g = game(&["masterwork_v37", "hermes"]);
        g.deal.runner.deck = vec![id("sure_gamble").unwrap(); 3];
        play(&mut g, "play");
        g.serial += 2;
        g.apply(action(&g, "run")).unwrap();
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.phase, Phase::Initiation);
        assert_eq!(g.deal.runner.deck.len(), 2);
        assert_eq!(g.discard[1], [id("masterwork_v37").unwrap()]);
    }

    #[test]
    fn nurse_hanh_counts_only_newly_turned_archives_before_access() {
        let mut g = game(&["nurse_hanh"]);
        play(&mut g, "play");
        let mut few = g.clone();
        for (g, faceup) in [(&mut g, false), (&mut few, true)] {
            g.archive(id("hedge_fund").unwrap(), faceup);
            g.archive(id("hedge_fund").unwrap(), false);
            let mut options = Vec::new();
            g.actions(&mut options);
            g.apply(
                options
                    .into_iter()
                    .find(|a| a.kind == "run" && a.server == Some("archives"))
                    .unwrap(),
            )
            .unwrap();
            for _ in 0..7 {
                g.apply(action(g, "continue")).unwrap();
            }
            assert_eq!(g.phase, Phase::SelectAccess);
            assert_eq!(g.archives_public, [true, true]);
        }
        assert_eq!(g.deal.runner.hand.len(), 2);
        assert!(few.deal.runner.hand.is_empty());
    }

    #[test]
    fn flyswatter_returns_corp_approach_priority_after_both_purge_orders() {
        let mut g = game(&[]);
        let ice = id("flyswatter").unwrap();
        g.servers.sites[0].ice.push(crate::servers::Installed {
            id: ice,
            instance: 1,
            rezzed: false,
            faceup_agenda: false,
            seen: false,
            advancement: 0,
            credit: 0,
            power: 0,
            serial: 1,
            extra: Default::default(),
        });
        let program = id("physarum_entangler").unwrap();
        for _ in 0..2 {
            place(&mut g, program, 0, Some(("hq", true, 0))).unwrap();
        }
        g.apply(action(&g, "run")).unwrap();
        for _ in 0..3 {
            g.apply(action(&g, "continue")).unwrap();
        }
        g.apply(action(&g, "rez")).unwrap();
        assert_eq!((g.phase, g.side), (Phase::Trigger, Side::Runner));
        assert_eq!(trigger_phase(&g), "approach-ice");
        let mut order = vec![];
        g.actions(&mut order);
        assert_eq!(order.len(), 2);
        for choice in order {
            assert_eq!(choice.trigger, Some("purge"));
            let mut branch = g.clone();
            branch.apply(choice).unwrap();
            assert_eq!(branch.discard[1], [program; 2]);
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::ApproachIce, Side::Corp)
            );
            branch.apply(action(&branch, "continue")).unwrap();
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::ApproachIce, Side::Runner)
            );
        }
    }

    #[test]
    fn purge_clears_counters_then_orders_hosted_copies_and_heliamphora() {
        let mut g = crate::menu::test_game(Side::Corp, &["palisade", "palisade"], 5, 10);
        for server in ["hq", "rd"] {
            let mut moves = vec![];
            g.actions(&mut moves);
            let ice = moves
                .into_iter()
                .find(|a| a.server == Some(server))
                .unwrap();
            g.apply(ice).unwrap();
            for _ in 0..2 {
                g.apply(action(&g, "continue")).unwrap();
            }
        }
        let bypass = id("physarum_entangler").unwrap();
        let host = id("heliamphora").unwrap();
        place(&mut g, bypass, 0, Some(("rd", true, 0))).unwrap();
        place(&mut g, host, 0, None).unwrap();
        place(&mut g, bypass, 0, Some(("hq", true, 0))).unwrap();
        place(&mut g, id("leech").unwrap(), 0, None).unwrap();
        g.rig.pieces[3].virus = Some(2);
        let hedge = id("hedge_fund").unwrap();
        g.deal.corp.hand = vec![hedge; 2];
        g.apply(action(&g, "purge")).unwrap();
        assert_eq!(
            (g.side, g.phase, g.clicks[0]),
            (Side::Runner, Phase::Trigger, 0)
        );
        assert_eq!(g.rig.pieces[3].virus, Some(0));
        assert_eq!(g.deal.corp.hand, [hedge, hedge]);
        let mut moves = vec![];
        g.actions(&mut moves);
        assert_eq!(moves.len(), 3);
        for a in moves {
            assert_eq!(a.trigger, Some("purge"));
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!(branch.deal.corp.hand.is_empty(), a.id == Some(host));
            assert_eq!(branch.discard[1], [a.id.unwrap()]);
            branch.apply(action(&branch, "choice")).unwrap();
            assert_eq!((branch.side, branch.phase), (Side::Corp, Phase::Response));
            assert_eq!(branch.discard[0], [hedge; 2]);
            assert_eq!(branch.archives_public, [false; 2]);
            assert_eq!(branch.discard[1].len(), 3);
            assert_eq!(branch.rig.pieces.len(), 1);
            assert_eq!(branch.rig.pieces[0].virus, Some(0));
        }
    }

    #[test]
    fn shelter_interrupts_ob_after_install_before_free_rez_and_bass_clicks() {
        let mut g = crate::menu::test_game(Side::Corp, &[], 1, 10);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        place(&mut g, id("lago_paranoa_shelter").unwrap(), 0, None).unwrap();
        let gamble = id("sure_gamble").unwrap();
        g.deal.runner.hand.clear();
        g.deal.runner.deck = vec![gamble; 2];
        g.deal.corp.deck = vec![id("regolith_mining_license").unwrap()];
        assert!(crate::identity::ob::pause(
            &mut g,
            id("bass_ch1r180g4").unwrap()
        ));
        g.apply(action(&g, "choice")).unwrap();
        g.apply(action(&g, "select")).unwrap();
        let mut targets = vec![];
        g.actions(&mut targets);
        g.apply(
            targets
                .into_iter()
                .find(|a| a.server == Some("new"))
                .unwrap(),
        )
        .unwrap();
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
        assert!(!g.servers.sites[3].root[0].rezzed);
        assert_eq!(g.clicks[0], 1);
        let mut options = vec![];
        g.actions(&mut options);
        assert_eq!(options.len(), 2);
        for a in options {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Corp));
            assert!(branch.servers.sites[3].root[0].rezzed);
            assert_eq!(branch.servers.sites[3].root[0].credit, 15);
            assert_eq!((branch.clicks[0], branch.credits[0]), (3, 10));
            assert_eq!(
                branch.deal.runner.hand.len(),
                usize::from(a.answer.unwrap())
            );
            assert!(!crate::reactions::current(&branch, "install"));
        }
    }

    #[test]
    fn shelter_pauses_powers_install_until_mill_and_draw_before_next_score_trigger() {
        let mut g = crate::menu::test_game(
            Side::Corp,
            &[
                "the_powers_that_be",
                "offworld_office",
                "tiered_subscription",
            ],
            3,
            10,
        );
        let choose = |g: &mut Game, find: fn(&Action) -> bool| {
            let mut menu = vec![];
            g.actions(&mut menu);
            let a = menu.into_iter().find(find).unwrap();
            g.apply(a).unwrap();
        };
        choose(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        choose(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        g.servers.sites[3].root[0].rezzed = true;
        g.servers.sites[4].root[0].advancement = 4;
        g.serial += 2;
        place(&mut g, id("lago_paranoa_shelter").unwrap(), 0, None).unwrap();
        g.deal.runner.hand.clear();
        g.deal.runner.deck = vec![id("strike_fund").unwrap(), id("sure_gamble").unwrap()];
        let credits = g.credits[0];
        g.apply(action(&g, "score")).unwrap();
        choose(&mut g, |a| a.id == id("the_powers_that_be").ok());
        choose(&mut g, |a| a.id == id("tiered_subscription").ok());
        choose(&mut g, |a| a.server == Some("new"));
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
        assert_eq!(g.credits[0], credits);
        for accept in [true, false] {
            let mut branch = g.clone();
            let mut options = vec![];
            branch.actions(&mut options);
            let pick = options
                .into_iter()
                .find(|a| a.answer == Some(accept))
                .unwrap();
            branch.apply(pick).unwrap();
            if accept {
                assert_eq!(branch.phase, Phase::Damage);
                assert_eq!(branch.credits[0], credits);
                choose(&mut branch, |a| a.answer == Some(true));
            }
            assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Corp));
            assert_eq!(branch.credits[0], credits + 7);
            assert_eq!(branch.deal.runner.hand.len(), usize::from(accept));
            assert!(branch.servers.agenda_id().is_none());
        }
    }

    #[test]
    fn shelter_mills_before_drawing_and_waits_for_the_milled_card() {
        let mut g = crate::menu::test_game(Side::Corp, &["offworld_office"; 2], 3, 10);
        place(&mut g, id("lago_paranoa_shelter").unwrap(), 0, None).unwrap();
        g.deal.runner.hand.clear();
        let steel = id("steelskin_scarring").unwrap();
        let gamble = id("sure_gamble").unwrap();
        g.deal.runner.deck = vec![steel, gamble, gamble, gamble, gamble];
        g.apply(action(&g, "play")).unwrap();
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
        assert!(g.rig.limit_used(&g.rig.pieces[0], g.serial));
        let offer = action(&g, "choice");
        assert_eq!(
            (offer.answer, offer.purpose),
            (Some(true), Some("optional"))
        );
        g.apply(offer).unwrap();
        assert_eq!(g.phase, Phase::Damage);
        assert_eq!(g.discard[1], [steel]);
        assert!(g.deal.runner.hand.is_empty());
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(g.deal.runner.hand, [gamble; 3]);
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Corp));
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        play(&mut g, "play");
        assert_eq!(g.deal.runner.deck, [gamble]);
    }

    #[test]
    fn empty_stack_shelter_leaves_a_nested_corp_install_choice_in_place() {
        let mut g = game(&[]);
        place(&mut g, id("lago_paranoa_shelter").unwrap(), 0, None).unwrap();
        g.deal.runner.deck.clear();
        g.apply(action(&g, "run")).unwrap();
        g.phase = Phase::RootChoice;
        g.side = Side::Corp;
        resources::root_install(&mut g.rig, g.serial);
        assert!(g.rig.shelter_pending);
        resources::after_install(&mut g).unwrap();
        assert_eq!((g.phase, g.side), (Phase::RootChoice, Side::Corp));
        assert!(!g.rig.shelter_pending);
        g.deal.runner.deck.push(id("sure_gamble").unwrap());
        resources::root_install(&mut g.rig, g.serial);
        assert!(!g.rig.shelter_pending);
    }

    #[test]
    fn shelter_counts_a_root_installed_before_the_resource_enters_play() {
        let mut g = crate::menu::test_game(Side::Corp, &["offworld_office"; 2], 3, 10);
        play(&mut g, "play");
        place(&mut g, id("lago_paranoa_shelter").unwrap(), 0, None).unwrap();
        assert!(g.rig.limit_used(&g.rig.pieces[0], g.serial));
        play(&mut g, "play");
        g.serial += 2;
        assert!(!g.rig.limit_used(&g.rig.pieces[0], g.serial));
    }

    #[test]
    fn ghosttongue_self_damage_and_discount_agree_with_the_play_quote() {
        let mut g = game(&["ghosttongue", "sure_gamble", "sure_gamble"]);
        play(&mut g, "play");
        assert_eq!((g.core, g.deal.runner.hand.len()), (1, 1));
        g.credits[1] = 4;
        assert_eq!(action(&g, "play").credit_cost, Some(4));
        play(&mut g, "play");
        assert_eq!(g.credits[1], 9);
        assert_eq!(event_price(&g, id("transfer_of_wealth").unwrap()), Some(0));
    }

    #[test]
    fn event_toll_without_credits_offers_only_the_acknowledgement() {
        let mut g = game(&["transfer_of_wealth"]);
        g.identities[0] = id("earth_station_sea_headquarters").unwrap();
        g.credits[1] = 0;
        g.apply(action(&g, "play")).unwrap();
        assert_eq!(g.rig.first_run_event, Some(g.serial));
        let mut options = Vec::new();
        g.actions(&mut options);
        assert_eq!(
            options,
            [Action {
                kind: "choice",
                ..Default::default()
            }]
        );
        g.apply(options[0]).unwrap();
        assert_eq!(
            (g.phase, g.credits[1], g.clicks[1]),
            (Phase::Response, 0, 3)
        );
        assert!(g.run.is_none());
        assert_eq!(g.discard[1], [id("transfer_of_wealth").unwrap()]);
    }

    #[test]
    fn amanuensis_can_spend_one_power_after_removing_a_tag() {
        let mut g = game(&["amanuensis"]);
        play(&mut g, "play");
        g.tags = 2;
        g.rig.pieces[0].power = Some(1);
        g.apply(action(&g, "remove-tag")).unwrap();
        assert_eq!((g.tags, g.phase), (1, Phase::RigChoice));
        let mut decline = g.clone();
        decline
            .apply(Action {
                answer: Some(false),
                ..action(&g, "choice")
            })
            .unwrap();
        assert_eq!(decline.rig.pieces[0].power, Some(1));
        assert!(decline.deal.runner.hand.is_empty());
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(g.rig.pieces[0].power, Some(0));
        assert_eq!(g.deal.runner.hand.len(), 2);
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Response));
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        play(&mut g, "remove-tag");
    }

    #[test]
    fn amelia_earhart_requires_three_central_accesses_and_optional_trash() {
        let mut g = game(&["amelia_earhart"]);
        play(&mut g, "play");
        g.rig.pieces[0].power = Some(2);
        g.apply(action(&g, "run")).unwrap();
        let mut short = g.clone();
        short.run.as_mut().unwrap().index = 2;
        crate::run::finish(&mut short);
        assert_eq!(short.rig.pieces[0].power, Some(2));
        g.run.as_mut().unwrap().index = 3;
        crate::run::finish(&mut g);
        assert_eq!(g.rig.pieces[0].power, Some(3));
        g.phase = Phase::Start;
        g.credits[0] = 8;
        test_runner_start(&mut g).unwrap();
        assert_eq!(g.phase, Phase::RigChoice);
        let mut decline = g.clone();
        decline
            .apply(Action {
                answer: Some(false),
                ..action(&g, "choice")
            })
            .unwrap();
        assert_eq!((decline.credits[0], decline.rig.pieces.len()), (8, 1));
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(g.credits[0], 0);
        assert!(g.rig.pieces.is_empty());
        assert_eq!(g.discard[1], [id("amelia_earhart").unwrap()]);
    }

    fn to_access(g: &mut Game) {
        assert_eq!(g.phase, Phase::Initiation);
        for _ in 0..7 {
            g.apply(action(g, "continue")).unwrap();
        }
        assert_eq!(g.phase, Phase::Access);
    }

    #[test]
    fn artist_equipment_and_income_are_independent_once_per_turn_abilities() {
        let mut g = game(&["the_artist", "t400_memory_diamond", "cleaver"]);
        play(&mut g, "play");
        // Cohort Guidance Program can place an advancement on a Runner resource.
        g.rig.pieces[0].advancement = 1;
        let mut menu = vec![];
        g.actions(&mut menu);
        let start = g.credits[RUNNER];
        let gain = *menu
            .iter()
            .find(|a| a.ability_mode == Some("gain"))
            .unwrap();
        g.apply(gain).unwrap();
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        assert_eq!(g.credits[RUNNER], start + 2);
        menu.clear();
        g.actions(&mut menu);
        assert!(!menu.contains(&gain));
        let install = *menu
            .iter()
            .find(|a| a.ability_mode == Some("install"))
            .unwrap();
        g.apply(install).unwrap();
        assert_eq!(
            focus(&g),
            json!({"id":"the_artist","counters":{"advancement":1}})
        );
        let target = action(&g, "select");
        let fee = (price(&g, target.id.unwrap()) - 1).max(0);
        assert_eq!(target.credit_cost, Some(fee));
        g.apply(target).unwrap();
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        assert_eq!(g.credits[RUNNER], start + 2 - fee);
        menu.clear();
        g.actions(&mut menu);
        assert!(!menu.contains(&install));
        assert_eq!(g.clicks[RUNNER], 1);
    }

    #[test]
    fn gachapon_returns_to_keep_selection_after_the_mid_run_cookbook_choice() {
        let mut g = game(&["cookbook", "gachapon"]);
        play(&mut g, "play");
        play(&mut g, "play");
        let audrey = id("audrey_v2").unwrap();
        g.deal.runner.deck = vec![id("sure_gamble").unwrap(); 6];
        g.deal.runner.deck[0] = audrey;
        g.apply(action(&g, "run")).unwrap();
        g.apply(action(&g, "ability")).unwrap();
        let mut picks = Vec::new();
        g.actions(&mut picks);
        g.apply(picks.into_iter().find(|a| a.other == Some(0)).unwrap())
            .unwrap();
        for yes in [false, true] {
            let mut branch = g.clone();
            let mut choices = Vec::new();
            branch.actions(&mut choices);
            branch
                .apply(choices.into_iter().find(|a| a.answer == Some(yes)).unwrap())
                .unwrap();
            let installed = branch.rig.pieces.last().unwrap();
            assert_eq!(
                (installed.id, installed.virus.unwrap_or(0)),
                (audrey, u16::from(yes))
            );
            let mut keep = Vec::new();
            branch.actions(&mut keep);
            assert_eq!(keep.iter().filter(|a| a.other.is_some()).count(), 5);
        }
    }

    #[test]
    fn cookbook_addition_is_independent_of_install_order() {
        let mut g = game(&["cookbook", "fermenter"]);
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        if g.phase == Phase::Program {
            g.apply(decline()).unwrap();
        }
        let mut menu = vec![];
        g.actions(&mut menu);
        assert_eq!(menu.len(), 2);
        for order in menu {
            let mut state = g.clone();
            state.apply(order).unwrap();
            let mut answers = vec![];
            state.actions(&mut answers);
            assert_eq!(answers[0].answer, Some(true));
            state.apply(answers[0]).unwrap();
            assert_eq!(state.rig.pieces[1].virus, Some(2));
            assert_eq!(state.phase, Phase::Response);
        }
    }

    #[test]
    fn beatriz_commits_both_clicks_before_earth_station_offers_or_denies_hq() {
        let mut g = game(&["beatriz_friere_gonzalez"]);
        g.identities[0] = id("earth_station_sea_headquarters").unwrap();
        play(&mut g, "play");
        g.clicks[RUNNER] = 2;
        for credits in [0, 1] {
            let mut offer = g.clone();
            offer.credits[RUNNER] = credits;
            offer.apply(action(&offer, "ability")).unwrap();
            assert_eq!((offer.phase, offer.clicks[RUNNER]), (Phase::RigChoice, 0));
            assert_eq!(focus_id(&offer), id("beatriz_friere_gonzalez").ok());
            assert!(offer.run.is_none());
            let mut menu = vec![];
            offer.actions(&mut menu);
            let answers: Vec<_> = menu.iter().map(|a| a.answer).collect();
            if credits == 0 {
                assert_eq!(answers, [None]);
            } else {
                assert_eq!(answers, [Some(true), Some(false)]);
            }
            for a in menu {
                let mut g = offer.clone();
                g.apply(a).unwrap();
                assert_eq!(g.clicks[RUNNER], 0);
                if a.answer == Some(true) {
                    assert_eq!(g.phase, Phase::Initiation);
                    assert_eq!(g.credits[RUNNER], 0);
                    assert_eq!(g.rig.run_source, Some(0));
                    assert_eq!(g.run.unwrap().server, "hq");
                } else {
                    assert_eq!((g.phase, g.credits[RUNNER]), (Phase::Response, credits));
                    assert!(g.run.is_none() && g.rig.run_source.is_none());
                    assert!(available_central(&g, "hq"));
                }
            }
        }
    }

    fn cold_site(g: &mut Game, server: &'static str) {
        let mut corp = crate::menu::test_game(Side::Corp, &["cold_site_server"], 3, 5);
        let mut menu = vec![];
        corp.actions(&mut menu);
        let install = menu
            .iter()
            .find(|a| a.hand == Some(0) && a.server == Some(server))
            .unwrap();
        corp.apply(*install).unwrap();
        let tax = corp.servers.get_mut((server, false, 0)).unwrap();
        tax.rezzed = true;
        tax.power = 1;
        g.servers = corp.servers;
    }

    #[test]
    fn cold_site_checks_remaining_clicks_after_a_fixed_server_activation() {
        for (name, server) in [
            ("baker", "archives"),
            ("eru_ayase_pessoa", "archives"),
            ("stargate", "rd"),
            ("conduit", "rd"),
        ] {
            let mut g = game(&[name]);
            cold_site(&mut g, server);
            play(&mut g, "play");
            g.credits[RUNNER] = 1;
            for clicks in [1, 2] {
                let mut g = g.clone();
                g.clicks[RUNNER] = clicks;
                g.apply(action(&g, "ability")).unwrap();
                assert_eq!((g.phase, g.clicks[RUNNER]), (Phase::RigChoice, clicks - 1));
                assert_eq!(g.tags, u8::from(name == "eru_ayase_pessoa"));
                assert!(!g.rig.paying_run_tag());
                let pay = action(&g, "choice");
                assert_eq!(pay.answer, (clicks == 2).then_some(true));
                g.apply(pay).unwrap();
                assert_eq!(g.clicks[RUNNER], 0);
                if clicks == 1 {
                    assert!(g.run.is_none() && g.rig.run_source.is_none());
                    assert_eq!((g.phase, g.credits[RUNNER]), (Phase::Response, 1));
                    if name != "conduit" {
                        assert_eq!(g.rig.pieces[0].used, Some(g.serial));
                    }
                } else {
                    assert_eq!(g.run.unwrap().server, server);
                    assert_eq!(g.credits[RUNNER], 0);
                }
            }
        }
    }

    #[test]
    fn beatriz_breaches_rd_twice_and_keeps_every_hq_slot_private() {
        let mut g = game(&["beatriz_friere_gonzalez"]);
        play(&mut g, "play");
        g.deal.corp.hand = vec![id("hedge_fund").unwrap(); 5];
        g.deal.corp.deck = vec![id("nico_campaign").unwrap(), id("offworld_office").unwrap()];
        let run = action(&g, "ability");
        assert_eq!(run.click_cost, Some(2));
        g.apply(run).unwrap();
        assert_eq!(g.clicks[1], 1);
        to_access(&mut g);
        for expected in ["nico_campaign", "offworld_office"] {
            let r = g.run.as_ref().unwrap();
            assert_eq!((r.server, r.access_server(), r.total), ("hq", "rd", 2));
            assert_eq!(r.focused(&g), id(expected).ok());
            assert_eq!(
                g.visible_hand(Side::Corp).collect::<Vec<_>>(),
                vec![None; 5]
            );
            g.apply(action(&g, "choice")).unwrap();
        }
    }

    #[test]
    fn eru_pays_before_a_connection_offer_then_breaches_only_rd() {
        let mut g = game(&["eru_ayase_pessoa", "friend_of_a_friend"]);
        g.identities[1] = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        play(&mut g, "play");
        g.points[0] = 3;
        g.deal.corp.deck = vec![id("hedge_fund").unwrap(), id("offworld_office").unwrap()];
        g.archive(id("nico_campaign").unwrap(), false);
        g.apply(action(&g, "ability")).unwrap();
        assert_eq!((g.tags, g.clicks[1], g.phase), (1, 2, Phase::RigChoice));
        assert!(g.run.is_none());
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.clicks[1], 2);
        to_access(&mut g);
        let r = g.run.as_ref().unwrap();
        assert_eq!(
            (r.server, r.access_server(), r.total),
            ("archives", "rd", 2)
        );
        assert_eq!(r.focused(&g), id("hedge_fund").ok());
        assert_eq!(g.archives_public, [false]);
        g.side = Side::Corp;
        assert!(g.run.as_ref().unwrap().visible_access(&g).is_none());
        g.side = Side::Runner;
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(
            g.run.as_ref().unwrap().focused(&g),
            id("offworld_office").ok()
        );
    }

    fn replace_eru(clicks: u8, toll: bool) -> Game {
        let mut g = game(&["eru_ayase_pessoa", "eru_ayase_pessoa"]);
        g.identities[1] = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        if toll {
            cold_site(&mut g, "archives");
        }
        play(&mut g, "play");
        let first = g.rig.pieces[0].target();
        g.clicks[RUNNER] = clicks;
        g.points[0] = 3;
        g.deal.corp.deck = vec![id("hedge_fund").unwrap(); 2];
        g.archive(id("offworld_office").unwrap(), false);
        g.apply(action(&g, "ability")).unwrap();
        assert!(g.rig.paying_run_tag());
        g.apply(action(&g, "select")).unwrap();
        assert_eq!((g.tags, g.clicks[RUNNER]), (1, clicks - 1));
        assert!(first.slot(&g).is_none() && g.rig.run_source.is_none());
        assert_eq!(g.rig.pieces.len(), 1);
        assert_eq!(g.rig.pieces[0].used, None);
        assert_eq!(g.discard[RUNNER], [id("eru_ayase_pessoa").unwrap()]);
        g
    }

    #[test]
    fn replacing_eru_during_payment_keeps_the_run_but_loses_the_breach_replacement() {
        let mut g = replace_eru(1, false);
        assert!(g.rig.pending_run.is_none());
        to_access(&mut g);
        let r = g.run.as_ref().unwrap();
        assert_eq!(
            (r.server, r.access_server(), r.total),
            ("archives", "archives", 1)
        );
        assert_eq!(r.focused(&g), id("offworld_office").ok());
        assert_eq!(g.archives_public, [true]);
    }

    #[test]
    fn a_toll_after_replacing_eru_belongs_to_the_original_copy_in_the_heap() {
        use crate::tensor::focus::Source;
        for clicks in [1, 2] {
            let offer = replace_eru(clicks, true);
            assert_eq!(offer.phase, Phase::RigChoice);
            assert_eq!(focus_id(&offer), id("eru_ayase_pessoa").ok());
            assert_eq!(focus_source(&offer), Some(Source::Heap(0)));
            let mut menu = vec![];
            offer.actions(&mut menu);
            assert_eq!(menu.len(), usize::from(clicks));
            for a in menu {
                let mut g = offer.clone();
                let credits = g.credits[RUNNER];
                assert_eq!(a.answer.is_some(), clicks == 2);
                g.apply(a).unwrap();
                assert!(g.rig.pending_run.is_none() && g.rig.run_source.is_none());
                if a.answer == Some(true) {
                    assert_eq!((g.clicks[RUNNER], g.credits[RUNNER]), (0, credits - 1));
                    // The server also contains Cold Site, so choose
                    // between its root and the archived agenda.
                    for _ in 0..7 {
                        g.apply(action(&g, "continue")).unwrap();
                    }
                    assert_eq!(g.phase, Phase::SelectAccess);
                    assert_eq!(g.run.unwrap().access_server(), "archives");
                    assert_eq!(g.archives_public, [true]);
                } else {
                    assert!(g.run.is_none());
                    assert_eq!(
                        (g.phase, g.clicks[RUNNER], g.credits[RUNNER]),
                        (Phase::Response, clicks - 1, credits)
                    );
                }
            }
        }
    }

    #[test]
    fn stargate_selects_a_copy_by_position_after_success_without_accessing_it() {
        let mut g = game(&["stargate", "audrey_v2"]);
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        g.apply(decline()).unwrap();
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        let agenda = id("offworld_office").unwrap();
        let hedge = id("hedge_fund").unwrap();
        g.deal.corp.deck = vec![agenda, hedge, agenda, hedge];
        g.apply(action(&g, "ability")).unwrap();
        for _ in 0..7 {
            g.apply(action(&g, "continue")).unwrap();
        }
        assert!(g.success);
        assert_eq!(choice_phase(&g), "success");
        let mut options = vec![];
        g.actions(&mut options);
        assert_eq!(options.len(), 3);
        assert_eq!(options[2].deck_position, Some(3));
        // Ansel still lets the Runner choose. The prohibition applies to
        // the trash instruction, after Stargate has replaced the breach.
        let mut locked = g.clone();
        locked.run.as_mut().unwrap().access_lock = true;
        let mut choices = vec![];
        locked.actions(&mut choices);
        assert_eq!(choices, options);
        locked.apply(choices[2]).unwrap();
        assert!(locked.run.is_none());
        assert_eq!(locked.deal.corp.deck, g.deal.corp.deck);
        assert!(locked.discard[0].is_empty() && locked.archives_public.is_empty());
        assert!(!crate::menu::available(&locked, "oppo_research"));
        // Title protection alone cannot block trash of a hidden R&D card.
        g.run.as_mut().unwrap().protected.push(agenda);
        g.apply(options[2]).unwrap();
        assert_eq!(g.deal.corp.deck, [agenda, hedge, hedge]);
        assert_eq!(g.discard[0], [agenda]);
        assert_eq!(g.archives_public, [true]);
        assert!(g.run.is_none());
        assert_eq!(g.points[1], 0);
        assert_eq!(g.rig.pieces[1].virus, None);
        // Stargate qualifies for retaliation without an access or a steal.
        assert!(crate::menu::available(&g, "oppo_research"));
        assert!(!crate::menu::available(&g, "game_over"));
    }

    #[test]
    fn stargate_waits_for_both_trash_orders_before_ending_the_run() {
        let mut g = game(&["solidarity_badge", "cacophony", "stargate"]);
        g.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
        for _ in 0..3 {
            play(&mut g, "play");
        }
        let matrix = id("nanoetching_matrix").unwrap();
        let balance = g.credits[0];
        g.deal.corp.deck = vec![matrix, id("hedge_fund").unwrap(), matrix];
        g.apply(action(&g, "ability")).unwrap();
        for _ in 0..7 {
            g.apply(action(&g, "continue")).unwrap();
        }
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(g.discard[0], [matrix]);
        assert_eq!(g.archives_public, [true]);
        assert_eq!(g.rig.pieces[0].power, None);
        let mut runner = vec![];
        g.actions(&mut runner);
        assert_eq!(g.side, Side::Runner);
        assert_eq!(runner.len(), 2);
        for (i, a) in runner.into_iter().enumerate() {
            assert_eq!(a.rig, Some(i));
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!(branch.side, Side::Corp);
            assert!(branch.run.is_some());
            assert_eq!(branch.rig.pieces[0].power, Some(1));
            assert_eq!(branch.rig.pieces[1].power, Some(1));
            let mut corp = vec![];
            branch.actions(&mut corp);
            assert_eq!(corp.len(), 2);
            assert_eq!(corp[0].archives, Some(0));
            assert_eq!(corp[1].id, Some(g.identities[0]));
            branch.apply(corp[i]).unwrap();
            assert!(branch.run.is_none());
            assert_eq!(branch.identity.power, 1);
            assert_eq!(branch.credits[0], balance);
        }
    }

    #[test]
    fn class_act_policy_gets_revealed_candidates_only_at_runner_decision() {
        fn features(g: &Game) -> (Vec<i16>, Vec<i16>) {
            let mut menu = Vec::new();
            let mut words = Vec::new();
            g.actions(&mut menu);
            let mut encoder = crate::tensor::Encoder::default();
            encoder.encode(g, &[], &menu, None, &mut words);
            let ids = encoder.choices.iter().map(|r| r[0]).collect();
            (words, ids)
        }
        let mut g = game(&["the_class_act"]);
        g.deal.runner.deck = ["sure_gamble", "cleaver", "madani", "overclock"]
            .map(|s| id(s).unwrap())
            .to_vec();
        play(&mut g, "play");
        let mut different = g.clone();
        different.deal.runner.deck.swap(0, 3);
        assert_eq!(features(&g), features(&different));
        g.apply(action(&g, "draw")).unwrap();
        let mut hidden = g.clone();
        hidden.deal.runner.deck.swap(2, 3);
        let (rows, ids) = features(&g);
        assert_eq!(features(&hidden).0, rows);
        assert_eq!(
            ids,
            ["cleaver", "sure_gamble"].map(|s| id(s).unwrap() as i16)
        );
        let mut corp = g.clone();
        corp.apply(action(&corp, "select")).unwrap();
        corp.apply(action(&corp, "continue")).unwrap();
        assert_eq!(corp.side, Side::Corp);
        let mut other = corp.clone();
        other.deal.runner.hand[0] = id("madani").unwrap();
        assert_eq!(features(&corp), features(&other));
    }

    #[test]
    fn azef_trashes_the_hosted_program_before_damage_without_a_runner_self_trash() {
        let mut g = crate::menu::test_game(Side::Corp, &["azef_protocol", "stavka"], 3, 20);
        play(&mut g, "play");
        let mut menu = Vec::new();
        g.actions(&mut menu);
        let ice = menu.iter().find(|a| a.server == Some("rd")).unwrap();
        g.apply(*ice).unwrap();
        g.servers.sites[3].root[0].advancement = 3;

        g.active = Side::Runner;
        g.side = Side::Runner;
        g.serial += 1;
        g.phase = Phase::Action;
        g.clicks[1] = 4;
        let hush = id("hush").unwrap();
        let gamble = id("sure_gamble").unwrap();
        g.deal.runner.hand = vec![hush, gamble, gamble];
        g.apply(action(&g, "play")).unwrap();
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.rig.pieces[0].host, Some(("rd", true, 0)));

        g.active = Side::Corp;
        g.side = Side::Corp;
        g.serial += 1;
        g.phase = Phase::Response;
        g.apply(action(&g, "score")).unwrap();
        g.apply(action(&g, "select")).unwrap();
        assert!(g.servers.sites[1].ice.is_empty());
        assert_eq!(g.discard[0], [id("stavka").unwrap()]);
        g.side = Side::Runner;
        assert_eq!(g.visible_discard(Side::Corp).next(), Some(None));
        assert_eq!(g.rig.memory(), 0);
        assert_eq!(g.rig.trashed_program, Some(g.serial));
        assert_eq!(g.rig.trashed_own, None);
        assert_eq!(g.discard[1], [hush, gamble, gamble]);
        assert_eq!(g.points[0], 2);
        assert_eq!(g.winner, None);
    }

    #[test]
    fn host_selection_masks_the_ice_and_projects_the_incoming_program_before_replacement() {
        fn features(g: &Game) -> Vec<i16> {
            let mut menu = Vec::new();
            g.actions(&mut menu);
            let mut rows = Vec::new();
            crate::tensor::Encoder::default().encode(g, &[], &menu, None, &mut rows);
            rows
        }
        let mut g = game(&["leech", "botulus"]);
        g.servers.sites[0].ice.push(crate::servers::Installed {
            instance: 1,
            faceup_agenda: false,
            id: id("palisade").unwrap(),
            rezzed: false,
            advancement: 0,
            credit: 0,
            power: 0,
            extra: Default::default(),
            serial: 1,
            seen: false,
        });
        play(&mut g, "play");
        let before = g.credits[1];
        g.apply(action(&g, "play")).unwrap();
        let target = action(&g, "select");
        assert_eq!(
            (target.id, target.site, target.purpose),
            (None, Some(("hq", true, 0)), Some("hostOnIce"))
        );
        let mut different = g.clone();
        different.servers.sites[0].ice[0].id = id("tithe").unwrap();
        assert_eq!(features(&g), features(&different));
        for state in [&mut g, &mut different] {
            state.apply(target).unwrap();
            assert_eq!(state.rig.other_program(), None);
            assert_eq!(state.credits[1], before);
            assert_eq!(state.rig.memory(), 1);
        }
        let pending = features(&g);
        assert_eq!(pending, features(&different));
        let board = &pending[52..52 + 32 * pending[0] as usize];
        let rows: Vec<_> = board.chunks_exact(32).collect();
        let child = rows.iter().find(|r| r[1] == 17).unwrap();
        assert_eq!(child[0], id("botulus").unwrap() as i16);
        assert_eq!(child[10], 0);
        assert_eq!(&rows[child[20] as usize - 1][..4], &[0, 15, 1, 1]);
        for state in [&mut g, &mut different] {
            state.apply(decline()).unwrap();
            assert_eq!(state.credits[1], before - 2);
            assert_eq!(state.rig.memory(), 2);
            assert_eq!(state.rig.pieces[1].virus, Some(1));
            assert_eq!(hosts::path(state, 1), "hq.ice.0.hosted.0");
        }
        assert_eq!(features(&g), features(&different));
        hosts::edit_ice(&mut g, "hq", &[], Some(0));
        assert_eq!(hosts::path(&g, 1), "hq.ice.1.hosted.0");
        hosts::edit_ice(&mut g, "hq", &[1], None);
        assert_eq!(g.discard[1], [id("botulus").unwrap()]);
        assert_eq!(g.rig.memory(), 1);
    }

    #[test]
    fn replacing_multiple_ice_trashes_each_hosts_programs_in_selection_order() {
        let mut g = game(&[]);
        let botulus = id("botulus").unwrap();
        let chisel = id("chisel").unwrap();
        let other = id("monkeywrench").unwrap();
        for (program, index) in [(botulus, 0), (other, 1), (chisel, 2), (botulus, 2)] {
            place(&mut g, program, 0, Some(("hq", true, index))).unwrap();
        }
        let mut reverse = g.clone();
        hosts::edit_ice(&mut g, "hq", &[2, 0], Some(1));
        hosts::edit_ice(&mut reverse, "hq", &[0, 2], Some(1));
        assert_eq!(g.discard[RUNNER], [chisel, botulus, botulus]);
        assert_eq!(reverse.discard[RUNNER], [botulus, chisel, botulus]);
        for result in [g, reverse] {
            assert_eq!(result.rig.pieces.len(), 1);
            assert_eq!(result.rig.pieces[0].host, Some(("hq", true, 0)));
            assert_eq!(result.rig.trashed_program, Some(result.serial));
            assert_eq!(result.rig.trashed_own, None);
        }
    }

    #[test]
    fn charging_only_pays_out_the_active_testing_copy_that_received_the_counter() {
        let mut g = game(&["environmental_testing", "environmental_testing"]);
        play(&mut g, "play");
        play(&mut g, "play");
        for p in &mut g.rig.pieces {
            p.power = Some(3);
        }
        mute(&mut g, 0).unwrap();
        let pool = g.credits[RUNNER];
        add_power(&mut g, 0).unwrap();
        assert_eq!(g.credits[RUNNER], pool);
        assert_eq!(g.rig.pieces[0].power, Some(4));
        let first = g.rig.pieces[0].instance;
        add_power(&mut g, 1).unwrap();
        assert_eq!(g.credits[RUNNER], pool + 9);
        assert_eq!(g.rig.pieces.len(), 1);
        assert_eq!(g.rig.pieces[0].instance, first);
    }

    #[test]
    fn environmental_testing_orders_loads_and_rebases_the_remaining_trigger_after_payout() {
        let mut g = game(&["environmental_testing", "propeller"]);
        play(&mut g, "play");
        g.rig.pieces[0].power = Some(3);
        g.apply(action(&g, "play")).unwrap();
        assert_eq!(g.phase, Phase::Trigger);
        let mut rows = Vec::new();
        g.actions(&mut rows);
        assert_eq!(
            rows.iter().map(|r| r.rig).collect::<Vec<_>>(),
            [Some(1), Some(0)]
        );
        assert!(rows.iter().all(|r| r.trigger == Some("install")));
        assert!(g.rig.pieces[1].power.is_none());
        let before = g.credits[1];
        g.apply(rows[1]).unwrap();
        assert_eq!(g.credits[1], before + 9);
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.rig.pieces[0].power, Some(4));
        assert_eq!(g.discard[1], [id("environmental_testing").unwrap()]);
    }

    #[test]
    fn padma_charges_once_on_rd_and_chart_room_trashes_before_a_mandatory_charge() {
        let mut g = game(&["stoneship_chart_room", "dr_nuka_vrolyck"]);
        g.identities[1] = id("captain_padma_isbister_intrepid_explorer").unwrap();
        g.discard[1].push(id("stoneship_chart_room").unwrap());
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        let mut rows = Vec::new();
        g.actions(&mut rows);
        g.apply(
            *rows
                .iter()
                .find(|a| a.ability_mode == Some("charge"))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            focus_source(&g),
            Some(crate::tensor::focus::Source::Heap(1))
        );
        remove_heap(&mut g, 0);
        assert_eq!(
            focus_source(&g),
            Some(crate::tensor::focus::Source::Heap(0))
        );
        assert_eq!(action(&g, "select").rig, Some(0));
        g.actions(&mut rows);
        assert_eq!(rows.len(), 1);
        g.apply(rows[0]).unwrap();
        assert_eq!(g.rig.pieces[0].power, Some(3));
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        g.actions(&mut rows);
        let rd = *rows.iter().find(|a| a.server == Some("rd")).unwrap();
        g.apply(rd).unwrap();
        assert_eq!(choice_phase(&g), "initiation");
        assert_eq!(action(&g, "choice").mode, Some("decline"));
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.phase, Phase::Initiation);
        assert_eq!(g.rig.pieces[0].power, Some(4));
        crate::run::finish(&mut g);
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        g.apply(rd).unwrap();
        assert_eq!(g.phase, Phase::Initiation);
    }

    #[test]
    fn class_act_delays_tag_removal_and_preserves_the_cost_of_vics_action() {
        let mut g = game(&["the_class_act"]);
        g.identities[1] = id("virtual_intelligence_p_i_you_can_call_me_vic").unwrap();
        play(&mut g, "play");
        g.tags = 1;
        let clicks = g.clicks[1];
        let credits = g.credits[1];
        g.apply(action(&g, "ability")).unwrap();
        assert_eq!(g.phase, Phase::RigChoice);
        assert_eq!(g.tags, 1);
        assert_eq!(g.clicks[1], clicks - 1);
        assert_eq!(g.credits[1], credits - 1);
        assert!(g.deal.runner.hand.is_empty());
        let chosen = action(&g, "select");
        g.apply(chosen).unwrap();
        assert_eq!(g.deal.runner.deck.last(), chosen.id.as_ref());
        assert_eq!(g.deal.runner.hand.len(), 1);
        assert_eq!(g.tags, 0);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn blueberry_preserves_stack_indices_and_then_interrupts_the_first_draw() {
        let mut g = game(&["the_class_act", "blueberry_diesel"]);
        play(&mut g, "play");
        let class = id("the_class_act").unwrap();
        let cezve = id("cezve").unwrap();
        let unity = id("unity").unwrap();
        g.deal.runner.deck = vec![class, cezve, unity];
        g.apply(action(&g, "play")).unwrap();
        let mut rows = vec![];
        g.actions(&mut rows);
        assert_eq!((rows[0].id, rows[0].deck_position), (Some(cezve), Some(2)));
        g.apply(rows[0]).unwrap();
        assert_eq!(g.deal.runner.deck, [class, unity, cezve]);
        assert_eq!(g.phase, Phase::RigChoice);
        assert_eq!(g.resolving, Some(id("blueberry_diesel").unwrap()));
        play(&mut g, "select");
        assert_eq!(g.deal.runner.hand, [class, unity]);
        assert_eq!(g.deal.runner.deck, [cezve]);
    }

    #[test]
    fn topan_orders_valentina_even_below_threat_and_resumes_after_choice() {
        let valentina = "valentina_ferreira_carvalho";
        for first in [valentina, "topan_ormas_leader"] {
            for points in [0, 3] {
                let mut g = game(&[valentina, "sure_gamble", "sure_gamble"]);
                g.identities[RUNNER] = id("topan_ormas_leader").unwrap();
                g.points[0] = points;
                g.apply(action(&g, "ability")).unwrap();
                g.apply(action(&g, "select")).unwrap();
                let mut options = Vec::new();
                g.actions(&mut options);
                assert_eq!(g.phase, Phase::Trigger);
                assert_eq!(options.len(), 2);
                let credits = g.credits[RUNNER];
                g.apply(
                    options
                        .into_iter()
                        .find(|a| a.id == id(first).ok())
                        .unwrap(),
                )
                .unwrap();
                if points == 3 {
                    assert_eq!(g.phase, Phase::RigChoice);
                    assert_eq!(g.discard[RUNNER].len(), usize::from(first != valentina));
                    g.apply(action(&g, "choice")).unwrap();
                }
                assert_eq!(g.credits[RUNNER], credits + if points == 3 { 2 } else { 0 });
                assert_eq!(g.phase, Phase::Response);
                assert_eq!(g.discard[RUNNER].len(), 1);
                assert!(g.rig.offer.is_none() && g.rig.installs.is_empty());
            }
        }
    }

    #[test]
    fn topan_and_equipment_damage_resolve_once_in_either_order() {
        for (name, core) in [
            ("marrow", 1),
            ("ghosttongue", 1),
            ("zenit_chip_jz_2mj", 1),
            ("pan_weave", 0),
            ("begemot", 1),
        ] {
            for first in [name, "topan_ormas_leader"] {
                let mut g = game(&[name, "sure_gamble", "sure_gamble", "sure_gamble"]);
                g.identities[RUNNER] = id("topan_ormas_leader").unwrap();
                g.apply(action(&g, "ability")).unwrap();
                g.apply(action(&g, "select")).unwrap();
                let mut options = Vec::new();
                g.actions(&mut options);
                assert_eq!(g.phase, Phase::Trigger, "{name}");
                assert!(options.iter().all(|a| a.trigger == Some("install")));
                assert_eq!(options.len(), 2);
                assert_eq!(options[0].id, id(name).ok());
                assert_eq!(options[1].id, Some(g.identities[RUNNER]));
                assert_eq!((g.core, g.discard[1].len()), (0, 0));
                let choose = options
                    .into_iter()
                    .find(|a| a.id == id(first).ok())
                    .unwrap();
                g.apply(choose).unwrap();
                assert_eq!(g.phase, Phase::Response);
                assert_eq!(g.clicks[1], 3);
                assert_eq!(g.deal.runner.hand.len(), 1);
                assert_eq!((g.core, g.discard[1].len()), (core, 2));
                assert_eq!(g.rig.pieces[0].id, id(name).unwrap());
            }
        }
    }

    #[test]
    fn raindrops_draw_waits_for_class_act_then_finishes_the_run_once() {
        let mut g = game(&["the_class_act"]);
        play(&mut g, "play");
        let event = id("raindrops_cut_stone").unwrap();
        g.apply(action(&g, "run")).unwrap();
        g.resolving = Some(event);
        g.effect.power = 2;
        let credits = g.credits[1];
        crate::run::finish(&mut g);
        assert_eq!(g.phase, Phase::RigChoice);
        assert_eq!(choice_phase(&g), "run-end");
        assert_eq!(g.credits[1], credits);
        assert!(g.deal.runner.hand.is_empty());
        assert!(g.run.is_some());
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.credits[1], credits + 3);
        assert_eq!(g.deal.runner.hand.len(), 2);
        assert!(g.run.is_none());
        assert_eq!(g.discard[1], [event]);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn class_act_returns_the_decision_to_runner_after_corp_chooses_wildcat_draw() {
        let mut g = game(&["the_class_act"]);
        play(&mut g, "play");
        let event = id("wildcat_strike").unwrap();
        g.deal.runner.hand.push(event);
        g.apply(action(&g, "play")).unwrap();
        assert_eq!(g.side, Side::Corp);
        let mut options = Vec::new();
        g.actions(&mut options);
        g.apply(
            options
                .into_iter()
                .find(|a| a.mode == Some("draw"))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(g.side, Side::Runner);
        assert_eq!(g.phase, Phase::RigChoice);
        assert_eq!(g.resolving, Some(event));
        play(&mut g, "select");
        assert_eq!(g.deal.runner.hand.len(), 4);
        assert_eq!(g.discard[1], [event]);
    }

    #[test]
    fn class_act_keeps_the_drawing_event_visible_until_the_choice() {
        let mut g = game(&["the_class_act"]);
        play(&mut g, "play");
        let event = id("steelskin_scarring").unwrap();
        g.deal.runner.hand.push(event);
        g.apply(action(&g, "play")).unwrap();
        assert_eq!(g.resolving, Some(event));
        assert_eq!(g.phase, Phase::RigChoice);
        assert!(g.discard[1].is_empty());
        play(&mut g, "select");
        assert_eq!(g.deal.runner.hand.len(), 3);
        assert_eq!(g.discard[1], [event]);
        assert!(g.resolving.is_none());
    }

    #[test]
    fn class_act_shows_only_the_draw_prefix_and_draws_again_after_discard() {
        let mut g = game(&["the_class_act"]);
        let deck = [
            "sure_gamble",
            "cleaver",
            "madani",
            "overclock",
            "fermenter",
            "leech",
        ];
        g.deal.runner.deck = deck.map(|s| id(s).unwrap()).to_vec();
        play(&mut g, "play");
        let mut event_draw = g.clone();
        assert!(event_draw.deal.draw(false, 3).is_err());
        assert!(event_draw.deal.runner.hand.is_empty());
        g.apply(action(&g, "draw")).unwrap();
        assert_eq!(g.phase, Phase::RigChoice);
        assert_eq!(g.side, Side::Runner);
        let mut choices = Vec::new();
        g.actions(&mut choices);
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].id, Some(id("cleaver").unwrap()));
        assert_eq!(choices[0].deck_position, Some(2));
        assert_eq!(choices[1].id, Some(id("sure_gamble").unwrap()));
        g.apply(choices[0]).unwrap();
        assert_eq!(g.deal.runner.hand, [id("sure_gamble").unwrap()]);
        assert_eq!(g.deal.runner.deck.last(), Some(&id("cleaver").unwrap()));
        g.phase = Phase::End;
        g.passed = true;
        g.side = Side::Corp;
        g.apply(action(&g, "continue")).unwrap();
        assert_eq!(g.phase, Phase::Start);
        assert_eq!(g.side, Side::Corp);
        assert_eq!(g.deal.runner.hand.len(), 5);
        assert_eq!(g.deal.runner.deck, [id("cleaver").unwrap()]);
        assert!(!g.deal.runner_drawn);
    }

    #[test]
    fn lat_asks_only_on_the_runners_own_turn_and_only_with_equal_hand_sizes() {
        let mut g = game(&["leech"]);
        g.identities[1] = id("lat_ethical_freelancer").unwrap();
        g.deal.corp.hand.truncate(1);
        let mut other = g.clone();
        other.active = Side::Corp;
        test_turn_end(&mut other).unwrap();
        assert_eq!(other.phase, Phase::Start);
        test_turn_end(&mut g).unwrap();
        assert_eq!(g.phase, Phase::Identity);
        let a = action(&g, "choice");
        assert_eq!(a.answer, Some(true));
        g.apply(a).unwrap();
        assert_eq!(g.side, Side::Corp);
        assert_eq!(g.deal.runner.hand.len(), 2);
    }

    #[test]
    fn f2p_returns_the_host_and_releases_multiple_corp_cards_in_order() {
        let mut g = game(&["heliamphora"]);
        play(&mut g, "play");
        let host = id("heliamphora").unwrap();
        let first = id("moon_pool").unwrap();
        let second = id("predictive_planogram").unwrap();
        g.archive(first, false);
        g.rig.pieces[0].extra_hosts = vec![first, second];
        hosts::return_to_grip(&mut g, 0).unwrap();
        assert!(g.rig.pieces.is_empty());
        assert_eq!(g.deal.runner.hand, [host]);
        assert_eq!(g.discard[0], [first, first, second]);
        assert_eq!(g.archives_public, [false, true, true]);
        assert!(g.discard[RUNNER].is_empty());
        assert_eq!(g.rig.trashed_program, None);
    }

    #[test]
    fn f2p_returns_cupellation_but_archives_its_hosted_card_once() {
        let mut g = game(&["cupellation"]);
        play(&mut g, "play");
        let hosted = id("nihilo_agent").unwrap();
        g.rig.pieces[0].cupellation = Some(hosted);
        hosts::return_to_grip(&mut g, 0).unwrap();
        assert!(g.rig.pieces.is_empty());
        assert_eq!(g.deal.runner.hand, [id("cupellation").unwrap()]);
        assert_eq!(g.discard[0], [hosted]);
        assert_eq!(g.archives_public, [true]);
        assert!(g.discard[RUNNER].is_empty());
        assert_eq!(g.rig.trashed_program, None);
    }

    #[test]
    fn replacing_cupellation_archives_its_hosted_card_exactly_once() {
        let mut g = game(&["cupellation", "revolver"]);
        play(&mut g, "play");
        let hosted = id("regolith_mining_license").unwrap();
        g.rig.pieces[0].cupellation = Some(hosted);
        g.apply(action(&g, "play")).unwrap();
        assert_eq!(g.phase, Phase::Program);
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.discard[0], [hosted]);
        assert_eq!(g.archives_public, [true]);
        assert_eq!(g.discard[1], [id("cupellation").unwrap()]);
        assert_eq!(g.rig.pieces[0].id, id("revolver").unwrap());
    }

    #[test]
    fn sable_and_transfer_can_resolve_in_either_order_before_the_hq_sample() {
        let mut g = game(&["transfer_of_wealth"]);
        g.identities[1] = id("nyusha_sable_sintashta_symphonic_prodigy").unwrap();
        g.identity.mark = Some("hq");
        g.credits[0] = 8;
        g.apply(action(&g, "play")).unwrap();
        let start = (g.clicks, g.credits, g.deal.chance.counter());
        for _ in 0..7 {
            g.apply(action(&g, "continue")).unwrap();
        }
        assert_eq!(g.phase, Phase::Trigger);
        assert_eq!((g.clicks, g.credits, g.deal.chance.counter()), start);
        let mut choices = vec![];
        g.actions(&mut choices);
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].id, Some(g.identities[1]));
        assert_eq!(choices[1].id, id("transfer_of_wealth").ok());
        for first in choices {
            let mut branch = g.clone();
            branch.apply(first).unwrap();
            assert_eq!(branch.phase, Phase::Access);
            assert_eq!(branch.clicks[1], start.0[1] + 1);
            assert_eq!((branch.credits, branch.tags), ([5, start.1[1] + 6], 1));
            assert!(!crate::identity::first_mark_success(&mut branch, "hq"));
        }
    }

    #[test]
    fn madani_installs_fermenter_and_resumes_run_after_both_environment_orders() {
        let mut g = game(&[]);
        let program = id("fermenter").unwrap();
        let environment = id("environmental_testing").unwrap();
        place(&mut g, id("madani").unwrap(), 0, None).unwrap();
        g.rig.madani.push(program);
        place(&mut g, environment, 0, None).unwrap();
        g.rig.pieces[1].power = Some(3);
        g.apply(action(&g, "run")).unwrap();
        let before = g.credits[1];
        g.apply(action(&g, "ability")).unwrap();
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.phase, Phase::Trigger);
        assert_eq!(trigger_phase(&g), "initiation");
        let mut orders = vec![];
        g.actions(&mut orders);
        assert_eq!(orders.len(), 2);
        for a in orders {
            assert_eq!(a.trigger, Some("install"));
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::Initiation, Side::Runner)
            );
            assert_eq!(branch.credits[1], before - 1 + 9);
            assert_eq!(branch.discard[1], [environment]);
            assert_eq!(branch.rig.pieces[1].id, program);
            assert_eq!(branch.rig.pieces[1].virus, Some(1));
            assert!(branch.rig.madani.is_empty());
        }
    }

    #[test]
    fn replacing_madani_trashes_its_uninstalled_programs_after_the_console() {
        let mut g = game(&["madani", "muse", "cleaver", "madani"]);
        play(&mut g, "play");
        g.apply(action(&g, "ability")).unwrap();
        for _ in 0..2 {
            g.apply(action(&g, "select")).unwrap();
        }
        assert_eq!(g.phase, Phase::Response);
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        // A return only moves the console to grip. The same host-loss
        // rule trashes the children without counting installed programs.
        let mut returned = g.clone();
        hosts::return_to_grip(&mut returned, 0).unwrap();
        assert_eq!(
            returned.discard[RUNNER],
            ["muse", "cleaver"].map(|n| id(n).unwrap())
        );
        assert_eq!(returned.deal.runner.hand, [id("madani").unwrap(); 2]);
        assert!(returned.rig.madani.is_empty());
        assert_eq!(returned.rig.trashed_program, None);
        play(&mut g, "play");
        assert!(g.rig.madani.is_empty());
        assert_eq!(g.rig.projection(), json!([{"id":"madani"}]));
        assert_eq!(
            g.discard[1],
            ["madani", "muse", "cleaver"].map(|name| id(name).unwrap())
        );
        assert_eq!(g.rig.trashed_program, None);
        assert_eq!(g.rig.trashed_own, None);
    }

    #[test]
    fn madani_hosts_faceup_without_using_memory_or_installing_programs() {
        let mut g = game(&["madani", "cupellation", "cleaver", "sure_gamble"]);
        play(&mut g, "play");
        g.apply(action(&g, "ability")).unwrap();
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.phase, Phase::RigChoice);
        assert_eq!(action(&g, "select").hand, Some(0));
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.rig.memory(), 0);
        assert_eq!(
            g.rig.projection(),
            json!([{"id":"madani","hosted":[{"id":"cupellation"}]}])
        );
        let a = action(&g, "ability");
        assert_eq!(a.ability_mode, Some("install"));
        let clicks = g.clicks[RUNNER];
        g.apply(a).unwrap();
        let select = action(&g, "select");
        assert_eq!((select.rig, select.rig_hosted), (Some(0), Some(0)));
        g.apply(select).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.clicks[RUNNER], clicks);
        assert!(g.rig.madani.is_empty());
        assert_eq!(g.rig.pieces[1].id, id("cupellation").unwrap());
        assert_eq!(g.rig.pieces[0].used, Some(g.serial));
    }

    #[test]
    fn paid_resource_modes_trash_the_correct_copy_and_reset_priority() {
        let mut g = game(&["no_free_lunch", "stoneship_chart_room"]);
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        g.tags = 1;
        let mut options = Vec::new();
        g.actions(&mut options);
        assert_eq!(
            options
                .iter()
                .filter_map(|a| a.ability_mode)
                .collect::<Vec<_>>(),
            ["gain", "remove-tag", "draw"]
        );
        g.apply(options[1]).unwrap();
        assert_eq!(g.tags, 0);
        assert_eq!(g.rig.pieces.len(), 1);
        assert_eq!(g.discard[1], [id("no_free_lunch").unwrap()]);
        g.apply(action(&g, "ability")).unwrap();
        assert_eq!(g.deal.runner.hand.len(), 2);
        assert!(g.rig.pieces.is_empty());
        assert_eq!(g.phase, Phase::Response);
        assert!(!g.passed);
    }

    #[test]
    fn payment_waits_for_both_orders_before_charging_the_same_program() {
        let mut g = game(&["penumbral_toolkit", "the_twinning", "hyperbaric"]);
        for _ in 0..3 {
            play(&mut g, "play");
        }
        g.rig.pieces[0].credit = 2;
        g.credits[1] = 0;
        g.apply(action(&g, "run")).unwrap();
        let instance = g.rig.pieces[2].instance;
        g.apply(action(&g, "ability")).unwrap();
        assert_eq!(g.rig.pieces[0].credit, 0);
        assert_eq!(g.rig.pieces[2].power, Some(1));
        let mut order = Vec::new();
        g.actions(&mut order);
        assert_eq!(order.len(), 2);
        for a in order {
            let mut b = g.clone();
            b.apply(a).unwrap();
            assert_eq!((b.phase, b.side), (Phase::Initiation, Side::Runner));
            assert_eq!(b.discard[1], [id("penumbral_toolkit").unwrap()]);
            assert_eq!(b.rig.pieces[0].power, Some(1));
            assert_eq!(b.rig.pieces[1].instance, instance);
            assert_eq!(b.rig.pieces[1].power, Some(2));
            assert!(!crate::reactions::resolving(&b, "payment"));
        }
    }

    #[test]
    fn q_loop_marks_use_before_funding_but_waits_to_reveal_the_stack() {
        let mut g = game(&["mantle", "prognostic_q_loop"]);
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        let top = id("sure_gamble").unwrap();
        g.deal.runner.deck = vec![top];
        let pool = g.credits[1];
        g.apply(action(&g, "ability")).unwrap();
        assert_eq!(g.rig.pieces[1].used, Some(g.serial));
        assert_eq!(g.identity.last_reveal, None);
        assert_eq!(focus_id(&g), id("mantle").ok());
        let mut choices = vec![];
        g.actions(&mut choices);
        assert_eq!(choices.len(), 2);
        for a in choices {
            let mut b = g.clone();
            b.apply(a).unwrap();
            let n = a.contribution.unwrap();
            assert_eq!(
                (b.credits[1], b.rig.pieces[0].credit),
                (pool - 1 + n, 1 - n)
            );
            assert_eq!(b.identity.last_reveal, Some((false, top)));
            assert_eq!(b.phase, Phase::Response);
            assert!(b.rig.ability_payment.is_none());
        }
    }

    #[test]
    fn hyperbaric_power_persists_after_the_paid_window() {
        let mut g = game(&["hyperbaric"]);
        g.apply(action(&g, "play")).unwrap();
        let before = g.credits[1];
        g.apply(action(&g, "ability")).unwrap();
        g.apply(action(&g, "continue")).unwrap();
        g.apply(action(&g, "continue")).unwrap();
        assert_eq!(g.credits[1], before - 2);
        assert_eq!(g.rig.pieces[0].power, Some(2));
        assert_eq!(programs::base_strength(&g, &g.rig.pieces[0]), 2);
    }

    #[test]
    fn begemot_core_and_hippocampic_power_adjust_strength_and_hand_limit() {
        let mut g = game(&["begemot", "sure_gamble"]);
        play(&mut g, "play");
        assert_eq!(g.core, 1);
        assert_eq!(g.hand_limit(Side::Runner), 4);
        assert_eq!(programs::base_strength(&g, &g.rig.pieces[0]), 3);
        assert_eq!(g.discard[1], [id("sure_gamble").unwrap()]);
        g.deal.runner.hand = vec![
            id("hippocampic_mechanocytes").unwrap(),
            id("cleaver").unwrap(),
        ];
        play(&mut g, "play");
        assert_eq!(g.hand_limit(Side::Runner), 6);
        assert_eq!(g.discard[1].last(), Some(&id("cleaver").unwrap()));
    }

    #[test]
    fn nuka_draws_three_per_click_and_trashes_before_the_last_draw() {
        let mut g = game(&["dr_nuka_vrolyck"]);
        play(&mut g, "play");
        let draw = action(&g, "ability");
        assert_eq!(draw.dynamic, Some("resource-action"));
        play(&mut g, "ability");
        assert_eq!(g.rig.projection()[0]["counters"], json!({"power":1}));
        assert_eq!(g.deal.runner.hand.len(), 3);
        play(&mut g, "ability");
        assert_eq!((g.deal.runner.hand.len(), g.clicks[1]), (6, 1));
        assert_eq!(g.discard[1], [id("dr_nuka_vrolyck").unwrap()]);
        assert!(g.apply(draw).is_err());
    }

    #[test]
    fn fermenter_regrows_after_purge_and_can_be_trashed_for_zero() {
        let mut g = game(&["fermenter", "rezeki"]);
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        play(&mut g, "choice");
        assert_eq!(g.rig.pieces[0].virus, Some(1));
        g.rig.purge();
        let mut empty = g.clone();
        play(&mut empty, "ability");
        assert_eq!(empty.credits[1], 17);
        g.serial += 2;
        test_runner_start(&mut g).unwrap();
        assert_eq!(g.phase, Phase::Trigger);
        assert_eq!(action(&g, "choice").trigger, Some("turnStart"));
        play(&mut g, "choice");
        assert_eq!(g.rig.pieces[0].virus, Some(1));
        play(&mut g, "ability");
        assert_eq!(g.credits[1], 20);
        assert_eq!(g.discard[1], [id("fermenter").unwrap()]);
    }

    #[test]
    fn coalescence_pays_only_on_own_turn_and_resets_priority() {
        let mut g = game(&["coalescence"]);
        g.apply(action(&g, "play")).unwrap();
        let paid = action(&g, "ability");
        assert_eq!(paid.dynamic, None);
        let mut corp = g.clone();
        corp.active = Side::Corp;
        assert!(corp.apply(paid).is_err());
        g.passed = true;
        g.apply(paid).unwrap();
        assert!(!g.passed);
        g.apply(paid).unwrap();
        assert_eq!(
            (g.credits[1], g.clicks[1], g.rig.pieces[0].power),
            (22, 3, Some(0))
        );
        assert!(g.apply(paid).is_err());
    }

    #[test]
    fn sable_and_backstitching_share_one_mark_in_both_orders() {
        let mut start = game(&["backstitching"]);
        play(&mut start, "play");
        start.identities[1] = id("nyusha_sable_sintashta_symphonic_prodigy").unwrap();
        start.phase = Phase::Start;
        start.samples = Some(vec![]);
        test_runner_start(&mut start).unwrap();
        let mut rows = vec![];
        start.actions(&mut rows);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, Some(start.identities[1]));
        let mut marks = vec![];
        for row in rows {
            let mut g = start.clone();
            g.apply(row).unwrap();
            assert_eq!(g.phase, Phase::Response);
            assert_eq!(g.samples.as_deref(), Some([3].as_slice()));
            marks.push(g.identity.mark.unwrap());
        }
        assert_eq!(marks[0], marks[1]);
    }

    #[test]
    fn muslihat_question_suspends_and_resumes_other_income_exactly_once() {
        let mut start = game(&["daily_casts"]);
        play(&mut start, "play");
        start.identities[1] = id("muslihat_multifarious_marketeer").unwrap();
        start.deal.runner.deck = vec![id("cleaver").unwrap()];
        start.phase = Phase::Start;
        test_runner_start(&mut start).unwrap();
        let mut rows = vec![];
        start.actions(&mut rows);
        assert_eq!(rows.len(), 2);
        for (i, row) in rows.into_iter().enumerate() {
            for take in [true, false] {
                let mut g = start.clone();
                g.apply(row).unwrap();
                assert_eq!(g.phase, Phase::Identity);
                assert_eq!(g.credits[1], start.credits[1] + 2 * i as i16);
                let mut answers = vec![];
                g.actions(&mut answers);
                g.apply(
                    answers
                        .into_iter()
                        .find(|a| a.answer == Some(take))
                        .unwrap(),
                )
                .unwrap();
                assert_eq!(g.phase, Phase::Response);
                assert_eq!(g.credits[1], start.credits[1] + 2);
                assert_eq!(g.deal.runner.hand.len(), usize::from(take));
                assert!(!crate::reactions::resolving(&g, "turnStart"));
            }
        }
    }

    #[test]
    fn carpe_diem_samples_one_mark_then_reuses_it_for_the_next_event() {
        let mut g = game(&["carpe_diem", "carpe_diem"]);
        g.samples = Some(vec![]);
        g.apply(action(&g, "play")).unwrap();
        let mark = g.identity.mark.unwrap();
        assert_eq!(g.credits[1], 23);
        let mut rows = vec![];
        g.actions(&mut rows);
        assert_eq!((rows[0].answer, rows[1].answer), (Some(true), Some(false)));
        g.apply(rows[1]).unwrap();
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        g.apply(action(&g, "play")).unwrap();
        g.apply(rows[0]).unwrap();
        assert_eq!(g.samples.as_deref(), Some([3].as_slice()));
        assert_eq!(g.run.as_ref().unwrap().server, mark);
        assert_eq!((g.credits[1], g.clicks[1]), (26, 2));
    }

    #[test]
    fn hiram_orders_the_private_look_before_or_after_basilar_core_damage() {
        let mut g = game(&[
            "basilar_synthgland_2kvj",
            "sure_gamble",
            "cleaver",
            "carmen",
        ]);
        g.identities[1] = id("hiram_0mission_svensson_shadow_of_the_past").unwrap();
        let deck = g.deal.corp.deck.clone();
        g.apply(action(&g, "play")).unwrap();
        assert_eq!(g.core, 0);
        let mut order = vec![];
        g.actions(&mut order);
        assert_eq!(order.len(), 2);
        assert_eq!(order[1].id, Some(g.identities[1]));
        for a in order {
            assert_eq!(a.trigger, Some("install"));
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!(branch.deal.corp.deck, deck);
            assert_eq!((branch.phase, branch.core), (Phase::Response, 2));
            assert_eq!(branch.deal.runner.hand.len(), 1);
            assert!(branch.rig.az_discount.is_none());
        }
    }

    #[test]
    fn hiram_orders_each_self_trashed_hardware_without_revealing_rd() {
        let mut g = game(&["basilar_synthgland_2kvj", "simulchip", "madani"]);
        g.identities[1] = id("hiram_0mission_svensson_shadow_of_the_past").unwrap();
        let mut corp = g.clone();
        corp.deal.runner.hand.remove(0);
        assert!(
            !crate::encounter::reactions::take(
                &mut corp,
                2,
                true,
                Side::Corp,
                crate::encounter::Resume::Install,
            )
            .unwrap()
        );
        let deck = g.deal.corp.deck.clone();
        g.apply(action(&g, "play")).unwrap();
        let mut triggers = vec![];
        g.actions(&mut triggers);
        assert_eq!(triggers.len(), 2);
        for install in triggers {
            let mut branch = g.clone();
            branch.apply(install).unwrap();
            let mut choices = vec![];
            branch.actions(&mut choices);
            assert_eq!(choices.len(), 2);
            assert_ne!(choices[0], choices[1]);
            for (i, a) in choices.into_iter().enumerate() {
                assert_eq!(
                    a.trigger_subject,
                    Some(crate::game::TriggerSubject::Heap(i))
                );
                assert_eq!((a.trigger, a.id), (Some("trash"), Some(g.identities[1])));
                assert!(a.heap.is_none() && a.rig.is_none());
                let mut resolved = branch.clone();
                resolved.apply(a).unwrap();
                assert_eq!((resolved.phase, resolved.core), (Phase::Response, 2));
                assert_eq!(resolved.deal.corp.deck, deck);
                assert!(resolved.damage.is_none());
            }
        }
    }

    fn rezzed_ice(name: &str, power: u8) -> crate::servers::Installed {
        crate::servers::Installed {
            instance: 7,
            faceup_agenda: false,
            id: id(name).unwrap(),
            rezzed: true,
            advancement: 0,
            credit: 0,
            power,
            extra: Default::default(),
            serial: 1,
            seen: false,
        }
    }

    #[test]
    fn maglectric_derez_follows_the_trashed_listener_not_a_duplicate_in_the_heap() {
        use crate::tensor::focus::Source;
        let name = "maglectric_rapid_748_mod";
        let mut g = game(&[name]);
        g.discard[RUNNER].push(id(name).unwrap());
        g.servers.sites[1].ice.push(rezzed_ice("ping", 0));
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        play(&mut g, "play");
        let mut actions = vec![];
        g.actions(&mut actions);
        g.apply(*actions.iter().find(|a| a.server == Some("hq")).unwrap())
            .unwrap();
        for _ in 0..7 {
            g.apply(action(&g, "continue")).unwrap();
        }
        assert_eq!(focus_source(&g), Some(Source::Rig(0)));
        let trash = action(&g, "choice");
        assert_eq!(trash.answer, Some(true));
        g.apply(trash).unwrap();
        assert_eq!(focus_source(&g), Some(Source::Heap(1)));
        let mut lost = g.clone();
        remove_heap(&mut lost, 1);
        assert_eq!(focus_source(&lost), None);
        remove_heap(&mut g, 0);
        assert_eq!(focus_source(&g), Some(Source::Heap(0)));
        g.apply(action(&g, "select")).unwrap();
        assert!(!g.servers.sites[1].ice[0].rezzed);
        assert_eq!(g.phase, Phase::Access);
    }

    fn window_target(name: &str, power: u8) -> Game {
        let mut g = game(&["window_of_opportunity"]);
        g.servers.sites[1].ice.push(rezzed_ice(name, power));
        g.apply(action(&g, "play")).unwrap();
        let mut servers = vec![];
        g.actions(&mut servers);
        g.apply(*servers.iter().find(|a| a.mode == Some("rd")).unwrap())
            .unwrap();
        let derez = action(&g, "select");
        assert_eq!(derez.purpose, Some("derez"));
        g.apply(derez).unwrap();
        assert_eq!(g.phase, Phase::Initiation);
        let ice = &g.servers.sites[1].ice[0];
        assert!(ice.seen && !ice.rezzed);
        g
    }

    #[test]
    fn window_rez_waives_all_payments_including_liabilities_and_harmonics() {
        for name in ["piranhas", "valentao", "bloop", "biawak"] {
            let mut g = window_target(name, 0);
            g.credits[0] = 0;
            g.tags = 1;
            g.scored[0].push(id("greenmail").unwrap());
            crate::run::finish(&mut g);
            let yes = action(&g, "choice");
            assert_eq!(yes.answer, Some(true));
            g.apply(yes).unwrap();
            assert!(g.servers.sites[1].ice[0].rezzed);
            assert_eq!((g.credits[0], g.tags, g.bad_pub), (0, 1, 0));
            assert_eq!(g.scored[0], [id("greenmail").unwrap()]);
            assert!(g.run.is_none());
            assert_eq!((g.side, g.phase), (Side::Runner, Phase::Response));
        }
    }

    #[test]
    fn window_rez_waits_for_barry_then_adds_to_envelopments_remaining_power() {
        let mut g = window_target("envelopment", 1);
        g.identities[1] = id(offers::BARRY).unwrap();
        let hardware = id("hermes").unwrap();
        g.deal.runner.hand = vec![hardware];
        crate::run::finish(&mut g);
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::RigChoice));
        assert!(g.run.as_ref().unwrap().ended);
        assert_eq!(g.servers.sites[1].ice[0].power, 1);
        for kind in ["select", "choice"] {
            let mut b = g.clone();
            b.apply(action(&b, kind)).unwrap();
            assert_eq!(b.deal.runner.hand.contains(&hardware), kind == "choice");
            assert_eq!(b.servers.sites[1].ice[0].power, 5);
            assert!(b.run.is_none() && !crate::reactions::resolving(&b, "runEnd"));
            assert_eq!((b.side, b.phase), (Side::Runner, Phase::Response));
        }
    }

    #[test]
    fn window_rez_keeps_the_run_open_through_a_corp_subtype_choice() {
        let mut g = window_target("lycian_multi_munition", 0);
        crate::run::finish(&mut g);
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::IceRez));
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "run-end"
        );
        let mut choices = vec![];
        g.actions(&mut choices);
        g.apply(*choices.iter().find(|a| a.ice_type == Some(7)).unwrap())
            .unwrap();
        assert_eq!(g.servers.sites[1].ice[0].extra.lycian_types, 7);
        assert!(g.run.is_none() && g.servers.rez_resume.is_none());
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Response));
    }

    #[test]
    fn window_rez_follows_the_derezzed_copy_not_its_slot() {
        let mut g = window_target("palisade", 0);
        let mut replacement = g.servers.sites[1].ice[0].clone();
        replacement.instance += 1;
        g.servers.sites[1].ice.insert(0, replacement);
        crate::run::finish(&mut g);
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Corp));
        let mut choices = vec![];
        g.actions(&mut choices);
        assert_eq!(choices.len(), 2);
        for a in choices {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            let row = &branch.servers.sites[1].ice;
            assert!(!row[0].rezzed);
            assert_eq!(row[1].rezzed, a.answer.unwrap());
            assert_eq!(branch.credits[0], g.credits[0]);
            assert!(branch.run.is_none());
            assert_eq!((branch.side, branch.phase), (Side::Runner, Phase::Response));
        }
    }

    #[test]
    fn bravado_pays_for_passed_ice_even_on_jack_out_but_not_for_a_stopped_run() {
        let mut g = game(&["bravado"]);
        let mut no_ice = g.clone();
        play(&mut no_ice, "play");
        assert_eq!(no_ice.credits[1], 17);
        g.servers.sites[1].ice.push(crate::servers::Installed {
            instance: 1,
            faceup_agenda: false,
            id: id("palisade").unwrap(),
            rezzed: false,
            advancement: 0,
            credit: 0,
            power: 0,
            extra: Default::default(),
            serial: 1,
            seen: false,
        });
        g.apply(action(&g, "play")).unwrap();
        let target = action(&g, "choice");
        assert_eq!(target.mode, Some("rd"));
        g.apply(target).unwrap();
        let mut stopped = g.clone();
        stopped.servers.sites[1].ice[0].rezzed = true;
        for _ in 0..6 {
            g.apply(action(&g, "continue")).unwrap();
            stopped.apply(action(&stopped, "continue")).unwrap();
        }
        assert_eq!(stopped.phase, Phase::Response);
        assert_eq!(stopped.credits[1], 23);
        g.apply(action(&g, "jack-out")).unwrap();
        assert_eq!(g.credits[1], 24);
        assert_eq!(g.discard[1], [id("bravado").unwrap()]);
    }

    #[test]
    fn charge_focus_follows_its_listener_after_an_earlier_program_leaves() {
        let mut g = game(&["nanuq", "daeg_first_net_cat", "juli_moreira_lee"]);
        for _ in 0..3 {
            play(&mut g, "play");
        }
        g.rig.pieces[1].advancement = 2;
        g.scored[0].push(id("offworld_office").unwrap());
        companions::after_score(&mut g).unwrap();
        let mut menu = vec![];
        g.actions(&mut menu);
        let first = *menu.iter().find(|a| a.rig == Some(0)).unwrap();
        g.apply(first).unwrap();
        assert_eq!(g.phase, Phase::RigChoice);
        assert_eq!(focus_source(&g), Some(crate::tensor::focus::Source::Rig(0)));
        assert_eq!(
            focus(&g),
            json!({"id":"daeg_first_net_cat", "counters":{"advancement":2}})
        );
        assert_eq!(action(&g, "select").rig, Some(1));
    }

    #[test]
    fn nanuq_leaves_the_game_but_only_trashing_it_satisfies_simulchip() {
        let mut g = game(&["nanuq"]);
        play(&mut g, "play");
        let mut trashed = g.clone();
        trash_source(&mut trashed, 0);
        g.scored[0].push(id("offworld_office").unwrap());
        companions::after_score(&mut g).unwrap();
        for result in [&g, &trashed] {
            assert!(result.rig.pieces.is_empty());
            assert!(result.discard[RUNNER].is_empty());
            assert_eq!(result.servers.removed, [id("nanuq").unwrap()]);
        }
        assert_eq!(trashed.rig.trashed_program, Some(g.serial));
        assert_eq!(g.rig.trashed_program, None);
    }

    #[test]
    fn lampades_uses_printed_cost_and_rebases_across_a_depleted_stealth_source() {
        let mut g = game(&["penumbral_toolkit", "lampades", "mantle"]);
        g.deal.corp.hand = vec![id("hearts_and_minds").unwrap()];
        for _ in 0..3 {
            g.apply(action(&g, "play")).unwrap();
            if g.phase == Phase::Program {
                g.apply(decline()).unwrap();
            }
            for _ in 0..2 {
                g.apply(action(&g, "continue")).unwrap();
            }
        }
        g.rig.pieces[0].credit = 1;
        g.apply(action(&g, "run")).unwrap();
        to_access(&mut g);
        let pool = g.credits[RUNNER];
        let mut rows = vec![];
        g.actions(&mut rows);
        let use_lampades = rows
            .iter()
            .find(|a| a.access_rig == Some(1))
            .copied()
            .unwrap();
        assert_eq!(use_lampades.credit_cost, Some(1));
        assert!(
            rows.iter()
                .any(|a| a.access_rig.is_none() && a.credit_cost == Some(2))
        );
        g.apply(use_lampades).unwrap();
        assert_eq!(g.phase, Phase::Funding);
        assert_eq!(g.rig.pieces[1].power, Some(3));
        assert_eq!(credits::choices(&g).collect::<Vec<_>>(), [1, 0]);
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(g.rig.pieces[0].id, id("lampades").unwrap());
        assert_eq!(g.rig.pieces[0].power, Some(2));
        assert_eq!(g.rig.pieces[1].credit, 1);
        assert_eq!(g.credits[RUNNER], pool);
        assert_eq!(g.discard[RUNNER], [id("penumbral_toolkit").unwrap()]);
        assert_eq!(g.discard[0], [id("hearts_and_minds").unwrap()]);
        assert!(g.rig.lampades.is_none());
    }

    #[test]
    fn gourmand_holds_the_trashed_access_until_class_act_finishes() {
        let mut g = game(&["gourmand", "the_class_act", "tailgate"]);
        let accessed = id("hedge_fund").unwrap();
        g.deal.corp.hand = vec![accessed; 3];
        play(&mut g, "play");
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        to_access(&mut g);
        let mut choices = vec![];
        g.actions(&mut choices);
        g.apply(*choices.iter().find(|a| a.access_rig == Some(0)).unwrap())
            .unwrap();
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
        assert_eq!(choice_phase(&g), "breach");
        assert_eq!(g.run.as_ref().unwrap().visible_access(&g), Some(accessed));
        assert_eq!(g.run.as_ref().unwrap().index, 1);
        assert_eq!(g.discard[0], [accessed]);
        assert!(g.deal.runner.hand.is_empty());
        g.actions(&mut choices);
        assert_eq!(choices.len(), 2);
        for choice in choices {
            let mut branch = g.clone();
            branch.apply(choice).unwrap();
            assert_eq!(branch.deal.runner.deck.last().copied(), choice.id);
            assert_eq!(branch.deal.runner.hand.len(), 1);
            assert_eq!(branch.phase, Phase::Access);
            assert_eq!(branch.run.as_ref().unwrap().index, 2);
        }
    }

    #[test]
    fn tailgate_hq_multiaccess_and_gourmand_use_the_same_physical_rig_slot() {
        let mut g = game(&["gourmand", "tailgate"]);
        g.deal.corp.hand = vec![id("tithe").unwrap(); 4];
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        to_access(&mut g);
        assert_eq!(g.run.as_ref().unwrap().total, 3);
        let mut rows = vec![];
        g.actions(&mut rows);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (rows[1].access, rows[1].access_rig, rows[1].credit_cost),
            (Some("trash"), Some(0), None)
        );
        g.apply(rows[1]).unwrap();
        assert!(g.apply(rows[1]).is_err());
        assert_eq!((g.credits[1], g.deal.runner.hand.len()), (17, 1));
        assert_eq!(g.discard[0], [id("tithe").unwrap()]);
        assert_eq!(g.discard[1], [id("gourmand").unwrap()]);
        assert_eq!(g.run.as_ref().unwrap().index, 2);
    }

    #[test]
    fn casts_pays_four_times_and_side_hustle_can_remove_a_source_before_the_run() {
        let mut g = game(&["daily_casts", "side_hustle", "side_hustle", "conduit"]);
        for _ in 0..4 {
            play(&mut g, "play");
        }
        assert_eq!(g.rig.pieces[0].credit, 8);
        for turn in 1..=4 {
            g.serial += 2;
            test_runner_start(&mut g).unwrap();
            assert_eq!(g.credits[1], 9 + 2 * turn);
        }
        assert_eq!(g.discard[1], vec![id("daily_casts").unwrap()]);
        g.clicks[1] = 4;
        g.rig.pieces[0].credit = 5;
        g.rig.pieces[2].virus = Some(2);
        let before = g.deal.runner.hand.len();
        g.apply(action(&g, "ability")).unwrap();
        let first = action(&g, "choice");
        assert_eq!(first.trigger, Some("runStart"));
        assert_eq!(trigger_phase(&g), "initiation");
        g.apply(first).unwrap();
        assert_eq!(g.phase, Phase::Initiation);
        assert_eq!(g.credits[1], 23);
        assert_eq!(g.deal.runner.hand.len(), before + 1);
        assert_eq!(g.rig.pieces[0].credit, 2);
        assert_eq!(g.rig.bonus_access(), 2);
        to_access(&mut g);
        assert_eq!(g.run.as_ref().unwrap().total, 3);
    }

    #[test]
    fn juli_can_enter_during_the_resource_action_that_she_refunds() {
        let mut g = game(&[
            "friend_of_a_friend",
            "telework_contract",
            "juli_moreira_lee",
        ]);
        g.identities[RUNNER] = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        play(&mut g, "play");
        play(&mut g, "play");
        let mut menu = vec![];
        g.actions(&mut menu);
        g.apply(
            menu.into_iter()
                .find(|a| a.ability_mode == Some("take-tag"))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            (g.phase, g.tags, g.clicks[RUNNER]),
            (Phase::RigChoice, 1, 1)
        );
        let choice = action(&g, "select");
        assert_eq!(choice.id, id("juli_moreira_lee").ok());
        play(&mut g, "select");
        assert_eq!((g.clicks[RUNNER], g.rig.pieces[1].power), (2, Some(3)));
        play(&mut g, "ability");
        assert_eq!((g.clicks[RUNNER], g.rig.pieces[1].power), (1, Some(3)));
    }

    #[test]
    fn debbie_keeps_tolled_servers_and_spends_a_single_click_even_on_decline() {
        let mut g = game(&["debbie_downtown_moreira"]);
        g.identities[0] = id("earth_station_sea_headquarters").unwrap();
        play(&mut g, "play");
        g.credits[RUNNER] = 0;
        g.apply(action(&g, "ability")).unwrap();
        let mut targets = vec![];
        g.actions(&mut targets);
        assert_eq!(
            targets.iter().filter_map(|a| a.mode).collect::<Vec<_>>(),
            ["hq", "rd", "archives"]
        );
        let mut free = g.clone();
        free.apply(targets[2]).unwrap();
        assert_eq!(
            (free.run.unwrap().server, free.clicks[RUNNER]),
            ("archives", 2)
        );
        for available in [0, 1] {
            let mut prompt = g.clone();
            prompt.credits[RUNNER] = available;
            prompt.apply(targets[0]).unwrap();
            assert!(prompt.run.is_none());
            assert!(prompt.apply(targets[0]).is_err());
            let mut options = vec![];
            prompt.actions(&mut options);
            assert_eq!(options.len(), if available == 0 { 1 } else { 2 });
            for a in options {
                assert_eq!(a.answer.is_some(), available == 1);
                let mut branch = prompt.clone();
                branch.apply(a).unwrap();
                assert_eq!(branch.clicks[RUNNER], 2);
                if a.answer == Some(true) {
                    assert_eq!(branch.run.unwrap().server, "hq");
                    assert_eq!(branch.credits[RUNNER], 0);
                } else {
                    assert!(branch.run.is_none() && branch.rig.run_source.is_none());
                    assert_eq!(
                        (branch.phase, branch.credits[RUNNER]),
                        (Phase::Response, available)
                    );
                }
            }
        }
    }

    #[test]
    fn light_the_fire_pays_before_front_company_prohibits_all_destinations() {
        let mut g = game(&["light_the_fire", "sure_gamble"]);
        play(&mut g, "play");
        let fire = id("light_the_fire").unwrap();
        let mut menu = Vec::new();
        g.actions(&mut menu);
        assert!(!menu.iter().any(|a| a.id == Some(fire)));

        let mut corp = crate::menu::test_game(Side::Corp, &["front_company"], 3, 7);
        corp.apply(action(&corp, "play")).unwrap();
        g.servers = corp.servers;
        g.servers.sites[3].root[0].rezzed = true;
        let clicks = g.clicks[RUNNER];
        g.apply(action(&g, "ability")).unwrap();
        assert_eq!((g.clicks[RUNNER], g.core), (clicks - 1, 1));
        assert_eq!(g.discard[RUNNER], [fire, id("sure_gamble").unwrap()]);
        menu.clear();
        g.actions(&mut menu);
        assert_eq!(
            menu,
            [Action {
                kind: "choice",
                ..Action::default()
            }]
        );
        g.apply(menu[0]).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert!(g.run.is_none() && g.rig.fire_start.is_none());
        assert!(!crate::servers::roots::can_run(&g, "remote1"));
    }

    #[test]
    fn hannah_spends_her_use_when_front_company_prohibits_all_destinations() {
        let mut g = game(&["hannah_wheels_pilintra"]);
        play(&mut g, "play");
        let mut corp = crate::menu::test_game(Side::Corp, &["front_company"], 3, 7);
        corp.apply(action(&corp, "play")).unwrap();
        g.servers = corp.servers;
        g.servers.sites[3].root[0].rezzed = true;
        let clicks = g.clicks[RUNNER];
        let start = action(&g, "ability");
        assert_eq!(start.ability_mode, Some("run"));
        g.apply(start).unwrap();
        let mut targets = Vec::new();
        g.actions(&mut targets);
        assert_eq!(
            targets,
            [Action {
                kind: "choice",
                ..Action::default()
            }]
        );
        g.apply(targets[0]).unwrap();
        assert_eq!(
            (g.phase, g.clicks[RUNNER], g.tags),
            (Phase::Response, clicks, 0)
        );
        assert!(g.run.is_none() && g.rig.run_source.is_none());
        assert!(g.rig.limit_used(&g.rig.pieces[0], g.serial));
        assert!(!crate::servers::roots::can_run(&g, "remote1"));
    }

    #[test]
    fn hannah_refunds_before_choosing_and_tags_only_her_own_failed_run() {
        let mut g = game(&["hannah_wheels_pilintra"]);
        play(&mut g, "play");
        assert_eq!(action(&g, "ability").ability_mode, Some("extra-clicks"));
        let mut corp = crate::menu::test_game(Side::Corp, &["regolith_mining_license"], 3, 7);
        corp.apply(action(&corp, "play")).unwrap();
        g.servers = corp.servers;
        let mut basic = g.clone();
        basic.apply(action(&basic, "run")).unwrap();
        crate::run::finish(&mut basic);
        assert_eq!(basic.tags, 0);
        let clicks = g.clicks[RUNNER];
        let start = action(&g, "ability");
        assert_eq!(start.ability_mode, Some("run"));
        g.apply(start).unwrap();
        assert_eq!((g.phase, g.clicks[RUNNER]), (Phase::RigChoice, clicks));
        assert!(g.rig.limit_used(&g.rig.pieces[0], g.serial));
        let mut targets = Vec::new();
        g.actions(&mut targets);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].mode, Some("remote1"));
        g.apply(targets[0]).unwrap();
        assert_eq!((g.phase, g.clicks[RUNNER]), (Phase::Initiation, clicks));
        let mut won = g.clone();
        won.run.as_mut().unwrap().successful = true;
        crate::run::finish(&mut won);
        assert_eq!(won.tags, 0);
        let mut suppressed = g.clone();
        mute(&mut suppressed, 0).unwrap();
        crate::run::finish(&mut suppressed);
        assert_eq!((suppressed.phase, suppressed.tags), (Phase::Response, 0));
        let mut abilities = vec![];
        options(&suppressed, &mut abilities);
        assert!(abilities.is_empty());
        g.identities[0] = id("nbn_reality_plus").unwrap();
        crate::run::finish(&mut g);
        assert_eq!((g.phase, g.side, g.tags), (Phase::Identity, Side::Corp, 1));
        g.apply(action(&g, "choice")).unwrap();
        assert!(g.run.is_none());
        assert_eq!((g.phase, g.tags), (Phase::Response, 1));
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        let extra = action(&g, "ability");
        assert_eq!(extra.ability_mode, Some("extra-clicks"));
        g.apply(extra).unwrap();
        assert_eq!((g.tags, g.clicks[RUNNER]), (0, clicks + 1));
        assert!(g.rig.pieces.is_empty());
    }

    #[test]
    fn resource_action_modes_and_click_prices_are_enforced() {
        let mut g = game(&["friend_of_a_friend", "friend_of_a_friend"]);
        play(&mut g, "play");
        play(&mut g, "play");
        let mut rows = vec![];
        options(&g, &mut rows);
        assert_eq!(rows[0].ability_mode, Some("remove-tag"));
        assert_eq!(rows[1].ability_mode, Some("take-tag"));
        g.apply(rows[1]).unwrap();
        assert_eq!((g.credits[1], g.tags), (23, 1));
        g.apply(action(&g, "continue")).unwrap();
        g.apply(action(&g, "continue")).unwrap();
        assert!(g.apply(rows[1]).is_err());
        rows.clear();
        options(&g, &mut rows);
        assert_eq!(rows.len(), 1);
        g.apply(rows[0]).unwrap();
        assert_eq!((g.credits[1], g.tags, g.clicks[1]), (28, 0, 0));
        assert!(g.rig.pieces.is_empty());
        let mut g = game(&["rent_rioters"]);
        play(&mut g, "play");
        let activate = action(&g, "ability");
        g.clicks[1] = 2;
        assert!(g.apply(activate).is_err());
        g.clicks[1] = 3;
        g.apply(activate).unwrap();
        assert_eq!((g.credits[1], g.clicks[1]), (27, 0));
    }

    #[test]
    fn only_first_keiko_install_is_rewarded_and_console_limits_apply() {
        let mut g = game(&["keiko", "keiko", "pennyshaver"]);
        play(&mut g, "play");
        assert_eq!((g.credits[1], g.rig.max_memory()), (18, 6));
        play(&mut g, "play");
        assert_eq!((g.credits[1], g.rig.max_memory()), (15, 6));
        play(&mut g, "play");
        assert_eq!(g.rig.max_memory(), 5);
        assert_eq!(g.discard[1], vec![id("keiko").unwrap(); 2]);
    }

    #[test]
    fn principia_checks_which_breakers_fit_and_reprices_after_trashing() {
        let mut g = game(&["mayfly", "cleaver", "buzzsaw", "principia"]);
        play(&mut g, "play");
        for _ in 0..2 {
            g.apply(action(&g, "play")).unwrap();
            play(&mut g, "choice");
        }
        let incoming = id("principia").unwrap();
        g.credits[1] = 1;
        assert_eq!(price(&g, incoming), 1);
        assert!(!can_install(&g, incoming));
        g.credits[1] = 2;
        g.apply(action(&g, "play")).unwrap();
        g.apply(action(&g, "select")).unwrap();
        // No other breaker can be trashed while keeping the install affordable.
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.credits[1], 0);
        assert_eq!(g.rig.memory(), 3);
        assert_eq!(g.rig.pieces.last().unwrap().id, incoming);
    }

    #[test]
    fn virtuoso_follow_up_uses_a_fresh_hq_access_count_and_no_second_mercury_offer() {
        let mut g = game(&["virtuoso"]);
        g.identities[1] = id("mercury_chrome_libertador").unwrap();
        g.deal.corp.hand = vec![id("hedge_fund").unwrap(); 3];
        play(&mut g, "play");
        g.identity.mark = Some("rd");
        let mut actions = Vec::new();
        g.actions(&mut actions);
        g.apply(
            actions
                .into_iter()
                .find(|a| a.kind == "run" && a.server == Some("rd"))
                .unwrap(),
        )
        .unwrap();
        let r = g.run.as_mut().unwrap();
        r.central = 3;
        r.successful = true;
        test_success(&mut g, "rd").unwrap();
        crate::run::finish(&mut g);
        assert_eq!(g.phase, Phase::Access);
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.server, r.index, r.total), ("hq", 1, 1));
        assert!(r.standalone);
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert!(g.run.is_none());
        assert!(g.rig.limit_used(&g.rig.pieces[0], g.serial));
        assert!(!g.rig.hq_success());
    }

    #[test]
    fn zahya_resumes_the_pending_conduit_counter_once() {
        let mut g = game(&["conduit"]);
        let zahya = id("zahya_sadeghi_versatile_smuggler").unwrap();
        g.identities[1] = zahya;
        g.deal.corp.deck = vec![id("hedge_fund").unwrap(); 2];
        play(&mut g, "play");
        g.apply(action(&g, "ability")).unwrap();
        to_access(&mut g);
        g.apply(action(&g, "choice")).unwrap();
        let first = action(&g, "choice");
        assert_eq!(
            (first.trigger, first.id, first.rig),
            (Some("runEnd"), Some(zahya), None)
        );
        g.apply(first).unwrap();
        assert_eq!(g.phase, Phase::Identity);
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(g.credits[1], 17);
        assert_eq!(g.phase, Phase::RigChoice);
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.rig.pieces[0].virus, Some(1));
    }

    #[test]
    fn economy_plays_draw_after_spending_clicks_and_score_only_successful_runs() {
        let mut g = game(&["strike_fund", "ritual", "steelskin_scarring"]);
        let deck = g.deal.runner.deck.len();
        for _ in 0..3 {
            play(&mut g, "play");
        }
        assert_eq!(g.deal.runner.deck.len(), deck - 5);
        assert_eq!((g.credits[1], g.clicks[1]), (22, 1));
        let mut g = game(&["transfer_of_wealth"]);
        g.credits[0] = 2;
        g.apply(action(&g, "play")).unwrap();
        to_access(&mut g);
        assert_eq!((g.credits, g.tags), ([0, 24], 1));
        let mut g = game(&["dreamnet", "clean_getaway"]);
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        g.apply(action(&g, "choice")).unwrap();
        let mut failed = g.clone();
        for _ in 0..4 {
            failed.apply(action(&failed, "continue")).unwrap();
        }
        failed.apply(action(&failed, "jack-out")).unwrap();
        assert_eq!(failed.credits[1], 14);
        for _ in 0..7 {
            g.apply(action(&g, "continue")).unwrap();
        }
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(g.phase, Phase::Access);
        assert_eq!(g.credits[1], 20);
        assert_eq!(g.deal.runner.hand.len(), 1);
    }

    #[test]
    fn conduit_triggers_on_any_successful_rd_run_but_only_its_own_gets_extra_access() {
        let mut g = game(&["conduit"]);
        play(&mut g, "play");
        g.deal.corp.deck = vec![id("hedge_fund").unwrap(); 3];
        for (ability, total) in [(true, 1), (false, 1), (true, 3)] {
            let a = if ability {
                action(&g, "ability")
            } else {
                let mut menu = Vec::new();
                g.actions(&mut menu);
                menu.into_iter()
                    .find(|a| a.kind == "run" && a.server == Some("rd"))
                    .unwrap()
            };
            g.apply(a).unwrap();
            to_access(&mut g);
            assert_eq!(g.run.as_ref().unwrap().total, total);
            for i in 0..total {
                assert_eq!(g.run.as_ref().unwrap().slot, Some(i));
                g.apply(action(&g, "choice")).unwrap();
            }
            assert_eq!(g.phase, Phase::RigChoice);
            assert_eq!(focus_id(&g), Some(id("conduit").unwrap()));
            assert_eq!(action(&g, "choice").answer, Some(true));
            play(&mut g, "choice");
            assert!(g.run.is_none());
        }
        assert_eq!(g.rig.pieces[0].virus, Some(3));
        assert_eq!(g.clicks[RUNNER], 0);
    }

    #[test]
    fn red_team_excludes_attempted_servers_and_pays_only_on_success() {
        let mut g = game(&["red_team", "conduit"]);
        play(&mut g, "play");
        play(&mut g, "play");
        g.deal.corp.deck = vec![id("hedge_fund").unwrap(); 3];
        g.rig.pieces[0].credit = 3;
        let credits = g.credits[RUNNER];
        g.apply(action(&g, "ability")).unwrap();
        assert_eq!(g.clicks[RUNNER], 1);
        assert_eq!(focus(&g), json!({"id":"red_team","counters":{"credit":3}}));
        let mut rows = Vec::new();
        g.actions(&mut rows);
        let hq = rows[0];
        assert_eq!(hq.mode, Some("hq"));
        g.apply(hq).unwrap();
        for _ in 0..4 {
            g.apply(action(&g, "continue")).unwrap();
        }
        play(&mut g, "jack-out");
        assert_eq!(g.credits[RUNNER], credits);
        g.apply(action(&g, "ability")).unwrap();
        assert!(g.apply(hq).is_err());
        g.actions(&mut rows);
        assert_eq!(
            rows.iter().map(|a| a.mode).collect::<Vec<_>>(),
            vec![Some("rd"), Some("archives")]
        );
        g.apply(rows[0]).unwrap();
        // A redirect cannot make HQ eligible again after the first attempt.
        let mut redirected = g.clone();
        redirected.run.as_mut().unwrap().server = "hq";
        to_access(&mut redirected);
        assert_eq!(redirected.credits[RUNNER], credits);
        assert_eq!(redirected.rig.pieces[0].credit, 3);
        to_access(&mut g);
        assert_eq!(g.clicks[RUNNER], 0);
        assert_eq!(g.credits[RUNNER], credits + 3);
        assert_eq!(g.discard[RUNNER], vec![id("red_team").unwrap()]);
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(focus_id(&g), Some(id("conduit").unwrap()));
        g.actions(&mut rows);
        assert_eq!(rows[1].answer, Some(false));
        g.apply(rows[1]).unwrap();
        assert_eq!(g.rig.pieces[0].virus, None);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn outside_encounter_pumps_spend_credits_and_reset_priority_even_without_clicks() {
        for (name, price) in [("mayfly", 1), ("unity", 1), ("cleaver", 2), ("carmen", 2)] {
            let mut g = game(&["telework_contract", name]);
            play(&mut g, "play");
            play(&mut g, "play");
            g.clicks[RUNNER] = 0;
            g.credits[RUNNER] = price;
            g.active = Side::Corp;
            g.side = Side::Corp;
            g.phase = Phase::Response;
            g.apply(action(&g, "continue")).unwrap();
            assert!(g.passed);
            let mut rows = Vec::new();
            g.actions(&mut rows);
            assert_eq!(rows.len(), 2);
            let a = rows[0];
            assert_eq!(
                (a.kind, a.rig, a.dynamic, a.credit_cost),
                ("ability", Some(1), Some("pump"), Some(price))
            );
            assert_eq!(rows[1].kind, "continue");
            let before = g.rig.projection();
            assert!(
                g.apply(Action {
                    credit_cost: Some(0),
                    ..a
                })
                .is_err()
            );
            g.apply(a).unwrap();
            assert_eq!(g.credits[RUNNER], 0);
            assert_eq!(g.clicks[RUNNER], 0);
            assert_eq!(g.rig.projection(), before);
            assert_eq!(
                (g.side, g.phase, g.passed),
                (Side::Runner, Phase::Response, false)
            );
            g.actions(&mut rows);
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].kind, "continue");
            assert!(g.apply(a).is_err());
        }
    }

    #[test]
    fn t400_stacks_both_limits_for_each_installed_copy() {
        let mut g = game(&["t400_memory_diamond", "t400_memory_diamond"]);
        for count in 0..=2 {
            assert_eq!(g.rig.max_memory(), 4 + count);
            assert_eq!(g.rig.hand_limit(g.serial), 5 + usize::from(count));
            if count < 2 {
                play(&mut g, "play");
            }
        }
        g.rig.pieces.remove(0);
        assert_eq!((g.rig.max_memory(), g.rig.hand_limit(g.serial)), (5, 6));
    }

    #[test]
    fn arissana_charges_testing_before_returning_to_priority() {
        let mut g = game(&["environmental_testing", "cupellation"]);
        g.identities[1] = id("arissana_rocha_nahu_street_artist").unwrap();
        play(&mut g, "play");
        g.apply(action(&g, "run")).unwrap();
        g.apply(action(&g, "ability")).unwrap();
        g.apply(action(&g, "select")).unwrap();
        assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
        assert_eq!(g.rig.pieces[0].power, Some(1));
        assert_eq!(g.rig.pieces.len(), 2);
        crate::run::finish(&mut g);
        assert_eq!(g.rig.pieces.len(), 1);
        assert_eq!(g.discard[1], [id("cupellation").unwrap()]);
    }

    #[test]
    fn arissana_pauses_run_for_program_review_then_trashes_the_temporary_install() {
        let mut g = game(&["leech", "mayfly", "cleaver"]);
        g.identities[1] = id("arissana_rocha_nahu_street_artist").unwrap();
        play(&mut g, "play");
        g.apply(action(&g, "run")).unwrap();
        let clicks = g.clicks;
        g.apply(action(&g, "ability")).unwrap();
        assert_eq!(g.phase, Phase::RigChoice);
        assert_eq!(focus_id(&g), Some(g.identities[1]));
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.phase, Phase::Program);
        assert_eq!(choice_phase(&g), "initiation");
        g.apply(decline()).unwrap();
        assert_eq!(g.phase, Phase::Initiation);
        assert_eq!(g.clicks, clicks);
        assert_eq!(action(&g, "ability").dynamic, Some("pump"));
        assert_eq!(g.rig.pieces.len(), 2);
        crate::run::finish(&mut g);
        assert_eq!(g.rig.pieces.len(), 1);
        assert_eq!(g.discard[1], [id("mayfly").unwrap()]);
    }

    #[test]
    fn magdalene_cannot_install_older_heap_cards_or_interleave_the_discards() {
        let mut g = game(&[
            "cleaver",
            "sure_gamble",
            "leech",
            "mayfly",
            "leech",
            "leech",
            "leech",
        ]);
        g.identities[1] = id("magdalene_keino_chemutai_cryptarchitect").unwrap();
        g.discard[1].push(id("mayfly").unwrap());
        g.phase = Phase::Discard;
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.phase, Phase::Discard);
        g.apply(action(&g, "select")).unwrap();
        let mut menu = vec![];
        g.actions(&mut menu);
        assert_eq!(menu.len(), 2);
        assert_eq!(menu[0].heap, Some(1));
        assert_eq!(menu[1].mode, Some("decline"));
        g.apply(menu[0]).unwrap();
        assert_eq!(g.phase, Phase::End);
        assert_eq!(g.rig.pieces[0].id, id("cleaver").unwrap());
        assert_eq!(
            g.discard[1],
            ["mayfly", "sure_gamble"].map(|s| id(s).unwrap())
        );
    }

    #[test]
    fn simulchip_reinstalls_coalescence_in_either_order_with_environmental_testing() {
        let mut g = game(&["coalescence", "environmental_testing", "simulchip"]);
        for _ in 0..3 {
            play(&mut g, "play");
        }
        // When Testing goes first, Coalescence moves before its own trigger.
        g.rig.pieces[1].power = Some(3);
        g.credits[RUNNER] = 0;
        g.apply(action(&g, "run")).unwrap();
        let mut menu = vec![];
        g.actions(&mut menu);
        let use_chip = menu.iter().find(|a| a.rig == Some(2)).unwrap();
        g.apply(*use_chip).unwrap();
        for purpose in ["trash", "install"] {
            let a = action(&g, "select");
            assert_eq!((a.id, a.purpose), (id("coalescence").ok(), Some(purpose)));
            g.apply(a).unwrap();
        }
        assert_eq!(g.rig.pieces[1].power, None);
        menu.clear();
        g.actions(&mut menu);
        assert_eq!(menu.len(), 2);
        for order in menu {
            assert_eq!(order.trigger, Some("install"));
            let mut branch = g.clone();
            branch.apply(order).unwrap();
            assert_eq!(branch.phase, Phase::Initiation);
            assert_eq!(branch.rig.pieces.len(), 1);
            assert_eq!(branch.rig.pieces[0].id, id("coalescence").unwrap());
            assert_eq!(branch.rig.pieces[0].power, Some(2));
            assert_eq!(branch.credits[RUNNER], 9);
            branch.apply(action(&branch, "ability")).unwrap();
            assert_eq!(branch.credits[RUNNER], 11);
        }
    }

    #[test]
    fn paladin_orders_both_spend_rewards_after_debit_and_before_placement() {
        let mut g = game(&["the_twinning", "paladin_poemu", "keiko", "simulchip"]);
        for _ in 0..3 {
            play(&mut g, "play");
        }
        g.serial += 2;
        g.rig.pieces[1].credit = 2;
        // With an empty pool, the automatic debit still suspends the install.
        let mut automatic = g.clone();
        automatic.credits[RUNNER] = 0;
        automatic.apply(action(&automatic, "play")).unwrap();
        let first = action(&automatic, "choice");
        assert_eq!(first.trigger, Some("spendInstalled"));
        automatic.apply(first).unwrap();
        assert_eq!(automatic.phase, Phase::Response);
        assert_eq!(automatic.credits[RUNNER], 1);
        assert_eq!(automatic.rig.pieces[1].credit, 1);

        g.credits[RUNNER] = 1;
        g.apply(action(&g, "play")).unwrap();
        let mut menu = vec![];
        g.actions(&mut menu);
        let pay = |n| *menu.iter().find(|a| a.contribution == Some(n)).unwrap();
        let mut pool = g.clone();
        pool.apply(pay(0)).unwrap();
        assert_eq!(pool.phase, Phase::Response);
        assert_eq!(pool.credits[RUNNER], 0);
        assert_eq!(pool.rig.pieces[0].power, None);
        assert_eq!(pool.rig.pieces[1].credit, 2);
        g.apply(pay(1)).unwrap();
        assert_eq!(g.rig.pieces[1].credit, 1);
        assert_eq!(g.credits[RUNNER], 1);
        assert_eq!(g.rig.program_id(), id("simulchip").ok());
        assert!(crate::reactions::ordering(&g));
        assert_eq!(g.rig.pieces.len(), 3);
        menu.clear();
        g.actions(&mut menu);
        assert_eq!(menu.len(), 2);
        for (order, i) in menu.into_iter().zip([0, 2]) {
            assert_eq!(
                (order.trigger, order.rig),
                (Some("spendInstalled"), Some(i))
            );
            let mut branch = g.clone();
            branch.apply(order).unwrap();
            assert_eq!(branch.phase, Phase::Response);
            assert_eq!(branch.rig.pieces[0].power, Some(1));
            assert_eq!(branch.rig.pieces[1].credit, 1);
            assert_eq!(branch.credits[RUNNER], 2);
            assert_eq!(branch.rig.pieces[3].id, id("simulchip").unwrap());
            assert!(!crate::reactions::current(&branch, "payment"));
            assert_eq!(branch.rig.program_id(), None);
        }
    }

    #[test]
    fn simulchip_revolver_orders_counters_before_returning_to_priority() {
        let mut g = game(&["environmental_testing", "simulchip", "revolver"]);
        play(&mut g, "play");
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        play(&mut g, "choice");
        g.rig.pieces[0].power = Some(3);
        g.credits[RUNNER] = 0;
        g.apply(action(&g, "run")).unwrap();
        g.apply(action(&g, "ability")).unwrap();
        g.apply(action(&g, "select")).unwrap();
        g.apply(action(&g, "select")).unwrap();
        let mut order = vec![];
        g.actions(&mut order);
        assert_eq!(order.len(), 2);
        assert_eq!(g.rig.pieces[1].power, None);
        for (a, slot) in order.into_iter().zip([1, 0]) {
            assert_eq!((a.rig, a.trigger), (Some(slot), Some("install")));
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!(branch.phase, Phase::Initiation);
            assert_eq!(branch.credits[RUNNER], 9);
            assert_eq!(branch.rig.pieces.len(), 1);
            assert_eq!(branch.rig.pieces[0].id, id("revolver").unwrap());
            assert_eq!(branch.rig.pieces[0].power, Some(6));
        }
    }

    #[test]
    fn simulchip_installs_before_environmental_testing_pays_and_returns_to_the_run() {
        let mut g = game(&["environmental_testing", "simulchip", "azimat"]);
        for _ in 0..3 {
            play(&mut g, "play");
        }
        g.discard[RUNNER].push(id("cupellation").unwrap());
        g.rig.pieces[0].power = Some(3);
        g.credits[RUNNER] = 0;
        g.apply(action(&g, "run")).unwrap();
        g.apply(action(&g, "ability")).unwrap();
        let cost = action(&g, "select");
        assert_eq!(cost.id, id("azimat").ok());
        g.apply(cost).unwrap();
        let mut choices = vec![];
        g.actions(&mut choices);
        for name in ["cupellation", "azimat"] {
            let mut branch = g.clone();
            let install = choices.iter().find(|a| a.id == id(name).ok()).unwrap();
            branch.apply(*install).unwrap();
            assert_eq!(
                (branch.phase, branch.credits[RUNNER]),
                (Phase::Initiation, 9)
            );
            assert_eq!(branch.rig.pieces.len(), 1);
            assert_eq!(branch.rig.pieces[0].id, id(name).unwrap());
            assert!(branch.discard[RUNNER].contains(&id("environmental_testing").unwrap()));
        }
    }

    #[test]
    fn simulchip_resumes_after_both_testing_orders_and_lilypad_only_draws_once() {
        let mut g = game(&[
            "environmental_testing",
            "self_modifying_code",
            "simulchip",
            "lilypad",
        ]);
        g.clicks[RUNNER] = 5;
        for _ in 0..4 {
            play(&mut g, "play");
        }
        assert_eq!(g.rig.pieces[0].power, Some(3));
        g.serial += 2;
        g.credits[RUNNER] = 0;
        g.deal.runner.deck = vec![id("tremolo").unwrap(); 3];
        g.apply(action(&g, "run")).unwrap();
        let mut menu = vec![];
        g.actions(&mut menu);
        let chip = menu.iter().find(|a| a.id == id("simulchip").ok()).unwrap();
        g.apply(*chip).unwrap();
        for purpose in ["trash", "install"] {
            let pick = action(&g, "select");
            assert_eq!(pick.id, id("self_modifying_code").ok());
            assert_eq!(pick.purpose, Some(purpose));
            g.apply(pick).unwrap();
        }
        g.actions(&mut menu);
        assert_eq!(menu.len(), 2);
        for order in menu {
            let mut branch = g.clone();
            branch.apply(order).unwrap();
            let paid = order.id == id("environmental_testing").ok();
            assert_eq!(branch.credits[RUNNER], if paid { 9 } else { 0 });
            let draw = action(&branch, "choice");
            assert_eq!(draw.answer, Some(true));
            branch.apply(draw).unwrap();
            assert_eq!(branch.phase, Phase::Initiation);
            assert_eq!(branch.credits[RUNNER], 9);
            assert_eq!(branch.deal.runner.hand.len(), 1);

            // Spend the payout through the reinstalled SMC. A second
            // program this turn cannot offer another LilyPAD draw.
            branch.apply(action(&branch, "ability")).unwrap();
            branch.apply(action(&branch, "select")).unwrap();
            assert_eq!(branch.phase, Phase::Initiation);
            assert_eq!(branch.credits[RUNNER], 4);
            assert_eq!(branch.deal.runner.hand.len(), 1);
            assert_eq!(branch.rig.pieces[1].id, id("tremolo").unwrap());
        }
    }

    #[test]
    fn simulchip_rebases_after_cost_and_can_reinstall_the_trashed_program() {
        let mut g = game(&["leech", "simulchip"]);
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        let credits = g.credits;
        g.rig.pieces[1].advancement = 1;
        g.apply(action(&g, "ability")).unwrap();
        assert_eq!(
            focus(&g),
            json!({"id":"simulchip","counters":{"advancement":1}})
        );
        assert_eq!(action(&g, "select").purpose, Some("trash"));
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(focus(&g), json!({"id":"simulchip"}));
        assert_eq!(action(&g, "select").credit_cost, Some(0));
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.credits, credits);
        assert_eq!(g.rig.pieces[0].id, id("leech").unwrap());
        assert_eq!(g.discard[1], [id("simulchip").unwrap()]);
    }

    #[test]
    fn search_payment_keeps_the_program_until_the_split_and_restores_run_priority() {
        let mut g = game(&["self_modifying_code", "overclock"]);
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        g.apply(action(&g, "choice")).unwrap();
        g.credits[1] = 1;
        g.deal.runner.deck = vec![id("mayfly").unwrap(), id("sure_gamble").unwrap()];
        g.apply(action(&g, "ability")).unwrap();
        assert_eq!(focus_id(&g), id("overclock").ok());
        assert_eq!(g.rig.pieces[0].id, id("self_modifying_code").unwrap());
        assert_eq!((g.run.as_ref().unwrap().credits, g.credits[1]), (5, 1));
        let mut rows = vec![];
        g.actions(&mut rows);
        assert_eq!(
            rows.iter().map(|a| a.contribution).collect::<Vec<_>>(),
            vec![Some(2), Some(1)]
        );
        g.apply(rows[1]).unwrap();
        assert_eq!(focus_id(&g), id("self_modifying_code").ok());
        assert_eq!((g.run.as_ref().unwrap().credits, g.credits[1]), (4, 0));
        assert!(g.rig.pieces.is_empty());
        assert_eq!(g.discard[1], vec![id("self_modifying_code").unwrap()]);
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(g.phase, Phase::Initiation);
        assert_eq!(g.deal.runner.deck.len(), 2);
    }

    #[test]
    fn tag_removal_orders_gain_and_draw_after_the_resource_is_trashed() {
        let mut g = game(&[
            "friend_of_a_friend",
            "valentina_ferreira_carvalho",
            "amanuensis",
        ]);
        for _ in 0..3 {
            play(&mut g, "play");
        }
        g.tags = 1;
        g.rig.pieces[2].power = Some(1);
        g.apply(action(&g, "ability")).unwrap();
        assert_eq!(g.tags, 0);
        assert_eq!(g.discard[1], vec![id("friend_of_a_friend").unwrap()]);
        let before = g.credits[1];
        let mut rows = vec![];
        g.actions(&mut rows);
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|a| a.trigger == Some("removeTag")));
        for (i, a) in rows.into_iter().enumerate() {
            assert_eq!(a.rig, Some(i));
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!(branch.credits[1], before + i16::from(i == 0));
            assert_eq!(focus_id(&branch), id("amanuensis").ok());
            branch.apply(action(&branch, "choice")).unwrap();
            assert_eq!(branch.credits[1], before + 1);
            assert_eq!(branch.deal.runner.hand.len(), 2);
            assert_eq!(branch.rig.pieces[1].power, Some(0));
            assert_eq!(branch.phase, Phase::Response);
        }
    }

    #[test]
    fn in_the_groove_requires_first_action_even_if_clicks_were_restored() {
        let mut g = game(&["in_the_groove"]);
        g.clicks[1] = 3;
        assert_eq!(action(&g, "play").hand, Some(0));
        play(&mut g, "credit");
        g.clicks[1] = 4;
        let mut rows = vec![];
        g.actions(&mut rows);
        assert!(rows.iter().all(|a| a.kind != "play"));
    }

    #[test]
    fn supercorridor_checks_matching_credits_and_waits_for_the_optional_payout() {
        let mut g = game(&["supercorridor"]);
        play(&mut g, "play");
        g.credits = [4, 4];
        let mut unequal = g.clone();
        unequal.credits[0] += 1;
        test_turn_end(&mut unequal).unwrap();
        assert_eq!(unequal.active, Side::Corp);
        assert_eq!(unequal.credits[1], 4);
        test_turn_end(&mut g).unwrap();
        assert_eq!(focus_id(&g), id("supercorridor").ok());
        assert_eq!(g.active, Side::Runner);
        for yes in [false, true] {
            let mut branch = g.clone();
            branch
                .apply(Action {
                    answer: Some(yes),
                    ..action(&g, "choice")
                })
                .unwrap();
            assert_eq!(branch.credits[1], if yes { 6 } else { 4 });
            assert_eq!(branch.active, Side::Corp);
        }
    }

    #[test]
    fn uniqueness_replacement_does_not_discount_boi_tata() {
        let mut g = game(&["madani", "boi_tata", "madani"]);
        for _ in 0..3 {
            play(&mut g, "play");
        }
        assert_eq!(g.discard[1], vec![id("madani").unwrap()]);
        let breaker = g.rig.pieces[0].id;
        assert_eq!(programs::interface(&g, breaker).unwrap().pump_cost, 3);
        trash_source(&mut g, 1);
        assert_eq!(programs::interface(&g, breaker).unwrap().pump_cost, 2);
    }

    #[test]
    fn sync_keeps_initiation_through_connection_install_and_tag_removal_ordering() {
        let mut g = game(&["amanuensis", "valentina_ferreira_carvalho"]);
        g.identities[1] = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        play(&mut g, "play");
        g.rig.pieces[0].power = Some(1);
        g.credits[1] = 3;
        g.points[0] = 3;
        g.delayed.lockdown = id("sync_rerouting").ok();
        g.apply(action(&g, "run")).unwrap();
        assert_eq!(choice_phase(&g), "initiation");
        g.apply(action(&g, "select")).unwrap();
        let mut options = vec![];
        g.actions(&mut options);
        let remove = options
            .into_iter()
            .find(|a| a.first_option == Some(false))
            .unwrap();
        g.apply(remove).unwrap();
        assert_eq!(g.tags, 0);
        assert_eq!(choice_phase(&g), "initiation");
        let mut orders = vec![];
        g.actions(&mut orders);
        assert_eq!(orders.len(), 2);
        for a in orders {
            let mut branch = g.clone();
            assert_eq!(a.trigger, Some("removeTag"));
            branch.apply(a).unwrap();
            assert_eq!(choice_phase(&branch), "initiation");
            branch.apply(action(&branch, "choice")).unwrap();
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::Initiation, Side::Runner)
            );
            assert!(!branch.effect.sync_tag);
            assert_eq!(branch.tags, 0);
        }
    }

    #[test]
    fn sync_waits_for_padma_and_checks_credits_after_the_charge() {
        let mut g = game(&["environmental_testing"]);
        play(&mut g, "play");
        g.rig.pieces[0].power = Some(3);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        g.identities[1] = id("captain_padma_isbister_intrepid_explorer").unwrap();
        g.credits[1] = 3;
        g.delayed.lockdown = id("sync_rerouting").ok();
        let mut menu = vec![];
        g.actions(&mut menu);
        let rd = *menu.iter().find(|a| a.server == Some("rd")).unwrap();
        g.apply(rd).unwrap();
        assert_eq!((g.phase, g.tags), (Phase::RigChoice, 0));
        let mut skip = g.clone();
        skip.apply(action(&skip, "choice")).unwrap();
        assert_eq!((skip.phase, skip.tags), (Phase::Identity, 1));
        skip.apply(action(&skip, "choice")).unwrap();
        assert_eq!((skip.phase, skip.side), (Phase::Initiation, Side::Runner));
        assert_eq!(skip.rig.pieces[0].power, Some(3));

        g.apply(action(&g, "select")).unwrap();
        assert_eq!((g.phase, g.credits[1]), (Phase::Effect, 12));
        assert!(g.rig.pieces.is_empty());
        g.actions(&mut menu);
        g.apply(*menu.iter().find(|a| a.answer == Some(true)).unwrap())
            .unwrap();
        assert_eq!((g.phase, g.credits[1], g.tags), (Phase::Initiation, 8, 0));
    }

    #[test]
    fn sync_resumes_run_initiation_after_forced_or_chosen_tag_and_reality_plus() {
        for credits in [3, 4] {
            let mut g = game(&[]);
            g.credits[1] = credits;
            g.identities[0] = id("nbn_reality_plus").unwrap();
            g.delayed.lockdown = id("sync_rerouting").ok();
            g.apply(action(&g, "run")).unwrap();
            if credits == 4 {
                let mut choices = vec![];
                g.actions(&mut choices);
                let a = choices
                    .into_iter()
                    .find(|a| a.answer == Some(false))
                    .unwrap();
                g.apply(a).unwrap();
            }
            assert_eq!((g.phase, g.side), (Phase::Identity, Side::Corp));
            assert_eq!(crate::identity::run_phase(&g), "initiation");
            g.apply(action(&g, "choice")).unwrap();
            assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
            assert_eq!((g.tags, g.credits[1], g.clicks[1]), (1, credits, 3));
            assert!(!g.effect.sync_tag);
        }
    }

    #[test]
    fn borrowed_goods_and_bling_resolve_once_in_either_order_through_reality_plus() {
        let mut g = game(&["bling", "borrowed_goods"]);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        let gamble = id("sure_gamble").unwrap();
        g.deal.runner.deck = vec![gamble];
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        let mut rows = vec![];
        g.actions(&mut rows);
        assert_eq!(rows.len(), 2);
        for a in rows {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            for _ in 0..2 {
                branch.apply(action(&branch, "choice")).unwrap();
            }
            assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Runner));
            assert_eq!(branch.tags, 1);
            assert_eq!(branch.rig.bling, [gamble]);
            assert!(!crate::reactions::resolving(&branch, "tag"));
            assert!(branch.rig.installs.is_empty());
        }
    }

    #[test]
    fn borrowed_goods_waits_for_connection_and_reality_plus_before_runner_priority() {
        let mut g = game(&["borrowed_goods", "manuel_lattes_de_moura"]);
        g.identities = [
            id("nbn_reality_plus").unwrap(),
            id("sebastiao_souza_pessoa_activist_organizer").unwrap(),
        ];
        g.apply(action(&g, "play")).unwrap();
        assert_eq!((g.side, g.tags, g.clicks[1]), (Side::Runner, 1, 3));
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.rig.pieces.len(), 2);
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::Identity));
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(
            (g.phase, g.side, g.tags, g.clicks[1]),
            (Phase::Response, Side::Runner, 1, 3)
        );
        assert!(!crate::reactions::resolving(&g, "tag"));
    }

    #[test]
    fn stack_search_hides_permutation_and_shuffles_before_installing() {
        let mut g = game(&["self_modifying_code"]);
        g.apply(action(&g, "play")).unwrap();
        g.deal.runner.deck = ["mayfly", "sure_gamble", "carmen", "cleaver"]
            .map(|s| id(s).unwrap())
            .to_vec();
        g.success = true;
        g.active = Side::Corp;
        g.apply(action(&g, "ability")).unwrap();
        let mut menu = vec![];
        g.actions(&mut menu);
        assert_eq!(menu.len(), 4);
        assert_eq!(menu[0].id, Some(id("carmen").unwrap()));
        assert_eq!(menu[0].credit_cost, Some(5));
        assert!(menu.iter().all(|a| a.deck_position.is_none()));
        assert_eq!(menu[3].mode, Some("decline"));
        let mut reversed = g.clone();
        reversed.deal.runner.deck.reverse();
        let mut other = vec![];
        reversed.actions(&mut other);
        let public = |a: &Action| (a.id, a.kind, a.credit_cost, a.deck_position);
        assert!(menu.iter().map(public).eq(other.iter().map(public)));
        reversed.deal.runner.deck.clear();
        assert_eq!(action(&reversed, "choice").mode, Some("decline"));
        let mut expected = g.deal.runner.deck.clone();
        expected.remove(2);
        g.deal.chance.clone().shuffle(&mut expected);
        g.apply(menu[0]).unwrap();
        assert_eq!(g.deal.runner.deck, expected);
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.rig.pieces[0].id, id("carmen").unwrap());
    }

    #[test]
    fn sebastiao_installs_before_transfer_gain_and_increases_hq_trash_cost() {
        let mut g = game(&["friend_of_a_friend", "cleaver"]);
        g.identities[1] = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        g.apply(action(&g, "run")).unwrap();
        let old = g.credits[1];
        g.credits[0] = 3;
        g.resolving = Some(id("transfer_of_wealth").unwrap());
        g.run.as_mut().unwrap().successful = true;
        test_success(&mut g, "hq").unwrap();
        let a = action(&g, "select");
        assert_eq!(a.id, Some(id("friend_of_a_friend").unwrap()));
        assert_eq!(g.credits[1], old);
        g.apply(a).unwrap();
        assert_eq!(g.credits[1], old + 6 - a.credit_cost.unwrap());
        assert_eq!(g.tags, 1);
        assert_eq!(tags::trash_cost(&g, 0), 1);
        g.resolving = None;
        g.phase = Phase::Action;
        g.run = None;
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.clicks[0] = 2;
        g.credits[0] = 3;
        g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        g.apply(action(&g, "trash-resource")).unwrap();
        assert_eq!(g.servers.clone_power, 0);
        assert_eq!(g.rig.pieces.len(), 1);
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.servers.clone_power, 1);
        assert!(g.rig.pieces.is_empty());
        assert_eq!(g.credits[0], 1);
        assert_eq!(g.discard[0], [id("hedge_fund").unwrap()]);
        assert_eq!(g.archives_public, [false]);
    }

    #[test]
    fn printed_ice_rez_surcharges_stack_before_affordability() {
        let mut g = game(&["fransofia_ward", "cats_cradle"]);
        play(&mut g, "play");
        play(&mut g, "play");
        g.credits[0] = 20;
        for (name, extra) in [("diviner", 2), ("palisade", 1)] {
            let ice = id(name).unwrap();
            let price = card(ice).cost.unwrap() + extra;
            g.credits[0] = price;
            assert_eq!(crate::servers::ice_fee(&g, ice, 0), Some(price));
            g.credits[0] -= 1;
            assert_eq!(crate::servers::ice_fee(&g, ice, 0), None);
        }
    }

    #[test]
    fn private_connection_hand_does_not_remove_the_trigger_order_prompt() {
        let mut g = game(&[]);
        g.identities[1] = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        crate::run::initiate(
            &mut g,
            Action {
                kind: "run",
                server: Some("archives"),
                ..Default::default()
            },
        )
        .unwrap();
        g.resolving = Some(id("privileged_access").unwrap());
        let mut candidate = g.clone();
        candidate
            .deal
            .runner
            .hand
            .push(id("friend_of_a_friend").unwrap());
        let mut absent = vec![];
        let mut present = vec![];
        assert!(tags::privileged(&mut g).unwrap());
        assert!(tags::privileged(&mut candidate).unwrap());
        g.actions(&mut absent);
        candidate.actions(&mut present);
        assert_eq!(absent, present);
        assert_eq!(absent.len(), 2);
        assert_eq!(absent[0].trigger, Some("tag"));
        assert_eq!(absent[1].other, Some(0));
        g.apply(absent[0]).unwrap();
        candidate.apply(present[0]).unwrap();
        assert!(g.run.is_none());
        assert_eq!(action(&candidate, "select").purpose, Some("install"));
    }

    #[test]
    fn az_orders_the_discount_stamp_and_red_team_credit_load() {
        let mut g = game(&["red_team", "daily_casts"]);
        g.identities[1] = id("az_mccaffrey_mechanical_prodigy").unwrap();
        assert_eq!(action(&g, "play").credit_cost, Some(4));
        g.apply(action(&g, "play")).unwrap();
        let mut rows = vec![];
        g.actions(&mut rows);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].rig, Some(0));
        assert_eq!(rows[1].id, Some(g.identities[1]));
        assert_eq!(g.rig.projection()[0], json!({"id":"red_team"}));
        for a in rows {
            let mut alt = g.clone();
            alt.apply(a).unwrap();
            assert_eq!(alt.rig.az_discount, Some(g.serial));
            assert_eq!(alt.rig.pieces[0].credit, 12);
            assert_eq!(alt.phase, Phase::Response);
        }
    }

    #[test]
    fn flip_switch_can_remove_a_tag_without_exiting_or_jack_out_without_losing_a_tag() {
        let mut g = game(&["flip_switch"]);
        g.apply(action(&g, "play")).unwrap();
        g.tags = 1;
        let mut menu = Vec::new();
        g.actions(&mut menu);
        assert!(menu.iter().all(|a| a.ability_mode != Some("jack-out")));
        assert!(menu.iter().any(|a| a.ability_mode == Some("remove-tag")));
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        g.apply(action(&g, "run")).unwrap();
        menu.clear();
        g.actions(&mut menu);
        for (mode, tags, running) in [("remove-tag", 0, true), ("jack-out", 1, false)] {
            let mut branch = g.clone();
            branch
                .apply(*menu.iter().find(|a| a.ability_mode == Some(mode)).unwrap())
                .unwrap();
            assert_eq!((branch.tags, branch.run.is_some()), (tags, running));
            assert_eq!(branch.discard[1], vec![id("flip_switch").unwrap()]);
        }
    }

    #[test]
    fn bling_keeps_the_hosted_copy_out_of_grip_until_play_or_turn_end() {
        let mut g = game(&["bling", "gachapon", "sure_gamble"]);
        let gamble = id("sure_gamble").unwrap();
        g.deal.runner.deck = vec![gamble];
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        assert_eq!(g.phase, Phase::RigChoice);
        g.apply(action(&g, "choice")).unwrap();
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        assert_eq!(g.hand(Side::Runner), &[gamble]);
        assert_eq!(g.rig.bling, [gamble]);
        let mut rows = vec![];
        g.actions(&mut rows);
        let plays: Vec<_> = rows.into_iter().filter(|a| a.kind == "play").collect();
        assert_eq!(plays.len(), 2);
        assert_eq!(plays[0].hand, Some(0));
        assert_eq!(
            (plays[1].rig, plays[1].rig_hosted, plays[1].hand),
            (Some(0), Some(0), None)
        );
        let mut expired = g.clone();
        expired.phase = Phase::End;
        test_turn_end(&mut expired).unwrap();
        assert!(expired.rig.bling.is_empty());
        assert_eq!(expired.discard[RUNNER], [gamble]);
        g.apply(plays[1]).unwrap();
        assert_eq!(g.hand(Side::Runner), &[gamble]);
        assert!(g.rig.bling.is_empty());
        assert_eq!(g.discard[RUNNER], [gamble]);
    }

    #[test]
    fn class_act_turn_end_draw_resumes_the_ordered_turn_end_queue() {
        let mut g = game(&["the_class_act"]);
        g.identities[1] = id("hoshiko_shiro_untold_protagonist").unwrap();
        play(&mut g, "play");
        g.identity.accessed = true;
        g.phase = Phase::End;
        test_turn_end(&mut g).unwrap();
        let mut rows = vec![];
        g.actions(&mut rows);
        assert_eq!(rows.len(), 2);
        for a in rows {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!(branch.phase, Phase::RigChoice);
            branch.apply(action(&branch, "select")).unwrap();
            assert_eq!(branch.active, Side::Corp);
            assert_eq!(branch.deal.runner.hand.len(), 4);
            assert!(branch.identity.digital);
            assert_eq!(branch.credits[1], g.credits[1] + 2);
        }
    }

    #[test]
    fn hoshiko_and_bling_finish_the_turn_once_in_either_order() {
        let mut g = game(&["bling"]);
        g.identities[1] = id("hoshiko_shiro_untold_protagonist").unwrap();
        play(&mut g, "play");
        g.identity.accessed = true;
        g.phase = Phase::End;
        test_turn_end(&mut g).unwrap();
        let mut rows = vec![];
        g.actions(&mut rows);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].trigger, Some("turnEnd"));
        assert_eq!(rows[0].id, Some(g.identities[1]));
        for a in rows {
            let mut alt = g.clone();
            alt.apply(a).unwrap();
            assert_eq!(alt.credits[1], g.credits[1] + 2);
            assert!(alt.identity.digital);
            assert_eq!(alt.active, Side::Corp);
            assert_eq!(alt.serial, g.serial + 1);
        }
    }

    #[test]
    fn solidarity_spends_before_class_act_then_resumes_the_start_queue() {
        let mut g = game(&["solidarity_badge", "the_class_act"]);
        play(&mut g, "play");
        play(&mut g, "play");
        crate::identity::runner_trash(&mut g).unwrap();
        let [first, second, third] =
            ["pennyshaver", "revolver", "sure_gamble"].map(|name| id(name).unwrap());
        g.deal.runner.deck = vec![first, second, third];
        g.serial += 2;
        g.phase = Phase::Start;
        test_runner_start(&mut g).unwrap();
        let mut menu = vec![];
        g.actions(&mut menu);
        let draw = menu.iter().find(|a| a.mode == Some("draw")).unwrap();
        g.apply(*draw).unwrap();
        assert_eq!(g.rig.pieces[0].power, Some(0));
        assert!(g.deal.runner.hand.is_empty());
        assert_eq!(g.deal.runner.deck, [first, second, third]);
        g.actions(&mut menu);
        assert_eq!(menu.len(), 2);
        let bottom = menu.iter().find(|a| a.deck_position == Some(1)).unwrap();
        g.apply(*bottom).unwrap();
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Response));
        assert_eq!(g.deal.runner.hand, [second]);
        assert_eq!(g.deal.runner.deck, [third, first]);
        assert_eq!(g.rig.pieces[0].power, Some(0));
    }

    #[test]
    fn solidarity_only_charges_once_and_can_pay_to_clear_a_tag() {
        let mut g = game(&["solidarity_badge"]);
        play(&mut g, "play");
        crate::identity::runner_trash(&mut g).unwrap();
        crate::identity::runner_trash(&mut g).unwrap();
        assert_eq!(g.rig.pieces[0].power, Some(1));
        g.serial += 2;
        g.tags = 1;
        g.phase = Phase::Start;
        test_runner_start(&mut g).unwrap();
        let mut menu = vec![];
        g.actions(&mut menu);
        assert_eq!(
            menu.iter().map(|a| a.mode.unwrap()).collect::<Vec<_>>(),
            ["decline", "draw", "untag"]
        );
        g.apply(menu[2]).unwrap();
        assert_eq!(g.tags, 0);
        assert_eq!(g.rig.pieces[0].power, Some(0));
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn access_funding_defers_all_debits_and_never_conflates_event_with_bad_publicity() {
        let mut g = game(&["azimat", "cezve"]);
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        g.apply(decline()).unwrap();
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        g.bad_pub = 1;
        g.resolving = id("overclock").ok();
        crate::run::initiate(
            &mut g,
            Action {
                kind: "run",
                server: Some("rd"),
                ..Default::default()
            },
        )
        .unwrap();
        let pool = g.credits[RUNNER];
        let charge = |g: &mut Game, amount| credits::pay(g, credits::Purpose::Trash, 4, amount);
        assert!(!charge(&mut g, None).unwrap());
        assert_eq!(credits::choices(&g).collect::<Vec<_>>(), [1, 0]);
        assert!(charge(&mut g, Some(2)).is_err());
        for amount in [1, 1, 1] {
            assert!(!charge(&mut g, Some(amount)).unwrap());
            let run = g.run.as_ref().unwrap();
            assert_eq!(
                (run.publicity, run.event_balance(), g.credits[RUNNER]),
                (1, 5, pool)
            );
            assert_eq!(
                g.rig.pieces.iter().map(|p| p.credit).collect::<Vec<_>>(),
                [2, 2]
            );
        }
        assert!(charge(&mut g, Some(1)).unwrap());
        let r = g.run.as_ref().unwrap();
        assert_eq!(
            (r.publicity, r.event_balance(), g.credits[RUNNER]),
            (0, 4, pool)
        );
        assert_eq!(
            g.rig.pieces.iter().map(|p| p.credit).collect::<Vec<_>>(),
            [1, 1]
        );
        assert!(g.rig.funding.is_none());
        g.run.as_mut().unwrap().server = "remote1";
        assert_eq!(credits::installed(&g, credits::Purpose::Trash), 1);
        assert_eq!(credits::installed(&g, credits::Purpose::Other), 0);
    }

    #[test]
    fn companion_payments_finish_the_original_action_once_before_runner_priority() {
        for (source, target) in [
            ("paladin_poemu", "fermenter"),
            ("mystic_maemi", "sure_gamble"),
        ] {
            let mut g = game(&[source, target]);
            play(&mut g, "play");
            g.rig.pieces[0].credit = 1;
            g.credits[RUNNER] = 6;
            g.apply(action(&g, "play")).unwrap();
            assert_eq!((g.credits[RUNNER], g.clicks[RUNNER]), (6, 2));
            assert!(g.deal.runner.hand.is_empty());
            let mut menu = vec![];
            g.actions(&mut menu);
            assert_eq!(
                menu.iter().map(|a| a.contribution).collect::<Vec<_>>(),
                [Some(1), Some(0)]
            );
            for a in menu {
                let mut branch = g.clone();
                branch.apply(a).unwrap();
                let n = a.contribution.unwrap();
                assert_eq!((branch.phase, branch.clicks[RUNNER]), (Phase::Response, 2));
                assert_eq!(branch.rig.pieces[0].credit, 1 - n);
                assert_eq!(
                    branch.credits[RUNNER],
                    if target == "fermenter" { 5 + n } else { 10 + n }
                );
            }
        }
    }

    #[test]
    fn azimat_offers_only_affordable_trash_splits_and_never_funds_a_pump() {
        let mut g = game(&["azimat", "cleaver"]);
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        g.apply(decline()).unwrap();
        g.credits[1] = 1;
        let mut menu = vec![];
        g.actions(&mut menu);
        assert!(!menu.iter().any(|a| a.dynamic == Some("pump")));
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        g.deal.corp.hand = vec![id("nico_campaign").unwrap()];
        g.apply(action(&g, "run")).unwrap();
        to_access(&mut g);
        g.actions(&mut menu);
        let trash = *menu.iter().find(|a| a.access == Some("trash")).unwrap();
        g.apply(trash).unwrap();
        assert_eq!(g.phase, Phase::Funding);
        g.actions(&mut menu);
        assert_eq!(
            menu.iter().map(|a| a.contribution).collect::<Vec<_>>(),
            [Some(2), Some(1)]
        );
        g.apply(menu[1]).unwrap();
        assert_eq!(g.credits[1], 0);
        assert_eq!(g.rig.pieces[0].credit, 1);
        assert_eq!(g.discard[0], [id("nico_campaign").unwrap()]);
    }

    #[test]
    fn barry_cannot_install_a_retroactive_hermes_on_score_or_steal() {
        let message = id("send_a_message").unwrap();
        let hermes = id("hermes").unwrap();
        for steal in [false, true] {
            let mut g = crate::menu::test_game(
                Side::Corp,
                &["envelopment", "tithe", "send_a_message"],
                3,
                5,
            );
            let installs = if steal { 2 } else { 3 };
            for _ in 0..installs {
                let install = Action {
                    kind: "play",
                    hand: Some(0),
                    id: Some(g.hand(Side::Corp)[0]),
                    server: Some("new"),
                    credit_cost: Some(0),
                    ..Default::default()
                };
                crate::servers::install(&mut g, install).unwrap();
            }
            g.identities[RUNNER] = id(offers::BARRY).unwrap();
            g.deal.runner.hand = vec![hermes];
            place(&mut g, id("swift").unwrap(), 0, None).unwrap();
            if steal {
                g.active = Side::Runner;
                g.side = Side::Runner;
                g.clicks[RUNNER] = 4;
                g.apply(action(&g, "run")).unwrap();
                to_access(&mut g);
                let mut menu = vec![];
                g.actions(&mut menu);
                g.apply(*menu.iter().find(|a| a.access == Some("steal")).unwrap())
                    .unwrap();
            } else {
                g.phase = Phase::Response;
                g.servers.sites[5].root[0].advancement = 5;
                g.apply(action(&g, "score")).unwrap();
            }
            assert_eq!(g.servers.agenda_id(), Some(message));
            g.apply(action(&g, "select")).unwrap();
            assert_eq!(focus_id(&g), Some(g.identities[RUNNER]));
            assert_eq!(g.servers.sites[3].ice[0].power, if steal { 0 } else { 4 });
            if steal {
                assert_eq!(g.run.as_ref().unwrap().stolen_focus, Some(message));
            }
            g.apply(action(&g, "select")).unwrap();
            assert_eq!(g.servers.sites[3].ice[0].power, 4);
            assert_eq!(g.phase, Phase::Response);
            assert_eq!(g.side, g.active);
            assert!(g.run.is_none() && g.servers.agenda_id().is_none());
            assert!(!crate::reactions::resolving(&g, "score"));
            assert_eq!(g.rig.pieces[0].id, hermes);
            // The other unrezzed card is a legal target on the next score.
            g.active = Side::Corp;
            g.side = Side::Corp;
            g.scored[0].push(id("offworld_office").unwrap());
            companions::after_score(&mut g).unwrap();
            assert_eq!(action(&g, "select").site, Some(("remote2", true, 0)));
        }
    }

    #[test]
    fn the_price_waits_for_valentina_and_tag_income_before_entering_the_heap() {
        let price = id("the_price").unwrap();
        let valentina = id("valentina_ferreira_carvalho").unwrap();
        let event = id("sure_gamble").unwrap();
        let mut g = game(&["the_price"]);
        g.deal.runner.deck = vec![event, valentina, event, event];
        g.tags = 1;
        g.points[0] = 3;
        g.apply(action(&g, "play")).unwrap();
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.resolving, Some(price));
        assert_eq!(focus_id(&g), Some(valentina));
        assert_eq!(g.discard[RUNNER], vec![event; 3]);
        let mut menu = vec![];
        g.actions(&mut menu);
        assert_eq!(menu.len(), 3);
        for a in menu {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            let (gain, tags) = match a.first_option {
                Some(true) => (2, 1),
                Some(false) => (1, 0),
                None => (0, 1),
            };
            assert_eq!(branch.tags, tags);
            assert_eq!(branch.credits[1], g.credits[1] + gain);
            assert_eq!(branch.phase, Phase::Response);
            assert_eq!(branch.resolving, None);
            assert_eq!(branch.discard[RUNNER], vec![event, event, event, price]);
        }
    }

    #[test]
    fn the_price_orders_bling_and_valentina_before_finishing() {
        let mut g = game(&["bling", "the_price"]);
        let event = id("sure_gamble").unwrap();
        g.deal.runner.deck = vec![
            id("valentina_ferreira_carvalho").unwrap(),
            event,
            event,
            event,
            event,
        ];
        g.points[1] = 3;
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        g.apply(action(&g, "select")).unwrap();
        let mut menu = vec![];
        g.actions(&mut menu);
        assert_eq!(menu.len(), 2);
        for first in menu {
            let mut branch = g.clone();
            branch.apply(first).unwrap();
            for _ in 0..2 {
                assert_eq!(branch.resolving, id("the_price").ok());
                branch.apply(action(&branch, "choice")).unwrap();
            }
            assert_eq!(branch.phase, Phase::Response);
            assert_eq!(branch.resolving, None);
            assert_eq!(branch.credits[1], g.credits[1] + 2);
            assert_eq!(branch.rig.bling, [event]);
            assert!(branch.rig.installs.is_empty());
        }
    }

    #[test]
    fn valentina_install_and_runner_tag_removal_grant_separate_income() {
        let mut g = game(&["valentina_ferreira_carvalho"]);
        g.points[0] = 3;
        g.tags = 1;
        g.apply(action(&g, "play")).unwrap();
        let mut choices = vec![];
        g.actions(&mut choices);
        assert_eq!(choices.len(), 3);
        let mut untag = g.clone();
        untag.apply(choices[1]).unwrap();
        assert_eq!((untag.tags, untag.credits[1]), (0, 19));
        g.apply(choices[0]).unwrap();
        assert_eq!((g.tags, g.credits[1]), (1, 20));
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        g.apply(action(&g, "remove-tag")).unwrap();
        assert_eq!((g.tags, g.credits[1]), (0, 19));
    }

    #[test]
    fn mantle_credits_pay_for_hardware_but_do_not_activate_paules_cafe() {
        let mut g = game(&["paules_cafe", "mantle", "prognostic_q_loop", "pennyshaver"]);
        for _ in 0..3 {
            play(&mut g, "play");
        }
        let mut options = Vec::new();
        g.actions(&mut options);
        g.apply(
            *options
                .iter()
                .find(|a| a.ability_mode == Some("host"))
                .unwrap(),
        )
        .unwrap();
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.phase, Phase::Response);
        g.credits[1] = 0;
        options.clear();
        g.actions(&mut options);
        assert!(!options.iter().any(|a| a.ability_mode == Some("install")));
        let mut hardware = g.clone();
        hardware.deal.runner.deck = vec![id("sure_gamble").unwrap()];
        hardware
            .apply(*options.iter().find(|a| a.rig == Some(2)).unwrap())
            .unwrap();
        assert_eq!(hardware.rig.pieces[1].credit, 0);

        // The activation is still legal even if no hosted install will be
        // affordable afterwards. Only the pool can pay this activation.
        g.credits[1] = 1;
        options.clear();
        g.actions(&mut options);
        g.apply(
            *options
                .iter()
                .find(|a| a.ability_mode == Some("install"))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert_eq!((g.credits[1], g.rig.pieces[1].credit), (0, 1));
        assert_eq!(g.rig.pieces[0].extra_hosts, [id("pennyshaver").unwrap()]);
    }

    #[test]
    fn mantle_funds_an_outside_pump_and_refills_after_both_start_passes() {
        let mut g = game(&["mantle", "cleaver"]);
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        g.apply(decline()).unwrap();
        let pool = g.credits[1];
        g.apply(action(&g, "ability")).unwrap();
        assert_eq!(g.phase, Phase::BreakerFunding);
        assert_eq!(crate::breakers::focus_id(&g), Some(id("mantle").unwrap()));
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(g.credits[1], pool - 1);
        assert_eq!(g.rig.pieces[0].credit, 0);
        g.finish_turn();
        assert_eq!(g.rig.pieces[0].credit, 0);
        g.finish_turn();
        for _ in 0..2 {
            assert_eq!(g.phase, Phase::Start);
            assert_eq!(g.rig.pieces[0].credit, 0);
            g.apply(action(&g, "continue")).unwrap();
        }
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.rig.pieces[0].credit, 1);
    }

    #[test]
    fn arissana_precedes_pumps_only_with_an_eligible_mid_run_program() {
        let mut g = game(&["mayfly", "leech"]);
        g.identities[RUNNER] = id("arissana_rocha_nahu_street_artist").unwrap();
        g.apply(action(&g, "play")).unwrap();
        assert_eq!(action(&g, "ability").dynamic, Some("pump"));
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        g.apply(action(&g, "run")).unwrap();
        let mut options = vec![];
        g.credits[RUNNER] = 0;
        g.actions(&mut options);
        assert_eq!(options[0].kind, "continue");
        g.run.as_mut().unwrap().credits = 5;
        g.actions(&mut options);
        assert_eq!(options[0].id, Some(g.identities[RUNNER]));
        assert_eq!(options[1].dynamic, Some("pump"));
        for phase in [Phase::ApproachIce, Phase::Inward] {
            g.phase = phase;
            assert_eq!(action(&g, "ability").id, Some(g.identities[RUNNER]));
        }
        for name in ["botulus", "daily_casts"] {
            g.deal.runner.hand[0] = id(name).unwrap();
            assert_eq!(action(&g, "ability").dynamic, Some("pump"));
        }
    }

    #[test]
    fn movement_priority_allows_pumping_but_jack_out_prompt_does_not() {
        let mut g = game(&["mayfly"]);
        play(&mut g, "play");
        assert!(action(&g, "run").server.is_some());
        g.apply(action(&g, "run")).unwrap();
        for phase in [Phase::Initiation, Phase::Movement] {
            assert_eq!(g.phase, phase);
            let pump = action(&g, "ability");
            g.apply(pump).unwrap();
            assert_eq!(g.phase, phase);
            for _ in 0..2 {
                g.apply(action(&g, "continue")).unwrap();
            }
        }
        assert_eq!(g.phase, Phase::Jack);
        let mut rows = Vec::new();
        g.actions(&mut rows);
        assert!(rows.iter().all(|a| a.dynamic.is_none()));
        g.apply(action(&g, "continue")).unwrap();
        assert_eq!(action(&g, "ability").dynamic, Some("pump"));
    }

    #[test]
    fn pump_uses_run_credits_and_offers_a_choice_if_both_sources_available() {
        let mut g = game(&["cleaver", "overclock"]);
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(g.run.as_ref().unwrap().credits, 5);
        g.credits[RUNNER] = 0;
        let a = action(&g, "ability");
        g.apply(a).unwrap();
        assert_eq!(g.run.as_ref().unwrap().credits, 3);
        assert_eq!(g.credits[RUNNER], 0);
        g.credits[RUNNER] = 1;
        g.apply(a).unwrap();
        assert_eq!(g.phase, Phase::BreakerFunding);
        assert_eq!(g.run.as_ref().unwrap().credits, 3);
        assert_eq!(g.credits[RUNNER], 1);
        let mut choices = Vec::new();
        g.actions(&mut choices);
        assert_eq!(
            choices.iter().map(|a| a.contribution).collect::<Vec<_>>(),
            vec![Some(2), Some(1)]
        );
        g.apply(choices[0]).unwrap();
        assert_eq!(g.phase, Phase::Initiation);
        assert_eq!(g.run.as_ref().unwrap().credits, 1);
        assert_eq!(g.credits[RUNNER], 1);
        g.apply(a).unwrap();
        assert_eq!(g.run.as_ref().unwrap().credits, 0);
        assert_eq!(g.credits[RUNNER], 0);
        assert!(g.apply(a).is_err());
    }

    #[test]
    fn pantograph_only_discounts_toolkit_for_an_hq_success_this_turn() {
        let source = id("pantograph").unwrap();
        let toolkit = id("penumbral_toolkit").unwrap();
        for (server, same_turn, credits, expected) in [
            ("hq", true, 0, Some(0)),
            ("archives", true, 1, Some(2)),
            ("hq", false, 1, Some(2)),
            ("hq", false, 0, None),
        ] {
            let mut g = game(&["pantograph", "penumbral_toolkit"]);
            play(&mut g, "play");
            test_success(&mut g, server).unwrap();
            g.success = true;
            if !same_turn {
                g.serial += 1;
                g.active = Side::Corp;
            }
            g.credits[RUNNER] = credits;
            // Pantograph grants one credit before checking affordability.
            assert_eq!(offers::pantograph(&mut g, source), expected.is_some());
            if let Some(cost) = expected {
                let mut menu = vec![];
                g.rig.offer.unwrap().options(&g, &mut menu);
                let pick = menu.iter().find(|a| a.id == Some(toolkit)).unwrap();
                assert_eq!(pick.credit_cost, Some(cost));
            }
            assert_eq!(g.rig.hq_success(), server == "hq");
        }
    }

    #[test]
    fn redirected_jailbreak_breaches_archives_without_a_draw() {
        let mut g = game(&["jailbreak"]);
        g.apply(action(&g, "play")).unwrap();
        g.apply(action(&g, "choice")).unwrap();
        g.run.as_mut().unwrap().server = "archives";
        g.archive(id("ontological_dependence").unwrap(), false);
        for _ in 0..7 {
            g.apply(action(&g, "continue")).unwrap();
        }
        let run = g.run.as_ref().unwrap();
        assert_eq!((g.phase, run.central, run.total), (Phase::Access, 0, 1));
        assert!(g.deal.runner.hand.is_empty());
        assert_eq!(
            run.visible_access(&g),
            Some(id("ontological_dependence").unwrap())
        );
    }

    #[test]
    fn redirected_events_do_not_trigger_on_archives() {
        for event in ["transfer_of_wealth", "joy_ride", "jailbreak", "tailgate"] {
            let mut g = game(&[]);
            let credits = g.credits;
            let mut menu = Vec::new();
            g.actions(&mut menu);
            g.apply(
                *menu
                    .iter()
                    .find(|a| a.kind == "run" && a.server == Some("archives"))
                    .unwrap(),
            )
            .unwrap();
            g.resolving = Some(id(event).unwrap());
            test_success(&mut g, "archives").unwrap();
            assert_eq!((g.credits, g.tags), (credits, 0));
            assert!(!crate::reactions::resolving(&g, "success"));
            assert!(g.deal.runner.hand.is_empty());
            assert_eq!(g.run.as_ref().unwrap().central, 0);
        }
    }

    #[test]
    fn success_counters_and_offers_use_turn_history() {
        let mut g = game(&["leech", "carmen", "time_bomb", "deep_dive"]);
        play(&mut g, "play");
        assert_eq!(action(&g, "play").credit_cost, Some(5));
        let mut offers = Vec::new();
        crate::menu::hand_options(&g, &mut offers);
        assert_eq!(offers.len(), 1);
        test_success(&mut g, "rd").unwrap();
        g.success = true;
        assert_eq!(action(&g, "play").credit_cost, Some(3));
        offers.clear();
        crate::menu::hand_options(&g, &mut offers);
        assert_eq!(offers.len(), 2);
        test_success(&mut g, "hq").unwrap();
        test_success(&mut g, "archives").unwrap();
        assert_eq!(g.rig.projection()[0]["counters"]["virus"], 3);
        offers.clear();
        crate::menu::hand_options(&g, &mut offers);
        assert_eq!(offers.len(), 3);
        g.rig.purge();
        assert_eq!(g.rig.projection()[0]["counters"]["virus"], 0);
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.serial += 1;
        g.clicks[0] = 3;
        g.deal.corp.hand = vec![
            id("public_trail").unwrap(),
            id("digital_rights_management").unwrap(),
        ];
        offers.clear();
        crate::menu::hand_options(&g, &mut offers);
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].id, Some(id("public_trail").unwrap()));
    }

    #[test]
    fn console_stores_credits_and_combined_run_triggers_require_ordering() {
        let mut g = game(&["pennyshaver", "leech"]);
        play(&mut g, "play");
        test_success(&mut g, "archives").unwrap();
        assert_eq!(g.rig.projection()[0]["counters"]["credit"], 1);
        play(&mut g, "ability");
        assert_eq!(g.credits[RUNNER], 19);
        assert_eq!(g.rig.projection()[0]["counters"]["credit"], 0);
        play(&mut g, "play");
        g.apply(action(&g, "run")).unwrap();
        for _ in 0..7 {
            g.apply(action(&g, "continue")).unwrap();
        }
        assert_eq!(g.phase, Phase::Trigger);
        assert!(g.rig.hq_success());
        assert_eq!(g.rig.pieces[1].virus, None);
        let mut rows = vec![];
        g.actions(&mut rows);
        assert_eq!(rows[0].trigger, Some("success"));
        assert_eq!(rows[0].rig, Some(0));
        assert_eq!(rows[1].rig, Some(1));
        g.apply(rows[1]).unwrap();
        assert_eq!(g.rig.pieces[0].credit, 1);
        assert_eq!(g.rig.pieces[1].virus, Some(1));
        assert_eq!(g.phase, Phase::Access);
    }

    #[test]
    fn dewi_orders_even_an_inactive_trigger_and_checks_full_memory_at_resolution() {
        let mut g = game(&["jailbreak"]);
        g.identities[1] = id(crate::identity::DEWI).unwrap();
        g.apply(action(&g, "play")).unwrap();
        g.apply(action(&g, "choice")).unwrap();
        for _ in 0..7 {
            g.apply(action(&g, "continue")).unwrap();
        }
        let mut menu = vec![];
        g.actions(&mut menu);
        assert_eq!(menu.len(), 2);
        assert_eq!(menu[0].id, Some(g.identities[1]));
        g.apply(menu[1]).unwrap();
        assert_eq!((g.phase, g.deal.runner.hand.len()), (Phase::Access, 1));

        let mut g = game(&["cleaver", "carmen", "unity", "gauss"]);
        g.identities[1] = id(crate::identity::DEWI).unwrap();
        g.clicks[1] = 5;
        play(&mut g, "play");
        for _ in 0..3 {
            g.apply(action(&g, "play")).unwrap();
            play(&mut g, "choice");
        }
        assert_eq!(g.rig.memory(), g.rig.max_memory());
        g.apply(action(&g, "run")).unwrap();
        for _ in 0..7 {
            g.apply(action(&g, "continue")).unwrap();
        }
        assert_eq!(g.phase, Phase::Identity);
        let before = g.credits[1];
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!((g.phase, g.credits[1]), (Phase::Access, before + 1));
    }

    #[test]
    fn marked_hq_orders_virtuoso_and_jailbreak_bonus_waits_for_the_class_act() {
        let mut g = game(&["virtuoso", "leech", "the_class_act", "jailbreak"]);
        g.identities[RUNNER] = id("nyusha_sable_sintashta_symphonic_prodigy").unwrap();
        g.identity.mark = Some("hq");
        for _ in 0..3 {
            play(&mut g, "play");
        }
        g.apply(action(&g, "play")).unwrap();
        let mut rows = Vec::new();
        g.actions(&mut rows);
        g.apply(*rows.iter().find(|a| a.mode == Some("hq")).unwrap())
            .unwrap();
        for _ in 0..7 {
            g.apply(action(&g, "continue")).unwrap();
        }
        g.actions(&mut rows);
        assert_eq!(
            rows.iter().map(|a| a.id.unwrap()).collect::<Vec<_>>(),
            [
                g.identities[RUNNER],
                id("virtuoso").unwrap(),
                id("leech").unwrap(),
                id("jailbreak").unwrap()
            ]
        );
        assert!(rows.iter().all(|a| a.trigger == Some("success")));
        let clicks = g.clicks[RUNNER];
        assert_eq!(g.run.as_ref().unwrap().central, 1);
        g.apply(rows[3]).unwrap();
        assert_eq!(focus_id(&g), id("the_class_act").ok());
        assert_eq!(g.run.as_ref().unwrap().central, 1);
        assert!(g.deal.runner.hand.is_empty());
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.deal.runner.hand.len(), 1);
        assert_eq!(g.run.as_ref().unwrap().central, 2);
        g.apply(rows[1]).unwrap();
        assert_eq!(g.run.as_ref().unwrap().central, 3);
        assert!(g.run.as_ref().unwrap().virtuoso.is_none());
        assert_eq!(g.clicks[RUNNER], clicks);
        g.apply(rows[0]).unwrap();
        assert_eq!(g.phase, Phase::Access);
        assert_eq!(g.clicks[RUNNER], clicks + 1);
        assert_eq!(g.rig.pieces[1].virus, Some(1));
        assert_eq!(g.run.as_ref().unwrap().total, 3);
    }

    #[test]
    fn jailbreak_draw_waits_for_its_turn_in_the_success_queue() {
        let mut g = game(&["pennyshaver", "leech", "jailbreak"]);
        play(&mut g, "play");
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        g.apply(action(&g, "choice")).unwrap();
        for _ in 0..7 {
            g.apply(action(&g, "continue")).unwrap();
        }
        assert!(g.deal.runner.hand.is_empty());
        assert!(g.visible_hand(Side::Corp).all(|h| h.is_none()));
        let mut rows = Vec::new();
        g.actions(&mut rows);
        assert_eq!(rows.len(), 3);
        let event = rows[2];
        assert_eq!(
            (event.other, event.trigger, event.id),
            (Some(0), Some("success"), Some(id("jailbreak").unwrap()))
        );
        let mut delayed = g.clone();
        delayed.apply(rows[0]).unwrap();
        assert!(delayed.deal.runner.hand.is_empty());
        assert_eq!(delayed.rig.pieces[0].credit, 1);
        assert_eq!(delayed.phase, Phase::Trigger);
        g.apply(event).unwrap();
        assert_eq!(g.deal.runner.hand.len(), 1);
        assert!(g.apply(event).is_err());
        g.actions(&mut rows);
        assert_eq!(rows.len(), 2);
        g.apply(rows[1]).unwrap();
        assert_eq!(g.phase, Phase::Access);
        assert_eq!(g.run.as_ref().unwrap().total, 2);
        assert_eq!(g.deal.runner.hand.len(), 1);
        assert_eq!(g.rig.pieces[0].credit, 1);
        assert_eq!(g.rig.pieces[1].virus, Some(1));
    }

    #[test]
    fn run_end_prompts_resume_in_order_after_a_program_leaves_play() {
        let mut g = game(&["mayfly", "conduit", "conduit"]);
        play(&mut g, "play");
        for _ in 0..2 {
            g.apply(action(&g, "play")).unwrap();
            play(&mut g, "choice");
        }
        g.deal.corp.deck = vec![id("hedge_fund").unwrap(); 3];
        g.apply(action(&g, "ability")).unwrap();
        // Model a prior break on the same run. The flag survives movement.
        g.run
            .as_mut()
            .unwrap()
            .trash_at_run_end
            .push(g.rig.pieces[0].target());
        to_access(&mut g);
        g.apply(action(&g, "choice")).unwrap();
        let mut rows = Vec::new();
        g.actions(&mut rows);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].trigger, Some("runEnd"));
        assert_eq!(trigger_phase(&g), "run-end");
        g.apply(rows[0]).unwrap();
        assert_eq!(g.phase, Phase::Trigger);
        assert_eq!(g.discard[1], vec![id("mayfly").unwrap()]);
        g.actions(&mut rows);
        assert_eq!((rows[0].rig, rows[1].rig), (Some(0), Some(1)));
        g.apply(rows[1]).unwrap();
        assert_eq!(choice_slot(&g), Some(1));
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(choice_slot(&g), Some(0));
        g.actions(&mut rows);
        g.apply(rows[1]).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert!(g.run.is_none());
        assert_eq!(g.rig.pieces[0].virus, None);
        assert_eq!(g.rig.pieces[1].virus, Some(1));
    }

    #[test]
    fn optimizer_discount_stacks_until_first_program_then_manual_review() {
        let mut g = game(&["dzmz_optimizer", "dzmz_optimizer", "carmen", "cleaver"]);
        play(&mut g, "play");
        play(&mut g, "play");
        assert_eq!(g.rig.max_memory(), 6);
        assert_eq!(action(&g, "play").credit_cost, Some(3));
        play(&mut g, "play");
        assert_eq!(g.rig.memory(), 1);
        assert_eq!(g.rig.projection()[2], json!({"id":"carmen", "strength":2}));
        assert!(g.rig.limit_used(&g.rig.pieces[0], g.serial));
        let next = action(&g, "play");
        assert_eq!(next.credit_cost, Some(3));
        g.apply(next).unwrap();
        assert_eq!(g.phase, Phase::Program);
        assert_eq!(g.rig.program_focus(), json!({"id":"cleaver"}));
        assert!(g.deal.runner.hand.is_empty());
        assert_eq!((g.clicks[RUNNER], g.credits[RUNNER]), (0, 13));
        let mut rows = Vec::new();
        g.actions(&mut rows);
        assert_eq!(rows, vec![select(2, &g.rig.pieces[2]), decline()]);
        assert!(g.apply(select(0, &g.rig.pieces[0])).is_err());
        g.apply(rows[1]).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.rig.program_id(), None);
        assert_eq!(g.rig.memory(), 2);
        assert_eq!(g.credits[RUNNER], 10);
        assert!(g.discard[RUNNER].is_empty());
    }

    #[test]
    fn insufficient_memory_requires_trash_then_allows_stopping_without_reindexing() {
        let mut g = game(&["mayfly", "mayfly", "mayfly"]);
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        play(&mut g, "choice");
        g.rig.pieces[1].advancement = 2;
        g.apply(action(&g, "play")).unwrap();
        let mut rows = Vec::new();
        g.actions(&mut rows);
        assert_eq!(
            rows,
            vec![select(0, &g.rig.pieces[0]), select(1, &g.rig.pieces[1])]
        );
        assert!(g.apply(decline()).is_err());
        let first = rows[0];
        g.apply(first).unwrap();
        assert!(g.apply(first).is_err());
        assert!(g.discard[RUNNER].is_empty());
        assert_eq!(g.rig.memory(), 4);
        assert_eq!(g.credits[RUNNER], 18);
        g.actions(&mut rows);
        assert_eq!(rows, vec![select(1, &g.rig.pieces[1]), decline()]);
        g.apply(rows[1]).unwrap();
        assert_eq!(g.discard[RUNNER], vec![id("mayfly").unwrap()]);
        assert_eq!(g.rig.projection()[0]["counters"]["advancement"], 2);
        assert_eq!(g.rig.pieces[1].advancement, 0);
        assert_eq!((g.rig.memory(), g.credits[RUNNER]), (4, 17));
    }

    #[test]
    fn selecting_all_programs_resolves_in_chosen_order_without_an_extra_prompt() {
        let mut g = game(&["unity", "cleaver", "mayfly"]);
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        play(&mut g, "choice");
        g.apply(action(&g, "play")).unwrap();
        g.apply(select(1, &g.rig.pieces[1])).unwrap();
        assert_eq!(g.phase, Phase::Program);
        g.apply(action(&g, "select")).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(
            g.discard[RUNNER],
            vec![id("cleaver").unwrap(), id("unity").unwrap()]
        );
        assert_eq!(g.rig.projection(), json!([{"id":"mayfly", "strength":1}]));
    }

    #[test]
    fn klevetnik_hides_both_paid_modes_and_restores_their_rig_order() {
        let mut g = game(&["no_free_lunch", "stoneship_chart_room"]);
        play(&mut g, "play");
        g.apply(action(&g, "play")).unwrap();
        g.tags = 1;
        let stale = action(&g, "ability");
        mute(&mut g, 0).unwrap();
        let modes = |g: &Game| {
            let mut menu = vec![];
            g.actions(&mut menu);
            menu.into_iter()
                .filter_map(|a| a.ability_mode)
                .collect::<Vec<_>>()
        };
        assert_eq!(modes(&g), ["draw"]);
        assert!(pay(&mut g, stale).is_err());
        assert_eq!(g.rig.pieces.len(), 2);
        g.serial += 2;
        assert_eq!(modes(&g), ["gain", "remove-tag", "draw"]);
    }

    #[test]
    fn klevetnik_keeps_virus_history_and_does_not_silence_other_install_listeners() {
        let mut g = game(&["the_nihilist", "environmental_testing", "leech"]);
        play(&mut g, "play");
        play(&mut g, "play");
        mute(&mut g, 0).unwrap();
        play(&mut g, "play");
        assert_eq!(g.rig.first_virus, Some(g.serial));
        assert_eq!(g.rig.pieces[0].virus.unwrap_or(0), 0);
        assert_eq!(g.rig.pieces[1].power, Some(1));
    }

    #[test]
    fn klevetnik_suppresses_both_the_scoring_cost_and_the_score_trigger() {
        let mut g = game(&[
            "word_on_the_street",
            "daeg_first_net_cat",
            "juli_moreira_lee",
        ]);
        for _ in 0..3 {
            play(&mut g, "play");
        }
        mute(&mut g, 0).unwrap();
        let points = g.points;
        g.serial += 1;
        g.active = Side::Corp;
        g.side = Side::Corp;
        companions::before_score(&mut g);
        assert_eq!(g.points, points);
        assert!(g.scored[0].is_empty());
        g.scored[0].push(id("offworld_office").unwrap());
        companions::after_score(&mut g).unwrap();
        assert_eq!(g.phase, Phase::RigChoice);
        assert_eq!(g.rig.charge.unwrap().0, id("daeg_first_net_cat").unwrap());
        assert_eq!(g.rig.pieces[0].id, id("word_on_the_street").unwrap());
    }

    #[test]
    fn klevetnik_preserves_the_first_hardware_use_even_with_a_blank_listener() {
        let mut g = game(&["the_back"]);
        play(&mut g, "play");
        credits::hardware_used(&mut g).unwrap();
        assert_eq!(g.rig.hardware_in_run, None);
        assert_eq!(g.rig.pieces[0].power, None);
        g.apply(action(&g, "run")).unwrap();
        mute(&mut g, 0).unwrap();
        credits::hardware_used(&mut g).unwrap();
        assert_eq!(g.rig.hardware_in_run, Some(g.serial));
        assert_eq!(g.rig.pieces[0].power, None);
        g.serial += 2;
        credits::hardware_used(&mut g).unwrap();
        credits::hardware_used(&mut g).unwrap();
        assert_eq!(g.rig.pieces[0].power, Some(1));
    }

    #[test]
    fn klevetnik_suppresses_passives_without_erasing_the_turn_history() {
        let mut g = game(&["verbal_plasticity", "valentina_ferreira_carvalho"]);
        play(&mut g, "play");
        play(&mut g, "play");
        mute(&mut g, 0).unwrap();
        mute(&mut g, 1).unwrap();
        let before = g.credits[RUNNER];
        untag::resolve(&mut g, untag::Resume::Window(Phase::Response)).unwrap();
        assert_eq!(g.credits[RUNNER], before);
        assert_eq!(basic_draw(&mut g), 1);
        assert_eq!(g.rig.basic_draw, Some(g.serial));
        g.serial += 2;
        untag::resolve(&mut g, untag::Resume::Window(Phase::Response)).unwrap();
        assert_eq!(g.credits[RUNNER], before + 1);
        assert_eq!(basic_draw(&mut g), 2);
    }

    #[test]
    fn klevetnik_suspends_julis_click_refund_without_spending_power() {
        let mut g = game(&["juli_moreira_lee", "telework_contract"]);
        play(&mut g, "play");
        play(&mut g, "play");
        mute(&mut g, 0).unwrap();
        play(&mut g, "ability");
        assert_eq!(g.rig.first_resource, Some(g.serial));
        assert_eq!((g.clicks[RUNNER], g.rig.pieces[0].power), (1, Some(4)));

        g.serial += 2;
        g.clicks[RUNNER] = 4;
        play(&mut g, "ability");
        assert_eq!((g.clicks[RUNNER], g.rig.pieces[0].power), (4, Some(3)));
    }

    #[test]
    fn klevetnik_preserves_counter_balances_and_suppresses_only_the_chosen_copy() {
        let mut g = game(&["penumbral_toolkit", "side_hustle", "side_hustle"]);
        for _ in 0..3 {
            play(&mut g, "play");
        }
        mute(&mut g, 0).unwrap();
        mute(&mut g, 1).unwrap();
        let mut next = g.clone();
        g.apply(action(&g, "run")).unwrap();
        assert_eq!(g.phase, Phase::Initiation);
        assert_eq!(g.rig.pieces[1].credit, 1);
        assert_eq!(g.rig.pieces[2].credit, 2);
        assert_eq!(g.rig.pieces[0].credit, 4);
        assert_eq!(credits::installed(&g, credits::Purpose::StealthProgram), 0);
        next.serial += 2;
        next.apply(action(&next, "run")).unwrap();
        assert!(crate::reactions::ordering(&next));
        assert_eq!(action(&next, "choice").trigger, Some("runStart"));
        assert_eq!(
            credits::installed(&next, credits::Purpose::StealthProgram),
            4
        );
    }

    #[test]
    fn klevetnik_suppresses_tagged_breach_and_trash_modifiers_independently() {
        let mut g = game(&["manuel_lattes_de_moura", "pretty_mary_da_silva"]);
        play(&mut g, "play");
        play(&mut g, "play");
        g.tags = 1;
        g.points[1] = 3;
        let mut menu = vec![];
        g.actions(&mut menu);
        let run = *menu
            .iter()
            .find(|a| a.kind == "run" && a.server == Some("rd"))
            .unwrap();
        for (target, accesses) in [(0, 1), (1, 2)] {
            let mut branch = g.clone();
            mute(&mut branch, target).unwrap();
            assert_eq!(tags::trash_cost(&branch, 0), usize::from(target != 0));
            branch.apply(run).unwrap();
            to_access(&mut branch);
            assert_eq!(branch.run.as_ref().unwrap().total, accesses);
        }
        mute(&mut g, 1).unwrap();
        g.serial += 2;
        g.apply(run).unwrap();
        for _ in 0..7 {
            g.apply(action(&g, "continue")).unwrap();
        }
        assert_eq!(g.phase, Phase::RigChoice);
        g.apply(action(&g, "choice")).unwrap();
        assert_eq!(g.run.as_ref().unwrap().total, 3);
    }

    #[test]
    fn klevetnik_delays_only_the_targeted_daily_casts_final_payment() {
        let mut g = game(&["daily_casts", "daily_casts"]);
        for i in 0..2 {
            play(&mut g, "play");
            g.rig.pieces[i].credit = 2;
        }
        g.serial += 1;
        g.active = Side::Corp;
        let before = g.credits[RUNNER];
        mute(&mut g, 1).unwrap();
        assert_eq!(g.credits[RUNNER], before + 2);

        g.serial += 1;
        g.active = Side::Runner;
        test_runner_start(&mut g).unwrap();
        assert_eq!(g.credits[RUNNER], before + 4);
        assert_eq!(g.discard[RUNNER], [id("daily_casts").unwrap()]);
        assert_eq!(g.rig.pieces.len(), 1);
        assert!(muted(&g, 0));
        assert_eq!(g.rig.pieces[0].credit, 2);

        g.serial += 2;
        test_runner_start(&mut g).unwrap();
        assert_eq!(g.credits[RUNNER], before + 6);
        assert!(g.rig.pieces.is_empty());
        assert_eq!(g.discard[RUNNER], [id("daily_casts").unwrap(); 2]);
    }

    #[test]
    fn klevetnik_tracks_one_copy_until_the_end_of_the_next_corp_turn() {
        let mut g = game(&["telework_contract", "telework_contract"]);
        play(&mut g, "play");
        play(&mut g, "play");
        let before = g.credits[RUNNER];
        mute(&mut g, 1).unwrap();
        assert_eq!(g.credits[RUNNER], before + 2);
        assert!(!muted(&g, 0) && muted(&g, 1));
        let stale = action(&g, "ability");
        trash_source(&mut g, 0);
        assert!(muted(&g, 0));
        assert!(g.apply(stale).is_err());
        g.serial += 1;
        assert!(muted(&g, 0));
        g.serial += 1;
        assert!(!muted(&g, 0));
        assert_eq!(action(&g, "ability").rig, Some(0));
    }

    #[test]
    fn telework_limit_is_per_copy_and_final_payment_trashes_only_that_copy() {
        let mut g = game(&["telework_contract", "telework_contract"]);
        play(&mut g, "play");
        play(&mut g, "play");
        assert_eq!(action(&g, "ability").rig, Some(0));
        play(&mut g, "ability");
        assert_eq!(action(&g, "ability").rig, Some(1));
        for serial in [4, 6] {
            g.serial = serial;
            g.clicks[RUNNER] = 4;
            play(&mut g, "ability");
        }
        assert_eq!(g.credits[RUNNER], 27);
        assert_eq!(g.discard[RUNNER], vec![id("telework_contract").unwrap()]);
        assert_eq!(
            g.rig.projection(),
            json!([{"id":"telework_contract","counters":{"credit":9}}])
        );
    }

    #[test]
    fn first_basic_draw_counts_even_before_install_and_unique_cards_replace() {
        let mut g = game(&["verbal_plasticity", "verbal_plasticity"]);
        play(&mut g, "draw");
        play(&mut g, "play");
        play(&mut g, "play");
        assert_eq!(g.rig.pieces.len(), 1);
        assert_eq!(g.discard[RUNNER], vec![id("verbal_plasticity").unwrap()]);
        let before = g.deal.runner.deck.len();
        play(&mut g, "draw");
        assert_eq!(g.deal.runner.deck.len(), before - 1);
        g.serial += 2;
        g.clicks[RUNNER] = 4;
        play(&mut g, "draw");
        assert_eq!(g.deal.runner.deck.len(), before - 3);
    }

    #[test]
    fn smartware_pays_at_runner_start_and_multiple_triggers_require_ordering() {
        let mut g = game(&["smartware_distributor", "smartware_distributor"]);
        play(&mut g, "play");
        play(&mut g, "ability");
        play(&mut g, "play");
        g.serial += 2;
        g.phase = Phase::Start;
        g.clicks[RUNNER] = 4;
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        assert_eq!(g.credits[RUNNER], 21);
        assert_eq!(g.rig.pieces[0].credit, 2);
        let mut abilities = Vec::new();
        options(&g, &mut abilities);
        activate(&mut g, abilities[1]).unwrap();
        g.serial += 2;
        g.phase = Phase::Start;
        for _ in 0..2 {
            g.apply(action(&g, "continue")).unwrap();
        }
        assert_eq!(g.phase, Phase::Trigger);
        assert_eq!(g.credits[RUNNER], 21);
        let mut rows = Vec::new();
        g.actions(&mut rows);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (rows[0].trigger, rows[0].purpose),
            (Some("turnStart"), Some("order"))
        );
        assert_eq!((rows[0].rig, rows[1].rig), (Some(0), Some(1)));
        g.apply(rows[1]).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.credits[RUNNER], 23);
        assert_eq!((g.rig.pieces[0].credit, g.rig.pieces[1].credit), (1, 2));
    }
}
