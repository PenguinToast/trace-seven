//! Opening declarations bind a design to the Corp identity. A subsequent
//! flip changes the same physical card, not every copy in its original zone.
use super::*;
use crate::PrintId;

pub(super) fn designs(front: PrintId) -> impl Iterator<Item = PrintId> {
    let names = match definition(front).and_then(|d| d.order_rule) {
        Some(Rule::ReversePrints(names)) => *names,
        _ => &[],
    };
    names
        .iter()
        .filter_map(|name| trace7_catalog::id(name).ok())
}

pub fn chosen(g: &Game, front: PrintId) -> Option<PrintId> {
    let first = designs(front).next()?;
    g.named_cards
        .iter()
        .find_map(|&(owner, id)| {
            (owner == g.corp.identity.uid && designs(front).any(|p| p == id)).then_some(id)
        })
        .or(Some(first))
}

pub(super) fn begin(g: &mut Game, source: Uid) -> Result<()> {
    let front = g.piece(source).ok_or("Missing front print")?.id;
    let count = g.corp.deck.iter().filter(|p| p.id == front).count();
    for _ in 0..count {
        g.reveal_by_corp(front);
    }
    ask(g, source, ChooseReverse)
}

pub(super) fn choose(g: &mut Game, source: Uid, back: PrintId) -> Result<()> {
    let front = g.piece(source).ok_or("Missing front print")?.id;
    if !designs(front).any(|id| id == back) {
        return Err("Invalid reverse print");
    }
    g.named_cards.push((g.corp.identity.uid, back));
    Ok(())
}

pub(super) fn install(g: &mut Game, source: Uid, specified: Option<PrintId>) -> Result<()> {
    let Some(front) = g.piece(source) else {
        return Ok(());
    };
    let id = specified
        .or_else(|| chosen(g, front.id))
        .ok_or("Missing reverse print")?;
    if !definition(id).is_some_and(|d| {
        d.modifiers
            .contains(&cards::Modifier::FrontPrint(front.id.name()))
    }) {
        return Err("Wrong reverse print");
    }
    let mut candidate = front.clone();
    candidate.id = id;
    if g.install_destinations(&candidate).next().is_none() {
        return Ok(());
    }
    let mut card = if g.score_owner(source) == Some(Corp) {
        g.take_scored(Corp, source)?
    } else if g.installed().any(|p| p.uid == source) {
        g.detach(source)?
    } else {
        return Ok(());
    };
    card.id = id;
    card.rezzed = false;
    card.faceup = true;
    g.record_occurrence(crate::Occurrence::Flipped(crate::Source::from(&card)));
    g.corp.resolving.push(card);
    // Any hosted cards leaving the front resolve before the new install.
    g.effects(
        Corp,
        source,
        &[rule(DestinationFor {
            source,
            except_root: None,
        })],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Deck, Phase,
        Side::Runner,
        id,
        test_support::{install, restore, table},
    };

    #[test]
    fn a_secret_reverse_is_chosen_once_before_the_opening_hand_and_never_exposed_to_the_runner() {
        let front = id("reboot_project_genesis").unwrap();
        let back = id("reboot_cocytus").unwrap();
        let deck = |identity, print| Deck {
            identity: id(identity).unwrap(),
            format: "starter".into(),
            copies: vec![print; 12],
        };
        let initial = Game::new(
            "production-rules",
            [
                deck("the_syndicate_profit_over_principle", front),
                deck(
                    "the_catalyst_convention_breaker",
                    id("sure_gamble").unwrap(),
                ),
            ],
        )
        .unwrap();
        assert!(initial.corp.hand.is_empty());
        assert_eq!(initial.actions().len(), 3);
        let mut g = restore(&initial);
        g.apply(Action::CorpChoice(Choice::Reverse(back))).unwrap();
        assert_eq!(g.corp.hand.len(), 5);
        assert_eq!(chosen(&g, front), Some(back));
        assert!(
            !crate::view::view(&g, Runner, &g.actions())
                .to_string()
                .contains(back.name())
        );
        assert_eq!(chosen(&restore(&g), front), Some(back));
    }

    #[test]
    fn scoring_an_installable_reverse_removes_points_and_adding_the_front_does_not_retrigger_scoring()
     {
        let mut g = table();
        g.active = Corp;
        g.side = Corp;
        g.phase = Phase::Response;
        g.corp.clicks = 3;
        let uid = install(&mut g, "reboot_patent_acquisition");
        let p = g.piece_mut(uid).unwrap();
        let front = p.id;
        p.rezzed = false;
        p.advancement = p.id.card().advancement.unwrap();
        g.apply(Action::Score(uid)).unwrap();
        let mut g = restore(&g);
        let site = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Install {server:Some(s), ..} if s == "hq"))
            .unwrap();
        g.apply(site).unwrap();
        assert_eq!(g.corp.points, 0);
        let installed = g.piece(uid).unwrap();
        assert!(installed.rezzed);
        assert_eq!(installed.id, id("reboot_injunction").unwrap());
        g.phase = Phase::Action;
        g.side = Corp;
        g.apply(Action::Ability { uid, index: 0 }).unwrap();
        assert_eq!(g.corp.points, 1);
        assert_eq!(g.corp.scored[0].id, front);
        assert!(g.prompt.is_none());
    }
}
