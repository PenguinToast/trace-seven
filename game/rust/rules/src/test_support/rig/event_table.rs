//! Shared event fixtures. All selections pass through Board's two-seat
//! comparison on both the current position and a restored position.
use super::runner_table::{Pick, Table};
use crate::{Action, Side, Uid, id};

impl Table {
    pub(super) fn event_start(&mut self) {
        let handle = self.b.game.uid(self.source);
        self.b
            .choose(|a| a["kind"] == "play" && a["card"] == handle);
    }
    pub(super) fn event_with(&mut self, required: &[Pick<'_>], optional: &[Pick<'_>]) {
        self.event_start();
        self.finish_with(required, optional);
    }
    pub(super) fn choose_action(&mut self, action: Action) {
        let actions = self.b.game.actions();
        let index = actions
            .iter()
            .position(|a| *a == action)
            .unwrap_or_else(|| panic!("{}: expected {action:?} in {actions:?}", self.print));
        self.b.choose_index(index, None);
    }
    pub(super) fn all_centrals(&mut self) {
        for site in ["hq", "rd", "archives"] {
            self.b.game.this_turn.successful.push(site.into());
        }
    }
    pub(super) fn stack_top(&mut self, print: &str) -> Uid {
        self.top(print, 1);
        self.b.game.player(id(print).unwrap().card().side).deck[0].uid
    }
    pub(super) fn heap_card(&mut self, print: &str) -> Uid {
        let p = self.b.game.create_copy(id(print).unwrap()).unwrap();
        let uid = p.uid;
        self.b.game.runner.discard.insert(0, p);
        uid
    }
    pub(super) fn in_stack(&self, uid: Uid) -> bool {
        self.b.game.runner.deck.iter().any(|p| p.uid == uid)
    }
    pub(super) fn in_archives(&self, uid: Uid) -> bool {
        self.b.game.corp.discard.iter().any(|p| p.uid == uid)
    }
    pub(super) fn removed_source(&self) -> bool {
        self.b
            .game
            .player(Side::Runner)
            .removed
            .iter()
            .any(|p| p.uid == self.source)
    }
    pub(super) fn on_board(&self, uid: Uid) -> bool {
        self.b.game.installed().any(|p| p.uid == uid)
    }
    pub(super) fn deny_rez(&mut self) {
        for _ in 0..40 {
            if self.b.game.run.is_none() {
                return;
            }
            let menu = self.b.offers();
            assert!(menu.iter().all(|a| a["kind"] != "rez"));
            self.b
                .choose(|a| a["kind"] == "continue" || a["access"] == "steal");
        }
        panic!("did not finish the run");
    }
    pub(super) fn choose_rez(&mut self, uid: Uid) {
        let target = self.b.game.uid(uid);
        for _ in 0..25 {
            if let Some(i) = self
                .b
                .offers()
                .iter()
                .position(|a| a["kind"] == "rez" && a["card"] == target)
            {
                self.b.choose_index(i, None);
                return;
            }
            self.b.kind("continue");
        }
        panic!("no rez offered for {target}");
    }
}
