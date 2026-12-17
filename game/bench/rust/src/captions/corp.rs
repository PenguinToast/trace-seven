//! Extra Corp-only captions in compact 7. Use the public step and the
//! projected source, including when a Wall to Wall has returned to HQ.
use super::{ACTION, Action, Game, Phase, Side, card, hash};

fn label(mode: &str, first: bool) -> Option<&'static str> {
    Some(match mode {
        "draw" => "Draw 1 card",
        "gain" => "Gain 1₡",
        "advance" => "Place 1 advancement on ice",
        "return" => "Return Wall to Wall to HQ",
        "done" if first => "Skip all",
        "done" => "Done",
        "draw-and-shuffle" => "Draw 1, then shuffle 1 from HQ into R&D",
        "install-ice-for-free" => "Install ice from HQ for free",
        "place-1-advancement-counter" => "Place 1 advancement",
        "gain-2-credits" => "Gain 2₡",
        _ => return None,
    })
}

fn stamp(row: &mut [i16], code: u32) {
    row[22] = (code & 63) as i16 - 32;
    row[23] = ((code >> 6) & 63) as i16 - 32;
}

/// Called on validated compact-6 frames. Return whether the action memory
/// must be refreshed before the current menu is used for a selection.
pub(crate) fn apply(g: &Game, menu: &[Action], words: &mut [i16]) -> bool {
    if g.side != Side::Corp || menu.is_empty() {
        return false;
    }
    let n = words[0] as usize;
    let (state, data) = words.split_at_mut(52);
    let (board, tail) = data.split_at_mut(n * 32);
    let rows = tail[..menu.len() * ACTION].as_chunks_mut::<ACTION>().0;
    if g.phase == Phase::Action {
        let mut changed = false;
        for (a, row) in menu.iter().zip(rows) {
            if a.kind == "ability"
                && a.id
                    .is_some_and(|id| card(id).id == "regolith_mining_license")
                && row[2] > 0
                && let Some(source) = board.as_chunks::<32>().0.get(row[2] as usize - 1)
                && source[1] == 16
                && source[5] != 0
                && source[8] > 0
            {
                stamp(
                    row,
                    hash(format_args!(
                        "Spend 1[click] · Take {}₡ · Trashed when empty",
                        source[8].min(3)
                    )),
                );
                changed = true;
            }
        }
        return changed;
    }
    let prompt = if g.phase == Phase::AccessChoice
        && menu
            .iter()
            .all(|a| a.purpose == Some("purge") && a.answer.is_some())
        && let Some(run) = &g.run
        && run.focused(g).is_some_and(|id| card(id).id == "mavirus")
    {
        for (a, row) in menu.iter().zip(rows) {
            stamp(
                row,
                hash(if a.answer == Some(true) {
                    "Purge"
                } else {
                    "Decline"
                }),
            );
        }
        if run.root
            && run
                .slot
                .and_then(|i| g.servers.get((run.access_server(), false, i)))
                .is_some_and(|p| p.rezzed)
        {
            "Purge virus counters? Mavirus does 1 net damage either way."
        } else {
            "Purge virus counters?"
        }
    } else if menu.iter().all(|a| {
        a.kind == "choice"
            && a.purpose == Some("mode")
            && a.mode.and_then(|m| label(m, true)).is_some()
    }) {
        let (first, limit) = if g.phase == Phase::RootChoice
            && let Some((step, limit)) = crate::servers::roots::turn::wall_choices(g)
        {
            (step == 1, limit)
        } else if g.phase == Phase::Effect
            && g.resolving
                .is_some_and(|id| card(id).id == "key_performance_indicators")
        {
            // The initial menu always lists four effects. The second lists
            // the other three, including effects with no available targets.
            (menu.len() == 4, 2)
        } else {
            return false;
        };
        for (a, row) in menu.iter().zip(rows) {
            stamp(row, hash(label(a.mode.unwrap(), first).unwrap()));
        }
        match (first, limit) {
            (false, _) if menu.len() == 1 => "Resolve the last effect",
            (false, _) => "Choose a different effect",
            (true, 2) => "Choose what happens first",
            (true, 1) => "Another asset is rezzed. Choose one effect.",
            _ => "Choose up to 3 different effects",
        }
    } else {
        return false;
    };
    let code = hash(prompt);
    state[48] = (code & 31) as i16 - 16;
    state[49] = ((code >> 5) & 31) as i16 - 16;
    true
}
