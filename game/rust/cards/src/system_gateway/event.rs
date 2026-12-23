use crate::shared::prelude::*;

const JAILBREAK_DRAW: u8 = 1;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "creative_commission",
        &Definition {
            ai: &[Hint::Refill {
                credits: 5,
                draw: 0,
                lose_click: true,
            }],
            play: &[Effect::Gain(5), Effect::LoseClick],
            ..Definition::EMPTY
        },
    ),
    (
        "jailbreak",
        &Definition {
            timing: crate::eligibility::Timing {
                reads_stack: Some(|w| {
                    w.name == "approach-server" && matches!(w.server, Some("hq" | "rd"))
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
            reactions: &[Reaction::new(Event::SuccessfulRun, |g| {
                OrderHint::draw(g, Side::Runner, JAILBREAK_DRAW)
            })],
            play: &[Effect::StartRun(Run {
                target: Target::HqOrRd,
                draw_on_success: JAILBREAK_DRAW,
                extra_access: AccessCount::Extra(1),
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "mutual_favor",
        &Definition {
            ai: &[Hint::Setup(crate::ai::Setup::BreakerSearch)],
            play: &[Effect::SearchIcebreaker],
            ..Definition::EMPTY
        },
    ),
    (
        "overclock",
        &Definition {
            play: &[Effect::StartRun(Run {
                credits: 5,
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "sure_gamble",
        &Definition {
            ai: &[Hint::credits(9)],
            play: &[Effect::Gain(9)],
            ..Definition::EMPTY
        },
    ),
    (
        "tread_lightly",
        &Definition {
            play: &[Effect::StartRun(Run {
                rez_tax: 3,
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "vrcation",
        &Definition {
            ai: &[Hint::Refill {
                credits: 0,
                draw: 4,
                lose_click: true,
            }],
            play: &[Effect::Draw(4), Effect::LoseClick],
            ..Definition::EMPTY
        },
    ),
    (
        "wildcat_strike",
        &Definition {
            ai: &[Hint::Setup(crate::ai::Setup::CreditsOrCards)],
            play: &[Effect::GainOrDraw {
                chooser: Side::Corp,
                credits: 6,
                cards: 4,
                both_if_tagged: false,
            }],
            ..Definition::EMPTY
        },
    ),
];
