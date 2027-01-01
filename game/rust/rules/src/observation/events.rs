//! Bounded public facts for policies whose next decision may follow an
//! entire run. The event cursor lets a reader detect a gap rather than
//! attributing a later outcome to a start that has fallen out of the tail.
use crate::{Effect, Game, Location, Occurrence, Phase, PrintId, Uid, run::RunStop};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunEvent {
    Start {
        server: String,
        via: Option<PrintId>,
    },
    Redirect,
    Bid,
    Outcome {
        server: String,
        success: bool,
        stopped_by_ice: bool,
    },
}

type PsiResult = (u32, PrintId, [u8; 2]);

/// Evidence available to the Runner between decisions. A facedown install
/// exposes the ice slot, never the title of the card occupying that slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HqChange {
    /// Only the Runner's own ordered inspection. Pair its position with
    /// the public draw cursor so a later draw can transfer it to HQ.
    RdLook {
        id: PrintId,
        index: u8,
        size: usize,
        shuffles: u64,
    },
    Seen(PrintId),
    Left(PrintId),
    HiddenIce,
    Arrived(Option<PrintId>),
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HqChanges {
    /// The public draw count orders moves against R&D without storing draws.
    pub recent: Vec<(u64, HqChange)>,
    pub count: u64,
}

impl HqChanges {
    fn push(&mut self, draws: u64, change: HqChange) {
        if self.recent.len() == 16 {
            self.recent.remove(0);
        }
        self.recent.push((draws, change));
        self.count += 1;
    }

    fn observe(&mut self, draws: u64, event: &Occurrence) {
        use crate::{Kind, Side::Corp};
        use Occurrence::*;
        let change = match event {
            Reveal {
                ids,
                from: Some(Location::Hand),
                ..
            } => {
                for &id in ids.iter().filter(|id| id.card().side == Corp) {
                    self.push(draws, HqChange::Seen(id));
                }
                return;
            }
            // A hosted ice in HQ's root is installed. An upgrade accessed
            // from the hand really is hand evidence. Neither kind decides.
            Accessed {
                card,
                origin: Some(crate::run::AccessOrigin::Hand),
                ..
            } => HqChange::Seen(card.print),
            ToHand { card, public, .. }
            | Returned {
                card,
                public,
                reported: true,
                hand: Some(_),
                ..
            } if card.print.card().side == Corp => HqChange::Arrived(public.then_some(card.print)),
            Installed {
                card,
                swap: Some(_),
                ..
            } if card.print.card().side == Corp => {
                // The alternate zone in a swap can be secret.
                HqChange::Unknown
            }
            Installed {
                card,
                from: Location::Hand,
                public: false,
                host,
                server,
                ..
            } if card.print.card().side == Corp => {
                if host.is_none() && server.is_some() && card.print.card().kind == Kind::Ice {
                    HqChange::HiddenIce
                } else {
                    HqChange::Unknown
                }
            }
            Played {
                card,
                from: Location::Hand,
                ..
            }
            | Installed {
                card,
                from: Location::Hand,
                public: true,
                ..
            }
            | Scored {
                card,
                from: Location::Hand,
                ..
            }
            | Removed {
                card,
                from: Location::Hand,
                public: true,
                ..
            }
            | Trash {
                card,
                from: Location::Hand,
                faceup: true,
                ..
            } if card.print.card().side == Corp => HqChange::Left(card.print),
            Trash {
                card,
                from: Location::Hand,
                ..
            }
            | Removed {
                card,
                from: Location::Hand,
                ..
            }
            | HandToDeck(card)
            | DiscardedFromHand(card)
                if card.print.card().side == Corp =>
            {
                HqChange::Unknown
            }
            Discard { side: Corp, .. } | Mulligan(Corp) | Sabotage { hq: 1.., .. } => {
                HqChange::Unknown
            }
            _ => return,
        };
        self.push(draws, change);
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct History {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    runs: Vec<RunEvent>,
    count: u64,
    #[serde(default)]
    pub(crate) corp_shuffles: u64,
    #[serde(default)]
    pub(crate) corp_draws: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) stolen_from: Vec<String>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(super) hq: HqChanges,
    /// Ordered looks by the Corp never enter the Runner's knowledge buffer.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(super) corp_looks: HqChanges,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) grip: Vec<PrintId>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    grip_size: usize,
    psi: Option<PsiResult>,
    contests: u32,
    actions: u32,
    playing: bool,
}

impl History {
    /// The same revealed copy can stay in HQ or leave for R&D.
    /// Only record a departure after the public destination resolves.
    pub(crate) fn revealed_left_hq(&mut self, id: PrintId) {
        self.hq.push(self.corp_draws, HqChange::Left(id));
    }

