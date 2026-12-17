//! Native starter Runner installations, click actions and paid windows.
use crate::catalog::{Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use serde_json::{Value, json};

#[derive(Clone, Debug)]
pub struct Installed {
    pub id: CardId,
    pub installed: u32,
    pub credit: i16,
    pub advancement: u8,
    pub virus: Option<u16>,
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

    fn eligible(&self, i: usize, p: &Installed) -> bool {
        card(p.id).kind == Kind::Program && !self.trash.contains(&i)
    }
}

#[derive(Default, Clone, Debug)]
pub struct Rig {
    pub pieces: Vec<Installed>,
    pub(crate) pending_break: Option<crate::breakers::PendingBreak>,
    run_source: Option<usize>,
    conduit_at_end: Option<usize>,
    triggers: Vec<Trigger>,
    ending_run: bool,
    successful_rd: bool,
    pending: Option<PendingProgram>,
    first_program: Option<u32>,
    basic_draw: Option<u32>,
    az_discount: Option<u32>,
    pub successful_centrals: u8,
    attempted_centrals: u8,
    pub stole: bool,
    pub trashed: bool,
}

#[derive(Clone, Copy, Debug)]
enum Trigger {
    Installed(usize),
    Jailbreak,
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

    pub fn max_memory(&self) -> u8 {
        4 + self
            .pieces
            .iter()
            .filter(|p| matches!(card(p.id).id.as_str(), "pennyshaver" | "dzmz_optimizer"))
            .count() as u8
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
                if p.credit > 0 || p.used.is_some() {
                    row["counters"] = json!({"credit": p.credit});
                }
                if let Some(virus) = p.virus {
                    row["counters"]["virus"] = json!(virus);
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
            "telework_contract" => p.used == Some(serial),
            "dzmz_optimizer" => self.first_program == Some(serial),
            "verbal_plasticity" => self.basic_draw == Some(serial),
            _ => false,
        }
    }
}

const RUNNER: usize = Side::Runner as usize;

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
        "docklands_pass"
        | "pennyshaver"
        | "cleaver"
        | "carmen"
        | "unity"
        | "mayfly"
        | "smartware_distributor"
        | "verbal_plasticity"
        | "dzmz_optimizer"
        | "leech"
        | "conduit" => 0,
        _ => return Err("Unimplemented Runner install"),
    };
    let cost = price(g, id);
    if g.clicks[RUNNER] == 0 || g.credits[RUNNER] < cost || a.credit_cost != Some(cost) {
        return Err("Unaffordable or stale Runner install");
    }
    g.deal.runner.hand.remove(slot);
    g.clicks[RUNNER] -= 1;
    // Even with enough free MU, manual timing offers the opportunity to
    // trash installed programs. Only the click is paid before that decision.
    if c.kind == Kind::Program && g.rig.has_kind(Kind::Program) {
        g.rig.pending = Some(PendingProgram {
            id,
            cost,
            trash: Vec::new(),
        });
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
    // Pennyshaver is the only console supported here.
    if c.unique
        && let Some(i) = g.rig.pieces.iter().position(|p| p.id == id)
    {
        g.discard[RUNNER].push(g.rig.pieces.remove(i).id);
    }
    g.rig.pieces.push(Installed {
        id,
        installed: g.serial,
        credit,
        advancement: 0,
        virus: None,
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
        if pending.eligible(i, p) {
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
        if !pending.eligible(i, p) || a != select(i, p) {
            return Err("Invalid program replacement");
        }
        let pending = g.rig.pending.as_mut().unwrap();
        pending.trash.push(i);
        if g.rig
            .pieces
            .iter()
            .enumerate()
            .any(|(i, p)| pending.eligible(i, p))
        {
            return Ok(());
        }
    } else if a != decline() || !pending.fits(&g.rig) {
        return Err("Invalid program replacement");
    }

    let mut pending = g.rig.pending.take().unwrap();
    // No supported program is a payment source or changes the install fee.
    // Keep the selected heap order, removing only after the last decision.
    for &i in &pending.trash {
        g.discard[RUNNER].push(g.rig.pieces[i].id);
    }
    pending.trash.sort_unstable();
    for &i in pending.trash.iter().rev() {
        g.rig.pieces.remove(i);
    }
    place(g, pending.id, pending.cost, 0);
    g.phase = Phase::Response;
    Ok(())
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    if g.side != Side::Runner || g.clicks[RUNNER] == 0 {
        return;
    }
    for (index, p) in g.rig.pieces.iter().enumerate() {
        let available = match card(p.id).id.as_str() {
            "telework_contract" => p.used != Some(g.serial),
            "red_team" => g.rig.attempted_centrals != ALL,
            "smartware_distributor" | "pennyshaver" | "conduit" => true,
            _ => false,
        };
        if available {
            out.push(Action {
                kind: "ability",
                id: Some(p.id),
                rig: Some(index),
                ..Action::default()
            });
        }
    }
}

// In manual timing, a Runner may spend credits to boost a breaker even
// outside an encounter. These actions precede the priority pass, in rig order.
fn pump(g: &Game, slot: usize, p: &Installed) -> Option<Action> {
    let price = crate::breakers::pump_price(g, p.id)?;
    let available = g.credits[RUNNER] + g.run.as_ref().map_or(0, |r| r.credits);
    (available >= price).then_some(Action {
        kind: "ability",
        id: Some(p.id),
        rig: Some(slot),
        dynamic: Some("pump"),
        credit_cost: Some(price),
        ..Action::default()
    })
}

pub fn priority(g: &Game, out: &mut Vec<Action>) {
    if g.side != Side::Runner || g.phase.window().is_none() {
        return;
    }
    for (i, p) in g.rig.pieces.iter().enumerate() {
        if let Some(a) = pump(g, i, p) {
            out.push(a);
        }
    }
}

pub fn pay(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = a.rig.ok_or("Missing paid ability slot")?;
    let p = g.rig.pieces.get(slot).ok_or("Invalid paid ability slot")?;
    if g.side != Side::Runner || g.phase.window().is_none() || pump(g, slot, p) != Some(a) {
        return Err("Unsupported or unaffordable Runner paid ability");
    }
    crate::breakers::outside_pump(g, slot);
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
            crate::run::initiate(
                g,
                Action {
                    kind: "run",
                    server: Some("rd"),
                    ..Action::default()
                },
            )?;
            g.rig.run_source = Some(slot);
            return Ok(());
        }
        _ => return Err("Unsupported Runner ability"),
    }
    p.used = Some(g.serial);
    g.clicks[RUNNER] -= 1;
    if trash {
        g.discard[RUNNER].push(g.rig.pieces.remove(slot).id);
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
    choice_slot(g).map(|i| g.rig.pieces[i].id)
}

pub fn focus(g: &Game) -> Value {
    choice_slot(g).map_or(Value::Null, |i| g.rig.projection()[i].take())
}

fn available_central(g: &Game, server: &str) -> bool {
    let bit = central(server);
    bit != 0 && g.rig.attempted_centrals & bit == 0
}

pub fn choices(g: &Game, out: &mut Vec<Action>) {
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
        for (i, p) in g.rig.pieces.iter().enumerate() {
            if p.trash_at_run_end || (g.rig.successful_rd && card(p.id).id == "conduit") {
                g.rig.triggers.push(Trigger::Installed(i));
            }
        }
    }
    if g.rig.triggers.len() > 1 {
        g.phase = Phase::Trigger;
        return true;
    }
    if let Some(Trigger::Installed(i)) = g.rig.triggers.pop()
        && run_end_effect(g, i)
    {
        return true;
    }
    g.rig.ending_run = false;
    g.rig.successful_rd = false;
    false
}

