use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "a_teia_ip_recovery",
        &Definition {
            modifiers: &[Modifier::RemoteLimit(2), Modifier::SecondRemoteInstall],
            ..Definition::EMPTY
        },
    ),
    (
        "epiphany_analytica_nations_undivided",
        &Definition {
            triggers: &[on(
                Event::FirstInterference,
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            abilities: &[action(
                Cost::ClickPower(1),
                &[order(Orders::InstallFrom(Origin::Top(3)))],
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "mercury_chrome_libertador",
        &Definition {
            modifiers: &[Modifier::ExtraWithoutBreaking(1)],
            ..Definition::EMPTY
        },
    ),
];
