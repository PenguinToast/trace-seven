//! Ordinary starter and boosted ice. Broken and fired rows remain visible
//! through movement, until the Runner moves inward or jacks out.
use crate::catalog::{Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use crate::servers::{Installed, Site};
use serde_json::{Value, json};

#[derive(Clone, Debug)]
pub struct Encounter {
    pub site: Site,
    pub ice: CardId,
    pub count: u8,
    pub broken: u8,
    pub fired: u8,
    pub boosts: Vec<i16>,
    pub reduction: i16,
    bonus: i16,
    pending: Pending,
}

#[derive(Clone, Debug)]
enum Pending {
    None,
    Funding,
    TrashProgram,
    Replace(Box<Install>),
}

#[derive(Clone, Debug)]
struct Install {
    source: Action,
    trash: Vec<usize>,
}

pub fn strength(e: &Encounter) -> i16 {
    let c = card(e.ice);
    let remote_bonus = if c.id == "palisade" && e.site.0.starts_with("remote") {
        2
    } else {
        0
    };
    c.strength.unwrap_or(0) + remote_bonus + e.bonus - e.reduction
}

fn current(g: &Game) -> &Encounter {
    g.run.as_ref().unwrap().encounter.as_ref().unwrap()
}

fn current_mut(g: &mut Game) -> &mut Encounter {
    g.run.as_mut().unwrap().encounter.as_mut().unwrap()
}

/// Brân's selected card remains private until the Corp finishes installing it.
pub fn pending_id(g: &Game) -> Option<CardId> {
    if g.side == Side::Corp
        && g.phase == Phase::EncounterChoice
        && let Pending::Replace(p) = &current(g).pending
    {
        return p.source.id;
    }
    None
}

/// Overlay the encounter-specific part of an already projected server list.
pub fn projection(g: &Game, servers: &mut Value) {
    let Some(e) = g.run.as_ref().and_then(|r| r.encounter.as_ref()) else {
        return;
    };
    let i = g.servers.iter().position(|s| s.id == e.site.0).unwrap();
    overlay(e, &mut servers[i]["ice"][e.site.2]);
}

fn overlay(e: &Encounter, face: &mut Value) {
    face["strength"] = json!(strength(e));
    for n in 0..e.count {
        face["subs"][n as usize] = json!([(e.broken >> n) & 1, (e.fired >> n) & 1]);
    }
}

pub fn focus(g: &Game) -> Value {
    let e = current(g);
    match &e.pending {
        Pending::Funding => {
            return json!({"id":card(g.resolving.unwrap()).id,"counters":{"credit":g.run.as_ref().unwrap().credits}});
        }
        Pending::Replace(p) => {
            let mut face = json!({"id":card(p.source.id.unwrap()).id});
            if p.source.archives.is_some_and(|i| !g.archives_public[i]) {
                face["facedown"] = json!(true);
            }
            return face;
        }
        Pending::None | Pending::TrashProgram => {}
    }
    let mut face = g
        .servers
        .get(e.site)
        .unwrap()
        .projection(e.site.0.starts_with("remote"), Some(g.side));
    overlay(e, &mut face);
    face
}

pub fn start(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let ice = g.servers.get(site).ok_or("Missing encountered ice")?.id;
    let name = card(ice).id.as_str();
    let count = match name {
        "bran_1_0" | "pharos" => 3,
        "karuna" | "tithe" | "whitespace" => 2,
        "diviner" | "funhouse" | "palisade" | "ping" | "ballista" => 1,
        _ => return Err("Unsupported ice encounter"),
    };
    g.run.as_mut().unwrap().encounter = Some(Encounter {
        site,
        ice,
        count,
        broken: 0,
        fired: 0,
        boosts: Vec::new(),
        reduction: 0,
        bonus: if name == "pharos" && g.servers.get(site).unwrap().advancement >= 3 {
            5
        } else {
            0
        },
        pending: Pending::None,
    });
    g.side = Side::Runner;
    g.passed = false;
    g.phase = if name == "funhouse" {
        Phase::EncounterChoice
    } else {
        Phase::EncounterIce
    };
    Ok(())
}

fn funding(g: &Game) -> std::ops::RangeInclusive<i16> {
    (4 - g.credits[1]).max(0)..=g.run.as_ref().unwrap().credits.min(4)
}

fn bran_options(g: &Game, out: &mut Vec<Action>) {
    let e = current(g);
    let purpose = if let Pending::Replace(p) = &e.pending {
        let s = g.servers.iter().find(|s| s.id == e.site.0).unwrap();
        for (i, q) in s.ice.iter().enumerate() {
            if !p.trash.contains(&i) {
                out.push(Action {
                    kind: "select",
                    purpose: Some("replace"),
                    site: Some((s.id, true, i)),
                    id: Some(q.id),
                    ..Action::default()
                });
            }
        }
        "replace"
    } else {
        for (archives, row) in [(false, &g.deal.corp.hand), (true, &g.discard[0])] {
            for (i, &id) in row.iter().enumerate() {
                if card(id).kind == Kind::Ice {
                    out.push(Action {
                        kind: "select",
                        purpose: Some("install"),
                        id: Some(id),
                        hand: (!archives).then_some(i),
                        archives: archives.then_some(i),
                        ..Action::default()
                    });
                }
            }
        }
        "install"
    };
    out.push(Action {
        kind: "choice",
        mode: Some("decline"),
        purpose: Some(purpose),
        ..Action::default()
    });
}

fn choices(g: &Game) -> [Action; 2] {
    let e = current(g);
    let a = Action {
        kind: "choice",
        purpose: Some("mode"),
        ..Action::default()
    };
    if card(e.ice).id == "karuna" {
        return [true, false].map(|b| Action {
            purpose: Some("jackOut"),
            answer: Some(b),
            ..a
        });
    }
    let tag = Action {
        mode: Some("take-tag"),
        ..a
    };
    if e.fired == 0 {
        [
            Action {
                mode: Some("end"),
                ..a
            },
            tag,
        ]
    } else {
        [
            tag,
            Action {
                mode: Some("pay"),
                credit_cost: Some(4),
                ..a
            },
        ]
    }
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    if g.phase == Phase::EncounterChoice {
        if card(current(g).ice).id == "ballista" {
            if matches!(current(g).pending, Pending::TrashProgram) {
                for (i, p) in g.rig.pieces.iter().enumerate() {
                    if card(p.id).kind == Kind::Program {
                        out.push(Action {
                            kind: "select",
                            id: Some(p.id),
                            rig: Some(i),
                            purpose: Some("trash"),
                            ..Action::default()
                        });
                    }
                }
            } else {
                out.extend(["end", "trash"].map(|mode| Action {
                    kind: "choice",
                    mode: Some(mode),
                    purpose: Some("mode"),
                    ..Action::default()
                }));
            }
        } else if g.side == Side::Corp {
            bran_options(g, out);
        } else if matches!(current(g).pending, Pending::Funding) {
            out.extend(funding(g).rev().map(|n| Action {
                kind: "choice",
                contribution: Some(n),
                ..Action::default()
            }));
        } else {
            out.extend(choices(g));
        }
        return;
    }
    if g.side == Side::Runner {
        crate::rig::arissana(g, out);
        crate::breakers::options(g, out);
    } else {
        crate::servers::roots::paid_options(g, out);
    }
    out.push(Action {
        kind: "continue",
        ..Action::default()
    });
}

// Match.sufferDamage does not sample or move cards when a hit is lethal.
pub(crate) fn damage(g: &mut Game, n: usize) {
    if n > g.deal.runner.hand.len() {
        g.phase = Phase::Finished;
        g.winner = Some(Side::Corp);
        g.reason = Some("flatline");
        return;
    }
    for _ in 0..n {
        if let Some(samples) = &mut g.samples {
            samples.push(g.deal.runner.hand.len())
        }
        let i = g.deal.chance.random(g.deal.runner.hand.len());
        g.discard[1].push(g.deal.runner.hand.remove(i));
    }
}

fn resolve(g: &mut Game) -> Result<(), &'static str> {
    let name = card(current(g).ice).id.as_str();
    for i in 0..current(g).count {
        let e = current(g);
        if (e.broken | e.fired) & (1 << i) != 0 {
            continue;
        }
        current_mut(g).fired |= 1 << i;
        let mut end = false;
        match (name, i) {
            ("palisade" | "ping", _) | ("bran_1_0" | "pharos", 1 | 2) => end = true,
            ("pharos", 0) => {
                if crate::identity::take_tag(g)? {
                    return Ok(());
                }
            }
            ("ballista", 0) => {
                if g.rig.has_kind(Kind::Program) {
                    g.phase = Phase::EncounterChoice;
                    g.side = Side::Corp;
                    return Ok(());
                }
                end = true;
            }
            ("bran_1_0", 0) => {
                if g.deal
                    .corp
                    .hand
                    .iter()
                    .chain(&g.discard[0])
                    .any(|&id| card(id).kind == Kind::Ice)
                {
                    g.side = Side::Corp;
                    g.phase = Phase::EncounterChoice;
                    return Ok(());
                }
            }
            ("whitespace", 0) => g.credits[1] = (g.credits[1] - 3).max(0),
            ("whitespace", 1) => end = g.credits[1] <= 6,
            ("tithe", 0) => damage(g, 1),
            ("tithe", 1) => g.credits[0] += 1,
            ("diviner", _) => {
                damage(g, 1);
                if g.winner.is_none() {
                    end = card(*g.discard[1].last().unwrap()).cost.unwrap_or(0) % 2 != 0;
                }
            }
            ("karuna", _) => {
                damage(g, 2);
                if i == 0 && g.winner.is_none() {
                    g.phase = Phase::EncounterChoice;
                    return Ok(());
                }
            }
            ("funhouse", _) => {
                if g.credits[1] + g.run.as_ref().unwrap().credits >= 4 {
                    g.phase = Phase::EncounterChoice;
                    return Ok(());
                }
                if crate::identity::take_tag(g)? {
                    return Ok(());
                }
            }
            _ => return Err("Unsupported ice subroutine"),
        }
        if g.winner.is_some() {
            return Ok(());
        }
        if end {
            crate::run::finish(g);
            return Ok(());
        }
    }
    crate::breakers::pass_ice(g);
    g.run.as_mut().unwrap().passed_ice += 1;
    g.phase = Phase::Movement;
    Ok(())
}

