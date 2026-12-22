//! Runner trash during an access, encounter or effect. Reserve first-use triggers when matching and
//! resolve in the chosen order, even when the printed ability has no effect.
use super::{Action, CardId, Game, Phase, Side, card};
use crate::game::TriggerSubject;
use crate::reactions::{self, Source, Trash, Window, triggers};
use crate::servers::roots::utility;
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
        Self::snapshot(g, target.0, Some(target), first)
    }

    fn snapshot(
        g: &Game,
        server: &str,
        removing: Option<Site>,
        first: bool,
    ) -> Result<Self, &'static str> {
        let mut listeners = Self::default();
        for (site, p) in roots::sources(g) {
            if matches_root(p.id, site.0, server, first)? {
                if Some(site) == removing {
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
        let w = Window::nested(g, "trash", Phase::EncounterChoice, finish);
        self.removed(g, id, w)
    }

    /// Non-access trash interrupts either an encounter, a breach replacement
    /// or a turn-start effect. The card must already be in Archives when
    /// either player gets to order reactions to its removal.
    fn removed(self, g: &mut Game, id: CardId, mut w: Window) -> Result<(), &'static str> {
        // Printed Corp trash payouts require a rezzed source. A card from
        // R&D still matches its intrinsic, before the ordinary listeners.
        if triggers(id).trash {
            w.push(Source::archive(g, g.discard[0].len() - 1)?, "trash", inert);
        }
        runner_listeners(g, &mut w)?;
        self.append(g, id, &mut w)?;
        w.start(g)
    }
}

// Match.trashBatch checks the Runner's instruction even outside an
// access. A named title protects only a visible target. Revealing a
// selection menu does not turn the cards in R&D faceup.
fn prohibited(g: &Game, visible: Option<CardId>) -> bool {
    g.run.as_ref().is_some_and(|r| {
        !r.ended
            && !r.standalone
            && !r.outside_run
            && (r.access_lock || visible.is_some_and(|id| r.protected.contains(&id)))
    })
}

pub(crate) fn from_rd(
    g: &mut Game,
    slot: usize,
    faceup: bool,
    finish: fn(&mut Game) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    if slot >= g.deal.corp.deck.len() {
        return Err("Missing card to trash from R&D");
    }
    if prohibited(g, None) {
        return finish(g);
    }
    let id = g.deal.corp.deck.remove(slot);
    if let Some(r) = &mut g.run {
        use crate::run::AccessLocation;
        r.move_access(
            AccessLocation::Rd(slot),
            AccessLocation::Archives(g.discard[0].len()),
        );
        r.leave_rd(slot);
    }
    g.archive(id, faceup);
    Listeners::default().removed(g, id, Window::new("trash", Phase::Trigger, finish))
}

pub(crate) fn ice(
    g: &mut Game,
    site: Site,
    finish: fn(&mut Game) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    if !site.1 || g.servers.get(site).is_none() {
        return Err("Missing ice to trash");
    }
    if !allowed(g, site) {
        return finish(g);
    }
    let listeners = Listeners::collect(g, site)?;
    let old = roots::archive_installed(g, site);
    listeners.removed(g, old.id, Window::new("trash", Phase::Trigger, finish))
}

fn matches_root(id: CardId, server: &str, target: &str, first: bool) -> Result<bool, &'static str> {
    Ok(match triggers(id).on_trash {
        Some(Trash::Hostile) => first,
        Some(Trash::Yakov) => server == target,
        // Storgotic Resonator only sees a trash by the Corp.
        None | Some(Trash::Resonator) => false,
        _ => return Err("Unsupported root trash listener"),
    })
}

pub(super) fn grip_cost(g: &Game, site: Site) -> usize {
    if g.servers.get(site).is_some_and(|p| {
        p.rezzed && card(p.id).id == "daniela_jorge_inacio" && !crate::rig::fire::blank(g, site.0)
    }) {
        2
    } else {
        0
    }
}

