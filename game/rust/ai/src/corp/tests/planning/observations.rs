use super::*;
use crate::{ARCHITECT, Memory, Seat};
use trace7_rules::observation::PickPurpose;
use trace7_rules::{Side, observation::Observation};

fn menu(t: &Office, side: Side) -> Observation {
    let mut game = t.game.clone();
    game.side = side;
    game.active = side;
    game.phase = Phase::Action;
    game.observe(side, &game.actions()).unwrap()
}
fn learn(memory: &mut Memory, v: &Observation) -> Vec<&'static str> {
    memory.knowledge.observe(v, ARCHITECT, true);
    memory.knowledge.prefix().map(|id| id.name()).collect()
}
fn read(t: &mut Office) -> Vec<&'static str> {
    let v = t.observe();
    learn(&mut t.memory, &v)
}
fn settle(t: &mut Office) {
    for _ in 0..40 {
        if t.game.phase == Phase::Action {
            return;
        }
        if t.game.phase == Phase::Response && t.game.can_combine() {
            t.game.combine().unwrap();
        } else {
            let menu = t.game.actions();
            t.apply(
                menu.iter()
                    .find(|a| **a == Action::Continue)
                    .unwrap_or(&menu[0])
                    .clone(),
            );
        }
    }
    panic!("unsettled menu {:?}", t.game.actions());
}

#[test]
fn an_indexed_access_moves_to_hq_then_expires_on_install_and_shuffle() {
    let mut t = rig(&[("palisade", 1), ("hedge_fund", 8)]);
    t.top("palisade");
    t.apply(Action::Run("rd".into()));
    play(&mut t, true);
    assert_eq!(read(&mut t), ["palisade"]);
    assert!(learn(&mut Memory::default(), &menu(&t, Corp)).is_empty());
    t.game.side = Corp;
    t.game.active = Corp;
    t.apply(Action::Draw);
    settle(&mut t);
    let v = menu(&t, Runner);
    assert!(learn(&mut t.memory, &v).is_empty());
    assert_eq!(
        t.memory.knowledge.known_hq().collect::<Vec<_>>(),
        [id("palisade").unwrap()]
    );
    t.choose(|a| a.id == id("palisade").ok() && a.server.as_deref() == Some("hq"));
    settle(&mut t);
    let v = menu(&t, Runner);
    learn(&mut t.memory, &v);
    assert!(t.memory.knowledge.known_hq().next().is_none());
    t.game.active = Runner;
    t.game.side = Runner;
    t.apply(Action::Run("rd".into()));
    play(&mut t, true);
    assert_eq!(read(&mut t), ["hedge_fund"]);
    let mut shuffled = menu(&t, Runner);
    shuffled.corp_shuffles += 1;
    assert!(learn(&mut t.memory, &shuffled).is_empty());
    assert!(learn(&mut t.memory, &shuffled).is_empty());
}

fn start(t: &mut Office, scripted: bool) {
    t.game.reopen_response(Runner).unwrap();
    t.game.phase = Phase::Start;
    t.game.corp.clicks = 3;
    for _ in 0..90 {
        if t.game.phase == Phase::Action {
            return;
        }
        if t.game.phase == Phase::Response && t.game.can_combine() {
            t.game.combine().unwrap();
            continue;
        }
        if t.game.side == Corp && !scripted {
            let selected = t.step();
            if selected.pick_purpose == Some(PickPurpose::Predict) {
                // The memory checkpoint immediately after prediction,
                // before observing any subsequent mandatory draw.
                assert_eq!(t.memory.knowledge.top(), id("ping").ok());
            }
            continue;
        }
        let menu = t.game.actions();
        let v = t.observe();
        let i = v
            .offers
            .iter()
            .position(|a| {
                a.id == id("public_health_portal").ok()
                    || a.id == id("hedge_fund").ok()
                    || a.answer == Some(a.pick_purpose != Some(PickPurpose::Draw))
            })
            .or_else(|| menu.iter().position(|a| *a == Action::Continue))
            .unwrap_or(0);
        t.apply(menu[i].clone());
    }
    panic!("unsettled start {:?}", t.game.actions())
}

#[test]
fn a_turn_start_reveal_proves_the_draw_only_until_private_reordering() {
    for reorder in [false, true] {
        let mut t = Office::standard();
        t.live("public_health_portal", "new");
        let rearrange = reorder.then(|| t.live("federal_fundraising", "new"));
        t.top("offworld_office");
        start(&mut t, true);
        if let Some(asset) = rearrange {
            let slot = t.site(asset);
            let card = t.game.server_mut(&slot).unwrap().root.pop().unwrap();
            t.game.corp.discard.push(card);
        }
        let mut memory = Memory::default();
        learn(&mut memory, &menu(&t, Runner));
        assert_eq!(
            memory
                .knowledge
                .known_hq()
                .map(|p| p.name())
                .collect::<Vec<_>>(),
            if reorder {
                vec![]
            } else {
                vec!["offworld_office"]
            }
        );
        assert_eq!(
            t.game.corp.hand[0].id.name(),
            if reorder {
                "hedge_fund"
            } else {
                "offworld_office"
            }
        );
    }
}

