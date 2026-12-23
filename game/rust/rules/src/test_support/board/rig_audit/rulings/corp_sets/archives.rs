//! Archives order choices and consequences. The table lists only the choices
//! a seat is shown, but each answer is submitted against the full rules menu.
use super::*;
use serde_json::Value;

fn ready() -> Board {
    let mut b = fixture(Runner);
    b.game.corp.credits = 5;
    b.game.runner.credits = 5;
    grip(&mut b, "sure_gamble", 5);
    grip(&mut b, "hedge_fund", 5);
    deck(&mut b, "hedge_fund", 5);
    deck(&mut b, "sure_gamble", 5);
    b
}

fn pile(b: &mut Board, name: &str, count: usize) -> Vec<Uid> {
    (0..count).map(|_| archived(b, name)).collect()
}

fn held(b: &Board, source: Uid) -> Vec<Uid> {
    b.game
        .hosted
        .iter()
        .filter(|p| p.host == Some(source))
        .map(|p| p.uid)
        .collect()
}

fn count(b: &Board) -> usize {
    b.game
        .activity()
        .events
        .iter()
        .map(|e| match &e.fact {
            Occurrence::Accessed { from, .. } if from == "archives" => 1,
            Occurrence::RemainingArchives { cards, .. } => cards.len(),
            _ => 0,
        })
        .sum()
}

fn show(b: &Board) -> Vec<Value> {
    let who = b.game.side;
    let menu = b.game.actions();
    let all = b.game.manual_windows[who as usize];
    b.offers()
        .into_iter()
        .enumerate()
        .filter_map(|(i, a)| (all || b.game.automation().useful_offer(&menu[i])).then_some(a))
        .collect()
}

fn orders(b: &Board) -> Vec<Value> {
    show(b)
        .into_iter()
        .filter(|a| a["pickPurpose"] == "access")
        .collect()
}

fn matching(b: &Board, uid: Uid) -> impl Fn(&Value) -> bool + use<> {
    let target = b.game.uid(uid);
    move |a| a["card"] == target
}

fn mode(name: &'static str) -> impl Fn(&Value) -> bool {
    move |a| a["mode"] == name
}

fn skipped(b: &Board) -> Vec<String> {
    let mut names: Vec<_> = show(b)
        .iter()
        .filter(|a| mode("skip-faceup")(a))
        .map(|a| a["accessSource"].as_str().unwrap().to_owned())
        .collect();
    names.sort();
    names
}

#[track_caller]
fn pick(b: &mut Board, pred: impl Fn(&Value) -> bool) -> usize {
    let menu = show(b);
    assert!(menu.iter().any(&pred), "no choice in {menu:?}");
    b.choose(pred);
    count(b)
}

#[track_caller]
fn target(b: &mut Board, uid: Uid) -> usize {
    let card = matching(b, uid);
    pick(b, card)
}

