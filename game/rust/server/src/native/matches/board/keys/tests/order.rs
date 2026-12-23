//! Deck maps and signing authority are independent inputs to a deal.
use super::*;
use crate::native::rooms::deck::opponent;
use trace7_live::manual::Binding;

const SEED: &str = "review";

fn registration(reverse: bool) -> String {
    use trace7_command::Side as Seat;
    let lists = [
        (Seat::Corp, "starter-corp"),
        (Seat::Runner, "starter-runner"),
    ]
    .map(|(side, name)| {
        let mut deck = opponent(&json!(name), side).unwrap();
        let cards = deck["cards"].take();
        let mut rows = cards
            .as_object()
            .unwrap()
            .iter()
            .map(|(id, n)| format!("{}:{n}", json!(id)))
            .collect::<Vec<_>>();
        if reverse {
            rows.reverse()
        }
        // Serialize the map in the requested order, without a generic
        // serde_json map sorting the keys a second time.
        deck["cards"] = json!("@cards");
        deck.to_string()
            .replace("\"@cards\"", &format!("{{{}}}", rows.join(",")))
    });
    format!("[{}]", lists.join(","))
}

fn opening(source: &str) -> ManualMatch {
    ManualMatch::from_decks(SEED, source.as_bytes()).unwrap()
}

fn cold(game: &ManualMatch) -> ManualMatch {
    let state = game.trusted_game();
    let binding = Binding {
        key: signing_key(),
        id: "scope",
        seed: SEED,
        formats: [&state.formats[0], &state.formats[1]],
        step: 0,
    };
    let (blob, frame) = binding.save_step(game, &(), None).unwrap();
    let mut position = Vec::new();
    game.write_position(&mut position);
    for bytes in [&blob, &position] {
        assert!(
            !bytes
                .windows(signing_key().len())
                .any(|w| w == signing_key())
        );
    }
    binding.resume_step::<()>(&frame).unwrap().0
}

fn piles(game: &ManualMatch) -> [[Vec<(String, u32)>; 2]; 2] {
    let g = game.trusted_game();
    [&g.corp, &g.runner].map(|p| {
        [&p.deck, &p.hand].map(|zone| {
            zone.iter()
                .map(|c| (c.id.name().to_owned(), c.uid))
                .collect()
        })
    })
}

#[test]
fn reversed_registrations_deal_mulligan_and_draw_the_same_copies_on_resume() {
    let mut m = fixture();
    let (first, second) = (registration(false), registration(true));
    assert_ne!(first, second);
    let mut a = opening(&first);
    let mut b = opening(&second);
    let mut restored = cold(&a);
    let fingerprint = |g: &ManualMatch| {
        let mut buf = Vec::new();
        g.write_position(&mut buf);
        buf
    };
    assert_eq!(fingerprint(&a), fingerprint(&b));
    assert_eq!(fingerprint(&a), fingerprint(&restored));
    for expected in [Action::Mulligan, Action::Mulligan, Action::Draw] {
        let mut seen = false;
        for _ in 0..25 {
            assert_eq!(piles(&a), piles(&b));
            assert_eq!(piles(&a), piles(&restored));
            let side = a.trusted_game().side;
            let menu = a.menu(side);
            let index = menu
                .iter()
                .position(|e| e == &expected)
                .or_else(|| menu.iter().position(|e| *e == Action::Continue))
                .unwrap_or_else(|| panic!("{menu:?}"));
            let chosen = menu[index].clone();
            let key = SignedMenu::new(&m, &a, side).key(index);
            for game in [&mut a, &mut b, &mut restored] {
                let i = SignedMenu::new(&m, game, side).authorize(&key).unwrap();
                game.apply(side, game.revision(), i).unwrap();
            }
            m.head += 1;
            if chosen == expected {
                seen = true;
                break;
            }
        }
        assert!(seen, "did not reach {expected:?}");
    }
    assert_eq!(piles(&a), piles(&b));
    assert_eq!(piles(&a), piles(&restored));
}

#[test]
fn a_fixed_deal_cannot_sign_a_live_keep_and_the_server_can_restore_it() {
    let m = fixture();
    let g = opening(&registration(false));
    let i = g
        .menu(Corp)
        .iter()
        .position(|a| *a == Action::Keep)
        .unwrap();
    let key = SignedMenu::new(&m, &g, Corp).key(i);
    let mut restored = cold(&g);
    let simulation = SignedMenu::sign_with(&[7; 32], &m, &restored, Corp, restored.menu(Corp));
    let signed = SignedMenu::new(&m, &restored, Corp);
    assert_eq!(signed.key(i), key);
    assert!(signed.authorize(&simulation.key(i)).is_err());
    let choice = signed.authorize(&key).unwrap();
    restored.apply(Corp, restored.revision(), choice).unwrap();
    assert_eq!(restored.trusted_game().side, Runner);
}
