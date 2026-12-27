//! A grouped selection is one authenticated decision, even when its last
//! card immediately opens another picker with some of the same copies.
use super::*;
use crate::native::matches::{
    Timing, board,
    events::{Events, Slots},
    perspective,
    plan::{Choice, Request},
    selective::{binding, restore},
};
use serde_json::Value;
use trace7_live::manual::Occurrence;

fn position(side: Side, corp: Value, runner: Value, rig: Value, servers: Value) -> ManualMatch {
    let mut p = json!({
        "id":"quoted","side":side.name(),"target":{"kind":"points"},"clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":10,"deck":["sure_gamble"]},
        "rig":rig,"servers":servers
    });
    for (owner, extra) in [("corp", corp), ("runner", runner)] {
        p[owner]
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
    }
    ManualMatch::from_puzzle(&p).unwrap()
}

fn step(game: &mut ManualMatch, action: Action) {
    for _ in 0..24 {
        let side = game.trusted_game().side;
        let menu = game.menu(side);
        let wanted = menu.iter().position(|a| a == &action);
        let index = wanted
            .or_else(|| menu.iter().position(|a| a == &Action::Continue))
            .unwrap_or_else(|| panic!("{action:?} in {menu:?}"));
        game.apply(side, game.revision(), index).unwrap();
        if wanted.is_some() {
            return;
        }
    }
    panic!("No {action:?} offered")
}

fn play(game: &mut ManualMatch, side: Side) {
    Timing::smart().settle(game).unwrap();
    let play = game
        .menu(side)
        .iter()
        .find(|a| matches!(a, Action::Play { .. }))
        .unwrap()
        .clone();
    game.begin_recording();
    step(game, play);
}

fn frame(game: &ManualMatch) -> Vec<u8> {
    binding(game).save_step(game, &(), None).unwrap().0
}

fn card_key(m: &Match, g: &ManualMatch, side: Side, uid: u32) -> String {
    let handle = g.trusted_game().uid(uid);
    board::menu(m, g, side)
        .into_iter()
        .find(|row| row["card"] == handle)
        .unwrap_or_else(|| panic!("missing {uid} in {:?}", g.menu(side)))["key"]
        .as_str()
        .unwrap()
        .into()
}

fn group(m: &Match, g: &ManualMatch, side: Side, first: &str, keys: &[&str]) -> Result<Choice> {
    let frame = json!({"key":format!("pick/{first}"),"pickKeys":keys});
    Request::parse(side, &frame)?.resolve(m, g, side)
}

fn submit(m: &Match, g: &mut ManualMatch, side: Side, first: &str, keys: &[&str]) -> Result<()> {
    group(m, g, side, first, keys)?.apply(g, side)
}

#[test]
fn a_private_deck_order_authenticates_each_position_across_a_reordered_restart() {
    let mut m = fixture();
    let mut g = position(
        Runner,
        json!({"deck":["offworld_office","tithe","palisade","tithe"]}),
        json!({}),
        json!([{"id":"cataloguer","counters":{"power":2}}]),
        json!([]),
    );
    step(&mut g, Action::Run("rd".into()));
    step(&mut g, Action::Answer(true));
    let mut restored = restore(&g);
    let top: Vec<_> = g
        .trusted_game()
        .corp
        .deck
        .iter()
        .take(4)
        .map(|p| p.uid)
        .collect();
    let views = [Corp, Runner].map(|side| board::view(&g, side));
    assert!(views[1].get("pickGroup").is_some());
    assert!(
        perspective::project(&views, "public")
            .unwrap()
            .get("pickGroup")
            .is_none()
    );
    assert!(views[0].get("pickHintMessage").is_none());
    let rows = board::menu(&m, &g, Runner);
    assert!(rows.iter().all(|r| r.get("card").is_none()));
    let [a, b, c, d] = [4, 2, 3, 1].map(|position| {
        rows.iter().find(|r| r["deckPosition"] == position).unwrap()["key"]
            .as_str()
            .unwrap()
    });
    m.branch += 1;
    let other = board::menu(&m, &restored, Runner);
    let stale = other.iter().find(|r| r["deckPosition"] == 1).unwrap()["key"]
        .as_str()
        .unwrap();
    m.branch -= 1;
    let before = frame(&g);
    // All three cards are individually legal. Stopping the mandatory
    // order there must fail before an authored opponent commits to it.
    let short = group(&m, &g, Runner, a, &[a, b, c]).unwrap();
    assert!(short.check_scripted(&g, Runner).is_err());
    for bad in [
        vec![a, b, c],
        vec![a, b, c, b],
        vec![a, b, c, stale],
        vec![a, b, c, d, a, b, c, d],
        vec![d, c, b, a],
    ] {
        assert!(submit(&m, &mut g, Runner, a, &bad).is_err(), "{bad:?}");
        assert_eq!(frame(&g), before);
    }
    let keys = [a, b, c, d];
    group(&m, &restored, Runner, a, &keys)
        .unwrap()
        .check_scripted(&restored, Runner)
        .unwrap();
    submit(&m, &mut g, Runner, a, &keys).unwrap();
    let deck = &g.trusted_game().corp.deck;
    assert_eq!(
        deck.iter().take(4).map(|p| p.uid).collect::<Vec<_>>(),
        [top[3], top[1], top[2], top[0]]
    );
    assert!(g.trusted_game().run.is_none());

    // The live menu is immutable. Resolve those exact signed keys in a
    // reversed copy and submit the resulting physical choices after restore.
    let mut reversed = restored.menu(Runner).to_vec();
    reversed.reverse();
    let signed = SignedMenu::sign(&m, &restored, Runner, &reversed);
    let picks = keys
        .iter()
        .map(|key| {
            let Action::Select(uid) = reversed[signed.authorize(key).unwrap()] else {
                panic!("non-card choice")
            };
            uid
        })
        .collect();
    restored
        .apply_picks(Runner, restored.revision(), picks)
        .unwrap();
    assert_eq!(frame(&g), frame(&restored));
}

