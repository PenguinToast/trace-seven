//! Native Runner installations, click actions, triggers and paid windows.
use crate::catalog::{Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use serde_json::{Value, json};

mod economy;
pub(crate) mod programs;
pub use economy::event;

#[derive(Clone, Debug)]
pub struct Installed {
    pub id: CardId,
    pub installed: u32,
    pub credit: i16,
    pub advancement: u8,
    pub virus: Option<u16>,
    pub power: Option<u16>,
    pub used: Option<u32>,
    pub(crate) trash_at_run_end: bool,
}

#[derive(Clone, Debug)]
struct PendingProgram {
    id: CardId,
    cost: i16,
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
        if card(g.rig.pieces[i].id).kind != Kind::Program || self.trash.contains(&i) {
            return false;
        }
        card(self.id).id != "principia"
            || principia_minimum(g, self.id, &self.trash, Some(i)) <= g.credits[RUNNER]
    }

    fn has_target(&self, g: &Game) -> bool {
        (0..g.rig.pieces.len()).any(|i| self.eligible(g, i))
    }
}

#[derive(Default, Clone, Debug)]
pub struct Rig {
    pub pieces: Vec<Installed>,
    pub(crate) pending_break: Option<crate::breakers::PendingBreak>,
    pub(crate) sole_breaker: Option<usize>,
    run_source: Option<usize>,
    conduit_at_end: Option<usize>,
    triggers: Vec<Trigger>,
    ending_run: bool,
    starting_run: bool,
    successful_rd: bool,
    pending: Option<PendingProgram>,
    grip_trash: Vec<usize>,
    first_program: Option<u32>,
    trashed_program: Option<u32>,
    basic_draw: Option<u32>,
    az_discount: Option<u32>,
    companion: Option<u32>,
    first_success: Option<u32>,
    pub successful_centrals: u8,
    attempted_centrals: u8,
    pub stole: bool,
    pub trashed: bool,
}

#[derive(Clone, Copy, Debug)]
enum Trigger {
    Installed(usize),
    Event,
    Zahya,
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

impl Rig {
    pub fn note_run(&mut self, server: &str) {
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

    pub fn hand_limit(&self) -> usize {
        5 + self
            .pieces
            .iter()
            .filter(|p| card(p.id).id == "t400_memory_diamond")
            .count()
    }

    pub fn max_memory(&self) -> u8 {
        4 + self
            .pieces
            .iter()
            .map(|p| match card(p.id).id.as_str() {
                "pennyshaver" | "dzmz_optimizer" | "t400_memory_diamond" => 1,
                "keiko" => 2,
                _ => 0,
            })
            .sum::<u8>()
    }

    pub fn has_kind(&self, kind: Kind) -> bool {
        self.pieces.iter().any(|p| card(p.id).kind == kind)
    }

    pub fn program_id(&self) -> Option<CardId> {
        self.pending.as_ref().map(|p| p.id)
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
                if p.credit > 0 || (p.used.is_some() && !matches!(c.kind, Kind::Program)) {
                    row["counters"] = json!({"credit": p.credit});
                }
                if let Some(virus) = p.virus {
                    row["counters"]["virus"] = json!(virus);
                }
                if let Some(power) = p.power {
                    row["counters"]["power"] = json!(power);
                }
                if p.advancement > 0 {
                    row["counters"]["advancement"] = json!(p.advancement);
                }
                row
            })
            .collect()
    }

    pub fn limit_used(&self, p: &Installed, serial: u32) -> bool {
        match card(p.id).id.as_str() {
            "telework_contract" | "abaasy" | "bukhgalter" | "makler" => p.used == Some(serial),
            "dzmz_optimizer" => self.first_program == Some(serial),
            "verbal_plasticity" => self.basic_draw == Some(serial),
            "keiko" => self.companion == Some(serial),
            "dreamnet" => self.first_success == Some(serial),
            _ => false,
        }
    }
}

const RUNNER: usize = Side::Runner as usize;

