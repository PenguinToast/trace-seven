//! Convert authorized positions to a browser replay in branch order. Only
//! older formats need to retain a full board for each output position.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::{Compression, write::GzEncoder};
use std::io::{self, Write};

pub(in super::super) struct Tape {
    format: Format,
    previous: Option<Board>,
    entries: Vec<Value>,
    messages: Vec<Value>,
    labels: Vec<Value>,
    expanded: usize,
    encoded: usize,
    last: Option<(i32, Value)>,
    positions: usize,
    legacy_move: Option<usize>,
    bookmark: Option<usize>,
    reported_revision: Option<i64>,
    reported_move: Option<usize>,
}

impl Tape {
    pub(in super::super) fn new(frame: &Value, brief: &Value) -> Result<Self, String> {
        let format = match integer(&frame["formatVersion"]) {
            Ok(3) => Format::Playback,
            Ok(2) => Format::Compact,
            _ => Format::Expanded,
        };
        let legacy_move = if format == Format::Playback
            && let Some(m) = frame.get("legacyMove")
        {
            Some(usize::try_from(integer(m)?).map_err(|_| INVALID)?)
        } else {
            None
        };
        Ok(Self {
            format,
            previous: None,
            entries: Vec::new(),
            messages: Vec::new(),
            labels: Vec::new(),
            expanded: 0,
            encoded: 1024, // The final envelope also checks its exact serialized size.
            last: None,
            positions: 0,
            legacy_move,
            bookmark: None,
            reported_revision: brief.get("reportedRevision").map(integer).transpose()?,
            reported_move: None,
        })
    }

    pub(in super::super) fn push(&mut self, side: &str, position: Position) -> Result<(), String> {
        let Position {
            rev,
            at,
            label,
            view,
            movement,
        } = position;
        let mut view = view.value;
        let opening = self.positions == 0;
        let kind = movement["kind"].as_str().ok_or(INCOMPLETE)?;
        let actor = if opening {
            side
        } else {
            seat(&movement["actor"])?
        };
        if (kind == "opening") != opening
            || (actor != side && side != "omni" && !matches!(kind, "private" | "preference"))
        {
            return Err(INCOMPLETE.into());
        }

        // A preference can be the final revision or the reported revision.
        // In v3 its cursor still points to the preceding visible decision.
        self.last = Some((rev, view["winner"].clone()));
        let playback = self.format == Format::Playback;
        if !playback || kind != "preference" {
            if self.entries.len() >= 30_000 {
                return Err(TOO_LARGE.into());
            }
            if self.format == Format::Expanded {
                messages::expand(&mut view)?;
            }
            if !playback {
                view["actions"] = json!([]);
            }
            let Value::Object(current) = view else {
                return Err(INCOMPLETE.into());
            };
            if playback {
                // Even a tiny delta restores an entire board in the browser.
                self.charge(expanded_bytes(&current)?)?;
                let private = kind == "private";
                let mut entry = json!({});
                entry["move"] = movement;
                let entry = append(&mut self.previous, current, entry, at, private);
                // Move facts, especially historical captions, can dwarf the
                // board delta. Bound retained entries before final assembly.
                let bytes = byte_len(&entry)? + usize::from(!self.entries.is_empty());
                if bytes > MAX_BYTES - self.encoded {
                    return Err(TOO_LARGE.into());
                }
                self.encoded += bytes;
                self.entries.push(entry);
            } else {
                let (caption, message) = legacy_caption(actor, side, &label, opening);
                self.charge(byte_len(&current)? + byte_len(&caption)? + byte_len(&message)? + 3)?;
                if self.format == Format::Expanded {
                    self.labels.push(Value::String(caption));
                }
                self.messages.push(message);
                self.entries.push(Value::Object(current));
            }
        }

        // Match source indices rather than revision numbers across rewinds.
        // Updating up to the target also clamps an old bookmark past EOF.
        let cursor = self.entries.len() - 1;
        if self
            .legacy_move
            .is_some_and(|target| self.positions <= target)
        {
            self.bookmark = Some(cursor);
        }
        if self.reported_revision == Some(i64::from(rev)) {
            self.reported_move = Some(cursor);
        }
        self.positions += 1;
        Ok(())
    }

