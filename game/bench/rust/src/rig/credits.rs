//! Eligibility differs between accessing a card and using a breaker. Hosted
//! credits stay on the physical card through each individual payment.
use super::{Game, card};
use crate::reactions::Window;

/// A Corp effect that makes the Runner lose or pay credits grants GameNET
/// one credit per positive demand, independent of its size or funding sources.
/// Runner-initiated payments (breakers, trashing assets) do not qualify.
pub(crate) fn corp_demand(g: &mut Game, amount: i16) {
    if amount > 0
        && g.run.as_ref().is_some_and(|r| !r.ended)
        && card(g.identities[0]).id == "gamenet_where_dreams_are_real"
    {
        g.credits[0] += 1;
    }
}

/// Credit loss can only touch the pool, even when run credits are available.
pub(crate) fn corp_loss(g: &mut Game, amount: i16) {
    let loss = amount.min(pool(g));
    corp_demand(g, loss);
    g.credits[1] -= loss;
}

/// Count a toll once at debit, never while reviewing intermediate allocations.
pub(crate) fn pay_toll(
    g: &mut Game,
    cost: i16,
    contribution: Option<i16>,
) -> Result<bool, &'static str> {
    let paid = pay(g, Purpose::Other, cost, contribution)?;
    if paid {
        corp_demand(g, cost);
    }
    Ok(paid)
}

/// An actual positive spend is the event. Spending from several cards
/// on one cost still gives each first-spend ability a single trigger.
fn debit(g: &mut Game, slot: usize, n: i16) -> bool {
    let p = &mut g.rig.pieces[slot];
    p.credit -= n;
    if card(p.id).id == "debbie_downtown_moreira" {
        p.used = Some(g.serial);
    }
    if super::programs::matches(p.id, "companion") {
        p.used = Some(g.serial); // a counter at zero remains visible
        true
    } else {
        false
    }
}

fn reward(g: &mut Game, i: usize) {
    match card(g.rig.pieces[i].id).id.as_str() {
        "keiko" => g.credits[1] += 1,
        "penumbral_toolkit" | "open_market" => {
            super::trash_source(g, i);
            for slot in &mut g.rig.spend_order {
                *slot -= usize::from(*slot > i);
            }
        }
        name => {
            *g.rig.pieces[i].power.get_or_insert(0) += 1;
            if name == "the_back" {
                g.rig.pieces[i].used = Some(g.serial);
            }
        }
    }
}

fn event(name: &str) -> &'static str {
    match name {
        "the_back" => "usedHardware",
        "penumbral_toolkit" | "open_market" => "empty",
        _ => "spendInstalled",
    }
}

/// A payment can interrupt a reaction. Match the whole debit before the
/// first reward resolves, then return to the paying card by instance.
pub(crate) fn pay_then(
    g: &mut Game,
    purpose: Purpose,
    cost: i16,
    amount: Option<i16>,
    finish: fn(&mut Game) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    if !allocate(g, purpose, cost, amount, true)? {
        return Ok(());
    }
    if g.rig.spend_order.is_empty() && g.rig.shackleton.is_none() {
        return finish(g);
    }
    after_payment(
        g,
        Window::nested(g, "payment", super::Phase::Effect, finish),
    )
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Ability {
    Power,
    Search,
    Reveal,
    Brew(i16),
}

/// Only funding prompts can use a slot. Once the cost commits, a payment
/// trigger can remove a neighboring account or interrupt for Corp choices.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Activation {
    pub(crate) phase: super::Phase,
    instance: u32,
    ability: Ability,
}

