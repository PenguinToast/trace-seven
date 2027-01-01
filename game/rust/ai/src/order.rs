//! Use one semantic menu throughout planning, variation, memory and replay.
//! Only the final indices refer to the caller's menu. Captions, wire keys
//! and private engine actions never enter this comparison.
use super::*;
use std::cmp::Ordering;

fn category(a: &Offer) -> u8 {
    match a.kind {
        OfferKind::Credit | OfferKind::Keep => 0,
        OfferKind::Draw | OfferKind::Mulligan => 1,
        OfferKind::Expend | OfferKind::Play => 2,
        OfferKind::Run => 3,
        OfferKind::RemoveTag | OfferKind::Advance => 4,
        OfferKind::Ability => 5,
        // Prefer evaluating an access to a blanket decline of all
        // remaining replacement questions when their bids tie.
        OfferKind::Choice if a.pick_purpose == Some(PickPurpose::Access) => 5,
        OfferKind::Continue => 7,
        _ => 6,
    }
}

fn server(id: Option<&str>) -> (u8, Option<&str>) {
    (
        match id {
            None => 0,
            Some("hq") => 1,
            Some("rd") => 2,
            Some("archives") => 3,
            Some("new") => 5,
            _ => 4,
        },
        id,
    )
}

fn slot(v: &Observation, a: &Offer) -> Option<usize> {
    match a.kind {
        OfferKind::Play | OfferKind::Expend | OfferKind::Select => {
            let card = a.card.as_deref()?;
            v.hand.iter().position(|p| p.uid == card)
        }
        OfferKind::Choice if a.pick_purpose == Some(PickPurpose::Access) => {
            let card = a.card.as_deref()?;
            // When two roots are still unknown, preserve public installation
            // order. Neither opaque handle predicts the hidden contents.
            v.servers
                .iter()
                .flat_map(Server::root_contents)
                .position(|p| p.uid == card)
        }
        _ => None,
    }
}

fn key(a: &Offer) -> impl Ord + '_ {
    (
        (a.kind, a.amount, a.answer, a.deck_position),
        (a.id, &a.card, server(a.server.as_deref())),
        (
            &a.alternative,
            match a.interaction {
                Some(trace7_rules::observation::Interaction::EffectsGroup(mask)) => {
                    Some((0, i64::from(mask)))
                }
                Some(trace7_rules::observation::Interaction::GainCredits(n)) => {
                    Some((1, i64::from(n)))
                }
                Some(trace7_rules::observation::Interaction::Draw(n)) => Some((2, i64::from(n))),
                _ => None,
            },
            a.ability_id,
            &a.granted_by,
            a.trigger_part
                .map(|(event, rank)| (event.map(|e| e as usize), rank)),
            a.ability_mode,
            a.dynamic_ability.map(|d| d as u8),
            (a.sub_operation, a.sub_index),
        ),
        (
            a.click_cost,
            a.credit_cost,
            a.counters_spent,
            a.pump_strength,
        ),
        (
            a.access,
            a.access_source,
            a.pick_purpose,
            a.ice_types,
            &a.mode,
            a.toll,
        ),
        (
            a.trash_grip,
            a.trash_draw,
            a.trash_pool_cost,
            a.trash_from_hq,
            a.return_grip,
        ),
        (
            a.early_answer,
            a.secondary,
            a.play_warning,
            a.card_pick,
            a.unselect,
            a.trigger,
            a.auto_break,
            a.funding_bonus,
            a.empty_purge,
            &a.run_targets,
        ),
    )
}

