//! Match the entire award before either player resolves an ability. Conditions
//! use the original access server. Prompts and costs use the board at resolution.
use super::{
    Action, CardId, Game, Handler, Origin, Phase, Result, Side, Site, Source, Steal, Window,
    resume, triggers,
};
use crate::{corp::agendas, identity, rig::companions, servers::roots};

pub(crate) fn collect(g: &mut Game, window: &mut Window, id: CardId) -> Result {
    use Steal::*;
    // Printed steal text follows the stolen copy through Divested Trust.
    // It is independent of the active listeners, even on a stolen-active card.
    let print = triggers(id);
    if print.steal {
        let slot = g.scored[1]
            .len()
            .checked_sub(1)
            .ok_or("Missing stolen agenda")?;
        window.push(
            Source::runner_score(g, slot, print.stolen_active)?,
            "steal",
            agendas::stolen_text,
        );
    }

    // Consume the occurrence even without Cacophony or with a blanked ID.
    let first = companions::note_steal(g);
    let epiphany = identity::top::power(g);
    let first_agenda = g.servers.agenda_turn != Some(g.serial);
    let run = g.run.as_ref().ok_or("Missing steal run")?;
    let server = run.access_server();
    let mut add = |source: Source| -> Result {
        let Some(rule) = triggers(source.id).on_steal else {
            return Ok(());
        };
        let identity = source.origin == Origin::Identity;
        let rig = matches!(source.origin, Origin::Rig(_));
        let scored = matches!(source.origin, Origin::CorpScore(_));
        let root = matches!(
            source.origin,
            Origin::Board {
                site: (_, false, _),
                ..
            }
        );
        let ice = matches!(
            source.origin,
            Origin::Board {
                site: (_, true, _),
                ..
            }
        );
        let retained = matches!(source.origin, Origin::Persistent(_));
        let here = match source.origin {
            Origin::Board { site, .. } => site.0 == server,
            Origin::Persistent(i) => run.removed_tucana[i].server == server,
            _ => false,
        };
        let (valid_origin, matched, fire): (bool, bool, Handler) = match rule {
            Tao => (identity, true, tao),
            Epiphany => (identity, epiphany, |g, _| {
                g.identity.power += 1;
                resume(g)
            }),
            Poetri => (identity, true, poetri),
            Thule => (identity, true, |g, _| {
                restore_access(g);
                crate::run::breach_cards::thule(g)
            }),
            Cacophony => (rig, first, |g, a| {
                *g.rig.pieces[slot(a)?].power.get_or_insert(0) += 1;
                resume(g)
            }),
            Fencer | Mystic | Paladin | Trickster => (rig, true, |g, a| {
                g.rig.pieces[slot(a)?].credit += 1;
                resume(g)
            }),
            Daeg | Nanuq => (rig, true, |g, a| {
                companions::score_or_steal(g, slot(a)?, Phase::Access);
                after_rig(g)
            }),
            Hermes | Pantograph => (rig, true, |g, a| {
                agendas::runner_offer(g, slot(a)?)?;
                after_rig(g)
            }),
            Divested => (scored, true, roots::divest),
            Lamplighter => (ice, here, |g, a| roots::rewards::lamplighter(g, site(a)?)),
            Perfect => (root, here, power),
            RedRoom => (root, first_agenda, power),
            Phat => (root, first_agenda, |g, a| {
                roots::phat(g, site(a)?, Phase::Access)
            }),
            Vera => (root, true, |g, a| {
                if g.deal.runner.hand.is_empty() {
                    return resume(g);
                }
                roots::vera(g, site(a)?, Phase::Access);
                Ok(())
            }),
            Tucana => (root || retained, here, agendas::research::tucana),
        };
        if !valid_origin {
            return Err("Invalid steal listener origin");
        }
        if matched {
            window.push(source, "steal", fire);
        }
        Ok(())
    };

    // Window chooses active player first. Keep the referee's order within
    // each seat, then append any persistent effects after active sources.
    if let Some(source) = Source::active_identity(g, Side::Runner) {
        add(source)?;
    }
    for (i, _) in g.rig.active(g.serial) {
        add(Source::rig(g, i)?)?;
    }
    if let Some(source) = Source::active_identity(g, Side::Corp) {
        add(source)?;
    }
    for (site, _) in roots::rewards::listeners(g) {
        add(Source::installed(g, site)?)?;
    }
    for i in 0..g.scored[0].len() {
        add(Source::corp_score(g, i)?)?;
    }
    for (i, grid) in run.removed_tucana.iter().enumerate() {
        add(Source::persistent(i, grid.copy.id))?;
    }
    Ok(())
}

fn slot(a: Action) -> Result<usize> {
    a.rig.ok_or("Missing Runner steal installation")
}

fn site(a: Action) -> Result<Site> {
    a.site.ok_or("Missing installed steal source")
}

fn power(g: &mut Game, a: Action) -> Result {
    roots::rewards::charge(g, site(a)?)?;
    resume(g)
}

fn after_rig(g: &mut Game) -> Result {
    match g.phase {
        Phase::Agenda | Phase::RigChoice => Ok(()),
        Phase::Trigger => resume(g),
        _ => Err("Unexpected Runner steal phase"),
    }
}

fn stolen(g: &Game) -> Result<CardId> {
    g.run
        .as_ref()
        .and_then(|r| r.stolen_focus)
        .ok_or("Missing steal identity target")
}

fn tao(g: &mut Game, _: Action) -> Result {
    if identity::tao::offer(g, Some(stolen(g)?)) {
        return Ok(());
    }
    resume(g)
}

fn restore_access(g: &mut Game) {
    g.phase = Phase::Access;
    g.side = Side::Runner;
}

fn poetri(g: &mut Game, _: Action) -> Result {
    restore_access(g);
    if agendas::poetri(g, stolen(g)?) {
        return Ok(());
    }
    resume(g)
}