impl Activation {
    pub(super) fn begin(g: &mut Game, slot: usize, ability: Ability) -> Result<(), &'static str> {
        let pending = Self {
            phase: g.phase,
            instance: g.rig.pieces[slot].instance,
            ability,
        };
        pending.pay(g, slot, None)
    }

    pub(super) fn focus(self, slot: usize) -> Option<usize> {
        // The Café pays before selecting any hosted equipment.
        (!matches!(self.ability, Ability::Brew(_))).then_some(slot)
    }

    pub(super) fn pay(self, g: &mut Game, slot: usize, n: Option<i16>) -> Result<(), &'static str> {
        let purpose = Purpose::activation(g.rig.pieces[slot].id);
        let cost = match self.ability {
            Ability::Power | Ability::Search => 2,
            Ability::Reveal | Ability::Brew(_) => 1,
        };
        if !allocate(g, purpose, cost, n, true)? {
            g.rig.ability_payment = Some((slot, self));
            g.phase = super::Phase::RigChoice;
            return Ok(());
        }
        g.rig.ability_payment = None;
        g.phase = self.phase;
        if g.rig.spend_order.is_empty() && g.rig.shackleton.is_none() {
            return self.resume(g);
        }
        after_payment(g, Window::activation(self))
    }

    pub(crate) fn resume(self, g: &mut Game) -> Result<(), &'static str> {
        g.phase = self.phase;
        g.side = super::Side::Runner;
        let slot = g
            .rig
            .pieces
            .iter()
            .position(|p| p.instance == self.instance)
            .ok_or("Missing paid ability source")?;
        match self.ability {
            Ability::Search => super::offers::search(g, slot),
            Ability::Power => {
                *g.rig.pieces[slot].power.get_or_insert(0) += 1;
                Ok(())
            }
            Ability::Reveal => super::nested::reveal(g),
            Ability::Brew(discount) => super::nested::brew(g, slot, discount),
        }
    }
}

fn after_payment(g: &mut Game, mut w: Window) -> Result<(), &'static str> {
    use crate::reactions::{self, Source};
    if let Some(site) = g.rig.shackleton.take() {
        w.push(Source::installed(g, site)?, "spendOutside", |g, a| {
            g.rig.shackleton = Some(a.site.ok_or("Missing spendOutside source")?);
            Ok(())
        });
    }
    for i in std::mem::take(&mut g.rig.spend_order) {
        let trigger = event(&card(g.rig.pieces[i].id).id);
        w.push(Source::rig(g, i)?, trigger, |g, a| {
            reward(g, a.rig.ok_or("Missing spend reaction")?);
            reactions::resume(g)
        });
    }
    w.start(g)
}

pub(crate) fn resolve_outside(g: &mut Game, a: super::Action) -> Result<(), &'static str> {
    let accept = a.answer.ok_or("Missing Shackleton damage choice")?;
    let site = g
        .rig
        .shackleton
        .take()
        .ok_or("Missing spendOutside prompt")?;
    if accept {
        g.servers
            .get_mut(site)
            .ok_or("Missing Shackleton Grid")?
            .extra
            .shackleton = Some(g.serial);
        let phase = crate::effects::run_phase(g);
        crate::encounter::reactions::meat(g, 4, crate::encounter::Resume::Reaction(phase))?;
        if g.damage.is_some() || g.winner.is_some() {
            return Ok(());
        }
    }
    crate::reactions::resume(g)
}

pub(crate) fn triggers(g: &Game) -> impl Iterator<Item = super::Action> + '_ {
    g.rig.spend_order.iter().map(|&i| {
        let id = g.rig.pieces[i].id;
        let trigger = event(&card(id).id);
        super::Action {
            kind: "choice",
            purpose: Some("order"),
            id: Some(id),
            rig: Some(i),
            trigger: Some(trigger),
            ..Default::default()
        }
    })
}

/// A hardware use counts even if The Back is currently blank. Its
/// activation may already have trashed its source and moved the listener.
pub(crate) fn hardware_used(g: &mut Game) -> Result<(), &'static str> {
    if g.rig.hardware_in_run.replace(g.serial) != Some(g.serial) {
        let slot = {
            let mut listeners = g
                .rig
                .active(g.serial)
                .filter(|(_, p)| card(p.id).id == "the_back");
            let Some((slot, _)) = listeners.next() else {
                return Ok(());
            };
            if g.rig.charge.is_some() || listeners.next().is_some() {
                return Err("Unsupported simultaneous hardware break triggers");
            }
            slot
        };
        reward(g, slot);
    }
    Ok(())
}

// Occurrences are queued in event order, then in rig order within each
// event. The player may select any of them before the payment resumes.
fn rewards(g: &mut Game, companion: bool, hardware: bool, empties: Vec<usize>) {
    if hardware
        && g.run.as_ref().is_some_and(|r| !r.ended)
        && g.rig.hardware_in_run.replace(g.serial) != Some(g.serial)
    {
        for (i, p) in g.rig.pieces.iter().enumerate() {
            if card(p.id).id == "the_back" && !super::muted(g, i) {
                g.rig.spend_order.push(i);
            }
        }
    }
    let first = g.rig.spent_installed.replace(g.serial) != Some(g.serial);
    let keiko = companion && g.rig.companion.replace(g.serial) != Some(g.serial);
    if first || keiko {
        for (i, p) in g.rig.pieces.iter().enumerate() {
            if (first && card(p.id).id == "the_twinning" && !super::muted(g, i))
                || (keiko && card(p.id).id == "keiko")
            {
                g.rig.spend_order.push(i);
            }
        }
    }
    g.rig.spend_order.extend(empties);
}

