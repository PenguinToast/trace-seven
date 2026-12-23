//! Enter the encountered ice and fire each unbroken row in order.
//! Subroutine choices keep the current row marked fired until they resume.
use super::breakers::{live, long_pump};
use super::*;
use trace7_cards::ice::{AfterDamage, Penalty};
use trace7_cards::{Ice, Subroutine, ice::Row};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Assignment {
    pub source: Uid,
    pub site: String,
    pub spent: bool,
}

impl Game {
    /// Unanswered turn previews are private. A committed assignment remains
    /// visible through the first encounter, including its suspended choices.
    pub(crate) fn assigned_server(&self, source: Uid) -> Option<(&str, bool)> {
        let assignment = self
            .runner_state
            .assignments
            .iter()
            .find(|a| a.source == source && self.server(&a.site).is_some())?;
        let resolving = self
            .run
            .as_ref()
            .is_some_and(|r| r.resolving_assignment(source));
        Some((&assignment.site, assignment.spent && !resolving))
    }

    pub fn server_choice(&self, card: &crate::Piece) -> Option<(&str, &'static str)> {
        if let Some(rule) = definition(card.id)?.assignment {
            let (site, spent) = self.assigned_server(card.uid)?;
            return (!spent).then_some((site, rule.preview));
        }
        self.locked_server(card)
            .filter(|(site, _)| self.server(site).is_some())
    }

    /// Virtual tags affect being tagged and card strength, but cannot be
    /// spent, removed, or recorded as a physical tag token.
    pub fn effective_tags(&self) -> u8 {
        let tags = self
            .hosted
            .iter()
            .filter(|p| p.faceup && p.host.is_some())
            .flat_map(|p| definition(p.id).into_iter().flat_map(|d| d.modifiers))
            .fold(self.runner.tags, |tags, modifier| match modifier {
                trace7_cards::Modifier::HostedTags(n) => tags.saturating_add(*n),
                _ => tags,
            });
        let Some(r) = self.run.as_ref() else {
            return tags;
        };
        let Some(ice) = r.ice else { return tags };
        if r.phase.name() != "encounter-ice" {
            return tags;
        }
        let identity = &self.corp.identity;
        let extra = definition(identity.id)
            .into_iter()
            .flat_map(|d| d.modifiers)
            .find_map(|m| match *m {
                trace7_cards::Modifier::OutermostEncounterTags(n) => Some(n),
                _ => None,
            });
        if let Some(n) = extra
            && !self.suppressed(identity.uid)
            && self
                .servers
                .iter()
                .any(|s| s.ice.last().is_some_and(|p| p.uid == ice))
        {
            tags.saturating_add(n)
        } else {
            tags
        }
    }

    pub fn is_tagged(&self) -> bool {
        self.effective_tags() != 0
            || crate::runner::bonuses(self).any(|m| m == trace7_cards::Modifier::AlwaysTagged)
    }

    /// The active face-up source replacing this ice's subroutines. A row
    /// can retain its settled label even after that source leaves play.
    pub fn assigned_sub(&self, ice: Uid) -> Option<&crate::Piece> {
        let r = self.run.as_ref()?;
        if r.ice != Some(ice)
            || !matches!(
                r.phase,
                Window::EncounterIce | Window::Fire | Window::Bypass
            )
        {
            return None;
        }
        r.assigned
            .iter()
            .find_map(|source| self.rig.iter().find(|p| p.uid == *source && p.faceup))
    }
}

pub(super) fn ice(g: &Game) -> Result<(Uid, Ice)> {
    let uid = active(g)?.ice.ok_or("Missing ice")?;
    let p = g.piece(uid).ok_or("Ice left play")?;
    let d = g.ice_text(p).ok_or("Missing ice text")?;
    Ok((uid, d))
}

/// Resolves before the movement priority window in all three paths:
/// an unrezzed ice, a bypass, and a regular encounter.
pub(super) fn passed(g: &mut Game, uid: Uid) -> Result<()> {
    let id = &g.runner.identity;
    if id.used != Some(g.serial)
        && definition(id.id)
            .is_some_and(|d| d.triggers.iter().any(|t| t.on == Event::FirstIcePassed))
    {
        // Blanking suppresses the effect but the first pass still happened.
        g.runner.identity.used = Some(g.serial);
        g.trigger_on(g.runner.identity.uid, Event::FirstIcePassed, Some(uid))?;
    }
    if active(g)?.position == 1 {
        g.trigger_attacked_roots(Event::PassedAllIceHere)?;
    }
    g.trigger_conditions(uid, Event::HostPassed)?;
    super::at_pass::notify(g, uid)?;
    g.pass_ice_reactions(uid)
}

