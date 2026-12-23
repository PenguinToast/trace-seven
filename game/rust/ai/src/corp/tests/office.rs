//! Rig-case fixtures for the Corp pilot. Setup may place a physical card in
//! any zone. Every decision goes through the seat observation and real menu.
use crate::{List, tests::pilot::Pilot};
use std::ops::{Deref, DerefMut};
use trace7_rules::{
    Action, Kind, Phase, Piece, Server,
    Side::{Corp, Runner},
    Uid, id,
    observation::Offer,
};

pub(crate) fn pool(items: &[(&str, u16)]) -> List {
    items
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(name, n)| (id(name).unwrap(), *n))
        .collect()
}

pub(crate) struct Office {
    pilot: Pilot,
    blank: Piece,
}

impl Deref for Office {
    type Target = Pilot;
    fn deref(&self) -> &Self::Target {
        &self.pilot
    }
}
impl DerefMut for Office {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.pilot
    }
}

impl Office {
    pub(crate) fn new() -> Self {
        Self::prepared(Pilot::rig(Corp))
    }
    pub(crate) fn deal(seed: &str, corp: &str, runner: &str) -> Self {
        use crate::tests::pilot::{deck, registered};
        let g = trace7_rules::Game::new(seed, [deck(corp), deck(runner)]).unwrap();
        let mut pilot = Pilot::new(g);
        pilot.own = registered(corp);
        let blank = pilot.game.corp.deck[0].clone();
        Self { pilot, blank }
    }

    /// Follow choices by both seats. Each decision receives only its own
    /// observation and memory, plus an opponent list if authorized by the
    /// scenario. Use Runner registration for its own policy when supplied.
    pub(crate) fn ai_both_until(&mut self, limit: usize, done: impl Fn(&Office) -> bool) {
        let mut runner_memory = crate::Memory::default();
        for _ in 0..limit {
            if done(self) || self.game.winner.is_some() {
                break;
            }
            if self.game.phase == Phase::Response && self.game.can_combine() {
                self.game.combine().unwrap();
                continue;
            }
            let v = self.observe();
            let next = if self.game.side == Corp {
                crate::decide(&v, &self.memory, self.context()).unwrap()
            } else {
                let open = !self.opponent.is_empty();
                crate::decide(
                    &v,
                    &runner_memory,
                    crate::Context {
                        level: self.level,
                        practice: self.practice,
                        own: open.then_some(&self.opponent),
                        opponent: (open && !self.own.is_empty()).then_some(&self.own),
                        roll: self.roll,
                    },
                )
                .unwrap()
            };
            let side = self.game.side;
            let a = self.game.actions()[next.index].clone();
            self.apply(a);
            if side == Corp {
                self.memory = next.memory;
            } else {
                runner_memory = next.memory;
            }
        }
        assert!(
            done(self),
            "state {:?}, winner {:?}, offers {:?}",
            self.game.phase,
            self.game.winner,
            self.game.actions()
        );
    }

