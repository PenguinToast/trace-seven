//! E1082. A stateless alternative to the per-seat actor cache.
//! A collision can waste work but can never establish equality.
use super::{Entry, MAX, Piece, Route, WIDTH, links, pieces};

const SLOTS: usize = 1 << 15;

pub(super) struct Batch {
    rows: Vec<Piece>,
    table: Vec<u32>,
    inverse: Vec<u32>,
}

fn slot(piece: &Piece) -> usize {
    let mut hash = 0u64;
    for word in piece.chunks_exact(8) {
        hash = (hash ^ u64::from_le_bytes(word.try_into().unwrap()))
            .wrapping_mul(0x9e3779b97f4a7c15)
            .rotate_left(23);
    }
    hash as usize & (SLOTS - 1)
}

impl Batch {
    pub(super) fn inverse(&self, len: usize) -> &[u32] {
        &self.inverse[..len]
    }

    pub(super) fn new() -> Self {
        Self {
            rows: Vec::with_capacity(WIDTH * MAX),
            table: vec![0; SLOTS],
            inverse: vec![0; WIDTH * MAX],
        }
    }

    fn append(&mut self, board: &[Piece], base: usize, plan: &mut Vec<Route>) {
        let mut single = [true; MAX];
        for (i, row) in board.iter().enumerate() {
            for link in links(row) {
                if link != 0 {
                    single[i] = false;
                    single[link - 1] = false;
                }
            }
        }
        let start = plan.len();
        for (i, row) in board.iter().enumerate() {
            let next = plan.len() as u32;
            if single[i] {
                let cell = &mut self.table[slot(row)];
                if *cell != 0 && self.rows[*cell as usize - 1] == *row {
                    self.inverse[base + i] = *cell - 1;
                    continue;
                }
                *cell = next + 1;
            }
            self.rows.push(*row);
            self.inverse[base + i] = next;
            plan.push([(base + i) as u32, 0, 0]);
        }
        for r in &mut plan[start..] {
            let [a, b] = links(&board[r[0] as usize - base]).map(|link| {
                if link == 0 {
                    0
                } else {
                    self.inverse[base + link - 1] + 1
                }
            });
            r[1] = a;
            r[2] = b;
        }
    }

    pub(super) fn route(
        &mut self,
        body: &[u8],
        batch: &[Entry],
        stride: usize,
        plan: &mut Vec<Route>,
    ) {
        self.table.fill(0);
        self.rows.clear();
        self.inverse[..batch.len() * stride].fill(0);
        for (i, r) in batch.iter().enumerate() {
            self.append(pieces(body, *r), i * stride, plan);
        }
    }

    // Verify multiplicity and channel addresses independently. Ignore
    // padded positions: a separate mask must zero their lookup addresses.
    pub(super) fn check(&self, body: &[u8], batch: &[Entry], stride: usize, plan: &[Route]) {
        let mut count = vec![0; plan.len()];
        for (i, r) in batch.iter().enumerate() {
            for (j, row) in pieces(body, *r).iter().enumerate() {
                let source = self.inverse[i * stride + j] as usize;
                count[source] += 1;
                assert_eq!(&self.rows[source], row);
                let origin = plan[source][0] as usize;
                assert!(origin <= i * stride + j);
                assert_eq!(&pieces(body, batch[origin / stride])[origin % stride], row);
            }
        }
        assert!(count.iter().all(|&k| k > 0));
        for (i, r) in batch.iter().enumerate() {
            let base = i * stride;
            for (j, row) in pieces(body, *r).iter().enumerate() {
                let source = self.inverse[base + j] as usize;
                for (channel, k) in links(row).into_iter().enumerate() {
                    let target = plan[source][1 + channel] as usize;
                    if k == 0 {
                        assert_eq!(target, 0);
                    } else {
                        assert_eq!(count[source], 1);
                        assert_eq!(count[target - 1], 1);
                        assert_eq!(plan[source][0] as usize, base + j);
                        assert_eq!(plan[target - 1][0] as usize, base + k - 1);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_share_equal_rows_that_send_or_receive() {
        let mut batch = Batch::new();
        let mut plan = Vec::new();
        let a = [0; 64];
        let mut b = a;
        b[40] = 3;
        b[42] = 3;
        for base in [0, MAX] {
            batch.append(&[a, b, a, a], base, &mut plan);
        }
        assert_eq!(
            plan,
            [[0, 0, 0], [1, 3, 3], [2, 0, 0], [193, 5, 5], [194, 0, 0]]
        );
        assert_eq!(batch.inverse[MAX + 3], 0);
    }

    #[test]
    fn collisions_only_reduce_hits() {
        let mut batch = Batch::new();
        let mut plan = Vec::new();
        let a = [0; 64];
        let mut b = a;
        b[63] = 1;
        batch.append(&[a], 0, &mut plan);
        batch.table[slot(&b)] = 1;
        batch.append(&[b, b], MAX, &mut plan);
        assert_eq!(plan.len(), 2);
        assert_eq!(batch.inverse[MAX + 1], 1);
    }
}