#[track_caller]
fn pass(b: &mut Board, prefs: &[Want<'_>]) -> usize {
    step(b, prefs);
    count(b)
}

fn open(b: &mut Board) -> usize {
    action(b, Runner);
    b.game.begin_recording();
    run::breach_server(&mut b.game, Central::Archives, false).unwrap();
    b.game.resolve_forced().unwrap();
    b.present();
    count(b)
}

#[track_caller]
fn resolve(b: &mut Board, mut choose: impl FnMut(&mut Board) -> usize) -> usize {
    let mut accesses = 0;
    for _ in 0..96 {
        if done(b) {
            return accesses;
        }
        accesses += choose(b);
    }
    panic!("unfinished access {:?}", b.game.actions())
}

// archivesOrder:13
#[test]
fn non_archives_ambushes_do_not_offer_payment_or_order_and_each_counts_once() {
    let mut b = ready();
    identity(&mut b, "bangun_when_disaster_strikes");
    let pile = [
        "cerebral_overwriter",
        "urtica_cipher",
        "chekist_scion",
        "mr_hendrik",
        "angelique_garza_correa",
        "ganked",
        "behold",
        "byte",
        "hedge_fund",
    ]
    .map(|id| archived(&mut b, id));
    live(&mut b, "palisade", "archives");
    let n = open(&mut b);
    assert!(done(&b), "{:?}", show(&b));
    assert!(
        pile.iter()
            .all(|&u| piece(&b, u).faceup && has(&b.game.corp.discard, u))
    );
    assert_eq!(n, pile.len());
    assert_eq!(b.game.accessed_turn, Some(b.game.serial));
    assert_eq!(b.game.runner.hand.len(), 5);
    assert_eq!(b.game.runner.tags, 0);
    assert_eq!(b.game.corp.credits, 5);
}

// archivesOrder:31
#[test]
fn the_only_live_agenda_opens_directly_and_names_two_automatic_accesses() {
    let mut b = ready();
    let a = archived(&mut b, "offworld_office");
    archived(&mut b, "cerebral_overwriter");
    archived(&mut b, "hedge_fund");
    let mut n = open(&mut b);
    assert_eq!(b.game.accessed_card(), Some(a));
    assert_eq!(b.game.actions(), [Action::Encounter(AccessChoice::Steal)]);
    let v = view(&b, Runner);
    assert_eq!(v["accessing"]["total"], 1);
    assert_eq!(
        v["pickHintMessage"]["args"]["0"], 2,
        "{:?}",
        v["pickHintMessage"]
    );
    n += pick(&mut b, |a| a["access"] == "steal");
    assert!(done(&b));
    assert_eq!(b.game.runner.points, 2);
    assert_eq!(n, 3);
}

#[test]
fn archives_checks_the_access_location_and_live_observers_before_ordering_or_quoting() {
    for observing in [false, true] {
        let mut b = ready();
        identity(&mut b, "bangun_when_disaster_strikes");
        // Bangun observes installed agendas. Franchise City observes
        // agenda accesses even in Archives, including a blocked steal.
        let city = observing.then(|| live(&mut b, "franchise_city", "new"));
        let agenda = archived(&mut b, "sacrifice_zone_expansion");
        let blocked = archived(&mut b, "sds_drone_deployment");
        open(&mut b);
        let offer = b.game.archives_offer(agenda).unwrap();
        assert_eq!((offer.safe, offer.steal), (!observing, !observing));
        if let Some(city) = city {
            assert_eq!(orders(&b).len(), 2);
            target(&mut b, blocked);
            assert!(has(&b.game.corp.scored, city));
        } else {
            assert_eq!(b.game.accessed_card(), Some(agenda));
            assert_eq!(view(&b, Runner)["accessing"]["total"], 1);
            assert_eq!(b.game.runner.tags, 0);
            assert_eq!(b.game.runner.hand.len(), 5);
        }
    }
}

// archivesOrder:50
#[test]
fn an_access_cost_can_change_which_agendas_still_need_a_decision() {
    for first in [true, false] {
        let mut b = ready();
        let bellona = archived(&mut b, "bellona");
        let esca = archived(&mut b, "esca");
        let nightmare = archived(&mut b, "nightmare_archive");
        archived(&mut b, "urtica_cipher");
        let mut menus = vec![];
        let mut n = open(&mut b);
        n += resolve(&mut b, |b| {
            let order = orders(b);
            if !order.is_empty() {
                menus.push(
                    order
                        .iter()
                        .map(|a| a["id"].as_str().unwrap().to_owned())
                        .collect::<Vec<_>>(),
                );
                return target(
                    b,
                    if first && menus.len() == 1 {
                        bellona
                    } else {
                        esca
                    },
                );
            }
            if b.game.accessed_card() == Some(nightmare) {
                return pick(b, mode("score"));
            }
            assert_eq!(b.game.accessed_card(), Some(bellona));
            pick(b, |a| a["access"] == "steal")
        });
        let mut expected = vec![vec!["nightmare_archive", "esca", "bellona"]];
        if first {
            expected.push(vec!["nightmare_archive", "esca"]);
        }
        assert_eq!(menus, expected);
        assert_eq!(has(&b.game.runner.scored, bellona), first);
        assert_eq!(has(&b.game.corp.discard, bellona), !first);
        assert_eq!(b.game.runner.credits, if first { 0 } else { 4 });
        assert!(has(&b.game.runner.scored, nightmare));
        assert_eq!(n, 4);
    }
}

// archivesOrder:78
#[test]
fn a_hidden_root_keeps_its_handle_and_masks_its_print_in_the_access_order() {
    let mut b = ready();
    let root = install(&mut b, "manegarm_skunkworks", "archives");
    let trap = archived(&mut b, "increased_drop_rates");
    archived(&mut b, "byte");
    b.game.bad_pub = 1;
    let mut n = open(&mut b);
    let rows = orders(&b);
    assert_eq!(rows.len(), 2);
    assert!(rows[0]["id"].is_null());
    assert_eq!(rows[0]["card"], b.game.uid(root));
    assert!(!rows[0].to_string().contains("manegarm_skunkworks"));
    assert_eq!(rows[1]["id"], "increased_drop_rates");
    n += target(&mut b, trap);
    n += resolve(&mut b, |b| {
        assert!(orders(b).is_empty());
        pass(b, &[Branch(false), Answer(false), Access("leave")])
    });
    assert_eq!(b.game.bad_pub, 0);
    assert!(installed(&b, root));
    assert_eq!(n, 3);
}

// archivesOrder:102
#[test]
fn using_the_only_tool_leaves_no_extra_question_and_replacement_does_not_count_as_access() {
    for name in ["cupellation", "heliamphora"] {
        let mut b = ready();
        let tool = put(&mut b, name);
        let trap = archived(&mut b, "cerebral_overwriter");
        archived(&mut b, "hedge_fund");
        archived(&mut b, "palisade");
        let mut n = open(&mut b);
        assert_eq!(
            orders(&b).iter().filter(|a| a["cardPick"] == true).count(),
            3
        );
        n += target(&mut b, trap);
        n += resolve(&mut b, |b| {
            assert!(orders(b).is_empty());
            pick(b, |a| a["accessSource"] == name || a["answer"] == true)
        });
        assert_eq!(held(&b, tool), [trap]);
        assert_eq!(n, if name == "cupellation" { 3 } else { 2 });
    }
}

// archivesOrder:124
#[test]
fn leaving_a_card_keeps_cupellation_available_and_a_group_decline_lasts_only_one_breach() {
    let mut b = ready();
    put(&mut b, "cupellation");
    let second = put(&mut b, "cupellation");
    let pile = pile(&mut b, "hedge_fund", 15);
    let credits = b.game.runner.credits;
    let mut n = open(&mut b);
    assert_eq!(skipped(&b), ["cupellation"]);
    n += target(&mut b, pile[0]);
    assert_eq!(b.game.accessed_card(), Some(pile[0]));
    assert_eq!(
        show(&b).iter().filter(|a| a["access"] == "ability").count(),
        2
    );
    n += pick(&mut b, |a| a["access"] == "leave");
    assert_eq!(skipped(&b), ["cupellation"]);
    n += pick(&mut b, mode("skip-faceup"));
    assert!(done(&b));
    assert_eq!(n, 15);
    assert_eq!(b.game.runner.credits, credits);
    assert!(
        pile.iter()
            .all(|&u| piece(&b, u).faceup && has(&b.game.corp.discard, u))
    );
    n += open(&mut b);
    n += target(&mut b, pile[1]);
    let uid = b.game.uid(second);
    n += pick(&mut b, |a| a["accessUid"] == uid);
    n += pick(&mut b, mode("skip-faceup"));
    assert!(done(&b));
    assert_eq!(held(&b, second), [pile[1]]);
    assert_eq!(n, 30);
    assert_eq!(b.game.runner.credits, credits - 1);
}

// archivesOrder:152
#[test]
fn one_decline_covers_all_three_copies_for_a_single_card_then_the_last_one_can_be_hosted() {
    let mut b = ready();
    let first = put(&mut b, "heliamphora");
    for _ in 0..2 {
        put(&mut b, "heliamphora");
    }
    let agenda = archived(&mut b, "offworld_office");
    let last = archived(&mut b, "hedge_fund");
    let mut n = open(&mut b);
    let mut offers = 0;
    n += resolve(&mut b, |b| {
        if !orders(b).is_empty() {
            return target(b, if offers == 0 { agenda } else { last });
        }
        if b.game.accessed_card() == Some(agenda) {
            return pick(b, |a| a["access"] == "steal");
        }
        let actions = show(b);
        assert_eq!(actions.len(), 2, "{actions:?}");
        assert_eq!(actions[0]["answer"], true);
        assert_eq!(actions[1]["mode"], "skip-card");
        assert_eq!(view(b, Runner)["focus"]["uid"], b.game.uid(first));
        offers += 1;
        pick(b, |a| {
            if offers == 1 {
                mode("skip-card")(a)
            } else {
                a["answer"] == true
            }
        })
    });
    assert_eq!(offers, 2);
    assert_eq!(n, 1);
    assert!(has(&b.game.runner.scored, agenda));
    assert_eq!(held(&b, first), [last]);
}

// archivesOrder:172
#[test]
fn declining_both_replacement_hosts_preserves_the_steal_and_both_can_act_in_the_next_breach() {
    let mut b = ready();
    let hosts = [put(&mut b, "heliamphora"), put(&mut b, "heliamphora")];
    let agenda = archived(&mut b, "offworld_office");
    let pile = pile(&mut b, "hedge_fund", 15);
    let mut n = open(&mut b);
    assert_eq!(skipped(&b), ["heliamphora"]);
    n += pick(&mut b, mode("skip-faceup"));
    assert_eq!(b.game.accessed_card(), Some(agenda));
    n += pick(&mut b, |a| a["access"] == "steal");
    assert!(done(&b));
    assert_eq!(n, 16);
    assert!(has(&b.game.runner.scored, agenda));
    assert!(hosts.iter().all(|&h| held(&b, h).is_empty()));
    n += open(&mut b);
    n += target(&mut b, pile[0]);
    n += resolve(&mut b, |b| {
        if skipped(b).is_empty() {
            pass(b, &[Branch(true), Answer(true)])
        } else {
            pick(b, mode("skip-faceup"))
        }
    });
    assert_eq!(n, 30);
    assert_eq!(
        hosts
            .into_iter()
            .flat_map(|h| held(&b, h))
            .collect::<Vec<_>>(),
        [pile[0]]
    );
}

// archivesOrder:205
#[test]
fn an_ice_trashed_faceup_after_declining_can_still_be_hosted() {
    let mut b = ready();
    let host = put(&mut b, "heliamphora");
    let ice = live(&mut b, "lamplighter", "archives");
    archived(&mut b, "hedge_fund");
    archived(&mut b, "offworld_office");
    let mut n = open(&mut b);
    n += pick(&mut b, mode("skip-faceup"));
    n += pick(&mut b, |a| a["access"] == "steal");
    assert_eq!(view(&b, Runner)["focus"]["uid"], b.game.uid(host));
    assert!(has(&b.game.corp.discard, ice));
    n += pick(&mut b, |a| a["answer"] == true);
    assert_eq!(held(&b, host), [ice]);
    assert_eq!(n, 2);
}

mod observers;
