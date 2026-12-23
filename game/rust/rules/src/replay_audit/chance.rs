//! Private evidence for a recorded chance outcome. Look up only exact
//! copies or servers in the current legal population. Nothing here chooses
//! for an actor, grants access or changes the population being sampled.
use crate::Uid;
use trace7_cards::Central;

#[derive(Default)]
pub struct Selection {
    pub hq: Option<Uid>,
    pub damage: Vec<Uid>,
    pub grip_trash: Option<Uid>,
    pub host_hq: Option<(Uid, Uid)>,
    pub rez_hq: Option<(Uid, Uid)>,
    pub place_hq: Option<Vec<Uid>>,
    pub bottom_grip: Option<Vec<Uid>>,
    pub reveal_question: Option<Uid>,
    pub mark: Option<Central>,
    /// The observed order omits the chosen print because it moved during
    /// this decision. Only a real selection can supply its physical UID.
    pub taken_after_shuffle: Option<crate::PrintId>,
}

pub(crate) fn taken_after_shuffle(card: &crate::Piece) -> bool {
    super::ACTIVE.with_borrow(|scope| {
        scope.as_ref().and_then(|x| x.chance.taken_after_shuffle) == Some(card.id)
    })
}

pub(crate) fn explicit_reveal(source: Uid) -> bool {
    super::ACTIVE
        .with_borrow(|scope| scope.as_ref().and_then(|x| x.chance.reveal_question) == Some(source))
}

/// A batch is indivisible. The random stream still advances normally,
/// even when an authenticated recording identifies every selected copy.
pub(crate) fn batch(
    hand: &[crate::Piece],
    count: usize,
    evidence: impl FnOnce(&Selection) -> &Option<Vec<Uid>>,
) -> Option<Vec<Uid>> {
    super::ACTIVE.with_borrow(|scope| {
        let wanted = evidence(&scope.as_ref()?.chance).as_ref()?;
        (wanted.len() == count
            && wanted
                .iter()
                .enumerate()
                .all(|(i, uid)| !wanted[..i].contains(uid) && hand.iter().any(|p| p.uid == *uid)))
        .then(|| wanted.clone())
    })
}

pub(crate) fn grip_trash(hand: &[crate::Piece]) -> Option<usize> {
    let wanted = super::ACTIVE.with_borrow(|scope| scope.as_ref()?.chance.grip_trash)?;
    hand.iter().position(|p| p.uid == wanted)
}

/// A receipt for a random HQ cost or attachment can identify only that
/// effect's draw. Its source and the sampled copy must both still match.
pub(crate) fn hq_for(
    source: Uid,
    hand: &[crate::Piece],
    evidence: impl FnOnce(&Selection) -> Option<(Uid, Uid)>,
) -> Option<usize> {
    let (owner, wanted) = super::ACTIVE.with_borrow(|scope| evidence(&scope.as_ref()?.chance))?;
    (source == owner).then_some(())?;
    hand.iter().position(|p| p.uid == wanted)
}

pub(crate) fn mark<'a>(candidates: impl Iterator<Item = &'a str>) -> Option<usize> {
    let wanted = super::ACTIVE.with_borrow(|scope| scope.as_ref()?.chance.mark)?;
    candidates.into_iter().position(|id| id == wanted.id())
}

pub(crate) fn hq(candidates: impl Iterator<Item = Uid>) -> Option<usize> {
    let wanted = super::ACTIVE.with_borrow(|scope| scope.as_ref()?.chance.hq)?;
    candidates.into_iter().position(|id| id == wanted)
}

pub(crate) fn damage(remaining: &[Uid]) -> Option<usize> {
    super::ACTIVE.with_borrow(|scope| {
        // The engine already removed the selected prefix from this slice
        // and any prior hit from the hand. A sibling candidate still has
        // its own original population, so there is no shared RNG cursor.
        scope
            .as_ref()?
            .chance
            .damage
            .iter()
            .find_map(|id| remaining.iter().position(|p| p == id))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{replay_audit::scoped, runner, test_support::table};
    use trace7_cards::RunnerEffect;

    #[test]
    fn an_hq_batch_is_indivisible_and_consumes_the_normal_entropy() {
        use crate::{Action, id};
        let mut initial = table();
        initial.runner.hand[0].id = id("burner").unwrap();
        let run = |evidence: Option<Vec<Uid>>| {
            let mut g = initial.clone();
            let proof = Selection {
                place_hq: evidence,
                ..Selection::default()
            };
            scoped(Default::default(), proof, || {
                let p = &g.runner.hand[0];
                g.apply(Action::Play {
                    uid: p.uid,
                    cost: p.id.card().cost.unwrap_or(0),
                })
                .unwrap();
                for _ in 0..16 {
                    if g.prompt.is_some() {
                        break;
                    }
                    g.apply(Action::Continue).unwrap();
                }
                g
            })
        };
        let ordinary = run(None);
        let [a, b, c] = ordinary.selected[..] else {
            panic!("missing HQ sample");
        };
        let outside = initial.runner.hand[1].uid;
        for bad in [vec![b, a], vec![b, b, c], vec![b, a, outside]] {
            let g = run(Some(bad));
            assert_eq!(g.selected, ordinary.selected);
            assert_eq!(g.random_index, ordinary.random_index);
        }
        let mut recorded = run(Some(vec![b, a, c]));
        assert_eq!(recorded.selected, [b, a, c]);
        assert_eq!(recorded.random_index, ordinary.random_index);
        recorded.apply(Action::Select(b)).unwrap();
        recorded.apply(Action::Answer(false)).unwrap();
        assert_eq!(recorded.corp.deck.last().unwrap().uid, b);
        assert_eq!(recorded.actions(), [Action::Select(a), Action::Select(c)]);
    }

    #[test]
    fn recorded_mark_uses_one_draw_and_cannot_retarget_an_existing_mark() {
        let mut g = table();
        let start = g.random_index;
        let source = g.runner.identity.uid;
        let mut plain = g.clone();
        let identify =
            |game: &mut crate::Game| runner::effect(game, source, RunnerEffect::IdentifyMark);
        identify(&mut plain).unwrap();
        let wanted = if plain.runner_state.mark.as_deref() == Some("hq") {
            Central::Rd
        } else {
            Central::Hq
        };
        let proof = |mark| Selection {
            mark: Some(mark),
            ..Selection::default()
        };
        scoped(Default::default(), proof(wanted), || identify(&mut g)).unwrap();
        assert_eq!(g.runner_state.mark.as_deref(), Some(wanted.id()));
        assert_eq!(g.random_index, start + 1);
        scoped(Default::default(), proof(Central::Archives), || {
            identify(&mut g)
        })
        .unwrap();
        assert_eq!(g.runner_state.mark.as_deref(), Some(wanted.id()));
        assert_eq!(g.random_index, plain.random_index);
        assert_eq!(g.random(100_000), plain.random(100_000));
    }
}
