use super::*;
use Outcome::{Lost, Off, Stolen};
use trace7_catalog::Side::{Corp, Runner};

#[test]
fn security_four_finals_grant_each_stolen_system_except_audited_or_scored_sites() {
    let start = first(4, STARTER, 4);
    let prize = start.route.current().unwrap().system;
    let second = next(start, Stolen, None);
    assert!(second.overdrive_rewards(Runner, false).is_empty());
    let other = second.route.current().unwrap().system;
    let mut finale = hq(next(second.clone(), Off, None));
    assert_eq!(finale.overdrive_rewards(Runner, false), [prize]);
    assert!(finale.overdrive_rewards(Corp, false).is_empty());
    assert!(finale.overdrive_rewards(Runner, true).is_empty());
    for security in 1..=3 {
        finale.security = security;
        assert!(finale.overdrive_rewards(Runner, false).is_empty());
    }
    let both = hq(next(second, Stolen, None));
    assert_eq!(both.overdrive_rewards(Runner, false), [prize, other]);
    for audit in [false, true] {
        let mut final_attempt = both.clone();
        let site = final_attempt
            .route
            .sites
            .iter_mut()
            .find(|s| s.system == prize)
            .unwrap();
        if audit {
            site.audit = true;
        } else {
            site.result = Some(Outcome::Scored);
        }
        assert_eq!(final_attempt.overdrive_rewards(Runner, false), [other]);
    }
}

#[test]
fn a_floodplain_victory_without_hardware_grants_the_skipped_upgrade_on_the_connected_bank() {
    let start = first(5, STARTER, 4);
    let choices = start.route.next();
    assert_eq!(choices.len(), 2);
    for approach in choices {
        let second = next(start.clone(), Lost, Some(approach.job));
        let gate = second
            .route
            .next()
            .into_iter()
            .find(|s| s.job != Job::Sluice)
            .unwrap()
            .system;
        let third = next(second, Lost, Some(Job::Sluice));
        let finale = next(third, Lost, None);
        assert_eq!(finale.overdrive_rewards(Runner, false), [gate]);
    }
}
