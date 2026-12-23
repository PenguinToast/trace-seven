//! Offer additional encounter costs only if they can be paid in full.
//! The first alternative is an effect, never an optional payment.
use super::{
    Action, Choice, Effect, Game, Result,
    Side::{Corp, Runner},
    Uid, definition,
};
use trace7_cards::{
    CorpEffect, Orders,
    behavior::Damage,
    ice::{Alternative, TrashTarget},
};

pub(super) fn can_pay_net(g: &Game, amount: u8) -> bool {
    !g.net_damage_cost_blocked() && g.runner.hand.len() >= usize::from(amount)
}

fn choices(g: &Game, uid: Uid) -> impl Iterator<Item = Alternative> + '_ {
    let card = g
        .piece(uid)
        .and_then(|p| definition(p.id))
        .and_then(|d| d.ice);
    card.into_iter()
        .flat_map(|rule| rule.alternatives.iter().copied())
        .filter(move |option| match option {
            Alternative::PayNet(n) => can_pay_net(g, *n),
            Alternative::PayTags(_) => !g.cannot_pay_tag(),
            _ => true,
        })
}

pub(crate) fn options(g: &Game, source: Uid, out: &mut Vec<Action>) {
    out.extend(choices(g, source).map(|choice| Action::Encounter(Choice::Alternative(choice))));
}

pub(crate) fn ask(g: &mut Game, source: Uid) -> Result<()> {
    let fallback = {
        let mut offers = choices(g, source);
        let first = offers.next().ok_or("Missing encounter effect")?;
        offers.next().is_none().then_some(first)
    };
    if let Some(choice) = fallback {
        apply(g, source, choice)
    } else {
        g.ask(Runner, Corp, source, Effect::EncounterOffer)
    }
}

pub(crate) fn apply(g: &mut Game, source: Uid, choice: Alternative) -> Result<()> {
    match choice {
        Alternative::LoseCredits(n) => {
            g.lose_to_corp(n);
            Ok(())
        }
        Alternative::PayTags(n) => g.unpreventable_tag(n),
        Alternative::PayNet(n) => g.damage_cost(usize::from(n), Damage::Net),
        Alternative::CorpTrashesInstalled => g.effects(
            Corp,
            source,
            &[Effect::Corp(CorpEffect::Orders(Orders::TrashInstalled(
                TrashTarget::Installed,
            )))],
        ),
    }
}