pub(super) fn pay_grip(g: &mut Game, count: usize) {
    for _ in 0..count {
        let n = g.deal.runner.hand.len();
        if let Some(trace) = &mut g.samples {
            trace.push(n);
        }
        let i = g.deal.chance.random(n);
        g.deal.runner.deck.push(g.deal.runner.hand.remove(i));
    }
}

fn allowed(g: &Game, site: Site) -> bool {
    g.servers.get(site).is_some_and(|p| {
        !prohibited(g, (p.rezzed || p.faceup_agenda).then_some(p.id))
            && (!p.rezzed
                || card(p.id).id != "kessleroid"
                || crate::rig::hosts::suppressed(g, site))
    }) && grip_cost(g, site) <= g.deal.runner.hand.len()
}

pub(crate) fn charm_target(g: &Game, site: Site) -> bool {
    g.servers.get(site).is_some_and(|p| {
        p.rezzed && g.run.as_ref().is_some_and(|r| r.charm.contains(&p.id)) && allowed(g, site)
    })
}

/// These printed abilities can run in any Runner trash window.
pub(super) fn batch_payout(id: CardId) -> bool {
    Offer::asset(id).is_some() || card(id).id == "public_access_plaza"
}

/// Match.trashBatch moves every direct target before either player can act.
/// Each receipt sees surviving sources, then all the removed roots which
/// saw their own trash, in removal order. Window deduplicates oncePerTrash
/// sources, while Yákov still earns a separate payout per eligible card.
pub(crate) fn batch(
    g: &mut Game,
    mut targets: Vec<Site>,
    finish: fn(&mut Game) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    // Chain Reaction selects installed cards before checking trash costs.
    // An unaffordable or prohibited card remains installed, even if a later
    // removal in the same server changes its slot.
    for (i, &site) in targets.iter().enumerate() {
        if g.servers.get(site).is_none() || targets[..i].contains(&site) {
            return Err("Invalid Runner trash batch");
        }
    }
    targets.retain(|&site| {
        if !allowed(g, site) {
            return false;
        }
        pay_grip(g, grip_cost(g, site));
        true
    });
    if targets.is_empty() {
        return finish(g);
    }
    let first = g.servers.installed_trash.replace(g.serial) != Some(g.serial);
    let start = g.discard[0].len();
    let mut retained = Vec::new();
    let mut active = Vec::with_capacity(targets.len());
    for i in 0..targets.len() {
        let site = targets[i];
        let p = g.servers.get(site).ok_or("Missing trash target")?;
        let live = !site.1 && p.rezzed && !crate::rig::fire::blank(g, site.0);
        if live && triggers(p.id).trash && !batch_payout(p.id) {
            return Err("Unsupported active printed trash payout outside access");
        }
        active.push(live);
        let keep = live && matches_root(p.id, site.0, site.0, first)?;
        // Uninstalling ice also moves its programs to the heap in rig order.
        // Those are game trash, not additional Runner targets or payouts.
        let old = roots::archive_installed(g, site);
        if keep {
            retained.push((site.0, old.id, Source::removed_root(g, old.id)?));
        }
        for later in &mut targets[i + 1..] {
            if (later.0, later.1) == (site.0, site.1) && later.2 > site.2 {
                later.2 -= 1;
            }
        }
    }
    let mut w = Window::new("trash", Phase::Trigger, finish);
    for (i, (server, ice, _)) in targets.into_iter().enumerate() {
        let slot = start + i;
        let id = g.discard[0][slot];
        if triggers(id).trash && (ice || !crate::rig::fire::blank(g, server)) {
            let source = Source::from_archive(g, slot, Some(server))?;
            w.push(source, "trash", if active[i] { printed } else { inert });
        }
        if i == 0 {
            runner_listeners(g, &mut w)?;
        }
        // Corp visibility of facedown Archives is not a public subject.
        let target = g.archives_public[slot].then_some(TriggerSubject::Archive(slot));
        for source in Listeners::snapshot(g, server, None, first)?.active {
            w.push_for(source, "trash", target, installed);
        }
        for &(origin, print, source) in &retained {
            if matches_root(print, origin, server, first)? {
                w.push_for(source, "trash", target, installed);
            }
        }
    }
    w.start(g)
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
        let server = g.run.as_ref().map(|r| r.access_server());
        let archive = Source::from_archive(g, g.discard[0].len() - 1, server)?;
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
    // The selected Archives copy owns the prompt even at run-end and
    // when several copies left different servers in a single batch.
    if let Some(offer) = Offer::asset(id) {
        if matches!(offer, Offer::Install(_)) {
            reactions::former_server(g).ok_or("Missing former installation server")?;
            if utility::installable(g).next().is_none() {
                return reactions::resume(g);
            }
        }
        return Ok(());
    }
    if card(id).id == "public_access_plaza" {
        // A rezzed Plaza is ordered even below threat. Check the threshold
        // when it fires, including after another effect in the same batch.
        if g.points.iter().any(|&points| points >= 2) && crate::identity::take_tag(g)? {
            return Ok(());
        }
        return reactions::resume(g);
    }
    Err("Unsupported printed trash ability")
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
            g.side = Side::Runner;
            return Ok(());
        }
        Some(Trash::Hostile) => {}
        _ => return Err("Unsupported installed trash effect"),
    }
    let phase = match g.phase {
        Phase::EncounterChoice => "encounter-ice",
        Phase::Trigger if g.run.as_ref().is_some_and(|r| r.ended) => "run-end",
        Phase::Trigger if g.run.is_some() => "success",
        Phase::Trigger => "action",
        _ => "breach",
    };
    g.side = Side::Runner;
    crate::encounter::reactions::meat(g, 2, crate::encounter::Resume::Reaction(phase))?;
    if g.winner.is_some() || g.phase == Phase::Damage {
        return Ok(());
    }
    reactions::resume(g)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Offer {
    Trend(CardId),
    Draw(CardId),
    Gain(CardId),
    Install(CardId),
}

