//! E1422. Passive stats have different sources and lifetimes. Only active
//! installs, live identities and Corp-scored agendas can contribute here.
use super::{Effect, Rules, extra};
use crate::catalog::{Card, Kind, Side};
use crate::deal::CardId;
use crate::game::Game;
use serde::Deserialize;

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Modifiers {
    pub mu: u8,
    pub link: i16,
    pub hand_size: Hand,
    opposing_hand_size: i16,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(untagged)]
pub(crate) enum Hand {
    Fixed(i16),
    Dynamic(Condition),
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Condition {
    Hq,
    Tagged,
}

impl Default for Hand {
    fn default() -> Self {
        Self::Fixed(0)
    }
}

impl Hand {
    fn bonus(self, credits: i16, tags: u8) -> i16 {
        match self {
            Self::Fixed(n) => n,
            Self::Dynamic(Condition::Hq) => credits - 5,
            Self::Dynamic(Condition::Tagged) => 3 * i16::from(tags > 0),
        }
    }
}

impl Modifiers {
    pub(super) fn permits(self, c: &Card) -> bool {
        use Hand::*;
        use Kind::*;
        c.printed.rows == 0
            && match (c.side, c.kind) {
                (Side::Runner, Hardware | Resource | Identity) => {
                    matches!(self.hand_size, Fixed(0..=3))
                        && self.opposing_hand_size == 0
                        && self.mu <= 2
                        && (0..=1).contains(&self.link)
                        && (c.kind != Identity
                            || (matches!(self.hand_size, Fixed(0)) && self.link == 0))
                        && (c.kind != Resource || self.mu == 0)
                }
                (Side::Corp, Agenda | Asset | Identity) => {
                    self.mu == 0
                        && self.link == 0
                        && match self.hand_size {
                            Fixed(_) => true,
                            Dynamic(Condition::Hq) => c.kind == Identity,
                            Dynamic(Condition::Tagged) => c.kind == Agenda,
                        }
                }
                _ => false,
            }
    }

    pub(crate) fn rig_hand(self) -> usize {
        match self.hand_size {
            Hand::Fixed(n) => n as usize,
            _ => unreachable!("Only fixed positive bonuses allowed in rig"),
        }
    }
}

// Translate the earlier, independently pinned E1190 effects here as well.
pub(crate) fn modifiers(id: CardId) -> Option<Modifiers> {
    use Effect::*;
    let mut m = Modifiers::default();
    match extra(id)?.rules {
        Rules::Capacity { modifiers } => return Some(modifiers),
        Rules::Reboot { effect } => match effect {
            Link1 => m.link = 1,
            Mu1 => m.mu = 1,
            Mu2 => m.mu = 2,
            Mu1Link1 => {
                m.mu = 1;
                m.link = 1;
            }
            HandSize2 => m.hand_size = Hand::Fixed(2),
            _ => return None,
        },
        _ => return None,
    }
    Some(m)
}

pub(crate) fn hand_delta(g: &Game, side: Side) -> i16 {
    let from = |id| {
        modifiers(id).map_or(0, |m| {
            if side.is_corp() {
                m.hand_size.bonus(g.credits[0], g.tags)
            } else {
                m.opposing_hand_size
            }
        })
    };
    let identity = if crate::identity::corp(g).is_empty() {
        0
    } else {
        from(g.identities[0])
    };
    let agendas = g.scored[0].iter().map(|&id| from(id)).sum::<i16>();
    let roots = crate::servers::roots::sources(g)
        .map(|(_, p)| from(p.id))
        .sum::<i16>();
    identity + agendas + roots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conditional_hand_limits_follow_credit_and_tag_changes() {
        let sweep = Hand::Dynamic(Condition::Hq);
        let tagged = Hand::Dynamic(Condition::Tagged);
        for (credits, tags, gain) in [(0, 0, 0), (4, 1, 3), (8, 3, 3), (1, 0, 0)] {
            assert_eq!(5 + sweep.bonus(credits, tags), credits);
            assert_eq!(tagged.bonus(credits, tags), gain);
        }
    }
}
