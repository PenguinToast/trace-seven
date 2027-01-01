//! A system follows its actual installed card. The acquired list survives
//! derezzes and moves so missing a first occurrence cannot reset an ordinal.
use crate::{
    Effect, Game, Kind, PrintId, Result,
    Side::{self, Corp, Runner},
    Uid, definition,
    run::central,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use trace7_cards::{
    behavior::Damage,
    heist::{Boon, Design, Threat, design},
};
use trace7_heist::{Ice, Job, Route, System};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Systems {
    owned: [Vec<PrintId>; 2],
    serial: u32,
    used: Vec<PrintId>,
    host: Option<PrintId>,
    probing: bool,
}

impl Systems {
    pub(super) fn new(route: &Route) -> Self {
        let [corp, runner] = route.control();
        Self {
            owned: [
                corp.into_iter().map(|k| design(k).print(Corp)).collect(),
                runner
                    .into_iter()
                    .map(|k| design(k).print(Runner))
                    .collect(),
            ],
            serial: 0,
            used: Vec::new(),
            host: None,
            probing: false,
        }
    }
}

mod simulation;
pub(crate) use simulation::open_headquarters;

pub(super) fn bind(g: &mut Game) -> Result<()> {
    let raid = g.heist.as_mut().ok_or("Missing Heist attempt")?;
    raid.systems.host = raid.attempt().probe_host();
    let raid = g.heist.as_ref().ok_or("Missing Heist attempt")?;
    for &id in raid.systems.owned.iter().flatten() {
        if definition(id).and_then(|d| d.system).is_none()
            || !g.installed().any(|piece| piece.id == id)
        {
            return Err("Missing physical Heist system");
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Physical {
    print: PrintId,
    text: &'static Design,
    active: Option<Uid>,
}

impl Physical {
    /// A reward belongs to the active system. The paid command that
    /// brought it online or ended the turn resumes with its own cause.
    fn source(self, g: &Game) -> Result<crate::Cause> {
        let source = self
            .active
            .and_then(|uid| g.piece(uid))
            .ok_or("Inactive Heist system")?;
        Ok(crate::Cause::CardOnly(source.into()))
    }

    fn reward(self, g: &mut Game, credits: i16) -> Result<()> {
        g.with_source(self.source(g)?, |g| g.gain(self.print.card().side, credits))
    }

    fn fund_run(self, g: &mut Game, amount: i16) -> Result<()> {
        g.with_source(self.source(g)?, |g| {
            let run = g.run.as_mut().ok_or("Missing run")?;
            run.credits = run.credits.checked_add(amount).ok_or("Run credit limit")?;
            g.record_income(Runner, crate::Pool::Run, amount);
            Ok(())
        })
    }
}

fn installed(g: &Game, print: PrintId) -> Option<Uid> {
    let piece = if print.card().side == Runner {
        g.rig.iter().find(|p| p.id == print && p.faceup)
    } else {
        g.servers
            .iter()
            .flat_map(|s| &s.root)
            .find(|p| p.id == print && p.rezzed && !g.suppressed(p.uid))
    };
    piece.map(|p| p.uid)
}

fn owned(g: &Game, side: Side) -> impl Iterator<Item = Physical> + '_ {
    g.heist
        .iter()
        .flat_map(move |h| &h.systems.owned[side as usize])
        .filter_map(|&print| {
            Some(Physical {
                print,
                text: definition(print)?.system?,
                active: installed(g, print),
            })
        })
}

fn active(g: &Game, side: Side) -> impl Iterator<Item = Physical> + '_ {
    owned(g, side).filter(|p| p.active.is_some())
}

pub fn spent(g: &Game, print: PrintId) -> bool {
    if print.card().side == Corp
        && definition(print)
            .and_then(|d| d.system)
            .is_some_and(|d| matches!(d.threat, Threat::FirstSteal { .. }))
    {
        return g.this_turn.stole;
    }
    g.heist
        .as_ref()
        .is_some_and(|h| h.systems.serial == g.serial && h.systems.used.contains(&print))
}

#[derive(Clone, Copy)]
enum Limit {
    /// The occurrence passes even while the card is not active.
    Ordinal,
    /// A later eligible occurrence can still collect the unspent benefit.
    Once,
}

fn claim(g: &mut Game, system: Physical, limit: Limit) -> Option<Uid> {
    if spent(g, system.print) {
        return None;
    }
    if system.active.is_some() || matches!(limit, Limit::Ordinal) {
        let state = &mut g.heist.as_mut()?.systems;
        if state.serial != g.serial {
            state.used.clear();
            state.serial = g.serial;
        }
        state.used.push(system.print);
    }
    system.active
}

// The acquired list is fixed for the raid. Check each physical card at the
// point of use so a derez or a move between reactions takes immediate effect.
fn on_each(
    g: &mut Game,
    side: Side,
    mut f: impl FnMut(&mut Game, Physical) -> Result<()>,
) -> Result<()> {
    let mut index = 0;
    while let Some(&print) = g
        .heist
        .as_ref()
        .and_then(|h| h.systems.owned[side as usize].get(index))
    {
        let text = definition(print)
            .and_then(|d| d.system)
            .ok_or("Unknown Heist system")?;
        let physical = Physical {
            print,
            text,
            active: installed(g, print),
        };
        f(g, physical)?;
        index += 1;
    }
    Ok(())
}

pub(crate) fn run_start(g: &mut Game) -> Result<()> {
    let Some(raid) = &mut g.heist else {
        return Ok(());
    };
    raid.systems.probing = false;
    let r = g.run.as_ref().ok_or("Missing run")?;
    let remote = !central(&r.server);
    let ice = r.position;
    let event = r
        .source
        .and_then(|uid| g.piece(uid))
        .is_some_and(|p| p.id.card().is_run_event());
    // Use the opening pool even if an earlier system awards credits.
    let pool = g.runner.credits;
    if g.this_turn.ran.len() == 2 {
        on_each(g, Corp, |g, p| {
            if let Threat::SecondRun(n) = p.text.threat
                && claim(g, p, Limit::Ordinal).is_some()
            {
                p.reward(g, n)?;
            }
            Ok(())
        })?;
    }
    on_each(g, Runner, |g, p| {
        let bonus = match p.text.boon {
            Boon::LowPool { maximum, credits } if pool <= maximum => credits,
            Boon::ProtectedRemote { maximum } if remote && ice > 0 => maximum.min(ice as i16),
            Boon::RunEvent(n) if event => {
                if claim(g, p, Limit::Ordinal).is_some() {
                    p.reward(g, n)?;
                }
                return Ok(());
            }
            _ => return Ok(()),
        };
        if claim(g, p, Limit::Ordinal).is_some() {
            p.fund_run(g, bonus)?;
        }
        Ok(())
    })
}

pub(crate) fn ice_rezzed(g: &mut Game) -> Result<()> {
    if g.heist.is_none()
        || !g
            .run
            .as_ref()
            .is_some_and(|r| r.phase != crate::run::Window::RunEnd)
    {
        return Ok(());
    }
    if active(g, Runner)
        .any(|p| matches!(p.text.boon, Boon::FailedProbe { .. }) && !spent(g, p.print))
    {
        g.heist.as_mut().unwrap().systems.probing = true;
    }
    on_each(g, Corp, |g, p| {
        if let Threat::RezIce(n) = p.text.threat
            && claim(g, p, Limit::Ordinal).is_some()
        {
            p.reward(g, n)?;
        }
        Ok(())
    })
}

fn patched(g: &Game, host: PrintId) -> bool {
    g.rig.iter().any(|p| p.id == host && p.faceup)
}

fn probing(g: &Game) -> bool {
    g.heist.as_ref().is_some_and(|h| h.systems.probing)
        && g.run.as_ref().is_some_and(|r| r.unsuccessful(g))
}

pub(crate) fn run_end(g: &mut Game) -> Result<()> {
    if !probing(g)
        || !g
            .heist
            .as_ref()
            .and_then(|h| h.systems.host)
            .is_some_and(|id| patched(g, id))
    {
        return Ok(());
    }
    on_each(g, Runner, |g, p| {
        if let Boon::FailedProbe { credits, cards } = p.text.boon
            && let Some(uid) = claim(g, p, Limit::Once)
        {
            g.effects(Runner, uid, &[Effect::Gain(credits), Effect::Draw(cards)])?;
        }
        Ok(())
    })
}

pub(crate) fn runner_install(g: &mut Game, kind: Kind) -> Result<()> {
    if g.heist.is_none() {
        return Ok(());
    }
    if kind == Kind::Program {
        on_each(g, Runner, |g, p| {
            if let Boon::ProgramInstall { credits, cards } = p.text.boon
                && let Some(uid) = claim(g, p, Limit::Ordinal)
            {
                // The draw is the second half of this reward. Keep its
                // exact payment across a replacement or a private selection.
                g.with_source(p.source(g)?, |g| {
                    let reward = g.card_income(uid, Runner, credits, crate::Pool::Credits)?;
                    g.during_event(reward, |g| g.effects(Runner, uid, &[Effect::Draw(cards)]))
                })?;
            }
            Ok(())
        })?;
    }
    on_each(g, Corp, |g, p| {
        if let Threat::RunnerInstall(n) = p.text.threat
            && claim(g, p, Limit::Ordinal).is_some()
        {
            p.reward(g, n)?;
        }
        Ok(())
    })
}

pub(crate) fn collected(g: &mut Game, first_steal: bool) -> Result<()> {
    if g.heist.is_none() {
        return Ok(());
    }
    // The effect queue is LIFO. Draws and preventable damage must resume
    // ahead of ordinary trash/steal reactions after an interrupted payment.
    on_each(g, Runner, |g, p| {
        if let Boon::Collect { cards } = p.text.boon
            && let Some(uid) = claim(g, p, Limit::Ordinal)
        {
            g.effects(Runner, uid, &[Effect::Draw(cards)])?;
        }
        Ok(())
    })?;
    if first_steal {
        on_each(g, Corp, |g, p| {
            if let Threat::FirstSteal { net } = p.text.threat
                && let Some(uid) = p.active
            {
                g.effects(Corp, uid, &[Effect::Damage(Damage::Net, net.into())])?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

pub(super) fn breach(g: &mut Game, server: &str) -> Result<usize> {
    let mut extra = 0;
    let repeated = matches!(server, "hq" | "rd")
        && g.this_turn.breached.iter().filter(|s| *s == server).count() == 1;
    let different = g.this_turn.breached.iter().any(|s| s != server);
    on_each(g, Runner, |g, p| {
        let (limit, credits, accesses, clicks) = match p.text.boon {
            Boon::FirstBreach {
                server: target,
                credits,
                accesses,
                clicks,
            } if target == server => (Limit::Ordinal, credits, accesses, clicks),
            Boon::DifferentServers(n) if different => (Limit::Once, n, 0, 0),
            Boon::RepeatCentral { credits, accesses } if repeated => {
                (Limit::Once, credits, accesses, 0)
            }
            _ => return Ok(()),
        };
        if claim(g, p, limit).is_some() {
            p.reward(g, credits)?;
            if clicks > 0 {
                g.gain_clicks(Runner, clicks)?;
            }
            extra += accesses;
        }
        Ok(())
    })?;
    Ok(extra)
}

fn payout(g: &Game, threat: Threat) -> Option<i16> {
    Some(match threat {
        Threat::Unbreached(id, n) => {
            if g.this_turn.breached.iter().any(|s| s == id) {
                0
            } else {
                n
            }
        }
        Threat::SmallGrip { below, payout } => {
            if g.runner.hand.len() < below {
                payout
            } else {
                0
            }
        }
        Threat::NoSuccess(n) => {
            if g.this_turn.successful.is_empty() {
                n
            } else {
                0
            }
        }
        Threat::RemoteRoots(n) => {
            n * g
                .servers
                .iter()
                .filter(|s| !central(&s.id) && !s.root.is_empty())
                .count() as i16
        }
        _ => return None,
    })
}

pub(super) fn end_turn(g: &mut Game) -> Result<()> {
    on_each(g, Runner, |g, p| {
        if let Boon::Grip { minimum, payout } = p.text.boon
            && g.runner.hand.len() >= minimum
            && claim(g, p, Limit::Once).is_some()
        {
            p.reward(g, payout)?;
        }
        Ok(())
    })?;
    on_each(g, Corp, |g, p| {
        if p.active.is_some()
            && let Some(n) = payout(g, p.text.threat)
            && n > 0
        {
            p.reward(g, n)?;
        }
        Ok(())
    })
}

#[derive(Debug, Serialize)]
pub struct ProbeView {
    pub id: PrintId,
    pub installed: bool,
    pub live: bool,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemsView<'a> {
    pub runner: Vec<System>,
    pub corp: Vec<System>,
    pub used: Vec<System>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub end_credits: BTreeMap<System, i16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub express_server: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeat_targets: Option<Vec<&'static str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub probe: Option<ProbeView>,
}

pub(super) fn system_view(g: &Game) -> SystemsView<'_> {
    let mut out = SystemsView::default();
    for side in [Runner, Corp] {
        for p in active(g, side) {
            let key = p.text.system;
            let used = spent(g, p.print);
            if used {
                out.used.push(key);
            }
            if side == Corp {
                out.corp.push(key);
                if g.active == Runner
                    && !g.is_finished()
                    && let Some(amount) = payout(g, p.text.threat)
                {
                    out.end_credits.insert(key, amount);
                }
                continue;
            }
            out.runner.push(key);
            match p.text.boon {
                Boon::DifferentServers(_) if !used => {
                    out.express_server = g.this_turn.breached.first().map(String::as_str);
                }
                Boon::RepeatCentral { .. } if !used => {
                    out.repeat_targets = Some(
                        ["hq", "rd"]
                            .into_iter()
                            .filter(|&id| {
                                g.this_turn.breached.iter().filter(|s| *s == id).count() == 1
                            })
                            .collect(),
                    );
                }
                Boon::FailedProbe { .. } => {
                    if let Some(id) = g.heist.as_ref().and_then(|h| h.systems.host) {
                        let installed = patched(g, id);
                        out.probe = Some(ProbeView {
                            id,
                            installed,
                            live: installed && !used && probing(g),
                        });
                    }
                }
                _ => (),
            }
        }
    }
    out
}

pub(crate) fn advancement(g: &Game, uid: Uid) -> i16 {
    active(g, Corp)
        .filter_map(|p| match p.text.threat {
            Threat::Advancement { server, amount }
                if g.server(server)
                    .is_some_and(|s| s.root.iter().any(|p| p.uid == uid)) =>
            {
                Some(amount)
            }
            _ => None,
        })
        .sum()
}

pub(crate) fn ice_discounts(g: &Game) -> impl Iterator<Item = (Uid, i16)> + '_ {
    active(g, Corp).filter_map(|p| match p.text.threat {
        Threat::IceRezDiscount(n) => Some((p.active?, n)),
        _ => None,
    })
}

pub(crate) fn strength(
    g: &Game,
    card: &crate::Piece,
    mut add: impl FnMut(crate::run::StrengthSource<'_>, i16),
) -> i16 {
    use crate::run::StrengthSource::{Card, Finale};
    let c = card.id.card();
    let mut total = 0;
    if c.has_subtype("icebreaker") {
        for p in active(g, Runner) {
            if let Boon::BreakerStrength(n) = p.text.boon {
                add(Card(p.print), n);
                total += n;
            }
        }
        return total;
    }
    if c.kind != Kind::Ice {
        return 0;
    }
    // A dual-subtype piece may receive both opposing adjustments.
    if let Some(route) = g.heist.as_ref().map(|h| &h.attempt().route)
        && route.job == Job::Hq
        && let Some((cut, boosted)) = route.grid_shift()
    {
        for (class, n) in [(boosted, 3), (cut, -3)] {
            let (subtype, label) = match class {
                Ice::Barrier => ("barrier", "Barriers"),
                Ice::CodeGate => ("code gate", "Code gates"),
                Ice::Sentry => ("sentry", "Sentries"),
            };
            if c.has_subtype(subtype) {
                add(Finale(label), n);
                total += n;
            }
        }
    }
    // Report general bonuses before remote-only ones, independent of the
    // order in which the Corp acquired systems during this raid.
    let mut remote = None;
    for p in active(g, Corp) {
        if let Threat::IceStrength {
            remote_only,
            amount,
        } = p.text.threat
        {
            if remote_only {
                remote = Some((p.print, amount));
            } else {
                add(Card(p.print), amount);
                total += amount;
            }
        }
    }
    if let Some((print, amount)) = remote
        && g.servers
            .iter()
            .any(|s| !central(&s.id) && s.ice.iter().any(|p| p.uid == card.uid))
    {
        add(Card(print), amount);
        total += amount;
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        heist::Raid,
        id,
        test_support::{install, restore, table},
    };
    use trace7_heist::{Attempt, Outcome, System::*, opponent::Opponent};

    fn raid(runner: &[System], corp: &[System]) -> Game {
        let mut g = table();
        let signature = id("docklands_pass").unwrap();
        let mut route = Route::deal(1, None, signature, None, Job::Warehouse).unwrap();
        route.job = Job::Hq;
        for site in &mut route.sites {
            site.result = Some(Outcome::Off);
        }
        let mut sites = route.sites.iter_mut();
        for (side, keys, result) in [
            (Runner, runner, Outcome::Stolen),
            (Corp, corp, Outcome::Scored),
        ] {
            for &key in keys {
                let site = sites.next().unwrap();
                site.system = key;
                site.result = Some(result);
                install(&mut g, design(key).print(side).name());
            }
        }
        let loadout = crate::heist::tests::starter_kit(signature, 0);
        let attempt =
            Attempt::new(route, loadout, Opponent::choose("systems", None, &[]), 1).unwrap();
        g.heist = Some(Raid::new(attempt, None));
        g.begin_raid().unwrap();
        g
    }

    fn enter(g: &mut Game, server: &str) -> usize {
        let accesses = breach(g, server).unwrap();
        g.this_turn.breached.push(server.to_owned());
        accesses
    }

    #[test]
    fn an_offline_first_breach_is_spent_but_a_repeat_bonus_can_wait_for_the_next_central() {
        let mut g = raid(&[Switchboard, Afterimage, Express, Crosslink], &[]);
        let before = g.runner.credits;
        g.rig[0].faceup = false;
        assert_eq!(enter(&mut g, "hq"), 0);
        g.rig[0].faceup = true;
        g.rig[1].faceup = false;
        assert_eq!(enter(&mut g, "hq"), 0);
        g.rig[1].faceup = true;
        assert_eq!(enter(&mut g, "rd"), 0);
        let mut g = restore(&g);
        let v = system_view(&g);
        assert_eq!(v.used, [Switchboard, Express]);
        assert_eq!(v.repeat_targets.unwrap(), ["rd"]);
        assert_eq!(enter(&mut g, "rd"), 2);
        assert_eq!(enter(&mut g, "archives"), 0);
        assert_eq!(enter(&mut g, "archives"), 0);
        assert_eq!((g.runner.credits - before, g.runner.clicks), (5, 5));
        g.serial += 1;
        g.this_turn.breached.clear();
        assert_eq!(enter(&mut g, "hq"), 1);
    }

    #[test]
    fn run_credits_test_the_opening_pool_and_the_second_run_refund_respects_derez() {
        let mut g = raid(&[Slipstream, Capacitor], &[Afterimage]);
        g.runner.credits = 2;
        g.bad_pub = 1;
        let source = g.runner.hand[0].uid;
        g.runner.hand[0].id = id("overclock").unwrap();
        crate::run::start(&mut g, "hq", Some(source), crate::cards::Run::ANY).unwrap();
        assert_eq!(g.runner.credits, 6);
        assert_eq!(g.run.as_ref().unwrap().credits, 4);
        g.run = None;
        let before = g.corp.credits;
        g.server_mut("hq").unwrap().root[0].rezzed = false;
        crate::run::start(&mut g, "rd", None, crate::cards::Run::ANY).unwrap();
        g.server_mut("hq").unwrap().root[0].rezzed = true;
        assert_eq!(g.corp.credits, before);
        assert_eq!(system_view(&g).used, [Slipstream, Capacitor, Afterimage]);
    }

    #[test]
    fn backup_can_be_prevented_after_reload_and_only_attacks_the_first_steal() {
        let mut g = raid(&[], &[Backup]);
        let backup = g.server("hq").unwrap().root[0].uid;
        install(&mut g, "net_shield");
        let before = g.runner.hand.len();
        let agenda = install(&mut g, "offworld_office");
        g.steal(agenda).unwrap();
        g.settle().unwrap();
        let mut g = restore(&g);
        assert_eq!(g.prevention.as_ref().unwrap().source, Some(backup));
        g.apply(crate::Action::Answer(true)).unwrap();
        let next = install(&mut g, "offworld_office");
        g.steal(next).unwrap();
        g.settle().unwrap();
        assert_eq!(g.runner.hand.len(), before);
        assert_eq!(system_view(&g).used, [Backup]);
    }

    #[test]
    fn a_patch_requires_a_fresh_ice_rez_and_a_failed_run_with_its_breaker_still_installed() {
        let mut g = raid(&[Probe], &[]);
        let host = g.heist.as_ref().unwrap().systems.host.unwrap();
        install(&mut g, host.name());
        let ice = install(&mut g, "palisade");
        g.piece_mut(ice).unwrap().rezzed = false;
        let hand = g.runner.hand.len();
        let pool = g.runner.credits;
        g.apply(crate::Action::Run("hq".into())).unwrap();
        assert!(!system_view(&g).probe.unwrap().live);
        g.rez(ice, 0).unwrap();
        let mut g = restore(&g);
        assert!(system_view(&g).probe.unwrap().live);
        crate::run::finish(&mut g).unwrap();
        g.settle().unwrap();
        assert_eq!(g.runner.credits, pool + 5);
        assert_eq!(g.runner.hand.len(), hand + 1);
        assert_eq!(system_view(&g).used, [Probe]);
    }

    #[test]
    fn end_of_turn_projection_tracks_the_active_upgrade_and_actual_breaches() {
        let mut g = raid(&[Haven], &[Switchboard, Crosslink, Index]);
        assert_eq!(g.hand_limit(Runner), 7);
        enter(&mut g, "hq");
        g.server_mut("hq").unwrap().root[1].rezzed = false;
        let expected = BTreeMap::from([(Switchboard, 0), (Index, 1)]);
        assert_eq!(system_view(&g).end_credits, expected);
        let (corp, runner) = (g.corp.credits, g.runner.credits);
        end_turn(&mut g).unwrap();
        assert_eq!((g.corp.credits - corp, g.runner.credits - runner), (1, 2));
        assert_eq!(system_view(&g).used, [Haven]);
    }
}