fn run_end_effect(g: &mut Game, i: usize) -> bool {
    if g.rig.pieces[i].trash_at_run_end {
        trash_source(g, i);
        return false;
    }
    g.rig.conduit_at_end = Some(i);
    g.phase = Phase::RigChoice;
    true
}

fn trash_source(g: &mut Game, i: usize) {
    g.discard[RUNNER].push(g.rig.pieces.remove(i).id);
    // Later choices must refer to the same physical copies.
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
        if p.credit > 0 && card(p.id).id == "smartware_distributor" {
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
            "leech" | "pennyshaver" | "red_team" => g.rig.triggers.push(Trigger::Installed(i)),
            _ => {}
        }
    }
    if g.resolving.is_some_and(|id| card(id).id == "jailbreak") {
        g.rig.triggers.push(Trigger::Jailbreak);
    }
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
            Self::Jailbreak => Action {
                other: Some(0),
                id: g.resolving,
                ..choice
            },
        }
    }

    fn resolve(self, g: &mut Game) -> Result<(), &'static str> {
        let Self::Installed(i) = self else {
            g.deal.draw(false, 1)?;
            return Ok(());
        };
        let p = &mut g.rig.pieces[i];
        match card(p.id).id.as_str() {
            "leech" => *p.virus.get_or_insert(0) += 1,
            "pennyshaver" => p.credit += 1,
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
        let Trigger::Installed(slot) = trigger else {
            return Err("Invalid run-end trigger");
        };
        if !run_end_effect(g, slot) {
            crate::run::finish(g);
        }
        return Ok(());
    }
    trigger.resolve(g)?;
    advance_triggers(g)?;
    if !g.rig.triggers.is_empty() {
        return Ok(());
    }
    if g.run.is_some() {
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