pub(super) fn enter(g: &mut Game) -> Result<()> {
    let (uid, _) = ice(g)?;
    let p = g.piece(uid).ok_or("Missing ice")?;
    if !p.rezzed {
        current(g)?.movement(Some(uid));
        return passed(g, uid);
    }
    let encounter = g.record_occurrence(crate::Occurrence::Encountered(crate::Source::from(p)));
    current(g)?.trigger_parent = encounter;
    g.runner_state.encounter_count = g
        .runner_state
        .encounter_count
        .checked_add(1)
        .ok_or("Too many encounters")?;
    current(g)?.last_encountered = Some(uid);
    grants::entering(current(g)?, uid);
    grants::entering_prefixes(g, uid)?;
    let p = g.piece(uid).ok_or("Missing ice")?;
    let mut next = g.next_row;
    let rows = layout(g, p, true)
        .map(|(origin, row)| new_sub(&mut next, origin, row))
        .collect::<Result<Vec<_>>>()?;
    g.next_row = next;
    if !std::mem::replace(&mut g.runner_state.encountered, true) {
        // A first-encounter subtype persists through the run, including
        // later encounters with the same physical copy of the ice.
        let id = &g.runner.identity;
        if !g.suppressed(id.uid)
            && let Some(d) = definition(id.id)
        {
            for modifier in d.modifiers {
                if let trace7_cards::Modifier::FirstEncounterSubtype(class) = *modifier {
                    g.runner_state.painted.push((uid, class));
                    g.record_type_grant(uid, g.runner.identity.uid, false);
                }
            }
        }
        let delta = g.current_modifiers().find_map(|m| match m {
            trace7_cards::Modifier::FirstEncounterStrength(n) => Some(n),
            _ => None,
        });
        if let Some(delta) = delta {
            current(g)?.strengthen(uid, delta);
        }
    }
    let r = g.run.as_mut().ok_or("Missing run")?;
    r.assigned.clear();
    for assignment in &mut g.runner_state.assignments {
        if assignment.site == r.server && !assignment.spent {
            assignment.spent = true;
            r.assigned.push(assignment.source);
        }
    }
    r.subs = rows;
    r.advanced_before_removal = None;
    r.full_break_triggered = false;
    r.spent_trash.clear();
    r.breaks.skip = std::mem::take(&mut r.breaks.skip_next);
    r.breaks.blocked = std::mem::take(&mut r.breaks.block_next);
    r.jack_until_encounter = false;
    r.printed_protected = false;
    r.matching_stack = 0;
    r.open(Window::EncounterIce);
    if active(g)?.bypass_once == Some(uid) {
        current(g)?.bypass_once = None;
        if routes::can_bypass(g, uid) {
            return routes::pass_bypassed(g, uid);
        }
    }
    if active(g)?.prepaid_bypass == Some(uid) {
        current(g)?.prepaid_bypass = None;
        if routes::can_bypass(g, uid) {
            return routes::pass_bypassed(g, uid);
        }
    }
    if active(g)?.retry_ice == Some(uid) && routes::can_bypass(g, uid) {
        return routes::pass_bypassed(g, uid);
    }
    if let Some(spec) = active(g)?
        .source
        .and_then(|id| g.piece(id))
        .and_then(|p| definition(p.id))
        .and_then(|d| d.run_notes.automatic)
        && routes::can_bypass(g, uid)
    {
        use trace7_cards::BypassAt;
        let r = active(g)?;
        let matched = match spec {
            BypassAt::First(n) => r.encounters <= n,
            BypassAt::Innermost => g
                .server(&r.server)
                .and_then(|s| s.ice.first())
                .is_some_and(|p| p.uid == uid),
        };
        if matched {
            return routes::pass_bypassed(g, uid);
        }
    }
    if let Some(rule) = g.run_bypass()
        && routes::can_bypass(g, uid)
    {
        let Some((cost, _)) = rule.click_prompt else {
            return routes::pass_bypassed(g, uid);
        };
        if g.runner.clicks >= cost {
            let source = active(g)?.source.ok_or("Missing run event")?;
            return g.ask(Side::Runner, Side::Runner, source, Effect::ClickToBypass);
        }
    }
    ordinary_encounter(g, uid)
}

impl Game {
    pub fn run_bypass(&self) -> Option<&'static trace7_cards::BypassLimit> {
        let r = self.run.as_ref()?;
        let p = self.piece(r.source?)?;
        let limits = definition(p.id)?.run_notes.bypasses;
        limits
            .get(usize::from(r.encounters.checked_sub(1)?))
            .filter(|l| self.stats().threat >= l.threat)
    }

    pub(crate) fn answer_bypass(&mut self, yes: bool) -> Result<()> {
        let uid = active(self)?.ice.ok_or("Missing ice")?;
        if !yes {
            return ordinary_encounter(self, uid);
        }
        let (cost, _) = self
            .run_bypass()
            .and_then(|l| l.click_prompt)
            .ok_or("Missing bypass offer")?;
        self.spend(crate::Side::Runner, cost)?;
        routes::pass_bypassed(self, uid)
    }
}

