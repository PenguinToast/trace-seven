//! Card text runs against this interface. Reading a decision is pure so
//! previews, payment review and recovery cannot spend resources or draw
//! randomness. Only the chosen continuation receives mutation rights.
//!
//! A pending reaction is identified by the physical source and event.
//! Functions and UI text never enter a checkpoint.
use crate::{Effect, Event, ability::Text};
use trace7_catalog::{PrintId, Side};

pub type Result<T = ()> = std::result::Result<T, &'static str>;
pub type Handler = fn(&mut dyn Actions) -> Result;

pub type Callback = fn(&Context) -> Decision;

/// Adding a card to a score area is distinct from scoring or stealing it.
/// Existing counters survive transfers and a puzzle starts after placement.
#[derive(Debug)]
pub struct Scoring {
    pub added_counters: fn(ScoreEntry) -> i16,
    pub active: fn(Side, i16) -> bool,
    pub points: fn(i16) -> i16,
}

pub struct ScoreEntry {
    pub side: Side,
    pub from_archives: bool,
}

impl Scoring {
    pub fn value(&self, side: Side, counters: i16, printed: i16) -> i16 {
        if (self.active)(side, counters) {
            (self.points)(printed)
        } else {
            printed
        }
    }
}

pub const fn when(on: Event, begin: Callback) -> crate::Trigger {
    crate::Trigger {
        on,
        body: crate::Body::Callback(begin),
    }
}

/// Facts used by continuous modifiers. No mutable or hidden collections.
#[derive(Clone, Copy)]
pub struct Stats {
    pub tags: u8,
    pub runner_credits: i16,
    /// Higher of the two public agenda scores.
    pub threat: i16,
    pub scored_this_turn: i16,
    pub grip: usize,
    pub core: u8,
}

#[derive(Clone, Copy)]
pub struct Context {
    pub stats: Stats,
    pub advancement: usize,
    /// Smart timing can skip an ineffective offer only before it is shown.
    pub skip_ineffective: bool,
}

/// The rules own zone bookkeeping, damage prevention, victory and any
/// resulting triggers. A card never receives the underlying position.
pub trait Actions {
    fn context(&self) -> Context;
    /// Read the source's current location after intervening effects.
    fn in_unprotected_root(&self) -> bool;
    /// Queue a sequence in printed order under this source and controller.
    /// Each instruction and its reactions finish before the next starts.
    fn queue(&mut self, effects: &[Effect]) -> Result;
    fn deal_damage(&mut self, amount: usize, kind: Damage) -> Result<DamageReport>;
    fn damage(&mut self, amount: usize, kind: Damage) -> Result {
        self.deal_damage(amount, kind).map(drop)
    }
    fn reveal_source(&mut self) -> Result;
    fn trash_source(&mut self) -> Result;
    /// Snapshot the attacked server at resolution, then apply one trash batch.
    fn trash_attacked_root(&mut self) -> Result;
    fn tag(&mut self, count: u8) -> Result;
    fn remove_tags(&mut self, count: u8) -> Result;
    fn spend_advancement(&mut self, count: u8) -> Result;
    fn gain_clicks(&mut self, side: Side, count: u8) -> Result;
    fn prevent_scoring_this_turn(&mut self);
    fn add_to_score(&mut self, side: Side, points: i16) -> Result;
    fn remove_agenda_counters(&mut self, side: Side, count: i16) -> Result;
    fn remove_from_game(&mut self) -> Result;
    /// After nested effects have resolved, repeat this instruction.
    fn repeat(&mut self);
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Damage {
    Net,
    Core,
    Meat,
}

/// Only the cards trashed by one damage event. Most hits fit inline.
#[derive(Default)]
pub struct DamageReport {
    pub trashed: smallvec::SmallVec<[PrintId; 4]>,
}

impl DamageReport {
    pub fn hit(&self, named: PrintId) -> bool {
        self.trashed.contains(&named)
    }
}

pub enum Decision {
    Done,
    Apply(Handler),
    Choose(Choice),
    Name {
        /// Highlights likely names. Eligibility comes from the pinned pool.
        hint: Side,
        then: fn(&mut dyn Actions, PrintId) -> Result,
    },
}

#[derive(Clone, Copy, Default)]
pub struct Price {
    pub credits: i16,
    pub clicks: u8,
}

impl Price {
    pub const fn credits(credits: i16) -> Self {
        Self { credits, clicks: 0 }
    }
}

pub struct Choice {
    pub side: Side,
    pub prompt: Prompt,
    pub yes: Branch,
    pub no: Branch,
}

impl Choice {
    pub fn branch(&self, yes: bool) -> &Branch {
        if yes { &self.yes } else { &self.no }
    }
}

pub struct Branch {
    pub label: Label,
    pub price: Price,
    pub resolve: Handler,
}

impl Branch {
    pub fn new(label: Label, resolve: Handler) -> Self {
        Self {
            label,
            price: Price::default(),
            resolve,
        }
    }

    pub fn paying(mut self, price: Price) -> Self {
        self.price = price;
        self
    }
}

pub enum Prompt {
    Message(Text),
    NumberAndSource(&'static str, usize),
    PayToTrigger,
    Source,
}

pub enum Label {
    Answer,
    /// An explicitly public yes/no choice. Only the preview uses this label.
    Preview(&'static str),
    Optional,
    Pay,
    TakeTags(u8),
    Prevent(Damage, u8),
    Mode {
        id: &'static str,
        label: Text,
        terms: Option<&'static ModeTerms>,
    },
}

pub struct ModeTerms {
    pub effect: Text,
    pub detail: Detail,
    pub credit_gain: bool,
    pub damage: Option<(Damage, u8)>,
}

pub enum Detail {
    Text(Text),
    Count(&'static str, i16),
}

pub fn paid_trigger(side: Side, credits: i16, effect: Handler) -> Decision {
    Decision::Choose(Choice {
        side,
        prompt: Prompt::PayToTrigger,
        yes: Branch::new(Label::Optional, effect).paying(Price::credits(credits)),
        no: Branch::new(Label::Optional, |_| Ok(())),
    })
}
