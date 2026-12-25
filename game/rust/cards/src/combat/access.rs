//! Printed effects of accessing, scoring or stealing a card. Pricing a
//! hypothetical breach uses the same terms without invoking card callbacks.
use super::{Impact, TagOffer};
use crate::behavior::{
    Actions, Branch, Choice, Context, Count, Damage, DamageBonus, DamageFormula, Decision, Label,
    Price, Prompt, Result,
};
use crate::orders::{Budget, Orders, order};
use crate::{Body, Definition, Effect, Event, Trigger, TriggerCallback};
use trace7_catalog::Side;

#[derive(Clone, Copy, Debug)]
pub struct ScaledDamage {
    kind: Damage,
    base: u16,
    scale: Scale,
}

#[derive(Clone, Copy, Debug)]
enum Scale {
    Advancement(u16),
    AdvancementBonus,
    ScoredCopies(Side),
}

impl ScaledDamage {
    pub(crate) const fn advanced(kind: Damage, base: u16, each: u16) -> Self {
        Self {
            kind,
            base,
            scale: Scale::Advancement(each),
        }
    }

    pub(crate) const fn bonus(kind: Damage, base: u16) -> Self {
        Self {
            kind,
            base,
            scale: Scale::AdvancementBonus,
        }
    }

    pub(crate) const fn copies(kind: Damage, base: u16, side: Side) -> Self {
        Self {
            kind,
            base,
            scale: Scale::ScoredCopies(side),
        }
    }

    fn bonus_for(self, count: usize) -> usize {
        match self.scale {
            Scale::Advancement(each) => count * usize::from(each),
            Scale::AdvancementBonus | Scale::ScoredCopies(_) => count,
        }
    }

    fn total(self, count: usize) -> usize {
        usize::from(self.base) + self.bonus_for(count)
    }