fn ordinary_encounter(g: &mut Game, uid: Uid) -> Result<()> {
    if routes::offer_bypass(g, uid)? {
        return Ok(());
    }
    start_triggers(g, uid)
}

fn new_sub(next: &mut u64, origin: grants::RowOrigin, row: Row) -> Result<Sub> {
    *next = next.checked_add(1).ok_or("Too many subroutines")?;
    Ok(Sub {
        id: RowId(*next),
        origin,
        granted: !matches!(row.label, trace7_cards::ice::RowLabel::Printed(_)),
        ..Sub::default()
    })
}

/// Match physical sources and the order of duplicates within each source.
/// Live refresh and historical projection must agree, but only live refresh
/// may allocate new row identities. The common unchanged layout is linear
/// and requires no extra storage.
fn align<'a>(
    saved: &'a [Sub],
    desired: impl Iterator<Item = (grants::RowOrigin, Row)> + 'a,
) -> impl Iterator<Item = (grants::RowOrigin, Row, Option<usize>)> + 'a {
    use std::collections::{HashMap, VecDeque};
    let mut unmatched = None;
    desired.enumerate().map(move |(i, (origin, row))| {
        let index = if saved.is_empty() {
            None
        } else if unmatched.is_none() && saved.get(i).is_some_and(|s| s.origin == origin) {
            Some(i)
        } else {
            let slots = unmatched.get_or_insert_with(|| {
                let mut slots = HashMap::<_, VecDeque<usize>>::new();
                for (index, sub) in saved.iter().enumerate().skip(i) {
                    slots.entry(sub.origin).or_default().push_back(index);
                }
                slots
            });
            slots.get_mut(&origin).and_then(VecDeque::pop_front)
        };
        (origin, row, index)
    })
}

pub(super) fn refresh_rows(g: &mut Game) -> Result<()> {
    let r = active(g)?;
    let Some(card) = r.ice.and_then(|uid| g.piece(uid)).filter(|p| p.rezzed) else {
        return Ok(());
    };
    let mut next = g.next_row;
    let rows = {
        let mut desired = align(&r.subs, layout(g, card, true)).peekable();
        let mut matched = 0;
        while desired
            .peek()
            .is_some_and(|(_, _, slot)| *slot == Some(matched))
        {
            matched += 1;
            desired.next();
        }
        if matched == r.subs.len() && desired.peek().is_none() {
            return Ok(());
        }
        let mut rows = Vec::with_capacity(r.subs.len());
        rows.extend_from_slice(&r.subs[..matched]);
        for (origin, row, slot) in desired {
            let sub = match slot {
                Some(i) => r.subs[i],
                None => new_sub(&mut next, origin, row)?,
            };
            rows.push(sub);
        }
        rows
    };
    g.next_row = next;
    current(g)?.subs = rows;
    Ok(())
}

pub(super) fn start_triggers(g: &mut Game, uid: Uid) -> Result<()> {
    let encounter = current(g)?.trigger_parent.take();
    g.during_event(encounter, |g| encounter_reactions(g, uid))
}

fn encounter_reactions(g: &mut Game, uid: Uid) -> Result<()> {
    g.trigger_conditions(uid, Event::HostEncountered)?;
    breakers::on_encounter(g, uid)?;
    g.trigger_ice_roots(uid, Event::EncounteredHere)?;
    if g.piece(uid)
        .is_some_and(|p| g.matches_trigger(p, Event::Encountered))
    {
        current(g)?.encounter_prevented = false;
        g.queue.push(crate::effects::Task::EncounterAbility(uid));
        crate::runner::notify_on(g, Event::BeforeEncounterAbility, Some(uid))?;
    }
    crate::runner::notify_on(g, Event::EncounteredIce, Some(uid))?;
    if g.run
        .as_ref()
        .is_some_and(|r| r.rezzed_on_approach.contains(&uid))
    {
        crate::runner::notify_on(g, Event::EncounterAfterRez, Some(uid))?;
    }
    // Hosted Runner reactions already shared the bypass order.
    Ok(())
}

impl Run {
    pub(crate) fn strengthen(&mut self, uid: Uid, bonus: i16) {
        if let Some((_, n)) = self.ice_strength.iter_mut().find(|(id, _)| *id == uid) {
            *n += bonus;
        } else {
            self.ice_strength.push((uid, bonus));
        }
    }

    pub(super) fn movement(&mut self, passed: Option<Uid>) {
        self.added_types.clear();
        self.card_types.clear();
        self.broke_subroutine |= self.subs.iter().any(|row| row.broken);
        if let Some(uid) = passed {
            self.passed += 1;
            if self.bypassed != Some(uid)
                && !self.subs.is_empty()
                && self.subs.iter().all(|s| s.broken)
                && !self.broken_ice.contains(&uid)
            {
                self.broken_ice.push(uid);
            }
        }
        if let Some(uid) = passed
            && !self.passed_ice.contains(&uid)
        {
            self.passed_ice.push(uid);
        }
        self.breaks.blocked = false;
        self.open(Window::Movement);
    }
}

