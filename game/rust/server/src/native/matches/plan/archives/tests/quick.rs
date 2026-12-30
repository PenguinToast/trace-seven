//! Exercise the signed order reader and follow-up selections over the same
//! player menus the network handler uses. Keep physical copy IDs private.
use super::declines::{accesses, resume};
use super::*;

struct Trial {
    m: Match,
    game: ManualMatch,
    timing: Timing,
    pile: Vec<u32>,
    rig: Vec<u32>,
    count: usize,
}

fn trial(tools: &[&str], pile: &[&str], setup: impl FnOnce(&mut Value)) -> Trial {
    let m = match_record();
    let mut position = json!({
        "id":"quick","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
            "hand":["ice_wall","ice_wall","hedge_fund","hedge_fund","hedge_fund"],
            "deck":["hedge_fund"],"discard":pile},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "hand":["sure_gamble"], "deck":["sure_gamble","diesel","corroder"]},
        "rig":tools,"servers":[{"id":"archives"}]
    });
    setup(&mut position);
    // Use the layout builder without a puzzle objective. Ordinary games
    // allow Smart to use a representative for equivalent trigger sources.
    let mut layout = ManualMatch::from_puzzle(&position)
        .unwrap()
        .trusted_game()
        .clone();
    layout.objective = None;
    let mut game = ManualMatch::opened(layout);
    let timing = Timing::puzzle(&position).unwrap();
    timing.configure(&mut game);
    let g = game.trusted_game();
    let rig: Vec<_> = g.rig.iter().map(|p| p.uid).collect();
    let pile = g.corp.discard.iter().map(|p| p.uid).collect();
    for _ in 0..40 {
        let g = game.trusted_game();
        let side = g.side;
        let actions = board::menu(&m, &game, side);
        if side == Runner && actions.iter().any(|a| a["pickPurpose"] == "access") {
            return Trial {
                m,
                game,
                timing,
                pile,
                rig,
                count: 0,
            };
        }
        let i = actions
            .iter()
            .position(|a| a["id"] == "immolation_script" && a["kind"] == "play")
            .or_else(|| {
                actions
                    .iter()
                    .position(|a| a["kind"] == "run" && a["server"] == "archives")
            })
            .or_else(|| actions.iter().position(|a| a["kind"] == "continue"))
            .or_else(|| actions.iter().position(|a| a["answer"] == false))
            .or_else(|| actions.iter().position(|a| a["card"] == g.uid(rig[0])))
            .unwrap_or_else(|| panic!("missing access in {actions:?}"));
        Request::parse(side, &json!({"key":actions[i]["key"]}))
            .unwrap()
            .resolve(&m, &game, side)
            .unwrap()
            .apply(&mut game, side)
            .unwrap();
    }
    panic!("did not reach access")
}

fn simple(tools: &[&str], pile: &[&str]) -> Trial {
    trial(tools, pile, |_| {})
}