impl Offer {
    fn asset(id: CardId) -> Option<Self> {
        match card(id).id.as_str() {
            "calvin_b4l3y" => Some(Self::Draw(id)),
            "nanoetching_matrix" => Some(Self::Gain(id)),
            "vaporframe_fabricator" => Some(Self::Install(id)),
            _ => None,
        }
    }

    // Only the current frame's physical source can own this question.
    // An interrupted parent must never take over a child prompt.
    pub(crate) fn current(g: &Game) -> Option<Self> {
        if !matches!(
            g.phase,
            Phase::Trigger | Phase::EncounterChoice | Phase::AccessChoice
        ) || !reactions::current(g, "trash")
        {
            return None;
        }
        if g.side == Side::Corp {
            return Self::asset(*g.discard[0].get(reactions::running_archive(g)?)?);
        }
        let id = reactions::running_corp_score(g)?;
        (triggers(id).on_trash == Some(Trash::Trend)).then_some(Self::Trend(id))
    }

    pub(crate) fn focus(self, g: &Game) -> serde_json::Value {
        use serde_json::json;
        match self {
            Self::Trend(id) => {
                json!({"id":card(id).id, "advancement":crate::servers::requirement(g, id)})
            }
            Self::Draw(id) | Self::Gain(id) => json!({"id":card(id).id}),
            Self::Install(id) => {
                let selected = g.servers.vaporframe.map_or(id, |i| g.deal.corp.hand[i]);
                let mut focus = json!({"id":card(selected).id});
                if let Some(n) = crate::servers::requirement(g, selected) {
                    focus["advancement"] = json!(n);
                }
                focus
            }
        }
    }

    fn choice(self, answer: bool) -> Action {
        Action {
            kind: "choice",
            answer: Some(answer),
            purpose: matches!(self, Self::Draw(_)).then_some("draw"),
            ..Action::default()
        }
    }

