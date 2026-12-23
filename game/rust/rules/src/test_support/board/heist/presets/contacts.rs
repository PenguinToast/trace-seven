//! A contract changes its own site, not the whole deck or free equipment.
use super::*;
use trace7_heist::{Payload, System};

#[test]
fn the_contact_card_is_available_on_a_future_loan_only() {
    for (contact, card) in [
        (Contact::Courier, "virtuoso"),
        (Contact::Technician, "window_of_opportunity"),
        (Contact::Dockworker, "pennyshaver"),
        (Contact::Fence, "eye_for_an_eye"),
    ] {
        let card = id(card).unwrap();
        let h = at(7, STARTER, 3, contact.job(), Some(contact));
        let target = h.route.current().unwrap().prize().unwrap().lane;
        assert_ne!(target, "remote1");
        let after = next(h, Outcome::Stolen, None);
        assert!(
            !after
                .loadout
                .choices(&after.route)
                .unwrap()
                .cards
                .contains(&card)
        );
        let mut later = at(8, STARTER, 3, contact.job(), Some(contact));
        later.loadout.lender = Some(contact);
        let mut slots = presets(&later)[0];
        slots.rotate_right(1);
        slots[0] = card;
        approved(&later, slots);
        assert!(!legal(&first(8, STARTER, 3), &slots));
        let finished = hq(next(later, Outcome::Stolen, None));
        assert!(
            finished
                .route
                .sites
                .iter()
                .any(|s| s.contract == Some(contact) && s.result == Some(Outcome::Stolen))
        );
    }
}

#[test]
fn neither_a_sale_nor_publication_places_a_system_at_headquarters() {
    let h = at(5, STARTER, 1, Job::Evidence, None);
    let project = h.route.current().unwrap();
    assert!(project.audit);
    assert!(project.prize().is_none());
    for payload in [Payload::Sell, Payload::Publish] {
        let mut h = h.clone();
        h.payload = Some(payload);
        let end = hq(next(h, Outcome::Stolen, None));
        let [corp, runner] = end.route.control();
        assert!(runner.is_empty());
        assert!(!corp.contains(&project.system));
        assert_eq!(end.payload, Some(payload));
    }
}

#[test]
fn relay_copies_the_hq_guard_and_second_job_contracts_preserve_the_loadout() {
    assert_eq!(
        at(6, "swift", 1, Job::Warehouse, None)
            .route
            .current()
            .unwrap()
            .system,
        System::Probe
    );
    for runner in [Pilot::Criminal, Pilot::Anarch, Pilot::Shaper] {
        let mut relay = at(6, "swift", 1, Job::Relay, Some(Contact::Dockworker));
        relay.loadout.runner = runner;
        let setup = deal(&relay, "matching-guards").setup;
        let ice = |lane: &str| {
            setup
                .servers
                .iter()
                .find(|s| s.id == lane)
                .unwrap()
                .ice
                .clone()
        };
        assert_eq!(ice("hq"), ice("archives"));
        assert_ne!(ice("hq"), ice("rd"));
        for contact in [Contact::Courier, Contact::Technician] {
            let target = contact.job();
            let prior = PREP
                .into_iter()
                .filter_map(|j| Route::deal(4, None, id("swift").unwrap(), Some(contact), j).ok())
                .find(|route| route.next().iter().any(|s| s.job == target))
                .unwrap();
            let loot = prior.current().unwrap().loot;
            let mut h = next(opening(prior, "swift", 1), Outcome::Off, Some(target));
            h.loadout.runner = runner;
            assert_eq!(h.route.current().unwrap().contract, Some(contact));
            let d = deal(&h, "second");
            assert_eq!(
                d.setup.runner.hand,
                [h.loadout.signature, h.loadout.preset(target).unwrap()[0]]
            );
            assert!(d.runner.cards[&loot] >= 2);
            assert_eq!(
                d.setup.runner.credits,
                if target == Job::Warehouse { 5 } else { 7 }
            );
        }
    }
}