pub(super) fn continue_firing(g: &mut Game) -> Result<()> {
    g.side = Side::Runner;
    current(g)?.open(Window::Fire);
    Ok(())
}

pub(super) fn offer_payment(g: &mut Game, uid: Uid, cost: i16, penalty: Penalty) -> Result<()> {
    if cost > available(g) {
        return resolve_penalty(g, uid, penalty);
    }
    offer_toll(g, uid, Choice::Pay(cost), penalty)
}

pub(super) fn offer_clicks(g: &mut Game, uid: Uid, clicks: u8, penalty: Penalty) -> Result<()> {
    if g.runner.clicks < clicks {
        return resolve_penalty(g, uid, penalty);
    }
    offer_toll(g, uid, Choice::Spend(clicks), penalty)
}

fn offer_toll(g: &mut Game, uid: Uid, cost: Choice, penalty: Penalty) -> Result<()> {
    // Paying on entry returns priority to the Runner. Paying a fired row
    // continues at the next unresolved subroutine instead.
    let phase = match active(g)?.phase {
        Window::Fire => Window::IceToll,
        window if window.paid().is_some() => {
            // A paid ability may demand clicks during another ice's
            // encounter or outside an encounter entirely.
            let side = g.side;
            current(g)?.toll_resume = Some((window, side));
            g.side = Side::Runner;
            Window::EncounterToll
        }
        _ => return Err("Unexpected ice cost"),
    };
    current(g)?.ask(phase, uid, [cost, Choice::Resolve(penalty)]);
    Ok(())
}

fn resolve_penalty(g: &mut Game, uid: Uid, penalty: Penalty) -> Result<()> {
    match penalty {
        Penalty::EndRun => super::end_from_card(g, uid),
        Penalty::Tag => g.tag(1),
        Penalty::TrashProgram => targets::trash(g, uid, trace7_cards::ice::Trash::PROGRAM),
        Penalty::NetDamage(n) => g.offer_damage(
            Some(uid),
            usize::from(n),
            trace7_cards::behavior::Damage::Net,
            crate::prevention::After::Continue,
        ),
    }
}

pub(super) fn apply(g: &mut Game, a: Action) -> Result<()> {
    use Action::Encounter;
    use Window::*;
    match (active(g)?.phase, a) {
        (phase @ (IceToll | EncounterToll), Encounter(option)) => {
            let source = active(g)?.focus.ok_or("Missing toll source")?;
            let (window, side) = current(g)?.toll_resume.take().unwrap_or((
                if phase == IceToll { Fire } else { EncounterIce },
                Side::Runner,
            ));
            current(g)?.open(window);
            g.side = side;
            match option {
                Choice::Pay(cost) => crate::pay::demand(g, cost)?,
                Choice::Spend(n) => g.spend_toll(n)?,
                Choice::Resolve(penalty) => resolve_penalty(g, source, penalty)?,
                _ => return Err("Invalid payment"),
            }
        }
        (CorpContinue | SufferDamage, Encounter(Choice::EndRun)) => {
            let uid = active(g)?.focus.ok_or("Missing ice source")?;
            continue_firing(g)?;
            super::end_from_card(g, uid)?;
        }
        (CorpContinue, Encounter(Choice::CoreDamage(_))) => {
            let as_cost = g.side == Side::Runner;
            continue_firing(g)?;
            if as_cost {
                return g.damage_cost(1, trace7_cards::behavior::Damage::Core);
            }
            g.offer_damage(
                active(g)?.ice,
                1,
                trace7_cards::behavior::Damage::Core,
                crate::prevention::After::Continue,
            )?;
        }
        (PayOrTrash, Encounter(Choice::Pay(n))) => {
            continue_firing(g)?;
            crate::pay::demand(g, n)?;
        }
        (PayOrTrash, Encounter(Choice::TrashOwn)) => {
            let r = current(g)?;
            r.phase = SelectTrash;
            r.trash = Some(trace7_cards::ice::Trash::OWN);
        }
        (CorpContinue, Encounter(Choice::Pay(n))) => {
            g.pay(Side::Corp, n)?;
            continue_firing(g)?;
        }
        (JackOutOrDamage(n), Action::Answer(jack_out)) => {
            if jack_out {
                return super::jack_out(g);
            }
            let source = active(g)?.focus.ok_or("Missing damage source")?;
            continue_firing(g)?;
            resolve_penalty(g, source, Penalty::NetDamage(n))?;
        }
        (LeaveIce, Action::Answer(true)) => return super::jack_out(g),
        (Enter, Encounter(Choice::EndRun)) => {
            let source = active(g)?.focus.ok_or("Missing run stop source")?;
            current(g)?.open(EncounterIce);
            super::end_from_card(g, source)?;
        }
        (SufferDamage, Encounter(Choice::TakeDamage(n))) => {
            g.damage_cost(usize::from(n), trace7_cards::behavior::Damage::Net)?;
            current(g)?.open(Fire);
        }
        (Enter, Encounter(Choice::AcceptTag(n))) => {
            current(g)?.open(EncounterIce);
            g.tag(n)?;
        }
        (Enter, Encounter(Choice::TakeTags(n))) => {
            g.unpreventable_tag(n)?;
            current(g)?.open(EncounterIce);
        }
        (AvoidTag, Encounter(Choice::TakeTags(n))) => {
            g.tag(n)?;
            current(g)?.open(Fire);
        }
        (AvoidTag, Encounter(Choice::Pay(n))) => {
            crate::pay::pay_receipt(g, n, crate::PaymentReason::AvoidTag)?;
            current(g)?.open(Fire);
        }
        (LeaveIce, Action::Answer(false)) => current(g)?.open(Fire),
        _ => return Err("Invalid encounter action"),
    }
    Ok(())
}

