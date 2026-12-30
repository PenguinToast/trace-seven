//! Exercise the setup horizon through the legal menu. Grip size and
//! publicly counted cards constrain routes, even on unseen draws.
use super::*;
use trace7_rules::{Side::Runner, id};

fn wall(clicks: u8, credits: i16, stack: &str) -> Game {
    board(serde_json::json!({
        "id":"cover-and-break","side":"runner","clicks":clicks,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
            "deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":credits,
            "hand":["unity","smartware_distributor","telework_contract"],"deck":[stack]},
        "servers":[{"id":"remote1","ice":["whitespace","whitespace"],
            "root":[{"id":"project_beale","counters":{"advancement":1}}]}]
    }))
}

fn plan(g: &Game, list: &List) -> Option<&'static str> {
    let v = g.observe(Runner, &g.actions()).unwrap();
    let mut memory = Memory::default();
    memory.knowledge.observe(&v, ARCHITECT, true);
    let seat = Seat::new(&v, &memory, listed(list));
    let action = seat.contest_server(None, &crate::Menu::default())?;
    let offer = &v.offers[action];
    Some(offer.id.map_or(offer.kind.key(), |p| p.name()))
}

#[test]
fn bank_draw_and_install_before_contesting_a_scoring_remote() {
    let list = List::from([
        (id("project_beale").unwrap(), 3),
        (id("whitespace").unwrap(), 2),
        (id("urtica_cipher").unwrap(), 1),
    ]);
    // Two stops cost four credits after installing Unity. Stealing
    // through an advanced Cipher bluff needs three cards after install.
    for top in ["sure_gamble", "cleaver"] {
        assert_eq!(plan(&wall(4, 6, top), &list), Some("credit"));
        assert_eq!(plan(&wall(3, 6, top), &list), None);
        assert_eq!(plan(&wall(3, 7, top), &list), Some("draw"));
        assert_eq!(plan(&wall(4, 5, top), &list), None);
    }
}

#[test]
fn draw_cover_for_the_event_then_take_a_payout_without_spending_a_card() {
    // Keep five cards for Overclock and a potential four-damage access.
    // A larger cash event costs a card. Whitespace drains only the pool,
    // so temporary credits still cover the unrezzed outer layer.
    let list = List::from([
        (id("offworld_office").unwrap(), 3),
        (id("send_a_message").unwrap(), 2),
        (id("urtica_cipher").unwrap(), 1),
        (id("whitespace").unwrap(), 2),
        (id("funhouse").unwrap(), 2),
        (id("palisade").unwrap(), 3),
        (id("diviner").unwrap(), 2),
        (id("karuna").unwrap(), 2),
        (id("tithe").unwrap(), 1),
        (id("bran_1_0").unwrap(), 2),
    ]);
    for guard in ["karuna", "palisade"] {
        let mut g = board(serde_json::json!({
            "id":"temporary-reserve","side":"runner","clicks":3,"target":{"kind":"points"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":7,
                "deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":9,
                "hand":["conduit","cleaver","overclock","pennyshaver"],
                "deck":["sure_gamble","sure_gamble"]},
            "rig":[{"id":"telework_contract","counters":{"credit":3}},"carmen"],
            "servers":[{"id":"remote1","ice":["whitespace",{"id":guard,"rezzed":false}],
                "root":[{"id":"offworld_office","counters":{"advancement":2}}]}]
        }));
        assert_eq!(plan(&g, &list), Some("draw"));
        g.apply(Action::Draw).unwrap();
        for _ in 0..4 {
            if g.actions().contains(&Action::Run("remote1".into())) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(plan(&g, &list), Some("telework_contract"));
    }
}