#[test]
fn a_duplicate_sysop_inside_the_prefix_cannot_bypass_the_ordinary_menu() {
    use trace7_live::manual::CorpChoice;
    let m = fixture();
    let mut g = position(
        Corp,
        json!({"hand":["recruiting_trip"],"deck":[
            "marcus_batty","marcus_batty","ryon_knight","keegan_lane"
        ]}),
        json!({}),
        json!([]),
        json!([]),
    );
    let [a, duplicate, b, c] = std::array::from_fn(|i| g.trusted_game().corp.deck[i].uid);
    play(&mut g, Corp);
    step(&mut g, Action::CorpChoice(CorpChoice::Amount(3)));
    assert_eq!(g.trusted_game().picks_remaining(), Some(3));
    let mut manual = restore(&g);
    step(&mut manual, Action::Select(a));
    assert!(!manual.menu(Corp).contains(&Action::Select(duplicate)));
    step(&mut manual, Action::Select(b));
    step(&mut manual, Action::Select(c));
    let signed = SignedMenu::new(&m, &g, Corp);
    let [ak, other, bk, ck] = [a, duplicate, b, c].map(|uid| {
        let index = g
            .menu(Corp)
            .iter()
            .position(|a| *a == Action::Select(uid))
            .unwrap();
        signed.key(index)
    });
    let before = frame(&g);
    // Both prefixes used to be installed wholesale. The ordinary check
    // of the final card (or Done) cannot detect the duplicate within one.
    let picks: [&str; 3] = [&ak, &other, &bk];
    for keys in [&picks[..2], &picks[..]] {
        let invalid = group(&m, &g, Corp, &ak, keys).unwrap();
        assert!(invalid.check_scripted(&g, Corp).is_err());
        assert!(invalid.apply(&mut g, Corp).is_err());
        assert_eq!(frame(&g), before);
    }
    let valid = group(&m, &g, Corp, &ak, &[&ak, &bk, &ck]).unwrap();
    valid.check_scripted(&g, Corp).unwrap();
    valid.apply(&mut g, Corp).unwrap();
    let state = g.trusted_game();
    assert_eq!(state.corp.credits, 7);
    assert_eq!(state.corp.deck.len(), 1);
    assert_eq!(state.corp.deck[0].uid, duplicate);
    assert_eq!(
        state.corp.hand.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [a, b, c]
    );
    assert_eq!(state.random_index, manual.trusted_game().random_index);
}

