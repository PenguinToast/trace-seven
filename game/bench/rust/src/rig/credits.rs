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
        && crate::identity::corp(g) == crate::identity::GAMENET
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
    match allocate_toll(g, cost, contribution)? {
        None => Ok(false),
        Some(receipts) => receipts.synchronous().map(|()| true),
    }
}

/// Finish the allocation before paying GameNET. All spend listeners
/// observe the final debit and resolve before the Corp effect continues.
pub(crate) fn allocate_toll(
    g: &mut Game,
    cost: i16,
    contribution: Option<i16>,
) -> Result<Option<Receipts>, &'static str> {
    let Some(receipts) = allocate(g, Purpose::Other, cost, contribution)? else {
        return Ok(None);
    };
    corp_demand(g, cost);
    Ok(Some(receipts))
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
    let Some(receipts) = allocate(g, purpose, cost, amount)? else {
        return Ok(());
    };
    receipts.then(g, super::Phase::Effect, finish)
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
    target: super::RigTarget,
    ability: Ability,
}

impl Activation {
    pub(super) fn begin(g: &mut Game, slot: usize, ability: Ability) -> Result<(), &'static str> {
        let pending = Self {
            phase: g.phase,
            target: g.rig.pieces[slot].target(),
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
        let Some(receipts) = allocate(g, purpose, cost, n)? else {
            g.rig.ability_payment = Some((slot, self));
            g.phase = super::Phase::RigChoice;
            return Ok(());
        };
        g.rig.ability_payment = None;
        g.phase = self.phase;
        if receipts.is_empty() {
            return self.resume(g);
        }
        receipts.settle(g, Window::activation(self))
    }

    pub(crate) fn resume(self, g: &mut Game) -> Result<(), &'static str> {
        g.phase = self.phase;
        g.side = super::Side::Runner;
        let slot = self.target.slot(g).ok_or("Missing paid ability source")?;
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

/// Local only until the cost is committed. A shared reaction frame then
/// owns every source by physical instance, including emptied accounts.
#[derive(Default)]
pub(crate) struct Receipts {
    outside: Option<crate::servers::Site>,
    rewards: Vec<usize>,
}

impl Receipts {
    pub(crate) fn is_empty(&self) -> bool {
        self.outside.is_none() && self.rewards.is_empty()
    }

    pub(crate) fn synchronous(self) -> Result<(), &'static str> {
        if !self.is_empty() {
            return Err("Unsupported interrupted synchronous payment");
        }
        Ok(())
    }

    pub(crate) fn then(
        self,
        g: &mut Game,
        phase: super::Phase,
        finish: fn(&mut Game) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        if self.is_empty() {
            return finish(g);
        }
        // Funding and Program handlers restore their own interrupted
        // action. Only an effect needs the parent's priority restored.
        let window = if phase == super::Phase::Effect {
            Window::nested(g, "payment", phase, finish)
        } else {
            Window::new("payment", phase, finish)
        };
        self.settle(g, window)
    }

    fn settle(self, g: &mut Game, mut w: Window) -> Result<(), &'static str> {
        use crate::reactions::{self, Source};
        if let Some(site) = self.outside {
            w.push(Source::installed(g, site)?, "spendOutside", |g, a| {
                g.rig.shackleton = Some(a.site.ok_or("Missing spendOutside source")?);
                Ok(())
            });
        }
        for i in self.rewards {
            let trigger = event(&card(g.rig.pieces[i].id).id);
            w.push(Source::rig(g, i)?, trigger, |g, a| {
                reward(g, a.rig.ok_or("Missing spend reaction")?);
                reactions::resume(g)
            });
        }
        w.start(g)
    }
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
        let phase = match g.phase {
            super::Phase::Funding => "breach",
            super::Phase::Program
            | super::Phase::RootChoice
            | super::Phase::EncounterChoice
            | super::Phase::Effect => {
                crate::run::run_phase(g, g.run.as_ref().ok_or("Missing Shackleton run")?)
            }
            super::Phase::BreakerFunding => {
                crate::breakers::funding_window(g, g.run.as_ref().ok_or("Missing Shackleton run")?)
            }
            _ => crate::effects::run_phase(g),
        };
        crate::encounter::reactions::meat(g, 4, crate::encounter::Resume::Reaction(phase))?;
        if g.damage.is_some() || g.winner.is_some() {
            return Ok(());
        }
    }
    crate::reactions::resume(g)
}

