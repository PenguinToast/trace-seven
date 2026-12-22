//! A card can gate its response and opt an event into Smart ordering. A missing rule or
//! a rule returning None keeps the player's choice. Only public facts are
//! available, including whether another active card may react.
use crate::{Definition, Event};
use smallvec::SmallVec;
use trace7_catalog::Side;

pub trait Facts {
    fn credits(&self) -> i16;
    fn viruses(&self) -> i16;
    fn power(&self) -> i16;
    fn can_charge(&self) -> bool;
    fn unused_memory(&self) -> i16;
    fn ice_passed(&self) -> usize;
    fn host_rezzed(&self) -> bool;
    fn has_hosted(&self) -> bool;
    fn runner_has_drawn(&self) -> bool;
    fn action_count(&self) -> usize;
    fn observes(&self, change: Change) -> bool;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Change {
    Trash,
    BeforeDraw(Side),
    Draw(Side),
}

/// Independent effects can accompany any one group. Distinct groups
/// may interact, even if each would be safe to resolve on its own.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Group {
    Draw(Side),
    SelfTrash,
}

#[derive(Clone, Copy, Debug)]
pub struct Hint {
    pub group: Option<Group>,
    pub corp_draws: u8,
}

impl Hint {
    pub const FIXED: Self = Self {
        group: None,
        corp_draws: 0,
    };

    pub fn draw(g: &dyn Facts, side: Side, count: u8) -> Option<Self> {
        (!g.observes(Change::BeforeDraw(side)) && !g.observes(Change::Draw(side))).then_some(Self {
            group: Some(Group::Draw(side)),
            corp_draws: if side == Side::Corp { count } else { 0 },
        })
    }
}

pub struct Quote {
    pub parts: SmallVec<[crate::ability::Text; 3]>,
    pub income: Option<i16>,
    /// A change in these terms should flag the previous choice for review.
    pub review: Option<i16>,
}

impl Quote {
    pub fn text(key: &'static str) -> Self {
        Self {
            parts: smallvec::smallvec![crate::ability::Text::Key(key)],
            income: None,
            review: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Reaction {
    pub event: Event,
    pub eligible: fn(&dyn Facts) -> bool,
    /// Checked at each ordering decision. An earlier resolution can supply
    /// a missing target without creating another triggering occurrence.
    pub available: fn(&dyn Facts) -> bool,
    pub hint: fn(&dyn Facts) -> Option<Hint>,
    pub quote: Option<fn(&dyn Facts) -> Quote>,
}

impl Reaction {
    pub(crate) const fn new(event: Event, hint: fn(&dyn Facts) -> Option<Hint>) -> Self {
        Self {
            event,
            eligible: |_| true,
            available: |_| true,
            hint,
            quote: None,
        }
    }

    pub(crate) const fn when(event: Event, eligible: fn(&dyn Facts) -> bool) -> Self {
        Self::new(event, |_| None).only_if(eligible)
    }

    pub(crate) const fn only_if(mut self, eligible: fn(&dyn Facts) -> bool) -> Self {
        self.eligible = eligible;
        self
    }

    pub(crate) const fn optional(event: Event, available: fn(&dyn Facts) -> bool) -> Self {
        Self {
            available,
            ..Self::new(event, |_| None)
        }
    }

    pub(crate) const fn fixed(event: Event) -> Self {
        Self::new(event, |_| Some(Hint::FIXED))
    }

    pub(crate) const fn quoted(mut self, quote: fn(&dyn Facts) -> Quote) -> Self {
        self.quote = Some(quote);
        self
    }
}

impl Definition {
    pub fn reaction(&self, event: Event) -> Option<&Reaction> {
        self.reactions.iter().find(|rule| rule.event == event)
    }
}