    pub(crate) fn prepared(mut pilot: Pilot) -> Self {
        // basics + cardAbilities in the TS pilot includes scoring, rezzes
        // and paid abilities even with no action clicks left.
        pilot.game.phase = Phase::Response;
        pilot.game.combine().unwrap();
        let blank = pilot.game.corp.deck[0].clone();
        Self { pilot, blank }
    }
    pub(crate) fn listed(others: &[(&str, u16)]) -> Self {
        let mut t = Self::new();
        t.game.corp.clicks = 3;
        t.opponent = pool(others);
        t
    }
    pub(crate) fn standard() -> Self {
        Self::listed(&[("sure_gamble", 3)])
    }
    pub(crate) fn identity(&mut self, print: &str) {
        self.game.corp.identity.id = id(print).unwrap();
    }
    pub(crate) fn copy(&mut self, print: &str) -> Piece {
        let mut p = self.blank.clone();
        p.id = id(print).unwrap();
        self.game.rotate(&mut p);
        p.uid = p.handle.try_into().unwrap();
        p
    }
    pub(crate) fn add(&mut self, print: &str) -> Uid {
        let p = self.copy(print);
        let uid = p.uid;
        self.game.player_mut(p.id.card().side).hand.insert(0, p);
        uid
    }
    pub(crate) fn top(&mut self, print: &str) -> Uid {
        let p = self.copy(print);
        let uid = p.uid;
        self.game.player_mut(p.id.card().side).deck.insert(0, p);
        uid
    }
    pub(crate) fn rig(&mut self, print: &str) -> Uid {
        let mut p = self.copy(print);
        assert_eq!(p.id.card().side, Runner);
        p.faceup = true;
        p.installed = self.game.serial;
        let uid = p.uid;
        self.game.rig.push(p);
        uid
    }
    pub(super) fn informant(&mut self) {
        let host = self.rig("kati_jones");
        let mut p = self.copy("mca_informant");
        p.faceup = true;
        p.host = Some(host);
        self.game.hosted.push(p);
    }
    pub(crate) fn put(&mut self, print: &str, destination: &str) -> Uid {
        let mut p = self.copy(print);
        assert_eq!(p.id.card().side, Corp);
        p.installed = self.game.serial;
        p.faceup = p.installs_faceup();
        let uid = p.uid;
        let site = if destination == "new" {
            let name = format!("remote{}", self.game.next_remote);
            self.game.next_remote += 1;
            self.game.servers.push(Server::new(name));
            self.game.servers.last_mut().unwrap()
        } else {
            self.game.server_mut(destination).unwrap()
        };
        if p.id.card().kind == Kind::Ice {
            site.ice.push(p);
        } else {
            site.root.push(p);
        }
        uid
    }
    pub(crate) fn live(&mut self, print: &str, destination: &str) -> Uid {
        let uid = self.put(print, destination);
        let p = self.game.piece_mut(uid).unwrap();
        p.faceup = true;
        p.rezzed = true;
        uid
    }
    pub(crate) fn site(&self, uid: Uid) -> String {
        self.game
            .servers
            .iter()
            .find(|s| s.ice.iter().chain(&s.root).any(|p| p.uid == uid))
            .unwrap_or_else(|| panic!("missing installed copy {uid}"))
            .id
            .clone()
    }
    pub(crate) fn in_hq(&self, uid: Uid) -> bool {
        self.game.corp.hand.iter().any(|p| p.uid == uid)
    }
    pub(crate) fn scored(&self, uid: Uid) -> bool {
        self.game.corp.scored.iter().any(|p| p.uid == uid)
    }
    pub(crate) fn piece(&self, uid: Uid) -> &Piece {
        self.game.piece(uid).unwrap()
    }
    pub(crate) fn handle(&self, uid: Uid) -> Option<String> {
        Some(self.game.uid(uid))
    }
    pub(crate) fn next_turn(&mut self) {
        self.game.turn += 1;
        self.game.serial += 2;
        self.game.corp.clicks = 3;
    }
    pub(crate) fn settle(&mut self) {
        for _ in 0..60 {
            if self.game.winner.is_some() || self.game.phase == Phase::Action {
                return;
            }
            let actions = self.game.actions();
            if self.game.phase == Phase::Response && self.game.can_combine() {
                self.game.combine().unwrap();
            } else if self.game.phase == Phase::Response {
                self.apply(Action::Continue);
            } else if self.game.side == Corp {
                self.step();
            } else {
                let i = actions
                    .iter()
                    .position(|a| matches!(a, Action::Continue))
                    .unwrap_or(0);
                self.apply(actions[i].clone());
            }
        }
        panic!("unresolved after Corp action: {:?}", self.game.actions());
    }
    #[track_caller]
    pub(crate) fn act(&mut self) -> Offer {
        assert_eq!((self.game.side, self.game.phase), (Corp, Phase::Action));
        let a = self.step();
        self.settle();
        a
    }
    pub(crate) fn probe(&mut self, uid: Uid) {
        // Between decisions, the reference charges the face value of the
        // approached ice without playing the intervening Runner turn.
        let card = self.piece(uid).id.card();
        assert_eq!(card.kind, Kind::Ice);
        assert!(self.game.rez_cost(uid).is_none());
        self.game.pay(Corp, card.cost.unwrap()).unwrap();
        let ice = self.game.piece_mut(uid).unwrap();
        assert!(!ice.rezzed);
        ice.rezzed = true;
        ice.faceup = true;
    }
    pub(crate) fn turn(&mut self, clicks: u8) {
        self.game.corp.clicks = clicks;
        for _ in 0..36 {
            if self.game.winner.is_some()
                || (self.game.corp.clicks == 0
                    && !self
                        .game
                        .actions()
                        .iter()
                        .any(|a| matches!(a, Action::Score(_))))
            {
                return;
            }
            self.act();
        }
        panic!("Corp did not finish turn")
    }
}
