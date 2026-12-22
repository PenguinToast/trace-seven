//! Enumerate affordable rez plans in approach order. Keep a distinct
//! all-declined branch if an unrevealed root might be more expensive.
use super::integer;

const LAYERS: usize = 32;

#[derive(Clone, Copy, Default)]
struct Price {
    index: usize,
    normal: f64,
    first: f64,
    forfeit: usize,
}

pub(super) fn enumerate(words: &mut [f64]) -> Option<()> {
    let (&[size, candidates, bank, recurring, limit, forfeits, reserve], data) =
        words.split_first_chunk()?;
    let n = integer(size, LAYERS)?;
    let k = integer(candidates, n)?;
    let maximum = integer(limit, n)?;
    let available = integer(forfeits, 4096)?;
    if k == 0 || !bank.is_finite() || !recurring.is_finite() {
        return None;
    }
    let subsets = reserve != 0. && k <= 3;
    let attempts = if subsets { 1 << k } else { k.min(5) };
    let rows = attempts + usize::from(reserve != 0. && !subsets);
    if words.len() < (1 + n * rows).max(7 + n + 4 * k) {
        return None;
    }
    let mut base = [-1.; LAYERS];
    base[..n].copy_from_slice(&data[..n]);
    let mut prices = [Price::default(); LAYERS];
    for (p, input) in prices[..k].iter_mut().zip(data[n..].chunks_exact(4)) {
        p.index = integer(input[0], n - 1)?;
        p.normal = input[1];
        p.first = input[2];
        p.forfeit = integer(input[3], 1)?;
    }
    let mut end = 1;
    for priority in 0..attempts {
        let mut fees = base;
        let mut total = 0.;
        let mut count = 0;
        let mut spent = 0;
        let reserved = prices[priority];
        for (i, p) in prices[..k].iter().enumerate() {
            if subsets && priority & (1 << i) == 0 {
                continue;
            }
            let hold = !subsets && priority > 0 && p.index > reserved.index;
            let fee = if count == 0 { p.first } else { p.normal };
            if count + usize::from(hold) >= maximum
                || total + fee + if hold { reserved.normal } else { 0. } > bank
                || p.forfeit != 0 && spent + usize::from(hold) * reserved.forfeit >= available
            {
                continue;
            }
            fees[p.index] = (fee - (recurring - total).max(0.)).max(0.);
            total += fee;
            count += 1;
            spent += p.forfeit;
        }
        if !words[1..end].chunks_exact(n).any(|row| row == &fees[..n]) {
            words[end..end + n].copy_from_slice(&fees[..n]);
            end += n;
        }
        if count == k {
            break;
        }
    }
    if reserve != 0. && !subsets {
        words[end..end + n].copy_from_slice(&base[..n]);
        end += n;
    }
    words[0] = ((end - 1) / n) as f64;
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_rez_uses_recurring_credits_and_one_forfeit_cannot_fund_two_layers() {
        let mut words = [
            2., 2., 9., 2., 2., 1., 1., -1., -1., 1., 2., 3., 1., 0., 3., 4., 1.,
        ];
        enumerate(&mut words).unwrap();
        assert_eq!(&words[..7], &[3., -1., -1., -1., 1., 2., -1.]);
    }

    #[test]
    fn reservation_keeps_an_inner_rez_available_under_a_single_rez_cap() {
        let mut words = [
            2., 2., 6., 0., 1., 0., 0., -1., -1., 1., 1., 2., 0., 0., 4., 5., 0.,
        ];
        enumerate(&mut words).unwrap();
        assert_eq!(&words[..5], &[2., -1., 2., 5., -1.]);
    }
}