pub(super) fn leave(g: &mut Game) -> Result<()> {
    let r = active(g)?;
    let (uid, rezzed) = if let Some(replacement) = r.replacement_ice {
        // A further move can remove or reinstall even the same physical copy.
        let present = r
            .position
            .checked_sub(1)
            .and_then(|i| g.server(&r.server)?.ice.get(i))
            .filter(|p| crate::Source::from(*p) == replacement)
            .map(|p| p.rezzed);
        let r = current(g)?;
        r.replacement_ice = None;
        r.ice = present.map(|_| replacement.uid);
        (replacement.uid, present)
    } else {
        let uid = r.ice.ok_or("Missing encountered ice")?;
        (uid, g.installed().find(|p| p.uid == uid).map(|p| p.rezzed))
    };
    let installed = rezzed.is_some();
    let r = current(g)?;
    let mut boosts = std::mem::take(&mut r.boosts);
    boosts.retain(|&(uid, n)| {
        if long_pump(g, uid) {
            return true;
        }
        if g.attached_modifier(uid, trace7_cards::Modifier::HostRetainsBoost)
            && let Some(run) = g.run.as_mut()
        {
            run.retained_boosts.push((uid, n));
        }
        false
    });
    let r = current(g)?;
    r.boosts = boosts;
    r.breaks.encounter_bonus.clear();
    r.weakened = 0;
    r.zero_intrinsic = false;
    if !r.forced.is_empty() {
        return super::forced::resume(g);
    }
    let source = r.subs.first().and_then(|row| row.by);
    let fully_broken = r.last_encountered == Some(uid)
        && !r.subs.is_empty()
        && r.subs.iter().all(|row| row.broken);
    r.movement(installed.then_some(uid));
    if installed {
        passed(g, uid)?;
    }
    if rezzed == Some(true) && fully_broken {
        g.trigger(uid, Event::PassedFullyBroken)?;
    }
    if rezzed == Some(true)
        && !source
            .and_then(|source| g.piece(source))
            .is_some_and(|p| p.id.card().has_subtype("decoder"))
    {
        g.trigger(uid, Event::PassedWithoutDecoder)?;
    }
    Ok(())
}

/// Advance one printed row. A payment, install or optional jack-out can
/// pause here, so mark the row fired before yielding the decision.
fn unranked(run: &Run) -> impl Iterator<Item = usize> + '_ {
    run.subs
        .iter()
        .enumerate()
        .skip(usize::from(run.breaks.skip))
        .filter_map(|(i, s)| (live(s) && s.fire_rank == 0).then_some(i))
}

pub(crate) fn firing_options(g: &Game, out: &mut Vec<Action>) {
    if let Some(r) = &g.run {
        out.extend(unranked(r).map(|i| Action::Encounter(Choice::Sub(i))));
    }
}

/// Commit the whole order before any row can fire or alter another row.
pub(crate) fn rank_subroutine(g: &mut Game, index: usize) -> Result<()> {
    let r = current(g)?;
    let count = unranked(r).count();
    if count < 2 || !unranked(r).any(|i| i == index) {
        return Err("Invalid firing order");
    }
    r.subs[index].fire_rank = u16::try_from(count).map_err(|_| "Too many subroutines")?;
    if count == 2 {
        let last = unranked(r).next().ok_or("Missing remaining subroutine")?;
        r.subs[last].fire_rank = 1;
        Ok(())
    } else {
        let ice = r.ice.ok_or("Missing ice")?;
        g.ask(Side::Runner, Side::Corp, ice, Effect::ChooseFiringOrder)
    }
}

