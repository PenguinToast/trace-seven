use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "stoneship_chart_room",
    &Definition {
        abilities: &[
            action(Cost::TrashAndPay(0), &[Effect::Draw(2)], |_| Offer {
                cue: Some("draw"),
                ..Offer::new(Number("Draw {0} cards", 2))
            })
            .mode("draw", 0),
            action(
                Cost::TrashAndPay(0),
                &[Effect::Runner(RunnerEffect::Charge { optional: false })],
                |_| Offer {
                    cue: Some("charge"),
                    badge: Badge::Verb(Key("Charge")),
                    ..Offer::new(Key("Charge an installed card"))
                },
            )
            .requires(Requirement::CanCharge)
            .mode("charge", 1),
        ],
        ..Definition::EMPTY
    },
)];
