//! A staged selection keeps the exact physical candidates. A choice may be
//! resumed only while all previous picks still belong to the original pile.
use crate::runner::{
    Action, Choice, Game, INVALID, Pending, Result, Runner, Uid, ask, finish, interrupt,
};
use trace7_cards::selection::{BatchArea, SelectedCards, Storage, StorageBatch};

pub fn batch_rule(g: &Game, source: Uid) -> Option<StorageBatch> {
    g.storage_host(source)?.1.batch
}

struct Options<'a> {
    source: Uid,
    host: crate::PrintId,
    storage: &'static Storage,
    remaining: usize,
    pile: &'a [crate::Piece],
}

impl<'a> Options<'a> {
    fn for_host(g: &'a Game, source: Uid) -> Option<Self> {
        let (host, storage) = g.storage_host(source)?;
        let batch = storage.batch?;
        let pile = match batch.area {
            BatchArea::Grip => g.runner.hand.as_slice(),
            BatchArea::Stack => g.runner.deck.as_slice(),
            BatchArea::Reveal(n) => &g.runner.deck[..n.min(g.runner.deck.len())],
        };
        let held = g.hosted.iter().filter(|p| p.host == Some(source)).count();
        Some(Self {
            source,
            host,
            storage,
            pile,
            remaining: batch.limit.min(storage.limit.saturating_sub(held)),
        })
    }

    fn accepts(&self, p: &crate::Piece) -> bool {
        (self.storage.accepts)(self.host, p.id)
    }

    fn valid(&self, g: &Game, candidates: &[Uid], picked: &[Uid]) -> bool {
        picked
            .iter()
            .enumerate()
            .all(|(i, &id)| candidates.contains(&id) && self.available(g, id, &picked[..i]))
    }

    fn available(&self, g: &Game, uid: Uid, picked: &[Uid]) -> bool {
        if picked.len() >= self.remaining || picked.contains(&uid) {
            return false;
        }
        let Some(p) = self.pile.iter().find(|p| p.uid == uid && self.accepts(p)) else {
            return false;
        };
        !self.storage.distinct
            || (!picked
                .iter()
                .any(|id| g.piece(*id).is_some_and(|q| q.id == p.id))
                && !g
                    .hosted
                    .iter()
                    .any(|q| q.host == Some(self.source) && q.id == p.id))
    }
}

pub(in crate::runner) fn begin(g: &mut Game, source: Uid) -> Result<()> {
    let Some(rule) = batch_rule(g, source) else {
        return Ok(());
    };
    if let BatchArea::Reveal(n) = rule.area {
        g.reveal_top(Runner, Runner, n);
    }
    let options = Options::for_host(g, source).ok_or(INVALID)?;
    let mut candidates = options
        .pile
        .iter()
        .filter(|p| options.accepts(p))
        .map(|p| p.uid)
        .collect::<Vec<_>>();
    if matches!(rule.area, BatchArea::Reveal(_)) {
        candidates.sort_by_key(|uid| g.piece(*uid).map(|p| p.id.name()));
    }
    if !candidates.iter().any(|id| options.available(g, *id, &[])) {
        return commit(g, source, vec![]);
    }
    interrupt(
        g,
        Pending::SelectForStorage {
            source,
            candidates,
            picked: vec![],
        },
    )
}

pub(super) fn options(
    g: &Game,
    source: Uid,
    candidates: &[Uid],
    picked: &[Uid],
    out: &mut Vec<Action>,
) {
    let Some(menu) = Options::for_host(g, source) else {
        return;
    };
    if !menu.valid(g, candidates, picked) {
        return;
    }
    out.extend(
        candidates
            .iter()
            .copied()
            .filter(|uid| menu.available(g, *uid, picked))
            .map(|uid| Action::Runner(Choice::Pick(uid))),
    );
    out.push(Action::Runner(Choice::Pass));
}

pub(super) fn resume(
    g: &mut Game,
    source: Uid,
    candidates: Vec<Uid>,
    mut picked: Vec<Uid>,
    reply: &Choice,
) -> Result<()> {
    let menu = Options::for_host(g, source).ok_or(INVALID)?;
    if !menu.valid(g, &candidates, &picked) {
        return Err(INVALID);
    }
    match reply {
        Choice::Pick(uid) if candidates.contains(uid) && menu.available(g, *uid, &picked) => {
            picked.push(*uid);
            if candidates.iter().any(|id| menu.available(g, *id, &picked)) {
                return ask(
                    g,
                    Pending::SelectForStorage {
                        source,
                        candidates,
                        picked,
                    },
                );
            }
        }
        Choice::Pass => {}
        _ => return Err(INVALID),
    }
    finish(g)?;
    commit(g, source, picked)
}

fn commit(g: &mut Game, source: Uid, picked: Vec<Uid>) -> Result<()> {
    let (_, storage) = g.storage_host(source).ok_or(INVALID)?;
    let rule = storage.batch.ok_or(INVALID)?;
    let cards = picked
        .into_iter()
        .map(|uid| g.take(uid))
        .collect::<Result<Vec<_>>>()?;
    let mut selected = Selection {
        g,
        source,
        cards,
        faceup: storage.faceup.ok_or(INVALID)?,
    };
    (rule.resolve)(&mut selected)?;
    if !selected.cards.is_empty() {
        return Err(INVALID);
    }
    Ok(())
}

struct Selection<'a> {
    g: &'a mut Game,
    source: Uid,
    cards: Vec<crate::Piece>,
    faceup: bool,
}

impl SelectedCards for Selection<'_> {
    fn host(&mut self) -> Result<()> {
        for card in self.cards.drain(..) {
            self.g.host_card(card, self.source, self.faceup)?;
        }
        Ok(())
    }
    fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }
    fn shuffle(&mut self) {
        self.g.shuffle(Runner);
    }
    fn draw(&mut self, count: usize) -> Result<()> {
        self.g.draw(Runner, count)
    }
}
