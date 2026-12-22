//! Search a whole sequence of central attacks. A mandatory draw changes
//! the pile of a card, never its identity or its prior chance of exposure.
use super::integer;

const TURNS: usize = 8;
const SLOTS: usize = 96;

#[derive(Clone, Copy, Default)]
struct Turn<'a> {
    discount: f64,
    hand: &'a [f64],
    deck: &'a [f64],
    attacks: &'a [f64],
}

#[derive(Default, Clone, Copy)]
struct Line {
    points: f64,
    hq: f64,
    rd: f64,
    picks: [usize; TURNS],
}

fn search(
    turns: &[Turn<'_>],
    values: &[f64],
    seen: &[f64; SLOTS],
    line: Line,
    turn: usize,
    best: &mut Line,
) {
    let Some(r) = turns.get(turn) else {
        if line.points > best.points
            || (line.points == best.points && line.hq + line.rd > best.hq + best.rd)
        {
            *best = line;
        }
        return;
    };
    for (i, attack) in r.attacks.chunks_exact(2).enumerate() {
        let mut next = line;
        let mut after = *seen;
        next.picks[turn] = i;
        if attack[0] > 0. {
            let probability = attack[0] / r.hand.len() as f64;
            for &key in r.hand {
                let card = key as usize;
                let fresh = (1. - seen[card]) * probability;
                after[card] = seen[card] + fresh;
                next.points += fresh * values[card] * r.discount;
                next.hq += fresh;
            }
        }
        for (j, &key) in r.deck.iter().enumerate() {
            let depth = attack[1] - j as f64;
            if depth <= 0. {
                break;
            }
            let card = key as usize;
            let fresh = (depth.min(1.) - seen[card]).max(0.);
            after[card] = seen[card] + fresh;
            next.points += fresh * values[card] * r.discount;
            next.rd += fresh;
        }
        search(turns, values, &after, next, turn + 1, best);
    }
}

pub(super) fn exposure(words: &mut [f64]) -> Option<()> {
    let (&[count, slots], mut remaining) = words.split_first_chunk()?;
    let count = integer(count, TURNS)?;
    let slots = integer(slots, SLOTS)?;
    if count == 0 || !words.iter().all(|x| x.is_finite() && *x >= 0.) {
        return None;
    }
    let mut turns = [Turn::default(); TURNS];
    let mut paths = 1;
    for r in &mut turns[..count] {
        let (&[discount, hq, rd, choices], data) = remaining.split_first_chunk()?;
        let choices = integer(choices, 128)?;
        paths *= choices;
        if choices == 0 || paths > 65536 {
            return None;
        }
        let (hand, data) = data.split_at_checked(integer(hq, slots)?)?;
        let (deck, data) = data.split_at_checked(integer(rd, slots)?)?;
        for &id in hand.iter().chain(deck) {
            integer(id, slots.checked_sub(1)?)?;
        }
        let (attacks, data) = data.split_at_checked(2 * choices)?;
        *r = Turn {
            discount,
            hand,
            deck,
            attacks,
        };
        remaining = data;
    }
    if remaining.len() != slots {
        return None;
    }
    let mut best = Line {
        points: -1.,
        ..Line::default()
    };
    search(
        &turns[..count],
        remaining,
        &[0.; SLOTS],
        Line::default(),
        0,
        &mut best,
    );
    words[..3].copy_from_slice(&[best.points, best.hq, best.rd]);
    for (output, &pick) in words[3..3 + count].iter_mut().zip(&best.picks) {
        *output = pick as f64;
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawn_agenda_cannot_be_hit_twice_and_ties_keep_the_first_route() {
        // Take the agenda at position zero, then attack the new top card
        // instead of resampling the same agenda after its move into HQ.
        let mut query = [
            2., 2., 1., 0., 1., 1., 0., 0., 1., 0.8, 1., 1., 3., 0., 1., 1., 0., 0., 1., 0., 1.,
            3., 2.,
        ];
        exposure(&mut query).unwrap();
        assert_eq!(&query[..5], &[4.6, 0., 2., 0., 1.]);
    }

    #[test]
    fn partial_access_only_adds_the_unseen_fraction() {
        let mut query = [
            2., 1., 1., 0., 1., 1., 0., 0., 0.5, 0.8, 1., 0., 1., 0., 1., 0., 2.,
        ];
        exposure(&mut query).unwrap();
        assert_eq!(&query[..3], &[1.8, 0.5, 0.5]);
    }
}
