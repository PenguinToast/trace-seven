use crate::shared::prelude::*;

fn inspect_rd(_: &crate::behavior::Context) -> crate::behavior::Decision {
    crate::behavior::Decision::Apply(|g| {
        g.runner_look(Side::Corp);
        Ok(())
    })
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "hiram_0mission_svensson_shadow_of_the_past",
        &Definition {
            triggers: &[
                crate::behavior::when(Event::HardwareInstalled, inspect_rd),
                crate::behavior::when(Event::RunnerTrashedHardware, inspect_rd),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "melies_u_only_the_brightest",
        &Definition {
            order_rule: Some(&crate::orders::Rule::SecretCentral {
                prompt: "Secretly choose a campus",
                hint: "Secret campus. If the first successful central run is here, you may trash the top of R&D to recover a card.",
            }),
            reactions: &[
                Reaction::when(Event::DiscardEnded, |_| true),
                Reaction::when(Event::SuccessfulCentral, |g| g.face() == 0),
                Reaction::when(Event::RunnerActionPhaseEnded, |g| g.face() == 0),
            ],
            triggers: &[
                crate::Trigger::question(
                    Event::DiscardEnded,
                    CorpEffect::Orders(Orders::SecretCentral),
                ),
                on(Event::SuccessfulCentral, order(Orders::RevealCentral)),
                on(Event::RunnerActionPhaseEnded, Effect::Gain(1)),
                on(Event::RunnerTurnEnded, Effect::SetFace(0)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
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
    ),
];
