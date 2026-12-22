//! Enter the encountered ice and fire each unbroken row in order.
//! Subroutine choices keep the current row marked fired until they resume.
use super::breakers::{live, long_pump};
use super::*;
use trace7_cards::ice::{AfterDamage, InstallFrom, Penalty};
use trace7_cards::{Ice, Subroutine, ice::Row};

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
        return Ok(());
    }
    let count = text.row_count(&IceContext { game: g, card: p }, g.stats());
    let r = current(g)?;
    r.subs = vec![Sub::default(); count];
    r.full_break_triggered = false;
    r.breaks.skip = std::mem::take(&mut r.breaks.skip_next);
    r.open(Window::EncounterIce);
    if routes::offer_bypass(g, uid)? {
        return Ok(());
    }
    start_triggers(g, uid)
}

pub(super) fn start_triggers(g: &mut Game, uid: Uid) -> Result<()> {
    breakers::on_encounter(g, uid)?;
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

fn installable(g: &Game, source: InstallFrom) -> impl Iterator<Item = &Piece> {
    use crate::corp::install::fits;
    let more = match source {
        InstallFrom::Hq => &[][..],
        InstallFrom::HqOrArchives | InstallFrom::FreeFromHqOrArchives => g.corp.discard.as_slice(),
    };
    let new_remote = g.can_create_remote();
    g.corp.hand.iter().chain(more).filter(move |p| {
        (new_remote && fits(p, "new")) || g.servers.iter().any(|site| fits(p, &site.id))
    })
}

pub(super) fn targets(g: &Game, r: &Run, out: &mut Vec<Action>) {
    match r.phase {
        Window::SelectTrash => out.extend(
            g.rig
                .iter()
                .filter(|p| r.trash.is_some_and(|rule| rule.accepts(p.id.card())))
                .map(|p| Action::Select(p.uid)),
        ),
        Window::Install => {
            out.extend(installable(g, r.install_source).map(|p| Action::Select(p.uid)));
            out.push(Action::Encounter(Choice::Decline));
        }
        Window::InstallAt => {
            if let Some(p) = r.installing.and_then(|uid| g.piece(uid)) {
                if r.install_source == InstallFrom::FreeFromHqOrArchives {
                    out.extend(
                        g.install_destinations(p)
                            .map(|(server, _)| Action::Install {
                                uid: p.uid,
                                server: Some(server.to_owned()),
                                cost: 0,
                            }),
                    );
                } else {
                    g.install_options(p, out);
                }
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

pub(super) fn offer_payment(g: &mut Game, uid: Uid, cost: i16, penalty: Penalty) -> Result<()> {
    if cost > available(g) {
        return resolve_penalty(g, penalty);
    }
    // Paying on entry returns priority to the Runner. Paying a fired row
    // continues at the next unresolved subroutine instead.
    let phase = match active(g)?.phase {
        Window::Fire => Window::IceToll,
        Window::EncounterIce => Window::EncounterToll,
        _ => return Err("Unexpected ice cost"),
    };
    current(g)?.ask(phase, uid, [Choice::Pay(cost), Choice::Resolve(penalty)]);
    Ok(())
}

fn resolve_penalty(g: &mut Game, penalty: Penalty) -> Result<()> {
    match penalty {
        Penalty::EndRun => finish(g),
        Penalty::Tag => g.tag(1),
        Penalty::NetDamage(n) => g.damage(usize::from(n), trace7_cards::behavior::Damage::Net),
    }
}

pub(super) fn apply(g: &mut Game, a: Action) -> Result<()> {
    use Action::Encounter;
    use Window::*;
    match (active(g)?.phase, a) {
        (phase @ (IceToll | EncounterToll), Encounter(option)) => {
            current(g)?.open(if phase == IceToll { Fire } else { EncounterIce });
            match option {
                Choice::Pay(cost) => payment(g, cost)?,
                Choice::Resolve(penalty) => resolve_penalty(g, penalty)?,
                _ => return Err("Invalid payment"),
            }
        }
        (JackOutOrDamage(n), Action::Answer(jack_out)) => {
            if jack_out {
                return finish(g);
            }
            continue_firing(g)?;
            resolve_penalty(g, Penalty::NetDamage(n))?;
        }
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
            // The effect stack resolves the payout after any trash triggers.
            let n = r.trash.take().ok_or("Missing trash rule")?.gain;
            if n != 0 {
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
    let next = r
        .subs
        .iter()
        .enumerate()
        .skip(usize::from(r.breaks.skip))
        .find_map(|(i, row)| live(row).then_some(i));
    let Some(index) = next.filter(|_| installed) else {
        let mut boosts = std::mem::take(&mut r.boosts);
        boosts.retain(|(uid, _)| long_pump(g, *uid));
        let r = current(g)?;
        r.boosts = boosts;
        r.weakened = 0;
        let source = r.subs.first().and_then(|row| row.by);
        r.movement(installed.then_some(uid));
        if installed {
            g.trigger(uid, Event::PassedIce)?;
        }
        if installed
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
    use Subroutine::*;
    let p = g.piece(uid).ok_or("Missing ice")?;
    let instruction = live_subroutines(g, p)
        .nth(index)
        .ok_or("Invalid firing row")?;
    match instruction.instruction {
        Trace(_) => {
            let trace7_cards::ice::RowLabel::Printed(index) = instruction.label else {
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
        LoseClicks(n) => g.runner.clicks = g.runner.clicks.saturating_sub(n),
        TrashThisIce => g.trash(uid)?,
        Resolve(effects) => g.effects(Side::Corp, uid, effects)?,
        PayOr { credits, penalty } => offer_payment(g, uid, credits, penalty)?,
        NetUnlessJackOut(amount) => {
            let r = current(g)?;
            r.open(Window::JackOutOrDamage(amount));
            r.focus = Some(uid);
        }
        MandatoryPayment(cost) => effect(g, uid, Effect::PayIfAbleOrEndRun(cost))?,
        RunnerGain(amount) => g.runner.credits += amount,
        OnFire(_) => g.trigger(uid, Event::Subroutine)?,
        Strengthen(amount) => {
            // Ice installed later in the run was outside this effect's scope.
            let boosts = &mut g.run.as_mut().ok_or("Missing run")?.ice_strength;
            for ice in g.servers.iter().flat_map(|s| &s.ice) {
                if let Some((_, total)) = boosts.iter_mut().find(|(id, _)| *id == ice.uid) {
                    *total += amount;
                } else {
                    boosts.push((ice.uid, amount));
                }
            }
        }
        EndIf(test) => {
            if test(g.stats()) {
                finish(g)?;
            }
        }
        Damage(hit) => {
            if g.runner.tags >= hit.minimum_tags {
                let report = g.deal_damage(usize::from(hit.amount), hit.kind)?;
                if g.winner.is_none() {
                    if hit.ends_run(&report) {
                        finish(g)?;
                    } else if matches!(hit.after, AfterDamage::OfferJackOut) {
                        let run = current(g)?;
                        run.open(Window::LeaveIce);
                        run.focus = Some(uid);
                    }
                }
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
        Trash(rule) => {
            if !g.rig.iter().any(|p| rule.accepts(p.id.card())) {
                if rule.or_end_run {
                    return finish(g);
                }
                if rule.gain != 0 {
                    g.effects(Side::Corp, uid, &[Effect::Gain(rule.gain)])?;
                }
                return Ok(());
            }
            let r = current(g)?;
            r.trash = Some(rule);
            if rule.or_end_run {
                r.ask(
                    Window::TrashProgram,
                    uid,
                    [Choice::EndRun, Choice::TrashProgram],
                );
            } else {
                r.open(Window::SelectTrash);
                r.focus = Some(uid);
            }
            g.side = Side::Corp;
        }
        OptionalInstall(source) => {
            if installable(g, source).next().is_none() {
                return Ok(());
            }
            let r = current(g)?;
            r.install_source = source;
            r.open(Window::Install);
            r.focus = Some(uid);
            g.side = Side::Corp;
        }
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
    let count = g
        .run
        .as_ref()
        .filter(|r| r.ice == Some(p.uid))
        .map_or(0, |r| r.subs.len());
    let facts = IceContext { game: g, card: p };
    definition(p.id)
        .and_then(|d| d.ice)
        .map(|ice| ice.rows(&facts, count))
        .into_iter()
        .flatten()
}
