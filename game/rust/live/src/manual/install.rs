//! Resolve a bulk replacement on a private copy. Use the same pending
//! installation and final price checks as one-at-a-time selections.
use super::*;
use std::collections::HashMap;
use trace7_rules::{
    Result,
    runner::{Choice, Pending},
};

const INVALID: &str = "Invalid install plan";

impl ManualMatch {
    pub fn apply_install(
        &mut self,
        seat: Side,
        generation: u64,
        index: usize,
        ids: &[String],
    ) -> Result<()> {
        if seat != self.game.side || generation != self.revision {
            return Err(INVALID);
        }
        let first = self.menu(seat).get(index).ok_or(INVALID)?;
        let mut next = self.clone();
        match seat {
            Side::Runner => next.replace_programs(first, ids)?,
            Side::Corp => next.replace_server(first, index, ids)?,
        }
        *self = next;
        Ok(())
    }

    fn replace_programs(&mut self, first: &Action, ids: &[String]) -> Result<()> {
        let Some(Pending::Memory {
            incoming,
            replacing,
        }) = &self.game.runner_pending
        else {
            return Err(INVALID);
        };
        if !replacing.is_empty() || ids.len() > self.menu.len() {
            return Err(INVALID);
        }
        let mut available = self
            .menu
            .iter()
            .filter_map(|action| match action {
                Action::Runner(Choice::Replace(uid)) if Some(*uid) != incoming.host => {
                    Some((self.game.uid(*uid), *uid))
                }
                _ => None,
            })
            .collect::<HashMap<_, _>>();
        let order = ids
            .iter()
            .map(|id| available.remove(id).ok_or(INVALID))
            .collect::<Result<Vec<_>>>()?;
        let expected = order.first().copied().map_or(Choice::Keep, Choice::Replace);
        if *first != Action::Runner(expected) {
            return Err(INVALID);
        }
        // Resolve once, even if memory would be sufficient after the first
        // replacement. The ordinary Keep path checks both memory and funding.
        let Some(Pending::Memory { replacing, .. }) = &mut self.game.runner_pending else {
            return Err(INVALID);
        };
        *replacing = order;
        self.commit_replacements(Action::Runner(Choice::Keep))
    }

    fn replace_server(&mut self, first: &Action, index: usize, ids: &[String]) -> Result<()> {
        let (uid, server) = match first {
            Action::Install {
                uid,
                server: Some(server),
                ..
            } => (*uid, server.clone()),
            Action::Encounter(trace7_rules::run::Choice::InstallIce(uid)) => {
                let run = self
                    .game
                    .run
                    .as_ref()
                    .filter(|r| r.ice.is_some())
                    .ok_or(INVALID)?;
                (*uid, run.server.clone())
            }
            _ => return Err(INVALID),
        };
        let site = self.game.server(&server).ok_or(INVALID)?;
        let incoming = self.game.piece(uid).ok_or(INVALID)?.id.card();
        let row = if incoming.kind == Kind::Ice {
            &site.ice
        } else {
            &site.root
        };
        if row.is_empty() || ids.len() > row.len() {
            return Err(INVALID);
        }
        let mut available = row
            .iter()
            .map(|p| (self.game.handle(p), p.uid))
            .collect::<HashMap<_, _>>();
        let order = ids
            .iter()
            .map(|id| available.remove(id).ok_or(INVALID))
            .collect::<Result<Vec<_>>>()?;
        let required = row
            .iter()
            .filter(|old| trace7_rules::Replacement::required(incoming, old.id.card()))
            .map(|old| old.uid)
            .collect::<Vec<_>>();
        if !required.iter().all(|u| order.contains(u)) {
            return Err(INVALID);
        }
        let mandatory_only = required.len() == row.len();
        self.apply(Side::Corp, self.revision, index)?;
        // A row consisting entirely of mandatory replacements was already
        // committed by the install action. Never answer a later trigger.
        if mandatory_only {
            return Ok(());
        }
        let plan = self.game.replacement.as_mut().ok_or(INVALID)?;
        if plan.uid != uid || plan.server != server || plan.selected != required {
            return Err(INVALID);
        }
        plan.selected
            .extend(order.into_iter().filter(|u| !required.contains(u)));
        self.commit_replacements(Action::Answer(false))
    }

