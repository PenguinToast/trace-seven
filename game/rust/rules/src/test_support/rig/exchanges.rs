//! tests/matches/rig.test.ts. Hand, stack, and installed-program choices.
use super::*;
use crate::Side;

impl Board {
    pub(super) fn decline(&mut self) {
        self.choose(|a| a["mode"] == "decline");
    }

    pub(super) fn answer(&mut self, yes: bool) {
        self.choose(|a| a["answer"] == yes);
    }

    pub(super) fn mode(&mut self, mode: impl Into<Value>) {
        let mode = mode.into();
        self.choose(|a| a["mode"] == mode);
    }

    pub(super) fn pass(&mut self) {
        self.kind("continue");
    }

    pub(super) fn burst(&mut self, id: &str) {
        self.choose(|a| a["id"] == id && a["dynamic"] == "auto-pump-and-break");
    }

    pub(super) fn held(&self) -> Vec<&str> {
        pile(&self.game.hosted)
    }
}

// rig:94
#[test]
fn selecting_programs_defers_the_move_and_only_installs_the_chosen_hosted_copy() {
    let card = "customized_secretary";
    let mut p = position(json!([]), &[card], json!([]), &[]);
    p["runner"]["deck"] = json!(["cache", "chameleon", "mimic"]);
    let mut b = Board::open(p);
    b.card(card);
    b.card("chameleon");
    let mut one = b.reopen();
    one.decline();
    assert_eq!(one.held(), ["chameleon"]);
    b.card("mimic");
    assert!(b.held().is_empty());
    b.decline();
    assert_eq!(b.held(), ["chameleon", "mimic"]);
    assert_eq!(pile(&b.game.runner.deck), ["cache"]);
    b.card(card);
    b.card("chameleon");
    b.mode("sentry");
    assert!(installed(&b, "chameleon").is_some());
    assert_eq!(b.held(), ["mimic"]);
}

// rig:110
#[test]
fn searching_each_named_zone_limits_the_programs_and_allows_a_failed_stack_search() {
    let mut p = position(json!([]), &["muse", "corroder"], json!([]), &[]);
    p["runner"]["deck"] = json!(["mimic"]);
    p["runner"]["discard"] = json!(["yog_0"]);
    let mut start = Board::open(p);
    start.card("muse");
    for (zone, card) in [("Grip", "corroder"), ("Stack", "mimic"), ("Heap", "yog_0")] {
        let mut b = start.reopen();
        b.choose(|a| a["labelMessage"]["key"] == zone);
        let offers = b.offers();
        assert_eq!(
            offers
                .iter()
                .filter_map(|a| a["id"].as_str())
                .collect::<Vec<_>>(),
            [card]
        );
        if zone == "Stack" {
            let mut fail = b.reopen();
            fail.decline();
            assert_eq!(pile(&fail.game.rig), ["muse"]);
            assert_eq!(pile(&fail.game.runner.deck), ["mimic"]);
        }
        b.card(card);
        assert_eq!(
            installed(&b, card).unwrap().host,
            Some(installed(&b, "muse").unwrap().uid)
        );
    }
}

// rig:126
#[test]
fn hosting_a_grip_card_draws_a_replacement_and_cashing_out_restores_the_held_card() {
    let card = "read_write_share";
    let mut start = table(json!([]), &[card, "diesel"], json!([]), &[]);
    start.card(card);
    for use_it in [true, false] {
        let mut b = start.reopen();
        if use_it {
            b.card("diesel")
        } else {
            b.decline()
        }
        assert_eq!(
            pile(&b.game.runner.hand),
            [if use_it { "sure_gamble" } else { "diesel" }]
        );
        assert_eq!(b.held(), if use_it { vec!["diesel"] } else { vec![] });
        if use_it {
            b.card(card);
            assert_eq!(
                b.game
                    .runner
                    .deck
                    .iter()
                    .filter(|p| p.id.name() == "diesel")
                    .count(),
                2
            );
        }
    }
}

// rig:141
#[test]
fn an_install_ability_completes_the_new_cards_choice_and_pays_only_its_own_costs() {
    for (card, credits) in [("davinci", 24), ("savoir_faire", 20)] {
        let mut b = table(
            json!([{"id":card,"counters":{"power":2}}]),
            &["chameleon", "corroder"],
            json!([]),
            &[],
        );
        b.card(card);
        b.card("chameleon");
        b.mode("barrier");
        assert_eq!(b.game.runner.credits, credits);
        assert!(installed(&b, "chameleon").is_some());
        assert_eq!(pile(&b.game.runner.hand), ["corroder"]);
    }
}