    pub(crate) fn options(self, g: &Game, out: &mut Vec<Action>) {
        if !matches!(self, Self::Install(_)) {
            out.extend([self.choice(true), self.choice(false)]);
        } else if let Some(hand) = g.servers.vaporframe {
            utility::destinations(g, hand, out);
            if card(g.deal.corp.hand[hand]).kind != crate::catalog::Kind::Ice {
                let server = reactions::former_server(g);
                out.retain(|a| a.server != server);
            }
        } else {
            out.extend(utility::installable(g));
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                purpose: Some("install"),
                ..Default::default()
            });
        }
    }

    pub(crate) fn answer(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        if matches!(self, Self::Install(_)) {
            let mut menu = Vec::new();
            self.options(g, &mut menu);
            if !menu.contains(&a) {
                return Err("Invalid trash install");
            }
            if let Some(hand) = g.servers.vaporframe {
                return utility::free_install(g, hand, a, true);
            }
            if let Some(hand) = a.hand {
                g.servers.vaporframe = Some(hand);
                menu.clear();
                self.options(g, &mut menu);
                // The old server can be the only destination until the
                // restriction is applied to the selected non-ice card.
                if !menu.is_empty() {
                    return Ok(());
                }
                g.servers.vaporframe = None;
            }
            return reactions::resume(g);
        }
        let yes = a.answer.ok_or("Missing trash answer")?;
        if a != self.choice(yes) {
            return Err("Invalid trash answer");
        }
        match self {
            Self::Trend(_) if yes => {
                g.clicks[1] = g.clicks[1].checked_sub(1).ok_or("Missing Runner click")?;
            }
            Self::Trend(_) => g.delayed.next_clicks += 1,
            Self::Draw(_) if yes && !crate::effects::draw_corp(g, 2) => return Ok(()),
            Self::Gain(_) if yes => g.credits[0] += 2,
            _ => {}
        }
        reactions::resume(g)
    }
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

    fn installed_cards(cards: &[&str]) -> Game {
        let mut g = test_game(Side::Corp, cards, 3, 20);
        for (server, destination) in [("rd", "rd"), ("new", "remote1")] {
            for kind in ["play", "rez", "continue", "continue"] {
                if kind == "rez" && g.servers.get((destination, true, 0)).is_some() {
                    continue;
                }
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
        g
    }

    fn accessing_yakov() -> Game {
        let mut g = installed_cards(&["yakov_erikovich_avdakov", "hostile_architecture"]);
        g.run = Some(Run {
            server: "rd",
            roots: vec![0],
            ..Run::default()
        });
        super::super::begin_access(&mut g).unwrap();
        g
    }

    #[test]
    fn trashing_ice_without_a_run_waits_for_damage_and_spends_the_first_trash() {
        let mut g = installed_cards(&["whitespace", "hostile_architecture"]);
        let site = ("rd", true, 0);
        g.phase = Phase::Trigger;
        g.clicks[1] = 4;
        ice(&mut g, site, |g| {
            g.phase = Phase::Action;
            Ok(())
        })
        .unwrap();
        assert!(g.servers.get(site).is_none());
        assert_eq!(g.discard[0], [id("whitespace").unwrap()]);
        assert_eq!(g.phase, Phase::Damage);
        assert!(g.deal.runner.hand.is_empty());
        let decline = menu(&g)
            .into_iter()
            .find(|a| a.answer == Some(false))
            .unwrap();
        g.apply(decline).unwrap();
        assert_eq!(g.phase, Phase::Action);
        assert_eq!(g.servers.installed_trash, Some(g.serial));
        assert!(!reactions::current(&g, "trash"));
    }

    #[test]
    fn a_run_lock_prevents_an_installed_trash_before_costs_or_listeners() {
        let mut g = installed_cards(&["whitespace", "daniela_jorge_inacio"]);
        let ice = ("rd", true, 0);
        let grid = ("remote1", false, 0);
        let grip = g.deal.runner.hand.clone();
        let title = g.servers.get(ice).unwrap().id;
        g.run = Some(Run {
            server: "rd",
            protected: vec![title],
            ..Run::default()
        });
        assert!(allowed(&g, ice));
        g.servers.get_mut(ice).unwrap().rezzed = true;
        assert!(!allowed(&g, ice));
        g.run.as_mut().unwrap().access_lock = true;
        assert_eq!(grip_cost(&g, grid), 2);
        batch(&mut g, vec![grid, ice], |g| {
            g.phase = Phase::ApproachServer;
            Ok(())
        })
        .unwrap();
        assert_eq!(g.phase, Phase::ApproachServer);
        assert!(g.servers.get(ice).is_some() && g.servers.get(grid).is_some());
        assert_eq!(g.deal.runner.hand, grip);
        assert!(g.discard[0].is_empty() && g.servers.installed_trash.is_none());
    }

    #[test]
    fn runner_batch_loses_programs_in_host_order_before_the_trash_offer() {
        let mut g = installed_cards(&["scatter_field", "whitespace"]);
        let first = ("rd", true, 0);
        let second = ("remote1", true, 0);
        g.servers.get_mut(first).unwrap().rezzed = true;
        let [botulus, hush, wrench] = ["botulus", "hush", "monkeywrench"].map(|s| id(s).unwrap());
        // Install on the second host first. Selection order takes priority
        // across hosts, installation order within each host.
        for (program, site) in [(botulus, second), (hush, first), (wrench, first)] {
            crate::rig::place(&mut g, program, 0, Some(site)).unwrap();
        }
        let trend = id("aggressive_trendsetting").unwrap();
        g.scored[0].push(trend);
        g.phase = Phase::Effect;
        g.clicks[1] = 1;
        for both in [false, true] {
            let mut branch = g.clone();
            let targets = [first, second][..1 + usize::from(both)].to_vec();
            batch(&mut branch, targets, |g| {
                g.phase = Phase::Response;
                Ok(())
            })
            .unwrap();
            assert_eq!(Offer::current(&branch), Some(Offer::Trend(trend)));
            assert_eq!(branch.discard[0].len(), 1 + usize::from(both));
            assert_eq!(
                branch.discard[1],
                [hush, wrench, botulus][..2 + usize::from(both)]
            );
            assert_eq!(branch.rig.pieces.len(), usize::from(!both));
            if !both {
                assert_eq!(branch.rig.pieces[0].host, Some(second));
            }
            assert_eq!(branch.rig.memory(), u8::from(!both));
            let decline = menu(&branch)
                .into_iter()
                .find(|a| a.answer == Some(false))
                .unwrap();
            branch.apply(decline).unwrap();
            assert_eq!(branch.phase, Phase::Response);
            assert!(!reactions::current(&branch, "trash"));
        }
    }

    #[test]
    fn one_trend_offer_per_batch_without_a_run_and_resume_after_the_answer() {
        let mut g = installed_cards(&["daniela_jorge_inacio", "regolith_mining_license"]);
        let trend_id = id("aggressive_trendsetting").unwrap();
        g.scored[0].push(trend_id);
        g.phase = Phase::Effect;
        g.clicks[1] = 1;
        let deck = g.deal.runner.deck.len();
        for pay in [false, true] {
            let mut branch = g.clone();
            if !pay {
                branch.deal.runner.hand.pop();
            }
            batch(
                &mut branch,
                vec![("rd", false, 0), ("remote1", false, 0)],
                |g| {
                    g.phase = Phase::Response;
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(branch.discard[0].len(), 1 + usize::from(pay));
            assert_eq!(branch.deal.runner.deck.len(), deck + 2 * usize::from(pay));
            assert_eq!(Offer::current(&branch), Some(Offer::Trend(trend_id)));
            assert_eq!(menu(&branch).len(), 2);
            for deny in [false, true] {
                let mut end = branch.clone();
                let answer = menu(&end)
                    .into_iter()
                    .find(|a| a.answer == Some(deny))
                    .unwrap();
                end.apply(answer).unwrap();
                assert_eq!(end.phase, Phase::Response);
                assert_eq!(end.clicks[1], u8::from(!deny));
                assert_eq!(end.delayed.next_clicks, i8::from(!deny));
                assert!(Offer::current(&end).is_none());
            }
        }
    }

    #[test]
    fn charm_vaporframe_offers_hq_at_run_end_without_reopening_access() {
        let asset = id("vaporframe_fabricator").unwrap();
        let mut g = installed_cards(&["whitespace", "vaporframe_fabricator"]);
        g.archive(asset, true);
        g.resolving = id("charm_offensive").ok();
        g.run = Some(Run {
            server: "archives",
            successful: true,
            charm: vec![asset],
            ..Run::default()
        });
        g.deal.corp.hand = ["hedge_fund", "project_ingatan", "bass_ch1r180g4", "afshar"]
            .map(|name| id(name).unwrap())
            .to_vec();
        super::super::finish(&mut g);
        let trash = menu(&g).into_iter().find(|a| a.id == Some(asset)).unwrap();
        g.apply(trash).unwrap();
        assert_eq!(reactions::running_archive(&g), Some(1));
        assert!(reactions::access_trash(&g).is_none());
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "run-end"
        );
        assert_eq!(g.side, Side::Corp);
        let offers = menu(&g);
        assert_eq!(
            offers.iter().map(|a| a.hand).collect::<Vec<_>>(),
            [Some(1), Some(2), Some(3), None]
        );
        assert_eq!(offers[3].mode, Some("decline"));
        let mut decline = g.clone();
        decline.apply(offers[3]).unwrap();
        assert!(decline.run.is_none());
        assert_eq!(
            (decline.phase, decline.side),
            (Phase::Response, Side::Runner)
        );

        let balance = g.credits[0];
        g.apply(offers[0]).unwrap();
        assert_eq!(
            Offer::current(&g).unwrap().focus(&g)["id"],
            "project_ingatan"
        );
        let destination = menu(&g)
            .into_iter()
            .find(|a| a.server == Some("new"))
            .unwrap();
        g.apply(destination).unwrap();
        assert!(g.run.is_none() && g.servers.vaporframe.is_none());
        assert_eq!(g.credits[0], balance);
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Runner));
    }

    #[test]
    fn vaporframe_batch_without_a_run_restricts_only_non_ice_on_the_old_server() {
        let mut g = installed_cards(&["whitespace", "vaporframe_fabricator"]);
        let ice = g.servers.sites[1].ice.pop().unwrap();
        g.servers.sites[3].ice.push(ice);
        g.deal.corp.hand = vec![id("project_ingatan").unwrap(), id("afshar").unwrap()];
        batch(&mut g, vec![("remote1", false, 0)], |g| {
            g.phase = Phase::Response;
            g.side = Side::Runner;
            Ok(())
        })
        .unwrap();
        let offers = menu(&g);
        for (i, allowed) in [(0, false), (1, true)] {
            let mut branch = g.clone();
            branch.apply(offers[i]).unwrap();
            let destinations = menu(&branch);
            assert_eq!(
                destinations.iter().any(|a| a.server == Some("remote1")),
                allowed
            );
            let target = if allowed { "remote1" } else { "new" };
            branch
                .apply(
                    destinations
                        .into_iter()
                        .find(|a| a.server == Some(target))
                        .unwrap(),
                )
                .unwrap();
            if branch.phase == Phase::Replace {
                let keep = menu(&branch)
                    .into_iter()
                    .find(|a| a.site.is_none())
                    .unwrap();
                branch.apply(keep).unwrap();
            }
            assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Runner));
            assert!(branch.run.is_none() && branch.servers.vaporframe.is_none());
        }
    }

    #[test]
    fn charm_orders_the_trashed_plaza_and_resumes_run_end_after_a_connection() {
        let plaza = id("public_access_plaza").unwrap();
        let mut g = installed_cards(&["whitespace", "public_access_plaza"]);
        g.identities = [
            id("epiphany_analytica_nations_undivided").unwrap(),
            id("sebastiao_souza_pessoa_activist_organizer").unwrap(),
        ];
        g.deal.runner.hand = vec![id("dr_nuka_vrolyck").unwrap()];
        g.archive(plaza, true);
        let event = id("charm_offensive").unwrap();
        g.resolving = Some(event);
        g.run = Some(Run {
            server: "archives",
            successful: true,
            // This run's restriction expires before Charm Offensive resolves.
            access_lock: true,
            charm: vec![plaza],
            ..Run::default()
        });
        super::super::finish(&mut g);
        let trash = menu(&g).into_iter().find(|a| a.id == Some(plaza)).unwrap();
        for points in [1, 2] {
            let mut game = g.clone();
            game.points[1] = points;
            game.apply(trash).unwrap();
            assert_eq!(game.discard[0], [plaza, plaza]);
            let order = menu(&game);
            assert_eq!(order.len(), 2);
            assert_eq!(order[0].archives, Some(1));
            for action in order {
                let mut branch = game.clone();
                branch.apply(action).unwrap();
                if points == 2 {
                    assert_eq!(
                        (branch.side, branch.phase),
                        (Side::Runner, Phase::RigChoice)
                    );
                    assert_eq!(branch.identity.power, u8::from(action.archives.is_none()));
                    let run = branch.run.as_ref().unwrap();
                    assert_eq!(crate::tensor::run_phase(&branch, run), "run-end");
                    let install = menu(&branch)
                        .into_iter()
                        .find(|a| a.hand == Some(0))
                        .unwrap();
                    branch.apply(install).unwrap();
                    assert_eq!(branch.rig.pieces.len(), 1);
                }
                assert_eq!(branch.tags, u8::from(points == 2));
                assert_eq!(branch.identity.power, 1);
                assert!(branch.run.is_none());
                assert_eq!(branch.discard[1], [event]);
                assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Runner));
            }
        }
    }

    #[test]
    fn batch_orders_retained_asset_offers_and_returns_to_the_interrupted_effect() {
        for (name, draw) in [("calvin_b4l3y", true), ("nanoetching_matrix", false)] {
            let mut g = installed_cards(&["yakov_erikovich_avdakov", name]);
            let asset = id(name).unwrap();
            g.archive(asset, true); // An older copy is not the source.
            g.phase = Phase::Effect;
            let balance = g.credits[0];
            let hand = g.deal.corp.hand.len();
            batch(&mut g, vec![("rd", false, 0), ("remote1", false, 0)], |g| {
                g.phase = Phase::Response;
                g.side = Side::Runner;
                Ok(())
            })
            .unwrap();
            let order = menu(&g);
            assert_eq!(order.len(), 2);
            for action in order {
                let mut branch = g.clone();
                branch.apply(action).unwrap();
                assert_eq!(branch.side, Side::Corp);
                assert_eq!(reactions::running_archive(&branch), Some(2));
                assert_eq!(
                    branch.credits[0],
                    balance + 2 * i16::from(action.id != Some(asset))
                );
                let answers = menu(&branch);
                assert_eq!(answers.len(), 2);
                for a in answers {
                    let mut end = branch.clone();
                    assert_eq!(a.purpose, draw.then_some("draw"));
                    end.apply(a).unwrap();
                    let yes = a.answer.unwrap();
                    assert_eq!(end.credits[0], balance + 2 + 2 * i16::from(yes && !draw));
                    assert_eq!(
                        end.deal.corp.hand.len(),
                        hand + 2 * usize::from(yes && draw)
                    );
                    assert_eq!((end.phase, end.side), (Phase::Response, Side::Runner));
                    assert!(Offer::current(&end).is_none());
                }
            }
        }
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
