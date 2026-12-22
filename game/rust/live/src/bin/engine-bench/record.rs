//! Synthetic replay rows for the two-seat manual schema. These do not
//! contain a live recovery image and must never enter a player database.
use super::{ManualMatch, Result, Side, Value, black_box, json};
use std::io::Write;
use trace7_archive::Branch;
use trace7_live::manual::facts;
use trace7_record::{Codec, Writer};

pub struct Recorder {
    writer: Writer,
    parent: Vec<u8>,
    input: Vec<u8>,
    frame: Vec<u8>,
}

impl Recorder {
    pub fn new() -> Self {
        Self {
            writer: Writer::with_codec(Codec::PostcardFast),
            parent: vec![],
            input: vec![],
            frame: vec![0; 1024 * 1024],
        }
    }

    pub fn save(
        &mut self,
        game: &ManualMatch,
        played: Option<(Side, &'static str)>,
        check: Option<(&mut Branch, &mut dyn Write)>,
    ) -> Result<usize> {
        let rev = game.revision();
        let view = |seat: Side| {
            game.view(seat).unwrap_or_else(|| {
                let g = game.trusted_game();
                json!({"side":seat.name(), "turn":g.turn,
                    "winner":g.winner.map(Side::name), "winCondition":g.reason})
            })
        };
        let corp = view(Side::Corp);
        let runner = view(Side::Runner);
        let north = serde_json::to_vec(&corp)?;
        let south = serde_json::to_vec(&runner)?;
        black_box((&north, &south));
        let playback = match played {
            Some((actor, kind)) => json!({"actor":actor.name(),"kind":kind}),
            None => json!({"kind":"opening"}),
        };
        let mut row = json!({"formatVersion":3,"build":"manual","rev":rev,"reversible":false,
            "state":{"playbackOnly":true}});
        if rev > 0 {
            row["base"] = (rev - 1).into();
        } else {
            self.parent.clear();
        }
        row["playback"] = playback;
        row["state"]["facts"] = facts::capture(corp, runner)?;
        self.input.clear();
        serde_json::to_writer(&mut self.input, &row)?;
        let n = self
            .writer
            .encode(&self.parent, &self.input, &mut self.frame)
            .ok_or("Manual position could not be recorded")?;
        std::mem::swap(&mut self.parent, &mut self.input);
        let frame = black_box(&self.frame[..n]);
        if let Some((branch, out)) = check {
            if !frame.starts_with(b"T7\x05\x01") {
                return Err("Expected compressed Postcard".into());
            }
            let rev = i32::try_from(rev)?;
            let mut batch = Vec::with_capacity(n + 12);
            batch.extend_from_slice(&rev.to_le_bytes());
            batch.extend_from_slice(&(rev - 1).to_le_bytes());
            batch.extend_from_slice(&(n as u32).to_le_bytes());
            batch.extend_from_slice(frame);
            // Every row is a potential rewind target. Verify it as the head.
            let recovered: Value = serde_json::from_slice(branch.batch(&batch, true)?)?;
            let step = &recovered[0][0];
            if step[1] != row["state"] || step[0]["playback"] != row["playback"] {
                return Err("Restored stack differs from the saved position".into());
            }
            out.write_all(b"[")?;
            out.write_all(&north)?;
            out.write_all(b",")?;
            out.write_all(&south)?;
            out.write_all(b",")?;
            serde_json::to_writer(&mut *out, &step[1]["facts"])?;
            out.write_all(b"]\n")?;
        }
        Ok(n)
    }
}
