//! A card can gate its response and opt an event into Smart ordering. A missing rule or
//! a rule returning None keeps the player's choice. Only public facts are
//! available, including whether another active card may react.
use crate::{Definition, Event};
use smallvec::SmallVec;
use trace7_catalog::Side;

pub trait Facts {
    fn successful_here_last_turn(&self) -> bool;
    fn hq_at_limit(&self) -> bool;
    fn has_hq_or_facedown_archive(&self) -> bool;
    fn runner_clicks(&self) -> u8;
    fn runner_credits(&self) -> i16;
    fn credits(&self) -> i16;
    fn viruses(&self) -> i16;
    fn power(&self) -> i16;
    fn at_designated_server(&self) -> bool;
    fn agenda(&self) -> i16;
    fn can_charge(&self) -> bool;
    fn unused_memory(&self) -> i16;
    fn ice_passed(&self) -> usize;
    fn protecting_ice(&self) -> usize;
    fn archives_flipped(&self) -> usize;
    fn archives_empty(&self) -> bool;
    fn heap_empty(&self) -> bool;
    fn has_unrezzed_ice(&self) -> bool;
    fn has_resource(&self) -> bool;
    fn other_scored_copy(&self) -> bool;
    fn has_target(&self) -> bool;
    fn scored_this_turn(&self) -> bool;
    fn stolen(&self) -> bool;
    fn tagged(&self) -> bool;
    fn host_rezzed(&self) -> bool;
    fn host_protects_attacked(&self) -> bool;
    fn unused_in_run(&self) -> bool;
    fn has_hosted(&self) -> bool;
    fn runner_has_drawn(&self) -> bool;
    fn grip_size(&self) -> usize;
    fn has_mark(&self) -> bool;
    fn action_count(&self) -> usize;
    fn distinct_actions(&self, count: usize) -> bool;
    fn operation_played(&self) -> bool;
    fn attacked(&self, id: &str) -> bool;
    fn observes(&self, change: Change) -> bool;
    fn corp_credits(&self) -> i16;
    fn advancement(&self) -> i16;
    fn used(&self) -> bool;
    fn resolved_subroutine(&self) -> bool;
    fn breached_target(&self) -> bool;
    fn face(&self) -> u8;
    fn accessed_this_turn(&self) -> bool;
    fn all_centrals(&self) -> bool;
    fn threat(&self) -> i16;
    fn can_install_from_heap(&self) -> bool;
    fn agenda_op_credit(&self) -> bool;
    fn hq_size(&self) -> usize;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Change {
    Trash,
    AgendaOpCredit,
    BeforeDraw(Side),
    Draw(Side),
}

/// Independent effects can accompany any one group. Distinct groups
/// may interact, even if each would be safe to resolve on its own.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Group {
    Draw(Side),
    OptionalCorpDraw,
    RevealRd,
    SelfTrash,
    Mark,
    /// Resolution cannot change the board, even after another reaction.
    Inert,
    /// One optional decision may follow independent mandatory instructions.
    SingleChoice,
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

    pub const CHOICE: Self = Self {
        group: Some(Group::SingleChoice),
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
    pub(crate) const fn identify_mark() -> Self {
        Self::new(Event::TurnStarted, |g| {
            Some(Hint {
                group: Some(if g.has_mark() {
                    Group::Inert
                } else {
                    Group::Mark
                }),
                ..Hint::FIXED
            })
        })
    }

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
        Self::new(event, |_| None).available_if(available)
    }

    pub(crate) const fn available_if(mut self, available: fn(&dyn Facts) -> bool) -> Self {
        self.available = available;
        self
    }

    pub(crate) const fn fixed(event: Event) -> Self {
        Self::new(event, |_| Some(Hint::FIXED))
    }

    /// A score payout is independent unless it can open another window.
    /// Quote it without adding it to the batchable turn-start income.
    pub(crate) const fn score_credits<const N: i16>() -> Self {
        Self::new(Event::Scored, |g| {
            (!g.observes(Change::AgendaOpCredit)).then_some(Hint::FIXED)
        })
        .quoted(|_| Quote {
            parts: smallvec::smallvec![crate::ability::Text::Number("Gain {0}₡.", N.into())],
            income: None,
            review: None,
        })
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
