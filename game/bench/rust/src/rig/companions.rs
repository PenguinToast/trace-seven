//! The four resources bank a credit per own turn start and agenda theft.
//! Keiko is a Companion but does not load credits or owe upkeep.
use super::{Action, CardId, Game, Phase, RUNNER, Side, card, trash_source};
use crate::reactions::{Source, Window};

pub(super) fn loads(id: CardId) -> bool {
    matches!(
        card(id).id.as_str(),
        "fencer_fueno" | "trickster_taka" | "paladin_poemu" | "mystic_maemi"
    )
}

/// Freeze occurrences, including no-target listeners. Check available targets
/// when the ability resolves, after earlier swaps, charges and installations.
pub(crate) fn steal(g: &mut Game, window: &mut Window) -> Result<(), &'static str> {
    let first =
        g.rig.stolen_at.replace(g.serial) != Some(g.serial) && g.rig.first_trash != Some(g.serial);
    if crate::reactions::triggers(g.identities[1]).on_steal {
        window.push(Source::identity(g, Side::Runner), "steal", |g, _| {
            let id = g
                .run
                .as_ref()
                .and_then(|r| r.stolen_focus)
                .ok_or("Missing Tao steal")?;
            if crate::identity::tao::offer(g, Some(id)) {
                return Ok(());
            }
            crate::reactions::resume(g)
        });
    }
    for (slot, p) in g.rig.active(g.serial) {
        let rules = crate::reactions::triggers(p.id);
        if rules.on_steal && (!rules.when_steal || first) {
            window.push(Source::rig(g, slot)?, "steal", steal_trigger);
        }
    }
    Ok(())
}

fn steal_trigger(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = a.rig.ok_or("Missing Runner steal installation")?;
    let source = g.rig.pieces[slot].id;
    if card(source).id == "cacophony" {
        *g.rig.pieces[slot].power.get_or_insert(0) += 1;
    } else if loads(source) {
        g.rig.pieces[slot].credit += 1;
    } else if matches!(card(source).id.as_str(), "nanuq" | "daeg_first_net_cat") {
        score_or_steal(g, slot, Phase::Access);
    } else {
        crate::corp::agendas::runner_offer(g, slot)?;
    }
    match g.phase {
        Phase::Agenda | Phase::RigChoice => Ok(()),
        Phase::Trigger => crate::reactions::resume(g),
        _ => Err("Unexpected Runner steal phase"),
    }
}

fn score_or_steal(g: &mut Game, slot: usize, resume: Phase) {
    let source = g.rig.pieces[slot].id;
    if card(source).id == "nanuq" {
        let id = super::remove_source(g, slot);
        g.servers.removed.push(id);
    } else if g.rig.pieces.iter().any(|p| p.power.unwrap_or(0) > 0) {
        g.rig.charge = Some((source, resume, true));
        g.phase = Phase::RigChoice;
    }
}

pub(crate) const WORD: &str = "word_on_the_street";

pub(crate) fn before_score(g: &mut Game) {
    let source = g
        .rig
        .active(g.serial)
        .find_map(|(i, p)| (card(p.id).id == WORD).then_some(i));
    if let Some(i) = source {
        let id = super::remove_source(g, i);
        g.scored[0].push(id);
        g.points[0] -= 1;
    }
}

/// Match the Runner at award, even before an interrupting Corp install
/// can remove, replace or add listeners.
pub(crate) fn score(g: &Game, window: &mut Window, older: bool) -> Result<(), &'static str> {
    use crate::reactions::triggers;
    if triggers(g.identities[1]).on_score {
        window.push(Source::identity(g, Side::Runner), "score", |g, _| {
            if crate::identity::tao::offer(g, None) {
                return Ok(());
            }
            crate::reactions::resume(g)
        });
    }
    for (slot, p) in g.rig.active(g.serial) {
        let rules = triggers(p.id);
        if rules.on_score && (!rules.when_score || older) {
            window.push(Source::rig(g, slot)?, "score", score_trigger);
        }
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn after_score(g: &mut Game) -> Result<(), &'static str> {
    let award = crate::reactions::Score {
        id: *g.scored[0].last().ok_or("No scored agenda")?,
        parent: g.phase,
        advanced: 0,
    };
    let mut window = Window::score(award, |_| Ok(()));
    score(g, &mut window, true)?;
    window.start(g)
}

