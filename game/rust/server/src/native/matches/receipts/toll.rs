//! A toll can be charged by several copies but paid from a single account.
//! Project the copies independently, then coalesce only the displayed names.
use super::*;
use trace7_live::manual::PrintId;

pub(in super::super) struct Toll {
    pub(in super::super) cause: Value,
    pub(in super::super) names: Vec<Value>,
    single: Option<(PrintId, bool)>,
    hidden_at: Option<usize>,
}

impl Writer<'_> {
    pub(in super::super) fn run_toll(&self, entry: &JournalEntry) -> Option<Toll> {
        let sources = match &entry.fact {
            Occurrence::RunRefused { sources, .. } => sources.as_slice(),
            Occurrence::Credits(trace7_live::manual::Transaction {
                purpose: Some(PaymentReason::Steal { .. }),
                ..
            }) => {
                return Some(self.charges(self.steal_fees(entry)?));
            }
            Occurrence::Credits(trace7_live::manual::Transaction {
                purpose: Some(PaymentReason::ApproachToll(source)),
                ..
            }) => return Some(self.charging_cards(std::iter::once((*source, 0)))),
            Occurrence::Credits(trace7_live::manual::Transaction {
                purpose: Some(PaymentReason::RunToll),
                ..
            })
            | Occurrence::Clicks { spent: true, .. } => {
                self.events.journal.iter().find_map(|e| match &e.fact {
                    Occurrence::RunToll { sources } if e.parent == Some(entry.id) => {
                        Some(sources.as_slice())
                    }
                    _ => None,
                })?
            }
            _ => return None,
        };
        Some(self.charging_cards(sources.iter().copied()))
    }

    pub(in super::super) fn charging_cards(
        &self,
        sources: impl ExactSizeIterator<Item = (Source, u8)>,
    ) -> Toll {
        self.charges(sources.map(|(card, face)| (self.charging_card(card, face), face)))
    }

    fn charges<'a>(&self, sources: impl Iterator<Item = (Disclosure<'a>, u8)>) -> Toll {
        let mut ids = Vec::new();
        let mut causes = Vec::new();
        let mut names = Vec::new();
        let mut hidden_at = None;
        let mut single = None;
        for (source, face) in sources {
            let Some(print) = source.print() else {
                hidden_at.get_or_insert(names.len());
                continue;
            };
            causes.push(source.cause());
            let identity = source
                .copy()
                .is_some_and(|card| self.g.player(print.card().side).identity.uid == card.uid);
            single = Some((print, identity));
            if !ids.contains(&(print, face)) {
                ids.push((print, face));
                names.push(source.title().expect("disclosed print has title"));
            }
        }
        if causes.is_empty() {
            hidden_at = Some(0);
        }
        if hidden_at.is_some() {
            causes.push(json!({"kind":"hidden"}));
        }
        let cause = if causes.len() == 1 {
            causes.remove(0)
        } else {
            single = None;
            json!({"kind":"sources","sources":causes})
        };
        Toll {
            cause,
            names,
            single,
            hidden_at,
        }
    }
}

impl Toll {
    pub(super) fn label(mut self, row: &mut Value) {
        if let Some((print, identity)) = self.single {
            row["sourceId"] = print.name().into();
            if identity {
                row["identity"] = print.name().into();
            }
        }
        if let Some(index) = self.hidden_at {
            self.names.insert(index, json!({"key":"Access"}));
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
