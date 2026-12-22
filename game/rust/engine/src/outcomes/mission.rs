//! Story progress changes on actual score, tag and breach events. The
//! checkpoint resolves the result only after their nested reactions.
const THEFT: u8 = 1;
const RECEIPT: u8 = 2;
const TERMS: u8 = 3;
const LICENSE: u8 = 4;
const LINE: u8 = 5;
const VAULT: u8 = 6;
const CLINIC: u8 = 7;
const PHOTO: u8 = 8;
const FRAUD: u8 = 9;
const ENVELOPES: u8 = 10;
const BALLOTS: u8 = 11;
const RENEW: u8 = 12;
const SEAL: u8 = 13;
const HQ: u8 = 1;
const RD: u8 = 2;
const ARCHIVES: u8 = 3;
const REMOTE: u8 = 4;
const SCORE: u8 = 1;
const COLLECT: u8 = 2;
const BREACH: u8 = 3;
const TAG: u8 = 4;
const CHECK: u8 = 5;
const CORP: u8 = 1;
const RUNNER: u8 = 2;

#[derive(Default, Clone, Copy)]
#[repr(u8)]
enum Verdict {
    #[default]
    Continue,
    Corp,
    Runner,
    Breach,
    CorpDeadline,
    RunnerDeadline,
}

pub(super) fn resolve(words: &mut [f64]) -> bool {
    let [
        mission,
        op,
        site,
        amount,
        turn,
        serial,
        active,
        end,
        points,
        tags,
        corp_points,
        visits,
        pending,
        target,
        deadline,
        breach_limit,
        needed_sites,
        on_route,
        breaches,
        round,
        hq_turn,
        turns,
        total_tags,
        scores,
        archive_size,
    ] = words
    else {
        return false;
    };
    let (id, server, end) = (*mission as u8, *site as u8, *end as u8);
    if !(THEFT..=SEAL).contains(&id) {
        return false;
    }
    let mut visit = false;
    let mut result = Verdict::default();
    match *op as u8 {
        SCORE => match id {
            FRAUD => *scores += 1.,
            LINE if server == REMOTE && *amount > 0. => *scores += 1.,
            BALLOTS if server == REMOTE => visit = true,
            _ => {}
        },
        COLLECT => visit = id == ENVELOPES && server == REMOTE,
        BREACH => match id {
            RECEIPT if *on_route != 0. => *breaches += 1.,
            TERMS if server == RD && *round != *turn => {
                *round = *turn;
                *breaches += 1.;
            }
            LICENSE if server == HQ && *active as u8 == RUNNER => *hq_turn = *serial,
            VAULT if server == HQ => *breaches += 1.,
            CLINIC if server == RD => *breaches += 1.,
            SEAL if server == ARCHIVES => *breaches += 1.,
            PHOTO if server == ARCHIVES && *amount >= *target => *archive_size = *amount,
            RENEW if matches!(server, HQ | RD | ARCHIVES) => visit = true,
            _ => {}
        },
        TAG => *total_tags += *amount,
        CHECK if *pending != 0. => {}
        CHECK => {
            result = match id {
                THEFT if *points > 0. => Verdict::Runner,
                RECEIPT | TERMS if *breaches >= *target => Verdict::Runner,
                LICENSE
                    if end == RUNNER
                        && *hq_turn == *serial
                        && *points >= *target
                        && *tags == 0. =>
                {
                    Verdict::Runner
                }
                LINE if *scores > 0. => Verdict::Corp,
                VAULT | CLINIC | SEAL if *breaches >= *breach_limit => Verdict::Breach,
                SEAL if *corp_points >= *target => Verdict::Corp,
                SEAL if end == CORP && *turn >= *deadline => Verdict::RunnerDeadline,
                VAULT | CLINIC if end == RUNNER => {
                    *turns += 1.;
                    if *turns >= *target {
                        Verdict::Corp
                    } else {
                        Verdict::Continue
                    }
                }
                PHOTO if *archive_size >= 0. => Verdict::Runner,
                FRAUD if *total_tags >= *target && *scores > 0. => Verdict::Corp,
                ENVELOPES if *visits >= *target => Verdict::Runner,
                BALLOTS if *visits >= *target => Verdict::Corp,
                RENEW if *visits == *needed_sites && *points >= *target => Verdict::Runner,
                RENEW if end == RUNNER && *turn >= *deadline => Verdict::CorpDeadline,
                _ => Verdict::Continue,
            }
        }
        _ => return false,
    }
    *mission = f64::from(result as u8);
    *op = f64::from(visit);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_resolves_breach_before_points_and_points_before_deadline() {
        let mut words = [0.; 25];
        words[1] = CHECK.into();
        words[4] = 8.;
        words[7] = CORP.into();
        words[13] = 4.;
        words[14] = 8.;
        words[15] = 3.;
        for (breaches, points, expected) in [
            (3., 4., Verdict::Breach),
            (2., 4., Verdict::Corp),
            (2., 3., Verdict::RunnerDeadline),
        ] {
            let mut check = words;
            check[0] = SEAL.into();
            check[10] = points;
            check[18] = breaches;
            assert!(resolve(&mut check));
            assert_eq!(check[0], f64::from(expected as u8));
        }
    }

    #[test]
    fn terms_counts_r_and_d_once_per_round_and_waits_for_reactions() {
        let mut w = [0.; 25];
        w[2] = RD.into();
        w[13] = 3.;
        for round in [1., 1., 2., 3.] {
            w[0] = TERMS.into();
            w[1] = BREACH.into();
            w[4] = round;
            assert!(resolve(&mut w));
        }
        assert_eq!(w[18], 3.);
        for pending in [1., 0.] {
            w[0] = TERMS.into();
            w[1] = CHECK.into();
            w[12] = pending;
            assert!(resolve(&mut w));
            assert_eq!(
                w[0],
                if pending == 1. {
                    0.
                } else {
                    f64::from(Verdict::Runner as u8)
                }
            );
        }
    }
}
