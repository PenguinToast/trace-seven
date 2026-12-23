use crate::behavior::{Branch, Choice, Decision, Label, Prompt, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "kimberlite_field",
        &Definition {
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                owner: Some(Side::Corp),
                optional: true,
                prompt: "Trash one of your rezzed cards?",
                destination: crate::selection::Destination::MatchTrashCost,
                ..crate::selection::Target::trash(|t| t.rezzed)
            })),
            triggers: &[on(
                Event::Scored,
                selection(Selection::Installed { margin: 0 }),
            )],
            reactions: &[Reaction::optional(Event::Scored, |g| g.has_target())],
            ..Definition::EMPTY
        },
    ),
    (
        "regenesis",
        &Definition {
            // Timing can depend on the backs in Archives, never their types.
            reactions: &[Reaction::optional(Event::Scored, |g| {
                !g.added_to_archives() && g.facedown_archive()
            })],
            triggers: &[on(
                Event::Scored,
                order(Orders::AddAgenda(
                    crate::orders::AgendaSource::FacedownArchives { unchanged: true },
                )),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "hybrid_release",
        &Definition {
            reactions: &[Reaction::optional(Event::Scored, |g| g.facedown_archive())],
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                prompt: "Install from Archives",
                filter: crate::orders::Filter::Facedown,
                quote: true,
                ..crate::orders::Install::DEFAULT
            })),
            triggers: &[on(
                Event::Scored,
                order(Orders::InstallFrom(Origin::Archives)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "azef_protocol",
        &Definition {
            scoring: Some(&crate::behavior::Scoring {
                cost_restriction: Some(crate::behavior::ScoreCost::InstalledTarget {
                    unavailable: "Requires another installed Corp card.",
                }),
                ..crate::behavior::Scoring::DEFAULT
            }),
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                owner: Some(Side::Corp),
                prompt: "Trash another installed card to score",
                ..crate::selection::Target::trash(|t| !t.source)
            })),
            triggers: &[on(
                Event::Scored,
                Effect::Damage(crate::behavior::Damage::Meat, 2),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "midnight_3_arcology",
        &Definition {
            triggers: &[
                crate::behavior::when(Event::Scored, |_| {
                    crate::behavior::Decision::Apply(|g| {
                        g.skip_discard_this_turn();
                        Ok(())
                    })
                }),
                on(Event::Scored, Effect::Draw(3)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "blood_in_the_water",
        &Definition {
            requirement: Some(|stats| stats.grip as i16),
            ..Definition::EMPTY
        },
    ),
    (
        "post_truth_dividend",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Draw a card?")),
                    yes: Branch::steps(Label::Purpose("draw"), &[Effect::Draw(1)]),
                    no: Branch::steps(Label::Purpose("draw"), &[]),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "regulatory_capture",
        &Definition {
            requirement: Some(|stats| -i16::from(stats.bad_pub.min(4))),
            ..Definition::EMPTY
        },
    ),
    (
        "artificial_cryptocrash",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::LoseRunnerCredits(7)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "elivagar_bifurcation",
        &Definition {
            reactions: &[Reaction::optional(Event::Scored, |g| g.has_rezzed_card())],
            triggers: &[on(Event::Scored, Effect::Corp(CorpEffect::OptionalDerez))],
            ..Definition::EMPTY
        },
    ),
    (
        "freedom_of_information",
        &Definition {
            requirement: Some(|stats| -crate::tag_amount(stats.effective_tags)),
            ..Definition::EMPTY
        },
    ),
    (
        "ontological_dependence",
        &Definition {
            requirement: Some(|stats| -i16::from(stats.core)),
            ..Definition::EMPTY
        },
    ),
];
