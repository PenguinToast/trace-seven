//! Offline shadow transport for fixed compact-9 replay. The full state,
//! menu, labels and terminal records are always sent. Board locations
//! are compared to the previous observation of the same deal AND seat.
//! A set mask bit means a new 32-word card row immediately follows.

const HEAD: usize = 52;
const WIDTH: usize = 32;

pub struct Boards {
    previous: Vec<Vec<[i16; WIDTH]>>,
    pub size: u32,
}

impl Boards {
    pub fn new() -> Self {
        Self {
            previous: vec![Vec::new(); 432 * 2],
            size: 0,
        }
    }

    pub fn write(
        &mut self,
        out: &mut Vec<[u8; 2]>,
        deal: usize,
        words: &[i16],
    ) -> Result<(), &'static str> {
        if words.len() < HEAD || deal >= 432 || !matches!(words[4], 0 | 1) {
            return Err("Invalid board seat");
        }
        let count = words[0] as usize;
        let actions = words[1] as usize;
        if !(1..=1024).contains(&count)
            || !(1..=32767).contains(&actions)
            || words.len() != HEAD + 33 * count + 36 * actions
        {
            return Err("Invalid board shape");
        }
        let previous = &mut self.previous[deal * 2 + words[4] as usize];
        let end = HEAD + WIDTH * count;
        self.size = self
            .size
            .checked_add(8 + words.len() as u32 * 2)
            .ok_or("Board frame too large")?;
        for n in [deal as u32, words.len() as u32] {
            out.push((n as u16).to_le_bytes());
            out.push(((n >> 16) as u16).to_le_bytes());
        }
        out.extend(words[..HEAD].iter().map(|x| x.to_le_bytes()));
        let (rows, _) = words[HEAD..end].as_chunks::<WIDTH>();
        let known = previous.len();
        previous.resize(count, [0; WIDTH]);
        for (group, chunk) in rows.chunks(32).enumerate() {
            let start = out.len();
            out.extend([[0; 2]; 2]);
            let mut mask = 0u32;
            for (i, row) in chunk.iter().enumerate() {
                let at = group * 32 + i;
                let old = &mut previous[at];
                if at >= known || row != old {
                    mask |= 1 << i;
                    out.extend(row.iter().map(|x| x.to_le_bytes()));
                    *old = *row;
                }
            }
            out[start] = (mask as u16).to_le_bytes();
            out[start + 1] = ((mask >> 16) as u16).to_le_bytes();
        }
        out.extend(words[end..].iter().map(|x| x.to_le_bytes()));
        Ok(())
    }
}