// Brân installs inward for free. Hold original HQ/Archives and server
// indices stable through the entire optional replacement prompt.
fn bran(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut menu = Vec::new();
    bran_options(g, &mut menu);
    if !menu.contains(&a) {
        return Err("Invalid Bran installation choice");
    }
    let site = current(g).site;
    let server = g.servers.iter().position(|s| s.id == site.0).unwrap();
    if a.purpose == Some("install") {
        if a.kind == "select" {
            if site.0.starts_with("remote") && card(g.identities[0]).id == "a_teia_ip_recovery" {
                return Err("Unsupported A Teia installation during encounter");
            }
            current_mut(g).pending = Pending::Replace(Box::new(Install {
                source: a,
                trash: Vec::new(),
            }));
            return Ok(());
        }
        g.side = Side::Runner;
        return resolve(g);
    }
    let n = g.servers.sites[server].ice.len();
    let Pending::Replace(mut p) = std::mem::replace(&mut current_mut(g).pending, Pending::None)
    else {
        unreachable!()
    };
    if let Some((_, _, i)) = a.site {
        p.trash.push(i);
        if p.trash.len() < n {
            current_mut(g).pending = Pending::Replace(p);
            return Ok(());
        }
    }
    let id = if let Some(i) = p.source.hand {
        g.deal.corp.hand.remove(i)
    } else {
        let i = p.source.archives.unwrap();
        g.archives_public.remove(i);
        g.discard[0].remove(i)
    };
    for &i in &p.trash {
        let old = &g.servers.sites[server].ice[i];
        g.archive(old.id, old.rezzed);
    }
    let removed = p.trash.contains(&site.2);
    let position = site.2 - p.trash.iter().filter(|&&i| i < site.2).count();
    let row = &mut g.servers.sites[server].ice;
    p.trash.sort_unstable();
    for &i in p.trash.iter().rev() {
        row.remove(i);
    }
    row.insert(
        position,
        Installed {
            id,
            rezzed: false,
            advancement: 0,
            credit: 0,
            serial: g.serial,
            seen: false,
        },
    );
    // Even if Brân left play its empty position persists until movement.
    g.run.as_mut().unwrap().position = position + 2;
    g.side = Side::Runner;
    if removed {
        crate::breakers::pass_ice(g);
        g.run.as_mut().unwrap().encounter = None;
        g.phase = Phase::Movement;
        return Ok(());
    }
    current_mut(g).site.2 = position + 1;
    resolve(g)
}

