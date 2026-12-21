//! E1051 experimental codec for a private shadow-policy pipe.
//! Only exact runs of whole board records from the last observation
//! of the same seat in the same deal can be omitted. Always send the
//! complete global state and legal menu. Compact labels must be blank.

pub fn encode(
    buf: &mut Vec<[u8; 2]>,
    cache: &mut [Vec<i16>],
    deal: usize,
    words: &[i16],
) -> Result<(), &'static str> {
    if words.len() < 52
        || words[0] < 1
        || words[1] < 1
        || words[2..4] != [-1, 0]
        || !matches!(words[4], 0 | 1)
        || deal >= 432
    {
        return Err("Bad compact header");
    }
    let b = words[0] as usize;
    if words.len() != 52 + 33 * b + 36 * words[1] as usize
        || words[words.len() - b..].iter().any(|&w| w != -1)
    {
        return Err("Bad compact layout or nonempty training targets");
    }
    let index = deal * 2 + words[4] as usize;
    let prior = cache.get_mut(index).ok_or("Short cache")?;
    let board = &words[52..52 + 32 * b];
    let old = prior.as_chunks::<32>().0;
    let new = board.as_chunks::<32>().0;
    let front = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let back = old[front..]
        .iter()
        .rev()
        .zip(new[front..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    buf.extend(
        (deal as u32)
            .to_le_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .copied(),
    );
    buf.extend([(front as u16).to_le_bytes(), (back as u16).to_le_bytes()]);
    buf.extend(words[..52].iter().map(|w| w.to_le_bytes()));
    buf.extend(
        board[32 * front..32 * (b - back)]
            .iter()
            .map(|w| w.to_le_bytes()),
    );
    buf.extend(
        words[52 + 32 * b..words.len() - b]
            .iter()
            .map(|w| w.to_le_bytes()),
    );
    if front < b || old.len() != b {
        prior.clear();
        prior.extend_from_slice(board);
    }
    Ok(())
}
