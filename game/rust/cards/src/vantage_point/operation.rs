use crate::shared::prelude::*;

use crate::orders::{Filter, Install, Rule};

pub(crate) const CARDS: crate::Definitions = &[
    (
        "reanimation_protocol",
        &Definition {
            play: &[order(Orders::InstallFrom(Origin::Archives))],
            order_rule: Some(&Rule::Install(Install {
                prompt: "Install and rez ice from Archives",
                filter: Filter::Ice,
                focus: false,
                optional: false,
                price: crate::orders::InstallPrice::Split(10),
                after_rez: Some(|p| {
                    if p.card().has_subtype("liability") {
                        &[]
                    } else {
                        &[Effect::BadPublicity(1)]
                    }
                }),
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "vulture_fund",
        &Definition {
            play: &[Effect::Gain(14), Effect::BadPublicity(1)],
            ..Definition::EMPTY
        },
    ),
];