fn single_reward(g: &mut Game) {
    if g.rig.spend_order.len() == 1 {
        let i = g.rig.spend_order.pop().unwrap();
        reward(g, i);
    }
}

pub(crate) fn ordered(g: &mut Game, slot: usize) -> Result<bool, &'static str> {
    let index = g
        .rig
        .spend_order
        .iter()
        .position(|&i| i == slot)
        .ok_or("Invalid spend trigger")?;
    g.rig.spend_order.remove(index);
    reward(g, slot);
    if g.rig.spend_order.len() == 1 {
        let i = g.rig.spend_order.pop().unwrap();
        reward(g, i);
    }
    Ok(g.rig.spend_order.is_empty())
}

#[cfg(test)]
pub(crate) fn spend(g: &mut Game, slot: usize, n: i16) {
    if n > 0 {
        let companion = debit(g, slot, n);
        rewards(g, companion, false, vec![]);
        single_reward(g);
    }
}

pub(super) fn recurring(name: &str) -> Option<i16> {
    match name {
        "azimat" | "cezve" => Some(2),
        "mantle" => Some(1),
        _ => None,
    }
}

pub(crate) fn refill(g: &mut Game) {
    for p in &mut g.rig.pieces {
        if let Some(n) = recurring(&card(p.id).id) {
            p.credit = p.credit.max(n);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    Ability,
    Hardware,
    StealthProgram,
    StealthHardware,
    Install(super::CardId),
    Play,
    Trash,
    Other,
}

impl Purpose {
    /// Quote and debit the same source class. Mantle can fund hardware or
    /// program abilities, Taka only programs, and neither funds Paule's Café.
    pub(super) fn activation(id: super::CardId) -> Self {
        match card(id).kind {
            super::Kind::Hardware => Self::Hardware,
            super::Kind::Program => Self::Ability,
            _ => Self::Other,
        }
    }

    fn stealth(self) -> bool {
        matches!(self, Self::StealthProgram | Self::StealthHardware)
    }

    fn breaker(self) -> bool {
        matches!(self, Self::Ability | Self::StealthProgram)
    }
}

pub(super) fn eligible(g: &Game, purpose: Purpose, index: usize) -> bool {
    if super::muted(g, index) {
        return false;
    }
    let id = g.rig.pieces[index].id;
    if purpose.stealth() && !super::programs::matches(id, "stealth") {
        return false;
    }
    match card(id).id.as_str() {
        "urban_art_vernissage" => matches!(purpose, Purpose::Install(_)),
        "azimat" => purpose == Purpose::Trash,
        "mantle" => purpose.stealth() || matches!(purpose, Purpose::Ability | Purpose::Hardware),
        "mystic_maemi" => purpose == Purpose::Play,
        "debbie_downtown_moreira" => {
            g.rig.run_source == Some(index) && g.run.as_ref().is_some_and(|r| !r.ended)
        }
        "open_market" => {
            matches!(purpose,Purpose::Install(target) if card(target).kind==super::Kind::Resource &&
            (super::programs::matches(target,"connection") || super::programs::matches(target,"job")))
        }
        "paladin_poemu" => {
            matches!(purpose, Purpose::Install(target) if !super::programs::matches(target, "connection"))
        }
        "cezve" => g
            .run
            .as_ref()
            .is_some_and(|r| !r.ended && super::central(r.server) != 0),
        "trickster_taka" => purpose.breaker() && g.run.as_ref().is_some_and(|r| !r.ended),
        "fencer_fueno" => g.run.as_ref().is_some_and(|r| r.successful && !r.ended),
        "penumbral_toolkit" | "touchstone" | "methuselah" => {
            g.run.as_ref().is_some_and(|r| !r.ended)
        }
        _ => false,
    }
}

pub(crate) fn installed(g: &Game, purpose: Purpose) -> i16 {
    g.rig
        .pieces
        .iter()
        .enumerate()
        .filter(|(i, p)| p.credit > 0 && eligible(g, purpose, *i))
        .map(|(_, p)| p.credit)
        .sum()
}

fn pool(g: &Game) -> i16 {
    // Aircheck freezes only the pool, including forced losses. The event
    // itself is paid before the lock, which spans both runs.
    if g.effect.pool_locked {
        0
    } else {
        g.credits[1]
    }
}

fn trash_budget(g: &Game, purpose: Purpose) -> i16 {
    if purpose == Purpose::Trash && g.resolving.is_some_and(|id| card(id).id == "bahia_bands") {
        g.effect.credits
    } else {
        0
    }
}

pub(crate) fn money(g: &Game, purpose: Purpose) -> i16 {
    let cards = installed(g, purpose);
    if purpose.stealth() {
        cards
    } else {
        pool(g) + g.run.as_ref().map_or(0, |r| r.credits) + cards + trash_budget(g, purpose)
    }
}

#[derive(Clone, Copy, Debug)]
enum Source {
    Publicity,
    Event,
    Trash,
    Installed(usize),
}

#[derive(Clone, Debug)]
struct Account {
    source: Source,
    balance: i16,
    used: i16,
}

/// A payment is atomic. Between prompts only this plan changes. No other
/// effect can intervene, so installation slots stay stable until debit.
#[derive(Clone, Debug)]
pub(crate) struct Allocation {
    accounts: Vec<Account>,
    cursor: usize,
    available: i16,
    owed: i16,
}

impl Allocation {
    fn range(&self) -> std::ops::RangeInclusive<i16> {
        let balance = self.accounts[self.cursor].balance;
        (self.owed - (self.available - balance)).max(0)..=self.owed.min(balance)
    }

    fn push(&mut self, source: Source, balance: i16) {
        if balance > 0 {
            self.accounts.push(Account {
                source,
                balance,
                used: 0,
            });
            self.available += balance;
        }
    }

    fn new(g: &Game, purpose: Purpose, cost: i16) -> Self {
        let mut plan = Self {
            accounts: Vec::new(),
            cursor: 0,
            available: if purpose.stealth() { 0 } else { pool(g) },
            owed: cost,
        };
        if !purpose.stealth()
            && let Some(r) = &g.run
        {
            plan.push(Source::Publicity, r.publicity);
            plan.push(Source::Event, r.event_balance());
            plan.push(Source::Trash, trash_budget(g, purpose));
        }
        for (i, p) in g.rig.pieces.iter().enumerate() {
            if p.credit > 0 && eligible(g, purpose, i) {
                plan.push(Source::Installed(i), p.credit);
            }
        }
        plan
    }
}

pub(crate) fn choices(g: &Game) -> impl Iterator<Item = i16> {
    g.rig.funding.as_ref().unwrap().range().rev()
}

fn current(g: &Game) -> Source {
    let plan = g.rig.funding.as_ref().unwrap();
    plan.accounts[plan.cursor].source
}

pub(crate) fn focus_id(
    g: &Game,
    target: impl Into<Option<super::CardId>>,
) -> Option<super::CardId> {
    match current(g) {
        Source::Publicity => target.into(),
        Source::Event | Source::Trash => g.resolving,
        Source::Installed(i) => Some(g.rig.pieces[i].id),
    }
}

pub(crate) fn installed_focus(g: &Game, i: usize) -> serde_json::Value {
    let mut rig = g.rig.visible_rig(g);
    crate::breakers::projection(g, &mut rig);
    g.rig.nested.project_held(&mut rig, g.side.is_corp());
    g.rig.nested.project_children(i, &mut rig);
    rig[i].take()
}

/// A run-credit question points at the target of the payment, if any.
pub(crate) fn focus(g: &Game, target: impl FnOnce() -> serde_json::Value) -> serde_json::Value {
    match current(g) {
        Source::Publicity => target(),
        Source::Trash => {
            serde_json::json!({"id":"bahia_bands","counters":{"credit":g.effect.credits}})
        }
        Source::Event => serde_json::json!({
            "id":card(g.resolving.unwrap()).id,
            "counters":{"credit":g.run.as_ref().unwrap().event_balance()}
        }),
        Source::Installed(i) => installed_focus(g, i),
    }
}

// These install rewards leave the pending host and replacement slots intact.
// Depleting an account that trashes itself would need additional rebasing.
fn install_rewards(g: &Game, purpose: Purpose) -> bool {
    matches!(purpose, Purpose::Install(_))
        && g.run.is_none()
        && g.resolving.is_none()
        && g.rig.offer.is_none()
        && g.rig.nested.resume().is_none()
        && g.rig.spend_order.iter().all(|&i| {
            matches!(
                card(g.rig.pieces[i].id).id.as_str(),
                "keiko" | "the_twinning"
            )
        })
}

pub(crate) fn pay(
    g: &mut Game,
    purpose: Purpose,
    cost: i16,
    amount: Option<i16>,
) -> Result<bool, &'static str> {
    allocate(g, purpose, cost, amount, false)
}

fn allocate(
    g: &mut Game,
    purpose: Purpose,
    cost: i16,
    mut amount: Option<i16>,
    window: bool,
) -> Result<bool, &'static str> {
    if cost == 0 && amount.is_none() {
        return Ok(true);
    }
    let mut plan = if let Some(plan) = g.rig.funding.take() {
        if !amount.is_some_and(|n| plan.range().contains(&n)) {
            g.rig.funding = Some(plan);
            return Err("Invalid contribution");
        }
        plan
    } else {
        if amount.is_some() {
            return Err("Unexpected contribution");
        }
        Allocation::new(g, purpose, cost)
    };
    if cost < 0 || plan.available < plan.owed {
        return Err("Cannot afford payment");
    }
    while plan.owed > 0 && plan.cursor < plan.accounts.len() {
        let range = plan.range();
        if amount.is_none() && range.start() != range.end() {
            g.rig.funding = Some(plan);
            return Ok(false);
        }
        let account = &mut plan.accounts[plan.cursor];
        account.used = amount.take().unwrap_or(*range.start());
        plan.owed -= account.used;
        plan.available -= account.balance;
        plan.cursor += 1;
    }
    if cost > plan.owed
        && let Some(run) = &g.run
        && !run.ended
    {
        let grid = crate::servers::roots::sources(g)
            .find(|(site, p)| {
                run.server == site.0
                    && card(p.id).id == "shackleton_grid"
                    && p.extra.shackleton != Some(g.serial)
            })
            .map(|(site, _)| site);
        if let Some(site) = grid {
            if !window
                && !purpose.breaker()
                && !matches!(g.phase, super::Phase::Access | super::Phase::Funding)
            {
                return Err("Unsupported Shackleton interruption outside breaker activation");
            }
            g.rig.shackleton = Some(site);
        }
    }
    g.credits[1] -= plan.owed;
    let mut installed = false;
    let mut companion = false;
    let mut hardware = false;
    let mut empty = Vec::new();
    for a in plan.accounts {
        if a.used == 0 {
            continue;
        }
        match a.source {
            Source::Publicity => {
                let r = g.run.as_mut().unwrap();
                r.credits -= a.used;
                r.publicity -= a.used;
            }
            Source::Event => g.run.as_mut().unwrap().credits -= a.used,
            Source::Trash => g.effect.credits -= a.used,
            Source::Installed(i) => {
                installed = true;
                companion |= debit(g, i, a.used);
                let p = &g.rig.pieces[i];
                hardware |= card(p.id).kind == super::Kind::Hardware;
                if p.credit == 0
                    && matches!(card(p.id).id.as_str(), "penumbral_toolkit" | "open_market")
                {
                    empty.push(i);
                }
            }
        }
    }
    if installed {
        rewards(g, companion, hardware, empty);
        if window {
            // The common window collects both seats, even on a single reward.
            return Ok(true);
        }
        single_reward(g);
        if g.rig.shackleton.is_some() && !g.rig.spend_order.is_empty() {
            return Err("Unsupported Shackleton and multiple simultaneous spend reactions");
        }
        if !g.rig.spend_order.is_empty()
            && !purpose.breaker()
            && !matches!(g.phase, super::Phase::Access | super::Phase::Funding)
            && !install_rewards(g, purpose)
        {
            return Err("Unsupported simultaneous non-breaker spend triggers");
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stealth_never_counts_pool_bad_publicity_or_event_credits() {
        let mut g = crate::menu::test_game(crate::catalog::Side::Runner, &[], 4, 12);
        g.bad_pub = 1;
        g.resolving = crate::catalog::id("overclock").ok();
        crate::run::initiate(
            &mut g,
            crate::game::Action {
                kind: "run",
                server: Some("rd"),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(money(&g, Purpose::Other), 18);
        for purpose in [Purpose::StealthHardware, Purpose::StealthProgram] {
            assert_eq!(money(&g, purpose), 0);
            assert!(pay(&mut g, purpose, 1, None).is_err());
        }
    }
}
