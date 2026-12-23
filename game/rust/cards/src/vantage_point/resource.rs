use crate::shared::prelude::*;

const HANH_DRAW: u8 = 2;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "stick_and_poke",
        &Definition {
            modifiers: &[Modifier::PrefixOnFirstEncounter],
            turn_limits: &[crate::limits::TurnLimit::new(
                "Extra subroutine",
                crate::limits::Usage::Encounter,
            )],
            granted: Some(crate::ice::Row {
                label: crate::ice::RowLabel::Granted(Key(
                    "Do 1 net damage. The Runner draws 1 card.",
                )),
                instruction: crate::ice::Subroutine::Resolve(&[
                    Effect::Damage(crate::behavior::Damage::Net, 1),
                    Effect::DrawFor(Side::Runner, 1),
                ]),
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "underdome_irregulars",
        &Definition {
            triggers: &[crate::behavior::when(Event::RunnerActionPhaseEnded, |g| {
                use crate::behavior::Decision;
                if g.ice_rezzed {
                    Decision::Apply(|g| g.queue(&[Effect::Runner(RunnerEffect::Reward)]))
                } else {
                    Decision::Apply(|g| g.trash_source())
                }
            })],
            rewards: Some(crate::selection::Rewards {
                prompt: None,
                options: &[
                    crate::selection::Reward::new(Key("Draw 2 cards"), Effect::Draw(2)),
                    crate::selection::Reward::new(Key("Remove 1 tag"), Effect::RemoveTags(1)),
                ],
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "nurse_hanh",
        &Definition {
            ai: &[Hint::ExtraDraw],
            reactions: &[Reaction::new(Event::ArchivesFlipped, |g| {
                OrderHint::draw(g, Side::Runner, HANH_DRAW)
            })
            .only_if(|g| g.archives_flipped() >= 2)],
            triggers: &[on(Event::ArchivesFlipped, Effect::Draw(HANH_DRAW))],
            ..Definition::EMPTY
        },
    ),
];
