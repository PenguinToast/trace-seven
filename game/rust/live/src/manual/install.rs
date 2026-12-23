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
            ..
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

    fn replacement_row(&self, uid: u32, server: &str) -> Result<&[Piece]> {
        let site = self.game.server(server).ok_or(INVALID)?;
        let incoming = self.game.piece(uid).ok_or(INVALID)?.id.card();
        Ok(if incoming.kind == Kind::Ice {
            &site.ice
        } else {
            &site.root
        })
    }

    /// Resolve the actor's handles against the original row. Playback and
    /// live commitments must agree on which physical copies were chosen.
    pub fn server_removals(&self, uid: u32, server: &str, ids: &[String]) -> Result<Vec<u32>> {
        let row = self.replacement_row(uid, server)?;
        if row.is_empty() || ids.len() > row.len() {
            return Err(INVALID);
        }
        let mut available = row
            .iter()
            .map(|p| (self.game.handle(p), p.uid))
            .collect::<HashMap<_, _>>();
        ids.iter()
            .map(|id| available.remove(id).ok_or(INVALID))
            .collect()
    }

    /// A paid action, an effect with a fixed site and an inward placement
    /// all select the same underlying row for replacement.
    pub fn server_install<'a>(&'a self, first: &'a Action) -> Option<(u32, &'a str, i16)> {
        match first {
            Action::Install {
                uid,
                server: Some(site),
                cost,
            } => Some((*uid, site, *cost)),
            Action::Select(uid) => {
                let (site, price) = self.game.fixed_ice_install()?;
                Some((*uid, site, price))
            }
            Action::Encounter(trace7_rules::run::Choice::InstallIce(uid)) => {
                let (site, _) = self.game.inward_ice_install()?;
                Some((*uid, site, 0))
            }
            _ => None,
        }
    }

    fn replace_server(&mut self, first: &Action, index: usize, ids: &[String]) -> Result<()> {
        let (uid, site, cost) = self.server_install(first).ok_or(INVALID)?;
        // A direct install may be legal while its bulk review is not.
        // In particular, the row itself can be the only source of funding.
        let required = if matches!(first, Action::Install { .. }) {
            let incoming = self.game.piece(uid).ok_or(INVALID)?;
            let terms = self.game.server_placement(incoming, site, cost);
            let quote = terms.server.ok_or(INVALID)?;
            if ids.len() < quote.minimum as usize {
                return Err(INVALID);
            }
            terms.replaces
        } else {
            // Fixed and inward placements install only ice, which never
            // displaces a mandatory root occupant.
            Vec::new()
        };
        let server = site.to_owned();
        let row = self.replacement_row(uid, &server)?;
        let order = self.server_removals(uid, &server, ids)?;
        if !required.iter().all(|u| order.contains(u)) {
            return Err(INVALID);
        }
        let mandatory_only = required.len() == row.iter().filter(|p| p.host.is_none()).count();
        if mandatory_only && order.len() != required.len() {
            return Err(INVALID);
        }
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
        let mut optional = order
            .into_iter()
            .filter(|u| !required.contains(u))
            .collect::<Vec<_>>();
        // Every voluntary removal must be an offered choice. Knowing an
        // installed handle does not authorize trashing a protected card.
        let mut available = self
            .menu
            .iter()
            .filter_map(|action| match action {
                Action::Select(uid) => Some(*uid),
                _ => None,
            })
            .collect::<std::collections::HashSet<_>>();
        if !optional.iter().all(|uid| available.remove(uid)) {
            return Err(INVALID);
        }
        // The last selection finalizes a depleted row and waives any
        // outer-layer charge. A separate Keep would still quote the tax.
        let finish = if available.is_empty() {
            Action::Select(optional.pop().ok_or(INVALID)?)
        } else {
            Action::Answer(false)
        };
        plan.selected.extend(optional);
        self.commit_replacements(finish)
    }

    fn commit_replacements(&mut self, action: Action) -> Result<()> {
        self.menu = self.game.apply_and_offer(action)?;
        self.revision = self.game.generation;
        Ok(())
    }
}

#[cfg(all(test, feature = "checkpoint"))]
mod reviews;

#[cfg(test)]
mod tests {
    use super::super::tests::starter;
    use super::*;
    use Side::{Corp, Runner};
    use trace7_rules::{Uid, run::Window};

    fn play(m: &mut ManualMatch, action: Action) {
        let i = m
            .menu
            .iter()
            .position(|a| *a == action)
            .unwrap_or_else(|| panic!("missing {action:?} in {:?}", m.menu));
        m.begin_recording();
        m.apply(m.game.side, m.revision(), i).unwrap();
    }

    fn through(m: &mut ManualMatch, window: Option<Window>) {
        for _ in 0..16 {
            if m.game.run.as_ref().map(|r| r.phase) == window {
                return;
            }
            play(m, Action::Continue);
        }
        panic!("did not reach {window:?}");
    }

