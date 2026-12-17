//! One access trash window. Reserve first-use triggers when matching and
//! resolve in the chosen order, even when the printed ability has no effect.
use super::{Action, CardId, Game, Phase, Side, card};
use crate::reactions::{self, Source, Window};

pub(super) fn open(
    g: &mut Game,
    id: CardId,
    draw: bool,
    payout: Option<bool>,
    epiphany: bool,
    hostile: Option<Source>,
) -> Result<(), &'static str> {
    let mut window = Window::trash(Phase::AccessChoice, id, draw, finish);
    if let Some(rezzed) = payout {
        let archive = Source::archive(g, g.discard[0].len() - 1)?;
        window.push(archive, "trash", if rezzed { printed } else { inert });
    }
    if epiphany {
        window.push(Source::identity(g, Side::Corp), "trash", power);
    }
    if let Some(source) = hostile {
        window.push(source, "trash", damage);
    }
    window.start(g)
}

fn inert(g: &mut Game, _: Action) -> Result<(), &'static str> {
    reactions::resume(g)
}

fn printed(g: &mut Game, a: Action) -> Result<(), &'static str> {
    // A nested ability can change the legal hand before this offer.
    let id = a.id.ok_or("Missing printed trash ability")?;
    if card(id).id == "vaporframe_fabricator"
        && crate::servers::roots::utility::installable(g)
            .next()
            .is_none()
    {
        return reactions::resume(g);
    }
    g.phase = Phase::AccessChoice;
    g.side = Side::Corp;
    Ok(())
}

fn power(g: &mut Game, _: Action) -> Result<(), &'static str> {
    g.identity.power += 1;
    reactions::resume(g)
}

fn damage(g: &mut Game, _: Action) -> Result<(), &'static str> {
    g.phase = Phase::Access;
    g.side = Side::Runner;
    crate::encounter::reactions::meat(g, 2, crate::encounter::Resume::Hostile)?;
    if g.winner.is_some() || g.phase == Phase::Damage {
        return Ok(());
    }
    reactions::resume(g)
}

fn finish(g: &mut Game, id: CardId, draw: bool) -> Result<(), &'static str> {
    g.side = Side::Runner;
    g.phase = Phase::Access;
    super::finish_trash_effects(g, id, draw)
}
