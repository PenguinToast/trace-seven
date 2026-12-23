use super::*;

#[test]
fn a_single_post_access_choice_keeps_both_answers_tied_to_the_virus() {
    for yes in [false, true] {
        let mut b = board(Runner);
        let source = place(&mut b, "conduit", "");
        b.run("rd");
        roots::through(&mut b, |b| {
            b.offers().iter().any(|a| a["answer"].is_boolean())
        });
        let offers = b.offers();
        assert_eq!(offers.len(), 2);
        assert!(offers.iter().all(|a| a["answer"].is_boolean()));
        let v = frame(&b, Runner);
        assert!(
            v["focus"]["uid"] == b.game.uid(source)
                || offers.iter().all(|a| a["card"] == b.game.uid(source)),
            "{offers:?} {}",
            v["focus"]
        );
        boolean(&mut b, yes);
        assert_eq!(piece(&b, source).virus, i16::from(yes));
    }
}

#[test]
fn bypass_decline_preserves_the_offer_source_and_all_power_counters() {
    for copies in [1, 2] {
        let mut b = board(Runner);
        let p = install(&mut b, "malandragem", "");
        if copies == 2 {
            install(&mut b, "malandragem", "");
        }
        live(&mut b, "palisade", "rd");
        act(&mut b, Runner);
        b.run("rd");
        roots::through(&mut b, |b| b.offers().iter().any(|a| a["mode"] == "spend"));
        let rows = b.offers();
        let expected = if copies == 1 {
            ["decline", "spend"]
        } else {
            ["spend", "skip-encounter"]
        };
        assert_eq!(
            rows.iter()
                .map(|a| a["mode"].as_str().unwrap())
                .collect::<Vec<_>>(),
            expected
        );
        let handle = b.game.uid(p);
        assert!(
            frame(&b, Runner)["focus"]["uid"] == handle || rows.iter().all(|a| a["card"] == handle),
            "{rows:?}"
        );
        b.choose(|a| a["mode"] != "spend");
        assert_eq!(piece(&b, p).power, 2);
    }
}

#[test]
fn gain_and_draw_resume_in_the_submitted_order_after_declining_an_intervening_draw() {
    for mode in ["gain", "draw", "gain-draw", "draw-gain"] {
        let mut b = board(Corp);
        identity(&mut b, "the_zwicky_group_invisible_hands");
        b.game.runner.tags = 1;
        play(&mut b, "predictive_planogram");
        let hand = b.game.corp.hand.len();
        let credits = b.game.corp.credits;
        b.choose(|a| a["mode"] == mode);
        if mode.contains("gain") {
            assert_eq!(
                b.game.corp.hand.len() - hand,
                if mode.starts_with("draw") { 3 } else { 0 }
            );
            b.choose(|a| a["pickPurpose"] == "draw" && a["answer"] == false);
        }
        assert_eq!(
            b.game.corp.credits - credits,
            if mode.contains("gain") { 3 } else { 0 }
        );
        assert_eq!(
            b.game.corp.hand.len() - hand,
            if mode.contains("draw") { 3 } else { 0 }
        );
    }
    let mut b = board(Corp);
    play(&mut b, "predictive_planogram");
    assert!(
        !b.offers()
            .iter()
            .any(|a| matches!(a["mode"].as_str(), Some("gain-draw" | "draw-gain")))
    );
}

#[test]
fn the_squad_charges_all_three_clicks_even_when_publicity_removal_is_declined() {
    let mut b = board(Corp);
    let asset = live(&mut b, "roughneck_repair_squad", "new");
    b.game.bad_pub = 1;
    act(&mut b, Corp);
    let menu = offers(&b, asset);
    assert_eq!(menu.len(), 1);
    assert!(menu[0].get("clickCost").is_none());
    let terms = &menu[0]["terms"];
    for key in ["cost", "effect", "detail"] {
        assert!(terms[key].is_object(), "{menu:?}");
    }
    let credits = b.game.corp.credits;
    let clicks = b.game.corp.clicks;
    ability(&mut b, asset, 0);
    boolean(&mut b, false);
    assert_eq!(clicks - b.game.corp.clicks, 3);
    assert_eq!(b.game.corp.credits, credits + 6);
    assert_eq!(b.game.bad_pub, 1);
}