    /// tests/engine/serverInstall.test.ts. Use the actor's original public
    /// handles to replace layers, including the ice firing the instruction.
    fn inward() -> (ManualMatch, usize, [Uid; 3]) {
        let mut m = starter("inward-replacement");
        let g = &mut m.game;
        g.side = Runner;
        g.active = Runner;
        g.phase = Phase::Action;
        g.turn = 1;
        g.serial = 2;
        g.runner.clicks = 4;
        let mut card = |print| {
            let mut p = g.corp.deck.pop().unwrap();
            p.id = id(print).unwrap();
            p
        };
        let inner = card("ping");
        let mut bran = card("bran_1_0");
        bran.rezzed = true;
        let next = card("diviner");
        let copies = [inner.uid, bran.uid, next.uid];
        g.server_mut("rd").unwrap().ice.extend([inner, bran]);
        g.corp.discard.push(next);
        m.menu = g.actions();
        play(&mut m, Action::Run("rd".into()));
        through(&mut m, Some(Window::InwardInstall));
        let choice = Action::Encounter(RunChoice::InstallIce(copies[2]));
        let i = m.menu(Corp).iter().position(|a| *a == choice).unwrap();
        assert_eq!(m.server_install(&choice), Some((copies[2], "rd", 0)));
        assert_eq!(
            m.view(Corp).unwrap()["actions"][i]["serverInstall"],
            serde_json::json!({
                "server":"rd", "zone":"ice", "cost":0, "minimum":0,
                "inwardFrom":m.game.uid(copies[1])
            })
        );
        (m, i, copies)
    }

    #[test]
    fn keeping_every_layer_installs_inward_and_fires_the_next_arrow() {
        let (mut m, i, [inner, bran, next]) = inward();
        let credits = m.game.corp.credits;
        m.begin_recording();
        m.apply_install(Corp, m.revision(), i, &[]).unwrap();
        through(&mut m, None);
        let ice = &m.game.server("rd").unwrap().ice;
        assert_eq!(
            ice.iter().map(|p| p.uid).collect::<Vec<_>>(),
            [inner, next, bran]
        );
        assert_eq!(m.game.corp.credits, credits);
        assert!(m.game.run.is_none());
    }

    #[test]
    fn replacing_the_firing_ice_skips_its_other_arrows_and_keeps_the_new_copy_private() {
        let (mut m, i, [inner, bran, next]) = inward();
        let waiting = m.view(Runner).unwrap()["cascades"][0].clone();
        let private = m.game.uid(next);
        let remove = [m.game.uid(bran), m.game.uid(inner)];
        m.begin_recording();
        m.apply_install(Corp, m.revision(), i, &remove).unwrap();
        let closed = m.view(Runner).unwrap()["cascades"][0].clone();
        assert!(waiting["seq"].is_number());
        assert_eq!(closed["seq"], waiting["seq"]);
        assert_eq!(closed["ice"], waiting["ice"]);
        assert_eq!(closed["ice"]["id"], "bran_1_0");
        let statuses = closed["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["status"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(statuses, ["fired", "skipped", "skipped"]);
        let feedback = serde_json::to_string(&[waiting, closed]).unwrap();
        assert!(!feedback.contains(&private) && !feedback.contains("diviner"));
        let r = m.game.run.as_ref().unwrap();
        assert_eq!((r.phase, r.position), (Window::Movement, 2));
        let ice = &m.game.server("rd").unwrap().ice;
        assert_eq!(ice.iter().map(|p| p.uid).collect::<Vec<_>>(), [next]);
        through(&mut m, Some(Window::ApproachIce));
        let r = m.game.run.as_ref().unwrap();
        assert_eq!((r.ice, r.position), (Some(next), 1));
    }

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
        // A protected defender withholds the bulk review entirely. The
        // ordinary picker still allows removing the other defender.
        let mut protected = m.clone();
        let first = &mut protected.game.server_mut("hq").unwrap().ice[0];
        first.id = id("architect").unwrap();
        first.rezzed = true;
        protected.menu = protected.game.actions();
        let before_protected = protected.view(Corp);
        assert!(before_protected.as_ref().unwrap()["actions"][index]["serverInstall"].is_null());
        for unquoted in [&ids[..1], &ids[1..]] {
            assert_eq!(
                protected.apply_install(Corp, 0, index, unquoted),
                Err(INVALID)
            );
            assert_eq!(protected.view(Corp), before_protected);
            assert_eq!(protected.revision(), 0);
        }
        let removable = protected.game.server("hq").unwrap().ice[1].uid;
        protected.apply(Corp, 0, index).unwrap();
        assert_eq!(protected.menu(Corp), [Action::Select(removable)]);
        play(&mut protected, Action::Select(removable));
        assert!(protected.game.server("hq").unwrap().ice[0].rezzed);
        assert_eq!(protected.game.server("hq").unwrap().ice[1].uid, incoming);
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
