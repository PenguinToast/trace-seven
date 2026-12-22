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
    ("embedded_reporting", dividends!(2, Dividend::FindOperation)),
    (
        "greenmail",
        &Definition {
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
