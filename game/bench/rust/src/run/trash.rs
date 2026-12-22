//! One access trash window. Reserve first-use triggers when matching and
//! resolve in the chosen order, even when the printed ability has no effect.
use super::{Action, CardId, Game, Phase, Side, card};
use crate::reactions::{self, Handler, Source, Window};
use crate::servers::{Site, roots};

/// Match before uninstalling the root. A surviving source follows its physical
/// installation through slot shifts. An active source seeing its own removal
/// instead comes last, after the ordinary listeners, as in eventSources().
#[derive(Default)]
pub(super) struct Listeners {
    active: Vec<Source>,
    retained: bool,
}

impl Listeners {
    pub(super) fn collect(
        g: &Game,
        target: Option<Site>,
        first: bool,
    ) -> Result<Self, &'static str> {
        let mut listeners = Self::default();
        for (site, p) in roots::sources(g) {
            if !reactions::triggers(p.id).on_trash {
                continue;
            }
            let matches = match card(p.id).id.as_str() {
                "hostile_architecture" => first,
                // Non-access trashes pay Yákov at their own removal site.
                "yakov_erikovich_avdakov" => target.is_some_and(|t| t.0 == site.0),
                "storgotic_resonator" => false, // requires a Corp trash
                _ => return Err("Unsupported root trash listener"),
            };
            if matches {
                if Some(site) == target {
                    listeners.retained = true;
                } else {
                    listeners.active.push(Source::installed(g, site)?);
                }
            }
        }
        Ok(listeners)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.active.is_empty() && !self.retained
    }

    pub(super) fn encounter_damage(self) -> Result<bool, &'static str> {
        // Encounters still resume one damage source through their own parent.
        if self.active.len() > 1 {
            return Err("Unsupported simultaneous installed trash triggers");
        }
        Ok(!self.active.is_empty())
    }
}

pub(super) fn open(
    g: &mut Game,
    id: CardId,
    draw: bool,
    payout: Option<bool>,
    epiphany: bool,
    listeners: Listeners,
) -> Result<(), &'static str> {
    let mut window = Window::trash(Phase::AccessChoice, id, draw);
    if let Some(rezzed) = payout {
        let archive = Source::archive(g, g.discard[0].len() - 1)?;
        window.push(
            archive,
            "trash",
            if rezzed {
                Handler::TrashPrinted
            } else {
                Handler::TrashInert
            },
        );
    }
    if epiphany {
        window.push(
            Source::identity(g, Side::Corp),
            "trash",
            Handler::TrashPower,
        );
    }
    for source in listeners.active {
        window.push(source, "trash", Handler::TrashListener);
    }
    if listeners.retained {
        window.push(
            Source::removed_root(g, id)?,
            "trash",
            Handler::TrashListener,
        );
    }
    window.start(g)
}

pub(crate) fn inert(g: &mut Game, _: Action) -> Result<(), &'static str> {
    reactions::resume(g)
}

pub(crate) fn printed(g: &mut Game, a: Action) -> Result<(), &'static str> {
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

pub(crate) fn power(g: &mut Game, _: Action) -> Result<(), &'static str> {
    g.identity.power += 1;
    reactions::resume(g)
}

pub(crate) fn installed(g: &mut Game, a: Action) -> Result<(), &'static str> {
    match card(a.id.ok_or("Missing installed trash listener")?)
        .id
        .as_str()
    {
        "yakov_erikovich_avdakov" => {
            g.credits[0] += 2;
            return reactions::resume(g);
        }
        "hostile_architecture" => {}
        _ => return Err("Unsupported installed trash effect"),
    }
    g.phase = Phase::Access;
    g.side = Side::Runner;
    crate::encounter::reactions::meat(g, 2, crate::encounter::Resume::Hostile)?;
    if g.winner.is_some() || g.phase == Phase::Damage {
        return Ok(());
    }
    reactions::resume(g)
}

pub(crate) fn finish(g: &mut Game, id: CardId, draw: bool) -> Result<(), &'static str> {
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
