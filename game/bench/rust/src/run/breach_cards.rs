//! Card-specific access costs and interrupts.
use crate::catalog::{Card, Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use crate::servers::roots::utility;

#[cfg(test)]
mod mavirus_tests;

fn ambush(g: &mut Game, n: usize, core: bool) -> Result<(), &'static str> {
    crate::encounter::take(g, n, core, Side::Corp, crate::encounter::Resume::Ambush).map(|_| ())
}

pub(crate) fn on_access(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    let r = g.run.as_mut().unwrap();
    // Whistleblower names a title, not a copy. Its first matching access
    // consumes every duplicate name, even when stealing is prohibited.
    if r.free_agendas.contains(&id) && card(id).kind == Kind::Agenda {
        r.free_agendas.retain(|&named| named != id);
        if r.other_root.is_none() && !r.cannot_steal_or_trash(id) {
            return steal(g, id);
        }
    }
    let r = g.run.as_ref().unwrap();
    let root = r.root.then(|| {
        g.servers
            .get((r.access_server(), false, r.slot.unwrap()))
            .unwrap()
    });
    let archived = !r.root && r.access_server() == "archives";
    use crate::reactions::{self, AccessListener, Source, Window, triggers};
    // The waiver above bypasses all on-access text. These observers have
    // disjoint subjects. Bangun sees installed agendas, Charm sees Archives.
    if card(id).kind == Kind::Agenda
        && root.is_some_and(|p| p.faceup())
        && triggers(g.identities[0]).on_access == Some(AccessListener::Bangun)
        && let Some(source) = Source::active_identity(g, Side::Corp)
    {
        let mut w = Window::interrupt(g, "access", Phase::AccessChoice, |_| Ok(()));
        w.push(source, "access", |g, _| {
            crate::encounter::reactions::meat(g, 2, crate::encounter::Resume::Bangun)?;
            if g.winner.is_none() && g.phase != Phase::Damage {
                tags(g, 1)?;
            }
            Ok(())
        });
        return w.start(g);
    }
    if archived
        && g.resolving.is_some_and(|e| triggers(e).on_access == Some(AccessListener::Charm))
        && matches!(card(id).kind, Kind::Ice | Kind::Asset | Kind::Upgrade)
        && !r.charm.contains(&id)
        // Public match only: unrezzed cards reveal which row they occupy,
        // never the actual title. Rezzed cards must match by title.
        && g.servers.iter().any(|s| {
            [(true, &s.ice), (false, &s.root)].into_iter().any(|(ice,row)| {
                row.iter().any(|p| if p.rezzed { p.id == id } else { ice == (card(id).kind == Kind::Ice) })
            })
        })
    {
        let mut w = Window::nested(g, "access", Phase::AccessChoice, |g| {
            let id = g
                .run
                .as_ref()
                .and_then(|r| r.focused(g))
                .ok_or("Missing Charm target")?;
            intrinsic_access(g, id)
        });
        w.push(Source::event(g)?, "access", |g, _| {
            let id = g
                .run
                .as_ref()
                .and_then(|r| r.focused(g))
                .ok_or("Missing Charm target")?;
            g.run.as_mut().unwrap().charm.push(id);
            reactions::resume(g)
        });
        return w.start(g);
    }
    intrinsic_access(g, id)
}

// Match.abilitiesOf applies even to inactive cards. A surviving root
// can still be accessed, and other cards can still observe or tax it.
pub(super) fn access_text<'a>(g: &Game, p: &'a Card) -> Option<&'a str> {
    let r = g.run.as_ref().unwrap();
    if r.root && crate::rig::fire::blank(g, r.root_server()) {
        return None;
    }
    Some(p.id.as_str())
}

fn intrinsic_access(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    let Some(text) = access_text(g, card(id)) else {
        return Ok(());
    };
    let r = g.run.as_ref().unwrap();
    let root = r.root.then(|| {
        g.servers
            .get((r.access_server(), false, r.slot.unwrap()))
            .unwrap()
    });
    let archived = !r.root && r.access_server() == "archives";
    match text {
        "angelique_garza_correa" if root.is_some_and(|p| p.rezzed) && g.credits[0] >= 2 => {
            ask_corp(g);
        }
        "urtica_cipher" if r.root => ambush(g, 2 + usize::from(root.unwrap().advancement), false)?,
        "mr_hendrik" if r.root && g.credits[0] >= 2 => ask_corp(g),
        "ganked"
            if !archived
                && g.servers
                    .iter()
                    .any(|s| s.id == r.access_server() && s.ice.iter().any(|p| p.rezzed)) =>
        {
            ask_corp(g);
        }
        "esca" => {
            crate::rig::credits::corp_loss(g, 1);
            if g.tags > 0 {
                ambush(g, 1, false)?;
            }
        }
        "chekist_scion" if r.root => tags(g, 1 + root.unwrap().advancement)?,
        "nightmare_archive" | "increased_drop_rates" => g.phase = Phase::AccessChoice,
        "mavirus" => ask_corp(g),
        "behold" | "byte" if !archived && g.credits[0] >= 4 => ask_corp(g),
        "cerebral_overwriter" if r.root && g.credits[0] >= 3 => ask_corp(g),
        _ => {}
    }
    Ok(())
}

fn ask_corp(g: &mut Game) {
    g.phase = Phase::AccessChoice;
    g.side = Side::Corp;
}

pub(crate) fn tags(g: &mut Game, n: u8) -> Result<(), &'static str> {
    g.identity.access_reality = crate::identity::take_tags(g, n)?;
    Ok(())
}

pub(super) fn steal_fee(g: &Game, p: &Card) -> i16 {
    let fee =
        crate::servers::roots::magistrate(g) + 5 * i16::from(access_text(g, p) == Some("bellona"));
    if !g
        .delayed
        .lockdown
        .is_some_and(|id| card(id).id == "napd_cordon")
    {
        return fee;
    }
    let advancement = g
        .run
        .as_ref()
        .filter(|r| r.root)
        .and_then(|r| g.servers.get((r.access_server(), false, r.slot?)))
        .map_or(0, |p| i16::from(p.advancement));
    fee + 4 + 2 * advancement
}

pub(super) fn extra_cost(g: &Game, p: &Card) -> bool {
    steal_fee(g, p) > 0
        || g.run.as_ref().unwrap().steal_grip(g) != 0
        || matches!(
            access_text(g, p),
            Some("melies_city_luxury_line" | "sds_drone_deployment")
        )
}

pub(super) fn agenda_options(g: &Game, p: &Card, out: &mut Vec<Action>) {
    let fee = steal_fee(g, p);
    let allowed = g.deal.runner.hand.len() >= g.run.as_ref().unwrap().steal_grip(g)
        && crate::rig::credits::money(g, crate::rig::credits::Purpose::Other) >= fee
        && match access_text(g, p) {
            Some("melies_city_luxury_line") => g.clicks[1] > 0,
            Some("sds_drone_deployment") => g.rig.has_kind(Kind::Program),
            _ => true,
        };
    if allowed {
        out.push(Action {
            kind: "choice",
            access: Some("steal"),
            credit_cost: Some(fee),
            ..Action::default()
        });
    }
    if extra_cost(g, p) {
        out.push(Action {
            kind: "choice",
            access: Some("leave"),
            ..Action::default()
        });
    }
}

pub(super) fn steal(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    let c = card(id);
    let r = g.run.as_ref().unwrap();
    let vacheron = c.id == "project_vacheron" && (r.root || r.access_server() != "archives");
    let points = if vacheron {
        0
    } else {
        i16::from(c.points.ok_or("Missing agenda value")?) - i16::from(c.id == "let_them_dream")
    };
    let win = g.points[1] + points >= i16::from(g.goal(Side::Runner));
    super::remove_accessed(g, win)?;
    g.run.as_mut().unwrap().stolen = true;
    g.rig.stole = true;
    if vacheron {
        g.identity.agendas.vacheron.push((g.scored[1].len(), 4));
    }
    g.scored[1].push(id);
    g.points[1] += points;
    if win {
        g.phase = Phase::Finished;
        g.winner = Some(Side::Runner);
        g.reason = Some("points");
        return Ok(());
    }
    steal_window(g, id)
}

pub(crate) fn steal_window(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    // The agenda and both boards match now. Runner effects can move an
    // ice or create a legal Corp target before the Corp chooses an order.
    g.run.as_mut().unwrap().stolen_focus = Some(id);
    let mut window = crate::reactions::Window::steal(finish_steal);
    crate::reactions::steal::collect(g, &mut window, id)?;
    g.servers.agenda_turn = Some(g.serial);
    window.start(g)
}

fn finish_steal(g: &mut Game) -> Result<(), &'static str> {
    g.phase = Phase::Access;
    g.side = Side::Runner;
    super::next(g)
}

pub(crate) fn thule(g: &mut Game) -> Result<(), &'static str> {
    if g.clicks[1] >= 1 && crate::rig::credits::money(g, crate::rig::credits::Purpose::Other) >= 2 {
        g.phase = Phase::AccessChoice;
        return Ok(());
    }
    thule_damage(g)
}

fn thule_damage(g: &mut Game) -> Result<(), &'static str> {
    if crate::encounter::take(g, 1, true, Side::Corp, crate::encounter::Resume::Thule)? {
        return Ok(());
    }
    crate::reactions::resume(g)
}

pub(super) fn pay_thule(g: &mut Game, a: Action) -> Result<(), &'static str> {
    g.phase = Phase::Funding;
    if super::payment(g, 2, a)? {
        return crate::reactions::resume(g);
    }
    Ok(())
}

fn ganked(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut rows = Vec::new();
    options(g, &mut rows);
    if g.side != Side::Corp || !rows.contains(&a) {
        return Err("Invalid Ganked choice");
    }
    let Some(site) = a.site else {
        g.side = Side::Runner;
        g.phase = Phase::Access;
        return Ok(());
    };
    let r = g.run.as_ref().unwrap();
    // A Pinhole Threading access still belongs to the live run. Its target
    // and this upgrade are both on access_server(), independent of the route.
    if r.outside_run || r.standalone || g.effect.aside_access || r.encounter.is_some() {
        return Err("Unsupported Ganked encounter outside a run or during another encounter");
    }
    if !r.root {
        let id = super::remove_accessed(g, false)?;
        g.archive(id, true);
        g.run.as_mut().unwrap().moved_access =
            Some(super::AccessLocation::Archives(g.discard[0].len() - 1));
        return crate::encounter::from_access(g, site, id);
    }

    // The accessed upgrade moves before the trash window opens. Hold its
    // public face through Ob's prompt without following the shifted root.
    use crate::identity::ob;
    let target = g
        .servers
        .get(site)
        .and_then(|ice| std::num::NonZeroU32::new(ice.instance))
        .ok_or("Missing Ganked target")?;
    let id = r.focused(g).ok_or("Missing Ganked source")?;
    let r = g.run.as_mut().unwrap();
    let server = r.access_server();
    let slot = r.slot.take().ok_or("Missing access")?;
    r.access_encounter = Some(id);
    if ob::trash(g, (server, false, slot), ob::After::AccessEncounter(target))?.is_some() {
        return resume_ganked(g, target);
    }
    Ok(())
}

pub(crate) fn resume_ganked(
    g: &mut Game,
    target: std::num::NonZeroU32,
) -> Result<(), &'static str> {
    let site = crate::reactions::installed_site(g, target)
        .filter(|&s| s.1 && g.servers.get(s).is_some_and(|p| p.rezzed))
        .ok_or("Missing forced encounter target")?;
    let id = g
        .run
        .as_mut()
        .and_then(|r| r.access_encounter.take())
        .ok_or("Missing Ganked access")?;
    crate::encounter::from_access(g, site, id)
}

fn finish_reward(g: &mut Game) -> Result<(), &'static str> {
    g.run.as_mut().unwrap().vaporframe = None;
    crate::reactions::resume(g)
}

pub(super) fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let r = g.run.as_ref().unwrap();
    if r.include_root.is_some() {
        return crate::servers::include_root(
            g,
            a.answer.ok_or("Missing breach inclusion decision")?,
        );
    }
    if let Some((id, _)) = crate::reactions::access_trash(g) {
        let mut menu = vec![];
        options(g, &mut menu);
        if card(id).id != "vaporframe_fabricator" || g.side != Side::Corp || !menu.contains(&a) {
            return Err("Invalid Corp trash payout");
        }
        if let Some(hand) = r.vaporframe {
            return utility::free_install(g, hand, a, true);
        } else if let Some(hand) = a.hand {
            g.run.as_mut().unwrap().vaporframe = Some(hand);
            menu.clear();
            options(g, &mut menu);
            // The only legal destination may be the former server, which
            // Vaporframe excludes after choosing a non-ice card.
            if !menu.is_empty() {
                return Ok(());
            }
        }
        return finish_reward(g);
    }
    if r.stolen_focus.is_some() {
        if !a.answer.ok_or("Missing Thule payment decision")? {
            return thule_damage(g);
        }
        g.clicks[1] -= 1;
        return pay_thule(g, a);
    }
    let id = r.focused(g).ok_or("Missing access choice source")?;
    let name = card(id).id.as_str();
    if name == "ganked" {
        return ganked(g, a);
    }
    if name == "nightmare_archive" {
        match a.mode {
            Some("score") => {
                super::remove_accessed(g, false)?;
                g.points[1] -= 1;
                g.scored[1].push(id);
                return super::next(g);
            }
            Some("damage") => {
                // A flatline ends the game before the empty remote is cleaned up.
                if super::remove_accessed_from_game(g, g.deal.runner.hand.is_empty())? {
                    g.phase = Phase::Access;
                    return ambush(g, 1, true);
                }
                g.run.as_mut().unwrap().stolen_focus = Some(id);
                if crate::encounter::take(g, 1, true, Side::Corp, crate::encounter::Resume::Access)?
                {
                    return Ok(());
                }
                return super::next(g);
            }
            _ => return Err("Invalid Nightmare Archive mode"),
        }
    }
    if name == "sds_drone_deployment" {
        let i = a.rig.ok_or("Missing SDS program")?;
        if !g
            .rig
            .pieces
            .get(i)
            .is_some_and(|p| Some(p.id) == a.id && card(p.id).kind == Kind::Program)
        {
            return Err("Invalid SDS program");
        }
        crate::rig::trash_source(g, i);
        return steal(g, id);
    }
    let yes = a.answer.ok_or("Missing access decision")?;
    let paying = g.side == Side::Corp;
    let root = r.root.then(|| {
        g.servers
            .get((r.access_server(), false, r.slot.unwrap()))
            .unwrap()
    });
    g.phase = Phase::Access;
    g.side = Side::Runner;
    match name {
        "increased_drop_rates" => {
            if yes {
                tags(g, 1)?;
            } else {
                g.bad_pub = g.bad_pub.saturating_sub(1);
            }
        }
        "mavirus" => {
            let rezzed = root.is_some_and(|p| p.rezzed);
            if yes && rezzed {
                return crate::rig::hosts::purge_then(g, |g| ambush(g, 1, false));
            }
            if yes {
                return crate::rig::hosts::purge_then(g, |g| {
                    // A purge listener can trash the accessed HQ card. Wait
                    // for the entire window, then use the rebased slot, never
                    // a lookup by printed ID (HQ may contain another copy).
                    let r = g.run.as_ref().ok_or("Missing access after purge")?;
                    if r.focused(g).is_none() {
                        return super::next(g);
                    }
                    Ok(())
                });
            }
            if rezzed {
                ambush(g, 1, false)?;
            }
        }
        "behold" | "byte" if yes => {
            g.credits[0] -= 4;
            tags(g, if name == "behold" { 2 } else { 1 })?;
            if name == "byte" && !g.identity.access_reality {
                ambush(g, 3, false)?;
            }
        }
        "angelique_garza_correa" => {
            if yes {
                g.credits[0] -= 2;
                crate::encounter::reactions::meat(g, 2, crate::encounter::Resume::Ambush)?;
            }
        }
        "mr_hendrik" => {
            if paying {
                if !yes {
                    return Ok(());
                }
                g.credits[0] -= 2;
                if g.clicks[1] > 0 {
                    g.phase = Phase::AccessChoice;
                    return Ok(());
                }
            } else if yes {
                g.clicks[1] = 0;
                return Ok(());
            }
            ambush(g, 1, true)?;
        }
        "cerebral_overwriter" if yes => {
            g.credits[0] -= 3;
            let n = usize::from(root.unwrap().advancement);
            if n > 0 {
                ambush(g, n, true)?;
            }
        }
        "behold" | "byte" | "cerebral_overwriter" => {}
        _ => return Err("Unexpected access prompt"),
    }
    Ok(())
}