pub fn run_start(g: &mut Game) -> Result<(), &'static str> {
    for (i, p) in g.rig.pieces.iter().enumerate() {
        if card(p.id).id == "side_hustle" {
            g.rig.triggers.push(Trigger::Installed(i));
        }
    }
    g.rig.starting_run = g.rig.triggers.len() > 1;
    advance_triggers(g)
}

fn az_applies(g: &Game, id: CardId) -> bool {
    let c = card(id);
    card(g.identities[RUNNER]).id == "az_mccaffrey_mechanical_prodigy"
        && (c.kind == Kind::Hardware || c.subtypes.iter().any(|s| s == "job" || s == "connection"))
}

pub fn price(g: &Game, id: CardId) -> i16 {
    let c = card(id);
    let mut cost = c.cost.unwrap_or(0);
    if c.id == "penumbral_toolkit" && g.rig.hq_success() {
        cost -= 2;
    }
    if c.kind == Kind::Program {
        if c.id == "carmen" && g.success {
            cost -= 2;
        }
        for p in &g.rig.pieces {
            let installed = card(p.id);
            if installed.id == "dzmz_optimizer" && g.rig.first_program != Some(g.serial) {
                cost -= 1;
            }
            if c.id == "principia" && installed.subtypes.iter().any(|s| s == "icebreaker") {
                cost -= 1;
            }
        }
    } else if g.rig.az_discount != Some(g.serial) && az_applies(g, id) {
        cost -= 1;
    }
    cost.max(0)
}

// Each retained icebreaker is worth exactly one credit. Keeping the smallest
// ones first maximizes that discount within the available memory. No supported
// program contributes installation credits or additional memory of its own.
fn principia_minimum(g: &Game, id: CardId, removed: &[usize], next: Option<usize>) -> i16 {
    let mut cost = card(id).cost.unwrap();
    let mut free = g.rig.max_memory() - card(id).memory.unwrap();
    let mut sizes = Vec::new();
    for (i, p) in g.rig.pieces.iter().enumerate() {
        let print = card(p.id);
        if print.id == "dzmz_optimizer" && g.rig.first_program != Some(g.serial) {
            cost -= 1;
        }
        if Some(i) != next
            && !removed.contains(&i)
            && print.subtypes.iter().any(|s| s == "icebreaker")
        {
            sizes.push(print.memory.unwrap_or(0));
        }
    }
    sizes.sort_unstable();
    for size in sizes {
        if size > free {
            break;
        }
        free -= size;
        cost -= 1;
    }
    cost.max(0)
}

pub fn can_install(g: &Game, id: CardId) -> bool {
    can_pay_install(g, id, g.credits[RUNNER])
}

fn can_pay_install(g: &Game, id: CardId, available: i16) -> bool {
    let c = card(id);
    if c.memory.is_some_and(|n| n > g.rig.max_memory()) {
        return false;
    }
    // Ordinary installs and mid-run installation quotes share the host check.
    if matches!(
        c.id.as_str(),
        "chisel"
            | "botulus"
            | "tranquilizer"
            | "hush"
            | "flux_capacitor"
            | "monkeywrench"
            | "saci"
            | "living_mural"
            | "pichacao"
            | "slap_vandal"
            | "physarum_entangler"
            | "chromatophores"
            | "stowaway"
    ) && g.servers.ice_count() == 0
    {
        return false;
    }
    let minimum = if c.id == "principia" {
        principia_minimum(g, id, &[], None)
    } else {
        price(g, id)
    };
    minimum <= available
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
    let c = card(id);
    let credit = match c.id.as_str() {
        "telework_contract" => 9,
        "red_team" => 12,
        "daily_casts" => 8,
        "side_hustle" => 1,
        "docklands_pass"
        | "t400_memory_diamond"
        | "dr_nuka_vrolyck"
        | "fermenter"
        | "gourmand"
        | "rezeki"
        | "coalescence"
        | "self_modifying_code"
        | "simulchip"
        | "gachapon"
        // No supported installed cards supply spendable hosted credits.
        | "the_twinning"
        | "pennyshaver"
        | "keiko"
        | "dreamnet"
        | "friend_of_a_friend"
        | "rent_rioters"
        | "smartware_distributor"
        | "verbal_plasticity"
        | "dzmz_optimizer"
        | "leech"
        | "conduit" => 0,
        _ if programs::interface(g, id).is_some() => 0,
        _ => return Err("Unimplemented Runner install"),
    };
    let cost = price(g, id);
    if g.clicks[RUNNER] == 0 || !can_install(g, id) || a.credit_cost != Some(cost) {
        return Err("Unaffordable or stale Runner install");
    }
    if c.id == "pennyshaver"
        && g.rig.pieces.iter().any(|p| card(p.id).id == "keiko")
        && g.rig.memory() >= g.rig.max_memory()
    {
        return Err("Unsupported memory overflow after console replacement");
    }
    g.deal.runner.hand.remove(slot);
    g.clicks[RUNNER] -= 1;
    // Even with enough free MU, manual timing offers the opportunity to
    // trash installed programs. Only the click is paid before that decision.
    let pending = PendingProgram {
        id,
        cost,
        trash: Vec::new(),
    };
    if c.kind == Kind::Program && pending.has_target(g) {
        g.rig.pending = Some(pending);
        g.phase = Phase::Program;
    } else {
        place(g, id, cost, credit);
    }
    Ok(())
}

