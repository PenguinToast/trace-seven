//! tests/engine/priceDetails.test.ts and unavailableActions.test.ts.
//! Compare a real payment, an unaffordable alternative and the receipt
//! after the actor and the other seat have resumed the same decision.
use super::*;
use crate::native::matches::hints;

fn approach(t: &mut Table) -> u32 {
    t.step(Action::Run("rd".into()));
    for _ in 0..24 {
        let g = t.game.trusted_game();
        if g.window() == Some("approach-ice") && g.side == Corp {
            return g.server("rd").unwrap().ice[0].uid;
        }
        t.apply(Action::Continue);
    }
    panic!("no approach")
}

fn taxed(ice: &str, rig: Value, root: Value, balance: i16) -> Table {
    Table::position(json!({
        "id":"quoted","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":SYNDICATE,"credits":balance,"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":5,"deck":["diesel"]},
        "rig":rig,"servers":[{"id":"rd","ice":[{"id":ice,"rezzed":false}],"root":root}]
    }))
}

fn shortfall(t: &Table, uid: u32) -> Value {
    let g = t.game.trusted_game();
    assert!(
        !t.game
            .menu(Corp)
            .iter()
            .any(|a| matches!(a,Action::Rez{uid:u,..} if *u==uid))
    );
    let board = t.game.view(Corp).unwrap();
    let hints = hints::explain(&board, g).expect("private requirements");
    hints[g.uid(uid)]
        .as_array()
        .unwrap_or_else(|| panic!("{hints}"))
        .iter()
        .find(|a| a["kind"] == "rez")
        .unwrap()["reason"]
        .clone()
}

fn offer(t: &Table, uid: u32) -> Value {
    let g = t.game.trusted_game();
    let action = t
        .game
        .menu(Corp)
        .iter()
        .find(|a| matches!(a,Action::Rez{uid:u,..} if *u==uid))
        .unwrap();
    view::action(g, action)
}
fn label(print: &str) -> Value {
    view::printed_title(trace7_rules::id(print).unwrap())
}
fn contains(value: &Value, part: &Value) -> bool {
    value == part
        || value["args"]
            .as_object()
            .is_some_and(|args| args.values().any(|x| contains(x, part)))
}

fn check_payment(t: &Table, base: i16, paid: i16, parts: &[(&str, i16)]) {
    for seat in ["runner", "corp", "omni", "public"] {
        let details = history(t, seat, "boardReceipts");
        let price = details
            .iter()
            .rev()
            .find(|v| v["kind"] == "price")
            .unwrap_or_else(|| panic!("{seat} {details:?}"));
        assert_eq!(price["paid"], paid, "{seat} {price}");
        assert_eq!(price["base"], base);
        let reported = price["parts"].as_array().unwrap();
        assert_eq!(reported.len(), parts.len(), "{price}");
        for &(name, n) in parts {
            let expected = json!({"label":label(name),"amount":n});
            assert!(
                reported.contains(&expected),
                "{seat} {expected} missing from {price}"
            );
        }
    }
}

#[test]
fn both_rez_taxes_keep_their_sources_after_a_local_reduction_and_the_same_shortfall() {
    let table = |funds| {
        taxed(
            "vertigo",
            json!(["fransofia_ward", "cats_cradle"]),
            json!([{"id":"vovo_ozetti","rezzed":true}]),
            funds,
        )
    };
    let mut failed = table(0);
    let ice = approach(&mut failed);
    let reason = shortfall(&failed, ice);
    let g = failed.game.trusted_game();
    let quote = g.rez_quote(g.piece(ice).unwrap()).unwrap();
    assert_eq!((quote.added, quote.paid), (2, 1));
    let mut t = table(1);
    let ice = approach(&mut t);
    let row = offer(&t, ice);
    assert_eq!(row["creditCost"], 1);
    let info = &row["costExplanation"];
    assert!(contains(&reason, info), "{reason} missing {info}");
    assert!(contains(
        &reason,
        &json!({"key":"Rezzing costs {0}₡. You’re {1}₡ short.","args":{"0":1,"1":1}})
    ));
    let expected = [
        ("fransofia_ward", 1),
        ("cats_cradle", 1),
        ("vovo_ozetti", -2),
    ];
    for (name, amount) in expected {
        let part = json!({"key":"@join","args":{"0":label(name),"separator":if amount<0{" −"}else{" +"},"1":{"key":"{0}₡","args":{"0":i16::abs(amount)}}}});
        assert!(contains(info, &part), "{info} missing {part}");
    }
    t.apply(Action::Rez { uid: ice, cost: 1 });
    assert_eq!(t.game.trusted_game().corp.credits, 0);
    check_payment(&t, 1, 1, &expected);
}

