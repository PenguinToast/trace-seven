use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "az_mccaffrey_mechanical_prodigy",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Install discount",
                crate::limits::Usage::Source,
            )],
            bonuses: crate::bonuses::Bonuses {
                first_install_discount: Some(|id| {
                    let card = id.card();
                    i16::from(
                        card.kind == trace7_catalog::Kind::Hardware
                            || card.has_subtype("job")
                            || card.has_subtype("connection"),
                    )
                }),
                ..crate::bonuses::Bonuses::NONE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "lat_ethical_freelancer",
        &Definition {
            triggers: &[on(Event::TurnEndsWithEqualHands, Effect::OptionalDraw(1))],
            ..Definition::EMPTY
        },
    ),
];