pub(super) fn fire(g: &mut Game) -> Result<()> {
    let (uid, _) = ice(g)?;
    // A replacement can trash the ice whose subroutine is resolving.
    // Temporary ice has an encounter but never enters an installed zone.
    let rezzed = g
        .installed()
        .chain(active(g)?.temporary_ice())
        .find(|p| p.uid == uid)
        .map(|p| p.rezzed);
    let r = active(g)?;
    let first = usize::from(r.breaks.skip);
    if rezzed == Some(true)
        && r.bypassed != Some(uid)
        && unranked(r).nth(1).is_some()
        && !r.subs.iter().any(|s| s.fire_rank > 0)
        && crate::runner::active(g).any(|p| {
            definition(p.id).is_some_and(|d| {
                d.modifiers
                    .contains(&trace7_cards::Modifier::ChooseFiringOrder)
            })
        })
    {
        return g.ask(Side::Runner, Side::Corp, uid, Effect::ChooseFiringOrder);
    }
    let r = current(g)?;
    let next = r
        .subs
        .iter()
        .enumerate()
        .skip(first)
        .filter(|(_, row)| live(row))
        .min_by_key(|(_, row)| std::cmp::Reverse(row.fire_rank))
        .map(|(i, _)| i);
    let Some(index) = next.filter(|_| rezzed == Some(true) && r.bypassed != Some(uid)) else {
        // An encounter-end choice can redirect the run. Resolve it before
        // recording the pass, informing observers, or consuming a slot.
        let bypassed = r.bypassed == Some(uid);
        r.open(Window::LeaveEncounter);
        super::cascade::leave(g);
        // A bypass ends the encounter in its own window, before movement.
        if !bypassed {
            super::delayed::end_encounter(g)?;
        }
        return crate::runner::after_break(g);
    };
    r.subs[index].fired = true;
    if std::mem::take(&mut r.spec.stop_first_subroutine) {
        // Ignore the first subroutine that actually fires. Broken rows do
        // not consume this effect and a fully broken ice carries it forward.
        super::cascade::sync(g, uid);
        return Ok(());
    }
    fire_row(g, uid, index, false)
}

/// Fire the original printed row even if granted prefixes or copies moved it.
pub(crate) fn fire_printed(g: &mut Game, uid: Uid, printed: u16) -> Result<()> {
    if g.run
        .as_ref()
        .is_none_or(|r| r.off_run() || r.phase == Window::RunEnd)
    {
        return Ok(());
    }
    let p = g.piece(uid).ok_or("Missing ice")?;
    let index = live_subroutines(g, p).position(|row| {
        matches!(row.label, trace7_cards::ice::RowLabel::Printed(i) if i == usize::from(printed))
    });
    if let Some(i) = index {
        fire_row(g, uid, i, true)?;
    }
    Ok(())
}

/// A copied subroutine belongs to the chosen card, but does not consume
/// any row of that card or restart the current encounter.
pub(super) fn fire_row(g: &mut Game, uid: Uid, index: usize, copied: bool) -> Result<()> {
    let piece = g.piece(uid).ok_or("Missing ice")?;
    let instruction = live_subroutines(g, piece)
        .nth(index)
        .ok_or("Invalid firing row")?;
    resolve_row(g, uid, index, copied, instruction)
}

