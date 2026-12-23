//! Classify the Corp's registered deck, never just the visible opening hand.
use super::*;
use trace7_rules::{
    cards::ice::{Row, RowLabel},
    observation::row::consequence,
};

#[derive(Clone, Copy, Default)]
pub(in crate::corp) struct IceProfile {
    pub(super) spare_ice: bool,
    pub(super) scarce_ice: bool,
    pub(super) attrition: bool,
    pub(super) fortress: bool,
    pub(in crate::corp) swarm: bool,
    pub(in crate::corp) lethal: bool,
}

fn stops_run(id: PrintId) -> bool {
    definition(id).and_then(|d| d.ice).is_some_and(|ice| {
        ice.subs.iter().enumerate().any(|(slot, &instruction)| {
            let row = Row {
                instruction,
                label: RowLabel::Printed(slot),
            };
            consequence(id, row).is_some_and(|effect| effect.end.is_some())
        })
    })
}

fn sustained(d: &Definition) -> bool {
    d.triggers.iter().any(|t| t.on == Event::TurnStarted)
        || (d.ai.iter().any(|h| matches!(h, Hint::DeferredIncome))
            && d.ai.iter().any(|h| {
                matches!(
                    h,
                    Hint::EconomyAction {
                        payout: Payout::FromCounters(_),
                        ..
                    }
                )
            }))
}

fn threatens_damage(d: &Definition) -> bool {
    d.timing.damage_threat.is_some()
        || d.timing.threatens_start.is_some()
        || d.ai.iter().any(|h| {
            matches!(
                h,
                Hint::AccessDamage { .. }
                    | Hint::FirstAgendaDamage { .. }
                    | Hint::RezzedAccessDamage { .. }
                    | Hint::TaggedDamage { .. }
                    | Hint::DamagePerTag { .. }
            )
        })
        || d.play.iter().any(|e| matches!(e, Effect::Damage(..)))
}

impl IceProfile {
    pub(in crate::corp) fn classify(list: &List) -> Self {
        let (mut size, mut ice, mut strong, mut barriers, mut engines) = (0, 0, 0, 0, 0);
        let (mut assets, mut damage) = (0, 0);
        for (&print, &qty) in list {
            let card = print.card();
            if !card.side.is_corp() {
                continue;
            }
            let n = u64::from(qty);
            size += n;
            if matches!(card.kind, Kind::Asset | Kind::Operation)
                && definition(print).is_some_and(threatens_damage)
            {
                damage += n;
            }
            match card.kind {
                Kind::Ice => {
                    ice += n;
                    if card.strength.is_some_and(|s| s >= 5) {
                        strong += n;
                    }
                    if card.has_subtype("barrier") && stops_run(print) {
                        barriers += n;
                    }
                }
                Kind::Asset => {
                    assets += n;
                    if definition(print).is_some_and(sustained) {
                        engines += n;
                    }
                }
                _ => {}
            }
        }
        let spare_ice = size != 0 && ice * 10 >= size * 3;
        let fortress =
            spare_ice && ice * 25 >= size * 8 && strong * 5 >= ice * 2 && barriers * 4 >= ice;
        let attrition = !fortress && spare_ice && engines * 25 < size * 2;
        Self {
            spare_ice,
            scarce_ice: ice * 100 < size * 23 && assets * 100 >= size * 28,
            attrition,
            fortress,
            swarm: size != 0 && assets * 100 >= size * 28 && assets >= ice,
            // At least 6.5% of the deck threatens damage outside an encounter.
            lethal: size != 0 && damage * 200 >= size * 13,
        }
    }
}

impl Seat<'_> {
    pub(in crate::corp) fn fortress(&self) -> bool {
        self.level == ARCHITECT && self.ice_profile().fortress
    }

    pub(in crate::corp) fn ice_profile(&self) -> IceProfile {
        *self
            .estimates
            .ice_profile
            .get_or_init(|| self.own.map(IceProfile::classify).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corp::tests::office::{Office, pool};

    #[test]
    fn count_physical_copies_for_sustained_income_and_stopping_barriers() {
        let classify = |campaigns| {
            IceProfile::classify(&pool(&[
                ("enigma", 15),
                ("regolith_mining_license", 2),
                ("pad_campaign", campaigns),
                ("melange_mining_corp", 3),
                ("hedge_fund", 30 - campaigns),
            ]))
        };
        assert!(classify(1).attrition);
        let sustained = classify(2);
        assert!(sustained.spare_ice && !sustained.attrition);
        let protected = IceProfile::classify(&pool(&[
            ("hadrians_wall", 4),
            ("enigma", 6),
            ("hedge_fund", 20),
        ]));
        assert!(protected.fortress && !protected.attrition);
        assert!(!IceProfile::classify(&List::new()).spare_ice);
    }

    #[test]
    fn attrition_favors_a_central_tax_over_an_empty_scoring_remote() {
        let mut table = Office::standard();
        table.game.corp.credits = 5;
        table.game.runner.credits = 5;
        table.add("priority_requisition");
        table.add("enigma");
        for _ in 0..4 {
            table.add("anonymous_tip");
        }
        let scores = |campaigns| {
            let own = pool(&[
                ("priority_requisition", 3),
                ("enigma", 15),
                ("pad_campaign", campaigns),
                ("anonymous_tip", 32 - campaigns),
            ]);
            let view = table.observe();
            let seat = Seat::new(
                &view,
                &table.memory,
                Context {
                    own: Some(&own),
                    ..table.context()
                },
            );
            let prices = seat.development_scores();
            ["rd", "new"].map(|server| {
                let i = view
                    .offers
                    .iter()
                    .position(|a| {
                        a.id == trace7_rules::id("enigma").ok()
                            && a.server.as_deref() == Some(server)
                    })
                    .unwrap();
                prices[i]
            })
        };
        let [central, vacant] = scores(3);
        assert!(central > vacant, "{central} vs {vacant}");
        let [central, vacant] = scores(4);
        assert!(central < vacant, "{central} vs {vacant}");
    }
}