impl Trial {
    fn g(&self) -> &Game {
        self.game.trusted_game()
    }
    fn menu(&self) -> Vec<Value> {
        board::menu(&self.m, &self.game, self.g().side)
    }
    fn row(&self, slot: usize) -> Value {
        let target = self.g().uid(self.pile[slot]);
        let menu = self.menu();
        menu.iter()
            .find(|a| a["pickPurpose"] == "access" && a["card"] == target)
            .unwrap_or_else(|| panic!("missing {slot} in {menu:?}"))
            .clone()
    }
    fn source(&self, slot: usize) -> String {
        self.g().uid(self.rig[slot])
    }
    fn picks(&self, entries: &[(usize, Option<usize>)]) -> Value {
        let picks: Vec<_> = entries
            .iter()
            .map(|&(target, source)| {
                let mut p = json!({"key":self.row(target)["key"]});
                if let Some(i) = source {
                    p["source"] = self.source(i).into();
                }
                p
            })
            .collect();
        json!({"quote":quote(&self.m,&self.game),"picks":picks})
    }
    fn play(&mut self, entries: &[(usize, Option<usize>)]) -> Vec<u32> {
        let order = self.picks(entries);
        let mut seq = sequence(&self.m, &self.game, &order).unwrap();
        let mut selected = Vec::new();
        for _ in 0..80 {
            let Some(i) = seq.next(&self.game) else {
                return selected;
            };
            if let Action::Encounter(RunChoice::Archives(id)) = self.game.menu(Runner)[i] {
                selected.push(id);
            }
            self.game.begin_recording();
            self.game.apply(Runner, self.game.revision(), i).unwrap();
            self.timing.settle(&mut self.game).unwrap();
            self.count += accesses(&self.game);
        }
        panic!("quick-access sequence did not terminate")
    }
    fn reject(&self, plan: &Value) {
        assert!(sequence(&self.m, &self.game, plan).is_err(), "{plan}");
    }
    #[track_caller]
    fn choose(&mut self, test: impl Fn(&Value) -> bool) {
        let seat = self.g().side;
        let menu = self.menu();
        let move_key = menu
            .iter()
            .find(|a| test(a))
            .unwrap_or_else(|| panic!("missing choice in {menu:?}"));
        self.game.begin_recording();
        Request::parse(seat, &json!({"key":move_key["key"]}))
            .unwrap()
            .resolve(&self.m, &self.game, seat)
            .unwrap()
            .apply(&mut self.game, seat)
            .unwrap();
        self.timing.settle(&mut self.game).unwrap();
        self.count += accesses(&self.game);
    }
    fn tools(&self, slot: usize) -> Vec<Value> {
        self.row(slot)["archives"]["tools"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn tool_uids(&self, slot: usize) -> Vec<Value> {
        self.tools(slot)
            .into_iter()
            .map(|a| a["uid"].clone())
            .collect()
    }
    fn hosted(&self, slot: usize) -> Vec<u32> {
        self.g()
            .hosted
            .iter()
            .filter(|p| p.host == Some(self.rig[slot]))
            .map(|p| p.uid)
            .collect()
    }
    fn discarded(&self, slot: usize) -> bool {
        self.g()
            .corp
            .discard
            .iter()
            .any(|p| p.uid == self.pile[slot])
    }
    fn removed(&self, slot: usize) -> bool {
        self.g()
            .corp
            .removed
            .iter()
            .any(|p| p.uid == self.pile[slot])
    }
    fn scored(&self) -> Vec<u32> {
        self.g().runner.scored.iter().map(|p| p.uid).collect()
    }
    fn remaining(&self) -> Vec<u32> {
        self.game
            .menu(Runner)
            .iter()
            .filter_map(|a| match a {
                Action::Encounter(RunChoice::Archives(id)) => Some(*id),
                _ => None,
            })
            .collect()
    }
}

// archivesQuick:24
#[test]
fn physical_copies_are_removed_hosted_or_accessed_in_exact_order() {
    let mut b = simple(
        &["archives_interface", "archives_interface", "heliamphora"],
        &[
            "hedge_fund",
            "hedge_fund",
            "hedge_fund",
            "project_atlas",
            "offworld_office",
        ],
    );
    let order = b.play(&[(1, Some(1)), (2, None), (0, Some(2))]);
    assert_eq!(order, [b.pile[1], b.pile[2], b.pile[0]]);
    assert_eq!(b.hosted(2), [b.pile[0]]);
    assert!(b.removed(1) && b.discarded(2));
    assert_eq!(b.count, 1);
    assert_eq!(b.g().runner.points, 0);
    assert_eq!(b.tool_uids(3), [b.source(0)]);
    let mut left = b.remaining();
    left.sort_unstable();
    let mut expected = b.pile[3..].to_vec();
    expected.sort_unstable();
    assert_eq!(left, expected);
}

// archivesQuick:39
#[test]
fn cupellation_and_film_critic_price_and_host_different_kinds_of_cards() {
    let mut b = simple(
        &["cupellation", "cupellation", "film_critic"],
        &[
            "hedge_fund",
            "hedge_fund",
            "bellona",
            "offworld_office",
            "project_atlas",
        ],
    );
    assert_eq!(
        b.tools(1).iter().find(|t| t["uid"] == b.source(1)).unwrap()["price"],
        1
    );
    assert!(!b.tools(2).iter().any(|t| t["id"] == "cupellation"));
    assert!(!b.tools(1).iter().any(|t| t["uid"] == b.source(2)));
    b.play(&[(1, Some(1)), (2, Some(2))]);
    assert_eq!(b.hosted(1), [b.pile[1]]);
    assert!(b.hosted(0).is_empty());
    assert_eq!(b.hosted(2), [b.pile[2]]);
    assert_eq!(b.g().runner.credits, 4);
    assert_eq!(b.g().runner.points, 0);
    assert_eq!(b.count, 2);
    assert_eq!(b.tool_uids(0), [b.source(0)]);
}

#[test]
fn available_tools_are_a_set_but_the_selected_copy_and_card_order_are_binding() {
    let make = || {
        simple(
            &["cupellation", "cupellation"],
            &["hedge_fund", "hedge_fund", "ice_wall"],
        )
    };
    let mut direct = make();
    let mut signed = make();
    let mut scripted = make();
    let (first, next) = (scripted.pile[1], scripted.pile[0]);
    let start = &scripted.game;
    let action = Action::Encounter(RunChoice::Archives(first));
    let index = start
        .menu(Runner)
        .iter()
        .position(|a| *a == action)
        .unwrap();
    let g = start.trusted_game();
    let mut terms = g.archives_offer(first).unwrap();
    assert_eq!(terms.tools.len(), 2);
    let bytes = |q| ManualMatch::archive_terms(&[Some((first, q))]);
    let before = bytes(terms.clone());
    terms.tools.reverse();
    assert_eq!(bytes(terms.clone()), before);
    let requests = vec![
        (g.uid(first), terms.clone(), Some(scripted.source(1))),
        (g.uid(next), g.archives_offer(next).unwrap(), None),
    ];
    for bad in 0..4 {
        let mut edited = requests.clone();
        let tools = &mut edited[0].1.tools;
        match bad {
            0 => tools[0].price += 1,
            1 => {
                tools.pop();
            }
            2 => tools[0].source = g.runner.hand[0].installation_id(),
            _ => tools[0] = tools[1],
        }
        assert_ne!(bytes(edited[0].1.clone()), before);
        assert!(Order::scripted(start, index, edited).is_err());
    }
    let mut order = Order::scripted(start, index, requests).unwrap();
    // Simulate a reordered projection at the next ordinary decision too.
    for pick in &mut order.0 {
        pick.quoted.tools.reverse();
    }
    let mut seq = Sequence::new(start, order);
    let mut live = sequence(
        &signed.m,
        &signed.game,
        &signed.picks(&[(1, Some(1)), (0, None)]),
    )
    .unwrap();
    let ordinary = [
        action,
        Action::Encounter(RunChoice::HostAccess {
            uid: direct.rig[1],
            cost: 1,
        }),
        Action::Encounter(RunChoice::Archives(next)),
        Action::Encounter(RunChoice::Leave),
    ];
    for choice in ordinary {
        scripted.game = resume(&scripted.game);
        let a = live.next(&signed.game).unwrap();
        let b = seq.next(&scripted.game).unwrap();
        let i = direct
            .game
            .menu(Runner)
            .iter()
            .position(|a| *a == choice)
            .unwrap();
        for (table, at) in [(&mut direct, i), (&mut signed, a), (&mut scripted, b)] {
            assert_eq!(table.game.menu(Runner)[at], choice);
            table.game.begin_recording();
            table.game.apply(Runner, table.game.revision(), at).unwrap();
            table.timing.settle(&mut table.game).unwrap();
        }
        for side in [Runner, Side::Corp] {
            assert_eq!(direct.game.view(side), signed.game.view(side));
            assert_eq!(direct.game.view(side), scripted.game.view(side));
        }
    }
    assert_eq!(seq.next(&scripted.game), None);
    assert_eq!(live.next(&signed.game), None);
    assert_eq!(scripted.hosted(1), [first]);
    assert!(scripted.hosted(0).is_empty());
    assert_eq!(scripted.g().runner.credits, 4);
    assert!(scripted.g().corp.discard.iter().any(|c| c.uid == next));
}

// archivesQuick:57
#[test]
fn only_the_installed_root_not_discarded_cards_triggers_maw_and_informant_on_host() {
    let mut b = trial(
        &[
            "cupellation",
            "film_critic",
            "maw",
            "aeneas_informant",
            "cupellation",
        ],
        &["pad_campaign", "project_atlas", "ice_wall"],
        |p| p["servers"][0]["root"] = json!([{"id":"crisium_grid","rezzed":true}]),
    );
    let count = b.g().corp.hand.len();
    b.play(&[(0, Some(0)), (1, Some(1))]);
    assert_eq!(b.hosted(0), [b.pile[0]]);
    assert_eq!(b.hosted(1), [b.pile[1]]);
    assert_eq!(b.count, 2);
    assert_eq!(b.g().runner.credits, 4);
    assert_eq!(b.g().corp.hand.len(), count);
    b.choose(|a| a["pickPurpose"] == "access" && a["id"] == "crisium_grid");
    let initial = resume(&b.game);
    for restored in [false, true] {
        if restored {
            b.game = resume(&initial);
        }
        b.choose(|a| a["accessSource"] == "cupellation");
        let mut ids: Vec<_> = b
            .menu()
            .into_iter()
            .filter(|a| a["trigger"].is_string())
            .map(|a| a["id"].as_str().unwrap().to_owned())
            .collect();
        ids.sort();
        assert_eq!(
            ids,
            ["aeneas_informant", "maw"],
            "{:?} {:?}",
            b.game.menu(Runner),
            b.menu()
        );
        b.choose(|a| a["id"] == "aeneas_informant");
        b.choose(|a| a["answer"] == true);
        assert_eq!(
            b.g().piece(b.hosted(4)[0]).unwrap().id.name(),
            "crisium_grid"
        );
        assert_eq!(b.g().runner.credits, 4);
        assert_eq!(b.g().corp.hand.len(), count - 1);
    }
}

// archivesQuick:85
#[test]
fn invalid_duplicate_stale_or_hidden_assignments_reject_the_entire_order_before_access() {
    let mut b = trial(
        &["cupellation", "film_critic"],
        &[
            "hedge_fund",
            "hedge_fund",
            "project_atlas",
            "offworld_office",
        ],
        |p| p["servers"][0]["root"] = json!(["ash_2x3zb9cy"]),
    );
    let before = b.menu();
    let hidden = before
        .iter()
        .find(|a| a["pickPurpose"] == "access" && a["id"].is_null())
        .unwrap();
    assert!(hidden["archives"].is_null());
    let mut invalid = b.picks(&[(0, Some(0)), (1, None)]);
    for other in [
        json!({"key":b.row(0)["key"]}),
        json!({"key":b.row(1)["key"],"source":b.source(0)}),
        json!({"key":b.row(1)["key"],"source":b.source(1)}),
        json!({"key":b.row(2)["key"],"source":b.source(0)}),
        json!({"key":hidden["key"]}),
        json!({"key":b.row(1)["key"],"source":b.row(2)["card"]}),
        json!({"key":"invalid"}),
    ] {
        invalid["picks"][1] = other;
        b.reject(&invalid);
        assert_eq!(b.count, 0);
        assert!(b.hosted(0).is_empty());
        assert_eq!(b.g().runner.credits, 5);
        assert_eq!(b.menu(), before);
    }
    let used = b.picks(&[(0, Some(0))]);
    b.play(&[(0, Some(0))]);
    b.reject(&used);
    assert_eq!(b.g().runner.credits, 4);
    assert_eq!(b.hosted(0), [b.pile[0]]);
}

// archivesQuick:109
#[test]
fn two_assignments_cannot_borrow_the_same_final_credit() {
    let mut b = trial(
        &["cupellation", "cupellation", "archives_interface"],
        &["ice_wall", "hedge_fund", "hedge_fund"],
        |p| p["runner"]["credits"] = 1.into(),
    );
    b.reject(&b.picks(&[(0, Some(0)), (1, Some(1))]));
    assert_eq!((b.count, b.g().runner.credits), (0, 1));
    b.play(&[(0, Some(0))]);
    assert_eq!(b.hosted(0), [b.pile[0]]);
    assert_eq!(b.g().runner.credits, 0);
    assert!(!b.tools(1).iter().any(|t| t["uid"] == b.source(1)));
    b.reject(&b.picks(&[(1, Some(1))]));
    assert!(b.discarded(1));
    assert_eq!(b.count, 1);
}

// archivesQuick:125
#[test]
fn a_free_steal_keeps_the_paid_host_assignment_for_the_next_card() {
    let mut b = simple(
        &["film_critic", "cupellation"],
        &["project_atlas", "hedge_fund", "ice_wall"],
    );
    assert_eq!(b.row(0)["archives"]["steal"], true);
    b.play(&[(0, None), (1, Some(1))]);
    assert_eq!(b.scored(), [b.pile[0]]);
    assert_eq!(b.g().runner.points, 2);
    assert!(b.hosted(0).is_empty());
    assert_eq!(b.hosted(1), [b.pile[1]]);
    assert_eq!(b.g().runner.credits, 4);
}

// archivesQuick:137
#[test]
fn an_inert_tail_and_two_free_steals_can_follow_the_last_host() {
    let mut b = simple(
        &["cupellation"],
        &["ice_wall", "hedge_fund", "project_atlas", "project_atlas"],
    );
    b.play(&[(0, Some(0)), (1, None), (2, None), (3, None)]);
    assert_eq!(b.hosted(0), [b.pile[0]]);
    assert_eq!(b.g().runner.credits, 4);
    assert_eq!(b.scored(), [b.pile[2], b.pile[3]]);
    assert_eq!(b.g().runner.points, 4);
    assert!(b.discarded(1));
    assert_eq!(b.count, 4);
    assert!(b.g().run.is_none());
}

mod final_pick;
mod interruptions;

#[test]
fn removal_orders_spend_only_the_remaining_uses_of_one_installation() {
    let entries = [(1, Some(0)), (0, Some(0)), (3, Some(0)), (2, Some(0))];
    let pile = [
        "ice_wall",
        "hedge_fund",
        "project_atlas",
        "offworld_office",
        "napd_contract",
    ];
    let ordinary = simple(&["archives_interface"], &pile);
    ordinary.reject(&ordinary.picks(&entries[..2]));

    let mut full = simple(&["reboot_archives_interface"], &pile);
    assert_eq!(full.tools(1)[0]["remaining"], 3);
    full.reject(&full.picks(&entries));
    assert_eq!(full.g().corp.discard.len(), pile.len());
    assert!(full.g().corp.removed.is_empty());

    // A previously issued one-use signature still works but cannot
    // authorize two assignments of the same physical tool.
    let mut previous = cards(&full.game).unwrap();
    for (_, offer) in previous.iter_mut().flatten() {
        offer.tools[0] = offer.tools[0].single_assignment();
    }
    let old = board::SignedMenu::new(&full.m, &full.game, Runner).archive_quote(&previous);
    let mut request = full.picks(&entries[..2]);
    assert_ne!(request["quote"], old);
    request["quote"] = old.into();
    full.reject(&request);
    request["picks"].as_array_mut().unwrap().pop();
    assert!(sequence(&full.m, &full.game, &request).is_ok());

    let mut split = simple(&["reboot_archives_interface"], &pile);
    split.play(&entries[..1]);
    split.game = resume(&split.game);
    assert_eq!(split.tools(0)[0]["remaining"], 2);
    split.reject(&split.picks(&entries[1..]));
    split.play(&entries[1..3]);
    full.play(&entries[..3]);
    for b in [full, split] {
        assert_eq!(
            b.g().corp.removed.iter().map(|p| p.uid).collect::<Vec<_>>(),
            [b.pile[1], b.pile[0], b.pile[3]]
        );
        assert!(b.discarded(2));
        assert_eq!(b.count, 0);
        assert_eq!(b.g().runner.credits, 5);
        assert!(b.scored().is_empty());
    }
}