    fn commit_replacements(&mut self, action: Action) -> Result<()> {
        self.menu = self.game.apply_and_offer(action)?;
        self.revision = self.game.generation;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::starter;
    use super::*;
    use Side::{Corp, Runner};

    #[test]
    fn replacing_ice_checks_the_whole_selection_before_spending_the_click() {
        let mut m = starter("replacement-ice");
        let g = &mut m.game;
        g.side = Corp;
        g.active = Corp;
        g.phase = Phase::Action;
        g.corp.clicks = 2;
        g.corp.credits = 1;
        let mut ids = Vec::new();
        for _ in 0..2 {
            let mut ice = g.corp.deck.pop().unwrap();
            ice.id = id("tithe").unwrap();
            ids.push(g.handle(&ice));
            g.server_mut("hq").unwrap().ice.push(ice);
        }
        g.corp.hand[0].id = id("bran_1_0").unwrap();
        let incoming = g.corp.hand[0].uid;
        m.menu = g.actions();
        let index=m.menu.iter().position(|a| matches!(a, Action::Install {uid, server:Some(s),..} if *uid==incoming && s=="hq")).unwrap();
        let before = m.view(Corp);
        for bad in [
            vec![],
            vec![ids[0].clone(); 2],
            vec![ids[0].clone(), "other-row".into()],
        ] {
            assert!(m.apply_install(Corp, 0, index, &bad).is_err());
            assert_eq!(m.view(Corp), before);
        }
        m.apply_install(Corp, 0, index, &ids[1..]).unwrap();
        let ice = &m.game.server("hq").unwrap().ice;
        assert_eq!(ice.len(), 2);
        assert_eq!(ice[1].uid, incoming);
        assert_eq!(m.game.corp.credits, 0);
        assert_eq!(m.game.corp.clicks, 1);
        assert!(!m.game.corp.discard[0].faceup);
    }

    #[test]
    fn voluntary_program_plan_is_signed_by_its_first_replacement_and_keeps_the_selected_order() {
        let mut m = starter("replacement-program");
        let g = &mut m.game;
        g.side = Runner;
        g.active = Runner;
        g.phase = Phase::Action;
        g.runner.clicks = 4;
        g.runner.credits = 5;
        for print in ["buzzsaw", "unity"] {
            let mut old = g.runner.deck.pop().unwrap();
            old.id = id(print).unwrap();
            old.faceup = true;
            g.rig.push(old);
        }
        g.runner.hand[0].id = id("cleaver").unwrap();
        let incoming = g.runner.hand[0].uid;
        m.menu = g.actions();
        let install = m
            .menu
            .iter()
            .position(|a| matches!(a,Action::Install{uid,..} if *uid==incoming))
            .unwrap();
        m.apply_review(Runner, 0, install, None).unwrap();
        let ids = m
            .game
            .rig
            .iter()
            .rev()
            .map(|p| m.game.handle(p))
            .collect::<Vec<_>>();
        let index = m
            .menu
            .iter()
            .position(|a| *a == Action::Runner(Choice::Replace(m.game.rig[1].uid)))
            .unwrap();
        let before = m.view(Runner);
        for bad in [vec![], vec![ids[1].clone()], vec![ids[0].clone(); 2]] {
            assert!(m.apply_install(Runner, m.revision(), index, &bad).is_err());
            assert_eq!(m.view(Runner), before);
        }
        m.apply_install(Runner, m.revision(), index, &ids).unwrap();
        assert_eq!(
            m.game
                .runner
                .discard
                .iter()
                .map(|p| p.id.name())
                .collect::<Vec<_>>(),
            ["unity", "buzzsaw"]
        );
        assert_eq!(m.game.rig.len(), 1);
        assert_eq!(m.game.rig[0].uid, incoming);
        assert_eq!(m.game.runner.credits, 2);
        assert_eq!(m.game.runner.clicks, 3);
    }
}
