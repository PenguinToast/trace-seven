//! Scored agendas that change the attacked server or reward derezzing ice.
use crate::catalog::{Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use crate::servers::Site;

pub(crate) fn available(g: &Game) -> bool {
    let Some(run) = &g.run else {
        return false;
    };
    !run.standalone
        && !run.ended
        && !run.successful
        && run.ganked.is_none()
        && matches!(
            g.phase,
            Phase::Initiation
                | Phase::ApproachIce
                | Phase::EncounterIce
                | Phase::Movement
                | Phase::Inward
                | Phase::ApproachServer
        )
        && !(run.server == "archives"
            && g.phase == Phase::ApproachIce
            && !run.redirected
            && !crate::approach::vacant(g)
            && run.position == g.servers.sites[2].ice.len())
}

pub(crate) fn redirect(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    if !available(g) {
        return Err("Unavailable Proprionegation redirect");
    }
    if g.phase == Phase::EncounterIce
        && (crate::encounter::nested(g)
            || g.run
                .as_ref()
                .and_then(|r| r.encounter.as_ref())
                .is_some_and(|e| card(e.ice).id == "cloud_eater"))
    {
        return Err("Unsupported Proprionegation during a forced or reactive encounter");
    }
    super::agendas::spend(g, slot)?;
    let run = g.run.as_mut().unwrap();
    run.server = "archives";
    run.position = g.servers.sites[2].ice.len();
    run.redirected = true;
    run.approached = false;
    g.passed = false;
    Ok(())
}

pub(crate) fn restart(g: &mut Game) -> bool {
    let Some(run) = &mut g.run else {
        return false;
    };
    if !std::mem::take(&mut run.redirected) {
        return false;
    }
    run.encounter = None;
    run.vacated = false;
    g.side = Side::Runner;
    crate::approach::start(g);
    true
}

// Run-start effects wait for the active Runner's reactions to finish.
// Installed cards precede scored cards, including in manual order menus.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Source {
    Installed(Site, u32),
    Stegodon(usize),
    Laboratory(usize),
    Sync(CardId),
}

impl Source {
    pub(crate) fn order(self, g: &Game) -> Action {
        let (id, site, corp_score) = match self {
            Self::Installed(site, _) => (g.servers.get(site).unwrap().id, Some(site), None),
            Self::Sync(id) => (id, None, None),
            Self::Stegodon(slot) | Self::Laboratory(slot) => (g.scored[0][slot], None, Some(slot)),
        };
        Action {
            kind: "choice",
            purpose: Some("order"),
            trigger: Some("runStart"),
            id: Some(id),
            site,
            corp_score,
            corp_other: if matches!(self, Self::Sync(_)) {
                let removed = &g.servers.removed;
                let slot = g.delayed.lockdown_slot.unwrap_or(removed.len());
                Some(
                    removed[..slot]
                        .iter()
                        .filter(|&&c| card(c).side == Side::Corp)
                        .count(),
                )
            } else {
                None
            },
            ..Default::default()
        }
    }
}

fn stegodon(id: CardId) -> bool {
    card(id).id == "stegodon_mk_iv"
}

pub(crate) fn collect(g: &mut Game) -> Result<(), &'static str> {
    let spent = &g.identity.agendas.stegodon;
    let mut labs = g
        .identity
        .agendas
        .lab
        .iter()
        .filter(|(_, server)| server.is_none());
    let laboratory = labs.next().map(|&(slot, _)| slot);
    if labs.next().is_some() {
        return Err("Unsupported multiple Lightning Laboratory run-start offers");
    }
    for (slot, &id) in g.scored[0].iter().enumerate() {
        if stegodon(id) && !spent.contains(&(slot, g.serial)) {
            g.servers.subscriptions.push(Source::Stegodon(slot));
        } else if laboratory == Some(slot) {
            g.servers.subscriptions.push(Source::Laboratory(slot));
        }
    }
    // Resolving lockdowns follow installed and scored sources in the
    // Corp's public run-start order menu.
    if let Some(id) = g
        .delayed
        .lockdown
        .filter(|&id| card(id).id == "sync_rerouting")
    {
        g.servers.subscriptions.push(Source::Sync(id));
    }
    Ok(())
}

