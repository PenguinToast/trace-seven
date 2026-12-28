//! The ordered journal describes what happened. Only the typed visibility
//! of the physical copy or its explicit public history can authorize its name.
use super::receipts::stats::Sample;
use super::{ManualMatch, SIDES, Side, receipts::Anchors, transcript};
use serde_json::Value;
use std::collections::HashMap;
use trace7_live::manual::{Activity, JournalEntry, Occurrence, PrintId, Source, view::visit_slots};

#[derive(Clone, Copy)]
pub(super) enum Audience {
    Player,
    Public,
    Omniscient,
}

impl Audience {
    pub(super) fn discloses(self, viewer: Side, owner: Side) -> bool {
        match self {
            Self::Player => viewer == owner,
            Self::Public => false,
            Self::Omniscient => true,
        }
    }
}

pub(super) struct Events<'a> {
    /// No override for a seat. Public and omniscient projections filter
    /// sparse facts before assigning their own contiguous receipt numbers.
    pub(super) audience: Audience,
    pub(super) anchors: [Anchors; 2],
    pub(super) log: [u64; 2],
    pub(super) counts: [u64; 2],
    break_activations: &'a [trace7_live::manual::BreakActivation],
    pub(super) journal: &'a [JournalEntry],
    pub(super) clicks: &'a [trace7_live::manual::ClickChange],
    pub(super) modifiers: &'a [trace7_live::manual::ModifierChange],
    pub(super) prior: Option<Sample>,
    pub(super) after: Sample,
    handles: HashMap<u64, Reference>,
}

