use super::*;

fn position() -> Board {
    Board::open(json!({
        "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":6,"hand":["hedge_fund"],"deck":["behold","hedge_fund","offworld_office","hedge_fund"],"scored":["offworld_office"],"discard":["palisade"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":3,"hand":["physarum_entangler"],"deck":["sure_gamble","physarum_entangler"],"scored":["offworld_office"]},
        "servers":[{"id":"hq","ice":[{"id":"palisade","rezzed":false}]},{"id":"remote1","root":["nico_campaign"]}]
    }))
}

#[test]
fn both_scores_and_a_set_aside_card_are_outside_rd_until_the_card_returns() {
    let mut b = position();
    for owner in [Corp, Runner] {
        let v = frame(&b, owner);
        for seat in ["corp", "runner"] {
            assert_eq!(v[seat]["scored"][0]["id"], "offworld_office");
        }
        assert_ne!(
            v["corp"]["scored"][0]["uid"],
            v["runner"]["scored"][0]["uid"]
        );
    }
    let initial = ids(&b.game.corp.deck);
    let card = b.game.corp.deck.remove(0);
    assert_eq!(card.id.name(), "behold");
    b.game.corp.resolving.push(card);
    let v = frame(&b, Corp);
    assert_eq!(v["corp"]["deck"], 3);
    assert_eq!(v["corp"]["other"][0]["id"], "behold");
    assert_eq!(v["corp"]["other"][0]["otherZone"], "aside");
    b.game.corp.deck.push(b.game.corp.resolving.pop().unwrap());
    b.game.shuffle(Corp);
    let v = frame(&b, Corp);
    assert_eq!(v["corp"]["deck"], 4);
    assert_eq!(v["corp"]["other"], json!([]));
    assert!(initial.iter().all(|uid| has(&b.game.corp.deck, *uid)));
}

#[test]
fn a_trojan_remains_visible_on_concealed_ice_even_with_an_empty_grip() {
    let mut b = position();
    let ice = b.game.server("hq").unwrap().ice[0].uid;
    let uid = b.game.runner.hand[0].uid;
    crate::runner::install_free(&mut b.game, uid).unwrap();
    settle(&mut b);
    if !installed(&b, uid) {
        select(&mut b, ice);
    }
    for side in [Corp, Runner] {
        let host = face(&b, side, ice);
        assert_eq!(host["id"].is_null(), side == Runner);
        assert_eq!(host["hosted"][0]["id"], "physarum_entangler");
        assert_eq!(host["hosted"][0]["uid"], b.game.uid(uid));
        let v = frame(&b, side);
        assert_eq!(v["runner"]["hand"], json!([]));
        assert_eq!(v["runner"]["deck"], 2);
        assert!(v.get("decklist").is_none());
    }
    assert!(
        b.game
            .runner
            .deck
            .iter()
            .any(|p| p.id.name() == "physarum_entangler" && p.uid != uid)
    );
}

#[test]
fn a_trap_encountered_in_rd_stays_in_place_while_the_corp_decides() {
    let mut b = position();
    let top = b.game.corp.deck[0].uid;
    b.run("rd");
    roots::through(&mut b, |b| {
        b.game.side == Corp && frame(b, Corp)["focus"]["id"] == "behold"
    });
    assert_eq!(b.game.corp.deck.len(), 4);
    assert_eq!(b.game.corp.deck[0].uid, top);
    assert_eq!(frame(&b, Corp)["corp"]["deck"], 4);
    let other = frame(&b, Runner);
    assert!(other.get("decklist").is_none());
    assert!(!other.to_string().contains(&b.game.uid(top)));
}

#[test]
fn public_locations_change_at_rez_derez_resolution_and_removal() {
    let mut b = position();
    let remote = b.game.server("remote1").unwrap().root[0].uid;
    let ice = b.game.server("hq").unwrap().ice[0].uid;
    for uid in [remote, ice] {
        assert!(face(&b, Runner, uid).get("id").is_none());
    }
    b.game.rez(ice, 0).unwrap();
    assert_eq!(face(&b, Runner, ice)["id"], "palisade");
    b.game.derez(ice).unwrap();
    assert!(face(&b, Runner, ice).get("id").is_none());
    let hedge = b.game.corp.hand[0].uid;
    assert!(
        !frame(&b, Runner)["corp"]["hand"]
            .to_string()
            .contains("hedge_fund")
    );
    b.game.corp.resolving.push(b.game.corp.hand.remove(0));
    b.game.runner_state.held_install.push(hedge);
    assert_eq!(face(&b, Runner, hedge)["otherZone"], "aside");
    b.game.runner_state.held_install.clear();
    assert_eq!(face(&b, Runner, hedge)["otherZone"], "resolving");
    b.game
        .corp
        .removed
        .push(b.game.corp.resolving.pop().unwrap());
    assert_eq!(face(&b, Runner, hedge)["id"], "hedge_fund");
    assert_eq!(face(&b, Runner, hedge)["otherZone"], "removed");
}
