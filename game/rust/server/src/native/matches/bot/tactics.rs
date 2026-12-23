//! Short Corp lines from visible cards. Forecast resources through a second
//! operation and then re-evaluate its actual offer after the first resolves.
use super::*;
use trace7_live::manual::cards::{Condition, Event, effects};

#[derive(Default, Clone, Copy)]
pub(super) struct Strike {
    pub damage: i64,
    pub tags: i64,
}
impl Strike {
    pub(super) fn matters(self) -> bool {
        self.damage > 0 || self.tags > 0
    }
}

impl Seat<'_> {
    pub(super) fn strike(&self, card: &Value, d: &Definition, tags: i64) -> Strike {
        let mut hit = Strike::default();
        let Some(id) = print(card) else {
            return hit;
        };
        for effect in d.play.iter().copied().chain(effects(id, Event::Played)) {
            match effect {
                Effect::Damage(_, n) | Effect::UnpreventableDamage(_, n) => {
                    hit.damage += i64::from(n)
                }
                Effect::Tag(n) => hit.tags += i64::from(n),
                Effect::RemoveTags(n) => hit.tags -= i64::from(n),
                _ => (),
            }
        }
        for hint in d.ai {
            match *hint {
                Hint::TaggedDamage { damage, spend } if tags > 0 && tags >= i64::from(spend) => {
                    hit.damage += i64::from(damage);
                    hit.tags -= i64::from(spend);
                }
                Hint::TagUnlessPay(n) if i64::from(n) > number(&self.view["runner"]["credits"]) => {
                    hit.tags += 1
                }
                Hint::DamagePerTag { cap, .. } => hit.damage += tags.min(i64::from(cap)),
                // The enabled operation has a public warning at zero. Treat
                // any positive value as one until the seat knows the total.
                Hint::DamagePerPointScored
                    if card["kind"] == "play" && card.get("playWarning").is_none() =>
                {
                    hit.damage += 1
                }
                _ => (),
            }
        }
        hit
    }

    pub(super) fn lethal_score(&self, p: &Value) -> bool {
        let runner = &self.view["runner"];
        let grip = cards(&runner["hand"]).len();
        rules(p).is_some_and(|d| {
            d.ai.iter().any(|h| {
                matches!(h,
            Hint::ScoreDamageIfTagged(n) if number(&runner["tags"])>0 && usize::from(*n)>grip)
            })
        })
    }

    pub(super) fn damage_follow_up(&self, first: &Value, grip: i64, hit: Strike) -> bool {
        let tags = number(&self.view["runner"]["tags"]) + hit.tags;
        let funds = self.credits - cost(first);
        let time = self.clicks - first["clickCost"].as_i64().unwrap_or(1);
        if time <= 0 {
            return false;
        }
        self.hand.iter().any(|p| {
            let Some(card) = printed(p) else {
                return false;
            };
            if p["uid"] == first["card"]
                || card.kind != Kind::Operation
                || i64::from(card.cost.unwrap_or_default()) > funds
            {
                return false;
            }
            let clicks = if card.has_subtype("double") {
                2
            } else if card.has_subtype("triple") {
                3
            } else {
                1
            };
            if time < clicks {
                return false;
            }
            let Some(def) = rules(p) else {
                return false;
            };
            let ready = def.requires.iter().all(|condition| match condition {
                Condition::RunnerTagged => tags > 0,
                Condition::MinimumTags(n, _) => tags >= i64::from(*n),
                _ => false,
            });
            ready && self.strike(p, def, tags).damage > grip - hit.damage
        })
    }
}