struct Reference {
    public: String,
    public_front: Option<PrintId>,
    before: [Option<Slot>; 2],
    after: [Option<Slot>; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Slot {
    print: Option<PrintId>,
    hand: bool,
    installed: bool,
    rezzed: bool,
}

fn visit(game: &ManualMatch, mut f: impl FnMut(usize, u64, Slot)) {
    for side in SIDES {
        visit_slots(game.trusted_game(), side, |handle, zone, print, rezzed| {
            f(
                side as usize,
                handle,
                Slot {
                    print,
                    hand: zone == "hand",
                    installed: zone == "installed",
                    rezzed,
                },
            );
        });
    }
}

/// Live moves mutate their predecessor before the journal identifies which
/// copies matter. Keep only handles and disclosure bits during that window.
#[derive(Default)]
pub(super) struct Slots([Vec<(u64, Slot)>; 2], Sample);

impl Slots {
    pub(super) fn capture(game: &ManualMatch) -> Self {
        let mut slots = Self(Default::default(), Sample::capture(game.trusted_game()));
        visit(game, |i, handle, slot| slots.0[i].push((handle, slot)));
        slots
    }
}

impl<'a> Events<'a> {
    pub(super) fn handle(&self, grant: super::receipts::HandleGrant) -> &str {
        &self.handles[&grant.key()].public
    }

    fn slots(&self, viewer: Side, card: Source) -> [Option<Slot>; 2] {
        let reference = &self.handles[&card.handle];
        let i = viewer as usize;
        [reference.before[i], reference.after[i]]
    }

    /// A resolved play can leave the table within one decision. Its
    /// resolution authorizes that precise announcement, never a private
    /// play still in hand or a different activation of the same print.
    pub(super) fn knows_entry(&self, viewer: Side, entry: &JournalEntry) -> bool {
        self.knows_origin(viewer, entry.origin)
            || matches!((&entry.fact,entry.origin.cause),
            (Occurrence::Played {card,..}, trace7_live::manual::Cause::Play(source))
            if *card == source && self.journal.iter().any(|end| {
                end.parent == Some(entry.id)
                    && end.origin == entry.origin
                    && matches!(end.fact, Occurrence::Resolved {card: resolved,..} if resolved == source)
            }))
    }

    /// The Runner sees the exact access as it happens. An unrezzed root
    /// card can still be anonymous on both sides of a lethal ambush.
    pub(super) fn knows_origin(&self, viewer: Side, origin: trace7_live::manual::Origin) -> bool {
        use trace7_live::manual::Cause;
        if let Cause::Access { public, .. } = origin.cause {
            return public || viewer == Side::Runner;
        }
        // A private activation cannot acquire a public source when the
        // card flips during that invocation. New, public activations on
        // the same copy have their own visibility at resolution.
        if let Cause::Card(source) = origin.cause
            && !origin.public_slot
            // A public score can reveal the previously facedown card and
            // turn it over in the same resolution. Its announced front
            // owns the score's triggered effects.
            && self.handles[&source.handle].public_front != Some(source.print)
            && self.slots(viewer, source)[0]
                .is_some_and(|slot| slot.installed && slot.print.is_none())
        {
            return false;
        }
        // An instruction can outlive its public installation. The
        // activation holds that handle, never a new one in hand or a
        // subsequent installation of the same physical copy.
        origin.public_slot
            || matches!(origin.cause, Cause::Expend(_))
            || origin
                .cause
                .source()
                .is_some_and(|card| self.known(viewer, card))
    }

    pub(super) fn known(&self, viewer: Side, card: Source) -> bool {
        self.handles[&card.handle].public_front == Some(card.print)
            || self
                .slots(viewer, card)
                .into_iter()
                .flatten()
                .any(|slot| slot.print == Some(card.print))
    }

    /// An exact hand handle may be known to its owner, or even revealed.
    /// Neither fact turns that slot into a public action source. A card
    /// installed on the same handle is now attributed to the board.
    pub(super) fn hand_slot(&self, card: Source) -> bool {
        let [before, after] = self.slots(card.print.card().side, card);
        after.or(before).is_some_and(|slot| slot.hand)
    }

    pub(super) fn installed(&self, viewer: Side, card: Source) -> bool {
        self.slots(viewer, card)
            .into_iter()
            .flatten()
            .any(|slot| slot.installed)
    }

    pub(super) fn stayed_rezzed(&self, viewer: Side, card: Source) -> bool {
        self.slots(viewer, card)
            .into_iter()
            .all(|slot| slot.is_some_and(|s| s.rezzed))
    }

    pub(super) fn capture(game: &'a ManualMatch) -> Self {
        Self::derive(game, game.trusted_game().activity())
    }

    pub(super) fn derive(game: &ManualMatch, activity: &'a Activity) -> Self {
        let mut handles = HashMap::new();
        let mut remember = |source: Source| {
            handles.entry(source.handle).or_insert_with(|| Reference {
                public: game.trusted_game().journal_handle(source),
                public_front: source.is_encounter_copy().then_some(source.print),
                before: [None; 2],
                after: [None; 2],
            });
        };
        // An exhausted R&D produces no draw event. Its failed attempt
        // can still belong to a card, including a resumed play.
        if let Some(card) = game
            .trusted_game()
            .outcome
            .as_deref()
            .and_then(|result| result.origin)
            .and_then(|origin| origin.cause.source())
        {
            remember(card);
        }
        for change in &activity.modifiers {
            if let trace7_live::manual::ModifierChange::Price {
                source: Some(source),
                ..
            } = *change
            {
                remember(source);
            }
        }
        for change in &activity.clicks {
            if let Some(card) = change.source {
                remember(card);
            }
        }
        for e in &activity.events {
            if let Some(card) = e.origin.cause.source() {
                remember(card);
            }
            if let Occurrence::Played {
                grant: Some(origin),
                ..
            } = e.fact
                && let Some(source) = origin.cause.source()
            {
                remember(source);
            }
            match e.fact {
                Occurrence::Broken { source, ice, .. }
                | Occurrence::Boost { source, ice, .. }
                | Occurrence::IceMarked {
                    source,
                    target: ice,
                    ..
                }
                | Occurrence::EncounterAbilityPrevented { card: source, ice } => {
                    remember(source);
                    remember(ice);
                }
                Occurrence::IceSwap { ref from, .. } => {
                    for slot in from.iter() {
                        remember(slot.card);
                        if let Some(host) = slot.host {
                            remember(host);
                        }
                    }
                }
                Occurrence::RootSwap { ref from } => {
                    for &(card, _) in from.iter() {
                        remember(card);
                    }
                }
                Occurrence::StealFees { ref sources, .. } => {
                    sources.iter().copied().for_each(&mut remember);
                }
                Occurrence::Rehosted { card, host, .. }
                | Occurrence::HostedFaceup { card, host } => {
                    remember(card);
                    remember(host);
                }
                Occurrence::DamagePrevented(receipt) => remember(receipt.card),
                Occurrence::Draw {
                    cards: ref lost, ..
                }
                | Occurrence::Damage { ref lost, .. } => {
                    lost.iter().copied().for_each(&mut remember)
                }
                Occurrence::GripCost { ref sources, .. } => {
                    for &card in sources {
                        remember(card);
                    }
                }
                Occurrence::RunToll { ref sources }
                | Occurrence::RunRefused { ref sources, .. } => {
                    for &(card, _) in sources {
                        remember(card);
                    }
                }
                Occurrence::Credits(t) => {
                    use trace7_live::manual::{PaymentReason, Pool};
                    if let Some(
                        PaymentReason::Steal { card, .. }
                        | PaymentReason::Trash { card, .. }
                        | PaymentReason::ApproachToll(card)
                        | PaymentReason::Rez(card)
                        | PaymentReason::Play(card)
                        | PaymentReason::Advance(card)
                        | PaymentReason::Save(card)
                        | PaymentReason::PreventSubroutineEnd { ice: Some(card) },
                    ) = t.purpose
                    {
                        remember(card);
                    }
                    if let Pool::Hosted { card, .. } | Pool::Payout { card, .. } = t.pool {
                        remember(card);
                    }
                }
                Occurrence::Installed {
                    card,
                    hand,
                    host,
                    swap,
                    ..
                } => {
                    remember(card);
                    if let Some((old, _)) = swap {
                        remember(old);
                    }
                    if let Some(previous) = hand {
                        remember(previous);
                    }
                    if let Some(target) = host {
                        remember(target);
                    }
                }
                Occurrence::HostedFacedown { card, host, hand } => {
                    remember(card);
                    remember(host);
                    if let Some(hand) = hand {
                        remember(hand);
                    }
                }
                Occurrence::Returned { card, hand, .. } => {
                    remember(card);
                    if let Some(hand) = hand {
                        remember(hand);
                    }
                }
                Occurrence::Purged { ref removed, .. } => {
                    for &(card, _) in removed {
                        remember(card);
                    }
                }
                Occurrence::Derezzed { card, lock, .. } => {
                    remember(card);
                    if let Some(lock) = lock {
                        remember(lock);
                    }
                }
                Occurrence::HandToDeck(card)
                | Occurrence::ToHand { card, .. }
                | Occurrence::Bypassed { ice: card, .. }
                | Occurrence::RunEndPrevented { card, .. }
                | Occurrence::BreaksPrevented { target: card, .. }
                | Occurrence::IceStrengthThisRun { ice: card, .. }
                | Occurrence::Fired {
                    replaced_by: Some(card),
                    ..
                }
                | Occurrence::Encountered { ice: card, .. }
                | Occurrence::EncounterSubtype { ice: card, .. }
                | Occurrence::RunEnded {
                    via: Some(card), ..
                }
                | Occurrence::Removed { card, .. }
                | Occurrence::DiscardedFromHand(card)
                | Occurrence::Resolved { card, .. }
                | Occurrence::Accessed { card, .. }
                | Occurrence::Rezzed { card, .. }
                | Occurrence::Played { card, .. }
                | Occurrence::IdentityChanged(card)
                | Occurrence::Flipped(card)
                | Occurrence::IdentityFace { identity: card, .. }
                | Occurrence::Trash { card, .. }
                | Occurrence::Scored { card, .. }
                | Occurrence::AddedToScore { card, .. }
                | Occurrence::ScoreLeft { card, .. }
                | Occurrence::RootMoved { card, .. }
                | Occurrence::IceMoved { card, .. }
                | Occurrence::Counter { card, .. } => remember(card),
                Occurrence::AdvancementMoved { from, to, .. } => {
                    remember(from);
                    remember(to);
                }
                _ => (),
            }
        }
        if !handles.is_empty() {
            // A public score or a play that turns itself over can leave
            // neither adjacent position showing the front. Only authorize
            // that exact face on that handle, never an unrelated grantor.
            for entry in &activity.events {
                let card = match (&entry.fact, entry.origin.cause) {
                    (Occurrence::Scored { card, .. }, _) => *card,
                    (Occurrence::Flipped(back), trace7_live::manual::Cause::Play(front))
                        if front.handle == back.handle && front.uid == back.uid =>
                    {
                        front
                    }
                    _ => continue,
                };
                if let Some(reference) = handles.get_mut(&card.handle) {
                    reference.public_front = Some(card.print);
                }
            }
            visit(game, |i, handle, slot| {
                if let Some(reference) = handles.get_mut(&handle) {
                    reference.after[i] = Some(slot);
                }
            });
        }
        Self {
            audience: Audience::Player,
            anchors: Default::default(),
            log: [0; 2],
            counts: [0; 2],
            break_activations: &activity.break_activations,
            journal: &activity.events,
            clicks: &activity.clicks,
            modifiers: &activity.modifiers,
            prior: None,
            after: Sample::capture(game.trusted_game()),
            handles,
        }
    }

    /// Both sequential reads and cold seeks already have the historical
    /// game. Filter at the visitor without allocating another snapshot.
    pub(super) fn bind_previous(&mut self, previous: &ManualMatch) {
        self.prior = Some(Sample::capture(previous.trusted_game()));
        if !self.handles.is_empty() {
            visit(previous, |i, handle, slot| {
                if let Some(reference) = self.handles.get_mut(&handle) {
                    reference.before[i] = Some(slot);
                }
            });
        }
    }

    pub(super) fn bind_slots(&mut self, previous: &Slots) {
        self.prior = Some(previous.1.clone());
        if !self.handles.is_empty() {
            for (i, slots) in previous.0.iter().enumerate() {
                for &(handle, slot) in slots {
                    if let Some(reference) = self.handles.get_mut(&handle) {
                        reference.before[i] = Some(slot);
                    }
                }
            }
        }
    }

    #[cfg(test)]
    pub(super) fn offsets(&mut self, views: &[Value; 2]) {
        self.log = std::array::from_fn(|i| views[i]["logCount"].as_u64().unwrap_or(0));
        self.counts = std::array::from_fn(|i| views[i]["eventCount"].as_u64().unwrap_or(0));
    }

    pub(super) fn project(
        &self,
        game: &ManualMatch,
        viewer: Side,
        actor: Side,
        kind: &str,
        view: &mut Value,
    ) -> super::receipts::Projection {
        // The Runner alone knows which payments were requested together.
        // Never group a peer's guesses by exposing a planned activation.
        if !self.break_activations.is_empty() && self.audience.discloses(viewer, Side::Runner) {
            let g = game.trusted_game();
            view["breakActivations"] = Value::Array(
                self.break_activations
                    .iter()
                    .map(|a| {
                        serde_json::json!({
                            "request": g.journal_action(a.request),
                            "activation": g.journal_action(a.activation)
                        })
                    })
                    .collect(),
            );
        }
        let mut report = transcript::render(game, viewer, actor, kind, self);
        report.project_result(self, game.trusted_game(), viewer, view);
        report.write(game.trusted_game(), view)
    }
}

#[cfg(test)]
mod tests {
    use super::super::board;
    use super::*;
    use serde_json::json;

    #[test]
    fn cold_visibility_matches_complete_boards_without_naming_facedown_cards() {
        let game = ManualMatch::from_puzzle(&json!({
            "id":"journal-seats","target":{"kind":"points"},"side":"runner","clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                "hand":["hedge_fund"], "discard":[{"id":"hedge_fund","faceup":false},"hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
                "hand":["sure_gamble"],"discard":["dirty_laundry"]},
            "rig":["daily_casts"],
            "servers":[{"id":"hq","ice":[{"id":"tithe","rezzed":true}],"root":[{"id":"manegarm_skunkworks"}]}]
        })).unwrap();
        let g = game.trusted_game();
        let hq = g.server("hq").unwrap();
        let sources = [
            &g.corp.hand[0],
            &g.corp.discard[0],
            &g.corp.discard[1],
            &g.runner.hand[0],
            &g.runner.discard[0],
            &g.rig[0],
            &hq.root[0],
            &hq.ice[0],
        ]
        .map(Source::from);
        // Track each copy as a potential receipt origin. The server reads
        // neither this test's board nor any hand offsets to decide grants.
        let mut cold = Events::capture(&game);
        let mut live = Events::capture(&game);
        for event in [&mut cold, &mut live] {
            for source in sources {
                event.handles.insert(
                    source.handle,
                    Reference {
                        public: g.journal_handle(source),
                        public_front: None,
                        before: [None; 2],
                        after: [None; 2],
                    },
                );
            }
        }
        cold.bind_previous(&game);
        live.bind_slots(&Slots::capture(&game));
        for viewer in SIDES {
            let board = board::view(&game, viewer);
            let server = board["servers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == "hq")
                .unwrap();
            let cards = [
                &board["corp"]["hand"][0],
                &board["corp"]["discard"][0],
                &board["corp"]["discard"][1],
                &board["runner"]["hand"][0],
                &board["runner"]["discard"][0],
                &board["rig"][0],
                &server["root"][0],
                &server["ice"][0],
            ];
            for (source, face) in sources.into_iter().zip(cards) {
                let [before, _] = cold.slots(viewer, source);
                assert_eq!(live.slots(viewer, source)[0], before);
                assert_eq!(before.is_some(), face["uid"] == g.journal_handle(source));
                assert_eq!(
                    cold.known(viewer, source),
                    face["id"] == source.print.name()
                );
            }
        }
        assert!(cold.installed(Side::Runner, sources[6]));
        assert!(!cold.known(Side::Runner, sources[6]));
        assert!(cold.known(Side::Corp, sources[6]));
    }
}
