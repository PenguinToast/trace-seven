//! Shared counters remain on their physical program. Only effects which
//! explicitly count or spend shared viruses use this view of the rig.
use super::*;

fn shared<'a>(g: &'a Game, p: &Piece) -> Option<&'a Piece> {
    if !p.faceup || p.id.card().kind != Kind::Program || !p.id.card().has_subtype("virus") {
        return None;
    }
    g.rig.iter().find(|other| {
        other.uid != p.uid
            && other.faceup
            && other.virus > 0
            && modifiers(other).contains(&Modifier::SharesViruses)
    })
}

impl Game {
    pub fn viruses(&self, p: &Piece) -> i16 {
        p.virus + shared(self, p).map_or(0, |s| s.virus)
    }

    pub(crate) fn clear_viruses(&mut self, uid: Uid) -> Result<()> {
        let p = self.piece(uid).ok_or(INVALID)?;
        if let Some(pool) = shared(self, p).map(|q| q.uid) {
            self.piece_mut(pool).ok_or(INVALID)?.virus = 0;
        }
        self.piece_mut(uid).ok_or(INVALID)?.virus = 0;
        Ok(())
    }
}

/// The cost and the rest of its activation are distinct. In particular a
/// break plan cannot consume a signed target before paying its counter.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) enum Then {
    Done,
    Break(u8),
    Ability(usize),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Payment {
    pub source: Uid,
    count: u8,
    then: Then,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) batch: Option<run::Batch>,
}

fn debit(g: &mut Game, uid: Uid, n: i16) -> Result<()> {
    let p = g.piece_mut(uid).ok_or(INVALID)?;
    if p.virus < n {
        return Err(INVALID);
    }
    p.virus -= n;
    Ok(())
}

pub(crate) fn spend(g: &mut Game, source: Uid, count: u8, then: Then) -> Result<()> {
    let n = i16::from(count);
    let p = g.piece(source).ok_or(INVALID)?;
    let own = p.virus;
    let pool = shared(g, p);
    if let Some(other) = pool {
        let total = own + other.virus;
        if n > total {
            return Err(INVALID);
        }
        if own > 0 && total > n && n > 0 {
            return interrupt(
                g,
                Pending::SpendVirus(Box::new(Payment {
                    source,
                    count,
                    then,
                    batch: None,
                })),
            );
        }
        if n > own {
            debit(g, other.uid, n - own)?;
        }
    } else if n > own {
        return Err(INVALID);
    }
    debit(g, source, own.min(n))?;
    match then {
        Then::Done => Ok(()),
        Then::Break(rows) => run::select(g, source, rows),
        Then::Ability(index) => run::resume_virus_ability(g, source, index),
    }
}

impl Payment {
    fn targets<'a>(&self, g: &'a Game) -> impl Iterator<Item = Uid> + 'a {
        g.piece(self.source).into_iter().flat_map(|p| {
            std::iter::once(p)
                .chain(shared(g, p))
                .filter(|q| q.virus > 0)
                .map(|q| q.uid)
        })
    }

    pub(super) fn options(&self, g: &Game, out: &mut Vec<Action>) {
        out.extend(self.targets(g).map(|uid| Action::Runner(Choice::Pick(uid))));
    }

    pub(super) fn resume(self, g: &mut Game, choice: &Choice) -> Result<()> {
        let Choice::Pick(uid) = *choice else {
            return Err(INVALID);
        };
        if self.count == 0 || !self.targets(g).any(|target| target == uid) {
            return Err(INVALID);
        }
        debit(g, uid, 1)?;
        finish(g)?;
        spend(g, self.source, self.count - 1, self.then)?;
        if let Some(batch) = self.batch {
            batch.finish(g)?;
        }
        Ok(())
    }
}
