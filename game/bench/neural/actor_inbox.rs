//! E1078. Plan narrower board projection on actual actor frames. CPU only.
#[path = "../rust/frame_offsets.rs"]
mod offsets;
#[path = "actor_within.rs"]
mod within;

use std::io::{self, Read, Write};
use std::time::Instant;

const GAMES: usize = 432;
const WIDTH: usize = 384;
const MAX: usize = 192;
type Piece = [u8; 64];
type Entry = [i32; 8];

#[derive(Default)]
struct Previous {
    board: Vec<Piece>,
    incident: Vec<bool>,
}

fn links(p: &Piece) -> [usize; 2] {
    [40, 42].map(|i| u16::from_le_bytes([p[i], p[i + 1]]) as usize)
}

// A packed output slot writes its own dense address. Links retain channel,
// multiplicity and source order. Address zero still denotes no destination.
type Route = [u32; 3];

impl Previous {
    fn route(&mut self, board: &[Piece], base: usize, plan: &mut Vec<Route>) {
        let mut incident = [false; MAX];
        for (i, piece) in board.iter().enumerate() {
            for link in links(piece) {
                if link > 0 {
                    incident[i] = true;
                    incident[link - 1] = true;
                }
            }
        }
        let mut index = [0u32; MAX];
        let first = plan.len();
        for (i, piece) in board.iter().enumerate() {
            // Reuse only exactly equal, isolated slots in both observations.
            // Thus losing the last incoming message invalidates a receiver.
            if incident[i] || i >= self.board.len() || self.incident[i] || *piece != self.board[i] {
                plan.push([(base + i) as u32, 0, 0]);
                index[i] = plan.len() as u32;
            }
        }
        for r in &mut plan[first..] {
            let [a, b] = links(&board[r[0] as usize - base])
                .map(|link| if link == 0 { 0 } else { index[link - 1] });
            r[1] = a;
            r[2] = b;
        }
        self.board.clear();
        self.board.extend_from_slice(board);
        self.incident.clear();
        self.incident.extend_from_slice(&incident[..board.len()]);
    }
}

fn pieces(body: &[u8], row: Entry) -> &[Piece] {
    let at = 2 * (row[2] as usize + 52);
    body[at..at + row[3] as usize * 64].as_chunks::<64>().0
}

// Untimed, independent validation. Compare every restored address and every
// visible word rather than just a count or hash. No omitted slot may have an
// incoming *or* outgoing message on either side of a reuse.
fn check(now: &[Piece], old: &mut Vec<Piece>, base: usize, plan: &[Route], cursor: &mut usize) {
    let mut omitted = [false; MAX];
    for (i, row) in now.iter().enumerate() {
        if plan.get(*cursor).is_some_and(|r| r[0] as usize == base + i) {
            for (channel, address) in links(row).into_iter().enumerate() {
                let packed = plan[*cursor][channel + 1] as usize;
                if address == 0 {
                    assert_eq!(packed, 0);
                } else {
                    assert!(packed > 0);
                    assert_eq!(plan[packed - 1][0] as usize, base + address - 1);
                }
            }
            *cursor += 1;
        } else {
            assert_eq!(old.get(i), Some(row));
            omitted[i] = true;
        }
    }
    for board in [now, old.as_slice()] {
        for (i, row) in board.iter().enumerate() {
            for link in links(row) {
                if link > 0 {
                    assert!(!omitted[i] && !omitted[link - 1]);
                }
            }
        }
    }
    old.clear();
    old.extend_from_slice(now);
}