fn breaker(a: &Offer) -> Option<impl Ord + '_> {
    use trace7_rules::cards::ice::BreakPayment::*;
    let q = a.break_quote.as_ref()?;
    let payment = match q.rate.payment {
        Credits => (0, 0),
        Power(n) => (1, n),
        Virus(n) => (2, n),
        OncePerEncounter => (3, 0),
        TrashSelf => (4, 0),
    };
    Some((
        (
            &q.ice,
            q.full,
            q.counter_pump,
            &q.rows,
            &q.eligible,
            &q.printed,
        ),
        (
            q.limit,
            q.max,
            q.rate.exact,
            q.rate.fixed_batch,
            q.rate.per.capacity(usize::MAX),
        ),
        (payment, q.rate.clicks, q.rate.credits, q.rate.grip),
        q.pump.map(|(a, b, c, d)| (a, b, c, d.capacity(usize::MAX))),
    ))
}

/// Ordered by the identity of the offered action. Derived consequences
/// normally depend on its source, mode, row and targets. The paired audit
/// checks for distinct offers with the same identity as the rules evolve.
pub fn compare_offers(v: &Observation, a: &Offer, b: &Offer) -> Ordering {
    category(a)
        .cmp(&category(b))
        .then_with(|| slot(v, a).cmp(&slot(v, b)))
        .then_with(|| key(a).cmp(&key(b)))
        .then_with(|| breaker(a).cmp(&breaker(b)))
}

pub(super) fn choose(
    view: &Observation,
    memory: Memory,
    ctx: Context<'_>,
    replay: Option<usize>,
    ranks: Option<&mut Vec<f64>>,
) -> Result<Decision, String> {
    let menu = &view.offers;
    if menu.is_sorted_by(|a, b| compare_offers(view, a, b) != Ordering::Greater) {
        return ordered_choice(view, memory, ctx, replay, ranks);
    }
    let mut order: Vec<_> = (0..menu.len()).collect();
    order.sort_by(|&i, &j| compare_offers(view, &menu[i], &menu[j]));
    let replay = replay
        .map(|i| {
            order
                .iter()
                .position(|&original| original == i)
                .ok_or("Missing recorded offer")
        })
        .transpose()?;
    let mut sorted = view.clone();
    let mut offers = std::mem::take(&mut sorted.offers);
    sorted.offers = order
        .iter()
        .map(|&i| std::mem::take(&mut offers[i]))
        .collect();
    let mut scores = Vec::new();
    let mut d = ordered_choice(
        &sorted,
        memory,
        ctx,
        replay,
        ranks.as_ref().map(|_| &mut scores),
    )?;
    d.index = order[d.index];
    if let Some(out) = ranks {
        out.resize(scores.len(), 0.);
        for (i, score) in order.into_iter().zip(scores) {
            out[i] = score;
        }
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::pilot::Pilot;
    use trace7_rules::Side::{Corp, Runner};

    #[test]
    fn permuting_commands_preserves_choice_scores_and_replayed_plans() {
        for side in [Corp, Runner] {
            let mut p = Pilot::rig(side);
            p.roll = Some(0.95);
            for phase in [trace7_rules::Phase::Mulligan, trace7_rules::Phase::Action] {
                p.game.phase = phase;
                let mut actions = p.game.actions();
                let v = p.game.observe(side, &actions).unwrap();
                let (decision, mut scores) = ranked(&v, &p.memory, p.context()).unwrap();
                let actual = actions[decision.index].clone();
                let n = actions.len();
                assert!(n >= 2);
                actions.reverse();
                let rev = p.game.observe(side, &actions).unwrap();
                let (other, ranks) = ranked(&rev, &p.memory, p.context()).unwrap();
                scores.reverse();
                assert_eq!(ranks, scores);
                assert_eq!(actions[other.index], actual);
                assert_eq!(decision.memory, other.memory);
                assert_eq!(
                    decide(&rev, &p.memory, p.context()).unwrap().index,
                    other.index
                );
                for i in 0..n {
                    assert_eq!(
                        memory_after(&v, &p.memory, p.context(), i).unwrap(),
                        memory_after(&rev, &p.memory, p.context(), n - 1 - i).unwrap()
                    );
                }
            }
        }
    }
}
