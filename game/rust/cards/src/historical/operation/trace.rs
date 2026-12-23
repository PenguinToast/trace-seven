//! Trace stakes and printed target restrictions. The engine owns bidding,
//! link, and resuming the queue once both commitments are complete.
use crate::ability::Text::Opaque;
use crate::behavior::{Count, Damage, Decision, when};
use crate::orders::Rule;
use crate::selection::{Destination, Target as Pick};
use crate::shared::prelude::*;
use crate::trace::{Bid, Trace};
use trace7_catalog::Kind;

const TRACE: Effect = Effect::Trace(Bid::ABILITY);
const INSTALLED: Effect = selection(Selection::Installed { margin: 0 });

pub(super) const SEA_SOURCE: Definition = Definition {
    requires: &[Condition::SuccessfulLastTurn],
    trace: Some(&Trace::new(3, Number("Give {0} tag", 1), &[Effect::Tag(1)])),
    play: &[TRACE],
    ..Definition::EMPTY
};

pub(super) const HARD_HITTING_NEWS: Definition = Definition {
    requires: &[Condition::RanLastTurn(
        "Runner must have made a run last turn.",
    )],
    trace: Some(&Trace::new(
        4,
        Number("Give {0} tags", 4),
        &[Effect::Tag(4)],
    )),
    play: &[TRACE],
    ..Definition::EMPTY
};

pub(super) const THREAT_LEVEL_ALPHA: Definition = Definition {
    trace: Some(&Trace::new(
        1,
        Key("Tags"),
        &[Effect::Resolve(Event::TraceSuccess)],
    )),
    triggers: &[when(Event::TraceSuccess, |_| {
        Decision::Apply(|g| g.tag(g.context().stats.effective_tags.max(1)))
    })],
    play: &[TRACE],
    ..Definition::EMPTY
};

pub(crate) const fn midseason_replacements<const BASE: i16>() -> Definition {
    const {
        Definition {
            ai: &[crate::ai::Hint::TraceMarginTags],
            requires: &[Condition::StoleLastTurn(
                "Play only if the Runner stole an agenda during their last turn.",
            )],
            trace: Some(&Trace {
                on_success: Some(|margin| {
                    Ok(Effect::Tag(u16::try_from(margin).map_err(|_| "Tag limit")?))
                }),
                ..Trace::new(BASE, Opaque("Give {0} tag", "X"), &[])
            }),
            play: &[TRACE],
            ..Definition::EMPTY
        }
    }
}

pub(super) const PUNITIVE_COUNTERSTRIKE: Definition = Definition {
    ai: &[crate::ai::Hint::TraceDamagePerStolenPoint],
    trace: Some(&Trace::new(
        5,
        Opaque("{0} damage", "X"),
        &[Effect::Resolve(Event::TraceSuccess)],
    )),
    triggers: &[when(Event::TraceSuccess, |_| {
        Decision::Apply(|g| {
            g.damage(
                g.count(Count::LastStolenPoints).max(0) as usize,
                Damage::Meat,
            )
        })
    })],
    play: &[TRACE],
    ..Definition::EMPTY
};

pub(super) const FOXFIRE: Definition = Definition {
    trace: Some(&Trace::new(
        7,
        Key("Trash 1 virtual resource or link"),
        &[INSTALLED],
    )),
    order_rule: Some(&Rule::Target(Pick::trash(|t| {
        t.faceup
            && (t.card.has_subtype("link")
                || t.card.kind == Kind::Resource && t.card.has_subtype("virtual"))
    }))),
    play: &[TRACE],
    ..Definition::EMPTY
};

pub(super) const HATCHET_JOB: Definition = Definition {
    trace: Some(&Trace::new(
        5,
        Key("Return a card to the grip"),
        &[INSTALLED],
    )),
    order_rule: Some(&Rule::Target(Pick {
        prompt: "Return a card to the grip",
        purpose: "recover",
        destination: Destination::Grip,
        ..Pick::trash(|t| !t.faceup || !t.card.has_subtype("virtual"))
    })),
    play: &[TRACE],
    ..Definition::EMPTY
};

pub(crate) const fn hellion_alpha_test<const BASE: i16>() -> Definition {
    const {
        Definition {
            requires: &[Condition::ResourceInstalledLastTurn],
            trace: Some(&Trace {
                failure: &[Effect::BadPublicity(1)],
                ..Trace::new(
                    BASE,
                    Key("Return a resource to the top of the stack"),
                    &[INSTALLED],
                )
            }),
            order_rule: Some(&Rule::Target(Pick {
                prompt: "Move",
                purpose: "",
                destination: Destination::Stack,
                ..Pick::trash(|t| t.faceup && t.card.kind == Kind::Resource)
            })),
            play: &[TRACE],
            ..Definition::EMPTY
        }
    }
}

pub(crate) const fn snatch_and_grab<const BASE: i16>() -> Definition {
    const {
        Definition {
            trace: Some(&Trace::new(BASE, Key("Trash a connection"), &[INSTALLED])),
            order_rule: Some(&Rule::Target(Pick {
                purpose: "",
                destination: Destination::TrashUnlessTag,
                ..Pick::trash(|t| t.faceup && t.card.has_subtype("connection"))
            })),
            play: &[TRACE],
            ..Definition::EMPTY
        }
    }
}

pub(super) const ENFORCING_LOYALTY: Definition = Definition {
    trace: Some(&Trace::new(3, Key("Trash"), &[INSTALLED])),
    order_rule: Some(&Rule::Target(Pick {
        owner: None,
        runner_first: true,
        ..Pick::trash(|t| {
            !t.faceup || t.card.faction.starts_with("neutral") || t.card.faction != t.runner_faction
        })
    })),
    play: &[TRACE],
    ..Definition::EMPTY
};

const fn by_margin(base: i16, consequence: &'static str) -> Trace {
    Trace {
        on_success: Some(|margin| Ok(selection(Selection::Installed { margin }))),
        ..Trace::new(base, Key(consequence), &[])
    }
}

pub(super) const POWER_GRID_OVERLOAD: Definition = Definition {
    requires: &[Condition::SuccessfulLastTurn],
    trace: Some(&by_margin(2, "Trash 1 installed piece of hardware")),
    order_rule: Some(&Rule::Target(Pick::trash(|t| {
        t.faceup
            && t.card.kind == Kind::Hardware
            && i32::from(t.card.cost.unwrap_or_default()) <= t.margin
    }))),
    play: &[TRACE],
    ..Definition::EMPTY
};

pub(super) const TROJAN_HORSE: Definition = Definition {
    requires: &[Condition::AccessedLastTurn],
    trace: Some(&by_margin(4, "Trash 1 installed program")),
    order_rule: Some(&Rule::Target(Pick {
        prompt: "Trash 1 installed program",
        purpose: "",
        ..Pick::trash(|t| {
            t.faceup
                && t.card.kind == Kind::Program
                && i32::from(t.card.cost.unwrap_or_default()) <= t.margin
        })
    })),
    play: &[TRACE],
    ..Definition::EMPTY
};
