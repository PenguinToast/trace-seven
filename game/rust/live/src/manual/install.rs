//! Resolve the actor's public handles against the original row. The rules
//! engine validates the ordered physical copies and commits the whole plan.
use super::*;
use std::collections::HashMap;
use trace7_rules::{Result, Uid};

const INVALID: &str = "Invalid install plan";

impl ManualMatch {
    pub fn apply_install(
        &mut self,
        seat: Side,
        generation: u64,
        index: usize,
        ids: &[String],
    ) -> Result<()> {
        if generation != self.revision() {
            return Err(INVALID);
        }
        let first = self.menu(seat).get(index).ok_or(INVALID)?;
        let order = self.install_removals(seat, first, ids)?;
        self.point.select(index, Selection::Install(order))
    }

    pub fn check_install(&self, seat: Side, index: usize, ids: &[String]) -> Result<()> {
        let first = self.menu(seat).get(index).ok_or(INVALID)?;
        let order = self.install_removals(seat, first, ids)?;
        self.trusted_game().check_install_plan(first, &order)
    }

    fn install_removals(&self, seat: Side, first: &Action, ids: &[String]) -> Result<Vec<Uid>> {
        match seat {
            Side::Runner => self.resolve_removals(self.trusted_game().rig.iter(), ids),
            Side::Corp => {
                let (uid, site, _) = self.trusted_game().server_install(first).ok_or(INVALID)?;
                self.server_removals(uid, site, ids)
            }
        }
    }

    fn resolve_removals<'a>(
        &self,
        row: impl Iterator<Item = &'a Piece>,
        ids: &[String],
    ) -> Result<Vec<Uid>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut available = row
            .map(|p| (self.trusted_game().handle(p), p.uid))
            .collect::<HashMap<_, _>>();
        if ids.len() > available.len() {
            return Err(INVALID);
        }
        ids.iter()
            .map(|id| available.remove(id).ok_or(INVALID))
            .collect()
    }

    /// Playback and live commitments agree on the same physical copies.
    pub fn server_removals(&self, uid: Uid, server: &str, ids: &[String]) -> Result<Vec<Uid>> {
        let row = self
            .trusted_game()
            .installation_addresses(uid, server)
            .ok_or(INVALID)?;
        self.resolve_removals(row, ids)
    }

    pub fn server_install<'a>(&'a self, first: &'a Action) -> Option<(Uid, &'a str, i16)> {
        self.trusted_game().server_install(first)
    }
}

#[cfg(all(test, feature = "checkpoint"))]
mod reviews;

#[cfg(test)]
mod tests {
    use super::super::tests::starter;
    use super::*;
    use Side::{Corp, Runner};
    use trace7_rules::{run::Window, runner::Choice};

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
                "costsByRemoval":[0,0,0], "inwardFrom":m.game.uid(copies[1])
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
    fn an_untrashable_second_layer_rolls_back_the_inward_install_and_its_firing_sequence() {
        let (mut m, i, [inner, bran, next]) = inward();
        let ice = &mut m.game.server_mut("rd").unwrap().ice[0];
        ice.id = id("architect").unwrap();
        ice.rezzed = true;
        let selected = [m.game.uid(bran), m.game.uid(inner)];
        m.begin_recording();
        let before = m.clone();
        // A script may still name both copies after Architect was rezzed.
        // Reject it before committing to the installation or its first trash.
        assert_eq!(m.check_install(Corp, i, &selected), Err(INVALID));
        assert_eq!(
            m.apply_install(Corp, m.revision(), i, &selected),
            Err(INVALID)
        );
        assert_eq!(m.revision(), before.revision());
        assert_eq!(m.menu(Corp), before.menu(Corp));
        assert_eq!(m.game.activity(), before.game.activity());
        assert_eq!(
            serde_json::to_value(&m.game).unwrap(),
            serde_json::to_value(&before.game).unwrap()
        );
        // The ordinary prompt can still keep both layers or replace Bran.
        let mut ordinary = before;
        ordinary.apply(Corp, ordinary.revision(), i).unwrap();
        assert_eq!(
            ordinary.menu(Corp),
            [Action::Select(bran), Action::Answer(false)]
        );
        play(&mut ordinary, Action::Select(bran));
        m.check_install(Corp, i, &[]).unwrap();
        m.check_install(Corp, i, &selected[..1]).unwrap();
        m.apply_install(Corp, m.revision(), i, &selected[..1])
            .unwrap();
        for branch in [&m, &ordinary] {
            let ice = &branch.game.server("rd").unwrap().ice;
            assert_eq!(ice.iter().map(|p| p.uid).collect::<Vec<_>>(), [inner, next]);
            assert!(ice[0].rezzed && !ice[1].rezzed);
            assert_eq!(branch.game.run.as_ref().unwrap().phase, Window::Movement);
        }
        assert_eq!(m.menu, ordinary.menu);
    }