#[test]
fn the_same_approach_rez_tax_appears_on_the_action_and_the_insufficient_funds_hint() {
    let table = |funds| taxed("palisade", json!(["fransofia_ward"]), json!([]), funds);
    let mut t = table(4);
    let ice = approach(&mut t);
    let ready = offer(&t, ice);
    assert_eq!(ready["creditCost"], 4);
    assert!(contains(
        &ready["costExplanation"],
        &label("fransofia_ward")
    ));
    assert!(mentions(&ready["costExplanation"], "Additional cost · {0}"));
    let mut t = table(3);
    let ice = approach(&mut t);
    let reason = shortfall(&t, ice);
    assert!(contains(&reason, &label("fransofia_ward")));
    assert!(contains(
        &reason,
        &json!({"key":"Rezzing costs {0}₡. You’re {1}₡ short.","args":{"0":4,"1":1}})
    ));
    let mut plain_table = taxed("palisade", json!([]), json!([]), 3);
    let ice = approach(&mut plain_table);
    let plain = offer(&plain_table, ice);
    assert_eq!(plain["creditCost"], 3);
    assert!(plain["costExplanation"].is_null());
}

#[test]
fn offsetting_event_adjustments_are_visible_even_when_the_price_is_unchanged() {
    let mut t = Table::position(json!({
        "id":"quoted","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":SYNDICATE,"credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":5,"hand":["sure_gamble"],"deck":["diesel"]},
        "rig":["ghosttongue","donut_taganes"]
    }));
    let uid = t.game.trusted_game().runner.hand[0].uid;
    t.step(Action::Play { uid, cost: 5 });
    assert_eq!(t.game.trusted_game().runner.credits, 9);
    check_payment(&t, 5, 5, &[("donut_taganes", 1), ("ghosttongue", -1)]);
}

#[test]
fn the_install_tax_and_both_retained_breakers_belong_to_the_same_install() {
    let mut t = Table::position(json!({
        "id":"quoted","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":SYNDICATE,"credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":3,"hand":["principia"],"deck":["diesel"]},
        "rig":["unity","cleaver"],
        "servers":[{"id":"remote1","root":[{"id":"technoco","rezzed":true}]}]
    }));
    t.choose(|a| matches!(a, Action::Install { .. }));
    assert_eq!(t.game.trusted_game().runner.credits, 0);
    check_payment(&t, 4, 3, &[("technoco", 1), ("principia", -2)]);
}

#[test]
fn principia_prices_only_breakers_that_survived_memory_review() {
    let mut t = Table::position(json!({
        "id":"quoted","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":SYNDICATE,"credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":3,"hand":["principia"],"deck":["diesel"]},
        "rig":["unity","fermenter","fermenter","fermenter"]
    }));
    let g = t.game.trusted_game();
    let incoming = g.runner.hand[0].uid;
    let retained = g.rig[0].uid;
    let removed = g.rig[1].uid;
    t.choose(|a| matches!(a, Action::Install { uid, .. } if *uid == incoming));
    use trace7_live::manual::RunnerChoice;
    t.step(Action::Runner(RunnerChoice::Replace(removed)));
    // Smart review ends when the program fits. The manual path asks to keep.
    if t.game
        .menu(Runner)
        .contains(&Action::Runner(RunnerChoice::Keep))
    {
        t.apply(Action::Runner(RunnerChoice::Keep));
    }
    let g = t.game.trusted_game();
    assert_eq!(g.runner.credits, 0);
    assert!(g.rig.iter().any(|p| p.uid == retained));
    assert!(g.rig.iter().any(|p| p.uid == incoming));
    check_payment(&t, 4, 3, &[("principia", -1)]);
}

#[test]
fn topan_and_hackerspace_each_reduce_the_install_once_and_link_the_actual_installation() {
    let mut t = Table::position(json!({
        "id":"quoted","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":SYNDICATE,"credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"topan_ormas_leader","credits":5,"hand":["the_artist","sure_gamble"],"deck":["diesel"]},
        "rig":["hackerspace"]
    }));
    let g = t.game.trusted_game();
    let id = g.runner.identity.uid;
    let host = g.rig[0].uid;
    let artist = g.runner.hand[0].uid;
    t.choose(|a| matches!(a,Action::Ability{uid,..} if *uid==id));
    for uid in [artist, host] {
        let g = t.game.trusted_game();
        let options = t.game.menu(Runner);
        let action = options
            .iter()
            .find(|a| view::action(g, a)["card"] == g.uid(uid))
            .unwrap_or_else(|| panic!("missing {uid}: {options:?}"))
            .clone();
        t.apply(action);
    }
    let g = t.game.trusted_game();
    assert_eq!(g.piece(artist).unwrap().host, Some(host));
    assert_eq!(g.runner.credits, 4);
    check_payment(&t, 4, 1, &[("topan_ormas_leader", -2), ("hackerspace", -1)]);
    let lines = history(&t, "corp", "logMessages");
    assert!(
        lines
            .iter()
            .any(|l| contains(&l["message"], &label("the_artist"))
                && contains(&l["message"], &label("topan_ormas_leader"))),
        "{lines:?}"
    );
}