#[test]
fn an_announced_fracter_changes_scoring_defense_until_damage_removes_it() {
    let mut t = Office::listed(&[("sure_gamble", 8), ("cleaver", 1)]);
    let u = t.live("palisade", "new");
    let site = t.site(u);
    t.add("cleaver");
    let mut v = t.observe();
    let stopped = |v: &Observation, t: &mut Office| {
        learn(&mut t.memory, v);
        let seat = Seat::new(v, &t.memory, t.context());
        seat.coverage_after(seat.server(&site), 5, None).stop
    };
    assert!(stopped(&v, &mut t));
    v.reveals.push(trace7_rules::observation::Card {
        id: id("cleaver").ok(),
        ..Default::default()
    });
    assert!(!stopped(&v, &mut t));
    assert!(t.memory.knowledge.held("cleaver"));
    v.runner.discard.append(&mut v.reveals);
    v.runner.hand_size = 0;
    assert!(stopped(&v, &mut t));
    assert!(!t.memory.knowledge.held("cleaver"));
}

#[test]
fn a_disclosed_subtype_grant_needs_an_installed_breaker() {
    for armed in [false, true] {
        let mut t = Office::listed(&[("sure_gamble", 8), ("pelangi", 1), ("unity", 1)]);
        let u = t.live("ice_wall", "new");
        let site = t.site(u);
        if armed {
            t.rig("unity");
        }
        t.add("pelangi");
        let mut v = t.observe();
        let guard = |v: &Observation, t: &mut Office| {
            learn(&mut t.memory, v);
            let seat = Seat::new(v, &t.memory, t.context());
            seat.coverage_after(seat.server(&site), 5, None)
        };
        assert!(guard(&v, &mut t).stop);
        v.reveals.push(trace7_rules::observation::Card {
            id: id("pelangi").ok(),
            ..Default::default()
        });
        let announced = guard(&v, &mut t);
        assert_eq!(announced.stop, !armed);
        assert_eq!(announced.single_use, armed);
    }
}

fn prepare(cards: &[&str]) -> Office {
    let mut t = Office::listed(&[("sure_gamble", 8)]);
    t.identity("epiphany_analytica_nations_undivided");
    t.game.corp.identity.power = 3;
    for print in cards.iter().rev() {
        t.top(print);
    }
    t
}
fn inspect(t: &mut Office) -> Vec<&'static str> {
    t.choose(|a| a.kind == "ability" && a.id == id("epiphany_analytica_nations_undivided").ok());
    let v = t.observe();
    let known = learn(&mut t.memory, &v);
    let decline = v
        .offers
        .iter()
        .find(|a| a.mode.as_deref() == Some("decline") || a.answer == Some(false))
        .unwrap();
    t.memory.knowledge.remember(&v, ARCHITECT, decline);
    t.choose(|a| a == decline);
    settle(t);
    known
}

#[test]
fn the_owner_remembers_all_three_cards_of_a_filtered_look_then_forgets_after_a_reorder() {
    let mut t = prepare(&["hedge_fund", "ping"]);
    let rd = ["hedge_fund", "ping", "hedge_fund"];
    assert_eq!(inspect(&mut t), rd);
    assert_eq!(read(&mut t), rd);
    assert!(t.memory.knowledge.declined_install(t.game.turn));
    assert!(learn(&mut Memory::default(), &menu(&t, Runner)).is_empty());
    t.apply(Action::Draw);
    settle(&mut t);
    t.live("balanced_coverage", "new");
    let before = t.game.corp.credits;
    start(&mut t, false);
    assert_eq!(t.game.corp.credits, before + 2);
    let mut moved = t.observe();
    moved.corp_shuffles += 1;
    assert!(learn(&mut t.memory, &moved).is_empty());
}

