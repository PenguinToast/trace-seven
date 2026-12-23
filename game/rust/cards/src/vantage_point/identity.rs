use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "virtual_intelligence_p_i_you_can_call_me_vic",
    &Definition {
        identity_caption: Some("Draw 1 · −1 tag"),
        turn_limits: &[crate::limits::TurnLimit::new(
            "Once per turn",
            crate::limits::Usage::Source,
        )],
        ai: &[Hint::ExtraDraw],
        abilities: &[action(
            Cost::ClickAndPay(1),
            &[
                Effect::Draw(1),
                Effect::Runner(RunnerEffect::Response(Response::RemoveTags(1))),
            ],
            |_| Offer {
                badge: Badge::Hidden,
                ..Offer::new(Key("Draw 1 · −1 tag"))
            },
        )
        .once()],
        ..Definition::EMPTY
    },
)];
