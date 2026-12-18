//! µ Safecracker pays during successful-run reactions, before access order
//! and the number of accessible central cards are fixed.
use super::{Action, Game, Phase, credits, resume_triggers};
use credits::Purpose::StealthHardware;

fn cost(g: &Game) -> Result<i16, &'static str> {
    match g.run.as_ref().map(|r| r.server) {
        Some("hq") => Ok(1),
        Some("rd") => Ok(2),
        _ => Err("Missing central success for Safecracker"),
    }
}

pub(super) fn trigger(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    if g.rig.funding.is_some() || g.rig.safecracker.is_some() {
        return Err("Unsupported nested Safecracker payment");
    }
    if credits::money(g, StealthHardware) >= cost(g)? {
        g.rig.safecracker = Some(slot);
        g.phase = Phase::RigChoice;
    }
    Ok(())
}

pub(super) fn choices(g: &Game, out: &mut Vec<Action>) {
    let choice = Action {
        kind: "choice",
        ..Default::default()
    };
    if g.rig.funding.is_some() {
        out.extend(credits::choices(g).map(|n| Action {
            contribution: Some(n),
            ..choice
        }));
    } else {
        out.extend([true, false].map(|answer| Action {
            answer: Some(answer),
            ..choice
        }));
    }
}

pub(super) fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut legal = Vec::new();
    choices(g, &mut legal);
    if !legal.contains(&a) {
        return Err("Invalid Safecracker choice");
    }
    if a.answer != Some(false) {
        let Some(receipts) = credits::allocate(g, StealthHardware, cost(g)?, a.contribution)?
        else {
            return Ok(());
        };
        g.rig.safecracker = None;
        g.phase = Phase::Effect;
        return receipts.then(g, Phase::Effect, |g| {
            g.run.as_mut().unwrap().central += 1;
            finish(g)
        });
    }
    finish(g)
}

fn finish(g: &mut Game) -> Result<(), &'static str> {
    g.rig.safecracker = None;
    g.phase = Phase::Trigger;
    resume_triggers(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalog::{Side, id},
        menu::test_game,
        rig,
    };

    fn pick(g: &mut Game, test: impl Fn(&Action) -> bool) {
        let mut options = vec![];
        g.actions(&mut options);
        g.apply(*options.iter().find(|a| test(a)).unwrap()).unwrap();
    }

    fn success(server: &str, cards: &[&str]) -> Game {
        let mut g = test_game(Side::Runner, cards, 4, 15);
        g.bad_pub = 1;
        for _ in cards {
            pick(&mut g, |a| a.kind == "play" && a.hand == Some(0));
            if g.phase == Phase::Program {
                pick(&mut g, |a| a.mode == Some("decline"));
            }
            pick(&mut g, |a| a.kind == "continue");
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.kind == "run" && a.server == Some(server));
        for _ in 0..7 {
            pick(&mut g, |a| a.kind == "continue");
        }
        g
    }

    #[test]
    fn bonus_waits_for_last_stealth_contribution_and_preserves_publicity() {
        for (server, price) in [("hq", 1), ("rd", 2)] {
            let mut g = success(server, &["mu_safecracker", "mantle", "penumbral_toolkit"]);
            assert_eq!(g.phase, Phase::RigChoice);
            assert_eq!(rig::choice_phase(&g), "success");
            assert_eq!(rig::focus_id(&g), id("mu_safecracker").ok());
            let pool = g.credits[1];
            let mut decline = g.clone();
            pick(&mut decline, |a| a.answer == Some(false));
            assert_eq!(decline.run.unwrap().total, 1);
            assert_eq!(decline.rig.pieces[1].credit, 1);
            pick(&mut g, |a| a.answer == Some(true));
            assert_eq!(rig::focus_id(&g), id("mantle").ok());
            assert_eq!(g.run.as_ref().unwrap().central, 1);
            for n in [0, 1] {
                let mut branch = g.clone();
                pick(&mut branch, |a| a.contribution == Some(n));
                assert_eq!(branch.phase, Phase::Access);
                assert_eq!(branch.rig.pieces[1].credit, 1 - n);
                assert_eq!(branch.rig.pieces[2].credit, 4 - (price - n));
                assert_eq!(branch.credits[1], pool);
                let run = branch.run.unwrap();
                assert_eq!((run.credits, run.total), (1, 2));
            }
        }
    }

    #[test]
    fn success_order_keeps_unaffordable_trigger_but_skips_payment_prompt() {
        let mut g = success("rd", &["mu_safecracker", "mantle", "leech"]);
        assert_eq!(g.phase, Phase::Trigger);
        pick(&mut g, |a| a.rig == Some(0));
        assert_eq!(g.phase, Phase::Access);
        assert_eq!(g.run.unwrap().total, 1);
        assert_eq!(g.rig.pieces[1].credit, 1);
        assert_eq!(g.rig.pieces[2].virus, Some(1));
    }
}
