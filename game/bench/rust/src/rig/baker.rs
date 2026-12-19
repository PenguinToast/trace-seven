//! Baker redirects inside the central server's ice after approach priority
//! and before the attacked server's successful-run checks.
use super::{Action, Game, credits};
use crate::reactions::{self, BeforeApproach, Source, Window, triggers};
use credits::Purpose::StealthProgram;

pub(crate) fn listen(g: &Game, w: &mut Window) -> Result<(), &'static str> {
    let run = g.run.as_ref().ok_or("Missing approach")?;
    if let Some(origin) = run.approach_source {
        if triggers(origin.id).on_before_approach != Some(BeforeApproach::Baker) {
            return Err("Unknown beforeApproach program");
        }
        if run.server == "archives" && credits::money(g, StealthProgram) >= 1 {
            let source = match origin.target.slot(g) {
                Some(slot) => Source::rig(g, slot)?,
                None => Source::delayed_heap(origin.id, origin.heap),
            };
            w.push(source, "beforeApproach", |g, _| {
                g.rig.baker = Some("archives");
                Ok(())
            });
        }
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
        out.extend(["stay", "hq", "rd"].map(|mode| Action {
            mode: Some(mode),
            purpose: Some("targetServer"),
            ..choice
        }));
    }
}

pub(super) fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut menu = Vec::new();
    choices(g, &mut menu);
    if !menu.contains(&a) {
        return Err("Invalid Baker choice");
    }
    if a.mode == Some("stay") {
        g.rig.baker = None;
        return reactions::resume(g);
    }
    if let Some(server) = a.mode {
        g.rig.baker = Some(server);
    }
    credits::pay_then(g, StealthProgram, 1, a.contribution, redirect)
}

