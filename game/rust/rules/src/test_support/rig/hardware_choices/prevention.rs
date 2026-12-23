//! A prevention decision always checks the decline as well as the spend.
use super::*;

// hardware:forger,recon_drone
#[test]
fn a_paid_snare_allows_tag_prevention_and_paid_access_damage_prevention() {
    for stop in [true, false] {
        let b = scenario(
            "forger",
            json!({"hq":["snare"]}),
            &[Run("hq"), Answer(true), Answer(stop)],
        );
        assert_eq!(installed(&b, "forger").is_some(), !stop);
        let b = scenario(
            "recon_drone",
            json!({"hq":["snare"]}),
            &[Run("hq"), Answer(true), Prevent(usize::from(stop))],
        );
        assert_eq!(b.game.runner.credits, 30 - i16::from(stop));
    }
}

// hardware:airbladex_jsrf_ed responds to net damage,feedback_filter responds to net damage,ramujan_reliant_550_bmi responds to net damage
#[test]
fn each_amount_can_save_a_card_or_accept_all_three_net_damage() {
    for print in [
        "airbladex_jsrf_ed",
        "feedback_filter",
        "ramujan_reliant_550_bmi",
    ] {
        let slot = if print == "airbladex_jsrf_ed" {
            json!({"id":print,"counters":{"power":3}})
        } else {
            json!(print)
        };
        for amount in [0, 1] {
            let b = scenario(print, katana(slot.clone()), &[Run("hq"), Prevent(amount)]);
            assert_eq!(b.game.runner.hand.len(), 1 + amount);
        }
    }
}

fn katana(slot: Value) -> Value {
    json!({"ice":["neural_katana"],"hand":["corroder","diesel","mimic","sure_gamble"],"rig":[slot,"bookmark"]})
}

// hardware:heartbeat responds to net damage,monolith responds to net damage,buffer_drive responds to net damage
#[test]
fn trashing_as_a_cost_is_distinct_from_damage_loss_and_recovery() {
    for yes in [true, false] {
        let b = scenario(
            "heartbeat",
            katana(json!("heartbeat")),
            &[Run("hq"), Answer(yes)],
        );
        assert_eq!(b.game.runner.hand.len(), 1 + usize::from(yes));
        let (b, events) = record(
            "monolith",
            katana(json!("monolith")),
            &[Run("hq"), Answer(yes)],
        );
        let (amount, lost) = events
            .iter()
            .find_map(|e| match e {
                Occurrence::Damage { amount, lost, .. } => Some((*amount, lost)),
                _ => None,
            })
            .unwrap();
        assert_eq!(amount, 3 - usize::from(yes));
        assert_eq!(b.game.runner.hand.len(), 1);
        if yes {
            let paid = b
                .game
                .runner
                .discard
                .iter()
                .filter(|p| !lost.iter().any(|card| card.uid == p.uid))
                .map(|p| p.id.card().kind)
                .collect::<Vec<_>>();
            assert_eq!(paid, [crate::Kind::Program]);
        }
        let b = scenario(
            "buffer_drive",
            katana(json!("buffer_drive")),
            &[Run("hq"), Take(yes)],
        );
        assert_eq!(b.game.runner.deck.len(), DECK.len() + usize::from(yes));
    }
}

// hardware:plascrete_carapace
#[test]
fn the_corp_operation_can_spend_one_prevention_counter_or_none() {
    for n in [0, 1] {
        let b = scenario(
            "plascrete_carapace",
            json!({"rig":[{"id":"plascrete_carapace","counters":{"power":3}}],"tags":1,"hand":&DECK[..5],"hq":["scorched_earth"],"preceding":true}),
            &[Play("scorched_earth"), Prevent(n)],
        );
        assert_eq!(b.game.runner.hand.len(), 1 + n);
    }
}
