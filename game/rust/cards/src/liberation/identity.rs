use crate::limits::{TurnLimit, Usage};
use crate::orders::{Benefit, Rule};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "a_teia_ip_recovery",
        &Definition {
            turn_limits: &[TurnLimit::new("Second install", Usage::Source)],
            modifiers: &[Modifier::RemoteLimit(2)],
            triggers: &[crate::on_subject(Event::FirstRemoteInstall, |installed| {
                selection(Selection::InstallInOtherRemote(installed))
            })],
            order_rule: Some(&Rule::Install(crate::orders::Install {
                prompt: "Install in the other remote for free?",
                price: crate::orders::InstallPrice::Free,
                after: Some(|_| Some(Benefit::PreventScore)),
                ..crate::orders::Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "epiphany_analytica_nations_undivided",
        &Definition {
            identity_caption: Some("Top 3 · spend 1 power"),
            turn_limits: &[TurnLimit::new("Power gain", Usage::StealOrTrash)],
            order_rule: Some(&Rule::Install(crate::orders::Install {
                prompt: "Install from top of R&D?",
                price: crate::orders::InstallPrice::Standard,
                after: None,
                ..crate::orders::Install::DEFAULT
            })),
            observes: |change, _| change == Change::Trash,
            triggers: &[on(
                Event::FirstInterference,
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            abilities: &[action(
                Cost::ClickPower(1),
                &[order(Orders::InstallFrom(Origin::Top(3)))],
                |_| Offer {
                    detail: Some(Key("You may install 1 of those cards")),
                    ..Offer::new(Key("Look at the top 3 cards of R&D"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "mercury_chrome_libertador",
        &Definition {
            turn_limits: &[TurnLimit::new("Extra access", Usage::Source)],
            modifiers: &[Modifier::ExtraWithoutBreaking(1)],
            ..Definition::EMPTY
        },
    ),
];
