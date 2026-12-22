//! Enter the encountered ice and fire each unbroken row in order.
//! Subroutine choices keep the current row marked fired until they resume.
use super::breakers::{live, long_pump};
use super::*;
use trace7_cards::{Ice, Modifier, Subroutine};

pub(super) fn ice(g: &Game) -> Result<(Uid, Ice)> {
    let uid = active(g)?.ice.ok_or("Missing ice")?;
    let p = g.piece(uid).ok_or("Ice left play")?;
    let d = definition(p.id)
        .and_then(|d| d.ice)
        .ok_or("Missing ice text")?;
    Ok((uid, d))
}

/// Expanded with current counters for both the board and resolution.
pub fn subroutines(p: &Piece) -> impl Iterator<Item = Subroutine> {
    let rule = definition(p.id);
    let extra = if rule.is_some_and(|d| d.modifiers.contains(&Modifier::EndRunPerPower)) {
        p.power.max(0) as usize
    } else {
        0
    };
    let printed = rule.and_then(|d| d.ice).map_or(&[][..], |ice| ice.subs);
    std::iter::repeat_n(Subroutine::EndRun, extra).chain(printed.iter().copied())
}

pub(super) fn enter(g: &mut Game) -> Result<()> {
    let (uid, _) = ice(g)?;
    let p = g.piece(uid).ok_or("Missing ice")?;
    if !p.rezzed {
        current(g)?.movement(Some(uid));
        return Ok(());
    }
    let mut count = subroutines(p).count();
    if let Some(text) = definition(p.id) {
        for modifier in text.modifiers {
            if let Modifier::ThreatEndRunPerTag(n) = modifier
                && g.corp.points.max(g.runner.points) >= i16::from(*n)
            {
                count += usize::from(g.runner.tags);
            }
        }
    }
    let r = current(g)?;
    r.subs = vec![Sub::default(); count];
    r.open(Window::EncounterIce);
    if routes::offer_bypass(g, uid)? {
        return Ok(());
    }
    g.trigger(uid, Event::Encountered)
}

impl Run {
    pub(super) fn movement(&mut self, passed: Option<Uid>) {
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
        self.open(Window::Movement);
    }
}

fn installable(g: &Game, hq_only: bool) -> impl Iterator<Item = &Piece> {
    let more = if hq_only {
        &[][..]
    } else {
        g.corp.discard.as_slice()
    };
    g.corp.hand.iter().chain(more).filter(|p| {
        matches!(
            p.id.card().kind,
            Kind::Agenda | Kind::Asset | Kind::Upgrade | Kind::Ice
        )
    })
}

pub(super) fn targets(g: &Game, r: &Run, out: &mut Vec<Action>) {
    match r.phase {
        Window::SelectTrash => out.extend(
            g.rig
                .iter()
                .filter(|p| !r.programs_only || p.id.card().kind == Kind::Program)
                .map(|p| Action::Select(p.uid)),
        ),
        Window::Install => {
            out.extend(installable(g, r.hq_only).map(|p| Action::Select(p.uid)));
            out.push(Action::Encounter(Choice::Decline));
        }
        Window::InstallAt => {
            if let Some(p) = r.installing.and_then(|uid| g.piece(uid)) {
                g.install_options(p, out);
            }
        }
        _ => {}
    }
}

fn continue_firing(g: &mut Game) -> Result<()> {
    g.side = Side::Runner;
    current(g)?.open(Window::Fire);
    Ok(())
}