#[test]
fn the_card_paid_from_rd_can_be_selected_after_the_agenda_counter() {
    let mut b = board(Corp);
    let project = scored(&mut b, Corp, "the_basalt_spire");
    edit(&mut b, project).agenda = 2;
    discard(&mut b, "hedge_fund");
    let top = b.game.corp.deck[0].uid;
    let price = offers(&b, project)[0]["terms"]["cost"].clone();
    assert!(price.is_object());
    assert!(price.to_string().contains("R&D"), "{price}");
    ability(&mut b, project, 0);
    assert_eq!(piece(&b, project).agenda, 1);
    assert!(has(&b.game.corp.discard, top));
    select(&mut b, top);
    assert!(has(&b.game.corp.hand, top));
}

#[test]
fn a_facedown_resource_is_neither_quoted_nor_returned_for_the_large_payout() {
    for known in [None, Some(false), Some(true)] {
        let mut b = board(Corp);
        let asset = live(&mut b, "working_prototype", "new");
        edit(&mut b, asset).power = 5;
        let target = known.map(|visible| {
            let uid = place(&mut b, "no_free_lunch", "");
            edit(&mut b, uid).faceup = visible;
            uid
        });
        act(&mut b, Corp);
        let choices = offers(&b, asset);
        let option = choices
            .iter()
            .find(|a| a["abilityMode"] == "return-resource")
            .unwrap();
        let detail = if known == Some(true) {
            "Put an installed resource on top of the Runner’s stack."
        } else {
            "No installed resource to return"
        };
        assert_eq!(option["terms"]["detail"]["key"], detail);
        let cost = &option["terms"]["cost"];
        assert_eq!(cost["args"]["first"]["args"]["0"]["args"]["0"], 1, "{cost}");
        assert_eq!(
            cost["args"]["second"],
            json!({"key":"{n} power counters","args":{"n":5}})
        );
        let clicks = b.game.corp.clicks;
        let credits = b.game.corp.credits;
        if let Some(uid) = target.filter(|_| known == Some(true)) {
            let mut explicit = b.reopen();
            explicit.game.manual_windows[Corp as usize] = true;
            assert_eq!(explicit.game.actions(), b.game.actions());
            explicit.choose(|a| a == option);
            let forced = explicit.game.actions();
            assert_eq!(forced, [Action::Select(uid)]);
            assert_eq!(explicit.game.automation().selection(&forced), None);
            explicit.choose_index(0, None);
            assert_eq!(explicit.game.runner.deck[0].uid, uid);
            assert_eq!(explicit.game.corp.credits, credits + 6);
            assert_eq!(explicit.game.corp.clicks, clicks - 1);
        }
        b.choose(|a| a == option);
        assert_eq!(b.game.phase, Phase::Action);
        assert_eq!(piece(&b, asset).power, 0);
        assert_eq!(b.game.corp.clicks, clicks - 1);
        assert_eq!(b.game.corp.credits, credits + 6);
        if let Some(uid) = target {
            if known == Some(true) {
                assert_eq!(b.game.runner.deck[0].uid, uid);
            } else {
                assert!(installed(&b, uid));
            }
        }
    }
}

#[test]
fn hosted_equipment_quotes_one_total_only_for_a_single_installation() {
    for several in [true, false] {
        let mut b = board(Runner);
        let host = place(&mut b, "paules_cafe", "");
        for print in ["cleaver", "leech"]
            .into_iter()
            .take(if several { 2 } else { 1 })
        {
            let mut card = copy(&mut b, print);
            card.host = Some(host);
            card.faceup = true;
            b.game.hosted.push(card);
        }
        hand(&mut b, "leech");
        exact(&mut b, Action::Credit);
        let options = offers(&b, host);
        let play = options
            .iter()
            .find(|a| a["abilityMode"] == "install")
            .unwrap();
        let cost = &play["terms"]["cost"];
        if several {
            assert_eq!(cost["args"]["0"], 1, "{play}");
            assert_eq!(cost["args"]["1"]["key"], "install cost");
        } else {
            assert_eq!(cost, &json!({"key":"Pay {0}₡ total","args":{"0":4}}));
        }
        assert_eq!(offers(&b.reopen(), host), options);
        assert!(
            !frame(&b, Corp)["actions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["card"] == b.game.uid(host))
        );
    }
}