pub(super) fn resolve_row(
    g: &mut Game,
    uid: Uid,
    index: usize,
    copied: bool,
    instruction: Row,
) -> Result<()> {
    let r = current(g)?;
    r.resolved_subroutine = true;
    r.copied_rule = None;
    let power = r.source.filter(|_| r.spec.power_on_fire);
    let replacement = if copied {
        None
    } else {
        g.assigned_sub(uid).map(crate::Source::from)
    };
    g.start_source(uid, crate::Cause::Subroutine);
    if let Some(firing) = g.record_occurrence(crate::Occurrence::Fired {
        index,
        copied,
        replaced_by: replacement,
    }) {
        // The instruction can pause across bids or choices. Keep its
        // causal parent until this invocation completes or is replaced.
        g.queue.resume_event(firing);
        super::cascade::firing(g, firing, index, copied, instruction);
    }
    if let Some(source) = power {
        g.add_power(source, 1)?;
    }
    use Subroutine::*;
    let sub = if let Some(id) = replacement.map(|c| c.print)
        && let Some(rule) = definition(id).and_then(|d| d.assignment)
    {
        current(g)?.subs[index].replacement = Some(id);
        Damage(trace7_cards::ice::Hit::net(rule.net))
    } else {
        instruction.instruction
    };
    let label = instruction.label;
    if replacement.is_none()
        && let trace7_cards::ice::RowLabel::Borrowed(template) = label
    {
        current(g)?.copied_rule = Some((uid, template.print()));
    }
    let print = g.instruction_print(uid).ok_or("Missing ice")?;
    match sub {
        Trace(_) => {
            let row = trace7_cards::ice::Template::capture(print, label)
                .ok_or("Invalid trace template")?;
            crate::trace::begin(
                g,
                uid,
                trace7_cards::trace::Bid {
                    row: Some(row),
                    ..trace7_cards::trace::Bid::ABILITY
                },
            )?;
        }
        EndRun => super::end_from_card(g, uid)?,
        Copy(scope) => copying::offer(g, uid, scope)?,
        MillOrNet(n) => {
            let cost = n.checked_add(1).ok_or("Invalid mill cost")?;
            if g.runner.deck.len() < usize::from(cost) {
                g.damage_from(uid, n.into(), trace7_cards::behavior::Damage::Net)?;
            } else {
                current(g)?.ask(
                    Window::TrashProgram,
                    uid,
                    [Choice::Mill(cost), Choice::TakeDamage(n)],
                );
                g.side = Side::Runner;
            }
        }
        GrantOtherIce => grants::future(g, uid, false)?,
        GrantNextIce => grants::future(g, uid, true)?,
        CopyNextRows => {
            let r = current(g)?;
            r.next_copies = r.next_copies.checked_add(1).ok_or("Too many copied rows")?;
        }
        LoseClicks(n) => g.lose_clicks(crate::Side::Runner, n)?,
        TrashThisIce => g.trash(uid)?,
        Resolve(effects) => g.effects(Side::Corp, uid, effects)?,
        PayOr { credits, penalty } => offer_payment(g, uid, credits, penalty)?,
        NetUnlessJackOut(amount) if active(g)?.jack_locked() || !active(g)?.can_afford_exit(g) => {
            resolve_penalty(g, uid, Penalty::NetDamage(amount))?;
        }
        NetUnlessJackOut(amount) => {
            let r = current(g)?;
            r.open(Window::JackOutOrDamage(amount));
            r.focus = Some(uid);
        }
        MandatoryPayment(cost) => effect(g, uid, Effect::PayIfAbleOrEndRun(cost))?,
        CorpPayToContinue(cost) => {
            if g.corp.credits < cost {
                return super::end_from_card(g, uid);
            }
            current(g)?.ask(
                Window::CorpContinue,
                uid,
                [Choice::Pay(cost), Choice::EndRun],
            );
            g.side = Side::Corp;
        }
        CoreOrEnd(offer) => {
            let chooser = offer.chooser();
            if chooser == Side::Runner && (g.runner.hand.is_empty() || g.damage_cost_blocked()) {
                return super::end_from_card(g, uid);
            }
            current(g)?.ask(
                Window::CorpContinue,
                uid,
                [Choice::CoreDamage(offer), Choice::EndRun],
            );
            g.side = chooser;
        }
        PayOrTrash(cost) => {
            if available(g) < cost {
                if !g.rig.is_empty() {
                    let r = current(g)?;
                    r.open(Window::SelectTrash);
                    r.focus = Some(uid);
                    r.trash = Some(trace7_cards::ice::Trash::OWN);
                }
            } else if g.rig.is_empty() {
                crate::pay::mandatory(g, cost)?;
            } else {
                current(g)?.ask(
                    Window::PayOrTrash,
                    uid,
                    [Choice::Pay(cost), Choice::TrashOwn],
                );
            }
        }
        RunnerGain(amount) => g.gain(Side::Runner, amount)?,
        OnFire(_) => g.trigger(uid, Event::Subroutine)?,
        IfSubtype(kind, _, effects) => {
            if g.piece(uid).is_some_and(|card| g.ice_has_type(card, kind)) {
                g.effects(Side::Corp, uid, effects)?;
            }
        }
        Dynamic(_, instruction) => {
            let card = g.piece(uid).ok_or("Missing source")?;
            if let Some(next) = instruction(&IceContext { game: g, card }) {
                g.effects(Side::Corp, uid, &[next])?;
            }
        }
        Strengthen(amount) => {
            // Ice installed later in the run was outside this effect's scope.
            let origin = g
                .queue
                .origin()
                .filter(|o| matches!(o.cause, crate::Cause::Subroutine(card) if card.uid == uid))
                .filter(|_| g.piece(uid).is_some_and(|ice| ice.rezzed || ice.faceup));
            let run = g.run.as_mut().ok_or("Missing run")?;
            for ice in g.servers.iter().flat_map(|s| &s.ice) {
                run.strengthen(ice.uid, amount);
                if let Some(origin) = origin {
                    run.lasting_strength
                        .push((crate::Source::from(ice), origin, amount));
                }
            }
        }
        EndIf(test) => {
            if test(g.stats()) {
                super::end_from_card(g, uid)?;
            }
        }
        Damage(hit) => {
            if g.effective_tags() >= hit.minimum_tags {
                let after = if matches!(hit.after, AfterDamage::Continue) {
                    let bonus = g
                        .piece(uid)
                        .and_then(|p| g.ice_text(p))
                        .and_then(|ice| ice.chosen_bonus(hit.kind));
                    let chosen = active(g)?.card_types.iter().find(|(src, _)| *src == uid);
                    match (bonus, chosen) {
                        (Some(amount), Some(&(_, kind))) => {
                            crate::prevention::After::MatchingType { kind, amount }
                        }
                        _ => crate::prevention::After::Continue,
                    }
                } else {
                    crate::prevention::After::Ice {
                        row: trace7_cards::ice::Template::capture(print, label)
                            .ok_or("Invalid damage template")?,
                    }
                };
                g.offer_damage(Some(uid), usize::from(hit.amount), hit.kind, after)?;
            }
        }
        EndUnlessNetDamage(n) => {
            if !super::alternatives::can_pay_net(g, n) {
                return super::end_from_card(g, uid);
            }
            current(g)?.ask(
                Window::SufferDamage,
                uid,
                [Choice::EndRun, Choice::TakeDamage(n)],
            );
        }
        OptionalAdvance => g.effects(
            Side::Corp,
            uid,
            &[Effect::Corp(trace7_cards::CorpEffect::OptionalAdvance {
                minimum: 0,
            })],
        )?,
        Tag(n) => g.tag(n)?,
        TrashAll(target) => targets::trash_all(g, uid, target)?,
        Trash(rule) => targets::trash(g, uid, rule)?,
        Install(source) => targets::install(g, uid, source)?,
        PreventStealTrash => super::lock_access(g, uid)?,
        InstallIceInward => targets::inward(g, uid)?,
        Gain(n) => g.card_gain(uid, Side::Corp, n)?,
        LoseCredits(n) => {
            g.lose_to_corp(n);
        }
        TagUnlessPay { credits, tags } => {
            if credits > available(g) {
                g.tag(tags)?;
            } else {
                current(g)?.ask(
                    Window::AvoidTag,
                    uid,
                    [Choice::TakeTags(tags), Choice::Pay(credits)],
                );
            }
        }
    }
    Ok(())
}