// Airblade can prevent damage outside a run, and a standalone breach
// shares Run's access queue. Neither consumes this turn's first use.
fn first_hardware_use(g: &mut Game) -> bool {
    g.run.as_ref().is_some_and(|r| !r.ended && !r.standalone)
        && g.rig.hardware_in_run.replace(g.serial) != Some(g.serial)
}

/// A hardware use counts even if The Back is currently blank. Its
/// activation may already have trashed its source and moved the listener.
pub(crate) fn hardware_used(g: &mut Game) -> Result<(), &'static str> {
    if first_hardware_use(g) {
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
        crate::reactions::immediate(g, "usedHardware", g.rig.pieces[slot].id);
        reward(g, slot);
    }
    Ok(())
}

// Occurrences are queued in event order, then in rig order within each
// event. The player may select any of them before the payment resumes.
fn rewards(g: &mut Game, companion: bool, hardware: bool, empties: Vec<usize>) -> Vec<usize> {
    let mut pending = Vec::new();
    if hardware && first_hardware_use(g) {
        for (i, p) in g.rig.pieces.iter().enumerate() {
            if card(p.id).id == "the_back" && !super::muted(g, i) {
                pending.push(i);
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
                pending.push(i);
            }
        }
    }
    pending.extend(empties);
    pending
}

#[cfg(test)]
pub(crate) fn spend(g: &mut Game, slot: usize, n: i16) {
    if n > 0 {
        let companion = debit(g, slot, n);
        let pending = rewards(g, companion, false, vec![]);
        for i in pending {
            reward(g, i);
        }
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

/// Publicity inherits a caller-specific target. The remaining accounts
/// point at the paying installation or the card still in the play area.
pub(crate) fn focus_source(
    g: &Game,
    target: Option<crate::tensor::focus::Source>,
) -> Option<crate::tensor::focus::Source> {
    use crate::tensor::focus::Source as Focus;
    g.rig.funding.as_ref()?;
    match current(g) {
        Source::Installed(i) => Some(Focus::Rig(i)),
        Source::Event | Source::Trash => Some(Focus::Playing),
        Source::Publicity => target,
    }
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

/// A synchronous cost cannot suspend for a choice. Callers that can
/// resume an interrupted action use allocate and supply a continuation.
#[cfg(test)]
pub(crate) fn pay(
    g: &mut Game,
    purpose: Purpose,
    cost: i16,
    amount: Option<i16>,
) -> Result<bool, &'static str> {
    match allocate(g, purpose, cost, amount)? {
        None => Ok(false),
        Some(receipts) => receipts.synchronous().map(|()| true),
    }
}

/// None means only an allocation prompt. Never record a spend or a
/// listener before all contributions (including zeroes) are final.
pub(crate) fn allocate(
    g: &mut Game,
    purpose: Purpose,
    cost: i16,
    mut amount: Option<i16>,
) -> Result<Option<Receipts>, &'static str> {
    let mut receipts = Receipts::default();
    if cost == 0 && amount.is_none() {
        return Ok(Some(receipts));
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
            return Ok(None);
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
        receipts.outside = crate::servers::roots::sources(g)
            .find(|(site, p)| {
                run.server == site.0
                    && card(p.id).id == "shackleton_grid"
                    && p.extra.shackleton != Some(g.serial)
            })
            .map(|(site, _)| site);
    }
    g.credits[1] -= plan.owed;
    let mut installed = false;
    let mut companion = false;
    // Accepting Safecracker counts as using hardware even if all
    // stealth credits came from a program or resource (Match.yes).
    let mut hardware = purpose == Purpose::StealthHardware;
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
        receipts.rewards = rewards(g, companion, hardware, empty);
        // A single mandatory Runner effect has no prompt. Keep ordinary
        // debits cheap, but never split a match across the two owners.
        if receipts.outside.is_none() && receipts.rewards.len() == 1 {
            let i = receipts.rewards.pop().unwrap();
            let id = g.rig.pieces[i].id;
            let trigger = event(&card(id).id);
            if trigger != "empty" {
                crate::reactions::immediate(g, trigger, id);
            }
            reward(g, i);
        }
    }
    Ok(Some(receipts))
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
