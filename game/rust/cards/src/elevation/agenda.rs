use crate::shared::prelude::*;

macro_rules! dividends {
    ($amount:literal, $benefit:expr) => {
        &Definition {
            modifiers: &[Modifier::AgendaPerExcess($amount)],
            triggers: &[crate::on(
                Event::DiscardEnded,
                Effect::Corp(CorpEffect::SpendDividend($benefit)),
            )],
            ..Definition::EMPTY
        }
    };
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "next_big_thing",
        &Definition {
            scoring: Some(&crate::behavior::Scoring {
                active: |_, n| n > 0,
                ability_area: None,
                ..crate::behavior::Scoring::DEFAULT
            }),
            triggers: &[
                crate::behavior::when(Event::Scored, |_| {
                    crate::behavior::Decision::Apply(|g| g.add_agenda_counters(Side::Corp, 1))
                }),
                crate::behavior::when(Event::Stolen, |_| {
                    crate::behavior::Decision::Apply(|g| g.add_agenda_counters(Side::Runner, 1))
                }),
            ],
            abilities: &[action(
                Cost::ClickAgenda(1),
                &[
                    Effect::Draw(4),
                    Effect::Corp(CorpEffect::ShuffleUpToFromHand(None)),
                ],
                |_| Offer {
                    detail: Some(Key("Shuffle any number of cards from HQ into R&D.")),
                    cue: Some("draw"),
                    badge: Badge::Verb(Number("Draw {0}", 4)),
                    ..Offer::new(Number("Draw {0} cards", 4))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    ("embedded_reporting", dividends!(2, Dividend::FindOperation)),
    (
        "greenmail",
        &Definition {
            scoring: Some(&crate::behavior::Scoring::CORP_EFFECT),
            triggers: &[
                on(Event::Scored, Effect::Gain(2)),
                on(Event::Forfeited, Effect::Gain(4)),
            ],
            ..Definition::EMPTY
        },
    ),
    ("off_the_books", dividends!(1, Dividend::FindCard)),
    (
        "project_ingatan",
        dividends!(1, Dividend::InstallFromArchives),
    ),
    ("sericulture_expansion", dividends!(1, Dividend::Advance(2))),
];