    pub fn apply(self, g: &mut dyn Actions) -> Result {
        let count = match self.scale {
            Scale::AdvancementBonus => {
                return g.damage_with_bonus(
                    DamageFormula {
                        base: self.base.into(),
                        bonus: self.bonus_for(g.context().advancement),
                        reason: DamageBonus::Advancement,
                    },
                    self.kind,
                );
            }
            Scale::Advancement(_) => g.context().advancement,
            Scale::ScoredCopies(side) => g.count(Count::ScoredCopies(side)).max(0) as usize,
        };
        g.damage(self.total(count), self.kind)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RezzedDamage {
    pub credits: i16,
    pub amount: u16,
    pub kind: Damage,
}

impl RezzedDamage {
    pub fn available(self, rezzed: bool, bank: i16) -> bool {
        rezzed && bank >= self.credits
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Access {
    Damage {
        credits: i16,
        hit: ScaledDamage,
    },
    Rezzed {
        hit: RezzedDamage,
        offer: Option<fn(RezzedDamage) -> Choice>,
    },
    Tags(TagOffer),
    PreventForClicks {
        credits: i16,
        offer: fn(&Context, i16) -> Choice,
    },
    Paid {
        credits: i16,
        steps: &'static [Effect],
    },
    TagOrDamage {
        damage: u16,
        choose: fn(u16) -> Choice,
    },
}

impl Access {
    pub(crate) const fn on(self, on: Event) -> Trigger {
        Trigger {
            on,
            body: Body::Callback(TriggerCallback::Access(self)),
        }
    }

    /// One payment queues both effects. Avoiding the tag does not
    /// cancel the hit, and preventing the hit does not undo the tag.
    fn tagged_hit(self) -> Option<(TagOffer, ScaledDamage)> {
        let Self::Paid {
            credits,
            steps: [Effect::Tag(tags), Effect::Damage(kind, amount)],
        } = self
        else {
            return None;
        };
        let tags = u8::try_from(*tags).ok()?;
        Some((
            TagOffer { credits, tags },
            ScaledDamage::advanced(*kind, *amount, 0),
        ))
    }

    pub(crate) fn decision(self, ctx: &Context) -> Decision {
        let (credits, yes) = match self {
            Self::Damage { credits: 0, hit } => return Decision::ScaledDamage(hit),
            Self::Damage { credits, hit } => (
                credits,
                Branch::impact(
                    Label::Optional,
                    Impact::Damage(hit.kind, hit.total(ctx.advancement)),
                ),
            ),
            Self::Paid { credits, steps } => (credits, Branch::steps(Label::Optional, steps)),
            Self::Tags(tags) => (
                tags.credits,
                Branch::impact(Label::Optional, Impact::Tags(tags.tags.into())),
            ),
            Self::PreventForClicks { credits, offer } => {
                let mut choice = offer(ctx, credits);
                choice.yes = choice.yes.paying(Price::credits(credits));
                return Decision::Choose(choice);
            }
            Self::Rezzed { hit, offer } => {
                if !hit.available(ctx.rezzed, ctx.stats.corp_credits) {
                    return Decision::Done;
                }
                return match offer {
                    Some(choice) => Decision::Choose(choice(hit)),
                    None => Decision::Impact(Impact::Damage(hit.kind, hit.amount.into())),
                };
            }
            Self::TagOrDamage { damage, choose } => return Decision::Choose(choose(damage)),
        };
        Decision::Choose(Choice {
            side: Side::Corp,
            prompt: Prompt::PayToTrigger,
            yes: yes.paying(Price::credits(credits)),
            no: Branch::new(Label::Optional, |_| Ok(())),
        })
    }
}

/// The source of this access, independently of the attacked server.
/// Set-aside cards retain their original central.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessSite {
    Installed,
    Archives,
    Rd,
    Other,
}

impl AccessSite {
    pub fn pile(server: &str) -> Self {
        match server {
            "rd" => Self::Rd,
            "archives" => Self::Archives,
            _ => Self::Other,
        }
    }

    pub fn events(self) -> &'static [Event] {
        use Event::*;
        match self {
            Self::Installed => &[Accessed, AccessedOutsideArchives, AccessedInstalled],
            Self::Archives => &[Accessed, AccessedUninstalled],
            Self::Rd => &[
                Accessed,
                AccessedOutsideArchives,
                AccessedFromRd,
                AccessedUninstalled,
            ],
            Self::Other => &[Accessed, AccessedOutsideArchives, AccessedUninstalled],
        }
    }
}

/// Damage before prevention. No source is treated as installed just
/// because its public advancement count is zero.
#[derive(Clone, Copy, Debug)]
pub struct Ambush {
    pub cost: i16,
    hit: ScaledDamage,
}

impl Ambush {
    pub fn kind(self) -> Damage {
        self.hit.kind
    }

    pub fn grows(self) -> bool {
        self.hit.bonus_for(1) > 0
    }

    pub fn amount(self, advancement: i64) -> i64 {
        self.hit.total(advancement.max(0) as usize) as i64
    }

    pub fn affordable_damage(self, bank: i64, advancement: i64) -> Option<i64> {
        (i64::from(self.cost) <= bank).then(|| self.amount(advancement))
    }
}

impl Definition {
    /// Charged per installation before revealing a card in a remote root.
    /// The identity must be active, regardless of which server was run.
    pub fn remote_access_fee(&self) -> i16 {
        self.modifiers
            .iter()
            .filter_map(|m| match m {
                crate::Modifier::RemoteAccessCost(n) => Some(*n),
                _ => None,
            })
            .sum()
    }

    pub fn ambush(&self, site: AccessSite) -> Option<Ambush> {
        self.triggers
            .iter()
            .filter(|t| site.events().contains(&t.on))
            .find_map(|t| {
                let (cost, hit) = match t.body {
                    Body::Instruction(Effect::Damage(kind, amount), _) => {
                        (0, ScaledDamage::advanced(kind, amount, 0))
                    }
                    Body::Callback(TriggerCallback::Access(Access::Damage { credits, hit })) => {
                        (credits, hit)
                    }
                    Body::Callback(TriggerCallback::Access(Access::Paid {
                        credits,
                        steps: [Effect::TagThenNet { net, .. }],
                    })) => (
                        credits,
                        ScaledDamage::advanced(Damage::Net, (*net).into(), 0),
                    ),
                    Body::Callback(TriggerCallback::Access(access)) => {
                        let (tag, hit) = access.tagged_hit()?;
                        (tag.credits, hit)
                    }
                    _ => return None,
                };
                Some(Ambush { cost, hit })
            })
    }

    /// Maximum printed damage when the Corp accepts an affordable ambush.
    /// A rezzed upgrade has its own payment and is reserved separately.
    pub fn access_damage(&self, site: AccessSite, bank: i64, advancement: i64) -> i64 {
        self.ambush(site)
            .and_then(|hit| hit.affordable_damage(bank, advancement))
            .unwrap_or(0)
    }

    pub fn rezzed_damage(&self) -> Option<RezzedDamage> {
        self.triggers.iter().find_map(|t| match t.body {
            Body::Callback(TriggerCallback::Access(Access::Rezzed { hit, .. })) => Some(hit),
            _ => None,
        })
    }

    pub fn access_damage_price(&self) -> Option<i16> {
        self.triggers.iter().find_map(|t| match t.body {
            Body::Callback(TriggerCallback::Access(Access::PreventForClicks {
                credits, ..
            })) => Some(credits),
            Body::Callback(TriggerCallback::Access(Access::Rezzed { hit, .. })) => {
                Some(hit.credits)
            }
            Body::Callback(TriggerCallback::Access(access)) => {
                access.tagged_hit().map(|(tag, _)| tag.credits)
            }
            _ => None,
        })
    }

    pub fn access_tags(&self) -> Option<TagOffer> {
        self.triggers.iter().find_map(|t| match t.body {
            Body::Callback(TriggerCallback::Access(Access::Tags(offer))) => Some(offer),
            Body::Callback(TriggerCallback::Access(access)) => {
                access.tagged_hit().map(|(tag, _)| tag)
            }
            _ => None,
        })
    }

    /// Mandatory printed damage only. A choice to take a tag instead is
    /// valued separately from damage the Runner cannot decline.
    pub fn stolen_damage(&self, corp_copies: usize) -> usize {
        self.triggers
            .iter()
            .filter(|t| t.on == Event::Stolen)
            .map(|t| match t.body {
                Body::Instruction(Effect::Damage(_, n), _) => usize::from(n),
                Body::Callback(TriggerCallback::Access(Access::Damage { credits: 0, hit })) => {
                    hit.total(corp_copies)
                }
                _ => 0,
            })
            .sum()
    }

    pub fn tag_or_damage_on_steal(&self) -> Option<u16> {
        self.triggers
            .iter()
            .filter(|t| t.on == Event::Stolen)
            .find_map(|t| match t.body {
                Body::Callback(TriggerCallback::Access(Access::TagOrDamage { damage, .. })) => {
                    Some(damage)
                }
                _ => None,
            })
    }

    pub fn first_agenda_damage(&self, power: i16) -> Option<u16> {
        self.first_agenda_hit(power).map(|(_, n)| n)
    }

    pub fn first_agenda_hit(&self, power: i16) -> Option<(Damage, u16)> {
        let amount = self.amount?;
        if !self.triggers.iter().any(|t| {
            t.on == Event::FirstAgenda && t.effect(None) == Some(order(Orders::ChooseAmount))
        }) {
            return None;
        }
        let budget = Budget {
            power,
            ..Default::default()
        };
        let quote = amount.quote_for(budget, (amount.limit)(budget))?;
        quote.then.iter().find_map(|e| match e {
            Effect::Damage(kind, n) => Some((*kind, *n)),
            _ => None,
        })
    }
}