#[test]
fn draw_and_fund_the_known_tag_punishment_with_exactly_three_clicks() {
    let mut t = prepare(&["end_of_the_line", "ping"]);
    t.game.runner.tags = 1;
    t.game.corp.identity.power = 2;
    for _ in 0..3 {
        t.add("sure_gamble");
    }
    t.opponent = pool(&[("sure_gamble", 11)]);
    inspect(&mut t);
    t.game.corp.credits = 2;
    t.game.corp.clicks = 3;
    let mut actions = vec![];
    for _ in 0..3 {
        if t.game.winner.is_some() {
            break;
        }
        actions.push(name(&t.act()));
    }
    assert_eq!(actions, ["draw", "credit", "end_of_the_line"]);
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn leave_a_cover_card_above_the_prize_after_the_mandatory_draw() {
    let mut t = prepare(&["hedge_fund", "ping", "offworld_office"]);
    t.game.runner.points = 5;
    t.live("csr_campaign", "new");
    inspect(&mut t);
    start(&mut t, false);
    assert_eq!(read(&mut t), ["ping", "offworld_office"]);
}

#[test]
fn scoring_requires_a_sacrifice_and_only_surviving_first_agenda_assets_do_damage() {
    let mut t = rig(&[
        ("azef_protocol", 1),
        ("phat_gioan_baotixita", 1),
        ("palisade", 2),
    ]);
    let prize = t.put("azef_protocol", "new");
    let agenda = t.game.piece_mut(prize).unwrap();
    agenda.faceup = true;
    agenda.advancement = 2;
    t.add("sure_gamble");
    t.add("sure_gamble");
    let exposure = |t: &Office| {
        let v = menu(t, Runner);
        let danger = Seat::new(&v, &t.memory, t.context()).score_exposure();
        let v = menu(t, Corp);
        let list = pool(&[("sure_gamble", 8)]);
        let mut context = t.context();
        context.opponent = Some(&list);
        let office = Seat::new(&v, &t.memory, context);
        let p = &office.server(&t.site(prize)).root[0];
        (danger, office.lethal_score_after(p, 5))
    };
    assert_eq!(exposure(&t), (0, false));
    let asset = t.live("phat_gioan_baotixita", "new");
    t.game.piece_mut(asset).unwrap().power = 2;
    assert_eq!(exposure(&t), (2, false));
    t.live("palisade", &t.site(prize));
    assert_eq!(exposure(&t), (5, true));
    assert_eq!(t.pick().server, Some(t.site(asset)));
    t.live("palisade", &t.site(asset));
    assert_eq!(t.pick().kind, "draw");
}

#[test]
fn a_steal_payment_requires_both_resources_or_leaves_both_untouched() {
    let mut t = rig(&[("offworld_office", 2)]);
    t.identity("thule_subsea_safety_below");
    let v = t.observe();
    let seat = Seat::new(&v, &t.memory, t.context());
    for (mut clicks, mut cash, damage, remaining) in
        [(1, 2, 0, (0, 0)), (0, 2, 1, (0, 2)), (1, 1, 1, (1, 1))]
    {
        assert_eq!(seat.after_steal(&mut clicks, &mut cash), damage);
        assert_eq!((clicks, cash), remaining);
    }
}

#[test]
fn a_disclosed_transfer_identifies_one_grip_card_and_clipping_leaves_no_guess() {
    let mut t = Office::listed(&[("cleaver", 1), ("swift", 1), ("sure_gamble", 8)]);
    t.add("cleaver");
    t.add("swift");
    let mut v = t.observe();
    assert_eq!(v.runner.hand_size, 2);
    // A replay reader must resolve links before giving the seat a public
    // print. Neither wire ordinals nor opaque event IDs enter the policy.
    for disclosed in [true, false] {
        v.reveals.clear();
        if disclosed {
            v.reveals.push(trace7_rules::observation::Card {
                id: id("cleaver").ok(),
                ..Default::default()
            });
        }
        let mut memory = Memory::default();
        learn(&mut memory, &v);
        assert_eq!(memory.knowledge.held("cleaver"), disclosed);
        assert!(!memory.knowledge.held("swift"));
    }
}

#[test]
fn the_top_install_quotes_and_develops_only_the_ice_in_the_private_look() {
    use trace7_rules::observation::Interaction;
    for unknown in ["spin_doctor", "offworld_office"] {
        let mut t = prepare(&["hedge_fund", "ping", "hedge_fund", unknown]);
        t.put("palisade", "hq");
        t.game.corp.credits = 5;
        t.choose(|a| {
            a.kind == "ability" && a.id == id("epiphany_analytica_nations_undivided").ok()
        });
        let v = t.observe();
        assert!(!v.offers.iter().any(|a| a.id == id(unknown).ok()));
        let ice = t.pick();
        assert_eq!(ice.id, id("ping").ok());
        let Some(Interaction::InstallSites(sites)) = ice.interaction else {
            panic!("missing quoted sites")
        };
        assert!(sites.iter().any(|(s, fee)| s == "hq" && *fee == 1));
        assert!(sites.iter().any(|(s, fee)| s == "rd" && *fee == 0));
        assert!(learn(&mut Memory::default(), &menu(&t, Runner)).is_empty());
        t.step();
        assert_eq!(t.step().server.as_deref(), Some("rd"));
        assert_eq!(t.game.corp.credits, 5);
        assert_eq!(t.game.corp.identity.power, 2);
    }
}
