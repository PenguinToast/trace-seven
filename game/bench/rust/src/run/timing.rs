//! Timing shared by interrupted effects, verification and policy projections.
use crate::game::{Game, Phase};

// Encounter choices and the nested listeners they start share one run
// window, even when the other seat has to order the listeners.
fn encounter_choice_phase(g: &Game) -> &'static str {
    if crate::encounter::resolving_pass(g) {
        "movement"
    } else {
        "encounter-ice"
    }
}

/// A pending choice replaces the decision phase, but the run still reports
/// the timing point where that choice interrupted it.
pub(crate) fn run_phase(g: &Game, run: &crate::run::Run) -> &'static str {
    // A run event stays in play through all delayed choices. Only the
    // current run owns timing. A child run or breach has a new Run value.
    if run.ended {
        return "run-end";
    }
    if let Some(phase) = run.detached_tag {
        return phase.name();
    }
    if matches!(g.phase, Phase::RigChoice | Phase::Trigger | Phase::Effect)
        && let Some(phase) = crate::reactions::trash_run_phase(g)
    {
        return phase.name();
    }
    if let Some(phase) = crate::reactions::swap_phase(g) {
        return phase;
    }
    if run.redirected {
        return "movement";
    }
    if let Some(phase) = crate::rig::untag::run_phase(g) {
        return phase;
    }
    if let Some(phase) = crate::reactions::rez_tag_phase(g) {
        return phase;
    }
    // A Corp installation inside a subroutine keeps the encounter open
    // through ordering and intrinsic prompts, including a facedown reveal.
    if (matches!(
        g.phase,
        Phase::Identity | Phase::RootChoice | Phase::Teia | Phase::Replace
    ) || crate::reactions::ordering(g))
        && crate::reactions::current(g, "install")
        && let Some(parent) = crate::reactions::install_parent(g)
    {
        return parent.run_phase();
    }
    // Pinhole Threading holds success through the access and any trash
    // costs. A forced encounter temporarily owns timing once it begins.
    if (run.other_root.is_some() && run.access_ice.is_none())
        || g.effect.aside_access
        || g.servers.prompt.is_some_and(|p| p.successful())
    {
        return "success";
    }
    // The access receipt owns the phase until its children finish. A tag
    // can transfer the next decision to either identity or the Runner rig
    // after the original root has already left the server.
    if crate::reactions::access_trash(g).is_some() {
        return "breach";
    }
    match g.phase {
        Phase::RootChoice if let Some(phase) = g.servers.prompt.and_then(|p| p.swap_phase()) => {
            phase
        }
        Phase::EncounterIce if run.encounter.is_none() => "movement",
        Phase::EncounterChoice => encounter_choice_phase(g),
        Phase::Break => "encounter-ice",
        Phase::AccessChoice if run.include_root.is_some() && run.encounter.is_some() => {
            "encounter-ice"
        }
        Phase::Damage => g.damage.as_ref().unwrap().run_phase(),
        Phase::Identity | Phase::Replace if let Some(off) = g.identity.synapse => off.run_phase(),
        Phase::Replace if let Some(phase) = g.servers.detached_install() => phase.name(),
        Phase::Replace if crate::encounter::placing(g) => "encounter-ice",
        Phase::Replace if run.vaporframe.is_some() => "breach",
        Phase::Replace | Phase::Program if g.servers.agenda_id().is_some() => "breach",
        Phase::Finished if let Some(phase) = run.lost_in_window => phase,
        Phase::Finished if crate::encounter::resolving_pass(g) => "movement",
        Phase::Finished if run.encounter.is_some() => "encounter-ice",
        // Successful-run damage (e.g. Argus Crackdown) can flatline the
        // Runner before either a normal breach or its replacement.
        Phase::Finished
            if run.successful && !run.breached_target && run.breach_server.is_none() =>
        {
            "success"
        }
        // A free rez from a stolen agenda holds the breach open through
        // its child installs, including the Runner's inclusion decision.
        _ if g.servers.rez_resume == Some(Phase::Agenda) => "breach",
        Phase::IceRez if crate::reactions::current(g, "passIce") => "movement",
        // The trash and its benefit share the priority snapshot. Preserve
        // it across a click decision, an additional cost or a run interrupt.
        Phase::IceRez if let Some(timing) = g.servers.mic => timing.run_phase(),
        Phase::RootChoice if let Some(offer) = g.identity.ob_rez => offer.run_phase(),
        Phase::RigChoice if let Some(timing) = crate::rig::Stop::pending_window(g) => {
            timing.run_phase()
        }
        // Ordering and resolving the rez listeners share the Ob receipt.
        // The paid window still owns timing after its ice has left play,
        // even when a listener hands the decision to the other seat.
        Phase::RootChoice | Phase::IceRez | Phase::RigChoice | Phase::Program
            if let Some(ob) = crate::reactions::ob_rez(g) =>
        {
            ob.run_phase()
        }
        Phase::IceRez if let Some(parent) = crate::reactions::interrupt_parent(g, "rez") => {
            match parent {
                Phase::Agenda | Phase::Access => "breach",
                phase => phase.name(),
            }
        }
        Phase::Finished if let Some(phase) = g.servers.rez_resume => phase.name(),
        Phase::IceRez => g.servers.rez_resume.map_or("approach-ice", |p| p.name()),
        Phase::ApproachIce if crate::approach::vacant(g) => "movement",
        _ if g.servers.rez_resume == Some(Phase::Initiation) => "initiation",
        _ if g.servers.rez_offer.is_some() && g.phase != Phase::Agenda => "approach-ice",
        Phase::BreakerFunding => crate::breakers::funding_window(g, run),
        _ if let Some(p) = g.servers.prompt
            && p.resolving_ice() =>
        {
            p.resume.name()
        }
        _ if let Some(resume) = crate::reactions::interrupted_phase(g)
            .or_else(|| g.servers.prompt.map(|p| p.resume)) =>
        {
            match resume {
                Phase::ApproachIce if crate::approach::vacant(g) => "movement",
                Phase::EncounterIce if run.encounter.is_none() => "movement",
                Phase::EncounterChoice => encounter_choice_phase(g),
                Phase::Toll => "approach-server",
                Phase::RigChoice => crate::rig::choice_phase(g),
                Phase::Access | Phase::Agenda => "breach",
                Phase::Effect => crate::effects::run_phase(g),
                phase => phase.name(),
            }
        }
        Phase::Toll => "approach-server",
        Phase::Identity => crate::identity::run_phase(g),
        _ if g.identity.ob.is_some() => crate::identity::run_phase(g),
        Phase::RigChoice | Phase::Program => match crate::rig::choice_phase(g) {
            phase if crate::rig::vacated_paid_window(g, phase) => "movement",
            phase => phase,
        },
        Phase::Trigger => crate::rig::trigger_phase(g),
        Phase::Effect => crate::effects::run_phase(g),
        Phase::SelectAccess
        | Phase::Access
        | Phase::AccessChoice
        | Phase::Finished
        | Phase::Funding
        | Phase::Agenda => "breach",
        _ => g.phase.name(),
    }
}