fn score_trigger(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let i = a.rig.ok_or("Missing Runner score listener")?;
    match card(g.rig.pieces[i].id).id.as_str() {
        WORD => {
            trash_source(g, i);
            g.credits[RUNNER] += 4;
            super::draw::success(g, 1, 0)?;
        }
        "marrow" => return super::challenge::Sabotage::Marrow.begin(g),
        "nanuq" | "daeg_first_net_cat" => score_or_steal(g, i, Phase::Trigger),
        "hermes" | "pantograph" => crate::corp::agendas::runner_score_offer(g, i)?,
        _ => return Err("Unknown Runner score source"),
    }
    if g.phase == Phase::Trigger {
        return crate::reactions::resume(g);
    }
    Ok(())
}

pub(super) fn trigger(g: &mut Game, slot: usize) {
    if !ending_turn(g) {
        g.rig.pieces[slot].credit += 1;
        return;
    }
    let id = card(g.rig.pieces[slot].id).id.as_str();
    if id == "fencer_fueno" && g.credits[RUNNER] == 0
        || id == "mystic_maemi" && g.deal.runner.hand.is_empty()
    {
        trash_source(g, slot);
        return;
    }
    g.rig.upkeep = Some(slot);
    g.phase = Phase::RigChoice;
}

pub(super) fn options(g: &Game, slot: usize, out: &mut Vec<Action>) {
    if card(g.rig.pieces[slot].id).id == "paladin_poemu" {
        for (i, p) in g.rig.pieces.iter().enumerate() {
            out.push(Action {
                kind: "select",
                id: Some(p.id),
                rig: Some(i),
                purpose: Some("trash"),
                ..Action::default()
            });
        }
    } else {
        out.extend([true, false].map(|yes| Action {
            kind: "choice",
            purpose: Some("optional"),
            answer: Some(yes),
            ..Action::default()
        }));
    }
}

pub(crate) fn ending_turn(g: &Game) -> bool {
    // Corp effects such as Nihilo Agent can also issue an interruptible
    // tag in this window. Only resume upkeep for a resolving Companion.
    crate::reactions::current(g, "turnEnd")
        && crate::reactions::running_rig(g).is_some_and(|i| loads(g.rig.pieces[i].id))
}

pub(crate) fn resume(g: &mut Game) -> Result<(), &'static str> {
    // The Taka tag may have passed control to the Corp for Reality Plus.
    g.side = Side::Runner;
    g.phase = Phase::Trigger;
    super::resume_triggers(g)
}

