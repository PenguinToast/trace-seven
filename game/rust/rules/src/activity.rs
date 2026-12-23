//! Ordered facts for one committed decision, including its automatic effects.
//! This is separate from trigger dispatch. A trigger may be declined or
//! prevented, whereas a journal entry describes something that happened.
use crate::{Game, Piece, PrintId, Side, Uid};
use serde::{Deserialize, Serialize};

pub use trace7_cards::behavior::Damage as DamageType;
mod location;
pub use location::Location;
mod stack;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScoreExit {
    Forfeit,
    Exchange,
    Move,
}
pub(super) use stack::Stack;

/// The physical copy and its *then-current* handle. Neither an internal UID
/// nor this private print ID is safe to forward to a client.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub uid: Uid,
    pub print: PrintId,
    pub handle: u64,
}

impl From<&Piece> for Source {
    fn from(piece: &Piece) -> Self {
        Self {
            uid: piece.uid,
            print: piece.id,
            handle: piece.handle,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rule {
    Action,
    Turn,
    MandatoryDraw,
    Mulligan,
    Access,
    Run,
    Discard,
    Setup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cause {
    Rule(Rule),
    /// A triggered or activated ability, independent of the print type.
    Card(Source),
    Play(Source),
    Subroutine(Source),
}

impl Cause {
    pub fn source(self) -> Option<Source> {
        match self {
            Self::Rule(_) => None,
            Self::Card(card) | Self::Play(card) | Self::Subroutine(card) => Some(card),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    /// Unique on the current line of play, including across saved prompts.
    pub invocation: u64,
    pub cause: Cause,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u64>,
    pub origin: Origin,
    pub fact: Occurrence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CounterKind {
    Advancement,
    Agenda,
    Credits,
    Power,
    Virus,
    BadPublicity,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Occurrence {
    Draw {
        side: Side,
        count: u64,
    },
    Credits(Transaction),
    Tags {
        by: Side,
        delta: i16,
    },
    BadPublicity(i16),
    Damage {
        kind: DamageType,
        amount: usize,
        lethal: bool,
        /// Public losses in sampled order. Only the Runner knows the old grip handles.
        lost: Vec<Source>,
    },
    Trash {
        card: Source,
        from: Location,
        by: Side,
    },
    Turn {
        side: Side,
        turn: u32,
    },
    Discard {
        side: Side,
        count: usize,
    },
    RunStarted(String),
    SuccessfulRun(String),
    RunEnded {
        successful: bool,
    },
    /// Capture the audience and breach step before an access reaction can
    /// move this copy, reveal it, or replace the current access altogether.
    Accessed {
        card: Source,
        from: String,
        index: usize,
        total: Option<usize>,
        public: bool,
    },
    /// Smart timing counts these accesses together, outside the interactive
    /// total. Their physical identities belong only to the private journal.
    RemainingArchives {
        cards: Vec<Source>,
        index: usize,
    },
    AccessEnded,
    ArchivesRevealed,
    RootMoved {
        card: Source,
        server: String,
    },
    Counter {
        card: Source,
        kind: CounterKind,
        delta: i16,
        remaining: i16,
    },
    Scored {
        card: Source,
        from: Location,
        side: Side,
        points: i16,
    },
    /// A direct addition, distinct from scoring or stealing an agenda.
    AddedToScore {
        card: Source,
        side: Side,
        points: i16,
    },
    ScoreLeft {
        card: Source,
        reason: ScoreExit,
        side: Side,
        points: i16,
    },
    Rezzed {
        card: Source,
        paid: i16,
    },
    Derezzed {
        card: Source,
        by: Side,
    },
    Installed(Source),
    Played(Source),
    Broken {
        source: Source,
        ice: Source,
        indices: Vec<usize>,
        live: usize,
        full: bool,
    },
    Fired {
        index: usize,
        copied: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pool {
    Credits,
    Run,
    /// A cost paid directly from a specific card.
    Hosted {
        card: Source,
        remaining: i16,
    },
    /// Transfer from this card to the player's credit pool.
    Payout {
        card: Source,
        remaining: i16,
    },
}

/// A single mutation and its funding source. Only the engine journal holds
/// the physical bank identity. Receipt projection applies visibility rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transaction {
    pub side: Side,
    pub pool: Pool,
    pub delta: i16,
    /// Forced losses do not pay costs or satisfy "spent credits" triggers.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub loss: bool,
}

impl Transaction {
    pub fn is_payment(&self) -> bool {
        self.delta < 0 && !self.loss
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Activity {
    pub events: Vec<JournalEntry>,
}

impl Activity {
    pub const EMPTY: Self = Self { events: Vec::new() };

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn transactions(&self) -> impl Iterator<Item = &Transaction> {
        self.events.iter().filter_map(|entry| match &entry.fact {
            Occurrence::Credits(t) => Some(t),
            _ => None,
        })
    }
}

impl Game {
    pub fn journal_handle(&self, source: Source) -> String {
        self.public_handle(source.handle)
    }

    pub fn journal_action(&self, invocation: u64) -> String {
        let key = trace7_entropy::tag(&self.handles.0, b"journal/invocation", &[]);
        let mut out = [0; trace7_entropy::HANDLE];
        trace7_entropy::handles(&key, invocation, &mut out);
        String::from_utf8(out.to_vec()).expect("base64 identifier")
    }

    pub(crate) fn start_rule(&mut self, rule: Rule) {
        if self.activity.is_some() {
            self.queue.start(Cause::Rule(rule));
        }
    }

    /// Only these references can cross a decision boundary. Viewers map
    /// them to their own caption and event positions outside the rules.
    pub fn pending_receipts(&self) -> impl Iterator<Item = u64> + '_ {
        self.queue.pending_receipts()
    }

    pub(crate) fn start_card(&mut self, uid: Uid) {
        self.start_source(uid, Cause::Card);
    }

    pub(crate) fn start_source(&mut self, uid: Uid, cause: fn(Source) -> Cause) {
        if self.activity.is_some()
            && let Some(card) = self.piece(uid).map(Source::from)
        {
            self.queue.start(cause(card));
        }
    }

    pub(crate) fn record_occurrence(&mut self, fact: Occurrence) {
        if let Some(activity) = &mut self.activity {
            activity.events.push(self.queue.record(fact));
        }
    }

    pub(crate) fn record_counter(
        &mut self,
        card: Source,
        kind: CounterKind,
        delta: i16,
        remaining: i16,
    ) {
        if delta != 0 {
            self.record_occurrence(Occurrence::Counter {
                card,
                kind,
                delta,
                remaining,
            });
        }
    }

    pub fn begin_recording(&mut self) {
        self.activity = Some(Activity::EMPTY);
    }

    pub fn activity(&self) -> &Activity {
        static EMPTY: Activity = Activity::EMPTY;
        self.activity.as_ref().unwrap_or(&EMPTY)
    }

    /// Static income is a pool change, not a gain instruction. In particular
    /// it must not trigger agenda and operation credit-gain reactions.
    pub(crate) fn modifier_income(&mut self, source: Source, income: i16) {
        let side = source.print.card().side;
        let credits = &mut self.player_mut(side).credits;
        let delta = income.min(i16::MAX - *credits);
        if delta <= 0 {
            return;
        }
        *credits += delta;
        if let Some(activity) = &mut self.activity {
            let fact = Occurrence::Credits(Transaction {
                side,
                pool: Pool::Credits,
                delta,
                loss: false,
            });
            activity
                .events
                .push(self.queue.record_modifier(source, fact));
        }
    }

    pub(crate) fn record_gain(&mut self, side: Side, delta: i16) {
        self.record_income(side, Pool::Credits, delta);
    }

    pub(crate) fn record_income(&mut self, side: Side, pool: Pool, delta: i16) {
        self.record_credits(Transaction {
            side,
            pool,
            delta,
            loss: delta < 0,
        });
    }

    pub(crate) fn record_payment(&mut self, side: Side, pool: Pool, amount: i16) {
        self.record_credits(Transaction {
            side,
            pool,
            delta: -amount,
            loss: false,
        });
    }

    fn record_credits(&mut self, entry: Transaction) {
        if entry.delta != 0 {
            self.record_occurrence(Occurrence::Credits(entry));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Action, Phase,
        Side::{Corp, Runner},
        id, pay, runner,
        test_support::{install, restore, table},
    };

    #[test]
    fn tags_and_damage_survive_net_zero_changes_and_flatline_does_not_sample_grip() {
        let mut g = table();
        let before: Vec<_> = g.runner.hand.iter().map(Source::from).collect();
        g.begin_recording();
        g.start_rule(Rule::Action);
        g.unpreventable_tag(2).unwrap();
        g.remove_tags_by(Corp, 2).unwrap();
        g.suffer_damage(2, DamageType::Core).unwrap();
        let remaining = g.runner.hand.len();
        g.suffer_damage(remaining + 1, DamageType::Net).unwrap();
        let events = &g.activity().events;
        assert_eq!(events.len(), 4);
        assert!(matches!(
            events[0].fact,
            Occurrence::Tags {
                by: Runner,
                delta: 2
            }
        ));
        assert!(matches!(
            events[1].fact,
            Occurrence::Tags {
                by: Corp,
                delta: -2
            }
        ));
        let Occurrence::Damage {
            lost,
            lethal: false,
            kind: DamageType::Core,
            amount: 2,
        } = &events[2].fact
        else {
            panic!()
        };
        assert_eq!(lost.len(), 2);
        assert!(lost.iter().all(|p| before.contains(p)));
        assert_eq!(
            lost,
            &g.runner
                .discard
                .iter()
                .map(Source::from)
                .collect::<Vec<_>>()
        );
        assert!(
            matches!(&events[3].fact, Occurrence::Damage {lethal:true, lost, ..} if lost.is_empty())
        );
        assert_eq!(g.runner.hand.len(), remaining);
        assert_eq!(g.winner, Some(Corp));
    }

    #[test]
    fn final_instalment_keeps_its_cause_after_self_trash_and_before_mandatory_draw() {
        let mut g = table();
        let uid = install(&mut g, "nico_campaign");
        g.piece_mut(uid).unwrap().credits = 3;
        let source = Source::from(g.piece(uid).unwrap());
        g.begin_turn(Corp).unwrap();
        g.apply(Action::Continue).unwrap();
        let mut g = restore(&g);
        g.begin_recording();
        g.apply(Action::Continue).unwrap();
        let events = &g.activity().events;
        let [gain, trash, draw, mandatory] = events.as_slice() else {
            panic!("{events:?}")
        };
        assert_eq!(
            gain.fact,
            Occurrence::Credits(Transaction {
                side: Corp,
                delta: 3,
                pool: Pool::Payout {
                    card: source,
                    remaining: 0
                },
                loss: false,
            })
        );
        assert_eq!(
            trash.fact,
            Occurrence::Trash {
                card: source,
                from: Location::Installed(Some("hq".to_string())),
                by: Corp
            }
        );
        assert_eq!(
            draw.fact,
            Occurrence::Draw {
                side: Corp,
                count: 1
            }
        );
        assert_eq!(mandatory.fact, draw.fact);
        assert_eq!(gain.origin.cause, Cause::Card(source));
        for (previous, next) in [(gain, trash), (trash, draw)] {
            assert_eq!(previous.origin, next.origin);
            assert_eq!(next.parent, Some(previous.id));
        }
        assert_eq!(mandatory.origin.cause, Cause::Rule(Rule::MandatoryDraw));
        assert_eq!(mandatory.parent, None);
        assert_ne!(mandatory.origin.invocation, draw.origin.invocation);
    }

    #[test]
    fn invoking_the_same_copy_twice_gets_distinct_receipt_keys() {
        let mut g = table();
        let uid = install(&mut g, "liberated_account");
        g.piece_mut(uid).unwrap().credits = 8;
        let action = Action::Ability { uid, index: 0 };
        g.begin_recording();
        g.apply(action.clone()).unwrap();
        let first = g.activity().events.last().unwrap().origin;
        assert!(matches!(first.cause,Cause::Card(card) if card.uid==uid));
        let first_key = g.journal_action(first.invocation);
        let mut g = restore(&g);
        g.begin_recording();
        while !g.actions().contains(&action) {
            assert_eq!(g.phase, Phase::Response);
            g.apply(Action::Continue).unwrap();
        }
        g.apply(action).unwrap();
        let second = g.activity().events.last().unwrap().origin;
        assert_eq!(second.cause, first.cause);
        assert_ne!(first_key, g.journal_action(second.invocation));
        assert_eq!(first_key, g.journal_action(first.invocation));
    }

    #[test]
    fn interrupted_nested_trigger_resumes_the_original_play_after_restore() {
        let mut g = table();
        let play = id("guinea_pig").unwrap();
        g.runner.hand[0].id = play;
        let uid = g.runner.hand[0].uid;
        g.runner.hand[1].id = id("steelskin_scarring").unwrap();
        let reaction = Source::from(&g.runner.hand[1]);
        g.begin_recording();
        g.apply(Action::Play {
            uid,
            cost: play.card().cost.unwrap_or_default(),
        })
        .unwrap();
        let origin = g.activity().events[0].origin;
        assert!(matches!(origin.cause, Cause::Play(s) if s.uid == uid));
        let last = g.activity().events.last().unwrap().id;
        let mut g = restore(&g);
        assert!(g.pending_receipts().any(|key| key == origin.invocation));
        g.begin_recording();
        g.apply(Action::Runner(runner::Choice::Confirm(true)))
            .unwrap();
        let draw = g
            .activity()
            .events
            .iter()
            .find(|e| matches!(e.fact, Occurrence::Draw { .. }))
            .unwrap();
        assert_eq!(draw.origin.cause, Cause::Card(reaction));
        assert_eq!(draw.parent, Some(last));
        let payout = g
            .activity()
            .events
            .iter()
            .find(|e| matches!(e.fact, Occurrence::Credits(Transaction { delta: 10, .. })))
            .unwrap();
        assert_eq!(payout.origin, origin);
        assert_eq!(payout.parent, Some(last));
        assert!(payout.id > draw.id && draw.id > last);
    }

    fn draws(g: &Game) -> Vec<(Cause, Side, u64)> {
        g.activity()
            .events
            .iter()
            .filter_map(|e| match e.fact {
                Occurrence::Draw { side, count } => Some((e.origin.cause, side, count)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn mulligan_and_compulsory_draw_are_independent_even_in_one_record() {
        let mut g = table();
        g.phase = Phase::Mulligan;
        g.runner.identity.id = id("andromeda_dispossessed_ristie").unwrap();
        g.begin_recording();
        g.apply(Action::Mulligan).unwrap();
        assert_eq!(draws(&g), [(Cause::Rule(Rule::Mulligan), Runner, 9)]);
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
        assert_eq!(
            draws(&g),
            [
                (Cause::Rule(Rule::Mulligan), Runner, 9),
                (Cause::Rule(Rule::MandatoryDraw), Corp, 1)
            ]
        );
        assert!(restore(&g).activity().is_empty());
    }

    #[test]
    fn pending_shared_draw_counts_only_cards_actually_dealt() {
        let mut g = table();
        install(&mut g, "the_class_act");
        g.begin_recording();
        g.draw_together(2).unwrap();
        assert!(g.activity().is_empty());
        let mut resumed = restore(&g);
        resumed.begin_recording();
        let bottom = resumed.runner.deck[0].uid;
        resumed.apply(Action::Select(bottom)).unwrap();
        assert_eq!(
            draws(&resumed)
                .iter()
                .map(|&(_, _, n)| n)
                .collect::<Vec<_>>(),
            [2, 2]
        );
        resumed.begin_recording();
        resumed.corp.deck.clear();
        resumed.draw_together(1).unwrap();
        assert!(resumed.winner.is_some());
        assert!(resumed.activity().is_empty());
    }

    #[test]
    fn losses_report_the_amount_available_and_never_count_as_spending() {
        let mut g = table();
        g.corp.credits = 4;
        g.begin_recording();
        g.pay(Corp, 1).unwrap();
        g.gain(Corp, -1).unwrap();
        assert_eq!(g.lose_credits(Corp, 5), 2);
        assert_eq!(g.lose_credits(Corp, 1), 0);
        let entries = g.activity().transactions().collect::<Vec<_>>();
        assert_eq!(entries.len(), 3);
        assert!(entries[0].is_payment());
        assert!(entries[1].loss && !entries[1].is_payment());
        assert!(entries[2].loss && !entries[2].is_payment());
        assert_eq!(entries[2].delta, -2);
    }

    #[test]
    fn payment_and_income_stay_ordered_and_unused_run_credits_expire_silently() {
        let mut g = table();
        g.bad_pub = 2;
        let p = &mut g.runner.hand[0];
        p.id = id("overclock").unwrap();
        let uid = p.uid;
        g.begin_recording();
        g.apply(Action::Play { uid, cost: 1 }).unwrap();
        g.apply(Action::Runner(runner::Choice::Run("hq".into())))
            .unwrap();
        let bank = Source::from(g.piece(uid).unwrap());
        pay::debit(&mut g, 4).unwrap();
        g.gain(Runner, 1).unwrap();
        crate::run::finish(&mut g).unwrap();
        g.settle().unwrap();
        assert_eq!(g.runner.credits, 12);
        let activity = g.activity();
        assert_eq!(
            activity
                .transactions()
                .map(|t| (t.side, t.pool, t.delta))
                .collect::<Vec<_>>(),
            [
                (Runner, Pool::Credits, -1),
                (Runner, Pool::Run, -2),
                (
                    Runner,
                    Pool::Hosted {
                        card: bank,
                        remaining: 3
                    },
                    -2
                ),
                (Runner, Pool::Credits, 1)
            ]
        );
        let encoded = serde_json::to_vec(activity).unwrap();
        assert_eq!(
            &serde_json::from_slice::<Activity>(&encoded).unwrap(),
            activity
        );
        g.begin_recording();
        assert!(g.pay(Corp, 99).is_err());
        assert!(g.activity().is_empty());
    }
}