pub(super) fn apply(g: &mut Game, a: Action) -> Result<()> {
    use Action::Encounter;
    use Window::*;
    match (active(g)?.phase, a) {
        (Enter | SufferDamage, Encounter(Choice::EndRun)) | (LeaveIce, Action::Answer(true)) => {
            finish(g)?
        }
        (SufferDamage, Encounter(Choice::TakeDamage(n))) => {
            g.damage(usize::from(n), trace7_cards::behavior::Damage::Net)?;
            current(g)?.open(Fire);
        }
        (Enter, Encounter(Choice::TakeTags(n))) => {
            g.tag(n)?;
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
        (TrashProgram, Encounter(Choice::EndRun)) => finish(g)?,
        (TrashProgram, Encounter(Choice::TrashProgram)) => current(g)?.phase = SelectTrash,
        (SelectTrash, Action::Select(uid)) => {
            let r = current(g)?;
            if r.trash_reward != 0 {
                let n = std::mem::take(&mut r.trash_reward);
                let source = r.focus.ok_or("Missing trash source")?;
                g.effects(Side::Corp, source, &[Effect::Gain(n)])?;
            }
            g.trash_by(Side::Corp, uid)?;
            continue_firing(g)?;
        }
        (Install, Encounter(Choice::Decline)) => continue_firing(g)?,
        (Install, Action::Select(uid)) => {
            let r = current(g)?;
            r.installing = Some(uid);
            r.phase = InstallAt;
        }
        (
            InstallAt,
            Action::Install {
                uid,
                server: Some(server),
                cost,
            },
        ) => {
            current(g)?.installing = None;
            continue_firing(g)?;
            g.install_corp(uid, server, cost)?;
        }
        (InwardInstall, Encounter(choice)) => {
            continue_firing(g)?;
            if let Choice::InstallIce(uid) = choice {
                let r = active(g)?;
                let server = r.server.clone();
                g.install_inward(uid, &server, r.position - 1)?;
            }
        }
        _ => return Err("Invalid encounter action"),
    }
    Ok(())
}

/// Advance one printed row. A payment, install or optional jack-out can
/// pause here, so mark the row fired before yielding the decision.
pub(super) fn fire(g: &mut Game) -> Result<()> {
    let (uid, _) = ice(g)?;
    // A replacement can trash the ice whose subroutine is resolving.
    let installed = g.installed().any(|p| p.uid == uid && p.rezzed);
    let r = current(g)?;
    let Some(index) = r.subs.iter().position(live).filter(|_| installed) else {
        let mut boosts = std::mem::take(&mut r.boosts);
        boosts.retain(|(uid, _)| long_pump(g, *uid));
        let r = current(g)?;
        r.boosts = boosts;
        r.weakened = 0;
        let source = r.subs.first().and_then(|row| row.by);
        r.movement(installed.then_some(uid));
        if installed
            && !source
                .and_then(|source| g.piece(source))
                .is_some_and(|p| p.id.card().has_subtype("decoder"))
        {
            g.trigger(uid, Event::PassedWithoutDecoder)?;
        }
        return Ok(());
    };
    r.subs[index].fired = true;
    use Subroutine::*;
    let p = g.piece(uid).ok_or("Missing ice")?;
    let instruction = live_subroutines(g, p)
        .nth(index)
        .ok_or("Invalid firing row")?;
    match instruction {
        EndRun => finish(g)?,
        TrashThisIce => g.trash(uid)?,
        GainAndEndRun(n) => {
            g.corp.credits += n;
            finish(g)?;
        }
        EndAtThreat(n) => {
            if g.runner.points.max(g.corp.points) >= i16::from(n) {
                finish(g)?;
            }
        }
        CoreDamage(n) => g.damage(usize::from(n), trace7_cards::behavior::Damage::Core)?,
        NetDamageIfTagged { minimum, amount } => {
            if g.runner.tags >= minimum {
                g.damage(usize::from(amount), trace7_cards::behavior::Damage::Net)?;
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
        NetDamage(n) => g.damage(usize::from(n), trace7_cards::behavior::Damage::Net)?,
        NetDamageThenJackOut(n) => {
            g.damage(usize::from(n), trace7_cards::behavior::Damage::Net)?;
            if g.winner.is_none() {
                current(g)?.open(Window::LeaveIce);
                current(g)?.focus = Some(uid);
            }
        }
        NetDamageEndIfOdd(n) => {
            g.damage(usize::from(n), trace7_cards::behavior::Damage::Net)?;
            if g.winner.is_none()
                && g.runner
                    .discard
                    .last()
                    .and_then(|p| p.id.card().cost)
                    .is_some_and(|v| v % 2 != 0)
            {
                finish(g)?;
            }
        }
        Tag(n) => g.tag(n)?,
        TrashProgramOrEndRun => {
            if !g.rig.iter().any(|p| p.id.card().kind == Kind::Program) {
                return finish(g);
            }
            let r = current(g)?;
            r.programs_only = true;
            r.ask(
                Window::TrashProgram,
                uid,
                [Choice::EndRun, Choice::TrashProgram],
            );
            g.side = Side::Corp;
        }
        TrashProgram if g.rig.iter().any(|p| p.id.card().kind == Kind::Program) => {
            let r = current(g)?;
            r.programs_only = true;
            r.open(Window::SelectTrash);
            r.focus = Some(uid);
            g.side = Side::Corp;
        }
        TrashInstalledRunner | TrashInstalledRunnerAndGain(_) => {
            let reward = if let TrashInstalledRunnerAndGain(n) = instruction {
                n
            } else {
                0
            };
            if g.rig.is_empty() {
                g.corp.credits += reward;
                return Ok(());
            }
            let r = current(g)?;
            r.trash_reward = reward;
            r.programs_only = false;
            r.open(Window::SelectTrash);
            r.focus = Some(uid);
            g.side = Side::Corp;
        }
        OptionalInstallFromHq | OptionalInstallFromHqOrArchives => {
            let hq_only = instruction == OptionalInstallFromHq;
            if installable(g, hq_only).next().is_none() {
                return Ok(());
            }
            let r = current(g)?;
            r.hq_only = hq_only;
            r.open(Window::Install);
            r.focus = Some(uid);
            g.side = Side::Corp;
        }
        TrashProgram => {}
        PreventStealTrash => current(g)?.locked = true,
        InstallIceInward => {
            let mut choices = g
                .corp
                .hand
                .iter()
                .chain(&g.corp.discard)
                .filter(|p| p.id.card().kind == Kind::Ice)
                .map(|p| Choice::InstallIce(p.uid))
                .collect::<Vec<_>>();
            if !choices.is_empty() {
                choices.push(Choice::Decline);
                current(g)?.ask(Window::InwardInstall, uid, choices);
                g.side = Side::Corp;
            }
        }
        Gain(n) => g.corp.credits += n,
        LoseCredits(n) => g.runner.credits = (g.runner.credits - n).max(0),
        EndIfCreditsAtMost(n) => {
            if g.runner.credits <= n {
                finish(g)?;
            }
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

/// Extra end-the-run rows are fixed when the encounter begins. Tags gained
/// from this ice during resolution must not increase its own row count.
pub fn live_subroutines(g: &Game, p: &Piece) -> impl Iterator<Item = Subroutine> {
    let active_count = g
        .run
        .as_ref()
        .filter(|r| r.ice == Some(p.uid))
        .map_or(0, |r| r.subs.len());
    let gained = active_count.saturating_sub(subroutines(p).count());
    subroutines(p).chain(std::iter::repeat_n(Subroutine::EndRun, gained))
}