pub(super) fn resolve(g: &mut Game, slot: usize, a: Action) -> Result<(), &'static str> {
    let mut legal = Vec::new();
    options(g, slot, &mut legal);
    if !legal.contains(&a) {
        return Err("Invalid Companion upkeep");
    }
    g.rig.upkeep = None;
    match card(g.rig.pieces[slot].id).id.as_str() {
        "paladin_poemu" => {
            let target = a.rig.unwrap();
            let p = &g.rig.pieces[target];
            // remove_source archives Cupellation's borrowed Corp card
            // faceup. It is neither a separate install nor a Runner trash.
            if !g.rig.nested.held(target).is_empty()
                || g.rig.faceup_hosted(p) != p.cupellation.as_slice()
            {
                return Err("Unsupported Companion trash with hosted cards");
            }
            trash_source(g, target);
            // Resolve the game-mandated program trash before the next
            // turn-end trigger. Removing a host may already have freed MU.
            if g.rig.memory() > g.rig.max_memory() {
                return super::nested::upkeep_memory(g);
            }
        }
        _ if a.answer == Some(false) => trash_source(g, slot),
        "fencer_fueno" => g.credits[RUNNER] -= 1,
        "trickster_taka" => {
            if crate::identity::take_tag(g)? {
                return Ok(());
            }
        }
        "mystic_maemi" => {
            let n = g.deal.runner.hand.len();
            if let Some(samples) = &mut g.samples {
                samples.push(n);
            }
            let i = g.deal.chance.random(n);
            let id = g.deal.runner.hand.remove(i);
            let heap = g.discard[RUNNER].len();
            g.discard[RUNNER].push(id);
            if crate::encounter::reactions::grip_trash(g, heap, crate::encounter::Resume::Upkeep)? {
                return Ok(());
            }
        }
        _ => return Err("Unknown Companion upkeep"),
    }
    resume(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;

    fn pick(g: &mut Game, matches: impl Fn(&Action) -> bool) {
        let mut rows = Vec::new();
        g.actions(&mut rows);
        g.apply(rows.into_iter().find(matches).unwrap()).unwrap();
    }

    fn installed(names: &[&str]) -> Game {
        let mut g = crate::menu::test_game(Side::Runner, names, 4, 20);
        for &name in names {
            pick(&mut g, |a| a.kind == "play" && a.id == id(name).ok());
            for _ in 0..2 {
                pick(&mut g, |a| a.kind == "continue");
            }
        }
        g
    }

    fn steal_from_rd(g: &mut Game) {
        g.deal.corp.deck = vec![id("off_the_books").unwrap()];
        pick(g, |a| a.kind == "run" && a.server == Some("rd"));
        for _ in 0..7 {
            pick(g, |a| a.kind == "continue");
        }
        pick(g, |a| a.access == Some("steal"));
        assert!(crate::reactions::ordering(g));
        assert_eq!(crate::rig::trigger_phase(g), "breach");
    }

    #[test]
    fn tao_and_hermes_recheck_ice_after_a_swap_or_a_return() {
        let mut start = installed(&["hermes"]);
        let tao = id("tao_salonga_telepresence_magician").unwrap();
        start.identities[RUNNER] = tao;
        let mut corp = crate::menu::test_game(Side::Corp, &["tithe", "palisade"], 3, 8);
        for server in ["hq", "archives"] {
            pick(&mut corp, |a| a.kind == "play" && a.server == Some(server));
            for _ in 0..2 {
                pick(&mut corp, |a| a.kind == "continue");
            }
        }
        start.servers = corp.servers;
        steal_from_rd(&mut start);
        let mut rows = vec![];
        start.actions(&mut rows);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].id, rows[0].rig), (Some(tao), None));
        assert_eq!(rows[1].rig, Some(0));
        for (first, returned) in [(rows[0], "palisade"), (rows[1], "tithe")] {
            let mut g = start.clone();
            g.apply(first).unwrap();
            if first.id == Some(tao) {
                for server in ["hq", "archives"] {
                    assert_eq!(g.phase, Phase::Identity);
                    pick(&mut g, |a| {
                        a.site == Some((server, true, 0)) && a.id.is_none()
                    });
                }
            }
            assert_eq!(g.phase, Phase::Agenda);
            pick(&mut g, |a| {
                a.site == Some(("hq", true, 0)) && a.id.is_none()
            });
            assert_eq!(g.deal.corp.hand.last().copied(), id(returned).ok());
            assert_eq!(g.servers.ice_count(), 1);
            assert_eq!(g.phase, Phase::Response);
            assert!(!crate::reactions::resolving(&g, "steal"));
            assert!(g.run.is_none());
        }
    }

    #[test]
    fn pantograph_cannot_retroactively_load_a_companion_on_a_steal() {
        let mut g = installed(&["pantograph", "paladin_poemu"]);
        g.deal.runner.hand.push(id("trickster_taka").unwrap());
        steal_from_rd(&mut g);
        pick(&mut g, |a| a.rig == Some(0));
        pick(&mut g, |a| a.hand == Some(0));
        assert_eq!(g.rig.pieces[1].credit, 1);
        assert_eq!(g.rig.pieces[2].credit, 0);
        assert_eq!(g.phase, Phase::Response);
        assert!(g.run.is_none());
    }

    #[test]
    fn daeg_and_hermes_suspend_and_resume_each_other_in_both_orders() {
        for order in [[0, 1], [1, 0]] {
            let mut g = installed(&["daeg_first_net_cat", "hermes", "dr_nuka_vrolyck"]);
            let mut corp = crate::menu::test_game(Side::Corp, &["tithe"], 3, 8);
            pick(&mut corp, |a| a.kind == "play" && a.server == Some("hq"));
            g.servers = corp.servers;
            let hq = g.deal.corp.hand.len();
            steal_from_rd(&mut g);
            pick(&mut g, |a| {
                a.trigger == Some("steal") && a.rig == Some(order[0])
            });
            for source in order {
                if source == 0 {
                    assert_eq!(g.phase, Phase::RigChoice);
                    assert_eq!(crate::rig::choice_phase(&g), "breach");
                    pick(&mut g, |a| a.kind == "select" && a.rig == Some(2));
                } else {
                    assert_eq!(g.phase, Phase::Agenda);
                    pick(&mut g, |a| {
                        a.site == Some(("hq", true, 0)) && a.id.is_none()
                    });
                }
            }
            assert_eq!(g.rig.pieces[2].power, Some(3));
            assert_eq!(g.deal.corp.hand.len(), hq + 1);
            assert_eq!(g.deal.corp.hand[hq], id("tithe").unwrap());
            assert!(g.run.is_none() && g.servers.agenda.is_none());
            assert_eq!(g.phase, Phase::Response);
        }
    }

    #[test]
    fn pantograph_can_create_a_target_for_a_previously_unavailable_daeg() {
        for first in [0, 1] {
            let mut g = installed(&["daeg_first_net_cat", "pantograph"]);
            g.deal.runner.hand.push(id("dr_nuka_vrolyck").unwrap());
            steal_from_rd(&mut g);
            pick(&mut g, |a| {
                a.trigger == Some("steal") && a.rig == Some(first)
            });
            pick(&mut g, |a| a.hand == Some(0));
            if first == 1 {
                pick(&mut g, |a| a.kind == "select" && a.rig == Some(2));
            }
            assert_eq!(g.rig.pieces[2].power, Some(2 + first as u16));
            assert!(g.run.is_none() && !crate::reactions::resolving(&g, "steal"));
            assert_eq!(g.phase, Phase::Response);
        }
    }

    #[test]
    fn companion_install_before_keiko_consumes_the_reward_and_only_resources_load() {
        let mut g = installed(&["paladin_poemu", "keiko", "trickster_taka"]);
        let cost: i16 = g
            .rig
            .pieces
            .iter()
            .map(|p| card(p.id).cost.unwrap_or(0))
            .sum();
        assert_eq!(g.credits[RUNNER], 20 - cost);
        assert!(g.rig.pieces.iter().all(|p| p.credit == 0));
        g.serial += 2;
        crate::rig::test_runner_start(&mut g).unwrap();
        pick(&mut g, |a| {
            a.trigger == Some("turnStart") && a.rig == Some(2)
        });
        assert_eq!(
            g.rig.pieces.iter().map(|p| p.credit).collect::<Vec<_>>(),
            [1, 0, 1]
        );
        assert!(!g.rig.limit_used(&g.rig.pieces[1], g.serial));
    }

    #[test]
    fn poemu_trashing_cupellation_archives_the_hosted_corp_card_once() {
        let mut g = installed(&["paladin_poemu", "cupellation"]);
        let hosted = id("cohort_guidance_program").unwrap();
        g.rig.pieces[0].credit = 3;
        g.rig.pieces[1].cupellation = Some(hosted);
        crate::rig::test_turn_end(&mut g).unwrap();
        pick(&mut g, |a| a.purpose == Some("trash") && a.rig == Some(1));
        assert_eq!(g.discard[0], [hosted]);
        assert_eq!(g.archives_public, [true]);
        assert_eq!(g.discard[RUNNER], [id("cupellation").unwrap()]);
        assert_eq!(g.rig.pieces.len(), 1);
        assert_eq!((g.active, g.phase), (Side::Corp, Phase::Start));
    }

    #[test]
    fn poemu_losing_hermes_checks_memory_before_the_next_companion() {
        let mut g = installed(&["paladin_poemu", "hermes", "trickster_taka"]);
        for name in ["cezve", "shibboleth", "shibboleth", "revolver", "revolver"] {
            crate::rig::place(&mut g, id(name).unwrap(), 0, None).unwrap();
        }
        assert_eq!((g.rig.memory(), g.rig.max_memory()), (5, 5));
        g.rig.pieces[0].credit = 3;
        g.rig.pieces[2].credit = 3;
        crate::rig::test_turn_end(&mut g).unwrap();
        pick(&mut g, |a| a.trigger == Some("turnEnd") && a.rig == Some(0));
        pick(&mut g, |a| a.rig == Some(1));
        assert_eq!((g.rig.memory(), g.rig.max_memory()), (5, 4));
        let mut options = Vec::new();
        g.actions(&mut options);
        assert_eq!(options.len(), 5);
        pick(&mut g, |a| a.id == id("cezve").ok());
        assert_eq!(g.rig.memory(), 4);
        assert_eq!(crate::rig::focus_id(&g), id("trickster_taka").ok());
        assert_eq!(
            g.discard[RUNNER],
            [id("hermes").unwrap(), id("cezve").unwrap()]
        );
        pick(&mut g, |a| a.answer == Some(false));
        assert_eq!((g.active, g.phase), (Side::Corp, Phase::Start));
    }

    #[test]
    fn poemu_cancels_a_trashed_companion_or_rebases_the_survivor() {
        for target in 0..2 {
            let mut g = installed(&["paladin_poemu", "trickster_taka"]);
            g.identities[0] = id("nbn_reality_plus").unwrap();
            for p in &mut g.rig.pieces {
                p.credit = 3;
            }
            crate::rig::test_turn_end(&mut g).unwrap();
            pick(&mut g, |a| a.trigger == Some("turnEnd") && a.rig == Some(0));
            pick(&mut g, |a| {
                a.purpose == Some("trash") && a.rig == Some(target)
            });
            if target == 0 {
                assert_eq!(crate::rig::focus_id(&g), id("trickster_taka").ok());
                pick(&mut g, |a| a.answer == Some(true));
                assert_eq!((g.side, g.phase, g.tags), (Side::Corp, Phase::Identity, 1));
                pick(&mut g, |a| a.mode == Some("gain"));
            } else {
                assert_eq!(g.tags, 0);
            }
            assert_eq!((g.active, g.phase), (Side::Corp, Phase::Start));
        }
    }

    #[test]
    fn unaffordable_companions_trash_without_a_prompt() {
        for name in ["fencer_fueno", "mystic_maemi"] {
            let mut g = installed(&[name]);
            g.credits[RUNNER] = 0;
            g.rig.pieces[0].credit = 4;
            crate::rig::test_turn_end(&mut g).unwrap();
            assert_eq!((g.active, g.phase), (Side::Corp, Phase::Start));
            assert_eq!(g.discard[RUNNER], [id(name).unwrap()]);
        }
    }

    #[test]
    fn maemi_grip_reaction_resumes_remaining_turn_end_triggers() {
        let mut g = installed(&["mystic_maemi", "fencer_fueno"]);
        g.deal.runner.hand = vec![id("strike_fund").unwrap()];
        g.credits[RUNNER] = 0;
        g.samples = Some(Vec::new());
        for p in &mut g.rig.pieces {
            p.credit = 3;
        }
        crate::rig::test_turn_end(&mut g).unwrap();
        pick(&mut g, |a| a.rig == Some(0));
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.samples.as_deref(), Some(&[1][..]));
        assert_eq!(g.phase, Phase::Damage);
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(crate::rig::focus_id(&g), id("fencer_fueno").ok());
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.credits[RUNNER], 1);
        assert_eq!((g.active, g.phase), (Side::Corp, Phase::Start));
    }
}
