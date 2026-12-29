//! Public inputs to printed damage and tag instructions. A forecast resolves
//! just these quantities. It cannot probe another callback or mutate a game.
use crate::ability::Text::Number;
use crate::behavior::{
    Actions, Branch, Choice, Confirmation, Context, Damage, Decision, Price, Prompt, Result,
};
use crate::{Body, Definition, Effect, Event, Trigger};
use trace7_catalog::Side;

mod access;
pub(crate) use access::Access;
pub use access::{AccessSite, Ambush, RezzedDamage, ScaledDamage};

#[derive(Clone, Copy, Debug, Default)]
pub struct Facts {
    pub tagged: bool,
    pub effective_tags: u16,
    pub scored: i16,
    pub stolen: i16,
}

impl From<&Context> for Facts {
    fn from(ctx: &Context) -> Self {
        let s = ctx.stats;
        Self {
            tagged: s.tagged,
            effective_tags: s.effective_tags,
            scored: s.scored_this_turn,
            stolen: s.stolen_last_turn,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Amount {
    Fixed(u16),
    PerTag { each: u16, cap: Option<u16> },
    ScoredPoints,
    StolenPoints,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit(pub Damage, pub Amount);

impl Hit {
    pub(crate) fn amount(self, facts: Facts) -> usize {
        match self.1 {
            Amount::Fixed(n) => n.into(),
            Amount::PerTag { each, cap } => (usize::from(facts.effective_tags) * usize::from(each))
                .min(cap.map_or(usize::MAX, usize::from)),
            Amount::ScoredPoints => facts.scored.max(0) as usize,
            Amount::StolenPoints => facts.stolen.max(0) as usize,
        }
    }

    fn resolve(self, facts: Facts) -> Impact {
        Impact::Damage(self.0, self.amount(facts))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Impact {
    Damage(Damage, usize),
    Tags(u16),
    /// The source is added to a score area without scoring or stealing it.
    AddToScore(Side, i16),
    /// Mark this score so that the printed turn-end instruction can fire.
    ScoreTurnTags(u16),
}

impl Impact {
    pub fn apply(self, actions: &mut dyn Actions) -> Result {
        match self {
            Self::Damage(kind, n) => actions.damage(n, kind),
            Self::Tags(n) => actions.tag(n),
            Self::AddToScore(side, points) => actions.add_to_score(side, points),
            Self::ScoreTurnTags(n) => {
                actions.mark_scored_this_turn(true)?;
                actions.tag(n)
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Mode {
    pub id: &'static str,
    pub amount: usize,
    kind: Damage,
}

impl Mode {
    pub(crate) fn branch(self, label: crate::ability::Text) -> Branch {
        Branch::impact(
            crate::behavior::BranchChoice::Mode {
                id: self.id,
                label,
                terms: None,
            },
            Impact::Damage(self.kind, self.amount),
        )
    }
}

/// Fixed damage which the Runner may prevent for a single payment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DamageOffer {
    pub kind: Damage,
    pub amount: u8,
    pub credits: i16,
}

#[derive(Clone, Copy, Debug)]
pub struct TagOffer {
    pub credits: i16,
    pub tags: u8,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Instruction {
    Deal(Hit),
    UnprotectedRoot(Damage, u16),
    AddToScore(Side, i16),
    IfTagged {
        hit: Hit,
        otherwise: u16,
    },
    TagUnlessPaid(TagOffer),
    DamageMode {
        id: &'static str,
        hit: Hit,
        alternate: &'static [Effect],
        offer: fn(&Context, Mode, &'static [Effect]) -> Decision,
    },
    TagsAtLeast(u16),
    ScoreTurnTags(u8),
}

impl Instruction {
    pub(crate) const fn on(self, on: Event) -> Trigger {
        Trigger {
            on,
            body: Body::Callback(crate::TriggerCallback::Combat(self)),
        }
    }

    fn impact(self, facts: Facts) -> Impact {
        match self {
            Self::Deal(hit) | Self::DamageMode { hit, .. } => hit.resolve(facts),
            Self::UnprotectedRoot(kind, n) => Impact::Damage(kind, n.into()),
            Self::AddToScore(side, points) => Impact::AddToScore(side, points),
            Self::IfTagged { hit, otherwise } => {
                if facts.tagged {
                    hit.resolve(facts)
                } else {
                    Impact::Tags(otherwise)
                }
            }
            Self::TagUnlessPaid(terms) => Impact::Tags(terms.tags.into()),
            Self::TagsAtLeast(min) => Impact::Tags(facts.effective_tags.max(min)),
            Self::ScoreTurnTags(n) => Impact::ScoreTurnTags(n.into()),
        }
    }

    pub(crate) fn decision(self, ctx: &Context) -> Decision {
        match self {
            Self::UnprotectedRoot(..) if !ctx.unprotected_root => Decision::Apply(|_| Ok(())),
            Self::DamageMode {
                id,
                hit,
                offer,
                alternate,
            } => offer(
                ctx,
                Mode {
                    id,
                    amount: hit.amount(ctx.into()),
                    kind: hit.0,
                },
                alternate,
            ),
            Self::TagUnlessPaid(terms) => Decision::Choose(Choice {
                side: Side::Runner,
                prompt: Prompt::Message(Number("Avoid {0} tag?", terms.tags.into())),
                yes: Branch::impact(
                    crate::behavior::BranchChoice::TakeTags(terms.tags),
                    self.impact(ctx.into()),
                ),
                no: Branch::new(
                    crate::behavior::BranchChoice::Pay { show_effect: true },
                    |_| Ok(()),
                )
                .paying(Price::credits(terms.credits)),
            }),
            _ => Decision::Impact(self.impact(ctx.into())),
        }
    }
}

impl crate::TurnQuestion {
    /// Freeze the advancement total before trashing the installed source.
    pub(crate) fn trash_damage(self, advancement: u16) -> Option<Effect> {
        match self {
            Self::TrashForNetDamage(n) => Some(Effect::Damage(Damage::Net, n.into())),
            Self::TrashForMeatPerAdvancement => Some(Effect::Damage(Damage::Meat, advancement)),
            _ => None,
        }
    }
}

impl Definition {
    /// Qualify potential follow-ups by their printed instructions alone.
    /// No hypothetical tags, agenda scores or successful bids are needed.
    pub fn attack_effects(&self) -> impl Iterator<Item = Effect> + '_ {
        self.play
            .iter()
            .copied()
            .chain(
                self.triggers
                    .iter()
                    .filter(|t| t.on == Event::Played)
                    .filter_map(|t| t.effect(None)),
            )
            .chain(
                self.trace
                    .into_iter()
                    .flat_map(|t| t.success.iter().copied()),
            )
    }

    pub fn has_attack(&self) -> bool {
        self.attack_effects()
            .any(|e| self.impact(e, Facts::default()).is_some())
    }

    pub fn can_damage(&self) -> bool {
        self.attack_effects()
            .any(|e| matches!(self.impact(e, Facts::default()), Some(Impact::Damage(..))))
    }

    fn combat(&self, event: Event) -> Option<Instruction> {
        self.triggers.iter().find_map(|t| match t.body {
            Body::Callback(crate::TriggerCallback::Combat(instruction)) if t.on == event => {
                Some(instruction)
            }
            _ => None,
        })
    }

    /// Evaluate one printed instruction. A damage mode assumes the Corp
    /// chooses that mode. A tag offer assumes the Runner declines to pay.
    /// The caller decides which optional consequences to plan around.
    pub fn impact(&self, effect: Effect, facts: Facts) -> Option<Impact> {
        Some(match effect {
            Effect::Resolve(event) => self.combat(event)?.impact(facts),
            Effect::Damage(kind, n) | Effect::UnpreventableDamage(kind, n) => {
                Impact::Damage(kind, n.into())
            }
            Effect::Tag(n) => Impact::Tags(n),
            Effect::UnpreventableTag(n) => Impact::Tags(n.into()),
            _ => return None,
        })
    }

    pub fn points_on_agenda_access(&self) -> Option<i16> {
        self.score_on(Event::AgendaAccessed, Side::Corp)
    }

    pub fn score_on(&self, event: Event, side: Side) -> Option<i16> {
        match self.combat(event)? {
            Instruction::AddToScore(who, points) if side == who => Some(points),
            _ => None,
        }
    }

    /// Only the public, printed opening question is considered. No private
    /// trigger availability or controller timing is exposed to forecasts.
    pub fn start_hit(&self, advancement: i64) -> Option<(Damage, u16)> {
        let count = u16::try_from(advancement).ok()?;
        self.triggers.iter().find_map(|t| {
            if t.on != Event::TurnStarted {
                return None;
            }
            let Effect::Damage(kind, n) = t.preview_key()?.trash_damage(count)? else {
                return None;
            };
            Some((kind, n))
        })
    }

    pub fn root_start_hit(&self, advancement: i64, unprotected: bool) -> Option<(Damage, u16)> {
        match self.combat(Event::TurnStarted) {
            Some(Instruction::UnprotectedRoot(kind, n)) => unprotected.then_some((kind, n)),
            _ => self.start_hit(advancement),
        }
    }

    pub fn root_start_damage(&self, advancement: i64, unprotected: bool) -> Option<i64> {
        self.root_start_hit(advancement, unprotected)
            .map(|(_, n)| i64::from(n))
    }

    pub fn start_damage(&self, advancement: i64) -> Option<i64> {
        self.start_hit(advancement).map(|(_, n)| i64::from(n))
    }

    pub fn play_tag_offer(&self) -> Option<TagOffer> {
        match self.combat(Event::Played)? {
            Instruction::TagUnlessPaid(n) => Some(n),
            _ => None,
        }
    }

    /// Modal draws are never guaranteed income. Evaluate the exact instruction
    /// list offered instead of damage using the same visible tag count.
    pub fn optional_draw(&self, tags: u16) -> Option<(crate::economy::Economy, bool)> {
        let Instruction::DamageMode { hit, alternate, .. } = self.combat(Event::Played)? else {
            return None;
        };
        let draw = crate::economy::Economy::instructions(alternate);
        let amount = hit.amount(Facts {
            effective_tags: tags,
            ..Facts::default()
        });
        (draw.draw > 0).then_some((draw, amount > 0))
    }

    pub fn damage_mode(&self) -> Option<&'static str> {
        match self.combat(Event::Played)? {
            Instruction::DamageMode { id, .. } => Some(id),
            _ => None,
        }
    }

    pub fn score_turn_tags(&self) -> Option<u8> {
        match self.combat(Event::Scored)? {
            Instruction::ScoreTurnTags(n) => Some(n),
            _ => None,
        }
    }

    pub fn tagged_score(&self) -> bool {
        matches!(
            self.combat(Event::Scored),
            Some(Instruction::IfTagged { .. })
        )
    }

    pub fn tag_cost_damage(&self) -> Option<usize> {
        if self.additional_tag_cost() == 0 {
            return None;
        }
        match self.combat(Event::Played)? {
            Instruction::Deal(Hit(_, Amount::Fixed(n))) => Some(n.into()),
            _ => None,
        }
    }

    pub fn tag_scaled_damage(&self) -> bool {
        self.tag_cost_damage().is_some()
            || matches!(
                self.combat(Event::Played),
                Some(
                    Instruction::Deal(Hit(_, Amount::PerTag { .. }))
                        | Instruction::DamageMode {
                            hit: Hit(_, Amount::PerTag { .. }),
                            ..
                        }
                )
            )
    }
}

/// Only agenda abilities in the Corp's score area can increase a meat hit.
/// Printed bonus quantities are common to the game and a seat's projection.
pub fn damage_bonus(kind: Damage, scored: impl Iterator<Item = trace7_catalog::PrintId>) -> usize {
    if kind != Damage::Meat {
        return 0;
    }
    scored
        .filter(|id| id.card().kind == trace7_catalog::Kind::Agenda)
        .filter_map(crate::definition)
        .flat_map(|d| d.modifiers)
        .filter_map(|m| match m {
            crate::Modifier::MeatDamageBonus(n) => Some(usize::from(*n)),
            _ => None,
        })
        .sum()
}

/// Operations whose tag payoff depends on the installed board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagPayoff {
    ResourcesOrPublicity,
    RezIcePerTag,
}

impl TagPayoff {
    pub(crate) const fn played(self) -> Trigger {
        Trigger::bound(Event::Played, crate::TriggerCallback::TagPayoff(self))
    }

    pub(crate) fn decision(self, ctx: &Context) -> Decision {
        match self {
            Self::ResourcesOrPublicity => {
                use crate::ability::Text::Key;
                let trash = |g: &mut dyn Actions| g.trash_resource_subtypes(&[]);
                if ctx.stats.bad_pub == 0 {
                    return Decision::Apply(trash);
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Remove 1 bad publicity?")),
                    yes: Branch::new(Confirmation::Optional, |g| {
                        g.queue(&[Effect::RemoveBadPublicity(1)])
                    }),
                    no: Branch::new(Confirmation::Optional, trash),
                })
            }
            Self::RezIcePerTag => Decision::Apply(|g| {
                let count = g.context().stats.effective_tags;
                if count == 0 {
                    return Ok(());
                }
                g.queue(&[Effect::RequireRezIce(count)])
            }),
        }
    }
}

impl Definition {
    pub fn tag_payoff(&self) -> Option<TagPayoff> {
        match self.binding(Event::Played)? {
            crate::TriggerCallback::TagPayoff(payoff) => Some(payoff),
            _ => None,
        }
    }
}
