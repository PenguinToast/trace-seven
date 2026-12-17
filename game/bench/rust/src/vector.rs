//! Thin synchronous binary transport for a Python policy. The JSON workload
//! supplies open lists and seeds once. Referee state never enters a frame.
use super::Workload;
use std::io::{Read, Write};
use trace7_sim::{
    batch::{Batch, STRIDE},
    catalog::Deck,
};

fn send(buf: &mut Vec<u8>, words: impl IntoIterator<Item = u32>) {
    for w in words {
        buf.extend_from_slice(&w.to_le_bytes());
    }
}

pub(super) fn stream(
    spec: &Workload,
    pairs: &[[Deck; 2]],
    mut input: impl Read,
    mut output: impl Write,
) -> Result<(), String> {
    let width = spec.parallel.min(spec.games);
    let mut env = Batch::new(pairs, width);
    let mut active = vec![None; width];
    let mut ticks = vec![0; width];
    let mut next = 0;
    let mut done = Vec::new();
    let mut terminal = Vec::new();
    let mut choices = Vec::with_capacity(width);
    let mut buf = Vec::new();
    loop {
        for (i, slot) in active.iter_mut().enumerate() {
            if slot.is_none() && next < spec.games {
                env.start(
                    i,
                    next,
                    &format!("{}/{}", spec.seed, next),
                    next % pairs.len(),
                )?;
                *slot = Some(next);
                ticks[i] = 0;
                next += 1;
            }
        }
        let f = env.observe()?;
        let n = f.rows.len();
        buf.clear();
        send(
            &mut buf,
            [
                1,
                STRIDE as u32,
                n as u32,
                f.observations.len() as u32,
                f.options.len() as u32,
                terminal.len() as u32 / 2,
            ],
        );
        send(&mut buf, terminal.drain(..));
        for r in &f.rows {
            if ticks[r.lane] >= 6000 {
                return Err(format!("Incomplete vector game {}", r.deal));
            }
            ticks[r.lane] += 1;
            send(
                &mut buf,
                [
                    r.lane as u32,
                    r.deal as u32,
                    r.matchup as u32,
                    r.obs.start as u32,
                    r.menu.start as u32,
                    (r.menu.len() / STRIDE) as u32,
                ],
            );
        }
        send(
            &mut buf,
            f.observations.iter().chain(&f.options).map(|&w| w as u32),
        );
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
        choices.clear();
        choices.extend(
            buf[..4 * n]
                .chunks_exact(4)
                .map(|w| u32::from_le_bytes(w.try_into().unwrap()) as usize),
        );
        env.step(&choices, &mut done)?;
        for &(lane, side) in &done {
            terminal.extend([active[lane].take().unwrap() as u32, side as u32]);
        }
    }
}