    /// A public change of order invalidates prior looks, even if the
    /// new order happens to show the same titles. Do not reveal a pick.
    pub(crate) fn rd_reordered(&mut self) {
        self.corp_shuffles = self.corp_shuffles.saturating_add(1);
    }

    pub(crate) fn inspected_rd(
        &mut self,
        viewer: crate::Side,
        cards: &[(crate::Side, PrintId)],
        size: usize,
    ) {
        let scope = if viewer == crate::Side::Corp {
            &mut self.corp_looks
        } else {
            &mut self.hq
        };
        for (index, &(_, id)) in cards.iter().take(8).enumerate() {
            scope.push(
                self.corp_draws,
                HqChange::RdLook {
                    id,
                    index: index as u8,
                    size,
                    shuffles: self.corp_shuffles,
                },
            );
        }
    }

    // The opponent can take several actions between Corp decisions. Retain
    // only announced titles, never a slot, a private handle or a copy count.
    fn hold(&mut self, id: PrintId, size: usize) {
        if id.card().side != crate::Side::Runner || self.grip.contains(&id) {
            return;
        }
        if self.grip.len() == 8 {
            self.grip.remove(0);
        }
        self.grip.push(id);
        self.grip_size = size;
    }

    pub(crate) fn observe_hands(&mut self, event: &Occurrence, size: usize) {
        self.hq.observe(self.corp_draws, event);
        use crate::Side::Runner;
        use Occurrence::*;
        match event {
            Scored {
                side: Runner,
                from: Location::Installed(Some(server)),
                ..
            } if server.starts_with("remote") && !self.stolen_from.contains(server) => {
                self.stolen_from.push(server.clone());
            }
            Reveal {
                ids,
                from: Some(Location::Hand),
                ..
            } => {
                self.check_grip_size(size);
                for id in ids {
                    self.hold(*id, size);
                }
            }
            ToHand { card, public, .. }
            | Returned {
                card,
                public,
                reported: true,
                hand: Some(_),
                ..
            } if card.print.card().side == Runner => {
                self.check_grip_size(size.saturating_sub(1));
                if *public {
                    self.hold(card.print, size);
                }
                self.grip_size = size;
            }
            _ if self.grip.is_empty() => return,
            Draw {
                side: Runner,
                cards,
            } => self.grip_size += cards.len(),
            Played {
                card,
                from: Location::Hand,
                ..
            }
            | Installed {
                card,
                from: Location::Hand,
                swap: None,
                ..
            }
            | Trash {
                card,
                from: Location::Hand,
                faceup: true,
                ..
            } if card.print.card().side == Runner => {
                self.grip.retain(|id| *id != card.print);
                self.grip_size = self.grip_size.saturating_sub(1);
            }
            Damage { lost, .. } => {
                self.grip.retain(|id| !lost.iter().any(|p| p.print == *id));
                self.grip_size = self.grip_size.saturating_sub(lost.len());
            }
            Installed {
                card,
                swap: Some(_),
                ..
            }
            | HandToDeck(card)
            | DiscardedFromHand(card)
                if card.print.card().side == Runner =>
            {
                self.grip.clear()
            }
            Discard { side: Runner, .. } => self.grip.clear(),
            _ => {}
        }
        if self.grip.is_empty() {
            self.grip_size = 0;
        }
    }

    pub(crate) fn check_grip_size(&mut self, size: usize) {
        // Unknown departures invalidate every candidate. Do not look in the
        // current hand to decide which title the opponent should forget.
        if self.grip_size != size {
            self.grip.clear();
            self.grip_size = 0;
        }
    }

    pub(crate) fn new_turn(&mut self) {
        self.actions = 0;
        self.contests = 0;
        self.playing = false;
    }
    pub(crate) fn begin_action(&mut self) {
        self.playing = true;
    }
    pub(crate) fn finish_action(&mut self) {
        if std::mem::take(&mut self.playing) {
            self.actions += 1;
        }
    }
    pub(crate) fn event(&mut self, event: RunEvent) {
        if self.runs.len() == 16 {
            self.runs.remove(0);
        }
        self.runs.push(event);
        self.count += 1;
    }
    /// The physical source is public when both bids are announced. Never
    /// retain its handle or the first commitment before the reveal.
    pub(crate) fn reveal_psi(&mut self, source: PrintId, bids: [u8; 2]) -> bool {
        let number = self.psi.map_or(1, |(n, ..)| n + 1);
        self.psi = Some((number, source, bids));
        self.contests += 1;
        self.event(RunEvent::Bid);
        self.contests == 1
    }
}

impl Game {
    pub(super) fn observed_events(&self) -> (Vec<RunEvent>, u64, Option<PsiResult>) {
        let h = &self.observed;
        (h.runs.clone(), h.count, h.psi)
    }

