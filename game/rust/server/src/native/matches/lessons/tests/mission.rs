use super::*;
use trace7_rules::{
    Action, Deck, Game, Phase, id, mission::Mission, run::Choice as RunChoice, setup::Setup,
};

fn step(m: &mut ManualMatch, action: Action) {
    let actor = m.trusted_game().side;
    let menu = m.menu(actor);
    let index = menu
        .iter()
        .position(|a| *a == action)
        .unwrap_or_else(|| panic!("Expected {action:?}, got {menu:?}"));
    let revision = m.revision();
    m.begin_revision((revision + 1) as u32);
    m.apply(actor, revision, index).unwrap();
}

#[test]
fn the_seventh_point_supersedes_receipt_and_links_to_the_archives_steal_for_both_seats() {
    let deck = |identity, filler| Deck {
        identity: id(identity).unwrap(),
        format: "open".into(),
        copies: vec![id(filler).unwrap(); 40],
    };
    let mut decks = [
        deck("the_syndicate_profit_over_principle", "hedge_fund"),
        deck("the_catalyst_convention_breaker", "sure_gamble"),
    ];
    let office = id("offworld_office").unwrap();
    decks[0].copies[0] = office;
    let plain = ManualMatch::opened(Game::recorded_deal("plain", decks.clone(), None).unwrap());
    assert!(board::view(&plain, Runner).get("mission").is_none());
    let mut setup = Setup::default();
    setup.corp.discard.push(office);
    let mut g = Game::recorded_deal(
        "mission",
        decks,
        Some((Mission::new("receipt").unwrap(), setup)),
    )
    .unwrap();
    g.runner.points = 5;
    let mut m = ManualMatch::opened(g);
    step(&mut m, Action::Keep);
    step(&mut m, Action::Keep);
    for _ in 0..70 {
        let g = m.trusted_game();
        let menu = m.menu(g.side);
        let steal = Action::Encounter(RunChoice::Steal);
        if menu.contains(&steal) {
            assert_eq!(g.mission_view().unwrap().targets, ["archives"]);
            let previous = Slots::capture(&m);
            step(&mut m, steal);
            let mut events = Events::capture(&m);
            events.bind_slots(&previous);
            for side in [Runner, Corp] {
                let mut view = board::view(&m, side);
                events.project(&m, side, Runner, "choice", &mut view);
                let steal = view["events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|e| e["kind"] == "steal")
                    .unwrap();
                let reference = steal["eventId"].as_str().unwrap();
                assert_eq!(view["winCondition"], "points");
                assert_eq!(
                    view["agendaWin"],
                    json!({"source":"offworld_office","from":"archives","previous":5,"at":steal["at"],"event":reference})
                );
                assert_eq!(
                    view["resultCause"],
                    json!({"kind":"event","event":reference})
                );
            }
            return;
        }
        let site = g.mission_view().unwrap().targets[0];
        let next = [
            Action::Run(site.into()),
            Action::EndTurn,
            Action::Credit,
            Action::Continue,
        ]
        .into_iter()
        .find(|a| menu.contains(a))
        .unwrap_or_else(|| menu[0].clone());
        step(&mut m, next);
    }
    panic!("Did not reach the qualifying steal");
}

#[test]
fn envelopes_preserves_hidden_root_stock_across_mulligan_and_allocates_the_fourth_remote() {
    let open = || {
        let corp = deck::preset("undertow", trace7_command::Side::Corp).unwrap();
        let runner = deck::preset("conduit", trace7_command::Side::Runner).unwrap();
        let pair = Pair::new(corp.registration, runner.registration).unwrap();
        let game = ManualMatch::mission("envelopes", pair, "envelopes", None).unwrap();
        (game, corp.wire)
    };
    let (mut game, corp) = open();
    let frame = |game: &ManualMatch| [Corp, Runner].map(|side| board::view(game, side));
    let first = frame(&game);
    assert_eq!(first, frame(&open().0));
    assert_eq!(first[0]["mission"], first[1]["mission"]);
    let targets = |v: &Value| v["mission"]["targets"].as_array().unwrap().len();
    assert_eq!(targets(&first[1]), 3);
    for site in first[1]["servers"].as_array().unwrap() {
        for pile in ["root", "ice"] {
            assert!(
                site[pile]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|p| p.get("id").is_none())
            );
        }
    }
    let g = game.trusted_game();
    let mut stock = std::collections::BTreeMap::new();
    for p in g
        .corp
        .hand
        .iter()
        .chain(&g.corp.deck)
        .chain(&g.corp.discard)
        .chain(g.servers.iter().flat_map(|s| s.root.iter().chain(&s.ice)))
    {
        *stock.entry(p.id.name()).or_insert(0) += 1;
    }
    assert_eq!(json!(stock), corp["cards"]);
    step(&mut game, Action::Mulligan);
    step(&mut game, Action::Keep);
    for _ in 0..20 {
        if game.trusted_game().phase == Phase::Action {
            break;
        }
        step(&mut game, Action::Continue);
    }
    let install = game
        .menu(Corp)
        .iter()
        .find(|a| match a {
            Action::Install {
                uid,
                server: Some(site),
                ..
            } if site == "new" => game
                .trusted_game()
                .piece(*uid)
                .is_some_and(|p| p.id.card().kind != trace7_rules::Kind::Ice),
            _ => false,
        })
        .cloned()
        .unwrap_or_else(|| panic!("Missing new remote among {:?}", game.menu(Corp)));
    step(&mut game, install);
    assert!(
        game.trusted_game()
            .server("remote4")
            .is_some_and(|s| s.root.len() == 1)
    );
    assert_eq!(targets(&board::view(&game, Corp)), 4);
    assert_eq!(targets(&first[1]), 3);
}

