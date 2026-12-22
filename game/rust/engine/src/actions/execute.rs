//! A basic action first commits its own click cost. Install, play and run
//! then enter their existing transactions. Other payments may suspend, so
//! advancement and tag changes are never applied in the initial step.
use super::Result;

#[derive(Clone, Copy)]
enum Action {
    Credit,
    Draw,
    Play,
    Run,
    RemoveTag,
    Advance,
    Trash,
    Purge,
}

#[repr(u8)]
enum Effect {
    Gain,
    Draw,
    Play,
    Run,
    PayTag,
    PayAdvance,
    PayTrash,
    Purge,
}

struct State {
    runner: bool,
    clicks: f64,
    deck: f64,
    draw_limit: f64,
    tags: f64,
}

struct Step {
    spend: f64,
    effect: Effect,
    amount: f64,
}

impl Action {
    fn from_number(id: f64) -> Option<Self> {
        Some(match id {
            1. => Self::Credit,
            2. => Self::Draw,
            3. => Self::Play,
            4. => Self::Run,
            5. => Self::RemoveTag,
            6. => Self::Advance,
            7. => Self::Trash,
            8. => Self::Purge,
            _ => return None,
        })
    }

    fn start(self, state: State, quoted: f64, price: f64, bonus: f64) -> Option<Step> {
        if quoted.fract() != 0. || quoted < 1. || quoted > state.clicks {
            return None;
        }
        let (spend, effect, amount) = match self {
            Self::Credit => (1., Effect::Gain, 1.),
            Self::Draw if state.deck > 0. && (!state.runner || state.draw_limit > 0.) => {
                (1., Effect::Draw, 1. + bonus)
            }
            Self::Play => (quoted, Effect::Play, 0.),
            // The run transaction handles its own toll later.
            Self::Run if state.runner => (1., Effect::Run, 0.),
            Self::RemoveTag if state.runner && state.tags > 0. => (1., Effect::PayTag, price),
            Self::Advance if !state.runner => (1., Effect::PayAdvance, 1.),
            Self::Trash if !state.runner => (1., Effect::PayTrash, price),
            Self::Purge if !state.runner => (3., Effect::Purge, 0.),
            _ => return None,
        };
        if (!matches!(self, Self::Run) && spend != quoted) || amount < 0. || amount.fract() != 0. {
            return None;
        }
        Some(Step {
            spend,
            effect,
            amount,
        })
    }
}

pub(super) fn start(words: &mut [f64]) -> Result {
    let [
        kind,
        runner,
        clicks,
        quoted,
        price,
        deck,
        draw_limit,
        tags,
        bonus,
        draws,
        corp_draws,
        track_corp,
        effect,
        amount,
    ] = words
    else {
        return Err(());
    };
    let action = Action::from_number(*kind).ok_or(())?;
    let state = State {
        runner: *runner != 0.,
        clicks: *clicks,
        deck: *deck,
        draw_limit: *draw_limit,
        tags: *tags,
    };
    let Some(step) = action.start(state, *quoted, *price, *bonus) else {
        *effect = -1.;
        return Ok(());
    };
    *quoted = step.spend;
    *effect = f64::from(step.effect as u8);
    *amount = step.amount;
    if matches!(action, Action::Draw) {
        *draws += 1.;
        *corp_draws = if *runner == 0. && *track_corp != 0. {
            *corp_draws + 1.
        } else {
            0.
        };
    }
    Ok(())
}

// After a funding interruption, advancement belongs to the selected card
// even if placement no longer qualifies for a root reward.
pub(super) fn advancement(words: &mut [f64]) -> Result {
    let [
        balance,
        amount,
        installed,
        server,
        hosted,
        ice,
        already,
        observes,
        placement,
        reward,
    ] = words
    else {
        return Err(());
    };
    *balance += *amount;
    *placement = f64::from(*amount > 0. && *installed != 0.);
    *reward = f64::from(
        *placement != 0.
            && *server != 0.
            && *hosted == 0.
            && *ice == 0.
            && *already == 0.
            && *observes != 0.,
    );
    Ok(())
}

// One ordered report covers all installed cards and both identities.
// The empty purge still opens its reaction window.
pub(super) fn purge(words: &mut [f64]) -> Result {
    let [total, rows @ ..] = words else {
        return Err(());
    };
    let (rows, tail) = rows.as_chunks_mut::<2>();
    if !tail.is_empty() {
        return Err(());
    }
    *total = 0.;
    for [balance, protected] in rows {
        let keep = f64::from(*protected != 0. && *balance > 0.);
        let removed = (*balance - keep).max(0.);
        *total += removed;
        *balance -= removed;
        *protected = removed;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn player(runner: bool, clicks: f64) -> State {
        State {
            runner,
            clicks,
            deck: 2.,
            draw_limit: 1.,
            tags: 1.,
        }
    }

    #[test]
    fn basic_run_checks_the_total_toll_but_only_charges_the_initial_click() {
        assert!(Action::Run.start(player(true, 1.), 2., 0., 0.).is_none());
        let run = Action::Run.start(player(true, 2.), 2., 0., 0.).unwrap();
        assert_eq!(run.spend, 1.);
        assert!(matches!(run.effect, Effect::Run));
        assert_eq!(
            Action::Play
                .start(player(true, 2.), 2., 0., 0.)
                .unwrap()
                .spend,
            2.
        );
    }

    #[test]
    fn basic_actions_reject_wrong_seat_insufficient_clicks_and_stale_tags() {
        assert!(
            Action::Advance
                .start(player(true, 2.), 1., 1., 0.)
                .is_none()
        );
        assert!(Action::Purge.start(player(false, 2.), 3., 0., 0.).is_none());
        let mut runner = player(true, 1.);
        runner.tags = 0.;
        assert!(Action::RemoveTag.start(runner, 1., 2., 0.).is_none());
    }

    #[test]
    fn purge_leaves_one_protected_virus_per_hosted_card() {
        let mut words = [0., 4., 1., 1., 1., 2., 0., 0., 1.];
        purge(&mut words).unwrap();
        assert_eq!(words, [5., 1., 3., 1., 0., 0., 2., 0., 0.]);
    }
}
