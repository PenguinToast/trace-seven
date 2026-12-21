//! Timing checks for installed Runner cards. A decision whose actual
//! continuation is not implemented must stop before we issue another menu.
use super::{Action, CardId, Game, Kind, Phase, RUNNER, Side, card, programs};
#[cfg(feature = "catalog-probe")]
use crate::catalog_probe::{Effect, effect};

pub(super) fn memory(id: CardId) -> u8 {
    match card(id).id.as_str() {
        "pennyshaver"
        | "aniccam"
        | "rotary"
        | "dzmz_optimizer"
        | "t400_memory_diamond"
        | "hermes"
        | "amanuensis"
        | "carnivore"
        | "masterwork_v37"
        | "pantograph"
        | "swift"
        | "detente"
        | "virtuoso"
        | "methuselah"
        | "bling"
        | "borrowed_goods"
        | "demolisher"
        | "marrow" => 1,
        "keiko" | "supercorridor" | "lilypad" | "endurance" => 2,
        #[cfg(feature = "catalog-probe")]
        _ if matches!(effect(id), Some(Effect::Mu1 | Effect::Mu1Link1)) => 1,
        #[cfg(feature = "catalog-probe")]
        _ if matches!(effect(id), Some(Effect::Mu2)) => 2,
        _ => 0,
    }
}

/// The same damage is applied directly or as one ordered install trigger.
pub(super) fn install_damage(id: CardId) -> Option<(usize, bool)> {
    match card(id).id.as_str() {
        "pan_weave" | "wake_implant_v2a_jrj" | "hippocampic_mechanocytes" => Some((1, false)),
        "begemot" | "marrow" | "zenit_chip_jz_2mj" | "ghosttongue" => Some((1, true)),
        "basilar_synthgland_2kvj" => Some((2, true)),
        _ => None,
    }
}

pub(super) fn program_in_grip(g: &Game) -> bool {
    g.hand(Side::Runner)
        .iter()
        .any(|&id| card(id).kind == Kind::Program)
}

pub(super) fn host_options(g: &Game, out: &mut Vec<Action>) {
    for (i, &id) in g.hand(Side::Runner).iter().enumerate() {
        if card(id).kind == Kind::Program {
            out.push(Action {
                kind: "select",
                purpose: Some("host"),
                hand: Some(i),
                id: Some(id),
                ..Action::default()
            });
        }
    }
    out.push(Action {
        kind: "choice",
        purpose: Some("host"),
        mode: Some("decline"),
        ..Action::default()
    });
}

pub(super) fn host(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut options = Vec::new();
    host_options(g, &mut options);
    if g.side != Side::Runner || !options.contains(&a) {
        return Err("Invalid program to host on Madani");
    }
    if let Some(i) = a.hand {
        g.rig.madani.push(g.deal.runner.hand.remove(i));
        if program_in_grip(g) {
            return Ok(());
        }
    }
    g.rig.hosting = None;
    g.phase = Phase::Response;
    Ok(())
}

/// A card in the play area is still being paid for until payment completes.
pub fn played(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    let first = g.rig.first_event.replace(g.serial) != Some(g.serial);
    let run = programs::matches(id, "run");
    let first_run = run && g.rig.first_run_event.replace(g.serial) != Some(g.serial);
    use crate::reactions::{self, Played, Source, Window, triggers};
    // Payment and the event ordinal belong to its announcement. A manual
    // order can pause here, before the event starts choosing its targets.
    let mut w = Window::nested(g, "played", Phase::Trigger, crate::effects::after_played);
    for (i, p) in g.rig.active(g.serial) {
        let Some(rule) = triggers(p.id).on_played else {
            continue;
        };
        let eligible = match rule {
            Played::Touchstone => first,
            Played::Debbie => run,
            Played::Swift => first_run,
            Played::Nebula => return Err("Unexpected played listener in rig"),
        };
        if eligible {
            w.push(Source::rig(g, i)?, "played", |g, a| {
                let p = &mut g.rig.pieces[a.rig.ok_or("Missing played source")?];
                match triggers(p.id).on_played {
                    Some(Played::Touchstone) => {
                        p.credit += 1;
                        p.used = Some(g.serial);
                    }
                    Some(Played::Debbie) => p.credit += 1,
                    Some(Played::Swift) => g.clicks[RUNNER] += 1,
                    _ => return Err("Unexpected played source"),
                }
                reactions::resume(g)
            });
        }
    }
    if w.is_empty() {
        return crate::effects::after_played(g);
    }
    w.start(g)
}

pub fn before_action(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if g.phase == Phase::Access
        && a.access == Some("ability")
        && a.access_rig.is_some()
        && !(a.purpose == Some("host")
            && a.access_rig
                .and_then(|i| g.rig.pieces.get(i))
                .is_some_and(|p| card(p.id).id == "cupellation"))
    {
        return Err("Unsupported Runner hosting during access");
    }
    Ok(())
}