// rig:150
#[test]
fn searching_only_viruses_costs_a_credit_even_if_declined() {
    let mut p = position(json!(["djinn"]), &[], json!([]), &[]);
    p["runner"]["deck"] = json!(["cache", "mimic", "imp"]);
    let mut start = Board::open(p);
    start.card("djinn");
    assert!(!start.offers().iter().any(|a| a["id"] == "mimic"));
    for take in [true, false] {
        let mut b = start.reopen();
        if take {
            b.card("imp")
        } else {
            b.decline()
        }
        assert_eq!(b.game.runner.credits, 23);
        assert_eq!(
            pile(&b.game.runner.hand),
            if take { vec!["imp"] } else { vec![] }
        );
        assert_eq!(b.game.runner.deck.len(), if take { 2 } else { 3 });
    }
}

// rig:161
#[test]
fn removing_the_program_returns_only_the_two_selected_heap_cards() {
    let mut p = position(
        json!([{"id":"trope","counters":{"power":2}}]),
        &[],
        json!([]),
        &[],
    );
    p["runner"]["discard"] = json!(["mimic", "cache", "imp"]);
    let mut b = Board::open(p);
    for card in ["trope", "imp", "cache"] {
        b.card(card);
    }
    assert_eq!(pile(&b.game.runner.discard), ["mimic"]);
    assert_eq!(pile(&b.game.runner.removed), ["trope"]);
    assert_eq!(b.game.runner.deck.len(), 5);
}

// rig:169
#[test]
fn after_virus_transfer_only_the_corp_can_see_and_select_the_hq_card() {
    let mut p = position(
        json!([{"id":"incubator","counters":{"virus":3}},"hemorrhage","imp"]),
        &[],
        json!([]),
        &[],
    );
    p["corp"]["hand"] = json!(["ice_wall", "hedge_fund"]);
    let mut b = Board::open(p);
    for card in ["incubator", "hemorrhage", "hemorrhage"] {
        b.card(card);
    }
    assert_eq!(b.game.side, Side::Corp);
    let runner = crate::view::view(&b.game, Side::Runner, &b.game.actions());
    assert!(
        !runner["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == "ice_wall")
    );
    b.card("ice_wall");
    assert_eq!(pile(&b.game.corp.discard), ["ice_wall"]);
    assert_eq!(installed(&b, "hemorrhage").unwrap().virus, 1);
}

// rig:181
#[test]
fn the_tag_removal_action_costs_two_clicks_even_for_zero_tags() {
    for n in [0u8, 2] {
        let mut p = position(json!(["misdirection"]), &[], json!([]), &[]);
        p["runner"]["tags"] = 3.into();
        let mut b = Board::open(p);
        b.card("misdirection");
        b.mode(n);
        assert_eq!(b.game.runner.credits, 24 - i16::from(n));
        assert_eq!(b.game.runner.tags, 3 - u16::from(n));
        assert_eq!(b.game.runner.clicks, 2);
    }
}

// rig:192
#[test]
fn moving_an_attachment_chooses_a_specific_ice_on_another_server() {
    for card in ["bishop", "rook", "knight", "ika", "hush"] {
        let mut p = position(json!([card]), &[], json!(["yagura", "ice_wall"]), &[]);
        p["servers"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"rd","ice":["vanilla","lotus_field"]}));
        let mut b = Board::open(p);
        if card == "hush" {
            b.game.rig[0].host = Some(b.game.servers[0].ice[0].uid);
        }
        b.card(card);
        b.card("vanilla");
        let rd = b.game.server("rd").unwrap();
        let target = &rd.ice[0];
        assert_eq!(target.id.name(), "vanilla");
        assert_eq!(installed(&b, card).unwrap().host, Some(target.uid));
    }
}

// rig:202
#[test]
fn promoting_a_pawn_installs_for_free_from_either_the_grip_or_the_heap() {
    let mut p = position(json!(["pawn"]), &["knight"], json!(["ice_wall"]), &[]);
    p["runner"]["discard"] = json!(["bishop"]);
    p["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"rd","ice":["yagura"]}));
    let mut start = Board::open(p);
    start.card("pawn");
    start.card("ice_wall");
    start.run("archives");
    start.pass();
    for card in ["knight", "bishop"] {
        let mut b = start.reopen();
        b.card(card);
        assert!(installed(&b, card).is_some());
        assert!(pile(&b.game.runner.discard).contains(&"pawn"));
        assert_eq!(b.game.runner.credits, 24);
    }
}
