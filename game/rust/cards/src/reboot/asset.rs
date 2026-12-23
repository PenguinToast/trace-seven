use crate::ability::cash_out;
use crate::shared::prelude::*;

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_rex_campaign",
        &crate::campaigns::remove_publicity_campaign::<7>(),
    ),
    (
        "reboot_marked_accounts",
        &Definition {
            triggers: &[on(Event::TurnStarted, Effect::Take(1))],
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            abilities: &[click(&[Effect::Load(4)], |_| Offer {
                stores: Some("credit"),
                ..Offer::new(Number("Place {0}₡", 4))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_thomas_haas",
        &Definition {
            advanceable: true,
            abilities: &[cash_out(
                Cost::TrashAndAdvance(0),
                |p| Effect::Gain(p.advancement.saturating_mul(3)),
                |p| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::gain(i32::from(p.advancement) * 3)
                },
            )],
            ..Definition::EMPTY
        },
    ),
];
