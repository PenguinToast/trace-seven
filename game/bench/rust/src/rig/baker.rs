//! Baker redirects inside the central server's ice after approach priority
//! and before the attacked server's successful-run checks.
use super::{Action, Game, Phase, card, credits};
use credits::Purpose::StealthProgram;

pub(crate) fn before_approach(g: &mut Game) -> Result<(), &'static str> {
    let source = g.rig.run_source.and_then(|i| g.rig.pieces.get(i));
    if g.run.as_ref().is_some_and(|r| r.server == "archives")
        && source.is_some_and(|p| card(p.id).id == "baker")
        && credits::money(g, StealthProgram) >= 1
    {
        g.rig.baker = Some("archives");
        g.phase = Phase::RigChoice;
        return Ok(());
    }
    crate::run::breach(g)
}

pub(super) fn choices(g: &Game, out: &mut Vec<Action>) {
    let choice = Action {
        kind: "choice",
        ..Default::default()
    };
    if !g.rig.spend_order.is_empty() {
        out.extend(credits::triggers(g));
    } else if g.rig.funding.is_some() {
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
    if !g.rig.spend_order.is_empty() {
        if !credits::ordered(g, a.rig.ok_or("Missing Baker spend trigger")?)? {
            return Ok(());
        }
    } else if a.mode != Some("stay") {
        if let Some(server) = a.mode {
            g.rig.baker = Some(server);
        }
        if !credits::pay(g, StealthProgram, 1, a.contribution)? || !g.rig.spend_order.is_empty() {
            return Ok(());
        }
    }
    let destination = g.rig.baker.take().ok_or("Missing Baker destination")?;
    g.run.as_mut().ok_or("No active Baker run")?.server = destination;
    g.phase = Phase::ApproachServer;
    crate::run::breach(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Side;

    fn pick(g: &mut Game, f: impl Fn(&Action) -> bool) {
        let mut menu = Vec::new();
        g.actions(&mut menu);
        let action = menu
            .iter()
            .find(|a| f(a))
            .unwrap_or_else(|| panic!("{menu:?}"));
        g.apply(*action).unwrap();
    }

    fn archives(extra: &[&str], basic: bool) -> Game {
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
        for _ in 0..7 {
            pick(&mut g, |a| a.kind == "continue");
        }
        g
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
