//! Reconcile the historical event graph after translating opaque keys to
//! the typed journal entries they reference. Counts are only pagination.
use super::{ManualMatch, Value, json};
use std::collections::HashMap;
use trace7_live::manual::EventId;

fn digest(mut value: Value) -> String {
    value.sort_all_objects();
    trace7_archive::digest(&serde_json::to_vec(&value).unwrap())
}

struct Anchor {
    identity: String,
    action: Option<String>,
}

#[derive(Default)]
pub(super) struct Journal {
    ids: HashMap<String, EventId>,
    anchors: HashMap<EventId, Anchor>,
    invocations: HashMap<String, Vec<String>>,
}

impl Journal {
    pub(super) fn record(&mut self, game: &ManualMatch) {
        let g = game.trusted_game();
        for event in &g.activity().events {
            if let Some(parent) = event.parent {
                assert_eq!(
                    self.ids.get(&g.journal_event(parent)),
                    Some(&parent),
                    "orphaned event {event:?}"
                );
            }
            assert!(
                self.ids
                    .insert(g.journal_event(event.id), event.id)
                    .is_none(),
                "duplicate event {event:?}"
            );
        }
    }

    fn id(&self, wire: &Value) -> EventId {
        self.ids[wire.as_str().expect("opaque event ID")]
    }

    fn event(&mut self, event: &Value, decision: &Value) -> Value {
        let id = self.id(&event["eventId"]);
        let mut fact = event.clone();
        let map = fact.as_object_mut().unwrap();
        // Coordinates are presentation details. Keep every other field,
        // including side, action type, physical card, costs and outcome.
        for name in ["eventId", "at", "offset", "owner", "revealAt"] {
            map.remove(name);
        }
        let action = map.get_mut("action").map(|a| {
            a.as_object_mut()
                .unwrap()
                .remove("key")
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        });
        let owner = map.remove("ownerEvent");
        let reveal = map.remove("revealEvent");
        let cause = fact["cause"].as_object_mut().expect("journal cause");
        let mut links = json!({});
        for (name, reference) in [
            ("ownerEvent", owner),
            ("revealEvent", reveal),
            ("parent", cause.remove("event")),
            ("playEvent", cause.remove("playEvent")),
        ] {
            if let Some(reference) = reference {
                let target = &self.anchors[&self.id(&reference)];
                links[name] = json!([target.identity, action.is_some() && action == target.action]);
            }
        }
        let identity = digest(json!([decision, fact]));
        if let Some(key) = &action {
            self.invocations
                .entry(key.clone())
                .or_default()
                .push(identity.clone());
        }
        assert!(
            self.anchors
                .insert(id, Anchor { identity, action })
                .is_none(),
            "duplicate receipt {id:?}"
        );
        json!([fact, links])
    }

    pub(super) fn capture(&mut self, omni: &Value, decision: &Value) -> String {
        let events = omni["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| self.event(e, decision))
            .collect();
        digest(Value::Array(events))
    }

    /// Compare the complete invocation partition. Two activations of
    /// one installation must stay separate through all continuations.
    pub(super) fn groups(self) -> String {
        let mut groups = self
            .invocations
            .into_values()
            .map(|group| digest(json!(group)))
            .collect::<Vec<_>>();
        groups.sort_unstable();
        digest(json!(groups))
    }
}
