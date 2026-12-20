//! Exercise the same byte layout and decoder ABI as the offline Linux replay.
#[path = "../board_expand.rs"]
mod expand;
#[path = "../board_reuse.rs"]
mod reuse;

use expand::{board_decode, board_drop, board_new};
use reuse::Boards;

struct Receiver(*mut std::ffi::c_void);

impl Receiver {
    fn new() -> Self {
        Self(board_new())
    }

    fn read(&mut self, wire: &[u8], n: u32, done: u32) -> Option<Vec<u8>> {
        let len = u32::from_le_bytes(wire[..4].try_into().unwrap()) as usize;
        let mut raw = vec![0; len];
        let code = unsafe {
            board_decode(
                self.0,
                wire.as_ptr(),
                wire.len(),
                n,
                done,
                raw.as_mut_ptr(),
                len,
            )
        };
        (code == 0).then_some(raw)
    }
}

impl Drop for Receiver {
    fn drop(&mut self) {
        unsafe { board_drop(self.0) };
    }
}

fn row(deal: u32, seat: i16, count: i16, change: i16) -> Vec<i16> {
    let mut words = vec![0; 52 + 33 * count as usize + 36];
    words[..5].copy_from_slice(&[count, 1, -1, 0, seat]);
    for i in 0..count as usize {
        words[52 + i * 32] = 200 + i as i16 + seat * 800 + deal as i16;
    }
    words[53] = change;
    *words.last_mut().unwrap() = -1;
    words
}

fn frame(tx: &mut Boards, entries: &[(u32, Vec<i16>)]) -> (Vec<u8>, Vec<u8>) {
    let mut out = Vec::new();
    let mut expected = Vec::new();
    tx.size = 0;
    for (deal, words) in entries {
        tx.write(&mut out, *deal as usize, words).unwrap();
        expected.extend(deal.to_le_bytes());
        expected.extend((words.len() as u32).to_le_bytes());
        expected.extend(words.iter().flat_map(|n| n.to_le_bytes()));
    }
    let mut wire = tx.size.to_le_bytes().to_vec();
    wire.extend_from_slice(out.as_flattened());
    (wire, expected)
}

#[test]
fn seat_and_deal_histories_survive_reordering_growth_and_shrinkage() {
    let mut send = Boards::new();
    let mut recv = Receiver::new();
    for (width, seat, change) in [(70, 0, 4), (70, 1, 7), (70, 0, 5), (32, 0, 5), (70, 0, 5)] {
        let mut rows = [(0, row(0, seat, width, change)), (1, row(1, seat, 35, 6))];
        if change == 5 {
            rows.reverse();
        }
        let (wire, expected) = frame(&mut send, &rows);
        assert_eq!(recv.read(&wire, 2, 0), Some(expected));
    }
}

#[test]
fn never_reuse_another_seats_unseen_cards_or_a_retired_deal() {
    let mut send = Boards::new();
    let first = [(0, row(0, 0, 65, 1))];
    let (full, raw) = frame(&mut send, &first);
    let (delta, _) = frame(&mut send, &first);
    assert!(delta.len() * 5 < full.len());
    assert!(Receiver::new().read(&delta, 1, 0).is_none());
    let mut receiver = Receiver::new();
    assert_eq!(receiver.read(&full, 1, 0), Some(raw));
    let mut other = delta.clone();
    other[4 + 8 + 8] = 1;
    assert!(receiver.read(&other, 1, 0).is_none());
    assert!(
        receiver.read(&delta, 1, 0).is_none(),
        "broken stream reused"
    );

    let mut retired = Receiver::new();
    retired.read(&full, 1, 0).unwrap();
    let mut terminal = vec![0; 20];
    terminal[0] = 16;
    retired.read(&terminal, 0, 1).unwrap();
    assert!(retired.read(&full, 1, 0).is_none());
}

#[test]
fn missing_new_rows_invalid_masks_and_duplicate_deals_fail_closed() {
    let mut tx = Boards::new();
    let one = [(0, row(0, 1, 33, 1))];
    let (complete, _) = frame(&mut tx, &one);
    let (mut repeated, _) = frame(&mut tx, &one);
    let (short, _) = frame(&mut tx, &[(0, row(0, 1, 32, 1))]);
    let mut rx = Receiver::new();
    rx.read(&complete, 1, 0).unwrap();
    rx.read(&short, 1, 0).unwrap();
    assert!(rx.read(&repeated, 1, 0).is_none());
    let mut rx = Receiver::new();
    rx.read(&complete, 1, 0).unwrap();
    repeated[4 + 8 + 104 + 4] = 2;
    assert!(rx.read(&repeated, 1, 0).is_none());
    let (dup, _) = frame(&mut Boards::new(), &[one[0].clone(), one[0].clone()]);
    assert!(Receiver::new().read(&dup, 2, 0).is_none());
    assert!(
        Receiver::new()
            .read(&complete[..complete.len() - 1], 1, 0)
            .is_none()
    );
}
