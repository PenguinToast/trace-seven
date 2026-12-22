use super::Result;

const REZ: u32 = 1;
const SCORE: u32 = 2;
const MOVEMENT: u32 = 4;

pub(super) fn priority(words: &mut [f64]) -> Result {
    let [stop, corp_turn, displaced, flags] = words else {
        return Err(());
    };
    // Keep the actual stop separate from the phase reported to cards.
    // Moving inward still permits rez. A displaced approach keeps that
    // permission but cannot be used to rez the ice previously approached.
    let window = match *stop as u32 {
        1 | 2 => REZ | if *corp_turn != 0. { SCORE } else { 0 }, // start, response
        3 => 0,                                                  // encounter
        4 => MOVEMENT,                                           // movement before jack out
        5 => REZ | MOVEMENT,                                     // moving inward
        6 => REZ,                                                // remaining paid windows
        _ => return Err(()),
    };
    *flags = f64::from(window | if *displaced != 0. { MOVEMENT } else { 0 });
    Ok(())
}

pub(super) fn rez(words: &mut [f64]) -> Result {
    let [ice, as_non_ice, approach, same_ice, window, reason] = words else {
        return Err(());
    };
    *reason = if *ice != 0. && *as_non_ice == 0. && (*approach == 0. || *same_ice == 0.) {
        1.
    } else if *window == 0. {
        2.
    } else {
        0.
    };
    Ok(())
}

// A shortcut is a promise about one printed ability and its local debit.
// A granted mode or a live shared virus pool must go through review.
pub(super) fn shortcut(words: &mut [f64]) -> Result {
    let [
        granted,
        shared,
        printed,
        priced,
        ability,
        count,
        warning,
        mode,
        order,
        kind,
    ] = words
    else {
        return Err(());
    };
    *kind = if *granted != 0. || *shared != 0. {
        0.
    } else if *printed != 0. {
        1.
    } else if *priced != 0.
        && *ability != 0.
        && *count == 1.
        && *warning == 0.
        && *mode == 0.
        && *order == 0.
    {
        2.
    } else {
        0.
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_inward_movement_allows_rezzing_and_neither_permits_scoring() {
        for (stop, expected) in [(4., MOVEMENT), (5., MOVEMENT | REZ)] {
            let mut words = [stop, 1., 0., 0.];
            priority(&mut words).unwrap();
            assert_eq!(words[3] as u32, expected);
        }
    }

    #[test]
    fn an_explicit_shortcut_never_bypasses_a_shared_virus_payment() {
        let mut words = [0., 1., 1., 1., 1., 1., 0., 0., 0., 0.];
        shortcut(&mut words).unwrap();
        assert_eq!(words[9], 0.);
        words[1] = 0.;
        shortcut(&mut words).unwrap();
        assert_eq!(words[9], 1.);
    }
}