pub(crate) fn targets(g: &Game) -> impl Iterator<Item = Action> + '_ {
    let server = g.run.as_ref().unwrap().server;
    g.servers
        .iter()
        .filter(move |s| s.id != server)
        .flat_map(|s| {
            s.ice.iter().enumerate().filter_map(move |(i, p)| {
                p.rezzed.then_some(Action {
                    kind: "select",
                    site: Some((s.id, true, i)),
                    id: Some(p.id),
                    ..Default::default()
                })
            })
        })
}

pub(crate) fn resolve(g: &mut Game, slot: usize, a: Action) -> Result<(), &'static str> {
    let Some(site) = a.site else {
        return Ok(());
    };
    if !targets(g).any(|candidate| candidate == a) {
        return Err("Invalid Stegodon target");
    }
    let used = &mut g.identity.agendas.stegodon;
    used.retain(|&(_, serial)| serial == g.serial);
    used.push((slot, g.serial));
    let p = g.servers.get_mut(site).unwrap();
    p.rezzed = false;
    p.seen = true;
    p.extra.lycian_types = 0;
    crate::rig::hosts::saci(g, site);
    g.credits[0] += 1;
    Ok(())
}

pub(crate) fn penalty(g: &Game) -> i16 {
    if g.run.as_ref().is_some_and(|r| r.derezzed_ice) {
        2 * g.scored[0].iter().filter(|&&id| stegodon(id)).count() as i16
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game, servers::Installed};

    fn ice(instance: u32, rezzed: bool) -> Installed {
        Installed {
            instance,
            id: id("palisade").unwrap(),
            rezzed,
            seen: false,
            serial: 1,
            advancement: 0,
            faceup_agenda: false,
            credit: 0,
            power: 0,
            extra: Default::default(),
        }
    }

    fn pick(g: &mut Game, test: impl Fn(&Action) -> bool) {
        let mut actions = vec![];
        g.actions(&mut actions);
        let a = actions
            .iter()
            .find(|a| test(a))
            .unwrap_or_else(|| panic!("Missing {:?} action: {actions:?}", g.phase));
        g.apply(*a).unwrap();
    }

    fn pass(g: &mut Game) {
        pick(g, |a| a.kind == "continue");
    }

    #[test]
    fn redirect_during_encounter_skips_unbroken_rows_then_restarts_outside_archives() {
        let mut g = test_game(Side::Runner, &[], 4, 10);
        g.servers.sites[0].ice.push(ice(1, true));
        g.servers.sites[2].ice.push(ice(2, false));
        for _ in 0..2 {
            g.scored[0].push(id("proprionegation").unwrap());
            super::super::agendas::load_counters(&mut g, 1);
        }
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        for _ in 0..5 {
            pass(&mut g);
        }
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::EncounterIce));
        pick(&mut g, |a| a.corp_score == Some(1));
        assert_eq!(g.side, Side::Corp);
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "movement"
        );
        assert!(!super::super::agendas::can_spend(&g, 1));
        pass(&mut g);
        pass(&mut g);
        assert_eq!(g.phase, Phase::ApproachIce);
        let run = g.run.as_ref().unwrap();
        assert_eq!(
            (run.server, run.position, run.passed_ice),
            ("archives", 1, 0)
        );
        assert!(run.encounter.is_none());
        assert!(!available(&g));
        pass(&mut g);
        pass(&mut g);
        assert_eq!(g.phase, Phase::Movement);
        pass(&mut g);
        pick(&mut g, |a| a.corp_score == Some(0));
        pass(&mut g);
        pass(&mut g);
        assert_eq!(g.phase, Phase::ApproachIce);
        assert_eq!(g.run.unwrap().passed_ice, 1);
    }

    #[test]
    fn run_start_orders_sync_after_installed_cards_and_waits_for_the_payment() {
        let mut g = test_game(Side::Runner, &[], 4, 5);
        let mut asset = ice(1, true);
        asset.id = id("tiered_subscription").unwrap();
        g.servers.sites[1].root.push(asset);
        // A previously removed Corp card precedes the lockdown. Cards on
        // the Runner side or removed after it do not shift its slot.
        g.servers.removed = vec![
            id("palisade").unwrap(),
            id("sure_gamble").unwrap(),
            id("hedge_fund").unwrap(),
        ];
        g.delayed.lockdown_slot = Some(2);
        g.delayed.lockdown = id("sync_rerouting").ok();
        let before = g.credits[0];
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        let mut order = vec![];
        g.actions(&mut order);
        assert_eq!((g.side, order.len()), (Side::Corp, 2));
        assert_eq!(order[0].site, Some(("rd", false, 0)));
        assert_eq!(order[1].corp_other, Some(1));
        assert_eq!(order[1].id, g.delayed.lockdown);
        for first in order {
            assert_eq!(first.trigger, Some("runStart"));
            let mut branch = g.clone();
            branch.apply(first).unwrap();
            assert_eq!((branch.side, branch.phase), (Side::Runner, Phase::Effect));
            assert_eq!(branch.credits[0], before + i16::from(first.site.is_some()));
            pick(&mut branch, |a| a.answer == Some(true));
            assert_eq!(branch.credits, [before + 1, 1]);
            assert_eq!(
                (branch.side, branch.phase),
                (Side::Runner, Phase::Initiation)
            );
            assert!(branch.servers.subscriptions.is_empty());
        }
    }

    #[test]
    fn stegodon_tracks_ice_derezzed_by_other_sources_only_for_that_run() {
        let mut g = test_game(Side::Runner, &["cleaver"], 4, 10);
        pick(&mut g, |a| a.kind == "play");
        pass(&mut g);
        pass(&mut g);
        let base = crate::breakers::strength(&g, 0);
        g.scored[0].push(id("stegodon_mk_iv").unwrap());
        let hq = ("hq", true, 0);
        g.servers.sites[0].ice.push(ice(1, true));
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        // The ice on the attacked server cannot pay Stegodon's ability.
        assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
        assert_eq!(crate::breakers::strength(&g, 0), base);
        g.servers.get_mut(hq).unwrap().rezzed = false;
        crate::rig::hosts::saci(&mut g, hq);
        assert_eq!(crate::breakers::strength(&g, 0), base - 2);
        assert!(g.identity.agendas.stegodon.is_empty());
        g.servers.get_mut(hq).unwrap().rezzed = true;
        crate::rig::hosts::saci(&mut g, hq);
        assert_eq!(crate::breakers::strength(&g, 0), base - 2);
        crate::run::finish(&mut g);
        assert_eq!(crate::breakers::strength(&g, 0), base);
    }

    #[test]
    fn stegodon_orders_each_copy_and_only_spends_when_a_target_is_chosen() {
        let mut g = test_game(Side::Runner, &["cleaver"], 4, 10);
        pick(&mut g, |a| a.kind == "play");
        pass(&mut g);
        pass(&mut g);
        let base = crate::breakers::strength(&g, 0);
        g.scored[0] = vec![id("stegodon_mk_iv").unwrap(); 2];
        g.servers.sites[0].ice.push(ice(1, true));
        g.servers.sites[1].ice.push(ice(2, true));
        let money = g.credits[0];
        pick(&mut g, |a| a.kind == "run" && a.server == Some("archives"));
        pick(&mut g, |a| {
            a.trigger == Some("runStart") && a.corp_score == Some(1)
        });
        pick(&mut g, |a| a.site == Some(("rd", true, 0)));
        assert_eq!(g.credits[0], money + 1);
        assert!(!g.servers.sites[1].ice[0].rezzed);
        assert_eq!(crate::breakers::strength(&g, 0), base - 4);
        pick(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.identity.agendas.stegodon, [(1, g.serial)]);
        assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
        for _ in 0..4 {
            pass(&mut g);
        }
        pick(&mut g, |a| a.kind == "jack-out");
        assert_eq!(crate::breakers::strength(&g, 0), base);
        pass(&mut g);
        pass(&mut g);
        pick(&mut g, |a| a.kind == "run" && a.server == Some("archives"));
        pick(&mut g, |a| a.site == Some(("hq", true, 0)));
        assert_eq!(g.credits[0], money + 2);
        assert_eq!(g.identity.agendas.stegodon.len(), 2);
    }
}
