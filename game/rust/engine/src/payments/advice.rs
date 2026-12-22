//! Plan only the unassigned suffix. A row retains its original position
//! when two sources have equal priority, including copies of the same card.
use super::{Error, POOL, RUN, Result, STEALTH, credit, index};

const EVENT: u32 = 4;
const RECURRING: u32 = 8;
const SELF_TRASH: u32 = 32;
const FORFEIT: u32 = 64;

#[derive(Clone, Copy, PartialEq)]
enum Rank {
    ProtectedPool,
    Run,
    Event,
    Upkeep,
    Recurring,
    Hosted,
    Pool,
    StealthEvent,
    StealthRecurring,
    StealthBank,
    LastCredit,
}

struct Context {
    timing: u32,
    running: bool,
    installing: bool,
    reserve_stealth: bool,
    warning: bool,
    protect_install: bool,
}

// A single card can supply ordinary, upkeep and last credits at three
// different priorities. Each independent slice stays attached to that copy.
fn parts(row: &[f64], ctx: &Context, mut add: impl FnMut(Rank, f64)) {
    let total = row[0];
    let flags = row[2] as u32;
    if flags & RUN != 0 {
        return add(Rank::Run, total);
    }
    if flags & POOL != 0 {
        return add(
            if ctx.warning {
                Rank::ProtectedPool
            } else {
                Rank::Pool
            },
            total,
        );
    }
    // Only timing version 8 changed automatic suggestions to protect the
    // incoming card's reward. Later games still offer the player a choice.
    if ctx.timing == 8 && ctx.protect_install && flags & FORFEIT != 0 {
        return;
    }
    let recurring = flags & RECURRING != 0;
    let stealth = flags & STEALTH != 0
        && (ctx.running || !recurring)
        && (ctx.timing < 7 || ctx.reserve_stealth || row[5..].contains(&1.0));
    let rank = match (stealth, flags & EVENT != 0, recurring) {
        (false, true, _) => Rank::Event,
        (false, false, true) => Rank::Recurring,
        (false, false, false) => Rank::Hosted,
        (true, true, _) => Rank::StealthEvent,
        (true, false, true) => Rank::StealthRecurring,
        (true, false, false) => Rank::StealthBank,
    };
    let last = f64::from(flags & SELF_TRASH != 0);
    let excess = if row[3] > 0.0 {
        (total - row[3] + 1.0).max(0.0).min(total - last)
    } else {
        0.0
    };
    if excess > 0.0 {
        add(Rank::Upkeep, excess);
    }
    if total > excess + last {
        add(rank, total - excess - last);
    }
    if last > 0.0 {
        add(Rank::LastCredit, last);
    }
}

pub(super) fn suggest(words: &mut [f64]) -> Result {
    let [
        start,
        owed,
        timing,
        running,
        installing,
        reserve,
        warning,
        bonuses,
        ask,
        rows @ ..,
    ] = words
    else {
        return Err(Error::Invalid);
    };
    let width = 5 + index(*bonuses, rows.len() + 1)?;
    if !rows.len().is_multiple_of(width) || !credit(*owed) || *owed == 0.0 {
        return Err(Error::Invalid);
    }
    let at = index(*start, rows.len() / width)?;
    let mut safe = 0.0;
    let mut spent = false;
    let mut qualifying = false;
    let mut stealth = 0;
    let mut pool = None;
    for (i, row) in rows.chunks_exact_mut(width).enumerate() {
        row[4] = 0.0;
        let flags = row[2] as u32;
        if flags & FORFEIT != 0 {
            spent |= row[1] > 0.0;
            qualifying |= i >= at;
        } else if i >= at {
            safe += row[0];
        }
        if i >= at {
            if flags & POOL != 0 {
                pool = Some(i * width);
            }
            if flags & STEALTH != 0 {
                stealth += 1;
            }
        }
    }
    let ctx = Context {
        timing: *timing as u32,
        running: *running != 0.0,
        installing: *installing != 0.0,
        reserve_stealth: *timing >= 7.0 && stealth > 0 && *reserve != 0.0,
        warning: *warning != 0.0,
        protect_install: *timing >= 8.0 && qualifying && !spent && safe >= *owed,
    };
    let remaining = &rows[at * width..];
    let mut prompt = ctx.warning
        || ctx.protect_install
        || ctx.reserve_stealth && stealth < remaining.len() / width;
    // Stable sort by priority only. The row index is the saved account,
    // independent of the order of the active cards on this engine build.
    let mut order = Vec::with_capacity(remaining.len() / width + 2);
    for (i, row) in remaining.chunks_exact(width).enumerate() {
        parts(row, &ctx, |rank, amount| {
            order.push((rank as u8, (i + at) * width, amount))
        });
    }
    order.sort_by_key(|part| part.0);
    let mut left = *owed;
    for (_, row, amount) in order {
        let spend = amount.min(left);
        rows[row + 4] += spend;
        left -= spend;
        if left == 0.0 {
            break;
        }
    }
    if left != 0.0 {
        return Err(Error::Unpayable);
    }

    // A reward column represents a single active copy. Suppress it for
    // every alternative if the earlier or suggested split already earns it.
    for bonus in 5..width {
        let earned = rows
            .chunks_exact(width)
            .any(|row| row[bonus] != 0.0 && (row[1] > 0.0 || row[4] > 0.0));
        for row in rows[at * width..].chunks_exact_mut(width) {
            if earned {
                row[bonus] = 0.0;
            }
            prompt |= row[bonus] != 0.0;
        }
    }
    for row in rows[at * width..].chunks_exact(width) {
        let flags = row[2] as u32;
        let (total, upkeep, suggested) = (row[0], row[3], row[4]);
        if flags & STEALTH != 0
            && let Some(p) = pool
        {
            prompt |= suggested > 0.0 && upkeep > 0.0 && total >= upkeep;
            prompt |= ctx.timing < 7
                && rows[p + 4] > 0.0
                && (ctx.running && ctx.installing || rows[p + 4] == rows[p]);
        }
        prompt |= flags & SELF_TRASH != 0 && *owed >= total && suggested >= total - 1.0;
    }
    *ask = f64::from(prompt);
    Ok(())
}
