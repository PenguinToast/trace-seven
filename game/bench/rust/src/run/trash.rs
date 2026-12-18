//! Runner trash during an access or encounter. Reserve first-use triggers when matching and
//! resolve in the chosen order, even when the printed ability has no effect.
use super::{Action, CardId, Game, Phase, Side, card};
use crate::reactions::{self, Source, Trash, Window, triggers};
use crate::servers::{Site, roots};

/// Match before uninstalling the root. A surviving source follows its physical
/// installation through slot shifts. An active source seeing its own removal
/// instead comes last, after the ordinary listeners, as in eventSources().
#[derive(Default)]
pub(crate) struct Listeners {
    active: Vec<Source>,
    retained: bool,
}

impl Listeners {
    pub(crate) fn collect(g: &mut Game, target: Site) -> Result<Self, &'static str> {
        let first = g.servers.installed_trash.replace(g.serial) != Some(g.serial);
        let mut listeners = Self::default();
        for (site, p) in roots::sources(g) {
            let matches = match triggers(p.id).on_trash {
                Some(Trash::Hostile) => first,
                Some(Trash::Yakov) => target.0 == site.0,
                None | Some(Trash::Resonator) => false,
                _ => return Err("Unsupported root trash listener"),
            };
            if matches {
                if site == target {
                    listeners.retained = true;
                } else {
                    listeners.active.push(Source::installed(g, site)?);
                }
            }
        }
        // Scored agendas follow active installations and precede a removed
        // source that is still eligible to see its own trash.
        if first && g.active == Side::Runner {
            for (i, &id) in g.scored[0].iter().enumerate() {
                if triggers(id).on_trash == Some(Trash::Trend) {
                    listeners.active.push(Source::corp_score(g, i)?);
                }
            }
        }
        Ok(listeners)
    }

    fn append(self, g: &Game, id: CardId, w: &mut Window) -> Result<(), &'static str> {
        for source in self.active {
            w.push(source, "trash", installed);
        }
        if self.retained {
            w.push(Source::removed_root(g, id)?, "trash", installed);
        }
        Ok(())
    }

    pub(crate) fn encounter(
        self,
        g: &mut Game,
        id: CardId,
        finish: fn(&mut Game) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        let mut w = Window::nested(g, "trash", Phase::EncounterChoice, finish);
        runner_listeners(g, &mut w)?;
        self.append(g, id, &mut w)?;
        w.start(g)
    }
}

/// Reserve once-per-turn flags while matching. Apply the rewards only when
/// the physical source is still active at its chosen resolution time.
pub(crate) fn runner_listeners(g: &mut Game, w: &mut Window) -> Result<(), &'static str> {
    // The next Corp turn checks who caused the trash, irrespective of
    // where the card was or which player made the choice (The Nihilist).
    // A new trash during that Corp turn must not change the last turn.
    if g.active == Side::Runner {
        g.rig.trashed = true;
    }
    if crate::identity::top::power(g) {
        w.push(Source::identity(g, Side::Corp), "trash", power);
    }
    crate::rig::tags::first_trash(g, w)
}

pub(super) fn open(
    g: &mut Game,
    id: CardId,
    draw: bool,
    payout: Option<bool>,
    listeners: Listeners,
) -> Result<(), &'static str> {
    let mut w = Window::trash(Phase::AccessChoice, id, draw, finish);
    if let Some(pays) = payout {
        let archive = Source::archive(g, g.discard[0].len() - 1)?;
        w.push(archive, "trash", if pays { printed } else { inert });
    }
    runner_listeners(g, &mut w)?;
    listeners.append(g, id, &mut w)?;
    if w.is_empty() {
        return super::finish_trash_effects(g, id, draw);
    }
    w.start(g)
}

fn inert(g: &mut Game, _: Action) -> Result<(), &'static str> {
    reactions::resume(g)
}

fn printed(g: &mut Game, a: Action) -> Result<(), &'static str> {
    // A nested ability can change the legal hand before this offer.
    let id = a.id.ok_or("Missing printed trash ability")?;
    if card(id).id == "public_access_plaza" {
        if crate::identity::take_tag(g)? {
            g.identity.breach_tag = Some(crate::identity::BreachTag::Plaza);
            return Ok(());
        }
        return reactions::resume(g);
    }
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

