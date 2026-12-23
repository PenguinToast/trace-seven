//! Native match ownership. Keep a verified checkpoint separate from the
//! manual interpreter until all saved effects have typed continuations.
mod checkpoint;
pub use checkpoint::{Checkpoint, Player};
#[cfg(feature = "manual")]
pub mod manual;
pub use trace7_archive::{Error, MatchHistory, Viewer};

use std::io::{self, Read};

// Framing used by the storage reader. A branch is one complete, ordered
// sequence of PostgreSQL steps. Missing parents cannot be guessed from rev.
pub fn read_branch(mut input: impl Read) -> io::Result<MatchHistory> {
    let mut branch = MatchHistory::new();
    let mut frame = Vec::new();
    let mut header = [0u8; 12];
    while input.read(&mut header[..1])? != 0 {
        input.read_exact(&mut header[1..])?;
        let field = |start| i32::from_le_bytes(header[start..start + 4].try_into().unwrap());
        let size = field(8);
        if !(3..=8 * 1024 * 1024).contains(&size) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid recording size",
            ));
        }
        frame.resize(size as usize, 0);
        input.read_exact(&mut frame)?;
        branch
            .push(field(0), field(4), &frame)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    }
    if branch.is_empty() {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(branch)
}
