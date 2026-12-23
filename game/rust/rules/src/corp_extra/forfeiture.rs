//! Capture the agenda's actual points and requirement before paying the
//! cost. The operation determines which of these values it needs.
use trace7_cards::payment::Payment;

use super::*;

pub(super) fn pay(g: &mut Game, source: Uid, answer: Option<Action>) -> Result<()> {
    let Some(Action::Select(uid)) = answer else {
        return g.ask(Corp, Corp, source, Effect::Corp(ForfeitCost));
    };
    match g.capture_play_payment(source, uid)? {
        Payment::Substitute => g.trash_corp_cost(uid),
        Payment::Forfeit(_) => g.forfeit(uid),
        _ => Err("Expected a forfeiture cost"),
    }
}

pub(super) fn targets(g: &Game) -> impl Iterator<Item = Uid> + '_ {
    g.corp_targets().filter(|p| g.advanceable(p)).map(|p| p.uid)
}

pub(super) fn advance(
    g: &mut Game,
    source: Uid,
    answer: Option<Action>,
    target: Option<Uid>,
    count: i16,
) -> Result<()> {
    let Some(uid) = target.or(match answer {
        Some(Action::Select(uid)) => Some(uid),
        _ => None,
    }) else {
        if targets(g).next().is_some() {
            return g.ask(
                Corp,
                Corp,
                source,
                Effect::Corp(AdvanceTimes { target, count }),
            );
        }
        return Ok(());
    };
    if count <= 0 || !targets(g).any(|candidate| candidate == uid) {
        return Ok(());
    }
    // Every advance, including the first, opens a new reaction window.
    // Resume on the same copy if it is still a valid advancement target.
    if count > 1 {
        g.effects(
            Corp,
            source,
            &[Effect::Corp(AdvanceTimes {
                target: Some(uid),
                count: count - 1,
            })],
        )?;
    }
    g.complete_advance(uid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        id,
        test_support::{install, restore, table},
    };

    fn score(g: &mut Game, name: &str, counters: i16) -> Uid {
        let mut card = g.corp.deck.pop().unwrap();
        card.id = id(name).unwrap();
        card.faceup = true;
        card.agenda = counters;
        let uid = card.uid;
        g.corp.points += card.score_points(Corp).unwrap();
        g.corp.scored.push(card);
        uid
    }

    fn play(g: &mut Game, name: &str) {
        g.side = Corp;
        g.active = Corp;
        let mut card = g.corp.hand.pop().unwrap();
        card.id = id(name).unwrap();
        g.play_card(card).unwrap();
        g.settle().unwrap();
    }

    #[test]
    fn payout_uses_actual_forfeited_points_and_is_capped_by_publicity() {
        for n in [0, 1, 4] {
            let mut g = table();
            let agenda = score(&mut g, "project_beale", 1);
            let credits = g.corp.credits;
            g.bad_pub = n;
            play(&mut g, "sacrifice");
            let mut g = restore(&g);
            g.apply(Action::Select(agenda)).unwrap();
            assert_eq!(g.bad_pub, n.saturating_sub(3));
            assert_eq!(g.corp.credits, credits + i16::from(n.min(3)));
            assert_eq!(g.corp.points, 0);
        }
    }

    #[test]
    fn the_same_forfeit_target_signs_its_current_value_then_keeps_the_paid_requirement() {
        let mut g = table();
        g.corp.identity.id = id("jemison_astronautics_sacrifice_audacity_success").unwrap();
        let wall = install(&mut g, "ice_wall");
        let target = install(&mut g, "oaktown_renovation");
        let agenda = score(&mut g, "napd_contract", 0);
        play(&mut g, "success");
        let selected = Action::Select(agenda);
        let quote = |g: &Game| serde_json::to_vec(&g.offer_terms(&selected)).unwrap();
        let menu = g.actions();
        let initial = quote(&g);
        g.bad_pub = 1;
        assert_eq!(g.actions(), menu);
        assert_ne!(quote(&g), initial);
        g.apply(selected).unwrap();
        // Jemison is waiting for its own target. Changing the requirement
        // at this point cannot change the value that was already paid.
        g.bad_pub = 0;
        let mut g = restore(&g);
        g.apply(Action::Select(wall)).unwrap();
        assert_eq!(g.piece(wall).unwrap().advancement, 3);
        g.apply(Action::Select(target)).unwrap();
        assert_eq!(g.piece(target).unwrap().advancement, 5);
        assert_eq!(g.corp.points, 0);
    }

    #[test]
    fn advance_rechecks_the_same_copy_between_each_trigger_after_forfeit_reactions() {
        for jemison in [true, false] {
            let mut g = table();
            g.corp.identity.id = id(if jemison {
                "jemison_astronautics_sacrifice_audacity_success"
            } else {
                "weyland_consortium_built_to_last"
            })
            .unwrap();
            let ice = install(&mut g, "ice_wall");
            let target = install(&mut g, "oaktown_renovation");
            let agenda = score(&mut g, "napd_contract", 0);
            let credits = g.corp.credits;
            g.bad_pub = 1;
            play(&mut g, "success");
            g.apply(Action::Select(agenda)).unwrap();
            if jemison {
                assert_eq!(g.piece(target).unwrap().advancement, 0);
                g = restore(&g);
                g.apply(Action::Select(ice)).unwrap();
                assert_eq!(g.piece(ice).unwrap().advancement, 3);
            }
            g = restore(&g);
            g.apply(Action::Select(target)).unwrap();
            if !jemison {
                // The identity and the agenda both react to the first
                // advancement. The next four advances wait for both.
                let identity = g.corp.identity.uid;
                assert_eq!(g.trigger_order(), [identity, target]);
                assert_eq!(g.piece(target).unwrap().advancement, 1);
                assert_eq!(g.corp.credits, credits);
                g = restore(&g);
                g.apply(Action::Select(identity)).unwrap();
            }
            assert_eq!(g.piece(target).unwrap().advancement, 5);
            assert_eq!(g.corp.credits, credits + if jemison { 11 } else { 13 });
        }
    }

    #[test]
    fn replacement_pays_without_forfeiting_or_earning_points() {
        let mut g = table();
        let replacement = install(&mut g, "reboot_bowstring");
        g.bad_pub = 1;
        let credits = g.corp.credits;
        play(&mut g, "sacrifice");
        assert_eq!(g.actions(), vec![Action::Select(replacement)]);
        g.apply(Action::Select(replacement)).unwrap();
        assert_eq!(g.bad_pub, 1);
        assert_eq!(g.corp.credits, credits);
        assert!(g.corp.discard.iter().any(|p| p.uid == replacement));
    }
}