#[test]
fn a_subset_of_distinct_heap_titles_keeps_the_public_shuffle_linked_to_its_play() {
    let m = fixture();
    let mut g = position(
        Runner,
        json!({}),
        json!({"hand":["harmony_ar_therapy"],"discard":["unity","cleaver","cleaver","jailbreak"]}),
        json!([]),
        json!([]),
    );
    let [unity, a, b, left] = std::array::from_fn(|i| g.trusted_game().runner.discard[i].uid);
    let event = g.trusted_game().uid(g.trusted_game().runner.hand[0].uid);
    let prior = Slots::capture(&g);
    play(&mut g, Runner);
    let mut facts = Events::capture(&g);
    facts.bind_slots(&prior);
    let mut before = [Corp, Runner].map(|seat| board::view(&g, seat));
    let links = [Corp, Runner].map(|seat| {
        facts
            .project(&g, seat, Runner, "play", &mut before[seat as usize])
            .anchors
    });
    let play = |seat: Side| {
        before[seat as usize]["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["kind"] == "play" && e["uid"] == event)
            .unwrap()
    };
    let card_action = &play(Runner)["action"];
    assert!(card_action.is_object());
    let [uk, ak, bk] = [unity, a, b].map(|uid| card_key(&m, &g, Runner, uid));
    let prior = frame(&g);
    assert!(
        group(&m, &g, Runner, &ak, &[&ak, &bk])
            .unwrap()
            .check_scripted(&g, Runner)
            .is_err()
    );
    assert!(submit(&m, &mut g, Runner, &ak, &[&ak, &bk]).is_err());
    assert_eq!(frame(&g), prior);
    let slots = Slots::capture(&g);
    g.begin_recording();
    group(&m, &g, Runner, &bk, &[&bk, &uk])
        .unwrap()
        .check_scripted(&g, Runner)
        .unwrap();
    submit(&m, &mut g, Runner, &bk, &[&bk, &uk]).unwrap();
    let runner = &g.trusted_game().runner;
    assert!(
        [unity, b]
            .iter()
            .all(|uid| runner.deck.iter().any(|p| p.uid == *uid))
    );
    assert!(
        [a, left]
            .iter()
            .all(|uid| runner.discard.iter().any(|p| p.uid == *uid))
    );
    let mut after = board::view(&g, Corp);
    let mut facts = Events::capture(&g);
    facts.bind_slots(&slots);
    facts.anchors = links;
    facts.offsets(&before);
    facts.project(&g, Corp, Runner, "select", &mut after);
    let shuffles: Vec<_> = after["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == "shuffle")
        .collect();
    assert_eq!(shuffles.len(), 1, "{after}");
    let shuffle = shuffles[0];
    assert_eq!(shuffle["side"], "runner");
    assert_eq!(shuffle["source"], "harmony_ar_therapy");
    assert_eq!(shuffle["from"], "discard");
    assert_eq!(shuffle["count"], 2);
    assert_eq!(shuffle["action"], *card_action);
    assert_eq!(
        shuffle["cause"],
        json!({"kind":"card","id":"harmony_ar_therapy","uid":event,"playEvent":play(Corp)["eventId"]})
    );
    Timing::smart().settle(&mut g).unwrap();
    assert_eq!(board::view(&g, Runner)["phase"], "action");
}

#[test]
fn a_partial_hq_group_cannot_reuse_its_keys_in_the_archives_picker() {
    let m = fixture();
    let mut g = position(
        Corp,
        json!({"hand":["simulation_reset","nico_campaign","nico_campaign","hedge_fund"],"discard":["palisade"]}),
        json!({}),
        json!([]),
        json!([]),
    );
    play(&mut g, Corp);
    assert_eq!(
        board::view(&g, Corp)["promptMessage"],
        json!({"key":"Trash up to {0} cards from HQ","args":{"0":5}})
    );
    let [a, b] = std::array::from_fn(|i| g.trusted_game().corp.hand[i].uid);
    let [ak, bk] = [a, b].map(|uid| card_key(&m, &g, Corp, uid));
    submit(&m, &mut g, Corp, &ak, &[&ak, &bk]).unwrap();
    let next = board::view(&g, Corp);
    assert_eq!(next["pickProgress"]["limit"], 2);
    assert_eq!(next["pickProgress"]["picked"], json!([]));
    assert!(
        [a, b]
            .iter()
            .all(|uid| g.trusted_game().corp.discard.iter().any(|p| p.uid == *uid))
    );
    assert_ne!(card_key(&m, &g, Corp, b), bk);
    let pending = frame(&g);
    assert!(submit(&m, &mut g, Corp, &ak, &[&ak, &bk]).is_err());
    assert_eq!(frame(&g), pending);
}

#[test]
fn an_individual_pick_and_a_group_trash_together_then_recycle_separately() {
    let m = fixture();
    let mut g = position(
        Corp,
        json!({"hand":["palisade","offworld_office","hedge_fund"]}),
        json!({}),
        json!([]),
        json!([{"id":"remote1","root":[{"id":"longevity_serum","counters":{"advancement":3}}]}]),
    );
    let [a, b] = std::array::from_fn(|i| g.trusted_game().corp.hand[i].uid);
    let serum = g.trusted_game().server("remote1").unwrap().root[0].uid;
    step(&mut g, Action::Score(serum));
    assert_eq!(
        board::view(&g, Corp)["promptMessage"],
        json!({"key":"Trash any number of cards from HQ"})
    );
    step(&mut g, Action::Select(a));
    assert!(g.trusted_game().corp.hand.iter().any(|p| p.uid == a));
    let key = card_key(&m, &g, Corp, b);
    g.begin_recording();
    submit(&m, &mut g, Corp, &key, &[&key]).unwrap();
    let state = g.trusted_game();
    assert!(
        [a, b]
            .iter()
            .all(|uid| state.corp.discard.iter().any(|p| p.uid == *uid))
    );
    let trash: Vec<_> = state
        .activity()
        .events
        .iter()
        .filter_map(|e| match e.fact {
            Occurrence::Trash { card, .. } if [a, b].contains(&card.uid) => Some(e.origin),
            _ => None,
        })
        .collect();
    assert_eq!(trash.len(), 2);
    assert_eq!(trash[0], trash[1]);
    assert!(board::view(&g, Runner).get("pickProgress").is_none());
    let key = card_key(&m, &g, Corp, b);
    submit(&m, &mut g, Corp, &key, &[&key]).unwrap();
    assert!(g.trusted_game().corp.deck.iter().any(|p| p.uid == b));
    assert!(g.trusted_game().corp.discard.iter().any(|p| p.uid == a));
}
mod pulse;
