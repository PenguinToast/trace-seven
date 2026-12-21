//! Transport Monopoly prevents the success event while preserving the breach.
//! The counter and once-per-turn limit belong to the scored copy.
use super::agendas;
use crate::game::Game;

pub(crate) fn activate(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    if g.run.is_none() {
        return Err("Transport Monopoly requires a run");
    }
    agendas::spend(g, slot)?;
    g.run.as_mut().unwrap().no_success = true;
    g.passed = false;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalog::{Side, id},
        game::{Action, Phase},
        menu::test_game,
    };

    fn menu(g: &Game) -> Vec<Action> {
        let mut choices = Vec::new();
        g.actions(&mut choices);
        choices
    }

    fn play(g: &mut Game, pick: impl Fn(&Action) -> bool) {
        let choices = menu(g);
        let a = *choices.iter().find(|a| pick(a)).unwrap();
        g.apply(a).unwrap();
    }

    fn pass(g: &mut Game) {
        play(g, |a| a.kind == "continue");
    }

    fn grant(g: &mut Game) {
        g.scored[0].push(id("transport_monopoly").unwrap());
        agendas::load_counters(g, 2);
    }

    #[test]
    fn monopoly_spends_per_copy_and_keeps_priority_during_a_run_only() {
        let mut g = test_game(Side::Runner, &[], 4, 10);
        grant(&mut g);
        grant(&mut g);
        g.phase = Phase::Response;
        g.side = Side::Corp;
        assert!(!menu(&g).iter().any(|a| a.corp_score.is_some()));
        g.phase = Phase::Action;
        g.side = Side::Runner;
        play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        pass(&mut g);
        play(&mut g, |a| a.corp_score == Some(0));
        assert_eq!(
            (g.side, g.phase, g.passed),
            (Side::Corp, Phase::Initiation, false)
        );
        assert!(g.run.as_ref().unwrap().no_success);
        let slots = |g: &Game| {
            menu(g)
                .iter()
                .filter_map(|a| a.corp_score)
                .collect::<Vec<_>>()
        };
        assert_eq!(slots(&g), [1]);
        g.serial += 2;
        assert_eq!(slots(&g), [0, 1]);
        play(&mut g, |a| a.corp_score == Some(0));
        g.serial += 2;
        assert_eq!(slots(&g), [1]);
    }

    #[test]
    fn monopoly_suppresses_hannahs_tag_even_if_the_runner_jacks_out() {
        let mut g = test_game(Side::Runner, &["hannah_wheels_pilintra"], 4, 10);
        grant(&mut g);
        play(&mut g, |a| a.kind == "play");
        pass(&mut g);
        pass(&mut g);
        let mut corp = test_game(Side::Corp, &["regolith_mining_license"], 3, 7);
        play(&mut corp, |a| a.kind == "play" && a.server == Some("new"));
        g.servers = corp.servers;
        play(&mut g, |a| a.ability_mode == Some("run"));
        play(&mut g, |a| a.mode == Some("remote1"));
        pass(&mut g);
        for prevent in [false, true] {
            let mut branch = g.clone();
            if prevent {
                play(&mut branch, |a| a.corp_score == Some(0));
            }
            for _ in 0..4 {
                if branch.phase == Phase::Jack {
                    break;
                }
                pass(&mut branch);
            }
            play(&mut branch, |a| a.kind == "jack-out");
            assert_eq!(branch.tags, u8::from(!prevent));
        }
    }

    #[test]
    fn a_prevented_success_still_finishes_the_breach_without_a_corp_stop() {
        let mut g = test_game(Side::Runner, &["shred"], 4, 10);
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        grant(&mut g);
        play(&mut g, |a| a.kind == "play");
        play(&mut g, |a| a.mode == Some("hq"));
        pass(&mut g);
        play(&mut g, |a| a.corp_score == Some(0));
        for _ in 0..8 {
            if g.phase == Phase::Access {
                break;
            }
            pass(&mut g);
        }
        assert_eq!(g.phase, Phase::Access);
        let run = g.run.as_ref().unwrap();
        assert!(run.no_success && !run.successful && !run.shred_used);
        play(&mut g, |a| a.access == Some("leave"));
        assert!(g.run.is_none());
        assert!(!g.success && !g.rig.hq_success());
        assert_eq!(g.deal.corp.hand.len(), 1);
        assert_eq!(g.discard[1].last().copied(), id("shred").ok());
    }

    #[test]
    fn monopoly_preserves_docklands_first_breach_and_a_later_hq_success() {
        let mut g = test_game(Side::Runner, &["docklands_pass"], 4, 10);
        g.deal.corp.hand = vec![id("hedge_fund").unwrap(); 3];
        grant(&mut g);
        play(&mut g, |a| a.kind == "play");
        pass(&mut g);
        pass(&mut g);
        for (prevent, total) in [(true, 2), (false, 1)] {
            play(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
            pass(&mut g);
            if prevent {
                play(&mut g, |a| a.corp_score == Some(0));
            }
            for _ in 0..8 {
                if g.phase == Phase::Access {
                    break;
                }
                pass(&mut g);
            }
            assert_eq!(g.phase, Phase::Access);
            let r = g.run.as_ref().unwrap();
            assert_eq!((r.successful, r.total), (!prevent, total));
            assert_eq!((g.success, g.rig.hq_success()), (!prevent, !prevent));
            for _ in 0..total {
                play(&mut g, |a| a.access == Some("leave"));
            }
            pass(&mut g);
            pass(&mut g);
        }
    }
}
