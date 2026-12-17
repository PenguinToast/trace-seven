//! Manual-window batched policy transport. The simulator only accepts complete
//! batches of menu indices. Keep game IDs and winners in the driver header.
use super::Workload;
use std::io::{Read, Write};
use trace7_sim::{
    catalog::Deck,
    game::{Action, Game},
    tensor::{ACTION, Encoder, registrations},
};

struct Slot {
    deal: usize,
    game: Game,
    steps: u32,
    passes: u32,
    previous: [Option<[i16; ACTION]>; 2],
    menu: Vec<Action>,
    actions: Vec<[i16; ACTION]>,
}
const MAGIC: u32 = 0x37545001;
fn push(out: &mut Vec<u8>, words: &[u32]) {
    for w in words {
        out.extend(w.to_le_bytes())
    }
}

pub(super) fn stream(
    spec: &Workload,
    pairs: &[[Deck; 2]],
    mut input: impl Read,
    mut output: impl Write,
) -> Result<(), String> {
    let width = spec.parallel.min(spec.games);
    let (magic, terminal) = if spec.forced_passes {
        (MAGIC + 1, 4)
    } else {
        (MAGIC, 3)
    };
    let mut slots: Vec<Option<Slot>> = (0..width).map(|_| None).collect();
    let lists: Vec<_> = pairs.iter().map(registrations).collect();
    let mut encoder = Encoder::default();
    let mut words = Vec::new();
    let mut done = Vec::new();
    let mut buf = Vec::new();
    let mut next = 0;
    loop {
        for slot in &mut slots {
            if slot.is_none() && next < spec.games {
                let [corp, runner] = &pairs[next % pairs.len()];
                let game = Game::new(&format!("{}/{}", spec.seed, next), corp, runner)?;
                *slot = Some(Slot {
                    deal: next,
                    game,
                    steps: 0,
                    passes: 0,
                    previous: [None; 2],
                    menu: Vec::new(),
                    actions: Vec::new(),
                });
                next += 1;
            }
        }
        let n = slots.iter().flatten().count();
        buf.clear();
        push(
            &mut buf,
            &[magic, 0, n as u32, done.len() as u32 / terminal],
        );
        push(&mut buf, &done);
        done.clear();
        for row in slots.iter_mut().flatten() {
            let g = &row.game;
            if row.steps >= 6000 {
                return Err(format!("Incomplete policy game {}", row.deal));
            }
            if row.menu.is_empty() {
                g.actions(&mut row.menu);
            }
            if row.menu.is_empty() {
                return Err("Empty policy menu".into());
            }
            words.clear();
            encoder.encode(
                g,
                &lists[row.deal % pairs.len()],
                &row.menu,
                row.previous[g.side as usize],
                &mut words,
            );
            std::mem::swap(&mut row.actions, &mut encoder.choices);
            push(&mut buf, &[row.deal as u32, words.len() as u32]);
            for &v in &words {
                buf.extend(v.to_le_bytes())
            }
        }
        let len = u32::try_from(buf.len() - 16).map_err(|_| "Policy frame too large")?;
        buf[4..8].copy_from_slice(&len.to_le_bytes());
        output
            .write_all(&buf)
            .and_then(|_| output.flush())
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(());
        }
        input
            .read_exact(&mut buf[..4 * n])
            .map_err(|e| e.to_string())?;
        let choices = buf[..4 * n]
            .chunks_exact(4)
            .map(|word| u32::from_le_bytes(word.try_into().unwrap()) as usize);
        if slots
            .iter()
            .flatten()
            .zip(choices.clone())
            .any(|(s, i)| i >= s.menu.len())
        {
            return Err("Invalid policy index".into());
        }
        for (slot, i) in slots.iter_mut().filter(|s| s.is_some()).zip(choices) {
            let s = slot.as_mut().unwrap();
            s.previous[s.game.side as usize] = Some(s.actions[i]);
            s.game
                .apply(s.menu[i])
                .map_err(|e| format!("deal {} step {}: {e}", s.deal, s.steps))?;
            s.steps += 1;
            s.menu.clear();
            // Always resolve every rules window. Only an unconditional
            // continue with no competing legal action bypasses the network.
            while spec.forced_passes && s.game.winner.is_none() && s.steps < 6000 {
                s.game.actions(&mut s.menu);
                if s.menu.len() != 1 || s.menu[0].kind != "continue" {
                    break;
                }
                s.game
                    .apply(s.menu[0])
                    .map_err(|e| format!("deal {} step {}: {e}", s.deal, s.steps))?;
                s.steps += 1;
                s.passes += 1;
                s.menu.clear();
            }
            if let Some(side) = s.game.winner {
                done.extend([s.deal as u32, side as u32, s.steps]);
                if spec.forced_passes {
                    done.push(s.passes);
                }
                *slot = None;
            }
        }
    }
}
