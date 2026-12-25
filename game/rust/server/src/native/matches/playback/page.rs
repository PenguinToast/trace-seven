//! Build detailed log deltas as positions arrive. Retain only the browser's
//! response and the last compact board needed to compute the next patch.
use super::{Board, INCOMPLETE, PAGE_SIZE, Position, RECENT, RecordingPrints, append, tape};
use serde_json::{Value, json};

pub(super) struct Page {
    after: i64,
    previous: Option<Board>,
    response: Value,
    entries: Vec<Value>,
    // Only a forward page has a byte budget. The context board is free.
    bytes: Option<usize>,
}

impl Page {
    pub(super) fn forward(after: i64) -> Self {
        Self {
            after,
            previous: None,
            response: json!({}),
            entries: Vec::new(),
            bytes: Some(0),
        }
    }

    pub(super) fn recent(first: i32, length: usize) -> Self {
        let after = if length > RECENT {
            i64::from(first)
        } else {
            -1
        };
        Self {
            bytes: None,
            ..Self::forward(after)
        }
    }

    pub(super) fn complete(&self) -> bool {
        let count = self.entries.len();
        match self.bytes {
            None => count == RECENT,
            Some(bytes) => {
                count == PAGE_SIZE || (count.is_multiple_of(RECENT) && bytes >= 1024 * 1024)
            }
        }
    }

    pub(super) fn push(
        &mut self,
        position: Position,
        prints: &mut RecordingPrints,
    ) -> Result<(), String> {
        let Position { rev, at, view, .. } = position;
        if i64::from(rev) < self.after || self.complete() {
            return Ok(());
        }
        // A missing cursor on a rewound branch must never turn into an
        // opening board, even when reading an archive without a path index.
        let context = i64::from(rev) == self.after;
        if self.after >= 0 && self.previous.is_none() && !context {
            return Err(INCOMPLETE.into());
        }
        let mut view = view.value;
        let current = view.as_object_mut().ok_or(INCOMPLETE)?;
        current.remove("choices");
        current.remove("decklist");
        for seat in ["corp", "runner"] {
            current
                .get_mut(seat)
                .and_then(Value::as_object_mut)
                .ok_or(INCOMPLETE)?
                .remove("deckOrder");
        }
        // An omni log page omits the decks. Its artwork must not identify
        // undealt cards through pins collected from the untrimmed tape.
        prints.visit(&view);
        let Value::Object(current) = view else {
            return Err(INCOMPLETE.into());
        };
        if context {
            self.response["previous"] = json!({"step":rev,"board":current});
            self.previous = Some(current);
            return Ok(());
        }
        let entry = append(&mut self.previous, current, json!({"step":rev}), at, true);
        if let Some(bytes) = &mut self.bytes {
            *bytes += tape::byte_len(&entry)? + 1;
        }
        self.entries.push(entry);
        Ok(())
    }

    pub(super) fn finish(mut self, prints: RecordingPrints) -> Result<Value, String> {
        if self.entries.is_empty() {
            return Err(INCOMPLETE.into());
        }
        prints.attach(&mut self.response);
        self.response["steps"] = Value::Array(self.entries);
        Ok(self.response)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Stream, projection_range, tests::recording};
    use super::*;

    #[test]
    fn detailed_log_cuts_at_a_batch_boundary_and_resumes_from_the_exact_board() {
        let (mut brief, steps) = recording("runner");
        brief["revision"] = 69.into();
        // Revisions 2 and 3 belonged to an abandoned fork.
        let path: Vec<_> = [(0, -1), (1, 0), (4, 1)]
            .into_iter()
            .chain((5..=69).map(|rev| (rev, rev - 1)))
            .collect();
        let pins = json!({"hedge_fund":"01110","sure_gamble":"01050"});
        let read = |frame: &Value, large_at: i32, indexed: bool| {
            let mut stream = Stream::new("log", frame, &brief).unwrap();
            stream.prints = RecordingPrints::new([Some(&pins), None]);
            let range = projection_range("log", frame, &brief, &path).unwrap();
            if indexed {
                stream.start_page(&path[range.clone()]);
            }
            let mut cutoff = None;
            for (i, &(rev, _)) in path.iter().enumerate() {
                if indexed && rev != 0 && !range.contains(&i) {
                    continue;
                }
                let mut step = steps[usize::from(rev != 0)].clone();
                step.rev = rev;
                let view = step.view.test_mut();
                view["runner"]["credits"] = rev.into();
                if rev == large_at {
                    // Only the escaped wire representation exceeds a MiB.
                    view["log"] = json!(["\"".repeat(512 * 1024)]);
                }
                if rev == 4 {
                    view["runner"]["hand"] = json!([{"id":"sure_gamble","uid":"one"}]);
                }
                if rev == 69 {
                    view["corp"]["discard"] = json!([{"id":"hedge_fund","uid":"two"}]);
                }
                stream.push(step).unwrap();
                if stream.page_complete() {
                    cutoff.get_or_insert(rev);
                    if indexed {
                        break;
                    }
                }
            }
            (stream.finish().unwrap(), cutoff)
        };
        let mut frame = json!({"details":true,"branch":1,"revision":69,"after":4});
        let (page, cutoff) = read(&frame, 5, true);
        assert_eq!(cutoff, Some(68));
        assert_eq!(page["previous"]["step"], 4);
        assert_eq!(page["steps"].as_array().unwrap().len(), 64);
        assert_eq!(page["steps"][0]["step"], 5);
        assert_eq!(page["printings"], json!({"sure_gamble":"01050"}));
        // Whole-branch callers may continue pushing positions past the limit.
        assert_eq!(read(&frame, 5, false).0, page);

        // The same large line on the context board does not count.
        let (longer, cutoff) = read(&frame, 4, true);
        assert_eq!(cutoff, None);
        assert_eq!(longer["steps"].as_array().unwrap().len(), 65);
        frame["after"] = 68.into();
        let (next, _) = read(&frame, 5, true);
        assert_eq!(next["previous"]["step"], 68);
        assert_eq!(next["previous"]["board"]["runner"]["credits"], 68);
        assert_eq!(next["steps"][0], longer["steps"][64]);
        assert_eq!(next["printings"], json!({"hedge_fund":"01110"}));

        // A recent read of the same interval must yield identical deltas,
        // whether the caller knows the selected suffix or streams all rows.
        let recent = json!({"details":true,"branch":1,"revision":68});
        assert_eq!(read(&recent, 5, true).0, page);
        assert_eq!(read(&recent, 5, false).0, page);
    }
}