    fn charge(&mut self, bytes: usize) -> Result<(), String> {
        if bytes > MAX_BYTES - self.expanded {
            return Err(TOO_LARGE.into());
        }
        self.expanded += bytes;
        Ok(())
    }

    pub(in super::super) fn finish(
        self,
        frame: &Value,
        brief: &Value,
        side: &str,
        clicks: Option<(usize, usize)>,
        prints: RecordingPrints,
    ) -> Result<Value, String> {
        let (rev, winner) = self.last.ok_or(INCOMPLETE)?;
        if (brief["archivedBranch"] != true && winner != brief["winner"])
            || brief.get("head").is_some_and(|head| *head != rev)
        {
            return Err(INCOMPLETE.into());
        }
        let mut tape = json!({
            "formatVersion":self.format as u8, "perspective":side, "branch":brief["branch"],
            "version":brief["version"].as_str().unwrap_or("native"),
        });
        prints.attach(&mut tape);
        for name in ["deckFormats", "cardBacks", "cardAnimations"] {
            if !brief[name].is_null() {
                tape[name] = brief[name].clone();
            }
        }
        if self.reported_revision.is_some() {
            tape["reportedMove"] = self
                .reported_move
                .ok_or("The reported position is no longer available.")?
                .into();
        }
        if self.format == Format::Playback {
            tape["steps"] = Value::Array(self.entries);
            if let Some((draw, credit)) = clicks
                && frame["stats"] == true
                && side == brief["side"]
            {
                tape["opponentClicks"] = json!({"basicDraw":draw,"basicCredit":credit});
            }
        } else {
            tape["views"] = Value::Array(self.entries);
            tape["decisionMessages"] = Value::Array(self.messages);
            if self.format == Format::Expanded {
                tape["decisions"] = Value::Array(self.labels);
            }
        }
        if frame["compression"] == "gzip" {
            let bytes = serde_json::to_vec(&tape).map_err(|_| INCOMPLETE)?;
            if bytes.len() + 1024 > MAX_BYTES {
                return Err(TOO_LARGE.into());
            }
            let mut encoder = GzEncoder::new(Vec::new(), Compression::new(3));
            encoder.write_all(&bytes).map_err(|_| INCOMPLETE)?;
            let compressed = encoder.finish().map_err(|_| INCOMPLETE)?;
            if compressed.len().div_ceil(3) * 4 + 32 < bytes.len() {
                tape = json!({"encoding":"gzip","data":STANDARD.encode(compressed)});
            }
        } else if byte_len(&tape)? + 1024 > MAX_BYTES {
            return Err(TOO_LARGE.into());
        }
        if let Some(bookmark) = self.bookmark {
            let mut wrapper = json!({"bookmark":bookmark});
            wrapper["replay"] = tape;
            return Ok(wrapper);
        }
        Ok(tape)
    }
}

// Count the exact escaped JSON size without allocating a second copy.
pub(super) fn byte_len(value: &impl Serialize) -> Result<usize, String> {
    struct Size(usize);
    impl Write for Size {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0 += bytes.len();
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut size = Size(0);
    serde_json::to_writer(&mut size, value).map_err(|_| INCOMPLETE)?;
    Ok(size.0)
}

// Browser reconstruction always adds an empty actions array. An empty
// board needs no leading comma and an existing actions member is replaced.
fn expanded_bytes(board: &Board) -> Result<usize, String> {
    let bytes = byte_len(board)?;
    if let Some(actions) = board.get("actions") {
        Ok(bytes - byte_len(actions)? + b"[]".len())
    } else {
        Ok(bytes + usize::from(!board.is_empty()) + br#""actions":[]"#.len())
    }
}

#[cfg(test)]
mod tests;
