use crate::behavior::{Count, Decision, when};
use crate::ice::{Hit, Penalty, Risk, Subroutine::*, pay_end};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "lionsmane",
        &Definition {
            ice: Some(ice(&[
                Damage(Hit::net(2)),
                PayOr {
                    credits: 3,
                    penalty: Penalty::NetDamage(2),
                },
                NetUnlessJackOut(2),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "vertigo",
        &Definition {
            triggers: &[when(Event::PassedIce, |_| {
                Decision::Apply(|g| {
                    if g.count(Count::RunnerClicks) == 0 {
                        g.queue(&[Effect::LockAccess])?;
                    }
                    Ok(())
                })
            })],
            ice: Some(ice(&[LoseClicks(1)])),
            ..Definition::EMPTY
        },
    ),
    (
        "vicsek",
        &Definition {
            triggers: &[when(Event::Subroutine, |_| {
                Decision::Apply(|g| {
                    let amount = g.context().stats.tags;
                    if amount > 0 {
                        g.queue(&[
                            Effect::Damage(crate::behavior::Damage::Net, amount),
                            Effect::Tag(amount),
                        ])?;
                    }
                    Ok(())
                })
            })],
            ice: Some(ice(&[
                OnFire(Risk::DamageAndTagsPerTag),
                Resolve(&[Effect::Tag(1), Effect::TrashSelf]),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "reverb",
        &Definition {
            ice: Some(Ice {
                rez_adjustment: Some(|p| -p.other_unrezzed_ice()),
                ..ice(&[EndRun; 2])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "paywall",
        &Definition {
            triggers: &[on(
                Event::Encountered,
                Effect::Corp(CorpEffect::LoseRunnerCredits(1)),
            )],
            ice: Some(ice(&[pay_end(1)])),
            ..Definition::EMPTY
        },
    ),
    (
        "flywheel",
        &Definition {
            ice: Some(ice(
                &[Resolve(&[Effect::Gain(1), Effect::OptionalDraw(1)]); 2]
            )),
            ..Definition::EMPTY
        },
    ),
];
