//! The four resources bank a credit per own turn start and agenda theft.
//! Keiko is a Companion but does not load credits or owe upkeep.
use super::{Action, CardId, Game, Phase, RUNNER, Side, Trigger, card, trash_source};

pub(super) fn loads(id: CardId) -> bool {
    matches!(
        card(id).id.as_str(),
        "fencer_fueno" | "trickster_taka" | "paladin_poemu" | "mystic_maemi"
    )
}

/// Called after the win check. Keep the accessed agenda visible during
/// Runner ordering and resume the Corp's reactions once all credits land.
pub(crate) fn steal(g: &mut Game, id: CardId) -> Result<bool, &'static str> {
    if !g.rig.pieces.iter().any(|p| loads(p.id)) {
        return Ok(false);
    }
    if !g.rig.triggers.is_empty()
        || g.rig.pieces.iter().any(|p| {
            matches!(
                card(p.id).id.as_str(),
                "hermes" | "pantograph" | "daeg_first_net_cat"
            )
        })
        || card(g.identities[RUNNER]).id == "tao_salonga_telepresence_magician"
            && g.servers.ice_count() >= 2
    {
        return Err("Unsupported simultaneous Companion and other steal triggers");
    }
    for (slot, p) in g.rig.pieces.iter().enumerate() {
        if loads(p.id) {
            g.rig.triggers.push(Trigger::Installed(slot));
        }
    }
    let order = g.rig.triggers.len() > 1;
    if order {
        g.run.as_mut().ok_or("Missing steal run")?.stolen_focus = Some(id);
        g.rig.loading_on_steal = true;
    }
    super::advance_triggers(g)?;
    Ok(order)
}

pub(super) fn trigger(g: &mut Game, slot: usize) {
    if !g.rig.ending_turn {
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
    g.rig.ending_turn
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
            if g.rig.memory() + super::equipment::memory(p.id) > g.rig.max_memory()
                || !g.rig.nested.held(target).is_empty()
                || !g.rig.faceup_hosted(p).is_empty()
            {
                return Err("Unsupported Companion trash with memory or hosted cards");
            }
            trash_source(g, target);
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
            if matches!(card(id).id.as_str(), "steelskin_scarring" | "strike_fund") {
                crate::encounter::reactions::upkeep_trash(g, heap);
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
        crate::rig::runner_start(&mut g).unwrap();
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
    fn poemu_cancels_a_trashed_companion_or_rebases_the_survivor() {
        for target in 0..2 {
            let mut g = installed(&["paladin_poemu", "trickster_taka"]);
            g.identities[0] = id("nbn_reality_plus").unwrap();
            for p in &mut g.rig.pieces {
                p.credit = 3;
            }
            crate::rig::turn_end(&mut g).unwrap();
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
            crate::rig::turn_end(&mut g).unwrap();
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
        crate::rig::turn_end(&mut g).unwrap();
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