fn redirect(g: &mut Game) -> Result<(), &'static str> {
    let destination = g.rig.baker.take().ok_or("Missing Baker destination")?;
    g.run.as_mut().ok_or("No active Baker run")?.server = destination;
    reactions::resume(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Side;
    use crate::game::Phase;
    use crate::tensor::focus::Source as Focus;

    fn pick(g: &mut Game, f: impl Fn(&Action) -> bool) {
        let mut menu = Vec::new();
        g.actions(&mut menu);
        let action = menu
            .iter()
            .find(|a| f(a))
            .unwrap_or_else(|| panic!("{menu:?}"));
        g.apply(*action).unwrap();
    }

    fn launched(extra: &[&str], basic: bool) -> Game {
        let cards = [extra, &["baker"]].concat();
        let mut g = crate::menu::test_game(Side::Runner, &cards, 4, 20);
        g.bad_pub = 2;
        for _ in &cards {
            pick(&mut g, |a| a.kind == "play" && a.hand == Some(0));
            if g.phase == Phase::Program {
                pick(&mut g, |a| a.mode == Some("decline"));
            }
            for _ in 0..2 {
                pick(&mut g, |a| a.kind == "continue");
            }
        }
        if basic {
            pick(&mut g, |a| a.kind == "run" && a.server == Some("archives"));
        } else {
            pick(&mut g, |a| {
                a.kind == "ability" && a.rig == Some(cards.len() - 1)
            });
        }
        g
    }

    fn archives(extra: &[&str], basic: bool) -> Game {
        let mut g = launched(extra, basic);
        for _ in 0..7 {
            pick(&mut g, |a| a.kind == "continue");
        }
        g
    }

    #[test]
    fn trashed_run_source_tracks_the_exact_heap_copy_until_it_leaves() {
        let mut g = launched(&["mantle"], false);
        let mut replacement = g.rig.pieces[1].clone();
        let id = replacement.id;
        g.discard[1].extend([id, id]);
        crate::rig::lose_to_corp(&mut g, 1);
        // Another copy takes the original rig slot, then goes to the
        // heap as well. The address changes before the offer is matched.
        replacement.instance += 1;
        g.rig.pieces.push(replacement);
        crate::rig::lose_to_corp(&mut g, 1);
        crate::rig::remove_heap(&mut g, 0);
        for _ in 0..7 {
            pick(&mut g, |a| a.kind == "continue");
        }
        assert_eq!(g.rig.baker, Some("archives"));
        assert_eq!(crate::rig::focus_source(&g), Some(Focus::Heap(1)));
        // Once the question is active the reaction frame also rebases.
        crate::rig::remove_heap(&mut g, 0);
        assert_eq!(crate::rig::focus_source(&g), Some(Focus::Heap(0)));
        crate::rig::remove_heap(&mut g, 0);
        assert_eq!(g.discard[1], [id]);
        assert_eq!(crate::rig::focus_source(&g), None);
        assert_eq!(crate::rig::focus_id(&g), Some(id));
    }

    #[test]
    fn losing_the_initiating_program_keeps_its_offer_and_waits_for_both_payment_rewards() {
        let mut g = launched(&["penumbral_toolkit", "the_twinning"], false);
        let id = g.rig.pieces[2].id;
        crate::rig::lose_to_corp(&mut g, 2);
        assert_eq!(g.rig.run_source, None);
        g.rig.pieces[0].credit = 1;
        let mut broke = g.clone();
        crate::rig::lose_to_corp(&mut broke, 0);
        for branch in [&mut g, &mut broke] {
            for _ in 0..7 {
                pick(branch, |a| a.kind == "continue");
            }
        }
        assert!(broke.run.is_none());
        assert!(reactions::current(&g, "beforeApproach"));
        assert_eq!(crate::rig::focus_id(&g), Some(id));
        assert_eq!(crate::rig::focus(&g), serde_json::json!({"id":"baker"}));
        pick(&mut g, |a| a.mode == Some("rd"));
        assert_eq!(g.run.as_ref().unwrap().server, "archives");
        assert_eq!(crate::effects::run_phase(&g), "approach-server");
        let mut orders = Vec::new();
        g.actions(&mut orders);
        assert_eq!(orders.len(), 2);
        assert_eq!(orders[0].trigger, Some("spendInstalled"));
        assert_eq!(orders[1].trigger, Some("empty"));
        for action in orders {
            let mut branch = g.clone();
            branch.apply(action).unwrap();
            let run = branch.run.as_ref().unwrap();
            assert_eq!((run.server, run.successful), ("rd", true));
            assert_eq!(branch.rig.pieces.len(), 1);
            assert_eq!(branch.rig.pieces[0].power, Some(1));
            assert!(!reactions::resolving(&branch, "beforeApproach"));
        }
    }

    #[test]
    fn redirect_requires_stealth_and_a_run_from_baker() {
        for g in [archives(&[], false), archives(&["mantle"], true)] {
            assert!(g.rig.baker.is_none());
            assert_eq!(g.phase, Phase::Response);
        }
    }

    #[test]
    fn pay_one_stealth_before_success_and_keep_run_credits() {
        let start = archives(&["mantle", "penumbral_toolkit"], false);
        assert_eq!(start.rig.baker, Some("archives"));
        assert_eq!(crate::rig::focus_source(&start), Some(Focus::Rig(2)));
        let mut stay = start.clone();
        pick(&mut stay, |a| a.mode == Some("stay"));
        assert_eq!(stay.phase, Phase::Response);
        assert_eq!(stay.rig.pieces[0].credit, 1);
        for dest in ["hq", "rd"] {
            for n in [0, 1] {
                let mut g = start.clone();
                pick(&mut g, |a| a.mode == Some(dest));
                assert_eq!(g.run.as_ref().unwrap().server, "archives");
                assert!(!g.run.as_ref().unwrap().successful);
                pick(&mut g, |a| a.contribution == Some(n));
                let run = g.run.unwrap();
                assert_eq!(run.server, dest);
                assert!(run.successful);
                assert_eq!(run.credits, 2);
                assert_eq!(g.credits[1], start.credits[1]);
                assert_eq!(g.rig.pieces[0].credit, 1 - n);
                assert_eq!(g.rig.pieces[1].credit, 3 + n);
            }
        }
    }
}