#[test]
fn corp_waits_for_the_installed_agenda_to_be_eligible_for_seamless_launch() {
    let corp = deck::preset("boosted-corp", trace7_command::Side::Corp).unwrap();
    let runner = deck::preset("boosted-runner", trace7_command::Side::Runner).unwrap();
    let pair = Pair::new(corp.registration, runner.registration).unwrap();
    let mut m = ManualMatch::mission("corp-intro-32", pair, "line", None).unwrap();
    let mut timing = Timing::smart();
    timing.configure(&mut m);
    let mut advance = |m: &mut ManualMatch, action| {
        step(m, action);
        timing.settle(m).unwrap();
    };
    advance(&mut m, Action::Keep);
    advance(&mut m, Action::Keep);
    let install = m
        .menu(Corp)
        .iter()
        .find(|a| {
            matches!(a,Action::Install{uid,server:Some(s),..}
        if s=="remote1" && m.trusted_game().piece(*uid).unwrap().id.name()=="offworld_office")
        })
        .unwrap()
        .clone();
    advance(&mut m, install);
    let root = |side, m: &ManualMatch| {
        let v = board::view(m, side);
        v["servers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "remote1")
            .unwrap()["root"][0]
            .clone()
    };
    let hidden = root(Runner, &m);
    assert!(hidden.get("id").is_none() && hidden.get("installedThisTurn").is_none());
    assert_eq!(root(Corp, &m)["installedThisTurn"], true);
    let launch = id("seamless_launch").unwrap();
    let seat = m.observation(Corp).unwrap();
    assert!(seat.offers.iter().any(|a| a.id == Some(launch)));
    let selected = trace7_ai::choose(&seat, 2).unwrap();
    assert_ne!(seat.offers[selected].id, Some(launch));
    for _ in 0..50 {
        let g = m.trusted_game();
        if g.turn == 2 && g.phase == Phase::Action && g.side == Corp {
            break;
        }
        let next = m
            .menu(g.side)
            .iter()
            .find(|a| matches!(a, Action::Credit | Action::EndTurn | Action::Continue))
            .unwrap()
            .clone();
        advance(&mut m, next);
    }
    assert_eq!(m.trusted_game().turn, 2);
    assert!(root(Corp, &m).get("installedThisTurn").is_none());
    for i in 0..2 {
        let v = m.observation(Corp).unwrap();
        let selected = trace7_ai::choose(&v, 2).unwrap();
        if i == 0 {
            assert_eq!(v.offers[selected].id, Some(launch));
        }
        let a = m.menu(Corp)[selected].clone();
        advance(&mut m, a);
    }
    assert_eq!(root(Corp, &m)["counters"]["advancement"], 2);
}
