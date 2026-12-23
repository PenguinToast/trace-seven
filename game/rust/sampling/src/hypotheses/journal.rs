//! The executor reduces facts before the model can inspect them. Never
//! retain a physical handle, a private fact, or a gap in the journal.
use super::*;
use trace7_rules::{Location, ScoreExit};

struct Seen {
    site: Option<String>,
    row: [i32; 10],
}

pub struct Recent {
    side: Side,
    rows: VecDeque<Seen>,
}
impl Recent {
    pub fn new(side: Side) -> Self {
        Self {
            side,
            rows: VecDeque::new(),
        }
    }
    pub(super) fn side(&self) -> Side {
        self.side
    }

    /// Feed each move's journal exactly once at resolution. Access
    /// visibility and install publicity belong to that instant.
    pub fn record(&mut self, a: &Activity) {
        for entry in &a.events {
            if let Some(event) = self.event(&entry.fact) {
                if self.rows.len() == 12 {
                    self.rows.pop_front();
                }
                self.rows.push_back(event);
            }
        }
    }
    fn event(&self, fact: &Occurrence) -> Option<Seen> {
        use Occurrence::*;
        let mut site = None;
        let mut id = None;
        let mut side = None;
        let mut amount = 0;
        let mut row = [0; 10];
        let mut moved = |p: PrintId, public: bool, from: &Location| {
            let owner = p.card().side;
            id = (public || owner == self.side).then_some(p);
            side = Some(owner);
            site = from.origin(owner).map(str::to_owned);
        };
        let kind = match fact {
            Draw { side: s, cards } => {
                amount = cards.len() as i32;
                side = Some(*s);
                1
            }
            Installed {
                card,
                public,
                from,
                swap,
                ..
            } => {
                if swap.is_some_and(|(_, announced)| !announced)
                    && self.side != card.print.card().side
                {
                    return None;
                }
                moved(card.print, *public, from);
                2
            }
            Played { card, from, .. } => {
                moved(card.print, true, from);
                3
            }
            Discard { side: s, count } => {
                side = Some(*s);
                amount = *count as i32;
                4
            }
            Shuffled { side: s, .. } => {
                side = Some(*s);
                6
            }
            Reveal { side: s, ids, .. } => {
                side = Some(*s);
                id = ids.first().copied();
                amount = ids.len() as i32;
                7
            }
            ToHand {
                card,
                from,
                public,
                revealed,
            } => {
                moved(card.print, *public || *revealed, from);
                8
            }
            Trash {
                card, from, faceup, ..
            } => {
                moved(card.print, *faceup, from);
                9
            }
            RunStarted { server, .. } => {
                site = Some(server.clone());
                row[7] = 1;
                10
            }
            Accessed {
                card, from, public, ..
            } => {
                id = (*public || self.side == Side::Runner).then_some(card.print);
                site = Some(from.clone());
                row[8] = 1;
                10
            }
            RunEnded { .. } => {
                row[9] = 1;
                10
            }
            Scored {
                card,
                from,
                side: s,
                points,
            } => {
                moved(card.print, true, from);
                side = Some(*s);
                amount = i32::from(*points);
                if s.is_corp() { 12 } else { 13 }
            }
            AddedToScore {
                card,
                side: s,
                points,
                ..
            } => {
                side = Some(*s);
                id = Some(card.print);
                amount = i32::from(*points);
                14
            }
            Damage { amount: n, .. } => {
                amount = *n as i32;
                15
            }
            Sabotage { cards, .. } => {
                amount = cards.len() as i32;
                16
            }
            Removed {
                card, from, public, ..
            } => {
                moved(card.print, *public, from);
                17
            }
            Mulligan(s) => {
                side = Some(*s);
                19
            }
            IceSwap { .. } => 20,
            Psi(_) => 21,
            Trace(_) => 22,
            DamagePrevented(_) => 23,
            Purged { .. } => 24,
            ScoreLeft {
                card,
                reason: ScoreExit::Forfeit,
                side: s,
                ..
            } => {
                side = Some(*s);
                id = Some(card.print);
                26
            }
            _ => return None,
        };
        row[0] = id.map_or(0, number);
        row[1] = 29;
        row[4] = kind;
        row[5] = side.map_or(0, |s| if s.is_corp() { -1 } else { 1 });
        row[6] = amount;
        Some(Seen { site, row })
    }
    pub(super) fn append(&self, v: &Observation, board: &mut Vec<BoardRow>) {
        for (i, event) in self.rows.iter().enumerate() {
            let mut b = [0; 32];
            b[..10].copy_from_slice(&event.row);
            b[2] = event
                .site
                .as_ref()
                .and_then(|s| v.servers.iter().position(|server| &server.id == s))
                .map_or(0, |i| i as i32 + 1);
            b[3] = (self.rows.len() - i) as i32;
            board.push(b);
        }
    }
}
