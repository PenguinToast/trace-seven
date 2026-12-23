//! Immediate breach risk using only the Corp's hand and its accounted
//! deck list. Repeat-run events influence placement, not this sample.
use super::*;
use trace7_rules::{Side, cards::behavior::ScoreEntry};

fn prize(id: PrintId) -> Option<usize> {
    if id.card().kind != Kind::Agenda {
        return None;
    }
    let points = id.card().points.unwrap_or_default();
    let value = definition(id)
        .and_then(|d| d.scoring)
        .map_or(points, |rule| {
            let counters = (rule.added_counters)(ScoreEntry {
                side: Side::Runner,
                from_archives: false,
            });
            rule.value(Side::Runner, counters, points)
        });
    Some(value.max(0) as usize)
}

fn combinations(size: usize, draws: usize) -> f64 {
    if draws > size {
        return 0.;
    }
    (1..=draws.min(size - draws)).fold(1., |ways, i| ways * (size + 1 - i) as f64 / i as f64)
}

/// Return the chances of finding any agenda and of finding a winning
/// combination. Each physical copy occupies one position in the pile.
fn sample(size: usize, accesses: usize, prizes: &[usize], need: usize) -> (f64, f64) {
    let draws = accesses.min(size);
    if draws == 0 || prizes.is_empty() {
        return (0., 0.);
    }
    if draws == 1 {
        let wins = prizes.iter().filter(|&&p| p >= need).count();
        return (prizes.len() as f64 / size as f64, wins as f64 / size as f64);
    }
    let blanks = size - prizes.len();
    let total = combinations(size, draws);
    let hit = 1. - combinations(blanks, draws) / total;
    if prizes.iter().sum::<usize>() < need {
        return (hit, 0.);
    }

    // Count subsets by number of agendas and total points, folding
    // all winning totals into the final column. Fill gaps with blanks.
    let width = need + 1;
    let mut ways = vec![0.; (draws.min(prizes.len()) + 1) * width];
    ways[0] = 1.;
    for (i, points) in prizes.iter().enumerate() {
        for count in (1..=draws.min(i + 1)).rev() {
            for score in 0..=need {
                let prior = ways[(count - 1) * width + score];
                ways[count * width + (score + points).min(need)] += prior;
            }
        }
    }
    let wins = ways
        .chunks_exact(width)
        .enumerate()
        .map(|(k, row)| row[need] * combinations(blanks, draws - k))
        .sum::<f64>();
    (hit, wins / total)
}

impl Seat<'_> {
    fn needed(&self) -> usize {
        (self.view.runner.goal - self.view.runner.points).max(1) as usize
    }

    pub(super) fn hq_risk(&self, removed: Option<&Seen>, draws: usize) -> (f64, f64) {
        let mut size = 0;
        let mut prizes = Vec::new();
        for card in self.hand {
            if !removed.is_some_and(|p| card.uid == p.uid) {
                size += 1;
                prizes.extend(card.id.and_then(prize));
            }
        }
        sample(size, draws, &prizes, self.needed())
    }

    pub(super) fn rd_risk(&self, draws: usize) -> Option<(f64, f64)> {
        let size = self.view.corp.deck.max(0) as usize;
        let draws = draws.min(size);
        let mut picks = 0;
        let mut points = 0;
        let mut hit = false;
        for id in self.memory.knowledge.prefix().take(draws) {
            picks += 1;
            if let Some(n) = prize(id) {
                points += n;
                hit = true;
            }
        }
        if points >= self.needed() || picks == draws {
            return Some((
                f64::from(u8::from(hit)),
                f64::from(u8::from(points >= self.needed())),
            ));
        }
        // A known card deeper than the access window is also unavailable
        // as a random draw. If the registered pool is inconsistent, abstain.
        let mut pool = self.remaining_corp_deck()?;
        let mut unseen = size;
        for id in self.memory.knowledge.prefix() {
            let count = pool.get_mut(&id)?;
            *count = count.checked_sub(1)?;
            unseen = unseen.checked_sub(1)?;
        }
        let mut prizes = Vec::new();
        for (id, copies) in pool {
            if let Some(points) = prize(id) {
                prizes.extend(std::iter::repeat_n(points, usize::from(copies)));
            }
        }
        let (random, win) = sample(unseen, draws - picks, &prizes, self.needed() - points);
        Some((if hit { 1. } else { random }, win))
    }
}
