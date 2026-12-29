use crate::ability::PassCoverage;
use crate::behavior::{Branch, Choice, Damage, Decision, Label, Prompt};
use crate::eligibility::Timing;
use crate::shared::prelude::*;

const TRASH_FOR_DAMAGE: crate::TurnQuestion = crate::TurnQuestion::TrashForMeatPerAdvancement;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "clearinghouse",
        &Definition {
            ai: &[Hint::TrashPriority],
            timing: Timing {
                uses_advancement_at_start: true,
                threatens_start: Some(|w| w.advancement > 0),
                ..Timing::DEFAULT
            },
            advanceable: true,
            triggers: &[crate::Trigger::preview(
                Event::TurnStarted,
                TRASH_FOR_DAMAGE,
                |source| {
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::NumberAndSource(
                            "Trash {1} to do {0} meat damage?",
                            source.advancement,
                        ),
                        yes: Branch::new(
                            Label::Preview(crate::ability::Text::Number(
                                "Trash to do {0} meat damage",
                                source.advancement as i32,
                            )),
                            |game| {
                                // Trashing can open another ability before damage.
                                // Freeze the counters while the asset is installed.
                                let amount = u16::try_from(game.context().advancement)
                                    .map_err(|_| "Invalid advancement count")?;
                                let hit = TRASH_FOR_DAMAGE
                                    .trash_damage(amount)
                                    .ok_or("Invalid damage question")?;
                                game.queue(&[Effect::TrashSelf, hit])
                            },
                        ),
                        no: Branch::new(
                            Label::Preview(crate::ability::Text::Key("Decline")),
                            |_| Ok(()),
                        ),
                    })
                },
            )],
            ..Definition::EMPTY
        },
    ),
    ("nico_campaign", &crate::shared::campaign::<9, 3, 1>()),
    (
        "regolith_mining_license",
        &Definition {
            ai: &[Hint::DeferredIncome, Hint::TrashPriority],
            reactions: &[Reaction::fixed(Event::Rezzed)],
            triggers: &[
                on(Event::Rezzed, Effect::Load(15)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[collect::<3>()],
            ..Definition::EMPTY
        },
    ),
    (
        "spin_doctor",
        &Definition {
            ai: &[Hint::UtilityAsset],
            timing: Timing {
                smart_rez: Some(|w| {
                    w.paid == PaidWindow::ApproachServer
                        && w.rd >= w.rez_draw
                        && (w.central_pile() || w.hq < w.approach_cards)
                }),
                ..Timing::ARCHIVE_RECOVERY
            },
            triggers: &[on(Event::Rezzed, Effect::Draw(2))],
            abilities: &[action(
                Cost::RemoveSelf,
                &[Effect::Corp(CorpEffect::Recycle(2))],
                |_| Offer {
                    cue: Some("remove"),
                    badge: Badge::Verb(Key("Remove")),
                    ..Offer::new(Number("Shuffle up to {0} from Archives into R&D", 2))
                },
            )
            .keep_pass(PassCoverage::Counters)],
            ..Definition::EMPTY
        },
    ),
    (
        "urtica_cipher",
        &Definition {
            ai: &[Hint::AccessOnly, Hint::TrashPriority],
            advanceable: true,
            triggers: &[crate::combat::Access::Damage {
                credits: 0,
                hit: crate::combat::ScaledDamage::bonus(Damage::Net, 2),
            }
            .on(Event::AccessedInstalled)],
            ..Definition::EMPTY
        },
    ),
];
