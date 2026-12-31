//! Evidence that unseen agendas are being kept in HQ. The same read
//! applies to a win, a block, and an ordinary, payable central attack.
use super::*;

/// Relative to an unseen R&D card. Use the same discount when allocating
/// hidden stock and when estimating what the Runner can take in Archives.
pub(crate) const DISCARD_ODDS: f64 = 1. / 3.;

impl Knowledge {
    /// `slots` excludes assigned guards, known prints and staged roots.
    /// An ambiguous remote contributes its expected number of copies.
    /// Return odds for a fresh HQ and R&D card respectively. A change
    /// to either pile must fit the registered stock across both.
    pub(crate) fn central_odds(
        &self,
        v: &Observation,
        list: &List,
        slots: usize,
        agendas: f64,
    ) -> (f64, f64) {
        let hand = v.corp.hand_size.saturating_sub(self.known_hq().count());
        if v.side.is_corp() || slots <= hand || agendas <= 0. || agendas >= slots as f64 {
            return (1., 1.);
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
        let mills = self.unseen_mills();
        let unseen =
            (v.corp.deck.max(0) as usize).saturating_sub(self.rd_sample(usize::MAX).count());
        let discards = self.archive_slots.len().saturating_sub(mills);
        if full && prizes > 0 {
            // R&D and observed mills were not selected out of HQ. When
            // they cannot typically explain the unlocated copies, a
            // defended hand is more likely to be flooded. Unknown
            // Archives slots may be chosen discards, but need not be.
            let expected = (hand + unseen + mills) as f64 * prizes as f64 / cards as f64;
            // Long agendas stay in hand for setup. A Corp converting
            // them into points is less likely to retain the whole surplus.
            read += f64::from(defense)
                + (agendas - expected).clamp(-3., 3.)
                + 0.5 * discards.min(4) as f64
                + slow as f64 / prizes as f64
                - 0.5 * v.corp.points.clamp(0, 4) as f64;
        } else if installed {
            // A partial profile gives no starting density.
            read += f64::from(defense);
        }
        // Defense, recent samples and retention are correlated, weak
        // clues. Limit the shift from the remaining agenda density.
        let odds = (0.25 * read).clamp(-2., 2.).exp();
        let (hq, outside) = apportion(slots, hand, agendas, odds);
        let rest = slots - hand;
        let chosen = discards.min(rest.saturating_sub(unseen + mills));
        if !full || chosen == 0 {
            return (hq, outside);
        }
        let p = agendas / slots as f64;
        let left = rest as f64 * p * likelihood(p, outside);
        (hq, outside * deck_odds(rest, chosen, left))
    }
}

/// Multiplying all eligible subsets by this factor shifts the chance
/// of an agenda without privileging one title over another.
pub(crate) fn likelihood(probability: f64, odds: f64) -> f64 {
    1. / ((1. - probability) / odds + probability)
}

/// Infer HQ from the unsorted stock, then allocate the rest elsewhere.
/// A small residual pile can imply an implausibly large opposite shift.
/// Bound it by the same evidence and return the excess to HQ.
fn apportion(slots: usize, hand: usize, agendas: f64, odds: f64) -> (f64, f64) {
    if odds == 1. || hand == 0 {
        return (1., 1.);
    }
    let p = agendas / slots as f64;
    let outside = (slots - hand) as f64;
    let relative = |q: f64| q * (1. - p) / (p * (1. - q));
    let hq = p * likelihood(p, odds);
    let rd = (agendas - hand as f64 * hq) / outside;
    let bound = p * likelihood(p, odds.recip());
    if odds > 1. && rd < bound || odds < 1. && rd > bound {
        let hq = (agendas - bound * outside) / hand as f64;
        (relative(hq), odds.recip())
    } else {
        (odds, relative(rd))
    }
}

/// A chosen discard is less likely to hold an agenda than an unknown
/// draw or mill. Keep a nonzero chance for deliberate burials. Solve
/// for the odds multiplier on deck slots that conserves the expected
/// stock when discards have one third of those odds.
fn deck_odds(slots: usize, chosen: usize, agendas: f64) -> f64 {
    let discount = DISCARD_ODDS;
    let misses = slots as f64 - agendas;
    // If x is the new odds of an agenda in the deck, the expected
    // stock is (slots - chosen)*x/(1+x) + chosen*x/(3+x).
    let b = (slots - chosen) as f64 + chosen as f64 * discount - agendas * (1. + discount);
    let d = (b * b + 4. * discount * agendas * misses).sqrt();
    // Equivalent roots, avoiding subtraction of nearby values.
    if b >= 0. {
        2. * misses / (d + b)
    } else {
        (d - b) / (2. * discount * agendas)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarded_hands_and_chosen_discards_share_one_hidden_inventory() {
        // A staged card contributes a fraction until it is identified.
        for (slots, hand, prizes, discards) in [
            (40, 4, 9., 3),
            (9, 5, 6.2, 2),
            (6, 5, 1., 0),
            (12, 0, 3., 4),
        ] {
            for read in [0.15, 1., 7.] {
                let p = prizes / slots as f64;
                let mass = |count: usize, factor| count as f64 * p * likelihood(p, factor);
                let (hq, outside) = apportion(slots, hand, prizes, read);
                let rest = slots - hand;
                let deck = outside * deck_odds(rest, discards, mass(rest, outside));
                let total =
                    mass(hand, hq) + mass(rest - discards, deck) + mass(discards, deck / 3.);
                assert!((total - prizes).abs() < 1e-9);
                assert!(deck > 0. && deck.is_finite());
                if discards > 0 {
                    assert!(deck > outside);
                }
                if hand > 0 && read > 1. {
                    assert!(hq > 1. && outside < 1.);
                }
            }
        }
    }
}
