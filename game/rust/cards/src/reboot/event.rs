use crate::behavior::{Count, Decision, when};
use crate::shared::prelude::*;

pub(super) const CARDS: crate::Definitions = &[
    ("reboot_build_script", &super::refill::<2, 2>()),
    (
        "reboot_day_job",
        &Definition {
            extra_play_clicks: 3,
            ai: &[Hint::credits(11)],
            play: &[Effect::Gain(11)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_exclusive_party",
        &Definition {
            triggers: &[
                on(Event::Played, Effect::Draw(1)),
                when(Event::Played, |_| {
                    Decision::Apply(|g| g.gain(Side::Runner, 1 + g.count(Count::CopiesInHeap)))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_market_disruption",
        &Definition {
            ai: &[Hint::credits(2)],
            triggers: &[
                on(Event::Played, Effect::Gain(2)),
                when(Event::Played, |_| {
                    Decision::Apply(|g| g.gain(Side::Corp, -g.context().stats.corp_credits.min(2)))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    ("reboot_process_automation", &super::refill::<3, 1>()),
];