#[test]
fn a_heist_discount_and_a_tax_cancel_at_zero_in_the_quote_and_the_payment() {
    use trace7_heist::System::Capacitor;
    let mut t = super::super::heist::scenario(
        &[],
        &[Capacitor],
        json!([{"id":"rd","ice":[{"id":"loot_box","rezzed":false}]}]),
        &["hedge_fund"],
        8,
        |pos| pos["rig"] = json!(["fransofia_ward"]),
    );
    let ice = approach(&mut t);
    let g = t.game.trusted_game();
    let q = g.rez_quote(g.piece(ice).unwrap()).unwrap();
    assert_eq!((q.added, q.paid), (1, 0));
    assert_eq!(q.parts.len(), 2);
    let credits = g.corp.credits;
    t.apply(Action::Rez { uid: ice, cost: 0 });
    assert_eq!(t.game.trusted_game().corp.credits, credits);
    check_payment(
        &t,
        0,
        0,
        &[("heist_upgrade_capacitor", -1), ("fransofia_ward", 1)],
    );
}

fn unavailable(t: &Table, uid: u32, seat: trace7_live::manual::Side) -> Value {
    let g = t.game.trusted_game();
    let board = t.game.view(seat).unwrap();
    hints::explain(&board, g).unwrap_or_default()[g.uid(uid)].clone()
}

#[test]
fn a_resource_payment_discloses_each_hq_surcharge_but_no_private_payment_card() {
    let mut t = Table::position(json!({
        "id":"quoted","side":"corp","target":{"kind":"points"},"clicks":3,
        "corp":{"identity":SYNDICATE,"credits":1,"scored":["send_a_message"],"hand":["palisade"],"deck":["hedge_fund","ice_wall"]},
        "runner":{"identity":"sebastiao_souza_pessoa_activist_organizer","credits":5,"tags":1,"deck":["diesel"]},
        "rig":["manuel_lattes_de_moura"]
    }));
    t.smart();
    let mut g = t.game.trusted_game().clone();
    g.phase = trace7_live::manual::Phase::Action;
    let uid = g.rig[0].uid;
    t.game = ManualMatch::opened(g);
    let external = label("sebastiao_souza_pessoa_activist_organizer");
    let target = label("manuel_lattes_de_moura");
    let poor = unavailable(&t, uid, Corp);
    assert_eq!(
        poor[0]["reason"],
        json!({"key":"Requires {0}. You have {1} available.","args":{"0":{"key":"{0}₡","args":{"0":2}},"1":{"key":"{0}₡","args":{"0":1}}}}),
        "{poor}"
    );
    t.step(Action::Credit);
    assert!(!t.game.menu(Corp).contains(&Action::trash(uid)));
    let blocked = unavailable(&t, uid, Corp);
    assert!(contains(&blocked[0]["reason"], &external), "{blocked}");
    assert!(contains(
        &blocked[0]["terms"]["cost"],
        &json!({"key":"Trash {0} from HQ","args":{"0":2}})
    ));
    t.step(Action::Draw);
    let action = Action::trash(uid);
    let g = t.game.trusted_game();
    let offer = view::action(g, &action);
    assert_eq!(offer["trashFromHQ"], 2);
    let extra = &offer["costExplanation"];
    assert!(contains(extra, &external));
    assert!(!contains(extra, &target));
    let one = json!({"key":"Trash {0} from HQ","args":{"0":1}});
    assert!(contains(extra, &one));
    let hq = g
        .corp
        .hand
        .iter()
        .map(|p| (p.uid, p.id))
        .collect::<Vec<_>>();
    assert_eq!(hq.len(), 2);
    t.step(action);
    for seat in ["corp", "runner", "public", "omni"] {
        let v = t.frames.last().unwrap().view(seat);
        let price = v["boardReceipts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["kind"] == "price")
            .unwrap();
        assert_eq!(price["paid"], 2);
        assert_eq!(price["parts"], json!([]));
        assert_eq!(price["at"], v["logCount"]);
        let message = &v["logMessages"].as_array().unwrap().last().unwrap()["message"];
        assert!(contains(message, &target));
        assert!(!contains(message, &external));
        assert!(contains(
            message,
            &json!({"key":"Trash {0} from HQ","args":{"0":2}})
        ));
        for card in [&target, &external] {
            assert!(contains(&price["extra"], card), "{price}");
        }
        for i in ["0", "1"] {
            assert!(contains(&price["extra"]["args"][i], &one));
        }
        for (_, print) in &hq {
            assert!(!contains(&price["extra"], &view::printed_title(*print)));
        }
    }
    for (uid, _) in hq {
        let g = t.game.trusted_game();
        if g.corp.hand.is_empty() {
            break;
        }
        let options = t.game.menu(Corp);
        let pick = options
            .iter()
            .find(|a| view::action(g, a)["card"] == g.uid(uid))
            .unwrap_or_else(|| panic!("{options:?}"))
            .clone();
        t.apply(pick);
    }
    let g = t.game.trusted_game();
    assert!(g.corp.hand.is_empty());
    assert_eq!(g.corp.credits, 0);
    for seat in ["runner", "public"] {
        let hidden = history(&t, seat, "events")
            .into_iter()
            .filter(|e| e["kind"] == "trash" && e["from"] == "hq")
            .collect::<Vec<_>>();
        assert_eq!(hidden.len(), 2, "{seat} {hidden:?}");
        assert!(
            hidden
                .iter()
                .all(|e| e["id"].is_null() && e["uid"].is_null())
        );
    }
}
