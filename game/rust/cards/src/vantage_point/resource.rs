use crate::{behavior::Scoring, shared::prelude::*};

const HANH_DRAW: u8 = 2;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "word_on_the_street",
        &Definition {
            scoring: Some(&Scoring {
                forfeitable: false,
                ..Scoring::CORP_EFFECT
            }),
            reactions: &[Reaction::when(Event::Scored, |g| {
                !g.subject_installed_this_turn()
            })],
            triggers: &[
                crate::Trigger::ordered_when(
                    &Reaction::fixed(Event::BeforeScore)
                        .only_if(|g| g.subject_installed_this_turn()),
                    |_| crate::behavior::Decision::Apply(|g| g.add_to_score(Side::Corp, -1)),
                ),
                on(Event::Scored, Effect::TrashSelf),
                on(Event::Scored, Effect::Gain(4)),
                on(Event::Scored, Effect::Draw(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "hackerspace",
        &Definition {
            program_host: Some(crate::selection::ProgramHost {
                kind: trace7_catalog::Kind::Resource,
                accepts: |id| {
                    id.card().unique
                        && (id.card().has_subtype("companion")
                            || id.card().has_subtype("connection"))
                },
                discount: 1,
                distinct: true,
                hand_bonus: Some((&["companion", "connection"], 2)),
                ..crate::selection::ProgramHost::ANY
            }),
            ..Definition::EMPTY
        },
    ),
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
            triggers: &[crate::Trigger::preview_if(
                Event::RunnerActionPhaseEnded,
                crate::TurnQuestion::Reward,
                |g| g.ice_rezzed,
                |g| {
                    use crate::behavior::Decision;
                    if g.ice_rezzed {
                        Decision::Apply(|g| g.queue(&[Effect::Runner(RunnerEffect::Reward)]))
                    } else {
                        Decision::Apply(|g| g.trash_source())
                    }
                },
            )],
            rewards: Some(crate::selection::Rewards {
                prompt: None,
                options: &[
                    crate::selection::Reward::new(
                        crate::modes::Key::Draw,
                        Key("Draw 2 cards"),
                        Effect::Draw(2),
                    ),
                    crate::selection::Reward::new(
                        crate::modes::Key::RemoveTags,
                        Key("Remove 1 tag"),
                        Effect::RemoveTags(1),
                    ),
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