fn pay(g: &mut Game, n: i16) -> Result<(), &'static str> {
    if !funding(g).contains(&n) {
        return Err("Invalid Funhouse payment");
    }
    current_mut(g).pending = Pending::None;
    g.run.as_mut().unwrap().credits -= n;
    g.credits[1] -= 4 - n;
    resolve(g)
}

/// Funhouse's entry tag precedes priority. A later tag from a fired
/// subroutine resumes the firing sequence without opening priority twice.
pub(crate) fn after_tag(g: &mut Game) -> Result<(), &'static str> {
    g.side = Side::Runner;
    if current(g).fired == 0 {
        g.phase = Phase::EncounterIce;
        g.passed = false;
        return Ok(());
    }
    resolve(g)
}

fn choose(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if card(current(g).ice).id == "ballista" {
        let mut valid = Vec::new();
        options(g, &mut valid);
        if !valid.contains(&a) {
            return Err("Invalid Ballista action");
        }
        match a.mode {
            Some("end") => {
                g.side = Side::Runner;
                crate::run::finish(g);
            }
            Some("trash") => current_mut(g).pending = Pending::TrashProgram,
            _ => {
                crate::rig::trash_source(g, a.rig.ok_or("Missing Ballista target")?);
                g.side = Side::Runner;
                current_mut(g).pending = Pending::None;
                return resolve(g);
            }
        }
        return Ok(());
    }
    if g.side == Side::Corp {
        return bran(g, a);
    }
    if matches!(current(g).pending, Pending::Funding) {
        return pay(g, a.contribution.ok_or("Missing Funhouse payment")?);
    }
    if !choices(g).contains(&a) {
        return Err("Invalid ice choice");
    }
    if a.answer == Some(true) || a.mode == Some("end") {
        crate::run::finish(g);
        return Ok(());
    }
    if a.mode == Some("take-tag") {
        if crate::identity::take_tag(g)? {
            return Ok(());
        }
        return after_tag(g);
    }
    if a.mode == Some("pay") {
        let range = funding(g);
        if range.start() != range.end() {
            current_mut(g).pending = Pending::Funding;
            return Ok(());
        }
        return pay(g, *range.start());
    }
    resolve(g)
}