/// Derive instructions from the printing, preserving the encounter snapshot.
pub fn live_subroutines<'a>(g: &'a Game, p: &'a Piece) -> impl Iterator<Item = Row> + 'a {
    displayed_layout(g, p).1.map(|(_, row)| row)
}

/// The index refers to the saved encounter, not the order in which the
/// current card text displays the rows. A new row has no historical status.
pub fn displayed_subroutines<'a>(
    g: &'a Game,
    p: &'a Piece,
) -> impl Iterator<Item = (Option<usize>, Row)> + 'a {
    let (live, rows) = displayed_layout(g, p);
    align(live.map_or(&[], |r| r.subs.as_slice()), rows).map(|(_, row, index)| (index, row))
}

fn displayed_layout<'a>(
    g: &'a Game,
    p: &'a Piece,
) -> (
    Option<&'a Run>,
    impl Iterator<Item = (grants::RowOrigin, Row)> + 'a,
) {
    let live = g
        .run
        .as_ref()
        .map(Run::displayed)
        .filter(|r| r.ice == Some(p.uid));
    let entering = live.is_some_and(|r| r.phase.name() == "encounter-ice");
    (live, layout(g, p, entering))
}

/// Display, activation and refresh all use this order.
fn layout<'a>(
    g: &'a Game,
    p: &'a Piece,
    entering: bool,
) -> impl Iterator<Item = (grants::RowOrigin, Row)> + 'a {
    use grants::RowOrigin;
    let copies = g
        .run
        .as_ref()
        .map(Run::displayed)
        .filter(|_| entering && !g.silenced_by_host(p.uid))
        .map_or(0, |r| r.copies);
    let facts = IceContext { game: g, card: p };
    let native = g
        .ice_text(p)
        // Unrezzed ice keeps its printed arrows. Its own modifiers cannot
        // add or remove rows yet. Independent grants still apply below.
        .map(|ice| if p.rezzed { ice } else { ice.printed_only() })
        .map(|ice| ice.rows(&facts))
        .into_iter()
        .flatten()
        .map(|row| {
            let origin = match row.label {
                trace7_cards::ice::RowLabel::Printed(index) => RowOrigin::Printed(index),
                _ => RowOrigin::Variable,
            };
            (origin, row)
        });
    grants::prefixes(g, p, entering)
        .chain(native)
        .chain(grants::rows(g, p.uid, entering))
        .flat_map(move |(origin, row)| grants::repeated(row, copies).map(move |row| (origin, row)))
}

pub(crate) fn after_damage(
    g: &mut Game,
    uid: Uid,
    template: trace7_cards::ice::Template,
    report: &trace7_cards::behavior::DamageReport,
) -> Result<()> {
    let row = template.lookup().ok_or("Invalid damage template")?;
    let Subroutine::Damage(hit) = row.instruction else {
        return Err("Expected damage row");
    };
    if hit.ends_run(report) {
        super::end_from_card(g, uid)?;
    } else if matches!(hit.after, AfterDamage::OfferJackOut)
        && !active(g)?.jack_locked()
        && active(g)?.can_afford_exit(g)
    {
        let run = current(g)?;
        run.open(Window::LeaveIce);
        run.focus = Some(uid);
    }
    Ok(())
}