fn place(g: &mut Game, id: CardId, cost: i16, credit: i16) {
    let c = card(id);
    g.credits[RUNNER] -= cost;
    if c.kind == Kind::Program {
        g.rig.first_program = Some(g.serial);
    }
    if az_applies(g, id) {
        g.rig.az_discount = Some(g.serial);
    }
    if c.id == "keiko" && g.rig.companion.replace(g.serial) != Some(g.serial) {
        // Keiko sees its own installation. It is the only supported companion.
        g.credits[RUNNER] += 1;
    }
    let console = |id| card(id).subtypes.iter().any(|s| s == "console");
    if let Some(i) = g
        .rig
        .pieces
        .iter()
        .position(|p| (c.unique && p.id == id) || (console(id) && console(p.id)))
    {
        trash_source(g, i);
    }
    g.rig.pieces.push(Installed {
        id,
        installed: g.serial,
        credit,
        advancement: 0,
        virus: match c.id.as_str() {
            "fermenter" => Some(1),
            "hantu" => Some(2),
            _ => None,
        },
        power: match c.id.as_str() {
            "dr_nuka_vrolyck" | "coalescence" => Some(2),
            "propeller" => Some(4),
            "revolver" => Some(6),
            _ => None,
        },
        used: None,
        trash_at_run_end: false,
    });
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
    let Some(pending) = &g.rig.pending else {
        return;
    };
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
    let pending = g.rig.pending.as_ref().ok_or("Missing program install")?;
    if let Some(i) = a.rig {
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

    let mut pending = g.rig.pending.take().unwrap();
    // Keep the selected heap order, removing only after the last decision.
    for &i in &pending.trash {
        g.discard[RUNNER].push(g.rig.pieces[i].id);
        g.rig.trashed_program = Some(g.serial);
    }
    pending.trash.sort_unstable();
    for &i in pending.trash.iter().rev() {
        g.rig.pieces.remove(i);
    }
    let cost = if card(pending.id).id == "principia" {
        price(g, pending.id)
    } else {
        pending.cost
    };
    place(g, pending.id, cost, 0);
    g.phase = Phase::Response;
    Ok(())
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    if g.side != Side::Runner || g.clicks[RUNNER] == 0 {
        return;
    }
    for (index, p) in g.rig.pieces.iter().enumerate() {
        let action = Action {
            kind: "ability",
            id: Some(p.id),
            rig: Some(index),
            ..Action::default()
        };
        let available = match card(p.id).id.as_str() {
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
fn pump(g: &Game, slot: usize, p: &Installed) -> Option<Action> {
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
    let price = crate::breakers::pump_price(g, p.id)?;
    let available = g.credits[RUNNER] + g.run.as_ref().map_or(0, |r| r.credits);
    (available >= price).then_some(Action {
        credit_cost: Some(price),
        ..base
    })
}

// Identity abilities precede abilities on the rig. Arissana cannot already
// have been used in a reachable position until resolution is supported.
pub fn arissana(g: &Game, out: &mut Vec<Action>) {
    let Some(run) = &g.run else { return };
    let id = g.identities[RUNNER];
    if g.side == Side::Runner
        && g.phase.window().is_some()
        && card(id).id == "arissana_rocha_nahu_street_artist"
        && g.hand(Side::Runner).iter().any(|&p| {
            card(p).kind == Kind::Program && can_pay_install(g, p, g.credits[RUNNER] + run.credits)
        })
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
        if let Some(a) = paid_ability(g, i, p) {
            out.push(a);
        }
    }
    for (i, p) in g.rig.pieces.iter().enumerate() {
        if let Some(a) = pump(g, i, p) {
            out.push(a);
        }
    }
}

pub(crate) fn paid_ability(g: &Game, slot: usize, p: &Installed) -> Option<Action> {
    let legal = match card(p.id).id.as_str() {
        "coalescence" => g.active == Side::Runner && p.power.unwrap_or(0) > 0,
        "self_modifying_code" => {
            !g.deal.runner.deck.is_empty()
                && g.credits[RUNNER] + g.run.as_ref().map_or(0, |r| r.credits) >= 2
        }
        "gachapon" => !g.deal.runner.deck.is_empty(),
        "simulchip" => g.rig.trashed_program == Some(g.serial) || g.rig.has_kind(Kind::Program),
        _ => false,
    };
    legal.then_some(Action {
        kind: "ability",
        id: Some(p.id),
        rig: Some(slot),
        ..Action::default()
    })
}

pub fn pay(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = a.rig.ok_or("Missing paid ability slot")?;
    let p = g.rig.pieces.get(slot).ok_or("Invalid paid ability slot")?;
    if g.side != Side::Runner || g.phase.window().is_none() {
        return Err("Wrong Runner paid window");
    }
    if paid_ability(g, slot, p) == Some(a) {
        if card(p.id).id == "simulchip" {
            return Err("Unsupported Simulchip installation from heap");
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
        crate::breakers::outside_pump(g, slot);
    }
    Ok(())
}

pub fn activate(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = a.rig.ok_or("Missing rig slot")?;
    let p = g.rig.pieces.get_mut(slot).ok_or("Bad rig slot")?;
    if g.side != Side::Runner || g.clicks[RUNNER] == 0 || a.kind != "ability" || a.id != Some(p.id)
    {
        return Err("Invalid Runner ability");
    }
    let mut trash = false;
    match card(p.id).id.as_str() {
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
            return g.deal.draw(false, 3).map(|_| ());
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
        "red_team" => {
            if g.rig.attempted_centrals == ALL {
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
            crate::run::initiate(
                g,
                Action {
                    kind: "run",
                    server: Some("rd"),
                    ..Action::default()
                },
            )?;
            return Ok(());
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
    if g.run.is_some() {
        g.rig.conduit_at_end
    } else {
        g.rig.run_source
    }
}

pub fn focus_id(g: &Game) -> Option<CardId> {
    economy::pending(g).or_else(|| choice_slot(g).map(|i| g.rig.pieces[i].id))
}

pub fn focus(g: &Game) -> Value {
    if let Some(id) = economy::pending(g) {
        return json!({"id":card(id).id});
    }
    choice_slot(g).map_or(Value::Null, |i| g.rig.projection()[i].take())
}

fn available_central(g: &Game, server: &str) -> bool {
    let bit = central(server);
    bit != 0 && g.rig.attempted_centrals & bit == 0
}

pub fn choices(g: &Game, out: &mut Vec<Action>) {
    if let Some(id) = economy::pending(g) {
        return economy::options(g, id, out);
    }
    let choice = Action {
        kind: "choice",
        ..Action::default()
    };
    if g.run.is_some() {
        out.extend([true, false].map(|yes| Action {
            answer: Some(yes),
            ..choice
        }));
    } else {
        for s in g.servers.iter().filter(|s| available_central(g, s.id)) {
            out.push(Action {
                mode: Some(s.id),
                purpose: Some("run"),
                ..choice
            });
        }
    }
}

pub fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if let Some(id) = economy::pending(g) {
        return economy::resolve(g, id, a);
    }
    let i = choice_slot(g).ok_or("Missing Runner rig choice")?;
    if g.side != Side::Runner || a.kind != "choice" {
        return Err("Invalid Runner rig choice");
    }
    if g.run.is_some() {
        if a.answer.ok_or("Missing Conduit response")? {
            *g.rig.pieces[i].virus.get_or_insert(0) += 1;
        }
        g.rig.conduit_at_end = None;
        crate::run::finish(g);
        return Ok(());
    }
    let server = a.mode.ok_or("Missing Red Team target")?;
    if a.purpose != Some("run") || !available_central(g, server) {
        return Err("Invalid Red Team target");
    }
    // initiate charges a basic click. Red Team already paid before choosing.
    g.clicks[RUNNER] += 1;
    crate::run::initiate(
        g,
        Action {
            kind: "run",
            server: Some(server),
            ..Action::default()
        },
    )
}

/// A Conduit prompt can suspend the order picker. Collect the active
/// sources once even when finishing a run resumes more than once.
pub fn run_end(g: &mut Game) -> bool {
    if !g.rig.ending_run {
        g.rig.ending_run = true;
        g.rig.run_source = None;
        g.side = Side::Runner;
        if crate::identity::zahya(g) {
            g.rig.triggers.push(Trigger::Zahya);
        }
        for (i, p) in g.rig.pieces.iter().enumerate() {
            if p.trash_at_run_end || (g.rig.successful_rd && card(p.id).id == "conduit") {
                g.rig.triggers.push(Trigger::Installed(i));
            }
        }
        if g.resolving.is_some_and(|id| card(id).id == "bravado") {
            g.rig.triggers.push(Trigger::Event);
        }
    }
    if g.rig.triggers.len() > 1 {
        g.phase = Phase::Trigger;
        return true;
    }
    if let Some(source) = g.rig.triggers.pop()
        && run_end_effect(g, source)
    {
        return true;
    }
    g.rig.ending_run = false;
    g.rig.successful_rd = false;
    false
}

fn run_end_effect(g: &mut Game, source: Trigger) -> bool {
    let i = match source {
        Trigger::Zahya => {
            crate::identity::ask_zahya(g);
            return true;
        }
        Trigger::Installed(i) => i,
        Trigger::Event => {
            g.credits[RUNNER] += 6 + g.run.as_ref().unwrap().passed_ice as i16;
            return false;
        }
    };
    if g.rig.pieces[i].trash_at_run_end {
        trash_source(g, i);
        return false;
    }
    g.rig.conduit_at_end = Some(i);
    g.phase = Phase::RigChoice;
    true
}

pub(crate) fn trash_source(g: &mut Game, i: usize) {
    let id = g.rig.pieces.remove(i).id;
    if card(id).kind == Kind::Program {
        g.rig.trashed_program = Some(g.serial);
    }
    g.discard[RUNNER].push(id);
    // Later choices must refer to the same physical copies.
    if let Some(source) = &mut g.rig.run_source
        && *source > i
    {
        *source -= 1;
    }
    for t in &mut g.rig.triggers {
        if let Trigger::Installed(slot) = t
            && *slot > i
        {
            *slot -= 1;
        }
    }
}

/// Record every basic draw, even those before Verbal Plasticity is installed.
pub fn basic_draw(g: &mut Game) -> usize {
    let first = g.rig.basic_draw.replace(g.serial) != Some(g.serial);
    1 + usize::from(
        first
            && g.rig
                .pieces
                .iter()
                .any(|p| card(p.id).id == "verbal_plasticity"),
    )
}

pub fn runner_start(g: &mut Game) -> Result<(), &'static str> {
    g.rig.successful_centrals = 0;
    g.rig.attempted_centrals = 0;
    g.rig.stole = false;
    g.rig.trashed = false;
    for (i, p) in g.rig.pieces.iter().enumerate() {
        if matches!(card(p.id).id.as_str(), "fermenter" | "rezeki")
            || (p.credit > 0
                && matches!(
                    card(p.id).id.as_str(),
                    "smartware_distributor" | "daily_casts"
                ))
        {
            g.rig.triggers.push(Trigger::Installed(i));
        }
    }
    advance_triggers(g)
}

/// Installed sources precede the resolving event, in rig order.
pub fn success(g: &mut Game, server: &str) -> Result<(), &'static str> {
    let bit = central(server);
    for (i, p) in g.rig.pieces.iter().enumerate() {
        match card(p.id).id.as_str() {
            "red_team" if g.rig.run_source != Some(i) => continue,
            "leech" if bit == 0 => continue,
            "dreamnet" if g.rig.first_success == Some(g.serial) => continue,
            "leech" | "pennyshaver" | "red_team" | "dreamnet" => {
                g.rig.triggers.push(Trigger::Installed(i))
            }
            _ => {}
        }
    }
    if g.resolving.is_some_and(|id| {
        matches!(
            card(id).id.as_str(),
            "jailbreak" | "clean_getaway" | "transfer_of_wealth" | "tailgate"
        )
    }) {
        g.rig.triggers.push(Trigger::Event);
    }
    g.rig.first_success = Some(g.serial);
    g.rig.successful_rd = bit == RD;
    g.rig.successful_centrals |= bit;
    advance_triggers(g)
}

impl Trigger {
    fn action(self, g: &Game) -> Action {
        let choice = Action {
            kind: "choice",
            purpose: Some("order"),
            trigger: Some(if g.rig.ending_run {
                "runEnd"
            } else if g.rig.starting_run {
                "runStart"
            } else if g.run.is_some() {
                "success"
            } else {
                "turnStart"
            }),
            ..Action::default()
        };
        match self {
            Self::Installed(i) => Action {
                rig: Some(i),
                id: Some(g.rig.pieces[i].id),
                ..choice
            },
            Self::Event => Action {
                other: Some(0),
                id: g.resolving,
                ..choice
            },
            Self::Zahya => Action {
                id: Some(g.identities[RUNNER]),
                ..choice
            },
        }
    }

    fn resolve(self, g: &mut Game) -> Result<(), &'static str> {
        let i = match self {
            Self::Installed(i) => i,
            Self::Zahya => return Err("Invalid trigger window for Zahya"),
            Self::Event => {
                match card(g.resolving.ok_or("Missing event")?).id.as_str() {
                    "jailbreak" => {
                        g.deal.draw(false, 1)?;
                    }
                    "clean_getaway" => g.credits[RUNNER] += 6,
                    "tailgate" => g.run.as_mut().unwrap().central += 2,
                    "transfer_of_wealth" => {
                        crate::identity::check_tag_install(g)?;
                        if card(g.identities[0]).id == "nbn_reality_plus" {
                            return Err(
                                "Unsupported Reality Plus reward during Transfer of Wealth",
                            );
                        }
                        let amount = g.credits[0].min(3);
                        g.credits[0] -= amount;
                        g.tags += 1;
                        g.credits[RUNNER] += 2 * amount;
                    }
                    _ => return Err("Unsupported event trigger"),
                }
                return Ok(());
            }
        };
        let p = &mut g.rig.pieces[i];
        match card(p.id).id.as_str() {
            "leech" | "fermenter" => *p.virus.get_or_insert(0) += 1,
            "rezeki" => g.credits[RUNNER] += 1,
            "pennyshaver" => p.credit += 1,
            "dreamnet" => {
                g.deal.draw(false, 1)?;
                // No installed link providers are currently supported, and
                // the printed identities in this pool have at most one link.
                if card(g.identities[RUNNER])
                    .subtypes
                    .iter()
                    .any(|s| s == "digital")
                {
                    g.credits[RUNNER] += 1;
                }
            }
            "daily_casts" => {
                let take = p.credit.min(2);
                p.credit -= take;
                g.credits[RUNNER] += take;
                if p.credit == 0 {
                    trash_source(g, i);
                }
            }
            "side_hustle" => {
                p.credit += 1;
                if p.credit >= 6 {
                    g.credits[RUNNER] += p.credit;
                    trash_source(g, i);
                    g.deal.draw(false, 1)?;
                }
            }
            "smartware_distributor" => {
                p.credit -= 1;
                g.credits[RUNNER] += 1;
            }
            "red_team" => {
                let take = p.credit.min(3);
                p.credit -= take;
                g.credits[RUNNER] += take;
                if p.credit == 0 {
                    trash_source(g, i);
                    g.rig.run_source = None;
                }
            }
            _ => return Err("Unknown Runner trigger"),
        }
        Ok(())
    }
}

pub fn triggers(g: &Game, out: &mut Vec<Action>) {
    out.extend(g.rig.triggers.iter().map(|t| t.action(g)));
}

pub fn trigger_phase(g: &Game) -> &'static str {
    if g.rig.ending_run {
        "run-end"
    } else if g.rig.starting_run {
        "initiation"
    } else {
        "success"
    }
}

fn advance_triggers(g: &mut Game) -> Result<(), &'static str> {
    if g.rig.triggers.len() > 1 {
        g.phase = Phase::Trigger;
    } else if let Some(t) = g.rig.triggers.pop() {
        t.resolve(g)?;
    }
    Ok(())
}

pub fn apply_trigger(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let i = g
        .rig
        .triggers
        .iter()
        .position(|t| t.action(g) == a)
        .ok_or("Invalid Runner trigger")?;
    let trigger = g.rig.triggers.remove(i);
    if g.rig.ending_run {
        if !run_end_effect(g, trigger) {
            crate::run::finish(g);
        }
        return Ok(());
    }
    trigger.resolve(g)?;
    advance_triggers(g)?;
    if !g.rig.triggers.is_empty() {
        return Ok(());
    }
    if g.rig.starting_run {
        g.rig.starting_run = false;
        g.phase = Phase::Initiation;
        Ok(())
    } else if g.run.is_some() {
        crate::run::after_success(g)
    } else {
        g.phase = Phase::Response;
        Ok(())
    }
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

    fn to_access(g: &mut Game) {
        assert_eq!(g.phase, Phase::Initiation);
        for _ in 0..7 {
            g.apply(action(g, "continue")).unwrap();
        }
        assert_eq!(g.phase, Phase::Access);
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
        runner_start(&mut g).unwrap();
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
    fn bravado_pays_for_passed_ice_even_on_jack_out_but_not_for_a_stopped_run() {
        let mut g = game(&["bravado"]);
        let mut no_ice = g.clone();
        play(&mut no_ice, "play");
        assert_eq!(no_ice.credits[1], 17);
        g.servers.sites[1].ice.push(crate::servers::Installed {
            id: id("palisade").unwrap(),
            rezzed: false,
            advancement: 0,
            credit: 0,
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
            runner_start(&mut g).unwrap();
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
            assert_eq!(g.rig.hand_limit(), 5 + usize::from(count));
            if count < 2 {
                play(&mut g, "play");
            }
        }
        g.rig.pieces.remove(0);
        assert_eq!((g.rig.max_memory(), g.rig.hand_limit()), (5, 6));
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
        let mut g = game(&["cleaver"]);
        play(&mut g, "play");
        g.apply(action(&g, "run")).unwrap();
        g.run.as_mut().unwrap().credits = 5;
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
    fn success_counters_and_offers_use_turn_history() {
        let mut g = game(&["leech", "carmen", "time_bomb", "deep_dive"]);
        play(&mut g, "play");
        assert_eq!(action(&g, "play").credit_cost, Some(5));
        let mut offers = Vec::new();
        crate::menu::hand_options(&g, &mut offers);
        assert_eq!(offers.len(), 1);
        success(&mut g, "rd").unwrap();
        g.success = true;
        assert_eq!(action(&g, "play").credit_cost, Some(3));
        offers.clear();
        crate::menu::hand_options(&g, &mut offers);
        assert_eq!(offers.len(), 2);
        success(&mut g, "hq").unwrap();
        success(&mut g, "archives").unwrap();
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
        success(&mut g, "archives").unwrap();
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
        g.rig.pieces[0].trash_at_run_end = true;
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