pub fn apply(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if g.phase == Phase::EncounterChoice {
        return choose(g, a);
    }
    if a.kind != "continue" {
        crate::breakers::apply(g, a)?;
        g.passed = false;
        return Ok(());
    }
    if !g.passed {
        g.passed = true;
        g.side = g.side.other();
        return Ok(());
    }
    g.side = Side::Runner;
    g.passed = false;
    resolve(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;

    fn menu(g: &Game) -> Vec<Action> {
        let mut rows = Vec::new();
        g.actions(&mut rows);
        rows
    }

    fn pass(g: &mut Game) {
        g.apply(menu(g).into_iter().find(|a| a.kind == "continue").unwrap())
            .unwrap();
    }

    fn encounter(name: &str, grip: &[&str]) -> Game {
        let mut g = crate::menu::test_game(Side::Runner, grip, 4, 10);
        g.servers.sites[0].ice.push(Installed {
            id: id(name).unwrap(),
            rezzed: true,
            advancement: 0,
            credit: 0,
            serial: 1,
            seen: false,
        });
        g.apply(
            menu(&g)
                .into_iter()
                .find(|a| a.kind == "run" && a.server == Some("hq"))
                .unwrap(),
        )
        .unwrap();
        for _ in 0..4 {
            pass(&mut g)
        }
        g.samples = Some(Vec::new());
        g
    }

    fn fire(g: &mut Game) {
        assert_eq!((g.phase, g.side), (Phase::EncounterIce, Side::Runner));
        pass(g);
        pass(g);
    }

    #[test]
    fn reality_plus_resumes_funhouse_before_priority_or_after_the_last_subroutine() {
        for fired in [false, true] {
            let mut g = encounter("funhouse", &[]);
            let reality = id("nbn_reality_plus").unwrap();
            if !fired {
                g.identities[0] = reality;
            }
            g.apply(menu(&g)[1]).unwrap();
            if fired {
                g.identities[0] = reality;
                g.credits[1] = 0;
                fire(&mut g);
            }
            assert_eq!((g.phase, g.side), (Phase::Identity, Side::Corp));
            assert_eq!(crate::identity::run_phase(&g), "encounter-ice");
            let old = g.credits[0];
            g.apply(menu(&g)[0]).unwrap();
            assert_eq!(g.credits[0], old + 2);
            assert_eq!(g.side, Side::Runner);
            assert_eq!(
                g.phase,
                if fired {
                    Phase::Movement
                } else {
                    Phase::EncounterIce
                }
            );
        }
    }

    #[test]
    fn ballista_requires_an_actual_program_for_the_trash_branch() {
        let mut empty = encounter("ballista", &[]);
        fire(&mut empty);
        assert!(empty.run.is_none());
        let mut g = encounter("ballista", &[]);
        let mut rig = crate::menu::test_game(Side::Runner, &["marjanah"], 4, 10);
        rig.apply(*menu(&rig).iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        while rig.phase == Phase::Program {
            rig.apply(*menu(&rig).last().unwrap()).unwrap();
        }
        g.rig = rig.rig;
        fire(&mut g);
        let choices = menu(&g);
        assert_eq!(g.side, Side::Corp);
        assert_eq!(
            choices.iter().map(|a| a.mode.unwrap()).collect::<Vec<_>>(),
            ["end", "trash"]
        );
        g.apply(choices[1]).unwrap();
        let target = menu(&g)[0];
        assert_eq!(target.rig, Some(0));
        g.apply(target).unwrap();
        assert_eq!(g.discard[1], vec![id("marjanah").unwrap()]);
        assert_eq!((g.phase, g.side), (Phase::Movement, Side::Runner));
    }

    #[test]
    fn pharos_applies_strength_and_tag_independently_of_the_two_stops() {
        let mut g = encounter("pharos", &[]);
        let base = strength(current(&g));
        g.servers.sites[0].ice[0].advancement = 3;
        start(&mut g, ("hq", true, 0)).unwrap();
        assert_eq!(strength(current(&g)), base + 5);
        current_mut(&mut g).broken = 0b110;
        fire(&mut g);
        assert_eq!(g.tags, 1);
        assert_eq!(g.phase, Phase::Movement);
    }

    #[test]
    fn whitespace_counts_pool_after_loss_and_shows_fired_rows_through_movement() {
        let mut g = encounter("whitespace", &[]);
        fire(&mut g);
        assert_eq!((g.credits[1], g.phase), (7, Phase::Movement));
        assert_eq!(focus(&g)["subs"], json!([[0, 1], [0, 1]]));
        pass(&mut g);
        pass(&mut g);
        assert_eq!(focus(&g)["subs"], json!([[0, 1], [0, 1]]));
        pass(&mut g);
        assert!(g.run.as_ref().unwrap().encounter.is_none());
        let mut g = encounter("whitespace", &[]);
        g.credits[1] = 9;
        g.run.as_mut().unwrap().credits = 5;
        fire(&mut g);
        assert_eq!((g.credits[1], g.phase), (6, Phase::Response));
        assert!(g.run.is_none());
    }

    #[test]
    fn karuna_pauses_between_hits_and_lethal_damage_preserves_grip_and_rng() {
        let mut g = encounter("karuna", &["cleaver", "mayfly", "sure_gamble"]);
        let mut expected = g.deal.runner.hand.clone();
        let mut chance = g.deal.chance.clone();
        let lost = [
            expected.remove(chance.random(3)),
            expected.remove(chance.random(2)),
        ];
        fire(&mut g);
        assert_eq!(g.discard[1], lost);
        assert_eq!(focus(&g)["subs"], json!([[0, 1], [0, 0]]));
        assert_eq!(
            menu(&g).iter().map(|a| a.answer).collect::<Vec<_>>(),
            [Some(true), Some(false)]
        );
        let mut jack = g.clone();
        jack.apply(menu(&jack)[0]).unwrap();
        assert!(jack.run.is_none() && jack.winner.is_none());
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!((g.winner, g.reason), (Some(Side::Corp), Some("flatline")));
        assert_eq!(g.deal.runner.hand, expected);
        assert_eq!(g.samples.unwrap(), [3, 2]);
        assert_eq!(g.deal.chance.counter(), chance.counter());
    }

    #[test]
    fn diviner_checks_the_lost_cards_cost_and_tithe_skips_broken_rows() {
        for (name, phase) in [
            ("sure_gamble", Phase::Response),
            ("jailbreak", Phase::Movement),
        ] {
            let mut g = encounter("diviner", &[name]);
            fire(&mut g);
            assert_eq!(g.phase, phase);
            assert_eq!(g.samples.unwrap(), [1]);
        }
        let mut g = encounter("tithe", &[]);
        current_mut(&mut g).broken = 1;
        let balance = g.credits[0];
        fire(&mut g);
        assert_eq!(g.credits[0], balance + 1);
        assert_eq!(focus(&g)["subs"], json!([[1, 0], [0, 1]]));
    }

    #[test]
    fn funhouse_offers_a_tag_before_priority_and_then_all_affordable_payment_splits() {
        let mut g = encounter("funhouse", &[]);
        g.credits[1] = 2;
        g.resolving = Some(id("overclock").unwrap());
        g.run.as_mut().unwrap().credits = 5;
        let mut leave = g.clone();
        leave.apply(menu(&leave)[0]).unwrap();
        assert!(leave.run.is_none());
        assert_eq!(leave.tags, 0);
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(g.tags, 1);
        fire(&mut g);
        assert_eq!(menu(&g)[1].credit_cost, Some(4));
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(focus(&g), json!({"id":"overclock","counters":{"credit":5}}));
        assert_eq!(
            menu(&g).iter().map(|a| a.contribution).collect::<Vec<_>>(),
            [Some(4), Some(3), Some(2)]
        );
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(
            (g.credits[1], g.run.as_ref().unwrap().credits, g.tags),
            (1, 2, 1)
        );
        assert_eq!(g.phase, Phase::Movement);
    }

    #[test]
    fn bran_can_replace_itself_from_archives_without_firing_its_remaining_rows() {
        let mut g = encounter("bran_1_0", &[]);
        g.deal.corp.hand = vec![id("hedge_fund").unwrap(), id("whitespace").unwrap()];
        g.archive(id("palisade").unwrap(), false);
        let balance = g.credits[0];
        fire(&mut g);
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::EncounterChoice));
        let choices = menu(&g);
        assert_eq!(choices.len(), 3);
        assert_eq!(
            (choices[0].hand, choices[1].archives, choices[2].mode),
            (Some(1), Some(0), Some("decline"))
        );
        let mut keep = g.clone();
        current_mut(&mut keep).broken = 0b110;
        keep.apply(choices[0]).unwrap();
        keep.apply(menu(&keep)[1]).unwrap();
        assert_eq!(current(&keep).site, ("hq", true, 1));
        assert_eq!(focus(&keep)["subs"], json!([[0, 1], [1, 0], [1, 0]]));
        g.apply(choices[1]).unwrap();
        assert_eq!(pending_id(&g), Some(id("palisade").unwrap()));
        assert_eq!(focus(&g), json!({"id":"palisade","facedown":true}));
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(
            (g.phase, g.side, g.credits[0]),
            (Phase::Movement, Side::Runner, balance)
        );
        assert_eq!(g.run.as_ref().unwrap().position, 2);
        assert_eq!(g.discard[0], [id("bran_1_0").unwrap()]);
        assert_eq!(g.archives_public, [true]);
        assert_eq!(pending_id(&g), None);
        for _ in 0..5 {
            pass(&mut g)
        }
        assert_eq!(
            (g.phase, g.run.as_ref().unwrap().position),
            (Phase::ApproachIce, 1)
        );
        pass(&mut g);
        assert_eq!(menu(&g)[0].id, Some(id("palisade").unwrap()));
    }
}