pub(super) fn options(g: &Game, out: &mut Vec<Action>) {
    let r = g.run.as_ref().unwrap();
    if r.include_root.is_some() {
        return super::yes_no(out);
    }
    let name = r.focused(g).map(|id| card(id).id.as_str());
    if name == Some("ganked") {
        let s = g
            .servers
            .iter()
            .find(|s| s.id == r.access_server())
            .unwrap();
        for (i, p) in s.ice.iter().enumerate().filter(|(_, p)| p.rezzed) {
            out.push(Action {
                kind: "select",
                id: Some(p.id),
                site: Some((s.id, true, i)),
                ..Action::default()
            });
        }
        out.push(Action {
            kind: "choice",
            mode: Some("decline"),
            ..Action::default()
        });
    } else if name == Some("vaporframe_fabricator") && crate::reactions::access_trash(g).is_some() {
        if let Some(hand) = r.vaporframe {
            utility::destinations(g, hand, out);
            if card(g.deal.corp.hand[hand]).kind != Kind::Ice {
                out.retain(|a| a.server != Some(r.access_server()));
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
    } else if name == Some("sds_drone_deployment") {
        for (i, p) in g.rig.pieces.iter().enumerate() {
            if card(p.id).kind == Kind::Program {
                out.push(Action {
                    kind: "select",
                    rig: Some(i),
                    id: Some(p.id),
                    purpose: Some("trash"),
                    ..Action::default()
                });
            }
        }
    } else if name == Some("nightmare_archive") {
        out.extend(["score", "damage"].map(|mode| Action {
            kind: "choice",
            mode: Some(mode),
            purpose: Some("mode"),
            ..Action::default()
        }));
    } else {
        let purpose = match name {
            Some("mr_hendrik") if g.side == Side::Runner => None,
            Some("mavirus") => Some("purge"),
            None => None,
            _ => Some("optional"),
        };
        out.extend([true, false].map(|answer| Action {
            kind: "choice",
            answer: Some(answer),
            purpose,
            ..Action::default()
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalog::id,
        menu::test_game,
        run::{Run, begin_access},
    };

    fn menu(g: &Game) -> Vec<Action> {
        let mut actions = Vec::new();
        g.actions(&mut actions);
        actions
    }

    fn begin(g: &mut Game, names: &[&str]) {
        g.deal.corp.deck = names.iter().map(|name| id(name).unwrap()).collect();
        g.run = Some(Run {
            server: "rd",
            central: names.len(),
            ..Run::default()
        });
        begin_access(g).unwrap();
    }

    fn rd(names: &[&str]) -> Game {
        let mut g = test_game(
            Side::Runner,
            &["sure_gamble", "cleaver", "carmen", "unity"],
            3,
            5,
        );
        begin(&mut g, names);
        g
    }

    fn choose(g: &mut Game, index: usize) {
        g.apply(menu(g)[index]).unwrap();
    }

    fn pick(g: &mut Game, test: impl Fn(&Action) -> bool) {
        let a = menu(g).into_iter().find(test).unwrap();
        g.apply(a).unwrap();
    }

    fn surviving_root(name: &str) -> Game {
        let mut g = test_game(Side::Corp, &[name], 3, 12);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("new"));
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 4];
        g.run = Some(Run {
            server: "remote1",
            roots: vec![0],
            successful: true,
            fire: Some((id("light_the_fire").unwrap(), None)),
            access_lock: true,
            ..Run::default()
        });
        g
    }

    #[test]
    fn access_lock_keeps_the_root_but_light_the_fire_still_blanks_its_text() {
        for name in ["urtica_cipher", "cerebral_overwriter", "chekist_scion"] {
            let mut g = surviving_root(name);
            g.servers.sites[3].root[0].advancement = 1;
            let mut ordinary = g.clone();
            ordinary.run.as_mut().unwrap().fire = None;
            begin_access(&mut ordinary).unwrap();
            match name {
                "urtica_cipher" => assert_eq!(ordinary.deal.runner.hand.len(), 1),
                "cerebral_overwriter" => assert_eq!(ordinary.phase, Phase::AccessChoice),
                _ => assert_eq!(ordinary.tags, 2),
            }

            let before = g.deal.chance.counter();
            begin_access(&mut g).unwrap();
            assert_eq!(g.deal.chance.counter(), before);
            assert_eq!((g.deal.runner.hand.len(), g.tags), (4, 0));
            assert_eq!(g.run.as_ref().unwrap().focused(&g), id(name).ok());
            assert_eq!((g.phase, g.side), (Phase::Access, Side::Runner));
            assert_eq!(menu(&g).len(), 1);
            pick(&mut g, |a| a.access == Some("leave"));
            assert!(g.run.is_none());
            assert_eq!(g.servers.sites[3].root[0].id, id(name).unwrap());
        }
    }

    #[test]
    fn blank_agenda_waives_its_own_cost_but_keeps_external_fees() {
        for name in ["bellona", "melies_city_luxury_line", "sds_drone_deployment"] {
            let mut g = surviving_root(name);
            g.run.as_mut().unwrap().access_lock = false;
            g.credits[1] = 4;
            g.clicks[1] = 0;
            let mut ordinary = g.clone();
            ordinary.run.as_mut().unwrap().fire = None;
            begin_access(&mut ordinary).unwrap();
            assert_eq!(menu(&ordinary).len(), 1);
            assert_eq!(menu(&ordinary)[0].access, Some("leave"));

            let mut taxed = g.clone();
            taxed.delayed.lockdown = Some(id("napd_cordon").unwrap());
            begin_access(&mut taxed).unwrap();
            assert_eq!(menu(&taxed).len(), 2);
            pick(&mut taxed, |a| {
                a.access == Some("steal") && a.credit_cost == Some(4)
            });
            assert_eq!(taxed.credits[1], 0);
            assert_eq!(taxed.scored[1], [id(name).unwrap()]);

            begin_access(&mut g).unwrap();
            assert_eq!(menu(&g).len(), 1);
            pick(&mut g, |a| {
                a.access == Some("steal") && a.credit_cost == Some(0)
            });
            assert_eq!(g.credits[1], 4);
            assert_eq!(g.scored[1], [id(name).unwrap()]);
        }
    }

    #[test]
    fn ganked_encounter_draw_or_shuffle_tracks_the_interrupted_card_and_the_next_access() {
        let mut g = test_game(Side::Runner, &[], 3, 5);
        for (i, name) in ["sleipnir", "mycoweb"].iter().enumerate() {
            let mut ice = unrezzed_ice(name);
            ice.instance += i as u32;
            ice.rezzed = true;
            g.servers.sites[i].ice.push(ice);
        }
        g.deal.corp.hand.clear();
        begin(&mut g, &["hedge_fund", "ganked", "palisade"]);
        pick(&mut g, |a| a.access == Some("leave"));
        pick(&mut g, |a| a.site == Some(("rd", true, 0)));
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.id == id("sleipnir").ok());
        let mut draw = g.clone();
        pick(&mut draw, |a| a.contribution == Some(0));
        pick(&mut draw, |a| a.answer == Some(true));
        assert_eq!(draw.deal.corp.hand, [id("hedge_fund").unwrap()]);
        let r = draw.run.as_ref().unwrap();
        assert_eq!((r.index, r.total, r.slot), (3, 3, Some(0)));
        assert_eq!(r.focused(&draw), id("palisade").ok());

        pick(&mut g, |a| a.contribution == Some(1));
        let ganked = id("ganked").unwrap();
        let palisade = id("palisade").unwrap();
        for (offset, slot) in [(0, 1), (2, 0), (5, 2)] {
            let mut branch = g.clone();
            branch.deal.chance = crate::deal::Chance::new("rig-rulings");
            for _ in 0..offset {
                branch.deal.chance.random(2);
            }
            branch.samples = Some(vec![]);
            pick(&mut branch, |a| a.archives == Some(0));
            let r = branch.run.as_ref().unwrap();
            assert_eq!((r.index, r.total, r.slot), (2, 3, Some(slot)));
            assert_eq!(r.focused(&branch), Some(ganked));
            assert_eq!(branch.samples.as_deref(), Some(&[3, 2][..]));
            for action in ["leave", "trash"] {
                let mut resumed = branch.clone();
                pick(&mut resumed, |a| a.access == Some(action));
                let expected = match (slot, action) {
                    (0, "leave") => {
                        // The shuffled copy can be visited again under its new UID.
                        pick(&mut resumed, |a| a.mode == Some("decline"));
                        ganked
                    }
                    (2, _) => id("hedge_fund").unwrap(),
                    _ => palisade,
                };
                let r = resumed.run.as_ref().unwrap();
                assert_eq!((r.index, r.total, r.slot), (3, 3, Some(0)));
                assert_eq!(r.focused(&resumed), Some(expected));
            }
        }
    }

    #[test]
    fn ganked_offers_only_local_rezzed_ice_and_resumes_the_next_rd_access() {
        let mut corp = test_game(Side::Corp, &["virtual_service_agent"], 3, 8);
        let play = menu(&corp)
            .into_iter()
            .find(|a| a.kind == "play" && a.server == Some("rd"))
            .unwrap();
        corp.apply(play).unwrap();
        let mut g = test_game(Side::Runner, &[], 3, 5);
        g.servers = corp.servers;
        let unrezzed = g.servers.sites[1].ice[0].clone();
        g.servers.sites[1].ice[0].rezzed = true;
        g.servers.sites[1].ice.push(unrezzed);
        begin(&mut g, &["ganked", "hedge_fund"]);
        let offers = menu(&g);
        assert_eq!((g.phase, g.side), (Phase::AccessChoice, Side::Corp));
        assert_eq!(offers.len(), 2);
        assert_eq!(offers[0].site, Some(("rd", true, 0)));
        assert_eq!(offers[1].mode, Some("decline"));
        let mut decline = g.clone();
        decline.apply(offers[1]).unwrap();
        assert_eq!((decline.phase, decline.side), (Phase::Access, Side::Runner));
        assert_eq!(decline.deal.corp.deck.len(), 2);
        assert!(decline.discard[0].is_empty());
        g.apply(offers[0]).unwrap();
        assert_eq!(g.phase, Phase::EncounterIce);
        assert_eq!(g.discard[0], [id("ganked").unwrap()]);
        assert_eq!(g.archives_public, [true]);
        assert_eq!(
            g.run.as_ref().unwrap().visible_access(&g),
            id("ganked").ok()
        );
        for _ in 0..2 {
            let pass = menu(&g).into_iter().find(|a| a.kind == "continue").unwrap();
            g.apply(pass).unwrap();
        }
        assert_eq!((g.phase, g.side), (Phase::Access, Side::Runner));
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.index, r.total, r.passed_ice), (2, 2, 0));
        assert_eq!(r.focused(&g), id("hedge_fund").ok());
        // The credit loss fires but the encounter never passes this ice.
        assert_eq!((g.credits[1], g.tags), (4, 0));
    }

    #[test]
    fn ganked_during_pinhole_encounters_the_other_servers_ice_without_a_second_breach() {
        let mut g = test_game(Side::Runner, &[], 3, 5);
        let mut ice = unrezzed_ice("virtual_service_agent");
        ice.rezzed = true;
        g.servers.sites[1].ice.push(ice);
        let mut source = unrezzed_ice("ganked");
        source.instance += 1;
        g.servers.installed_count = source.instance;
        g.servers.sites[1].root.push(source);
        g.resolving = id("pinhole_threading").ok();
        g.run = Some(Run {
            server: "archives",
            successful: true,
            ..Run::default()
        });
        let mut targets = vec![];
        crate::run::pinhole_targets(&g, &mut targets);
        crate::run::pinhole_select(&mut g, targets[0]).unwrap();
        assert_eq!(
            crate::run::run_phase(&g, g.run.as_ref().unwrap()),
            "success"
        );
        pick(&mut g, |a| a.site == Some(("rd", true, 0)));
        let r = g.run.as_ref().unwrap();
        assert_eq!(crate::run::run_phase(&g, r), "encounter-ice");
        assert_eq!(
            (r.server, r.position, r.access_server()),
            ("archives", 0, "rd")
        );
        assert_eq!(r.visible_access(&g), id("ganked").ok());
        assert_eq!((r.index, r.total), (1, 0));
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        assert_eq!(g.credits[1], 4);
        assert!(g.run.is_none());
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Runner));
    }

    #[test]
    fn drafter_rebases_pending_accesses_and_only_the_original_copy_can_resume() {
        let mut g = test_game(Side::Runner, &[], 3, 5);
        let upgrade = id("ganked").unwrap();
        let op = id("hedge_fund").unwrap();
        g.archive(op, true);
        g.deal.corp.hand = vec![upgrade];
        let mut ice = unrezzed_ice("drafter");
        ice.rezzed = true;
        g.servers.sites[2].ice.push(ice);
        let mut source = unrezzed_ice("ganked");
        source.instance += 1;
        g.servers.installed_count = source.instance;
        g.servers.sites[2].root.push(source);
        g.run = Some(Run {
            server: "archives",
            roots: vec![0],
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        choose(&mut g, 0);
        pick(&mut g, |a| a.site == Some(("archives", true, 0)));
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        assert_eq!(g.discard[0], [op, upgrade]);
        assert_eq!(g.run.as_ref().unwrap().remaining, [0, 1]);
        // Recover the earlier pending card. The accessed copy is now at
        // slot zero, and HQ holds an unrelated copy of exactly that print.
        pick(&mut g, |a| a.archives == Some(0));
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.index, r.total), (1, 2));
        assert_eq!(r.remaining, [0]);
        for original in [false, true] {
            let mut branch = g.clone();
            pick(&mut branch, |a| {
                if original {
                    a.archives == Some(0)
                } else {
                    a.hand == Some(0)
                }
            });
            pick(&mut branch, |a| a.server == Some("hq"));
            let r = branch.run.as_ref().unwrap();
            assert_eq!((branch.phase, branch.side), (Phase::Access, Side::Runner));
            assert_eq!(r.focused(&branch), Some(upgrade));
            assert_eq!(r.access_server(), "archives");
            assert_eq!(r.root, original);
            assert!(r.remaining.is_empty());
            if original {
                assert_eq!((r.index, r.total, r.root_server()), (1, 2, "hq"));
                pick(&mut branch, |a| a.access == Some("trash"));
                assert!(branch.servers.sites[0].root.is_empty());
                assert_eq!(branch.discard[0], [upgrade]);
                assert_eq!(branch.run.as_ref().unwrap().index, 2);
            } else {
                assert_eq!((r.index, r.total), (2, 2));
                assert!(menu(&branch).iter().all(|a| a.access != Some("trash")));
            }
        }
    }

    #[test]
    fn replacement_breach_encounters_its_ice_without_moving_the_run() {
        let mut g = test_game(Side::Runner, &[], 3, 5);
        for k in [1, 2] {
            let mut ice = unrezzed_ice(if k == 1 {
                "virtual_service_agent"
            } else {
                "palisade"
            });
            ice.instance += k as u32;
            ice.rezzed = true;
            g.servers.sites[k].ice.push(ice);
        }
        begin(&mut g, &["ganked", "hedge_fund"]);
        let run = g.run.as_mut().unwrap();
        run.server = "archives";
        run.breach_server = Some("rd");
        assert_eq!(menu(&g)[0].site, Some(("rd", true, 0)));
        choose(&mut g, 0);
        assert_eq!(crate::tensor::current_ice(&g), Some(("rd", true, 0)));
        for _ in 0..2 {
            let pass = menu(&g).into_iter().find(|a| a.kind == "continue").unwrap();
            g.apply(pass).unwrap();
        }
        let run = g.run.as_ref().unwrap();
        assert_eq!(
            (run.server, run.access_server(), run.position),
            ("archives", "rd", 0)
        );
        assert_eq!((g.credits[1], run.passed_ice), (4, 0));
        assert_eq!(run.focused(&g), id("hedge_fund").ok());
    }

    #[test]
    fn ganked_stopping_rows_fire_before_the_remaining_access_is_abandoned() {
        for (name, tags, income) in [("tree_line", 0, 1), ("pharos", 1, 0)] {
            let mut g = test_game(Side::Runner, &[], 3, 5);
            let mut ice = unrezzed_ice(name);
            ice.rezzed = true;
            g.servers.sites[1].ice.push(ice);
            begin(&mut g, &["ganked", "hedge_fund"]);
            let before = g.credits[0];
            choose(&mut g, 0);
            assert_eq!(g.phase, Phase::EncounterIce);
            assert_eq!(
                g.run.as_ref().unwrap().visible_access(&g),
                id("ganked").ok()
            );
            for _ in 0..2 {
                let pass = menu(&g).into_iter().find(|a| a.kind == "continue").unwrap();
                g.apply(pass).unwrap();
            }
            assert_eq!((g.tags, g.credits[0]), (tags, before + income));
            assert!(g.run.is_none());
            assert_eq!(g.discard[0], [id("ganked").unwrap()]);
            assert_eq!(g.deal.corp.deck, [id("hedge_fund").unwrap()]);
        }
    }

    #[test]
    fn ganked_envelopment_either_stops_the_run_or_trashes_itself_before_the_next_access() {
        for power in [0, 4] {
            let mut g = test_game(Side::Runner, &[], 3, 5);
            let mut ice = unrezzed_ice("envelopment");
            ice.rezzed = true;
            ice.power = power;
            g.servers.sites[1].ice.push(ice);
            begin(&mut g, &["ganked", "hedge_fund"]);
            choose(&mut g, 0);
            let run = g.run.as_ref().unwrap();
            assert_eq!(run.visible_access(&g), id("ganked").ok());
            assert_eq!(run.encounter.as_ref().unwrap().count, power + 1);
            for _ in 0..2 {
                let pass = menu(&g).into_iter().find(|a| a.kind == "continue").unwrap();
                g.apply(pass).unwrap();
            }
            if power == 0 {
                assert!(g.servers.sites[1].ice.is_empty());
                assert_eq!(
                    g.discard[0],
                    [id("ganked").unwrap(), id("envelopment").unwrap()]
                );
                assert_eq!((g.phase, g.side), (Phase::Access, Side::Runner));
                let run = g.run.as_ref().unwrap();
                assert_eq!((run.index, run.total, run.passed_ice), (2, 2, 0));
                assert!(run.access_encounter.is_none() && run.encounter.is_none());
                assert_eq!(run.focused(&g), id("hedge_fund").ok());
            } else {
                assert!(g.run.is_none());
                assert_eq!(g.servers.sites[1].ice[0].power, power);
                assert_eq!(g.discard[0], [id("ganked").unwrap()]);
            }
        }
    }

    #[test]
    fn ganked_waits_for_the_departed_ice_ob_window_before_resuming_rd() {
        let mut g = test_game(Side::Runner, &[], 3, 5);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        let mut ice = unrezzed_ice("envelopment");
        ice.rezzed = true;
        g.servers.installed_count = ice.instance;
        g.servers.sites[1].ice.push(ice);
        begin(&mut g, &["ganked", "event_horizon", "hedge_fund"]);
        pick(&mut g, |a| a.site == Some(("rd", true, 0)));
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        let r = g.run.as_ref().unwrap();
        assert_eq!(r.visible_access(&g), id("ganked").ok());
        assert_eq!(r.public_departed_ice(&g), Some(1));
        assert_eq!(crate::identity::run_phase(&g), "encounter-ice");
        assert!(r.encounter.is_none() && g.servers.sites[1].ice.is_empty());
        for install in [false, true] {
            let mut b = g.clone();
            pick(&mut b, |a| a.answer == Some(install));
            if install {
                pick(&mut b, |a| a.id == id("event_horizon").ok());
                assert_eq!(
                    b.run.as_ref().unwrap().visible_access(&b),
                    id("ganked").ok()
                );
                pick(&mut b, |a| a.server == Some("rd"));
                let replacement = &b.servers.sites[1].ice[0];
                assert!(replacement.rezzed && replacement.id == id("event_horizon").unwrap());
            }
            let r = b.run.as_ref().unwrap();
            assert_eq!((b.phase, b.side), (Phase::Access, Side::Runner));
            assert!(r.encounter.is_none() && r.access_encounter.is_none());
            assert!(r.projected_ice().is_none() && r.archived_ice.is_none());
            assert_eq!(
                (r.index, r.total, r.passed_ice),
                (2, if install { 2 } else { 3 }, 0)
            );
            assert_eq!(r.focused(&b), Some(b.deal.corp.deck[0]));
        }
    }

    #[test]
    fn ganked_waits_for_ob_and_yakov_then_returns_to_the_shifted_access() {
        let mut g = test_game(Side::Runner, &[], 3, 5);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        let mut ice = unrezzed_ice("virtual_service_agent");
        ice.rezzed = true;
        g.servers.sites[1].ice.push(ice);
        for (i, name) in ["ganked", "yakov_erikovich_avdakov"]
            .into_iter()
            .enumerate()
        {
            let mut p = unrezzed_ice(name);
            p.instance += 1 + i as u32;
            p.rezzed = true;
            g.servers.sites[1].root.push(p);
        }
        g.run = Some(Run {
            server: "rd",
            roots: vec![0, 1],
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        choose(&mut g, 0);
        choose(&mut g, 0);
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].id, Some(g.identities[0]));
        assert_eq!(order[1].site, Some(("rd", false, 0)));
        let before = g.credits[0];
        for (i, a) in order.into_iter().enumerate() {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!(branch.credits[0], before + i as i16 * 2);
            let r = branch.run.as_ref().unwrap();
            assert!(r.encounter.is_none() && r.slot.is_none());
            assert_eq!(r.visible_access(&branch), id("ganked").ok());
            assert_eq!(crate::identity::run_phase(&branch), "breach");
            assert_eq!(r.roots, [0]);
            // Ganked costs zero. Accepting Ob still shuffles R&D.
            choose(&mut branch, i);
            assert_eq!(branch.identity.corp_used, (i == 0).then_some(g.serial));
            assert_eq!(branch.credits[0], before + 2);
            assert_eq!(branch.phase, Phase::EncounterIce);
            for _ in 0..2 {
                let pass = menu(&branch)
                    .into_iter()
                    .find(|a| a.kind == "continue")
                    .unwrap();
                branch.apply(pass).unwrap();
            }
            let r = branch.run.as_ref().unwrap();
            assert!(r.access_encounter.is_none() && r.encounter.is_none());
            assert_eq!((r.index, r.total, r.passed_ice), (2, 2, 0));
            assert_eq!(r.focused(&branch), id("yakov_erikovich_avdakov").ok());
            assert_eq!(branch.discard[0], [id("ganked").unwrap()]);
        }
    }

    #[test]
    fn unrezzed_ganked_skips_ob_and_holds_access_through_event_horizons_choices() {
        let mut g = test_game(Side::Runner, &["cleaver"], 4, 10);
        let play = menu(&g).into_iter().find(|a| a.kind == "play").unwrap();
        g.apply(play).unwrap();
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        let mut ice = unrezzed_ice("event_horizon");
        ice.rezzed = true;
        g.servers.sites[1].ice.push(ice);
        let mut upgrade = unrezzed_ice("ganked");
        upgrade.instance += 1;
        g.servers.sites[1].root.push(upgrade);
        g.run = Some(Run {
            server: "rd",
            roots: vec![0],
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        choose(&mut g, 0);
        assert_eq!(g.phase, Phase::EncounterIce);
        assert_eq!(g.identity.corp_used, None);
        assert_eq!(g.archives_public, [true]);
        for _ in 0..2 {
            let pass = menu(&g).into_iter().find(|a| a.kind == "continue").unwrap();
            g.apply(pass).unwrap();
        }
        assert_eq!(menu(&g)[0].credit_cost, Some(3));
        choose(&mut g, 1);
        assert_eq!(g.side, Side::Corp);
        assert_eq!(menu(&g)[0].id, id("cleaver").ok());
        choose(&mut g, 0);
        assert_eq!(g.discard[1], [id("cleaver").unwrap()]);
        assert_eq!(
            g.run.as_ref().unwrap().visible_access(&g),
            id("ganked").ok()
        );
        assert_eq!(menu(&g)[0].credit_cost, Some(3));
        choose(&mut g, 1);
        assert!(g.run.is_none());
        assert_eq!(g.discard[0], [id("ganked").unwrap()]);
    }

    #[test]
    fn poetri_install_during_hq_access_tracks_copies_through_both_departures() {
        let upgrade = id("manegarm_skunkworks").unwrap();
        let operation = id("hedge_fund").unwrap();
        let agenda = id("ontological_dependence").unwrap();
        for known in [operation, upgrade] {
            // The random targets are the second and fourth cards. After
            // scoring the fourth card, install either copy of the upgrade.
            let mut g = test_game(Side::Runner, &[], 3, 5);
            g.identities[0] = id("poetri_luxury_brands_all_the_rage").unwrap();
            g.deal.corp.hand = vec![upgrade, known, operation, agenda];
            g.deal.corp.deck[0] = id("ping").unwrap();
            g.deal.chance = crate::deal::Chance::new("hq7");
            g.run = Some(Run {
                server: "hq",
                central: 2,
                ..Run::default()
            });
            begin_access(&mut g).unwrap();
            for action in ["leave", "steal"] {
                let a = menu(&g)
                    .into_iter()
                    .find(|a| a.access == Some(action))
                    .unwrap();
                g.apply(a).unwrap();
            }
            for slot in 0..=usize::from(known == upgrade) {
                let mut state = g.clone();
                let target = menu(&state)
                    .into_iter()
                    .find(|a| a.hand == Some(slot))
                    .unwrap();
                state.apply(target).unwrap();
                let site = menu(&state)
                    .into_iter()
                    .find(|a| a.server == Some("hq"))
                    .unwrap();
                state.apply(site).unwrap();
                assert_eq!(
                    (state.side, state.phase),
                    (Side::Runner, Phase::AccessChoice)
                );
                assert_eq!(state.servers.get(("hq", false, 0)).unwrap().seen, slot == 1);
                assert_eq!(
                    state.visible_hand(Side::Corp).collect::<Vec<_>>(),
                    [(slot == 0).then_some(known), None]
                );
                let observation = |game: &Game| {
                    let mut rows = vec![];
                    crate::tensor::Encoder::default().encode(
                        game,
                        &[],
                        &menu(game),
                        None,
                        &mut rows,
                    );
                    rows
                };
                let before = observation(&state);
                std::mem::swap(&mut state.deal.corp.hand[1], &mut state.deal.corp.deck[0]);
                assert_eq!(before, observation(&state));
            }
        }
    }

    #[test]
    fn poetri_rebases_unvisited_hq_and_roots_before_the_next_access() {
        let mut g = test_game(Side::Runner, &[], 3, 5);
        g.identities[0] = id("poetri_luxury_brands_all_the_rage").unwrap();
        let agenda = id("melies_city_luxury_line").unwrap();
        let upgrade = id("manegarm_skunkworks").unwrap();
        let last = id("hedge_fund").unwrap();
        g.deal.corp.hand = vec![upgrade, last];
        g.deal
            .corp
            .hand
            .insert(g.deal.chance.clone().random(3), agenda);
        let old = unrezzed_ice("manegarm_skunkworks");
        let mut keep = unrezzed_ice("mahkota_langit_grid");
        keep.instance += 1;
        g.servers.sites[0].root = vec![old, keep];
        g.run = Some(Run {
            server: "hq",
            roots: vec![0, 1],
            central: 2,
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.purpose == Some("access") && a.site.is_none());
        pick(&mut g, |a| a.access == Some("steal"));
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.server == Some("hq"));
        pick(&mut g, |a| a.site == Some(("hq", false, 0)));
        pick(&mut g, |a| a.mode == Some("decline"));
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.index, r.total), (1, 4));
        assert_eq!(
            (r.roots.as_slice(), r.hidden.as_slice()),
            (&[0][..], &[0][..])
        );
        assert_eq!(g.deal.corp.hand, [last]);
        assert_eq!(g.discard[0], [upgrade]);
        assert_eq!(g.servers.sites[0].root[0].instance, 5);
        assert!(
            menu(&g)
                .iter()
                .all(|a| a.id.is_none() && a.answer.is_some())
        );
        for include in [false, true] {
            let mut b = g.clone();
            pick(&mut b, |a| a.answer == Some(include));
            let count = 3 + usize::from(include);
            let r = b.run.as_ref().unwrap();
            assert_eq!(r.total, count);
            assert_eq!(menu(&b).len(), count - 1);
            assert!(menu(&b).iter().all(|a| a.id.is_none()));
            pick(&mut b, |a| a.site.is_none());
            assert_eq!(b.run.as_ref().unwrap().visible_access(&b), Some(last));
            pick(&mut b, |a| a.access == Some("leave"));
            if include {
                pick(&mut b, |a| a.site == Some(("hq", false, 0)));
            }
            assert_eq!(
                b.run.as_ref().unwrap().visible_access(&b),
                id("mahkota_langit_grid").ok()
            );
            pick(&mut b, |a| a.access == Some("leave"));
            if include {
                assert_eq!(b.run.as_ref().unwrap().visible_access(&b), Some(upgrade));
                pick(&mut b, |a| a.access == Some("leave"));
            }
            assert!(b.run.is_none());
            assert_eq!(b.servers.sites[0].root[1].seen, include);
        }
    }

    #[test]
    fn divested_trust_recovers_only_the_latest_stolen_copy_and_cannot_prevent_a_win() {
        let mut g = rd(&["offworld_office"]);
        let office = id("offworld_office").unwrap();
        let trust = id("divested_trust").unwrap();
        g.scored[0].push(trust);
        g.scored[1].push(office);
        g.points = [1, 2];
        let mut winning = g.clone();
        winning.base_goal = 4;
        choose(&mut winning, 0);
        assert_eq!(winning.winner, Some(Side::Runner));
        assert_eq!(winning.scored[0], [trust]);
        let hand = g.deal.corp.hand.len();
        choose(&mut g, 0);
        assert_eq!(menu(&g).len(), 2);
        for a in menu(&g) {
            assert_eq!(a.purpose, Some("forfeit"));
            let mut b = g.clone();
            b.apply(a).unwrap();
            assert_eq!(b.phase, Phase::Response);
            if a.answer == Some(true) {
                assert_eq!(b.points, [0, 2]);
                assert_eq!(b.scored[1], [office]);
                assert_eq!(b.servers.removed, [trust]);
                assert_eq!(b.deal.corp.hand[hand..], [office]);
                assert_eq!(b.credits[0], g.credits[0] + 5);
            } else {
                assert_eq!(b.points, [1, 4]);
                assert_eq!(b.scored[1], [office, office]);
                assert_eq!(b.scored[0], [trust]);
                assert_eq!(b.deal.corp.hand.len(), hand);
                assert_eq!(b.credits[0], g.credits[0]);
            }
        }
    }

    #[test]
    fn divested_agenda_reenters_the_random_hq_pool_with_a_fresh_hidden_identity() {
        let mut g = test_game(Side::Runner, &[], 3, 5);
        let office = id("offworld_office").unwrap();
        g.deal.corp.hand = vec![office, office];
        g.deal.chance = crate::deal::Chance::new("hq7");
        g.scored[0].push(id("divested_trust").unwrap());
        g.points = [1, 0];
        g.run = Some(Run {
            server: "hq",
            central: 2,
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.access == Some("steal"));
        pick(&mut g, |a| {
            a.purpose == Some("forfeit") && a.answer == Some(true)
        });
        assert_eq!(g.deal.corp.hand, [office, office]);
        let r = g.run.as_ref().unwrap();
        let next = r.slot.unwrap();
        assert_eq!(r.hidden, [1 - next]);
        assert_eq!(r.accessed_hq, [(next, office)]);
        let hand: Vec<_> = g.visible_hand(Side::Corp).collect();
        assert_eq!(hand[next], Some(office));
        assert_eq!(hand[1 - next], None);
        pick(&mut g, |a| a.access == Some("steal"));
        assert_eq!(g.points, [0, 2]);
        assert_eq!(g.deal.corp.hand, [office]);
    }

    #[test]
    fn divested_trust_chooses_the_forfeited_copy_and_does_not_cancel_send_a_message() {
        let trust = id("divested_trust").unwrap();
        let mut g = rd(&["offworld_office"]);
        let hub = id("superconducting_hub").unwrap();
        g.scored[0] = vec![trust, hub, trust];
        g.points = [3, 0];
        choose(&mut g, 0);
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        for (i, a) in order.into_iter().enumerate() {
            assert_eq!(a.corp_score, Some(i * 2));
            let mut b = g.clone();
            b.apply(a).unwrap();
            let mut declined = b.clone();
            choose(&mut declined, 1);
            choose(&mut declined, 0);
            choose(&mut b, 0);
            assert_eq!(
                b.scored[0],
                if i == 0 { [hub, trust] } else { [trust, hub] }
            );
            assert_eq!(
                declined.scored[0],
                if i == 0 { [trust, hub] } else { [hub, trust] }
            );
            assert!(b.run.is_none() && declined.run.is_none());
        }
        for trust_first in [false, true] {
            let mut g = rd(&["send_a_message"]);
            g.scored[0].push(trust);
            g.points[0] = 1;
            g.servers.sites[0].ice.push(unrezzed_ice("palisade"));
            choose(&mut g, 0);
            assert_eq!(menu(&g)[0].runner_score, Some(0));
            choose(&mut g, usize::from(trust_first));
            for recover in [trust_first, !trust_first] {
                if recover {
                    assert_eq!(menu(&g)[0].answer, Some(true));
                } else {
                    assert_eq!(menu(&g)[0].site, Some(("hq", true, 0)));
                }
                choose(&mut g, 0);
            }
            assert!(g.run.is_none() && !crate::reactions::resolving(&g, "steal"));
            assert!(g.servers.sites[0].ice[0].rezzed);
            assert_eq!(g.points, [0, 0]);
            assert_eq!(
                g.deal.corp.hand.last(),
                Some(&id("send_a_message").unwrap())
            );
        }
    }

    #[test]
    fn message_can_retire_unique_ice_on_the_breached_server() {
        let mut g = rd(&["send_a_message", "hedge_fund"]);
        let mut previous = unrezzed_ice("lycian_multi_munition");
        previous.rezzed = true;
        previous.instance = 81;
        g.servers.sites[1].ice.push(previous);
        g.servers.sites[0]
            .ice
            .push(unrezzed_ice("lycian_multi_munition"));
        choose(&mut g, 0);
        choose(&mut g, 0);
        crate::servers::roots::rez::assert_message_prompt(&g);
        assert!(g.servers.sites[1].ice.is_empty());
        assert_eq!(g.discard[0], [id("lycian_multi_munition").unwrap()]);
        assert_eq!(menu(&g).len(), 7);
        choose(&mut g, 5);
        assert_eq!((g.phase, g.side), (Phase::Access, Side::Runner));
        assert_eq!(g.servers.sites[0].ice[0].extra.lycian_types, 6);
        let r = g.run.as_ref().unwrap();
        assert_eq!(r.position, 0);
        assert_eq!(r.visible_access(&g), id("hedge_fund").ok());
    }

    #[test]
    fn message_rez_after_tao_swap_can_empty_the_breached_remote() {
        for name in ["seraph", "lycian_multi_munition"] {
            let mut g = surviving_root("send_a_message");
            g.run = Some(Run {
                server: "remote1",
                roots: vec![0],
                successful: true,
                ..Run::default()
            });
            g.identities[1] = id("tao_salonga_telepresence_magician").unwrap();
            let mut old = unrezzed_ice(name);
            old.rezzed = true;
            old.instance = 81;
            g.servers.sites[1].ice.push(old);
            g.servers.sites[3].ice.push(unrezzed_ice(name));
            begin_access(&mut g).unwrap();
            pick(&mut g, |a| a.access == Some("steal"));
            for server in ["remote1", "rd"] {
                assert_eq!(g.phase, Phase::Identity);
                pick(&mut g, |a| a.site == Some((server, true, 0)));
            }
            assert_eq!(g.servers.sites[3].ice[0].instance, 81);
            pick(&mut g, |a| a.site == Some(("rd", true, 0)));
            assert_eq!(g.servers.sites.len(), 3);
            assert_eq!(g.discard[0], [id(name).unwrap()]);
            assert_eq!(g.archives_public, [true]);
            assert_eq!(g.servers.sites[1].ice[0].instance, 4);
            assert!(g.servers.sites[1].ice[0].rezzed);
            if name == "lycian_multi_munition" {
                // Even without the original server the rez owns its prompt.
                crate::servers::roots::rez::assert_message_prompt(&g);
                choose(&mut g, 5);
                assert_eq!(g.servers.sites[1].ice[0].extra.lycian_types, 6);
            }
            assert!(g.run.is_none() && g.servers.agenda.is_none());
            assert!(!crate::reactions::resolving(&g, "steal"));
            assert_eq!((g.phase, g.side), (Phase::Response, Side::Runner));
        }
    }

    #[test]
    fn stolen_message_grants_thunderbolt_before_continuing_to_the_next_access() {
        for name in ["tyr", "bumi_1_0"] {
            let mut g = rd(&["send_a_message", "hedge_fund"]);
            g.identities[0] = id("thunderbolt_armaments_peace_through_power").unwrap();
            g.servers.sites[0].ice.push(unrezzed_ice(name));
            choose(&mut g, 0);
            choose(&mut g, 0);
            let resumed = |b: &Game| {
                assert_eq!((b.phase, b.side), (Phase::Access, Side::Runner));
                assert!(b.servers.rez_offer.is_none());
                let run = b.run.as_ref().unwrap();
                assert!(!crate::reactions::resolving(b, "rez"));
                assert_eq!(run.boosted_ice, [4]);
                assert_eq!(run.thunderbolt_rows(4), 1);
                assert_eq!(run.visible_access(b), id("hedge_fund").ok());
            };
            if name == "tyr" {
                resumed(&g);
            } else {
                crate::servers::roots::rez::assert_message_prompt(&g);
                assert_eq!(g.run.as_ref().unwrap().thunderbolt_rows(4), 0);
                let order = menu(&g);
                assert_eq!(order.len(), 2);
                assert_eq!(order[0].site, Some(("hq", true, 0)));
                assert_eq!(order[1].id, Some(g.identities[0]));
                for a in order {
                    let mut b = g.clone();
                    b.apply(a).unwrap();
                    resumed(&b);
                }
            }
        }
    }

    #[test]
    fn message_can_boost_ice_at_another_server_and_resume_the_breach() {
        for other in [false, true] {
            let mut g = rd(&["send_a_message", "hedge_fund"]);
            let mut grid = unrezzed_ice("brasilia_government_grid");
            grid.rezzed = true;
            grid.instance = 82;
            g.servers.sites[1].root.push(grid);
            g.servers.sites[0].ice.push(unrezzed_ice("palisade"));
            if other {
                let mut target = unrezzed_ice("tithe");
                target.instance = 83;
                target.rezzed = true;
                g.servers.sites[2].ice.push(target);
            }
            choose(&mut g, 0);
            choose(&mut g, 0);
            if other {
                crate::servers::roots::rez::assert_message_prompt(&g);
                assert_eq!(menu(&g).len(), 2);
                let mut skip = g.clone();
                choose(&mut skip, 1);
                assert_eq!(skip.phase, Phase::Access);
                assert!(skip.servers.sites[2].ice[0].rezzed);
                choose(&mut g, 0);
                assert!(!g.servers.sites[2].ice[0].rezzed);
                assert_eq!(g.run.as_ref().unwrap().boosted_ice, [4; 3]);
            }
            assert_eq!(g.phase, Phase::Access);
            assert!(g.servers.rez_offer.is_none());
            assert_eq!(
                g.run.as_ref().unwrap().visible_access(&g),
                id("hedge_fund").ok()
            );
        }
    }

    #[test]
    fn message_free_rez_preserves_the_breach_through_echo_ordering_or_hakarl_derez() {
        for name in ["echo", "hakarl_1_0"] {
            let mut g = rd(&["send_a_message", "hedge_fund"]);
            let mut existing = unrezzed_ice(if name == "echo" { "echo" } else { "palisade" });
            existing.instance = 82;
            existing.rezzed = true;
            g.servers.sites[0].ice.push(existing);
            g.servers.sites[1].ice.push(unrezzed_ice(name));
            choose(&mut g, 0);
            choose(&mut g, 0);
            crate::servers::roots::rez::assert_message_prompt(&g);
            assert_eq!(menu(&g).len(), 2);
            for a in menu(&g) {
                let mut b = g.clone();
                b.apply(a).unwrap();
                assert_eq!(b.phase, Phase::Access);
                assert_eq!(
                    b.run.as_ref().unwrap().visible_access(&b),
                    id("hedge_fund").ok()
                );
                if name == "echo" {
                    for k in [0, 1] {
                        assert_eq!(b.servers.sites[k].ice[0].power, 1);
                    }
                } else {
                    assert_eq!(b.servers.sites[0].ice[0].rezzed, a.site.is_none());
                }
            }
        }
    }

    #[test]
    fn perfect_recall_uses_the_breached_server_when_it_differs_from_the_run_target() {
        let mut g = rd(&["offworld_office", "hedge_fund"]);
        let r = g.run.as_mut().unwrap();
        r.server = "archives";
        r.breach_server = Some("rd");
        for k in [1, 2] {
            let mut p = unrezzed_ice("perfect_recall");
            p.instance += k as u32;
            p.rezzed = true;
            g.servers.sites[k].root.push(p);
        }
        choose(&mut g, 0);
        assert_eq!(g.servers.sites[1].root[0].power, 1);
        assert_eq!(g.servers.sites[2].root[0].power, 0);
    }

    #[test]
    fn storgotic_and_clone_counters_wait_for_their_damage_window() {
        for active in [Side::Corp, Side::Runner] {
            let mut g = test_game(active, &[], 2, 5);
            g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
            g.identities[1] = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
            let mut resonator = unrezzed_ice("storgotic_resonator");
            resonator.rezzed = true;
            g.servers.sites[0].root.push(resonator);
            g.deal.runner.hand = vec![id("strike_fund").unwrap()];
            if active == Side::Corp {
                assert!(
                    crate::encounter::take(
                        &mut g,
                        1,
                        false,
                        Side::Corp,
                        crate::encounter::Resume::CorpAction
                    )
                    .unwrap()
                );
            } else {
                g.deal.runner.hand.push(id("sure_gamble").unwrap());
                begin(&mut g, &["fujii_asset_retrieval"]);
                choose(&mut g, 0);
                assert_eq!(g.side, Side::Runner);
                assert_eq!(g.servers.sites[0].root[0].power, 0);
                assert_eq!(g.servers.clone_power, 0);
                choose(&mut g, 0);
            }
            assert_eq!((g.phase, g.side), (Phase::Damage, Side::Corp));
            let order = menu(&g);
            assert_eq!(order.len(), 2);
            assert_eq!(
                (order[0].trigger, order[1].trigger),
                (Some("trash"), Some("damage"))
            );
            for action in order {
                let mut branch = g.clone();
                branch.apply(action).unwrap();
                assert_eq!(branch.servers.sites[0].root[0].power, 1);
                assert_eq!(branch.servers.clone_power, 1);
                if active == Side::Corp {
                    assert_eq!((branch.phase, branch.side), (Phase::Damage, Side::Runner));
                    choose(&mut branch, 0);
                }
                assert_eq!(branch.phase, Phase::Response);
                assert_eq!(branch.side, active);
            }
        }
    }

    #[test]
    fn plaza_credits_epiphany_at_the_chosen_time_around_a_tag_install() {
        let mut g = test_game(Side::Runner, &["dr_nuka_vrolyck"], 3, 10);
        g.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
        g.identities[1] = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        g.points[1] = 2;
        let mut plaza = unrezzed_ice("public_access_plaza");
        plaza.rezzed = true;
        g.servers.sites[0].root.push(plaza);
        g.run = Some(Run {
            server: "hq",
            roots: vec![0],
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        let trash = menu(&g)
            .into_iter()
            .find(|a| a.access == Some("trash"))
            .unwrap();
        g.apply(trash).unwrap();
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        for action in order {
            let mut branch = g.clone();
            branch.apply(action).unwrap();
            assert_eq!((branch.tags, branch.phase), (1, Phase::RigChoice));
            assert_eq!(branch.identity.power, u8::from(action.archives.is_none()));
            let r = branch.run.as_ref().unwrap();
            // The original accessed copy belongs to the suspended window.
            assert_eq!(r.focused(&branch), id("public_access_plaza").ok());
            assert_eq!(r.visible_access(&branch), id("public_access_plaza").ok());
            assert_eq!(crate::tensor::run_phase(&branch, r), "breach");
            assert!(crate::reactions::suspended_access(&branch));
            choose(&mut branch, 0);
            assert_eq!((branch.identity.power, branch.phase), (1, Phase::Response));
            assert_eq!(branch.rig.pieces.len(), 1);
        }
    }

    #[test]
    fn vera_survives_either_reality_plus_reward_before_the_next_access() {
        let mut g = rd(&["oracle_thinktank", "hedge_fund", "hedge_fund", "hedge_fund"]);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        let mut vera = unrezzed_ice("vera_ivanovna_shuyskaya");
        vera.rezzed = true;
        g.servers.sites[0].root.push(vera);
        choose(&mut g, 0);
        assert_eq!(menu(&g)[0].runner_score, Some(0));
        choose(&mut g, 0);
        assert_eq!((g.phase, g.tags), (Phase::Identity, 1));
        for reward in menu(&g) {
            let mut branch = g.clone();
            branch.apply(reward).unwrap();
            assert_eq!((branch.phase, branch.side), (Phase::RootChoice, Side::Corp));
            assert_eq!(menu(&branch)[1].answer, Some(false));
            choose(&mut branch, 1);
            assert_eq!(branch.tags, 1);
            assert_eq!(branch.deal.runner.hand, g.deal.runner.hand);
            assert_eq!(
                branch.run.as_ref().unwrap().focused(&branch),
                id("hedge_fund").ok()
            );
        }
    }

    #[test]
    fn vera_trashes_the_selected_copy_and_preserves_remaining_grip_order() {
        let mut g = rd(&["kingmaking"]);
        let mut vera = unrezzed_ice("vera_ivanovna_shuyskaya");
        vera.rezzed = true;
        g.servers.sites[0].root.push(vera);
        let first = id("vrcation").unwrap();
        let middle = id("simulchip").unwrap();
        g.deal.runner.hand = vec![first, middle, first];
        choose(&mut g, 0);
        choose(&mut g, 0);
        assert_eq!(menu(&g).len(), 3);
        assert!(menu(&g).iter().all(|a| a.hand.is_none()));
        choose(&mut g, 2);
        assert_eq!(g.deal.runner.hand, [first, middle]);
        assert_eq!(g.discard[1].last(), Some(&first));
    }

    #[test]
    fn vera_reveal_can_interrupt_the_tag_and_epiphany_in_any_order() {
        let mut g = rd(&["oracle_thinktank"]);
        g.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
        let vera = id("vera_ivanovna_shuyskaya").unwrap();
        g.servers.sites[0].root.push(crate::servers::Installed {
            instance: 4,
            faceup_agenda: false,
            id: vera,
            rezzed: true,
            advancement: 0,
            credit: 0,
            power: 0,
            extra: Default::default(),
            serial: 1,
            seen: false,
        });
        choose(&mut g, 0);
        assert_eq!(menu(&g).len(), 3);
        for first in 0..3 {
            for second in 0..2 {
                let mut b = g.clone();
                for index in [first, second] {
                    if menu(&b)[0].answer.is_some() {
                        choose(&mut b, 1);
                    }
                    let choice = menu(&b)[index];
                    assert_eq!(choice.trigger, Some("steal"));
                    b.apply(choice).unwrap();
                }
                if b.phase == Phase::RootChoice {
                    choose(&mut b, 1);
                }
                assert_eq!((b.tags, b.identity.power), (1, 1));
                assert_eq!((b.phase, b.side), (Phase::Response, Side::Runner));
                assert_eq!(b.deal.runner.hand, g.deal.runner.hand);
            }
        }
        choose(&mut g, 2);
        assert!(
            menu(&g)
                .iter()
                .all(|a| a.id.is_none() && a.answer.is_some())
        );
        choose(&mut g, 0);
        assert_eq!(menu(&g).len(), g.deal.runner.hand.len());
        choose(&mut g, 1);
        assert_eq!(g.discard[1].last().copied(), id("cleaver").ok());
        assert_eq!(menu(&g).len(), 2);
    }

    fn unrezzed_ice(name: &str) -> crate::servers::Installed {
        crate::servers::Installed {
            instance: 4,
            faceup_agenda: false,
            id: id(name).unwrap(),
            rezzed: false,
            advancement: 0,
            credit: 0,
            power: 0,
            extra: Default::default(),
            serial: 1,
            seen: false,
        }
    }

    #[test]
    fn poetri_replacement_enlarges_archives_without_flipping_the_new_card() {
        let mut g = test_game(Side::Runner, &[], 3, 5);
        g.identities[0] = id("poetri_luxury_brands_all_the_rage").unwrap();
        g.deal.corp.hand = vec![id("maskirovka").unwrap()];
        g.servers.sites[0].ice.push(unrezzed_ice("palisade"));
        g.archive(id("ontological_dependence").unwrap(), true);
        g.archive(id("hedge_fund").unwrap(), false);
        g.run = Some(Run {
            server: "archives",
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        choose(&mut g, 0);
        let steal = menu(&g)
            .into_iter()
            .find(|a| a.access == Some("steal"))
            .unwrap();
        g.apply(steal).unwrap();
        choose(&mut g, 0);
        let hq = menu(&g)
            .into_iter()
            .find(|a| a.server == Some("hq"))
            .unwrap();
        g.apply(hq).unwrap();
        let replace = menu(&g)
            .into_iter()
            .find(|a| a.site == Some(("hq", true, 0)))
            .unwrap();
        g.apply(replace).unwrap();
        assert_eq!(g.run.as_ref().unwrap().total, 3);
        let options = menu(&g);
        assert_eq!(options.len(), 2);
        assert_eq!(options[0].id, id("hedge_fund").ok());
        assert_eq!((options[1].archives, options[1].id), (Some(1), None));
        g.apply(options[1]).unwrap();
        assert_eq!(g.run.as_ref().unwrap().focused(&g), id("palisade").ok());
    }

    #[test]
    fn send_a_message_waits_for_a_teia_breach_inclusion_before_grid() {
        let mut g = test_game(
            Side::Corp,
            &[
                "ablative_barrier",
                "tranquility_home_grid",
                "send_a_message",
                "palisade",
                "regolith_mining_license",
            ],
            3,
            5,
        );
        g.identities[0] = id("a_teia_ip_recovery").unwrap();
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        pick(&mut g, |a| a.mode == Some("decline"));
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("remote1"));
        pick(&mut g, |a| a.kind == "rez");
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("remote1"));
        pick(&mut g, |a| a.mode == Some("decline"));
        g.serial += 1;
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.clicks[1] = 3;
        g.run = Some(Run {
            server: "remote1",
            roots: vec![0, 1],
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.site == Some(("remote1", false, 0)));
        pick(&mut g, |a| a.access == Some("leave"));
        pick(&mut g, |a| a.access == Some("steal"));
        pick(&mut g, |a| a.site == Some(("remote1", true, 0)));
        pick(&mut g, |a| a.id == id("palisade").ok());
        pick(&mut g, |a| a.server == Some("new"));
        pick(&mut g, |a| a.id == id("regolith_mining_license").ok());
        pick(&mut g, |a| a.mode == Some("decline"));
        assert_eq!((g.phase, g.side), (Phase::AccessChoice, Side::Runner));
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "breach"
        );
        assert!(g.servers.prompt.is_none());
        assert!(
            menu(&g)
                .iter()
                .all(|a| a.id.is_none() && a.answer.is_some())
        );
        for include in [false, true] {
            let mut b = g.clone();
            pick(&mut b, |a| a.answer == Some(include));
            assert_eq!((b.phase, b.side), (Phase::RootChoice, Side::Corp));
            let run = b.run.as_ref().unwrap();
            assert_eq!((run.index, run.total), (2, 2));
            assert!(!b.servers.sites[3].root[1].seen);
            pick(&mut b, |a| a.first_option == Some(true));
            assert_eq!(b.credits[0], g.credits[0] + 2);
            assert!(b.servers.agenda.is_none() && b.servers.rez_offer.is_none());
            if include {
                let run = b.run.as_ref().unwrap();
                assert_eq!((run.index, run.total), (3, 3));
                assert_eq!(run.visible_access(&b), id("regolith_mining_license").ok());
            } else {
                assert!(b.run.is_none());
            }
        }
    }

    #[test]
    fn barrier_grid_draw_refills_hq_after_installing_the_last_unvisited_copy() {
        let mut corp = test_game(Side::Corp, &["tranquility_home_grid"], 3, 5);
        pick(&mut corp, |a| a.server == Some("new"));
        pick(&mut corp, |a| a.kind == "rez");
        let mut g = test_game(Side::Runner, &[], 3, 5);
        g.servers = corp.servers;
        g.servers.sites[0]
            .ice
            .push(unrezzed_ice("ablative_barrier"));
        let agenda = id("send_a_message").unwrap();
        g.deal.corp.hand = vec![id("regolith_mining_license").unwrap()];
        g.deal
            .corp
            .hand
            .insert(g.deal.chance.clone().random(2), agenda);
        g.deal.corp.deck = vec![id("palisade").unwrap()];
        g.run = Some(Run {
            server: "hq",
            central: 2,
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.access == Some("steal"));
        pick(&mut g, |a| a.site == Some(("hq", true, 0)));
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.server == Some("remote1"));
        pick(&mut g, |a| a.mode == Some("decline"));
        assert!(g.deal.corp.hand.is_empty());
        let mut credits = g.clone();
        pick(&mut credits, |a| a.first_option == Some(true));
        assert!(credits.run.is_none());
        pick(&mut g, |a| a.first_option == Some(false));
        let run = g.run.as_ref().unwrap();
        assert_eq!((run.index, run.total), (2, 2));
        assert_eq!(run.visible_access(&g), id("palisade").ok());
    }

    #[test]
    fn wave_search_after_prior_access_restarts_at_the_shuffled_top_of_rd() {
        let mut g = rd(&["hedge_fund", "send_a_message", "palisade"]);
        let ice = id("palisade").unwrap();
        g.servers.sites[1].ice.push(unrezzed_ice("wave"));
        pick(&mut g, |a| a.access == Some("leave"));
        pick(&mut g, |a| a.access == Some("steal"));
        choose(&mut g, 0);
        let mut declined = g.clone();
        pick(&mut declined, |a| a.answer == Some(false));
        assert_eq!(declined.run.as_ref().unwrap().focused(&declined), Some(ice));
        pick(&mut g, |a| a.answer == Some(true));
        pick(&mut g, |a| a.id == Some(ice));
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.index, r.total), (3, 3));
        assert_eq!(r.focused(&g), id("hedge_fund").ok());
        assert_eq!(g.deal.corp.hand.last(), Some(&ice));
        pick(&mut g, |a| a.access == Some("leave"));
        assert!(g.run.is_none());
    }

    #[test]
    fn send_a_message_keeps_wave_search_inside_the_breach_until_finished() {
        let mut g = rd(&["send_a_message"]);
        let ice = id("palisade").unwrap();
        g.servers.sites[1].ice.push(unrezzed_ice("wave"));
        g.deal
            .corp
            .deck
            .extend([ice, id("hedge_fund").unwrap(), id("hedge_fund").unwrap()]);
        choose(&mut g, 0);
        choose(&mut g, 0);
        crate::servers::roots::rez::assert_message_prompt(&g);
        assert!(g.run.as_ref().unwrap().visible_access(&g).is_none());
        let mut declined = g.clone();
        choose(&mut declined, 1);
        assert_eq!(declined.phase, Phase::Response);
        assert_eq!(declined.deal.corp.deck, g.deal.corp.deck);
        let mut empty = g.clone();
        empty.deal.corp.deck.remove(0);
        empty.samples = Some(vec![]);
        choose(&mut empty, 0);
        assert_eq!(empty.phase, Phase::Response);
        assert_eq!(empty.samples.unwrap(), [2]);
        choose(&mut g, 0);
        crate::servers::roots::rez::assert_message_prompt(&g);
        let options = menu(&g);
        assert_eq!(options.len(), 2);
        assert_eq!(options[0].id, Some(ice));
        for a in options {
            let mut branch = g.clone();
            branch.samples = Some(vec![]);
            branch.apply(a).unwrap();
            assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Runner));
            assert!(branch.run.is_none() && branch.servers.agenda.is_none());
            assert_eq!(
                branch.deal.corp.hand.len(),
                g.deal.corp.hand.len() + usize::from(a.id.is_some())
            );
            assert_eq!(
                branch.samples.unwrap(),
                if a.id.is_some() { vec![2] } else { vec![3, 2] }
            );
        }
    }

    #[test]
    fn send_a_message_ping_waits_for_the_runner_then_the_corp_before_resuming_access() {
        let mut g = rd(&["send_a_message", "hedge_fund"]);
        g.identities = [
            id("nbn_reality_plus").unwrap(),
            id("sebastiao_souza_pessoa_activist_organizer").unwrap(),
        ];
        let connection = id("dr_nuka_vrolyck").unwrap();
        g.deal.runner.hand = vec![connection];
        g.servers.sites[1].ice.push(unrezzed_ice("ping"));
        choose(&mut g, 0);
        choose(&mut g, 0);
        assert_eq!(
            (g.tags, g.side, g.phase),
            (1, Side::Runner, Phase::RigChoice)
        );
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "breach"
        );
        assert!(g.servers.rez_offer.is_none());
        let options = menu(&g);
        assert_eq!(options.len(), 2);
        for action in options {
            let mut b = g.clone();
            b.apply(action).unwrap();
            assert_eq!(
                b.rig.pieces.len(),
                usize::from(action.id == Some(connection))
            );
            assert_eq!((b.side, b.phase), (Side::Corp, Phase::Identity));
            let run = b.run.as_ref().unwrap();
            assert_eq!(crate::tensor::run_phase(&b, run), "breach");
            assert!(run.visible_access(&b).is_none());
            let gain = menu(&b)
                .into_iter()
                .find(|a| a.mode == Some("gain"))
                .unwrap();
            b.apply(gain).unwrap();
            assert_eq!(b.credits[0], g.credits[0] + 2);
            assert_eq!((b.side, b.phase), (Side::Runner, Phase::Access));
            assert_eq!(b.run.as_ref().unwrap().focused(&b), id("hedge_fund").ok());
            assert!(b.servers.agenda.is_none() && !crate::reactions::resolving(&b, "rez"));
        }
    }

    #[test]
    fn send_a_message_resumes_the_breach_after_either_reality_plus_reward() {
        let mut g = rd(&["send_a_message"]);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        g.deal.corp.deck.extend([id("hedge_fund").unwrap(); 3]);
        g.servers.sites[1].ice.push(unrezzed_ice("ping"));
        choose(&mut g, 0);
        choose(&mut g, 0);
        assert_eq!((g.tags, g.phase), (1, Phase::Identity));
        assert_eq!(crate::identity::run_phase(&g), "breach");
        assert!(g.servers.rez_offer.is_none());
        // R&D access is still private even while the rez trigger is pending.
        assert!(g.run.as_ref().unwrap().visible_access(&g).is_none());
        for a in menu(&g) {
            let mut b = g.clone();
            b.apply(a).unwrap();
            assert_eq!(b.phase, Phase::Response);
            assert_eq!(b.side, Side::Runner);
            assert!(b.run.is_none() && b.servers.agenda.is_none());
            assert_eq!(
                b.credits[0] - g.credits[0],
                if a.mode == Some("gain") { 2 } else { 0 }
            );
            assert_eq!(
                b.deal.corp.hand.len() - g.deal.corp.hand.len(),
                if a.mode == Some("draw") { 2 } else { 0 }
            );
        }
    }

    #[test]
    fn poetri_install_can_supply_the_only_target_for_send_a_message() {
        let mut g = rd(&["send_a_message"]);
        g.identities[0] = id("poetri_luxury_brands_all_the_rage").unwrap();
        g.deal.corp.hand = vec![id("maskirovka").unwrap()];
        choose(&mut g, 0);
        assert_eq!(menu(&g)[0].runner_score, Some(0));
        assert_eq!(menu(&g)[1].id, Some(g.identities[0]));
        for first in [0, 1] {
            let mut b = g.clone();
            choose(&mut b, first);
            choose(&mut b, 0);
            let site = menu(&b)
                .into_iter()
                .find(|a| a.server == Some("hq"))
                .unwrap();
            b.apply(site).unwrap();
            if first == 1 {
                assert_eq!(menu(&b)[0].site, Some(("hq", true, 0)));
                choose(&mut b, 0);
            }
            assert_eq!(b.servers.sites[0].ice[0].rezzed, first == 1);
            assert_eq!(b.phase, Phase::Response);
        }
    }

    #[test]
    fn poetri_install_holds_breach_through_shelter_and_steelskin() {
        let mut g = test_game(Side::Runner, &[], 3, 5);
        g.identities[0] = id("poetri_luxury_brands_all_the_rage").unwrap();
        g.deal.corp.hand = vec![id("nightmare_archive").unwrap()];
        crate::rig::place(&mut g, id("lago_paranoa_shelter").unwrap(), 0, None).unwrap();
        let steel = id("steelskin_scarring").unwrap();
        let gamble = id("sure_gamble").unwrap();
        g.deal.runner.deck = vec![steel, gamble, gamble, gamble];
        begin(&mut g, &["salvo_testing", "palisade"]);
        pick(&mut g, |a| a.access == Some("steal"));
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.server == Some("new"));
        let timing = |g: &Game| crate::tensor::run_phase(g, g.run.as_ref().unwrap());
        assert_eq!(timing(&g), "breach");
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.discard[1], [steel]);
        assert_eq!(timing(&g), "breach");
        for take in [false, true] {
            let mut b = g.clone();
            pick(&mut b, |a| a.answer == Some(take));
            assert_eq!(b.deal.runner.hand, vec![gamble; if take { 3 } else { 1 }]);
            assert_eq!((b.phase, b.side), (Phase::Access, Side::Runner));
            assert_eq!(
                b.run.as_ref().unwrap().visible_access(&b),
                Some(id("palisade").unwrap())
            );
        }
    }

    fn poetri_grid(mut g: Game) -> Game {
        let mut corp = test_game(Side::Corp, &["tranquility_home_grid"], 3, 10);
        let new = menu(&corp)
            .into_iter()
            .find(|a| a.server == Some("new"))
            .unwrap();
        corp.apply(new).unwrap();
        corp.servers.sites[3].root[0].rezzed = true;
        g.servers = corp.servers;
        g.identities[0] = id("poetri_luxury_brands_all_the_rage").unwrap();
        if g.run.as_ref().unwrap().access_server() == "rd" {
            g.deal.corp.hand = vec![id("mercia_b4ll4rd").unwrap()];
        }
        let steal = menu(&g)
            .into_iter()
            .find(|a| a.access == Some("steal"))
            .unwrap();
        g.apply(steal).unwrap();
        let target = menu(&g).into_iter().find(|a| a.hand == Some(0)).unwrap();
        g.apply(target).unwrap();
        let site = menu(&g)
            .into_iter()
            .find(|a| a.server == Some("remote1"))
            .unwrap();
        g.apply(site).unwrap();
        assert_eq!(g.phase, Phase::Replace);
        g
    }

    #[test]
    fn poetri_waits_for_a_retained_tranquility_before_resuming_the_steal() {
        let mut g = poetri_grid(rd(&["ontological_dependence", "hedge_fund"]));
        let mut trash = g.clone();
        let remove = menu(&trash)
            .into_iter()
            .find(|a| a.kind == "select")
            .unwrap();
        trash.apply(remove).unwrap();
        assert_eq!((trash.phase, trash.side), (Phase::Access, Side::Runner));
        let keep = menu(&g)
            .into_iter()
            .find(|a| a.mode == Some("decline"))
            .unwrap();
        g.apply(keep).unwrap();
        assert_eq!((g.phase, g.side), (Phase::RootChoice, Side::Corp));
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "breach"
        );
        let mut draw = g.clone();
        let take = menu(&draw)
            .into_iter()
            .find(|a| a.first_option == Some(false))
            .unwrap();
        draw.apply(take).unwrap();
        assert!(draw.run.is_none());
        assert_eq!(draw.winner, None);
        assert_eq!(draw.deal.corp.hand, [id("hedge_fund").unwrap()]);
        let credits = menu(&g)
            .into_iter()
            .find(|a| a.first_option == Some(true))
            .unwrap();
        g.apply(credits).unwrap();
        assert_eq!((g.phase, g.side), (Phase::Access, Side::Runner));
        assert_eq!(g.credits[0], trash.credits[0] + 2);
        assert_eq!(g.servers.sites[3].root.len(), 2);
        assert_eq!(
            g.run.as_ref().unwrap().visible_access(&g),
            Some(id("hedge_fund").unwrap())
        );
    }

    #[test]
    fn poetri_grid_draw_rebases_unvisited_rd_and_fills_a_deferred_hq_access() {
        let rd = rd(&["hedge_fund", "ontological_dependence", "palisade"]);
        let mut hq = test_game(Side::Runner, &[], 3, 5);
        hq.run = Some(Run {
            server: "hq",
            central: 3,
            ..Run::default()
        });
        // Leave the installable card in HQ, then steal the agenda. The
        // third access becomes available only when the Grid draws a card.
        let first = hq.deal.chance.clone().random(2);
        hq.deal.corp.hand = vec![id("ontological_dependence").unwrap(); 2];
        hq.deal.corp.hand[first] = id("mercia_b4ll4rd").unwrap();
        hq.deal.corp.deck = vec![id("palisade").unwrap()];
        begin_access(&mut hq).unwrap();
        for mut branch in [rd, hq] {
            let leave = menu(&branch)
                .into_iter()
                .find(|a| a.access == Some("leave"))
                .unwrap();
            branch.apply(leave).unwrap();
            let mut branch = poetri_grid(branch);
            let keep = menu(&branch)
                .into_iter()
                .find(|a| a.mode == Some("decline"))
                .unwrap();
            branch.apply(keep).unwrap();
            let draw = menu(&branch)
                .into_iter()
                .find(|a| a.first_option == Some(false))
                .unwrap();
            branch.apply(draw).unwrap();
            let r = branch.run.as_ref().unwrap();
            assert_eq!((branch.phase, branch.side), (Phase::Access, Side::Runner));
            assert_eq!((r.index, r.total), (3, 3));
            assert_eq!(r.visible_access(&branch), Some(id("palisade").unwrap()));
        }
    }

    #[test]
    fn poetri_inclusion_precedes_tranquility_and_preserves_the_current_total() {
        let mut g = test_game(
            Side::Corp,
            &[
                "tranquility_home_grid",
                "melies_city_luxury_line",
                "spin_doctor",
            ],
            3,
            10,
        );
        g.identities[0] = id("poetri_luxury_brands_all_the_rage").unwrap();
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        pick(&mut g, |a| a.kind == "rez");
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("remote1"));
        pick(&mut g, |a| a.mode == Some("decline"));
        g.serial += 1;
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.clicks[1] = 3;
        g.run = Some(Run {
            server: "remote1",
            roots: vec![0, 1],
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.site == Some(("remote1", false, 0)));
        pick(&mut g, |a| a.access == Some("leave"));
        pick(&mut g, |a| a.access == Some("steal"));
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.server == Some("remote1"));
        pick(&mut g, |a| a.mode == Some("decline"));
        assert_eq!((g.phase, g.side), (Phase::AccessChoice, Side::Runner));
        assert!(g.servers.prompt.is_none());
        assert!(
            menu(&g)
                .iter()
                .all(|a| a.id.is_none() && a.answer.is_some())
        );
        for include in [false, true] {
            let mut b = g.clone();
            pick(&mut b, |a| a.answer == Some(include));
            assert_eq!((b.phase, b.side), (Phase::RootChoice, Side::Corp));
            let r = b.run.as_ref().unwrap();
            assert_eq!((r.index, r.total), (2, 2));
            assert_eq!(r.visible_access(&b), id("melies_city_luxury_line").ok());
            assert!(!b.servers.sites[3].root[1].seen);
            pick(&mut b, |a| a.first_option == Some(true));
            assert_eq!(b.credits[0], g.credits[0] + 2);
            if include {
                let r = b.run.as_ref().unwrap();
                assert_eq!((r.index, r.total), (3, 3));
                assert_eq!(r.visible_access(&b), id("spin_doctor").ok());
            } else {
                assert!(b.run.is_none());
                assert!(!b.servers.sites[3].root[1].seen);
            }
        }
    }

    #[test]
    fn poetri_can_offer_a_new_root_without_disclosing_it_before_inclusion() {
        let mut g = rd(&["ontological_dependence"]);
        g.identities[0] = id("poetri_luxury_brands_all_the_rage").unwrap();
        let upgrade = id("manegarm_skunkworks").unwrap();
        g.deal.corp.hand = vec![upgrade];
        let steal = menu(&g)
            .into_iter()
            .find(|a| a.access == Some("steal"))
            .unwrap();
        g.apply(steal).unwrap();
        let target = menu(&g).into_iter().find(|a| a.hand == Some(0)).unwrap();
        g.apply(target).unwrap();
        let site = menu(&g)
            .into_iter()
            .find(|a| a.server == Some("rd"))
            .unwrap();
        g.apply(site).unwrap();
        assert_eq!((g.phase, g.side), (Phase::AccessChoice, Side::Runner));
        let options = menu(&g);
        assert_eq!(options.len(), 2);
        assert!(options.iter().all(|a| a.id.is_none() && a.answer.is_some()));
        assert!(!g.servers.get(("rd", false, 0)).unwrap().seen);
        for a in options {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            if a.answer == Some(true) {
                let r = branch.run.as_ref().unwrap();
                assert_eq!(r.visible_access(&branch), Some(upgrade));
                assert_eq!((r.index, r.total), (2, 2));
            } else {
                assert!(branch.run.is_none());
                assert!(!branch.servers.get(("rd", false, 0)).unwrap().seen);
            }
        }
    }

    #[test]
    fn trendsetting_grants_one_future_click_unless_the_runner_can_and_does_deny_it() {
        for deny in [None, Some(true), Some(false)] {
            let mut g = test_game(Side::Corp, &["nico_campaign"], 3, 10);
            let play = menu(&g)
                .into_iter()
                .find(|a| a.kind == "play" && a.server == Some("new"))
                .unwrap();
            g.apply(play).unwrap();
            g.active = Side::Runner;
            g.side = Side::Runner;
            g.credits[1] = 10;
            g.clicks[1] = u8::from(deny.is_some());
            g.scored[0].push(id("aggressive_trendsetting").unwrap());
            g.run = Some(Run {
                server: "remote1",
                roots: vec![0],
                ..Run::default()
            });
            begin_access(&mut g).unwrap();
            let trash = menu(&g)
                .into_iter()
                .find(|a| a.access == Some("trash"))
                .unwrap();
            g.apply(trash).unwrap();
            if deny.is_some() {
                assert_eq!((g.phase, g.side), (Phase::AccessChoice, Side::Runner));
                assert_eq!(
                    g.run.as_ref().unwrap().visible_access(&g),
                    id("nico_campaign").ok()
                );
                let a = menu(&g).into_iter().find(|a| a.answer == deny).unwrap();
                g.apply(a).unwrap();
            }
            assert!(g.run.is_none());
            assert_eq!(g.clicks[1], u8::from(deny == Some(false)));
            assert_eq!(g.delayed.next_clicks, i8::from(deny != Some(true)));
            assert_eq!(g.servers.installed_trash, Some(g.serial));
            assert_eq!(g.delayed.next_clicks, i8::from(deny != Some(true)));
        }
    }

    #[test]
    fn vaporframe_trash_restricts_root_but_not_ice_and_resumes_after_the_free_install() {
        let mut g = test_game(Side::Corp, &["vaporframe_fabricator"], 3, 0);
        let play = menu(&g)
            .into_iter()
            .find(|a| a.kind == "play" && a.server == Some("new"))
            .unwrap();
        g.apply(play).unwrap();
        let server = g.servers.sites.last_mut().unwrap();
        server.root[0].rezzed = true;
        server.ice.push(unrezzed_ice("palisade"));
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.clicks[0] = 0;
        g.credits[1] = 10;
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        g.run = Some(Run {
            server: "remote1",
            roots: vec![0],
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        let trash = menu(&g)
            .into_iter()
            .find(|a| a.access == Some("trash"))
            .unwrap();
        let mut empty = g.clone();
        empty.apply(trash).unwrap();
        assert_eq!((empty.phase, empty.side), (Phase::Response, Side::Runner));

        let asset = id("bass_ch1r180g4").unwrap();
        g.deal.corp.hand.extend([asset, id("palisade").unwrap()]);
        g.apply(trash).unwrap();
        assert_eq!((g.phase, g.side), (Phase::AccessChoice, Side::Corp));
        let offers = menu(&g);
        assert_eq!(offers.len(), 3);
        assert_eq!((offers[0].hand, offers[1].hand), (Some(1), Some(2)));
        assert_eq!(offers[2].mode, Some("decline"));
        let mut decline = g.clone();
        decline.apply(offers[2]).unwrap();
        assert!(decline.run.is_none());
        assert_eq!(decline.deal.corp.hand, g.deal.corp.hand);

        let mut ice = g.clone();
        ice.apply(offers[1]).unwrap();
        assert!(
            menu(&ice)
                .iter()
                .any(|a| { a.server == Some("remote1") && a.credit_cost == Some(0) })
        );
        let destination = menu(&ice)
            .into_iter()
            .find(|a| a.server == Some("remote1"))
            .unwrap();
        ice.apply(destination).unwrap();
        assert_eq!((ice.side, ice.phase), (Side::Corp, Phase::Replace));
        let run = ice.run.as_ref().unwrap();
        assert_eq!(crate::tensor::run_phase(&ice, run), "breach");
        assert_eq!(run.visible_access(&ice), id("vaporframe_fabricator").ok());
        let choices = menu(&ice);
        assert_eq!(choices.len(), 2);
        for action in choices {
            let mut branch = ice.clone();
            branch.apply(action).unwrap();
            assert!(branch.run.is_none());
            assert_eq!((branch.side, branch.phase), (Side::Runner, Phase::Response));
            assert_eq!(
                branch.servers.sites[3].ice.len(),
                1 + usize::from(action.site.is_none())
            );
            assert_eq!(branch.credits[0], 0);
        }
        g.apply(offers[0]).unwrap();
        assert_eq!(
            g.run.as_ref().unwrap().visible_access(&g),
            id("vaporframe_fabricator").ok()
        );
        let destinations = menu(&g);
        assert_eq!(destinations.len(), 1);
        assert_eq!(destinations[0].server, Some("new"));
        // A first root this turn matches the active Runner's Shelter before
        // the trash receipt can finish and release the breach.
        let mut interrupted = g.clone();
        interrupted.serial += 1;
        crate::rig::place(
            &mut interrupted,
            id("lago_paranoa_shelter").unwrap(),
            0,
            None,
        )
        .unwrap();
        interrupted.deal.runner.deck = vec![id("sure_gamble").unwrap(); 2];
        interrupted.apply(destinations[0]).unwrap();
        assert_eq!(
            (interrupted.phase, interrupted.side),
            (Phase::RigChoice, Side::Runner)
        );
        assert_eq!(
            crate::tensor::run_phase(&interrupted, interrupted.run.as_ref().unwrap()),
            "breach"
        );
        assert!(crate::reactions::current(&interrupted, "install"));
        let yes = menu(&interrupted)
            .into_iter()
            .find(|a| a.answer == Some(true))
            .unwrap();
        interrupted.apply(yes).unwrap();
        assert!(interrupted.run.is_none());
        assert_eq!(
            (interrupted.phase, interrupted.side),
            (Phase::Response, Side::Runner)
        );
        g.apply(destinations[0]).unwrap();
        assert_eq!(g.servers.sites.last().unwrap().root[0].id, asset);
        assert_eq!(
            g.deal.corp.hand,
            [id("hedge_fund").unwrap(), id("palisade").unwrap()]
        );
        assert_eq!((g.credits[0], g.clicks[0]), (0, 0));
        assert!(g.run.is_none());
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Runner));
    }

    #[test]
    fn epiphany_power_waits_for_vaporframe_when_the_trashed_card_goes_first() {
        let mut g = test_game(Side::Corp, &["vaporframe_fabricator"], 3, 0);
        g.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
        let play = menu(&g)
            .into_iter()
            .find(|a| a.kind == "play" && a.server == Some("new"))
            .unwrap();
        g.apply(play).unwrap();
        g.servers.sites.last_mut().unwrap().root[0].rezzed = true;
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.clicks[0] = 0;
        g.credits[1] = 10;
        g.run = Some(Run {
            server: "remote1",
            roots: vec![0],
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        let trash = menu(&g)
            .into_iter()
            .find(|a| a.access == Some("trash"))
            .unwrap();
        for offer in [false, true] {
            let mut game = g.clone();
            game.deal.corp.hand = vec![id("hedge_fund").unwrap()];
            let agenda = id("tomorrows_headline").unwrap();
            if offer {
                game.deal.corp.hand.push(agenda);
            }
            game.apply(trash).unwrap();
            assert_eq!(game.identity.power, 0);
            let order = menu(&game);
            assert_eq!(order.len(), 2);
            assert_eq!(order[0].archives, Some(0));
            assert_eq!(order[1].id, Some(game.identities[0]));
            assert!(order.iter().all(|a| a.trigger == Some("trash")));
            for action in order {
                let mut branch = game.clone();
                branch.apply(action).unwrap();
                if offer {
                    let power = u8::from(action.archives.is_none());
                    assert_eq!(branch.identity.power, power);
                    assert_eq!(menu(&branch)[0].hand, Some(1));
                    choose(&mut branch, 0);
                    assert_eq!(branch.identity.power, power);
                    choose(&mut branch, 0);
                    assert_eq!(branch.servers.sites.last().unwrap().root[0].id, agenda);
                }
                assert_eq!(branch.identity.power, 1);
                assert!(branch.run.is_none());
                assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Runner));
            }
        }
    }

    fn hostile_access(asset: &str, server: &'static str) -> (Game, Action) {
        let mut g = test_game(Side::Corp, &["hostile_architecture", asset], 3, 12);
        for _ in 0..2 {
            for kind in ["play", "rez", "continue", "continue"] {
                let a = menu(&g)
                    .into_iter()
                    .find(|a| a.kind == kind && (kind != "play" || a.server == Some("new")))
                    .unwrap();
                g.apply(a).unwrap();
            }
        }
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.credits[1] = 10;
        g.deal.runner.hand = vec![id("steelskin_scarring").unwrap(), id("cleaver").unwrap()];
        g.run = Some(Run {
            server,
            roots: vec![0],
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        let trash = menu(&g)
            .into_iter()
            .find(|a| a.access == Some("trash"))
            .unwrap();
        (g, trash)
    }

    #[test]
    fn three_trash_sources_reorder_after_a_nested_damage_choice() {
        let (mut g, trash) = hostile_access("nanoetching_matrix", "remote2");
        let identity = id("epiphany_analytica_nations_undivided").unwrap();
        let matrix = id("nanoetching_matrix").unwrap();
        let hostile = id("hostile_architecture").unwrap();
        g.identities[0] = identity;
        g.apply(trash).unwrap();
        for first in 0..3 {
            for second in 0..2 {
                let mut b = g.clone();
                let mut pending = vec![matrix, identity, hostile];
                for pick in [Some(first), Some(second), None] {
                    if let Some(index) = pick {
                        assert_eq!(b.side, Side::Corp);
                        let actions = menu(&b);
                        assert!(actions.iter().all(|a| a.trigger == Some("trash")));
                        let ids: Vec<_> = actions.iter().map(|a| a.id.unwrap()).collect();
                        assert_eq!(ids, pending);
                        b.apply(actions[index]).unwrap();
                    }
                    let source = pending.remove(pick.unwrap_or(0));
                    if source == matrix {
                        assert_eq!(menu(&b)[0].answer, Some(true));
                        choose(&mut b, 0);
                    } else if source == hostile {
                        assert_eq!((b.phase, b.side), (Phase::Damage, Side::Runner));
                        assert_eq!(b.run.as_ref().unwrap().visible_access(&b), Some(matrix));
                        assert_eq!(b.identity.power, u8::from(!pending.contains(&identity)));
                        choose(&mut b, 1); // Decline Steelskin Scarring.
                    }
                }
                assert_eq!(b.identity.power, 1);
                assert_eq!(b.credits[0], g.credits[0] + 2);
                assert_eq!(b.discard[1].len(), 2);
                assert!(b.deal.runner.hand.is_empty());
                assert!(b.run.is_none());
            }
        }
    }

    #[test]
    fn hostile_seeing_its_own_trash_can_flatline_before_epiphany_gains_power() {
        let (mut g, trash) = hostile_access("nanoetching_matrix", "remote1");
        g.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
        g.deal.runner.hand.truncate(1);
        g.apply(trash).unwrap();
        let actions = menu(&g);
        assert_eq!(actions.len(), 2);
        assert_eq!(actions[0].id, Some(g.identities[0]));
        assert_eq!(actions[1].id, id("hostile_architecture").ok());
        assert_eq!(actions[1].archives, Some(0));
        for (i, action) in actions.into_iter().enumerate() {
            let mut b = g.clone();
            b.apply(action).unwrap();
            assert_eq!(b.reason, Some("flatline"));
            assert_eq!(b.identity.power, u8::from(i == 0));
        }
    }

    #[test]
    fn vaporframe_replacing_hostile_cancels_only_the_pending_installed_trigger() {
        let (mut g, trash) = hostile_access("vaporframe_fabricator", "remote2");
        g.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
        let asset = id("regolith_mining_license").unwrap();
        g.deal.corp.hand = vec![asset];
        g.apply(trash).unwrap();
        assert_eq!(menu(&g).len(), 3);
        choose(&mut g, 0); // Vaporframe, before either listener.
        assert_eq!(menu(&g)[0].hand, Some(0));
        choose(&mut g, 0);
        let install = menu(&g)
            .into_iter()
            .find(|a| a.server == Some("remote1"))
            .unwrap();
        g.apply(install).unwrap();
        assert!(g.run.is_none());
        assert_eq!(g.servers.sites[3].root[0].id, asset);
        assert_eq!(
            g.discard[0].last().copied(),
            id("hostile_architecture").ok()
        );
        assert_eq!(g.identity.power, 1);
        assert_eq!(g.deal.runner.hand.len(), 2);
    }

    #[test]
    fn hostile_and_nanoetching_finish_the_selected_trigger_before_the_other() {
        let (mut g, trash) = hostile_access("nanoetching_matrix", "remote2");
        g.apply(trash).unwrap();
        let balance = g.credits[0];
        let matrix = id("nanoetching_matrix").unwrap();
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        assert_eq!((order[0].id, order[0].archives), (Some(matrix), Some(0)));
        assert_eq!(order[1].site, Some(("remote1", false, 0)));
        assert!(order.iter().all(|a| a.trigger == Some("trash")));
        assert_eq!(g.discard[0], [matrix]);
        for damage_first in [false, true] {
            for take in [false, true] {
                let mut b = g.clone();
                choose(&mut b, usize::from(damage_first));
                if !damage_first {
                    assert_eq!(b.deal.runner.hand.len(), 2);
                    choose(&mut b, usize::from(!take));
                }
                assert_eq!((b.phase, b.side), (Phase::Damage, Side::Runner));
                assert_eq!(b.run.as_ref().unwrap().visible_access(&b), Some(matrix));
                assert_eq!(b.credits[0], balance + 2 * i16::from(take && !damage_first));
                assert!(b.deal.runner.hand.is_empty());
                choose(&mut b, 0); // Steelskin Scarring interrupts the Corp's queue.
                if damage_first {
                    assert_eq!((b.phase, b.side), (Phase::AccessChoice, Side::Corp));
                    assert_eq!(b.run.as_ref().unwrap().visible_access(&b), Some(matrix));
                    choose(&mut b, usize::from(!take));
                }
                assert_eq!(b.credits[0], balance + 2 * i16::from(take));
                assert_eq!(b.deal.runner.hand.len(), 2);
                assert_eq!(b.discard[1].len(), 2);
                assert!(b.run.is_none());
                assert_eq!((b.phase, b.side), (Phase::Response, Side::Runner));
            }
            // A lethal first trigger ends the game before the payout offer.
            let mut b = g.clone();
            b.deal.runner.hand.truncate(1);
            choose(&mut b, usize::from(damage_first));
            if !damage_first {
                choose(&mut b, 0);
            }
            assert_eq!(b.reason, Some("flatline"));
            assert_eq!(b.credits[0], balance + 2 * i16::from(!damage_first));
        }
    }

    #[test]
    fn rezzed_assets_offer_rewards_from_archives_before_access_resumes() {
        for name in ["calvin_b4l3y", "nanoetching_matrix"] {
            let mut g = test_game(Side::Corp, &[name], 3, 10);
            let play = menu(&g)
                .into_iter()
                .find(|a| a.kind == "play" && a.server == Some("new"))
                .unwrap();
            g.apply(play).unwrap();
            g.active = Side::Runner;
            g.side = Side::Runner;
            g.credits[1] = 10;
            for rezzed in [true, false] {
                let mut branch = g.clone();
                branch.servers.sites.last_mut().unwrap().root[0].rezzed = rezzed;
                branch.run = Some(Run {
                    server: "remote1",
                    roots: vec![0],
                    ..Run::default()
                });
                begin_access(&mut branch).unwrap();
                let trash = menu(&branch)
                    .into_iter()
                    .find(|a| a.access == Some("trash"))
                    .unwrap();
                branch.apply(trash).unwrap();
                assert_eq!(branch.discard[0], vec![id(name).unwrap()]);
                if rezzed {
                    assert_eq!(
                        (branch.phase, branch.side),
                        (Phase::AccessChoice, Side::Corp)
                    );
                    assert_eq!(
                        branch.run.as_ref().unwrap().visible_access(&branch),
                        id(name).ok()
                    );
                    choose(&mut branch, 0);
                    assert_eq!(
                        branch.credits[0],
                        if name == "nanoetching_matrix" { 12 } else { 10 }
                    );
                    assert_eq!(
                        branch.deal.corp.hand.len(),
                        if name == "calvin_b4l3y" { 2 } else { 0 }
                    );
                }
                assert!(branch.run.is_none());
                assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Runner));
            }
        }
    }

    #[test]
    fn reality_plus_draw_resumes_behold_without_exposing_the_new_hq_cards() {
        let mut g = test_game(Side::Runner, &["sure_gamble"], 2, 5);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        let asset = id("behold").unwrap();
        g.deal.corp.hand = vec![asset];
        g.credits[0] = 4;
        g.run = Some(Run {
            server: "hq",
            central: 1,
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        choose(&mut g, 0);
        assert_eq!((g.phase, g.side, g.tags), (Phase::Identity, Side::Corp, 2));
        assert_eq!(g.credits[0], 0);
        let reward = menu(&g)
            .into_iter()
            .find(|a| a.mode == Some("draw"))
            .unwrap();
        g.apply(reward).unwrap();
        assert_eq!((g.phase, g.side), (Phase::Access, Side::Runner));
        assert_eq!(
            g.visible_hand(Side::Corp).collect::<Vec<_>>(),
            [Some(asset), None, None]
        );
        assert_eq!(g.run.as_ref().unwrap().focused(&g), Some(asset));
        choose(&mut g, 0);
        assert!(g.run.is_none());
    }

    #[test]
    fn pantograph_installs_before_stolen_agenda_damage_without_an_extra_click() {
        let mut g = test_game(
            Side::Runner,
            &[
                "pantograph",
                "stoneship_chart_room",
                "sure_gamble",
                "overclock",
            ],
            3,
            5,
        );
        let install = menu(&g).into_iter().find(|a| a.hand == Some(0)).unwrap();
        g.apply(install).unwrap();
        let balance = g.credits[1];
        begin(&mut g, &["fujii_asset_retrieval"]);
        choose(&mut g, 0);
        assert_eq!((g.phase, g.side), (Phase::Agenda, Side::Runner));
        assert_eq!(g.credits[1], balance + 1);
        assert_eq!(g.hand(Side::Runner).len(), 3);
        assert_eq!(menu(&g)[0].id, Some(id("stoneship_chart_room").unwrap()));
        choose(&mut g, 0);
        assert_eq!(g.rig.pieces.len(), 2);
        assert_eq!(g.clicks[1], 2);
        assert_eq!(g.hand(Side::Runner).len(), 0);
        assert!(g.run.is_none());
        assert_eq!(g.winner, None);
    }

    #[test]
    fn pinhole_discloses_only_the_selected_face_and_never_steals() {
        let mut g = test_game(
            Side::Corp,
            &["offworld_office", "regolith_mining_license"],
            3,
            8,
        );
        for _ in 0..2 {
            g.phase = Phase::Action;
            let a = menu(&g)
                .into_iter()
                .find(|a| a.hand == Some(0) && a.server == Some("new"))
                .unwrap();
            g.apply(a).unwrap();
        }
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.resolving = Some(id("pinhole_threading").unwrap());
        g.run = Some(Run {
            server: "archives",
            ..Default::default()
        });
        crate::run::breach(&mut g).unwrap();
        let targets = menu(&g);
        assert_eq!(targets.len(), 2);
        assert!(targets.iter().all(|a| a.id.is_none()));
        g.apply(targets[0]).unwrap();
        let r = g.run.as_ref().unwrap();
        assert_eq!(
            (r.server, r.access_server(), r.index, r.total),
            ("archives", "remote1", 1, 0)
        );
        assert_eq!(r.visible_access(&g), Some(id("offworld_office").unwrap()));
        assert!(!g.servers.get(("remote2", false, 0)).unwrap().seen);
        let choices = menu(&g);
        assert_eq!(choices.len(), 1);
        assert_eq!(choices[0].access, Some("leave"));
        g.apply(choices[0]).unwrap();
        assert!(g.run.is_none());
        assert_eq!(g.points[1], 0);
        assert!(g.servers.get(("remote1", false, 0)).unwrap().seen);
    }

    #[test]
    fn lethal_nightmare_removes_the_card_but_preempts_remote_cleanup() {
        let mut g = test_game(Side::Corp, &["nightmare_archive"], 3, 8);
        let install = menu(&g)
            .into_iter()
            .find(|a| a.server == Some("new"))
            .unwrap();
        g.apply(install).unwrap();
        g.deal.runner.hand.clear();
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.run = Some(Run {
            server: "remote1",
            ..Default::default()
        });
        crate::run::breach(&mut g).unwrap();
        assert_eq!(g.phase, Phase::AccessChoice);
        choose(&mut g, 1);
        assert_eq!((g.winner, g.reason), (Some(Side::Corp), Some("flatline")));
        assert_eq!(g.servers.removed, [id("nightmare_archive").unwrap()]);
        assert!(
            g.servers
                .iter()
                .any(|s| s.id == "remote1" && s.root.is_empty())
        );
    }

    #[test]
    fn nightmare_archive_moves_once_and_resumes_the_same_rd_breach() {
        for damage in [false, true] {
            let mut g = rd(&["nightmare_archive", "let_them_dream"]);
            assert_eq!(g.phase, Phase::AccessChoice);
            choose(&mut g, usize::from(damage));
            assert_eq!(g.core, u8::from(damage));
            assert_eq!(g.points[1], if damage { 0 } else { -1 });
            assert_eq!(g.scored[1].len(), usize::from(!damage));
            assert_eq!(g.servers.removed.len(), usize::from(damage));
            assert!(!g.rig.stole && !g.rig.trashed);
            let r = g.run.as_ref().unwrap();
            assert_eq!(
                (r.index, r.total, r.focused(&g)),
                (2, 2, Some(id("let_them_dream").unwrap()))
            );
            choose(&mut g, 0);
            assert!(g.run.is_none());
            assert_eq!(g.points[1], i16::from(damage));
        }
    }

    #[test]
    fn gamenet_rewards_esca_loss_but_not_the_runners_own_trash_payment() {
        let mut g = test_game(Side::Runner, &[], 3, 10);
        g.identities[0] = id("gamenet_where_dreams_are_real").unwrap();
        g.credits[0] = 5;
        begin(&mut g, &["esca"]);
        assert_eq!(g.credits, [6, 9]);
        let trash = menu(&g)
            .into_iter()
            .find(|a| a.access == Some("trash"))
            .unwrap();
        let cost = trash.credit_cost.unwrap();
        assert!(cost > 0);
        g.apply(trash).unwrap();
        assert_eq!(g.credits, [6, 9 - cost]);
    }

    #[test]
    fn cordon_adds_to_the_printed_steal_cost_but_leaves_decline_free() {
        let mut g = rd(&["bellona"]);
        g.identities[0] = id("gamenet_where_dreams_are_real").unwrap();
        let corp = g.credits[0];
        g.delayed.lockdown = Some(id("napd_cordon").unwrap());
        g.credits[1] = 8;
        assert_eq!(menu(&g).len(), 1);
        assert_eq!(menu(&g)[0].access, Some("leave"));
        g.credits[1] = 9;
        assert_eq!(menu(&g)[0].credit_cost, Some(9));
        let mut leave = g.clone();
        choose(&mut leave, 1);
        assert_eq!(leave.credits, [corp, 9]);
        assert!(leave.scored[1].is_empty());
        choose(&mut g, 0);
        assert_eq!(g.credits, [corp + 1, 0]);
        assert_eq!(g.scored[1], [id("bellona").unwrap()]);
    }

    #[test]
    fn publicity_allocation_for_a_steal_has_an_access_but_no_target() {
        let mut g = rd(&["bellona"]);
        let r = g.run.as_mut().unwrap();
        r.publicity = 1;
        r.credits = 1;
        choose(&mut g, 0);
        assert_eq!(g.phase, Phase::Funding);
        assert_eq!(
            g.run.as_ref().unwrap().visible_access(&g),
            id("bellona").ok()
        );
        assert!(
            crate::verify::access_payment_focus(&g, serde_json::json!({"id":"bellona"})).is_null()
        );
        let pay = menu(&g)
            .into_iter()
            .find(|a| a.contribution == Some(1))
            .unwrap();
        g.apply(pay).unwrap();
        assert_eq!((g.credits[1], g.points[1]), (1, 3));
    }

    #[test]
    fn whistleblower_steals_automatically_only_on_first_matching_access() {
        let target = id("melies_city_luxury_line").unwrap();
        let mut g = test_game(Side::Runner, &[], 1, 0);
        g.deal.corp.deck = vec![target, target];
        g.run = Some(Run {
            server: "rd",
            central: 2,
            free_agendas: vec![target, target],
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        assert_eq!((g.points[1], g.clicks[1]), (3, 1));
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.index, r.total), (2, 2));
        assert!(r.free_agendas.is_empty());
        assert_eq!(
            menu(&g).iter().map(|a| a.access).collect::<Vec<_>>(),
            [Some("steal"), Some("leave")]
        );
        choose(&mut g, 0);
        assert_eq!((g.points[1], g.clicks[1]), (6, 0));
    }

    #[test]
    fn whistleblower_consumes_only_the_protected_title_when_stealing_is_blocked() {
        let target = id("melies_city_luxury_line").unwrap();
        let other = id("bellona").unwrap();
        let mut g = test_game(Side::Runner, &[], 1, 0);
        g.deal.corp.deck = vec![target, other];
        g.run = Some(Run {
            server: "rd",
            central: 2,
            free_agendas: vec![target, other],
            protected: vec![target],
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        assert_eq!(g.run.as_ref().unwrap().free_agendas, [other]);
        assert_eq!(menu(&g).len(), 1);
        assert_eq!(menu(&g)[0].access, Some("leave"));
        choose(&mut g, 0);
        assert_eq!(g.scored[1], [other]);
        assert_eq!(g.credits[1], 0);
    }

    #[test]
    fn steal_costs_are_optional_and_paid_before_the_transfer() {
        let mut g = rd(&["bellona"]);
        assert_eq!(menu(&g)[0].credit_cost, Some(5));
        let mut leave = g.clone();
        choose(&mut leave, 1);
        assert_eq!((leave.credits[1], leave.points[1]), (5, 0));
        g.credits[1] = 4;
        assert_eq!(menu(&g).len(), 1);
        assert_eq!(menu(&g)[0].access, Some("leave"));
        g.resolving = Some(id("overclock").unwrap());
        g.run.as_mut().unwrap().credits = 3;
        choose(&mut g, 0);
        assert_eq!((g.phase, g.points[1]), (Phase::Funding, 0));
        let payment = menu(&g)
            .into_iter()
            .find(|a| a.contribution == Some(2))
            .unwrap();
        g.apply(payment).unwrap();
        assert_eq!((g.credits[1], g.points[1]), (1, 3));

        let mut g = rd(&["melies_city_luxury_line"]);
        choose(&mut g, 0);
        assert_eq!((g.clicks[1], g.points[1]), (2, 3));
        let g = rd(&["sds_drone_deployment"]);
        assert_eq!(menu(&g)[0].access, Some("leave"));
        let mut g = test_game(Side::Runner, &["cleaver"], 4, 5);
        let play = menu(&g).into_iter().find(|a| a.kind == "play").unwrap();
        g.apply(play).unwrap();
        begin(&mut g, &["sds_drone_deployment"]);
        choose(&mut g, 0);
        assert_eq!((g.phase, g.points[1]), (Phase::AccessChoice, 0));
        assert_eq!(menu(&g)[0].purpose, Some("trash"));
        choose(&mut g, 0);
        assert_eq!(g.discard[1], [id("cleaver").unwrap()]);
        assert_eq!(g.points[1], 3);
    }

    #[test]
    fn corp_sees_revealed_traps_but_not_a_private_rd_access() {
        let mut g = rd(&["byte", "offworld_office"]);
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::AccessChoice));
        assert_eq!(
            g.run.as_ref().unwrap().visible_access(&g),
            Some(id("byte").unwrap())
        );
        choose(&mut g, 0);
        assert_eq!(
            (g.side, g.phase, g.tags, g.deal.runner.hand.len()),
            (Side::Runner, Phase::Access, 1, 1)
        );
        assert_eq!(g.credits[0], 1);
        choose(&mut g, 0);
        let r = g.run.as_ref().unwrap();
        assert_eq!(r.visible_access(&g), Some(id("offworld_office").unwrap()));
        g.side = Side::Corp;
        assert_eq!(r.visible_access(&g), None);
    }

    #[test]
    fn first_trash_rewards_precede_the_separate_access_trash_order() {
        let mut g = test_game(
            Side::Runner,
            &["solidarity_badge", "demolisher", "audrey_v2"],
            4,
            20,
        );
        g.identities[1] = id("rene_loup_arcemont_party_animal").unwrap();
        for _ in 0..3 {
            let play = menu(&g).into_iter().find(|a| a.kind == "play").unwrap();
            g.apply(play).unwrap();
            for _ in 0..2 {
                let pass = menu(&g).into_iter().find(|a| a.kind == "continue").unwrap();
                g.apply(pass).unwrap();
            }
        }
        begin(&mut g, &["nico_campaign", "nico_campaign", "hedge_fund"]);
        let trash = menu(&g)
            .into_iter()
            .find(|a| a.access == Some("trash"))
            .unwrap();
        let fee = trash.credit_cost.unwrap();
        let balance = g.credits[1] - fee;
        g.apply(trash).unwrap();
        assert_eq!(g.credits[1], balance);
        assert_eq!(g.rig.pieces[0].power, None);
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        for (i, a) in order.into_iter().enumerate() {
            assert_eq!((a.rig, a.trigger), (Some(i), Some("trash")));
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!(branch.credits[1], balance + 1);
            assert_eq!(branch.rig.pieces[0].power, Some(1));
            assert_eq!(branch.rig.pieces[2].virus, None);
            assert!(branch.deal.runner.hand.is_empty());
            let access = menu(&branch);
            assert_eq!(access.len(), 2);
            assert!(access.iter().all(|a| a.trigger == Some("accessTrash")));
            branch.apply(access[0]).unwrap();
            assert_eq!(branch.phase, Phase::Access);
            branch.apply(trash).unwrap();
            assert_eq!(branch.phase, Phase::Access);
            assert_eq!(branch.credits[1], balance + 2 - fee);
            assert_eq!(branch.rig.pieces[0].power, Some(1));
            assert_eq!(branch.rig.pieces[2].virus, Some(2));
        }
    }

    #[test]
    fn direct_access_consumes_loups_first_access_trash_without_a_reward() {
        let mut g = test_game(Side::Runner, &[], 4, 12);
        g.identities[1] = id("rene_loup_arcemont_party_animal").unwrap();
        g.resolving = id("direct_access").ok();
        begin(&mut g, &["nico_campaign", "nico_campaign", "hedge_fund"]);
        let trash = menu(&g)
            .into_iter()
            .find(|a| a.access == Some("trash"))
            .unwrap();
        g.apply(trash).unwrap();
        assert!(g.deal.runner.hand.is_empty());
        assert!(g.identity.runner_used_this_turn(g.serial));
        // Text returns before the next access trash this turn.
        g.resolving = None;
        g.apply(trash).unwrap();
        assert!(g.deal.runner.hand.is_empty());
        assert_eq!(g.credits[1], 12 - 2 * trash.credit_cost.unwrap());
    }

    #[test]
    fn trash_in_an_encounter_does_not_consume_loup_or_charge_audrey() {
        let mut g = test_game(Side::Runner, &["audrey_v2"], 4, 12);
        g.identities[1] = id("rene_loup_arcemont_party_animal").unwrap();
        let play = menu(&g).into_iter().find(|a| a.kind == "play").unwrap();
        g.apply(play).unwrap();
        let credits = g.credits[1];
        crate::identity::runner_trash(&mut g).unwrap();
        assert!(g.deal.runner.hand.is_empty());
        assert_eq!(g.rig.pieces[0].virus, None);
        begin(&mut g, &["nico_campaign", "nico_campaign", "hedge_fund"]);
        let trash = menu(&g)
            .into_iter()
            .find(|a| a.access == Some("trash"))
            .unwrap();
        g.apply(trash).unwrap();
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].id, Some(g.identities[1]));
        assert_eq!(order[1].rig, Some(0));
        assert!(g.deal.runner.hand.is_empty());
        for a in order {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!(branch.credits[1], credits - trash.credit_cost.unwrap() + 1);
            assert_eq!(branch.deal.runner.hand.len(), 1);
            assert_eq!(branch.rig.pieces[0].virus, Some(1));
            branch.apply(trash).unwrap();
            assert_eq!(branch.phase, Phase::Access);
            assert_eq!(branch.deal.runner.hand.len(), 1);
            assert_eq!(branch.rig.pieces[0].virus, Some(2));
        }
    }

    #[test]
    fn thule_and_send_a_message_resume_each_other_after_damage_or_payment() {
        let mut g = rd(&["send_a_message", "hedge_fund"]);
        g.identities[0] = id("thule_subsea_safety_below").unwrap();
        g.servers.sites[1].ice.push(unrezzed_ice("palisade"));
        g.deal.runner.hand = vec![id("strike_fund").unwrap()];
        choose(&mut g, 0);
        assert_eq!(menu(&g)[0].runner_score, Some(0));
        assert_eq!(menu(&g)[1].id, Some(g.identities[0]));
        for thule_first in [false, true] {
            for pay in [false, true] {
                let mut branch = g.clone();
                choose(&mut branch, usize::from(thule_first));
                if !thule_first {
                    choose(&mut branch, 0);
                }
                assert_eq!(
                    (branch.phase, branch.side),
                    (Phase::AccessChoice, Side::Runner)
                );
                choose(&mut branch, usize::from(!pay));
                if !pay {
                    assert_eq!(branch.phase, Phase::Damage);
                    choose(&mut branch, 0);
                }
                if thule_first {
                    assert_eq!((branch.phase, branch.side), (Phase::Agenda, Side::Corp));
                    choose(&mut branch, 0);
                }
                assert!(branch.servers.sites[1].ice[0].rezzed);
                assert_eq!(branch.core, u8::from(!pay));
                assert_eq!(branch.credits[1], if pay { 3 } else { 7 });
                assert_eq!(
                    branch.run.as_ref().unwrap().focused(&branch),
                    id("hedge_fund").ok()
                );
            }
        }
    }

    #[test]
    fn thule_may_interrupt_a_steal_but_never_a_winning_steal() {
        let mut g = rd(&["ontological_dependence", "hedge_fund"]);
        g.identities[0] = id("thule_subsea_safety_below").unwrap();
        let mut winner = g.clone();
        winner.points[1] = 5;
        choose(&mut winner, 0);
        assert_eq!(winner.winner, Some(Side::Runner));
        assert_eq!(winner.core, 0);
        choose(&mut g, 0);
        assert_eq!((g.phase, g.points[1]), (Phase::AccessChoice, 2));
        let mut pay = g.clone();
        choose(&mut pay, 0);
        assert_eq!((pay.core, pay.clicks[1], pay.credits[1]), (0, 2, 3));
        choose(&mut g, 1);
        assert_eq!(g.core, 1);
        assert_eq!(
            g.run.as_ref().unwrap().focused(&g),
            Some(id("hedge_fund").unwrap())
        );
    }

    #[test]
    fn thule_can_split_run_credits_without_charging_the_click_twice() {
        let mut g = rd(&["ontological_dependence", "hedge_fund"]);
        g.identities[0] = id("thule_subsea_safety_below").unwrap();
        g.resolving = Some(id("overclock").unwrap());
        g.run.as_mut().unwrap().credits = 3;
        choose(&mut g, 0);
        choose(&mut g, 0);
        assert_eq!((g.phase, g.clicks[1], g.credits[1]), (Phase::Funding, 2, 5));
        let options = menu(&g);
        assert_eq!(
            options
                .iter()
                .map(|a| a.contribution.unwrap())
                .collect::<Vec<_>>(),
            [2, 1, 0]
        );
        for a in options {
            let mut trial = g.clone();
            trial.apply(a).unwrap();
            let amount = a.contribution.unwrap();
            let r = trial.run.as_ref().unwrap();
            assert_eq!(
                (trial.core, trial.clicks[1], trial.credits[1], r.credits),
                (0, 2, 3 + amount, 3 - amount)
            );
            assert_eq!(r.focused(&trial), Some(id("hedge_fund").unwrap()));
        }
    }

    #[test]
    fn vacheron_delays_victory_for_four_runner_turns_and_orders_duplicate_copies() {
        let mut g = rd(&["project_vacheron"]);
        g.points[1] = 6;
        choose(&mut g, 0);
        assert_eq!(g.points[1], 6);
        assert_eq!(g.scored[1], [id("project_vacheron").unwrap()]);
        for _ in 0..3 {
            g.active = Side::Runner;
            g.turn_start_reactions().unwrap();
            assert!(g.winner.is_none());
        }
        g.scored[1].push(id("project_vacheron").unwrap());
        g.identity.agendas.vacheron.push((1, 4));
        g.turn_start_reactions().unwrap();
        assert_eq!(g.side, Side::Corp);
        assert_eq!(menu(&g)[0].runner_score, Some(0));
        assert_eq!(menu(&g)[1].runner_score, Some(1));
        choose(&mut g, 0);
        assert_eq!((g.winner, g.reason), (Some(Side::Runner), Some("points")));
        assert_eq!(g.identity.agendas.vacheron, [(1, 4)]);
    }
}
