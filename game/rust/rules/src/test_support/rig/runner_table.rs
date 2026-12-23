//! Counterpart of tests/matches/runnerTable.ts. Start an ordinary match and
//! take both mulligans and a full Corp turn before arranging the test hand.
use super::*;
use crate::{Phase, Side, Uid};

pub(super) struct Table {
    pub b: Board,
    pub print: &'static str,
    pub source: Uid,
    pub balance: i16,
}

#[derive(Clone, Copy)]
pub(in crate::test_support) enum Pick<'a> {
    Kind(&'a str),
    Print(&'a str),
    Position(usize),
    Use(&'a str),
    Granted(Uid),
    Mode(&'a str),
    Access(&'a str),
    AccessSource(&'a str),
    Select(Uid),
    Answer(bool),
    Branch(bool),
    BreakWith(Uid),
    Number(i16),
    CardType(crate::Kind),
    Decline,
    Area(trace7_cards::selection::ProgramArea),
    Site(&'a str),
    Sub(usize),
    Card(Uid),
}

impl Pick<'_> {
    pub(in crate::test_support) fn offered(self, b: &Board, row: &Value, index: usize) -> bool {
        match self {
            // The grant and a printed ability can share both the displayed
            // card and kind. Select the specific grant, independent of order.
            Self::Granted(grantor) => {
                matches!(b.game.actions()[index],crate::Action::Encounter(run::Choice::Granted{from,uid,..}) if from==grantor && row["kind"]=="ability" && row["card"]==b.game.uid(uid))
            }
            Self::Kind(k) => row["kind"] == k,
            Self::Print(id) => row["id"] == id,
            Self::Position(n) => row["deckPosition"] == n,
            Self::Use(id) => row["kind"] == "ability" && row["id"] == id,
            Self::Mode(m) => row["mode"] == m,
            Self::Access(k) => row["access"] == k,
            Self::AccessSource(k) => row["accessSource"] == k,
            Self::Select(uid) => row["kind"] == "select" && row["card"] == b.game.uid(uid),
            Self::Answer(yes) => row["answer"] == yes,
            Self::Branch(yes) => b.game.actions()[index] == crate::Action::Answer(yes),
            Self::BreakWith(source) => {
                matches!(b.game.actions()[index], crate::Action::Encounter(run::Choice::Break { uid, .. }) if uid == source)
            }
            Self::CardType(kind) => {
                b.game.actions()[index] == crate::Action::Runner(crate::runner::Choice::Type(kind))
            }
            Self::Decline => {
                b.game.actions()[index] == crate::Action::Runner(crate::runner::Choice::Decline)
            }
            Self::Area(area) => {
                b.game.actions()[index] == crate::Action::Runner(crate::runner::Choice::Area(area))
            }
            Self::Number(n) => {
                row["mode"] == n
                    || row["amountOffer"]["value"] == n
                    || row["bid"] == n
                    || matches!(b.game.actions()[index], crate::Action::Runner(crate::runner::Choice::Amount(value)) if value == n)
            }
            Self::Site(server) => row["mode"] == server || row["server"] == server,
            Self::Sub(index) => row["subIndex"] == index,
            Self::Card(uid) => row["kind"] != "rez" && row["card"] == b.game.uid(uid),
        }
    }
}

impl Table {
    pub(super) fn new(print: &'static str) -> Self {
        let mut b = Board::start(starter(), "rules".into());
        b.kind("keep");
        b.kind("keep");
        b.until_action();
        for _ in 0..3 {
            b.kind("credit");
        }
        b.game.corp.hand.clear();
        b.kind("end-turn");
        assert_eq!(b.game.active, Side::Runner);
        for (side, filler) in [(Side::Runner, "sure_gamble"), (Side::Corp, "hedge_fund")] {
            let player = b.game.player_mut(side);
            player.credits = 30;
            player.hand.clear();
            player.deck.clear();
            for _ in 0..8 {
                let copy = b.game.create_copy(id(filler).unwrap()).unwrap();
                b.game.player_mut(side).deck.insert(0, copy);
            }
        }
        b.game.runner.clicks = 6;
        let card = b.game.create_copy(id(print).unwrap()).unwrap();
        let source = card.uid;
        let balance = 30 - card.id.card().cost.unwrap_or_default();
        b.game.runner.hand.insert(0, card);
        Self {
            b,
            print,
            source,
            balance,
        }
    }

    pub(super) fn add(&mut self, print: &str) -> Uid {
        let card = self.b.game.create_copy(id(print).unwrap()).unwrap();
        let uid = card.uid;
        self.b
            .game
            .player_mut(card.id.card().side)
            .hand
            .insert(0, card);
        uid
    }

    pub(super) fn top(&mut self, print: &str, n: usize) {
        for _ in 0..n {
            let card = self.b.game.create_copy(id(print).unwrap()).unwrap();
            self.b
                .game
                .player_mut(card.id.card().side)
                .deck
                .insert(0, card);
        }
    }

    pub(super) fn archives(&mut self, print: &str) -> Uid {
        let card = self.b.game.create_copy(id(print).unwrap()).unwrap();
        let uid = card.uid;
        self.b.game.corp.discard.insert(0, card);
        uid
    }

    pub(super) fn put(&mut self, print: &str, server: &str, rezzed: bool) -> Uid {
        let uid = self.add(print);
        let g = &mut self.b.game;
        if id(print).unwrap().card().side == Side::Runner {
            crate::runner::install_free(g, uid).unwrap();
        } else {
            g.install_corp(uid, server.into(), 0).unwrap();
        }
        g.settle().unwrap();
        if let [choice @ crate::Action::Runner(crate::runner::Choice::Host(_))] =
            g.actions().as_slice()
        {
            g.apply(choice.clone()).unwrap();
        }
        // The fixture deliberately declines any voluntary replacement
        // while adding an outer layer of ice or another program.
        if g.phase == Phase::Replace {
            g.apply(crate::Action::Answer(false)).unwrap();
        }
        if matches!(
            g.runner_pending,
            Some(crate::runner::Pending::Memory { .. })
        ) {
            g.apply(crate::Action::Runner(crate::runner::Choice::Keep))
                .unwrap();
        }
        assert!(
            g.installed().any(|p| p.uid == uid),
            "{print}: {:?}",
            g.phase
        );
        if rezzed {
            g.rez(uid, 0).unwrap();
            g.settle().unwrap();
            assert!(g.piece(uid).unwrap().rezzed);
        }
        if self.b.game.phase == Phase::Response {
            self.b.until_action();
        }
        uid
    }

    pub(super) fn rig(&mut self, print: &str) -> Uid {
        self.put(print, "", false)
    }
    pub(super) fn rez(&mut self, print: &str) -> Uid {
        self.put(print, "hq", true)
    }
    pub(super) fn piece(&self) -> &Piece {
        self.b.game.piece(self.source).unwrap()
    }
    pub(super) fn in_rig(&self, uid: Uid) -> bool {
        self.b.game.rig.iter().any(|p| p.uid == uid)
    }

    pub(super) fn discarded(&self, uid: Uid) -> bool {
        self.b.game.runner.discard.iter().any(|p| p.uid == uid)
    }

    pub(super) fn copies(&self) -> Vec<Uid> {
        self.b.game.runner.hand.iter().map(|p| p.uid).collect()
    }

    pub(super) fn known_ability(&self) -> bool {
        self.b
            .offers()
            .iter()
            .enumerate()
            .any(|(i, row)| Pick::Use(self.print).offered(&self.b, row, i))
    }

    #[track_caller]
    pub(super) fn play(&mut self) {
        self.play_with(&[]);
    }

    #[track_caller]
    pub(super) fn play_with(&mut self, answers: &[Pick<'_>]) {
        self.play_card(self.source, answers);
    }

    #[track_caller]
    pub(super) fn play_card(&mut self, uid: Uid, answers: &[Pick<'_>]) {
        let handle = self.b.game.uid(uid);
        self.b
            .choose(|a| a["kind"] == "play" && a["card"] == handle);
        self.finish(answers);
    }

    #[track_caller]
    pub(super) fn run(&mut self, server: &str, answers: &[Pick<'_>]) {
        self.b.run(server);
        self.finish(answers);
    }

    /// No arbitrary choice when a scripted answer is missing. Only pass an
    /// intervening priority window or submit the one mandatory response.
    #[track_caller]
    pub(super) fn finish(&mut self, answers: &[Pick<'_>]) {
        self.finish_with(answers, &[]);
    }

    #[track_caller]
    pub(super) fn finish_with(&mut self, answers: &[Pick<'_>], optional: &[Pick<'_>]) {
        self.b.finish_script(self.print, answers, optional);
    }

    pub(super) fn end_turn(&mut self) {
        self.end_with(&[]);
    }

    pub(super) fn end_with(&mut self, answers: &[Pick<'_>]) {
        for _ in 0..self.b.game.player(self.b.game.side).clicks {
            self.b.kind("credit");
        }
        self.b.kind("end-turn");
        self.finish(answers);
    }
}

impl Board {
    #[track_caller]
    pub(in crate::test_support) fn finish_script(
        &mut self,
        print: &str,
        mut answers: &[Pick<'_>],
        optional: &[Pick<'_>],
    ) {
        let mut responses = optional.to_vec();
        for _ in 0..100 {
            if answers.is_empty()
                && (self.game.winner.is_some() || self.game.phase == Phase::Action)
            {
                return;
            }
            assert!(self.game.winner.is_none());
            let offers = self.offers();
            let mut desired = answers.first().and_then(|pick| {
                offers
                    .iter()
                    .enumerate()
                    .position(|(i, a)| pick.offered(self, a, i))
            });
            if desired.is_some() {
                answers = &answers[1..];
            } else if answers.is_empty() {
                for (index, pick) in responses.iter().enumerate() {
                    if let Some(i) = offers
                        .iter()
                        .enumerate()
                        .position(|(i, a)| pick.offered(self, a, i))
                    {
                        desired = Some(i);
                        responses.remove(index);
                        break;
                    }
                }
            }
            let i = desired
                .or_else(|| offers.iter().position(|a| a["kind"] == "continue"))
                .or_else(|| (offers.len() == 1).then_some(0))
                .unwrap_or_else(|| {
                    panic!(
                        "{}: unresolved {} answers in {offers:?}",
                        print,
                        answers.len()
                    )
                });
            self.choose_index(i, None);
        }
        panic!("{}: unresolved action", print);
    }
}