fn installed(g: &mut Game, a: Action) -> Result<(), &'static str> {
    match triggers(a.id.ok_or("Missing installed trash listener")?).on_trash {
        Some(Trash::Yakov) => {
            g.credits[0] += 2;
            return reactions::resume(g);
        }
        Some(Trash::Trend) => {
            if g.clicks[1] == 0 {
                g.delayed.next_clicks += 1;
                return reactions::resume(g);
            }
            g.run.as_mut().ok_or("Missing trash run")?.trend = a.id;
            g.side = Side::Runner;
            return Ok(());
        }
        Some(Trash::Hostile) => {}
        _ => return Err("Unsupported installed trash effect"),
    }
    let phase = if g.phase == Phase::EncounterChoice {
        "encounter-ice"
    } else {
        "breach"
    };
    g.side = Side::Runner;
    crate::encounter::reactions::meat(g, 2, crate::encounter::Resume::Reaction(phase))?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game, run::Run};

    fn menu(g: &Game) -> Vec<Action> {
        let mut rows = Vec::new();
        g.actions(&mut rows);
        rows
    }

    fn accessing_yakov() -> Game {
        let mut g = test_game(
            Side::Corp,
            &["yakov_erikovich_avdakov", "hostile_architecture"],
            3,
            20,
        );
        for server in ["rd", "new"] {
            for kind in ["play", "rez", "continue", "continue"] {
                let a = menu(&g)
                    .into_iter()
                    .find(|a| a.kind == kind && (kind != "play" || a.server == Some(server)))
                    .unwrap();
                g.apply(a).unwrap();
            }
        }
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.credits[1] = 10;
        g.deal.runner.hand = vec![id("steelskin_scarring").unwrap(), id("cleaver").unwrap()];
        g.run = Some(Run {
            server: "rd",
            roots: vec![0],
            ..Run::default()
        });
        super::super::begin_access(&mut g).unwrap();
        g
    }

    #[test]
    fn retained_yakov_follows_hostile_and_waits_for_its_damage_interrupt() {
        let mut g = accessing_yakov();
        let balance = g.credits[0];
        let trash = menu(&g)
            .into_iter()
            .find(|a| a.access == Some("trash"))
            .unwrap();
        g.apply(trash).unwrap();
        let yakov = id("yakov_erikovich_avdakov").unwrap();
        let order = menu(&g);
        assert_eq!(g.credits[0], balance);
        assert_eq!((g.phase, g.side), (Phase::AccessChoice, Side::Corp));
        assert_eq!(order.len(), 2);
        assert!(order.iter().all(|a| a.trigger == Some("trash")));
        assert_eq!(order[0].site, Some(("remote1", false, 0)));
        assert_eq!((order[1].id, order[1].archives), (Some(yakov), Some(0)));
        for (i, action) in order.into_iter().enumerate() {
            let mut branch = g.clone();
            branch.apply(action).unwrap();
            assert_eq!((branch.phase, branch.side), (Phase::Damage, Side::Runner));
            assert_eq!(
                branch.run.as_ref().unwrap().visible_access(&branch),
                Some(yakov)
            );
            assert_eq!(branch.credits[0], balance + if i == 0 { 0 } else { 2 });
            let decline = menu(&branch)
                .into_iter()
                .find(|a| a.answer == Some(false))
                .unwrap();
            branch.apply(decline).unwrap();
            assert_eq!(branch.credits[0], balance + 2);
            assert_eq!(branch.discard[1].len(), 2);
            assert!(branch.run.is_none());
        }
    }

    #[test]
    fn later_installed_trash_still_pays_yakov_without_repeat_damage() {
        let mut g = accessing_yakov();
        g.servers.installed_trash = Some(g.serial);
        let balance = g.credits[0];
        let trash = menu(&g)
            .into_iter()
            .find(|a| a.access == Some("trash"))
            .unwrap();
        g.apply(trash).unwrap();
        assert_eq!(g.credits[0], balance + 2);
        assert_eq!(g.deal.runner.hand.len(), 2);
        assert!(g.run.is_none());
    }
}
