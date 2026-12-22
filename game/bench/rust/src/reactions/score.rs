//! Score conditions are captured before any reaction, including the
//! Runner's. Only prompts and their legal target lists are evaluated later.
use super::{
    Action, Game, Handler, Origin, Phase, Result, ScoreListener, Side, Source, Window, resume,
    triggers,
};
use crate::{
    corp::agendas,
    rig::companions,
    servers::{Installed, roots},
};

pub(crate) fn collect(
    g: &Game,
    window: &mut Window,
    server: &'static str,
    agenda: &Installed,
    first: bool,
) -> Result {
    if triggers(agenda.id).score {
        window.push(
            Source::corp_score(g, g.scored[0].len() - 1)?,
            "score",
            Handler::PrintedScore,
        );
    }

    let older = agenda.serial != g.serial;
    let facts = Conditions {
        server,
        first,
        older,
        unadvanced: older && agenda.extra.last_advance != Some(g.serial),
    };
    facts.add(window, Source::identity(g, Side::Corp))?;
    for (site, _) in roots::rewards::listeners(g) {
        facts.add(window, Source::installed(g, site)?)?;
    }
    // Include the newly scored copy (Salvo Testing). A Runner resource
    // moved by beforeScore is no longer an installed listener.
    for i in 0..g.scored[0].len() {
        facts.add(window, Source::corp_score(g, i)?)?;
    }
    runner(g, window, older)
}

pub(crate) fn runner(g: &Game, window: &mut Window, older: bool) -> Result {
    let facts = Conditions {
        older,
        ..Default::default()
    };
    facts.add(window, Source::identity(g, Side::Runner))?;
    for (i, _) in g.rig.active(g.serial) {
        facts.add(window, Source::rig(g, i)?)?;
    }
    Ok(())
}

#[derive(Default)]
struct Conditions {
    server: &'static str,
    first: bool,
    older: bool,
    unadvanced: bool,
}

impl Conditions {
    fn add(&self, window: &mut Window, source: Source) -> Result {
        use ScoreListener::*;
        let Some(rule) = triggers(source.id).on_score else {
            return Ok(());
        };
        let identity = source.origin == Origin::Identity;
        let scored = matches!(source.origin, Origin::CorpScore(_));
        let rig = matches!(source.origin, Origin::Rig(_));
        let (ice, root, here) = match source.origin {
            Origin::Board { site, .. } => (site.1, !site.1, site.0 == self.server),
            _ => (false, false, false),
        };
        let (valid_origin, matched, run): (bool, bool, Handler) = match rule {
            Precision => (identity, true, Handler::ScorePrecision),
            Poetri => (identity, true, Handler::ScorePoetri),
            Issuaq => (identity, self.unadvanced, Handler::ScoreIssuaq),
            Salvo => (scored, true, Handler::ScoreSalvo),
            Lamplighter => (ice, here, Handler::ScoreLamplighter),
            Phat => (root, self.first, Handler::ScorePhat),
            RedRoom => (root, self.first, Handler::ScorePower),
            Perfect => (root, here, Handler::ScorePower),
            Djupstad => (root, here, Handler::ScoreDjupstad),
            Malapert => (root, here, Handler::ScoreMalapert),
            Tucana => (root, here, Handler::ScoreTucana),
            Magistrate => (root, true, Handler::ScoreMagistrate),
            Vera => (root, true, Handler::ScoreVera),
            Powers => (root, true, Handler::ScorePowers),
            Tao => (identity, true, Handler::ScoreTao),
            Word => (rig || scored, rig && self.older, Handler::ScoreWord),
            Marrow => (rig, true, Handler::ScoreMarrow),
            Nanuq | Daeg => (rig, true, Handler::ScoreCompanion),
            Hermes | Pantograph => (rig, true, Handler::ScoreRunnerOffer),
        };
        if !valid_origin {
            return Err("Invalid score listener origin");
        }
        if matched {
            window.push(source, "score", run);
        }
        Ok(())
    }
}

pub(crate) fn on_score_companion(g: &mut Game, a: Action) -> Result {
    companions::score_or_steal(g, slot(a)?, Phase::Trigger);
    after_rig(g)
}

pub(crate) fn on_score_runner_offer(g: &mut Game, a: Action) -> Result {
    agendas::runner_score_offer(g, slot(a)?)?;
    after_rig(g)
}

pub(crate) fn on_score_tao(g: &mut Game, _: Action) -> Result {
    if crate::identity::tao::offer(g, None) {
        return Ok(());
    }
    resume(g)
}

pub(crate) fn on_score_word(g: &mut Game, a: Action) -> Result {
    companions::word(g, slot(a)?)?;
    after_rig(g)
}

fn slot(a: Action) -> Result<usize> {
    a.rig.ok_or("Missing Runner score listener")
}

fn after_rig(g: &mut Game) -> Result {
    if g.phase == Phase::Trigger {
        return resume(g);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game};

    fn menu(g: &Game) -> Vec<Action> {
        let mut options = vec![];
        g.actions(&mut options);
        options
    }

    fn play(g: &mut Game, kind: &str) {
        let a = menu(g).into_iter().find(|a| a.kind == kind).unwrap();
        g.apply(a).unwrap();
    }

    #[test]
    fn issuaq_and_word_share_install_age_but_only_issuaq_checks_advancement() {
        let mut runner = test_game(Side::Runner, &[companions::WORD], 4, 10);
        play(&mut runner, "play");
        let mut g = test_game(Side::Corp, &["offworld_office"], 3, 10);
        g.identities[0] = id("issuaq_adaptics_sustaining_diversity").unwrap();
        play(&mut g, "play");
        g.rig = runner.rig;
        g.serial += 2;
        g.points[0] = i16::from(g.goals[0]) - 3;
        let grip = g.deal.runner.hand.len();
        let funds = g.credits;

        let mut advanced = g.clone();
        advanced.servers.sites[3].root[0].advancement = 3;
        play(&mut advanced, "continue");
        play(&mut advanced, "continue");
        play(&mut advanced, "advance");
        play(&mut advanced, "score");
        assert!(advanced.winner.is_none());
        assert_eq!(advanced.goals[0], g.goals[0]);
        assert_eq!(advanced.credits, [funds[0] + 6, funds[1] + 4]);
        assert_eq!(advanced.deal.runner.hand.len(), grip + 1);
        assert!(advanced.rig.pieces.is_empty());

        g.servers.sites[3].root[0].advancement = 4;
        play(&mut g, "score");
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].corp_score, Some(0));
        assert_eq!(order[1].id, Some(g.identities[0]));
        for first in order {
            let mut branch = g.clone();
            branch.apply(first).unwrap();
            // Lowering the goal wins immediately. The pending Runner
            // reaction must never pay out or draw a card after victory.
            assert_eq!(branch.winner, Some(Side::Corp));
            assert_eq!(
                branch.credits[0],
                funds[0] + if first.corp_score.is_some() { 7 } else { 0 }
            );
            assert_eq!(branch.credits[1], funds[1]);
            assert_eq!(branch.deal.runner.hand.len(), grip);
            assert_eq!(branch.rig.pieces.len(), 1);
        }
    }
}
