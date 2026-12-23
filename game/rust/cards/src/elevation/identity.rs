use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "ryo_phoenix_ono_out_of_the_ashes",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Credit and HQ trash",
                crate::limits::Usage::Source,
            )],
            order_rule: Some(&crate::orders::Rule::TrashFromHq {
                optional: false,
                prompt: "Trash from HQ",
                effects: &[],
            }),
            reactions: &[Reaction::when(Event::SuccessfulRun, |g| {
                !g.used() && g.resolved_subroutine()
            })],
            triggers: &[crate::behavior::when(Event::SuccessfulRun, |_| {
                crate::behavior::Decision::Apply(|g| {
                    g.mark_used()?;
                    g.gain(Side::Runner, 1)?;
                    g.queue(&[selection(Selection::TrashFromHq)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "barry_baz_wong_tri_maf_veteran",
        &Definition {
            triggers: &[on(
                Event::IceRezzed,
                Effect::Runner(RunnerEffect::InstallHardwareOrResource),
            )],
            ..Definition::EMPTY
        },
    ),
];