    /// A bid uses the contest ordinal on this turn. All other decisions
    /// use completed click actions, never raw input or timing-window counts.
    pub fn decision_number(&self) -> u32 {
        if self.funding.is_none()
            && self.prevention.is_none()
            && self.phase == Phase::Choice
            && self
                .prompt
                .is_some_and(|p| matches!(p.effect, Effect::Psi(_)))
        {
            self.observed.contests
        } else {
            self.observed.actions
        }
    }

    fn public_run_source(&self, uid: Uid) -> Option<PrintId> {
        let p = self.piece(uid)?;
        match self.location_before_move(uid) {
            Location::Hand | Location::Deck => None,
            Location::Resolving | Location::Scored => Some(p.id),
            _ if p.rezzed
                || p.faceup
                || uid == self.corp.identity.uid
                || uid == self.runner.identity.uid =>
            {
                Some(p.id)
            }
            _ => None,
        }
    }

    /// Consume the same facts as the causal journal even for headless
    /// decisions where full transaction recording is disabled.
    pub(crate) fn record_run_event(&mut self, fact: Occurrence) -> Option<crate::EventRef> {
        let event = match &fact {
            Occurrence::RunStarted { server, .. } => RunEvent::Start {
                server: server.clone(),
                via: self
                    .run
                    .as_ref()
                    .and_then(|r| r.source)
                    .and_then(|uid| self.public_run_source(uid)),
            },
            Occurrence::Redirected { .. } => RunEvent::Redirect,
            Occurrence::SuccessfulRun(server) => RunEvent::Outcome {
                server: server.clone(),
                success: true,
                stopped_by_ice: false,
            },
            Occurrence::RunEnded {
                stopped: Some((server, reason)),
                ..
            } => RunEvent::Outcome {
                server: server.clone(),
                success: false,
                stopped_by_ice: *reason == RunStop::Ice,
            },
            _ => return self.record_occurrence(fact),
        };
        self.observed.event(event);
        self.record_occurrence(fact)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Action, Side, id,
        test_support::{install, restore, table},
    };

    #[test]
    fn an_ordered_look_is_private_to_the_inspecting_runner_across_restore() {
        let mut g = table();
        let before = restore(&g);
        g.look_at_top(Side::Corp, Side::Corp, 2, false);
        assert!(
            g.observe(Side::Runner, &g.actions())
                .unwrap()
                .hq_changes
                .recent
                .is_empty()
        );
        g.look_at_top(Side::Runner, Side::Corp, 1, false);
        let mut after = restore(&g);
        let own = after.observe(Side::Runner, &after.actions()).unwrap();
        assert_eq!(
            own.hq_changes.recent,
            [(
                own.corp_draws,
                HqChange::RdLook {
                    id: after.corp.deck[0].id,
                    index: 0,
                    size: after.corp.deck.len(),
                    shuffles: own.corp_shuffles,
                }
            )]
        );
        after.side = Side::Corp;
        after.active = Side::Corp;
        after.corp.clicks = 3;
        let other = after.observe(Side::Corp, &after.actions()).unwrap();
        // The Corp remembers its own two-card look. The later one-card
        // Runner look must not add a third entry or replace either card.
        assert_eq!(other.hq_changes.count, 2);
        assert_eq!(
            other.hq_changes.recent,
            [0, 1].map(|index| (
                other.corp_draws,
                HqChange::RdLook {
                    id: after.corp.deck[usize::from(index)].id,
                    index,
                    size: after.corp.deck.len(),
                    shuffles: other.corp_shuffles,
                }
            ))
        );
        let mut runner_only = restore(&before);
        runner_only.look_at_top(Side::Runner, Side::Corp, 2, false);
        runner_only.side = Side::Corp;
        runner_only.active = Side::Corp;
        runner_only.corp.clicks = 3;
        let private = runner_only
            .observe(Side::Corp, &runner_only.actions())
            .unwrap();
        assert_eq!(private.hq_changes, HqChanges::default());
        assert_eq!(
            before
                .observe(Side::Runner, &before.actions())
                .unwrap()
                .hq_changes,
            HqChanges::default()
        );
    }

    #[test]
    fn a_remote_theft_is_public_and_survives_restore_only_on_that_branch() {
        let mut g = table();
        g.active = Side::Corp;
        g.side = Side::Corp;
        g.phase = Phase::Action;
        g.corp.clicks = 3;
        let hq = install(&mut g, "superconducting_hub");
        g.steal(hq).unwrap();
        let uid = install(&mut g, "superconducting_hub");
        let agenda = g.server_mut("hq").unwrap().root.pop().unwrap();
        g.servers.push(crate::Server {
            id: "remote2".into(),
            ice: Vec::new(),
            root: vec![agenda],
        });
        let prior = restore(&g);
        assert!(prior.observed.stolen_from.is_empty());
        g.steal(uid).unwrap();
        let resumed = restore(&g);
        let seen = resumed.observe(Side::Corp, &resumed.actions()).unwrap();
        assert_eq!(seen.runner.stolen_from, ["remote2"]);
        assert!(prior.observed.stolen_from.is_empty());
    }