fn main() {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut rows = [[0i32; 8]; WIDTH];
    let mut prior: Vec<Previous> = (0..2 * GAMES).map(|_| Previous::default()).collect();
    let mut reference = vec![Vec::new(); 2 * GAMES];
    let mut plan = Vec::with_capacity(WIDTH * MAX);
    let mut body = Vec::new();
    let export = std::env::args().nth(2).is_some_and(|s| s == "--export");
    let mut within = std::env::args().nth(1).map(|s| {
        assert_eq!(s, "--within");
        within::Batch::new()
    });
    loop {
        let mut header = [0u8; 16];
        input.read_exact(&mut header).unwrap();
        let [magic, bytes, count, done] =
            [0, 4, 8, 12].map(|i| u32::from_le_bytes(header[i..i + 4].try_into().unwrap()));
        assert_eq!(magic, 0x37545003 + 31);
        assert!(bytes <= 1 << 29 && count <= WIDTH as u32);
        body.resize(bytes as usize, 0);
        input.read_exact(&mut body).unwrap();
        let start = Instant::now();
        // SAFETY: body and rows are distinct, stable buffers of the stated lengths.
        let n = unsafe {
            offsets::frame_offsets_v1(
                body.as_ptr(),
                body.len(),
                count,
                done,
                GAMES as u32,
                rows.as_mut_ptr().cast(),
                WIDTH as u32,
            )
        };
        assert_eq!(n, count as i32);
        let decode_ns = start.elapsed().as_nanos();
        if n == 0 {
            break;
        }
        let batch = &rows[..n as usize];
        let board = batch.iter().map(|r| r[3] as usize).max().unwrap();
        let menu = batch.iter().map(|r| r[4]).max().unwrap();
        let stride = if board <= 160 && menu <= 32 { 160 } else { MAX };
        let live: i32 = batch.iter().map(|r| r[3]).sum();
        let slot = |r: &Entry| (2 * r[0] + r[1]) as usize;
        let start = Instant::now();
        plan.clear();
        if board <= MAX && menu <= 64 && count > 32 {
            if let Some(router) = &mut within {
                router.route(&body, batch, stride, &mut plan);
            } else {
                for (i, r) in batch.iter().enumerate() {
                    prior[slot(r)].route(pieces(&body, *r), i * stride, &mut plan);
                }
            }
        } else {
            // Never consume state from a dynamic or tail observation.
            for r in batch {
                prior[slot(r)].board.clear();
            }
        }
        let route_ns = start.elapsed().as_nanos();
        if board <= MAX && menu <= 64 && count > 32 {
            if let Some(router) = &within {
                router.check(&body, batch, stride, &plan);
            } else {
                let mut cursor = 0;
                for (i, r) in batch.iter().enumerate() {
                    check(
                        pieces(&body, *r),
                        &mut reference[slot(r)],
                        i * stride,
                        &plan,
                        &mut cursor,
                    );
                }
                assert_eq!(cursor, plan.len());
            }
        } else {
            for r in batch {
                reference[slot(r)].clear();
            }
        }
        writeln!(
            output,
            "{count} {board} {menu} {live} {} {decode_ns} {route_ns}",
            plan.len()
        )
        .unwrap();
        if export {
            let inverse = within.as_ref().unwrap().inverse(batch.len() * stride);
            let mut words = Vec::with_capacity(4 * (plan.len() * 3 + inverse.len()));
            for word in plan.iter().flatten().chain(inverse) {
                words.extend_from_slice(&word.to_le_bytes());
            }
            output.write_all(&words).unwrap();
            break;
        }
        output.flush().unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(a: u8, b: u8) -> Piece {
        let mut p = [0; 64];
        p[40] = a;
        p[42] = b;
        p
    }

    #[test]
    fn both_channels_survive_compaction_and_deletion() {
        let mut prev = Previous::default();
        let none = row(0, 0);
        let board = [none, row(4, 2), none, none, row(4, 4)];
        let mut plan = Vec::new();
        prev.route(&board, 0, &mut plan);
        assert_eq!(plan.len(), 5);
        plan.truncate(1);
        prev.route(&board, MAX, &mut plan);
        assert_eq!(&plan[1..], &[[193, 3, 2], [195, 0, 0], [196, 3, 3]]);
        plan.clear();
        prev.route(&[none; 4], 0, &mut plan);
        assert_eq!(plan, [[1, 0, 0], [3, 0, 0]]);
        plan.clear();
        prev.route(&[none; 5], 0, &mut plan);
        assert_eq!(plan, [[4, 0, 0]]);
    }

    #[test]
    fn changed_word_and_separate_seat() {
        let mut a = Previous::default();
        let mut b = Previous::default();
        let mut board = [row(0, 0); 2];
        a.route(&board, 0, &mut Vec::new());
        board[0][63] = 1;
        let mut plan = Vec::new();
        a.route(&board, 0, &mut plan);
        b.route(&board, MAX, &mut plan);
        assert_eq!(plan, [[0, 0, 0], [192, 0, 0], [193, 0, 0]]);
    }
}
