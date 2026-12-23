//! Enter the encountered ice and fire each unbroken row in order.
//! Subroutine choices keep the current row marked fired until they resume.
use super::breakers::{live, long_pump};
use super::*;
use trace7_cards::ice::{AfterDamage, Penalty};
use trace7_cards::{Ice, Subroutine, ice::Row};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Assignment {
    pub source: Uid,
    pub site: String,
    pub spent: bool,
}

impl Game {
    pub(crate) fn assigned_sub(&self, ice: Uid) -> Option<crate::PrintId> {
        let r = self.run.as_ref()?;
        if r.ice != Some(ice)
            || !matches!(
                r.phase,
                Window::EncounterIce | Window::Fire | Window::Bypass
            )
        {
            return None;
        }
        r.assigned.iter().find_map(|source| {
            self.rig
                .iter()
                .find(|p| p.uid == *source && p.faceup)
                .map(|p| p.id)
        })
    }
}

pub(super) fn ice(g: &Game) -> Result<(Uid, Ice)> {
    let uid = active(g)?.ice.ok_or("Missing ice")?;
    let p = g.piece(uid).ok_or("Ice left play")?;
    let d = definition(p.id)
        .and_then(|d| d.ice)
        .ok_or("Missing ice text")?;
    Ok((uid, d))
}

pub(super) fn enter(g: &mut Game) -> Result<()> {
    let (uid, text) = ice(g)?;
    let p = g.piece(uid).ok_or("Missing ice")?;
    if !p.rezzed {
        current(g)?.movement(Some(uid));
        return crate::runner::notify_host(g, Event::HostPassed, uid);
    }
    grants::entering(current(g)?, uid);
    let p = g.piece(uid).ok_or("Missing ice")?;
    let facts = IceContext { game: g, card: p };
    let count = text.row_count(&facts, g.stats());
    let copies = active(g)?.copies;
    let rows = text
        .rows(&facts, count)
        .chain(grants::rows(g, uid, true))
        .flat_map(|row| grants::repeated(row, copies))
        .map(|row| Sub {
            granted: !matches!(row.label, trace7_cards::ice::RowLabel::Printed(_)),
            ..Sub::default()
        })
        .collect();
    let r = g.run.as_mut().ok_or("Missing run")?;
    r.assigned.clear();
    for assignment in &mut g.runner_state.assignments {
        if assignment.site == r.server && !assignment.spent {
            assignment.spent = true;
            r.assigned.push(assignment.source);
        }
    }
    r.subs = rows;
    r.encounters = r.encounters.saturating_add(1);
    r.full_break_triggered = false;
    r.trash_limit_reached = false;
    r.breaks.skip = std::mem::take(&mut r.breaks.skip_next);
    r.breaks.blocked = std::mem::take(&mut r.breaks.block_next);
    r.jack_until_encounter = false;
    r.open(Window::EncounterIce);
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
            BypassAt::FirstEncounter => r.encounters == 1,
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
    pub(crate) fn run_bypass(&self) -> Option<&'static trace7_cards::BypassLimit> {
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
        self.runner.clicks = self
            .runner
            .clicks
            .checked_sub(cost)
            .ok_or("Cannot pay for bypass")?;
        routes::pass_bypassed(self, uid)
    }
}

fn ordinary_encounter(g: &mut Game, uid: Uid) -> Result<()> {
    if routes::offer_bypass(g, uid)? {
        return Ok(());
    }
    start_triggers(g, uid)
}

pub(super) fn start_triggers(g: &mut Game, uid: Uid) -> Result<()> {
    breakers::on_encounter(g, uid)?;
    if g.piece(uid)
        .is_some_and(|p| g.matches_trigger(p, Event::Encountered))
    {
        current(g)?.encounter_prevented = false;
        g.queue.push(crate::effects::Task::EncounterAbility(uid));
        crate::runner::notify_on(g, Event::BeforeEncounterAbility, Some(uid))?;
    }
    crate::runner::notify_on(g, Event::EncounteredIce, Some(uid))?;
    crate::runner::notify_host(g, Event::HostEncountered, uid)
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
        self.broke_subroutine |= self.subs.iter().any(|row| row.broken);
        if passed.is_some() {
            self.passed += 1;
        }
        if self.spec.gain_after_per_passed > 0
            && let Some(uid) = passed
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
        return resolve_penalty(g, penalty);
    }
    offer_toll(g, uid, Choice::Pay(cost), penalty)
}

