//! Evidence that unseen agendas are being kept in HQ. The same read
//! applies to a win, a block, and an ordinary, payable central attack.
use super::*;

impl Knowledge {
    /// `slots` excludes assigned guards, known prints and staged roots.
    /// An ambiguous remote contributes its expected number of copies.
    pub(crate) fn hq_odds(&self, v: &Observation, list: &List, slots: usize, agendas: f64) -> f64 {
        let hand = v.corp.hand_size.saturating_sub(self.known_hq().count());
        if v.side.is_corp()
            || hand == 0
            || slots <= hand
            || agendas <= 0.
            || agendas >= slots as f64
        {
            return 1.;
        }
        let (mut hq, mut rd, mut deep) = (0, 0, 0);
        for site in &v.servers {
            let n = site.ice.len().min(3) as i32;
            match site.id.as_str() {
                "hq" => hq = n,
                "rd" => rd = n,
                "archives" => (),
                _ => deep = deep.max(n),
            }
        }
        let mut sampled = 0i32;
        let mut installed = false;
        for &(at, change) in v.hq_changes.recent.iter().rev() {
            if v.corp_draws.saturating_sub(at) >= 8 {
                break;
            }
            installed |= matches!(change, HqChange::HiddenIce);
            if let HqChange::Seen(id) = change {
                sampled += if id.card().kind == Kind::Agenda {
                    1
                } else {
                    -1
                };
            }
        }
        let defense = (hq - rd).signum() + (hq - rd) + (hq - deep);
        let (mut cards, mut prizes, mut slow) = (0, 0, 0);
        for (&id, &n) in list {
            let n = usize::from(n);
            cards += n;
            let card = id.card();
            if card.kind == Kind::Agenda {
                prizes += n;
                if card.advancement.is_some_and(|need| need > 3) {
                    slow += n;
                }
            }
        }
        let full = v
            .corp
            .identity
            .is_some_and(|id| cards >= usize::from(id.card().min_size));
        let mut read = f64::from(sampled.clamp(-4, 4));
        if full && prizes > 0 {
            // R&D and observed mills were not selected out of HQ. When
            // they cannot typically explain the unlocated copies, a
            // defended hand is more likely to be flooded. Unknown
            // Archives slots may be chosen discards, but need not be.
            let mills = self.unseen_mills();
            let unseen =
                (v.corp.deck.max(0) as usize).saturating_sub(self.rd_sample(usize::MAX).count());
            let expected = (hand + unseen + mills) as f64 * prizes as f64 / cards as f64;
            let discards = self.archive_slots.len().saturating_sub(mills).min(4);
            // Long agendas stay in hand for setup. A Corp converting
            // them into points is less likely to retain the whole surplus.
            read += f64::from(defense)
                + (agendas - expected).clamp(-3., 3.)
                + 0.5 * discards as f64
                + slow as f64 / prizes as f64
                - 0.5 * v.corp.points.clamp(0, 4) as f64;
        } else if installed {
            // A partial profile gives no starting density.
            read += f64::from(defense);
        }
        // These are weak, correlated clues. Cap the odds, and never
        // assign HQ more agendas (or misses) than remain in the pool.
        let mut odds = (0.25 * read).clamp(-2., 2.).exp();
        let misses = slots as f64 - agendas;
        let hand = hand as f64;
        if agendas < hand {
            odds = odds.min(misses / (hand - agendas));
        }
        if misses < hand {
            odds = odds.max((hand - misses) / agendas);
        }
        odds
    }
}

/// Multiplying *all* eligible subsets by this factor changes the hand
/// density without privileging a particular print or a known location.
pub(crate) fn likelihood(probability: f64, odds: f64) -> f64 {
    1. / ((1. - probability) / odds + probability)
}
