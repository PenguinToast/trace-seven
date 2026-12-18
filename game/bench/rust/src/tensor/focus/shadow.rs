//! Offline focus links, on copies of the already verified compact 8 rows.
//! Compare every option with the acting seat's linked TypeScript projection.
//! The baseline and shadow share history. Neither is a new policy profile.
use super::{Encoder, Label};
use crate::tensor::Choice;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

impl Encoder {
    pub(super) fn shadow_choices(&self, focus: Option<usize>) -> Result<Vec<Choice>, &'static str> {
        let mut rows = self.choices.clone();
        let Some(slot) = focus else {
            return Ok(rows);
        };
        let face = slot
            .checked_sub(1)
            .and_then(|i| self.board.get(i))
            .filter(|b| b[0] > 0 && matches!(b[1], 3..=13 | 15..=17))
            .ok_or("Invalid physical focus")?;
        let slot = i16::try_from(slot).map_err(|_| "Invalid physical focus slot")?;
        for row in &mut rows {
            // Preserve every existing source, including synthetic accesses
            // and tools. A printed option can name a different card from
            // its source. Its own print and any explicit target win.
            if row[2] != 0 {
                continue;
            }
            row[2] = slot;
            if row[0] == 0 {
                row[0] = face[0];
            }
            if row[3] == 0 {
                row[24..26].copy_from_slice(&face[2..4]);
            }
        }
        Ok(rows)
    }
}

pub(super) type Link = [i16; 5];

fn link(row: &Choice) -> Link {
    [row[0], row[2], row[3], row[24], row[25]]
}

#[derive(Default, Serialize)]
struct Differences {
    options: usize,
    menus: usize,
    print: usize,
    source: usize,
    target: usize,
    coordinates: usize,
}

impl Differences {
    fn record(&mut self, row: Link, expected: Link) {
        self.options += usize::from(row != expected);
        self.print += usize::from(row[0] != expected[0]);
        self.source += usize::from(row[1] != expected[1]);
        self.target += usize::from(row[2] != expected[2]);
        self.coordinates += usize::from(row[3..] != expected[3..]);
    }
}

#[derive(Default, Serialize)]
pub(super) struct Report {
    options: usize,
    before: Differences,
    after: Differences,
    // Sparse predictions for the offline recurrent probe. Only deal/step
    // coordinates, menu indices and visible compact tuples leave the verifier.
    edits: Vec<(usize, usize, usize, usize, Link, Link)>,
    patched: usize,
    repaired: usize,
    regressed: usize,
    wrong_patch: usize,
    residual: BTreeMap<&'static str, usize>,
}

impl Report {
    pub(super) fn check(
        &mut self,
        e: &Encoder,
        rows: &[Choice],
        prefix: usize,
        label: &Label<'_>,
    ) -> Result<Option<Value>, &'static str> {
        let links = label.links.as_deref().ok_or("Missing focus links")?;
        if links.len() != rows.len() || rows.len() != e.choices.len() {
            return Err("Misaligned focus link count");
        }
        let mut first_wrong = None;
        let before = self.before.options;
        let after = self.after.options;
        for (i, &expected) in links.iter().enumerate() {
            let [print, source, target, site, position] = expected;
            let fallback = label.fallback.binary_search(&i).is_ok();
            // The independent projection uses the same physical prefix.
            // A detached focus is a separate row even when its numeric
            // slot coincides with a compact synthetic access placeholder.
            let location = |slot: i16| match slot as usize {
                0 => Some([0, 0]),
                n if n <= prefix && e.board[n - 1][1] >= 3 => {
                    let b = &e.board[n - 1];
                    Some([b[2], b[3]])
                }
                n if label.zone == 18 && n == prefix + 1 => Some([0, 0]),
                _ => None,
            };
            if print < 0
                || location(source).is_none()
                || location(if target != 0 { target } else { source }) != Some([site, position])
                || fallback && source as usize != label.row
            {
                return Err("Inconsistent projected action link");
            }
            let old = link(&e.choices[i]);
            let new = link(&rows[i]);
            self.before.record(old, expected);
            self.after.record(new, expected);
            if old != new {
                self.edits
                    .push((label.deal, label.step, rows.len(), i, old, new));
                self.patched += 1;
                self.repaired += usize::from(new == expected);
                self.regressed += usize::from(old == expected && new != expected);
                // A preexisting target difference is a separate gap. Our
                // patch must always supply the exact source and print, plus
                // coordinates whenever the target already agrees.
                if !fallback
                    || new[..2] != expected[..2]
                    || new[2] == target && new[3..] != expected[3..]
                {
                    self.wrong_patch += 1;
                    first_wrong.get_or_insert_with(|| {
                        json!({
                            "seed":label.seed, "step":label.step, "option":i,
                            "original":old, "predicted":new, "expected":expected
                        })
                    });
                }
            }
            if new != expected {
                let cause = if new[..2] == expected[..2] {
                    "target_or_coordinates"
                } else if !fallback {
                    "explicit_source_or_print"
                } else if label.zone == 18 {
                    "detached_focus"
                } else if old[1] != 0 {
                    "existing_source"
                } else if new == old {
                    "unresolved_focus"
                } else {
                    "wrong_focus"
                };
                *self.residual.entry(cause).or_default() += 1;
            }
        }
        self.options += links.len();
        self.before.menus += usize::from(self.before.options != before);
        self.after.menus += usize::from(self.after.options != after);
        Ok(first_wrong)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tensor::ACTION;

    #[test]
    fn only_fill_empty_sources_and_preserve_print_target_and_explicit_access() {
        let mut e = Encoder::default();
        // Two identical visible roots, a server and a synthetic access.
        for address in [
            [32, 16, 2, 1],
            [32, 16, 2, 2],
            [0, 14, 4, 0],
            [32, 18, 0, 0],
        ] {
            let mut face = [0; 32];
            face[..4].copy_from_slice(&address);
            e.board.push(face);
        }
        let mut raw = [0; ACTION];
        raw[21..24].copy_from_slice(&[2, 14, -7]);
        let mut marked = raw;
        marked[0] = 105;
        marked[3] = 3;
        marked[24] = 4;
        let mut explicit = raw;
        explicit[..3].copy_from_slice(&[32, 1, 1]);
        explicit[24..26].copy_from_slice(&[2, 1]);
        let mut access = raw;
        access[..3].copy_from_slice(&[32, 113, 4]);
        e.choices.extend([raw, marked, explicit, access]);
        let shadow = e.shadow_choices(Some(2)).unwrap();
        assert_eq!(link(&shadow[0]), [32, 2, 0, 2, 2]);
        assert_eq!(&shadow[0][21..24], &raw[21..24]);
        assert_eq!(link(&shadow[1]), [105, 2, 3, 4, 0]);
        assert_eq!(&shadow[2..], &[explicit, access]);
        assert_eq!(e.choices, [raw, marked, explicit, access]);
        assert_eq!(e.shadow_choices(None).unwrap(), e.choices);
        assert!(e.shadow_choices(Some(4)).is_err());
        e.board[1][0] = 0;
        assert!(e.shadow_choices(Some(2)).is_err());
    }
}
