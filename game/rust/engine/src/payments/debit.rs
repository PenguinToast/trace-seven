use super::{Error, POOL, RUN, Result, STEALTH, credit};

const COMPANION: u32 = 128;
const INSTALLED: u32 = 256;
const HARDWARE: u32 = 512;
const PROGRAM: u32 = 1024;

// One atomic cost, including mixed run/pool/card payments. Validate
// everything against live balances before returning any new balance.
// Coalesce payment reactions once, regardless of how many cards paid.
pub(super) fn apply(words: &mut [f64]) -> Result {
    let [cost, runner, running, events, rows @ ..] = words else {
        return Err(Error::Invalid);
    };
    let (rows, tail) = rows.as_chunks_mut::<4>();
    if !tail.is_empty() || !credit(*cost) || *cost == 0.0 {
        return Err(Error::Payment);
    }
    let mut owed = *cost;
    for &[total, used, current, _] in rows.iter() {
        if !credit(total) || current != total || !credit(used) || used > total {
            return Err(Error::Commitment);
        }
        owed -= used;
    }
    if owed != 0.0 {
        return Err(Error::Unpayable);
    }
    let mut triggered = 0;
    for [_, used, remaining, flags] in rows {
        if *used == 0.0 {
            continue;
        }
        *remaining -= *used;
        match *flags as u32 {
            POOL => {
                if *runner != 0.0 && *remaining == 0.0 {
                    triggered |= POOL;
                }
            }
            RUN => triggered |= RUN,
            card => {
                triggered |= card & STEALTH;
                if *runner != 0.0 {
                    triggered |= card & (INSTALLED | COMPANION);
                    if *running != 0.0 {
                        triggered |= RUN | (card & (PROGRAM | HARDWARE));
                    }
                }
            }
        }
    }
    *events = f64::from(triggered);
    Ok(())
}

#[test]
fn debit_rechecks_the_entire_split_and_groups_occurrences_before_mutation() {
    let mut words = [
        4.,
        1.,
        1.,
        0.,
        2.,
        1.,
        2.,
        (STEALTH | INSTALLED | HARDWARE) as f64,
        2.,
        1.,
        2.,
        (STEALTH | INSTALLED) as f64,
        2.,
        2.,
        1.,
        POOL as f64,
    ];
    let before = words;
    assert_eq!(apply(&mut words), Err(Error::Commitment));
    assert_eq!(words, before);
    words[14] = 2.;
    apply(&mut words).unwrap();
    assert_eq!([words[6], words[10], words[14]], [1., 1., 0.]);
    assert_eq!(words[3] as u32, STEALTH | INSTALLED | HARDWARE | RUN | POOL);
}
