//! The public modifiers survive projected payments. Only physical counters
//! can be spent. Both live rules and seat-limited projections use this value.
use crate::{Game, definition, observation::Player};
use trace7_cards::ice::Hit;

pub(crate) const BASE_REMOVE_COST: i16 = 2;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tags {
    pub physical: u16,
    pub effective: u16,
    pub tagged: bool,
}

impl Tags {
    pub(crate) fn can_pay_play_cost(physical: u16, rule: &trace7_cards::Definition) -> bool {
        usize::from(physical) >= rule.additional_tag_cost()
    }

    fn permits(
        requires: Option<trace7_cards::ice::TagRequirement>,
        status: impl FnOnce() -> Self,
    ) -> bool {
        requires.is_none_or(|condition| {
            let tags = status();
            condition.met(tags.tagged, tags.effective)
        })
    }

    fn count(physical: u16, additional: u16) -> u16 {
        physical.saturating_add(additional)
    }

    fn new(physical: u16, additional: u16, always_tagged: impl FnOnce() -> bool) -> Self {
        let effective = Self::count(physical, additional);
        Self {
            physical,
            effective,
            tagged: effective > 0 || always_tagged(),
        }
    }
}

impl Game {
    /// A cost needs the full number of physical tokens. An instruction
    /// that merely removes tags can still resolve as far as possible.
    pub(crate) fn can_pay_tags(&self, n: u16) -> bool {
        self.runner.tags >= n
    }

    pub(crate) fn pay_tags(
        &mut self,
        by: crate::Side,
        n: u16,
        purpose: Option<crate::TagPurpose>,
    ) -> crate::Result<()> {
        if !self.can_pay_tags(n) {
            return Err("Missing tag");
        }
        self.remove_tags_for(by, n, purpose)
    }

    pub(crate) fn basic_tag_removal(&self) -> Option<i16> {
        if !self.can_pay_tags(1) {
            return None;
        }
        let price = self.remove_tag_price();
        (crate::pay::remove_tag(self) >= price).then_some(price)
    }

    pub(crate) fn ice_hit_applies(&self, hit: Hit) -> bool {
        Tags::permits(hit.requires, || self.tag_status())
    }

    /// Virtual tags affect being tagged and card strength, but cannot be
    /// spent, removed, or recorded as a physical tag token.
    pub fn effective_tags(&self) -> u16 {
        Tags::count(self.runner.tags, self.additional_tags())
    }

    pub(crate) fn additional_tags(&self) -> u16 {
        let tags = self
            .hosted
            .iter()
            .filter(|p| p.faceup && p.host.is_some())
            .flat_map(|p| definition(p.id).into_iter().flat_map(|d| d.modifiers))
            .fold(0u16, |tags, modifier| match modifier {
                trace7_cards::Modifier::HostedTags(n) => tags.saturating_add((*n).into()),
                _ => tags,
            });
        let Some(r) = self.run.as_ref() else {
            return tags;
        };
        let Some(ice) = r.ice else { return tags };
        if r.phase.name() != "encounter-ice" {
            return tags;
        }
        let identity = &self.corp.identity;
        let extra = definition(identity.id)
            .into_iter()
            .flat_map(|d| d.modifiers)
            .find_map(|m| match *m {
                trace7_cards::Modifier::OutermostEncounterTags(n) => Some(n),
                _ => None,
            });
        if let Some(n) = extra
            && !self.suppressed(identity.uid)
            && self
                .servers
                .iter()
                .any(|s| s.ice.last().is_some_and(|p| p.uid == ice))
        {
            tags.saturating_add(n.into())
        } else {
            tags
        }
    }

    pub fn is_tagged(&self) -> bool {
        self.tag_status().tagged
    }

    pub(crate) fn tag_status(&self) -> Tags {
        Tags::new(self.runner.tags, self.additional_tags(), || {
            self.always_tagged()
        })
    }

    pub(crate) fn always_tagged(&self) -> bool {
        crate::runner::bonuses(self).any(|m| m == trace7_cards::Modifier::AlwaysTagged)
    }
}

impl Player {
    /// Cost per counter for the basic action. A projection without a quote
    /// (including an opposing seat) can only assume the standard price.
    pub fn basic_remove_tag_cost(&self) -> i64 {
        self.remove_tag_price.unwrap_or(i64::from(BASE_REMOVE_COST))
    }

    pub(crate) fn ice_hit_applies(
        &self,
        requires: Option<trace7_cards::ice::TagRequirement>,
        physical: i64,
    ) -> bool {
        Tags::permits(requires, || self.tags_with(physical))
    }

    pub(crate) fn tags_with(&self, physical: i64) -> Tags {
        let count = |n: i64| n.clamp(0, i64::from(u16::MAX)) as u16;
        Tags::new(count(physical), count(self.additional_tags), || {
            self.always_tagged
        })
    }

    pub fn effective_tags(&self) -> i64 {
        self.effective_tags_with(self.tags)
    }

    pub fn tagged(&self) -> bool {
        self.tagged_with(self.tags)
    }

    /// Project a change in counters without spending the Runner's additional tags.
    pub fn effective_tags_with(&self, physical: i64) -> i64 {
        self.tags_with(physical).effective.into()
    }

    pub fn tagged_with(&self, physical: i64) -> bool {
        self.tags_with(physical).tagged
    }
}
