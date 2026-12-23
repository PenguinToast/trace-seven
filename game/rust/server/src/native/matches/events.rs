//! An activity is already ordered. The only use of adjacent projections
//! here is to authorize a specific copy for this viewer, at this instant.
//! In particular neither a counter delta nor a play is inferred from them.
use super::{ManualMatch, Side, receipts::Anchors, transcript};
use serde_json::Value;
use std::collections::HashMap;
use trace7_live::manual::{Activity, JournalEntry, Occurrence, Source};

pub(super) struct Events {
    pub(super) anchors: [Anchors; 2],
    pub(super) log: [u64; 2],
    pub(super) counts: [u64; 2],
    pub(super) journal: Vec<JournalEntry>,
    pub(super) seats: [Visibility; 2],
    handles: HashMap<u64, String>,
}

#[derive(Default)]
pub(super) struct Visibility {
    before: HashMap<String, Slot>,
    after: HashMap<String, Slot>,
}

pub(super) struct Slot {
    print: Option<String>,
    pub(super) zone: &'static str,
    pub(super) rezzed: bool,
}

fn slots(view: &Value, handles: &HashMap<u64, String>) -> HashMap<String, Slot> {
    fn add(
        handles: &HashMap<u64, String>,
        index: &mut HashMap<String, Slot>,
        card: &Value,
        zone: &'static str,
    ) {
        if let Some(uid) = card["uid"].as_str()
            && handles.values().any(|s| s == uid)
        {
            index.insert(
                uid.to_owned(),
                Slot {
                    print: card["id"].as_str().map(str::to_owned),
                    zone,
                    rezzed: card["rezzed"] == true,
                },
            );
        }
        for child in pile(&card["hosted"]) {
            add(handles, index, child, "installed");
        }
    }
    fn pile(p: &Value) -> &[Value] {
        p.as_array().map_or(&[], Vec::as_slice)
    }
    let mut index = HashMap::new();
    for site in pile(&view["servers"]) {
        for card in pile(&site["root"]).iter().chain(pile(&site["ice"])) {
            add(handles, &mut index, card, "installed");
        }
    }
    for card in pile(&view["rig"]) {
        add(handles, &mut index, card, "installed");
    }
    for side in ["corp", "runner"] {
        let player = &view[side];
        add(handles, &mut index, &player["identity"], "identity");
        for zone in ["hand", "discard", "scored", "other", "removed"] {
            for card in pile(&player[zone]) {
                add(handles, &mut index, card, zone);
            }
        }
    }
    index
}

impl Visibility {
    pub(super) fn known(&self, uid: &str, card: Source) -> bool {
        [&self.after, &self.before].into_iter().any(|m| {
            m.get(uid)
                .is_some_and(|s| s.print.as_deref() == Some(card.print.name()))
        })
    }

    pub(super) fn previous(&self, uid: &str) -> Option<&Slot> {
        self.before.get(uid)
    }

    pub(super) fn current(&self, uid: &str) -> Option<&Slot> {
        self.after.get(uid)
    }

    pub(super) fn visible_slot(&self, uid: &str) -> bool {
        [&self.after, &self.before]
            .into_iter()
            .any(|m| m.get(uid).is_some_and(|s| s.zone == "installed"))
    }
}

impl Events {
    /// Compute each pseudonym once per resolution, shared across both
    /// projections. Never resolve a historical reference via Game::piece.
    pub(super) fn handle(&self, source: Source) -> &str {
        &self.handles[&source.handle]
    }

    #[cfg(test)]
    pub(super) fn capture(
        game: &ManualMatch,
        actor: Side,
        kind: &str,
        prior: Option<&[Value; 2]>,
        boards: &[Value; 2],
    ) -> Self {
        Self::derive(
            game,
            actor,
            kind,
            prior,
            boards,
            game.trusted_game().activity(),
        )
    }

    pub(super) fn derive(
        game: &ManualMatch,
        _actor: Side,
        _kind: &str,
        prior: Option<&[Value; 2]>,
        boards: &[Value; 2],
        activity: &Activity,
    ) -> Self {
        let offsets = |key: &str| {
            std::array::from_fn(|i| prior.and_then(|b| b[i][key].as_u64()).unwrap_or(0))
        };
        let mut handles = HashMap::new();
        let mut remember = |source: Source| {
            handles
                .entry(source.handle)
                .or_insert_with(|| game.trusted_game().journal_handle(source));
        };
        for e in &activity.events {
            if let Some(card) = e.origin.cause.source() {
                remember(card);
            }
            match e.fact {
                Occurrence::Broken { source, ice, .. } => {
                    remember(source);
                    remember(ice);
                }
                Occurrence::Damage { ref lost, .. } => lost.iter().copied().for_each(&mut remember),
                Occurrence::Credits(t) => {
                    use trace7_live::manual::Pool;
                    if let Pool::Hosted { card, .. } | Pool::Payout { card, .. } = t.pool {
                        remember(card);
                    }
                }
                Occurrence::Installed(card)
                | Occurrence::Accessed { card, .. }
                | Occurrence::Rezzed { card, .. }
                | Occurrence::Derezzed { card, .. }
                | Occurrence::Played(card)
                | Occurrence::Trash { card, .. }
                | Occurrence::Scored { card, .. }
                | Occurrence::AddedToScore { card, .. }
                | Occurrence::ScoreLeft { card, .. }
                | Occurrence::RootMoved { card, .. }
                | Occurrence::Counter { card, .. } => remember(card),
                _ => (),
            }
        }
        Self {
            anchors: Default::default(),
            log: offsets("logCount"),
            counts: offsets("eventCount"),
            journal: activity.events.clone(),
            seats: std::array::from_fn(|i| {
                if handles.is_empty() {
                    return Visibility::default();
                }
                Visibility {
                    before: prior.map_or_else(HashMap::new, |b| slots(&b[i], &handles)),
                    after: slots(&boards[i], &handles),
                }
            }),
            handles,
        }
    }

    pub(super) fn project(
        &self,
        game: &ManualMatch,
        viewer: Side,
        actor: Side,
        kind: &str,
        caption: String,
        view: &mut Value,
    ) -> Anchors {
        transcript::render(game, viewer, actor, kind, caption, view, self)
            .write(game.trusted_game(), view)
    }
}
