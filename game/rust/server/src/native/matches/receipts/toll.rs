//! A toll can be charged by several copies but paid from a single account.
//! Project the copies independently, then coalesce only the displayed names.
use super::*;

pub(in super::super) struct Toll {
    pub(in super::super) cause: Value,
    pub(in super::super) names: Vec<Value>,
    single: Option<Source>,
    hidden: bool,
}

impl Writer<'_> {
    pub(in super::super) fn run_toll(&self, entry: &JournalEntry) -> Option<Toll> {
        let Occurrence::Credits(t) = entry.fact else {
            return None;
        };
        if t.purpose != Some(PaymentReason::RunToll) {
            return None;
        }
        let sources = self
            .events
            .journal
            .iter()
            .find_map(|e| match &e.fact {
                Occurrence::RunToll { sources } if e.parent == Some(entry.id) => {
                    Some(sources.as_slice())
                }
                _ => None,
            })
            .unwrap_or_default();
        let mut ids = Vec::new();
        let mut causes = Vec::new();
        let mut names = Vec::new();
        let mut hidden = sources.is_empty();
        let mut single = None;
        for &(card, face) in sources {
            let Some(handle) = self.named(card) else {
                hidden = true;
                continue;
            };
            let mut cause = json!({"kind":"card", "id":card.print.name(),"uid":handle});
            if face != 0 {
                cause["face"] = face.into();
            }
            causes.push(cause);
            if sources.len() == 1 {
                single = Some(card);
            }
            if !ids.contains(&(card.print, face)) {
                ids.push((card.print, face));
                names.push(super::super::transcript::identity_title(card.print, face));
            }
        }
        if hidden {
            causes.push(json!({"kind":"hidden"}));
        }
        let cause = if causes.len() == 1 {
            causes.remove(0)
        } else {
            json!({"kind":"sources","sources":causes})
        };
        Some(Toll {
            cause,
            names,
            single,
            hidden,
        })
    }
}

impl Toll {
    pub(super) fn label(mut self, g: &Game, row: &mut Value) {
        if let Some(card) = self.single {
            row["sourceId"] = card.print.name().into();
            if g.player(card.print.card().side).identity.uid == card.uid {
                row["identity"] = card.print.name().into();
            }
        }
        if self.hidden {
            self.names.push(json!({"key":"Access"}));
        }
        let message = if self.names.len() == 1 {
            self.names.remove(0)
        } else {
            let mut args = json!({"separator":" + "});
            for (i, part) in self.names.into_iter().enumerate() {
                args[i.to_string()] = part;
            }
            json!({"key":"@join","args":args})
        };
        row["source"] = super::super::playback::messages::english(&message)
            .expect("valid run toll")
            .into();
        row["sourceMessage"] = message;
    }
}
