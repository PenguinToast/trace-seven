use crate::ability::PassCoverage;
use crate::behavior::{Branch, Choice, Context, Damage, Decision, Label, Prompt};
use crate::eligibility::{Timing, Window};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "clearinghouse",
        &Definition {
            ai: &[Hint::TrashPriority, Hint::StartDamagePerAdvancement(1)],
            timing: Timing {
                uses_advancement_at_start: true,
                threatens_start: Some(|w| w.advancement > 0),
                ..Timing::DEFAULT
            },
            advanceable: true,
            triggers: &[crate::Trigger::preview(
                Event::TurnStarted,
                crate::TurnQuestion::TrashForMeatPerAdvancement,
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
                                game.queue(&[
                                    Effect::TrashSelf,
                                    Effect::Damage(Damage::Meat, amount),
                                ])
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
            ai: &[Hint::DeferredIncome, Hint::collect(3), Hint::TrashPriority],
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
                smart_stop: Some(|w| match w.name {
                    "start-window" => w.active == Side::Corp && w.rd == 0 && w.archives > 0,
                    "approach-server" => w.at_server || central_pile(w),
                    _ => false,
                }),
                smart_rez: Some(|w| {
                    w.name == "approach-server"
                        && w.rd >= w.rez_draw
                        && (central_pile(w) || w.hq < w.approach_cards)
                }),
                ..Timing::DEFAULT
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
            ai: &[
                Hint::AccessOnly,
                Hint::TrashPriority,
                Hint::AccessDamage {
                    cost: 0,
                    base: 2,
                    per_advance: 1,
                    installed_only: true,
                },
            ],
            advanceable: true,
            triggers: &[crate::behavior::when(
                Event::AccessedInstalled,
                urtica_cipher,
            )],
            ..Definition::EMPTY
        },
    ),
];

fn urtica_cipher(_: &Context) -> Decision {
    Decision::Apply(|game| {
        use crate::behavior::{Damage, DamageBonus, DamageFormula};
        game.damage_with_bonus(
            DamageFormula {
                base: 2,
                bonus: game.context().advancement,
                reason: DamageBonus::Advancement,
            },
            Damage::Net,
        )
    })
}

fn central_pile(w: &Window<'_>) -> bool {
    match w.server {
        Some("rd") => w.rd > 0,
        Some("archives") => w.archives > 0,
        _ => false,
    }
}