    #[test]
    fn a_hosted_asset_has_a_replay_address_but_cannot_be_replaced_separately() {
        let mut m = starter("hosted-replacement");
        let g = &mut m.game;
        g.side = Corp;
        g.active = Corp;
        g.phase = Phase::Action;
        g.corp.clicks = 3;
        g.corp.hand[0].id = id("red_herrings").unwrap();
        let incoming = g.corp.hand[0].uid;
        let mut host = g.corp.deck.pop().unwrap();
        host.id = id("worlds_plaza").unwrap();
        host.rezzed = true;
        let mut child = g.corp.deck.pop().unwrap();
        child.id = id("spin_doctor").unwrap();
        child.host = Some(host.uid);
        let (plaza, asset) = (host.uid, child.uid);
        let selected = [g.handle(&host), g.handle(&child)];
        g.servers.push(trace7_rules::Server {
            id: "remote1".into(),
            root: vec![host, child],
            ice: vec![],
        });
        g.next_remote = 2;
        m.menu = g.actions();
        let i = m.menu(Corp).iter().position(|action| matches!(
            action, Action::Install { uid, server: Some(site), .. } if *uid == incoming && site == "remote1"
        )).unwrap();
        assert_eq!(
            m.server_removals(incoming, "remote1", &selected).unwrap(),
            [plaza, asset]
        );
        let before = serde_json::to_value(&m.game).unwrap();
        for invalid in [&selected[1..], &selected[..]] {
            assert_eq!(m.check_install(Corp, i, invalid), Err(INVALID));
            assert_eq!(
                m.apply_install(Corp, m.revision(), i, invalid),
                Err(INVALID)
            );
            assert_eq!(serde_json::to_value(&m.game).unwrap(), before);
        }
        let mut ordinary = m.clone();
        ordinary.apply(Corp, ordinary.revision(), i).unwrap();
        assert_eq!(
            ordinary.menu(Corp),
            [Action::Select(plaza), Action::Answer(false)]
        );
        play(&mut ordinary, Action::Select(plaza));
        m.check_install(Corp, i, &selected[..1]).unwrap();
        m.apply_install(Corp, m.revision(), i, &selected[..1])
            .unwrap();
        for branch in [&m, &ordinary] {
            let root = &branch.game.server("remote1").unwrap().root;
            assert_eq!(root.iter().map(|p| p.uid).collect::<Vec<_>>(), [incoming]);
            for uid in [plaza, asset] {
                assert_eq!(
                    branch
                        .game
                        .corp
                        .discard
                        .iter()
                        .filter(|p| p.uid == uid)
                        .count(),
                    1
                );
            }
            assert_eq!(branch.game.corp.clicks, 2);
        }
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
            assert_eq!(m.check_install(Corp, index, &bad), Err(INVALID));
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
            assert_eq!(protected.check_install(Corp, index, unquoted), Err(INVALID));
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