    #[test]
    fn only_a_disclosed_transfer_keeps_its_reveal_link_across_intervening_events() {
        use crate::activity::Occurrence;
        let mut g = table();
        let mut card = g.runner.deck.pop().unwrap();
        let mut hidden = g.runner.deck.pop().unwrap();
        let face = id("cleaver").unwrap();
        card.id = face;
        hidden.id = id("swift").unwrap();
        g.begin_recording();
        let reveal = g
            .reveal_one(Side::Runner, face, Some(Location::Deck))
            .unwrap();
        let intervening = g
            .reveal_one(Side::Corp, id("hedge_fund").unwrap(), Some(Location::Deck))
            .unwrap();
        g.give_revealed_to_hand(card, Location::Deck, Some(reveal));
        g.give_to_hand(hidden, Location::Deck);
        let transfers = g
            .activity()
            .events
            .iter()
            .filter_map(|e| match &e.fact {
                Occurrence::ToHand {
                    public, revealed, ..
                } => Some((*public, *revealed, e.parent)),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_ne!(intervening.id, reveal.id);
        assert_eq!(
            transfers,
            [(true, true, Some(reveal.id)), (false, false, None)]
        );
        let mut g = restore(&g);
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.phase = Phase::Action;
        g.corp.clicks = 3;
        let view = g.observe(Side::Corp, &g.actions()).unwrap();
        assert_eq!(view.reveals.len(), 1);
        assert_eq!(view.reveals[0].id, Some(face));
        assert!(view.reveals[0].uid.is_empty());
    }

    #[test]
    fn a_public_search_survives_the_wait_for_a_corp_decision_and_a_save() {
        fn known(g: &Game) -> Vec<PrintId> {
            let mut g = g.clone();
            g.active = Side::Corp;
            g.side = Side::Corp;
            g.phase = Phase::Action;
            g.corp.clicks = 3;
            g.observe(Side::Corp, &g.actions())
                .unwrap()
                .reveals
                .into_iter()
                .map(|p| {
                    assert!(p.uid.is_empty());
                    p.id.unwrap()
                })
                .collect()
        }
        let mut g = table();
        let mut found = g.runner.deck.pop().unwrap();
        found.id = id("mayfly").unwrap();
        let uid = found.uid;
        let print = found.id;
        let mut private = g.clone();
        private.give_to_hand(found.clone(), Location::Deck);
        assert!(known(&private).is_empty());
        g.give_revealed_to_hand(found, Location::Deck, None);
        g = restore(&g);
        g.observed.new_turn();
        g.begin_recording();
        assert_eq!(known(&g), [print]);
        assert!(
            g.observe(Side::Runner, &g.actions())
                .unwrap()
                .reveals
                .is_empty()
        );
        let mut hidden = g.clone();
        hidden.runner.hand.pop();
        let other = hidden.runner.deck.pop().unwrap();
        hidden.give_to_hand(other, Location::Deck);
        assert!(known(&hidden).is_empty());
        let install = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Install {uid: offered, ..} if *offered == uid))
            .unwrap();
        g.apply(install).unwrap();
        assert!(known(&g).is_empty());
    }

    #[test]
    fn a_reopened_secret_bid_uses_its_own_ordinal_and_only_a_settled_bet_enters_memory() {
        let mut g = table();
        install(&mut g, "snowflake");
        g.apply(Action::Credit).unwrap();
        assert_eq!(g.decision_number(), 1);
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..20 {
            if g.actions().contains(&Action::Bid(0)) {
                break;
            }
            assert_eq!(g.decision_number(), 1);
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.decision_number(), 0);
        let mut other = restore(&g);
        g.apply(Action::Bid(2)).unwrap();
        other.apply(Action::Bid(1)).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.decision_number(), 0);
        assert_eq!(g.side, Side::Runner);
        assert_eq!(g.observed_events(), other.observed_events());
        assert!(g.observed_events().2.is_none());
        g.apply(Action::Bid(1)).unwrap();
        let (events, count, reveal) = restore(&g).observed_events();
        assert_eq!(reveal, Some((1, id("snowflake").unwrap(), [2, 1])));
        assert_eq!(
            events,
            [
                RunEvent::Start {
                    server: "hq".into(),
                    via: None
                },
                RunEvent::Bid,
                RunEvent::Outcome {
                    server: "hq".into(),
                    success: false,
                    stopped_by_ice: true
                }
            ]
        );
        assert_eq!(count, 3);
        assert_eq!(g.decision_number(), 2);
    }
}