pub(super) fn offer_clicks(g: &mut Game, uid: Uid, clicks: u8, penalty: Penalty) -> Result<()> {
    if g.runner.clicks < clicks {
        return resolve_penalty(g, penalty);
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

fn resolve_penalty(g: &mut Game, penalty: Penalty) -> Result<()> {
    match penalty {
        Penalty::EndRun => finish(g),
        Penalty::Tag => g.tag(1),
        Penalty::NetDamage(n) => g.offer_damage(
            active(g)?.ice,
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
            let (window, side) = current(g)?.toll_resume.take().unwrap_or((
                if phase == IceToll { Fire } else { EncounterIce },
                Side::Runner,
            ));
            current(g)?.open(window);
            g.side = side;
            match option {
                Choice::Pay(cost) => payment(g, cost)?,
                Choice::Spend(n) => g.spend(Side::Runner, n)?,
                Choice::Resolve(penalty) => resolve_penalty(g, penalty)?,
                _ => return Err("Invalid payment"),
            }
        }
        (CorpContinue, Encounter(Choice::EndRun)) => finish(g)?,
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
            payment(g, n)?;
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
            continue_firing(g)?;
            resolve_penalty(g, Penalty::NetDamage(n))?;
        }
        (LeaveIce, Action::Answer(true)) => return super::jack_out(g),
        (Enter | SufferDamage, Encounter(Choice::EndRun)) => finish(g)?,
        (SufferDamage, Encounter(Choice::TakeDamage(n))) => {
            g.damage_cost(usize::from(n), trace7_cards::behavior::Damage::Net)?;
            current(g)?.open(Fire);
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
            payment(g, n)?;
            current(g)?.open(Fire);
        }
        (LeaveIce, Action::Answer(false)) => current(g)?.open(Fire),
        _ => return Err("Invalid encounter action"),
    }
    Ok(())
}

/// Advance one printed row. A payment, install or optional jack-out can
/// pause here, so mark the row fired before yielding the decision.
pub(super) fn fire(g: &mut Game) -> Result<()> {
    let (uid, _) = ice(g)?;
    // A replacement can trash the ice whose subroutine is resolving.
    let rezzed = g.installed().find(|p| p.uid == uid).map(|p| p.rezzed);
    let installed = rezzed.is_some();
    let r = current(g)?;
    let next = r
        .subs
        .iter()
        .enumerate()
        .skip(usize::from(r.breaks.skip))
        .find_map(|(i, row)| live(row).then_some(i));
    let Some(index) = next.filter(|_| rezzed == Some(true) && r.bypassed != Some(uid)) else {
        let mut boosts = std::mem::take(&mut r.boosts);
        boosts.retain(|(uid, _)| long_pump(g, *uid));
        let r = current(g)?;
        r.boosts = boosts;
        r.breaks.encounter_bonus.clear();
        r.weakened = 0;
        let source = r.subs.first().and_then(|row| row.by);
        r.movement(installed.then_some(uid));
        if rezzed == Some(true) {
            g.trigger(uid, Event::PassedIce)?;
        }
        if installed {
            crate::runner::notify_host(g, Event::HostPassed, uid)?;
        }
        if rezzed == Some(true)
            && !source
                .and_then(|source| g.piece(source))
                .is_some_and(|p| p.id.card().has_subtype("decoder"))
        {
            g.trigger(uid, Event::PassedWithoutDecoder)?;
        }
        // The task stack resolves encounter-end abilities before passing.
        return crate::runner::after_break(g);
    };
    r.subs[index].fired = true;
    r.resolved_subroutine = true;
    if r.spec.power_on_fire
        && let Some(source) = r.source
    {
        let p = g.piece_mut(source).ok_or("Missing run event")?;
        p.power = p.power.checked_add(1).ok_or("Power counter limit")?;
    }
    g.record_occurrence(crate::Occurrence::Fired);
    use Subroutine::*;
    if let Some(id) = g.assigned_sub(uid)
        && let Some(rule) = definition(id).and_then(|d| d.assignment)
    {
        current(g)?.subs[index].replacement = Some(id);
        return g.damage_from(
            uid,
            usize::from(rule.net),
            trace7_cards::behavior::Damage::Net,
        );
    }
    let p = g.piece(uid).ok_or("Missing ice")?;
    let instruction = live_subroutines(g, p)
        .nth(index)
        .ok_or("Invalid firing row")?;
    match instruction.instruction {
        Trace(_) => {
            use trace7_cards::ice::RowLabel;
            let (RowLabel::Printed(index) | RowLabel::Copied(index)) = instruction.label else {
                return Err("Trace requires a printed origin");
            };
            let row = u16::try_from(index).map_err(|_| "Invalid trace row")?;
            crate::trace::begin(
                g,
                uid,
                trace7_cards::trace::Bid {
                    row: Some(row),
                    ..trace7_cards::trace::Bid::ABILITY
                },
            )?;
        }
        EndRun => finish(g)?,
        GrantOtherIce => grants::future(g, uid, false)?,
        GrantNextIce => grants::future(g, uid, true)?,
        CopyNextRows => {
            let r = current(g)?;
            r.next_copies = r.next_copies.checked_add(1).ok_or("Too many copied rows")?;
        }
        LoseClicks(n) => g.runner.clicks = g.runner.clicks.saturating_sub(n),
        TrashThisIce => g.trash(uid)?,
        Resolve(effects) => g.effects(Side::Corp, uid, effects)?,
        PayOr { credits, penalty } => offer_payment(g, uid, credits, penalty)?,
        NetUnlessJackOut(amount) if active(g)?.jack_locked() => {
            resolve_penalty(g, Penalty::NetDamage(amount))?;
        }
        NetUnlessJackOut(amount) => {
            let r = current(g)?;
            r.open(Window::JackOutOrDamage(amount));
            r.focus = Some(uid);
        }
        MandatoryPayment(cost) => effect(g, uid, Effect::PayIfAbleOrEndRun(cost))?,
        CorpPayToContinue(cost) => {
            if g.corp.credits < cost {
                return finish(g);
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
            if chooser == Side::Runner && g.runner.hand.is_empty() {
                return finish(g);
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
        Dynamic(_, instruction) => {
            let card = g.piece(uid).ok_or("Missing source")?;
            if let Some(next) = instruction(&IceContext { game: g, card }) {
                g.effects(Side::Corp, uid, &[next])?;
            }
        }
        Strengthen(amount) => {
            // Ice installed later in the run was outside this effect's scope.
            let run = g.run.as_mut().ok_or("Missing run")?;
            for ice in g.servers.iter().flat_map(|s| &s.ice) {
                run.strengthen(ice.uid, amount);
            }
        }
        EndIf(test) => {
            if test(g.stats()) {
                finish(g)?;
            }
        }
        Damage(hit) => {
            if g.runner.tags >= hit.minimum_tags {
                let after = if matches!(hit.after, AfterDamage::Continue) {
                    crate::prevention::After::Continue
                } else {
                    crate::prevention::After::Ice { index }
                };
                g.offer_damage(Some(uid), usize::from(hit.amount), hit.kind, after)?;
            }
        }
        EndUnlessNetDamage(n) => {
            if g.runner.hand.len() < usize::from(n) {
                return finish(g);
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
        TrashAll(target) => targets::trash_all(g, target)?,
        Trash(rule) => targets::trash(g, uid, rule)?,
        Install(source) => targets::install(g, uid, source)?,
        PreventStealTrash => current(g)?.locked = true,
        InstallIceInward => targets::inward(g, uid)?,
        Gain(n) => g.gain(Side::Corp, n)?,
        LoseCredits(n) => {
            g.lose_credits(Side::Runner, n);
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
pub fn live_subroutines(g: &Game, p: &Piece) -> impl Iterator<Item = Row> {
    let live = g.run.as_ref().filter(|r| r.ice == Some(p.uid));
    let entering = live.is_some_and(|r| r.phase.name() == "encounter-ice");
    let added = grants::rows(g, p.uid, entering);
    let copies = live.map_or(0, |r| r.copies);
    let count = live.map_or(0, |r| {
        (r.subs.len() / (usize::from(copies) + 1)).saturating_sub(added.clone().count())
    });
    let facts = IceContext { game: g, card: p };
    definition(p.id)
        .and_then(|d| d.ice)
        .map(|ice| ice.rows(&facts, count))
        .into_iter()
        .flatten()
        .chain(added)
        .flat_map(move |row| grants::repeated(row, if entering { copies } else { 0 }))
}

pub(crate) fn after_damage(
    g: &mut Game,
    uid: Uid,
    index: usize,
    report: &trace7_cards::behavior::DamageReport,
) -> Result<()> {
    let ice = g.piece(uid).ok_or("Missing ice")?;
    let row = live_subroutines(g, ice)
        .nth(index)
        .ok_or("Invalid damage row")?;
    let Subroutine::Damage(hit) = row.instruction else {
        return Err("Expected damage row");
    };
    if let AfterDamage::ExtraIfChosenType(amount) = hit.after
        && let Some(&(_, kind)) = active(g)?
            .card_types
            .iter()
            .find(|(source, _)| *source == uid)
        && report.trashed.iter().any(|id| id.card().kind == kind)
    {
        // Resolve a fresh, preventable packet without replaying this trigger.
        g.offer_damage(
            Some(uid),
            amount.into(),
            hit.kind,
            crate::prevention::After::Continue,
        )?;
    }
    if hit.ends_run(report) {
        finish(g)?;
    } else if matches!(hit.after, AfterDamage::OfferJackOut) && !active(g)?.jack_locked() {
        let run = current(g)?;
        run.open(Window::LeaveIce);
        run.focus = Some(uid);
    }
    Ok(())
}
