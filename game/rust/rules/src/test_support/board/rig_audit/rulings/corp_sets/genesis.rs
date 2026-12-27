use super::super::kitara::effect;
use super::*;

// genesisCorp:6
#[test]
fn overadvancement_uses_printed_requirement_under_the_grid_and_spends_real_counters() {
    for name in [
        "project_atlas",
        "project_beale",
        "project_vitruvius",
        "braintrust",
    ] {
        let mut b = table();
        let grid = live(&mut b, "sansan_city_grid", "new");
        let server = site(&b, grid);
        let id = install(&mut b, name, &server);
        assert_eq!(b.game.requirement(piece(&b, id)), 2);
        edit(&mut b, id).advancement = 6;
        score(&mut b, id, &[]);
        let one = matches!(name, "project_beale" | "braintrust");
        assert_eq!(piece(&b, id).agenda, if one { 1 } else { 3 });
        match name {
            "project_beale" => assert_eq!(b.game.corp.points, 3),
            "braintrust" => {
                let ice = install(&mut b, "palisade", "hq");
                assert_eq!(
                    b.game.ice_rez_cost(piece(&b, ice)),
                    Some(price(&b, ice) - 1)
                );
            }
            _ => {
                let op = if name == "project_atlas" {
                    top(&mut b, "green_level_clearance")
                } else {
                    archived(&mut b, "green_level_clearance")
                };
                use_card(&mut b, id, &[Card(op)]);
                assert!(has(&b.game.corp.hand, op));
                assert_eq!(piece(&b, id).agenda, 2);
            }
        }
    }
}

// genesisCorp:44
#[test]
fn free_archer_keeps_its_oversight_condition_until_a_full_break() {
    let mut b = table();
    let ice = install(&mut b, "archer", "rd");
    let op = cast(&mut b, "oversight_ai", &[Card(ice)]);
    assert!(piece(&b, ice).rezzed);
    assert_eq!(piece(&b, op).host, Some(ice));
    let ai = put(&mut b, "crypsis");
    edit(&mut b, ai).virus = 1;
    encounter(&mut b, "rd");
    let plan = b
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Encounter(AccessChoice::FullBreak{uid,..}) if *uid==ai))
        .unwrap();
    exact(&mut b, plan);
    complete(&mut b, &[]);
    assert!(has(&b.game.corp.discard, ice));
    assert!(has(&b.game.corp.discard, op));
}

// genesisCorp:58
#[test]
fn the_approach_swap_is_once_only_and_the_runner_can_continue_against_the_new_card() {
    let mut b = table();
    let outer = live(&mut b, "ice_wall", "rd");
    let next = hand(&mut b, "archer");
    let grid = live(&mut b, "midori", "rd");
    action(&mut b, Runner);
    b.run("rd");
    until(
        &mut b,
        &[Card(grid), Card(next), Branch(true), Answer(true)],
        |b| has(&b.game.corp.hand, outer),
    );
    assert!(installed(&b, next) && !piece(&b, next).rezzed);
    assert_eq!(b.game.run.as_ref().unwrap().ice, Some(next));
    let answer = show_jack_out(&b);
    assert!(answer, "{:?}", b.game.actions());
    until(&mut b, &[Branch(false), Answer(false)], |b| {
        b.game.side == Corp
    });
    assert_eq!(b.game.run.as_ref().unwrap().ice, Some(next));
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Ability{uid,..}if *uid==grid))
    );
}
fn show_jack_out(b: &Board) -> bool {
    b.game.actions().iter().any(|a| {
        matches!(
            a,
            Action::Answer(false) | Action::Encounter(AccessChoice::JackOut)
        )
    })
}

// genesisCorp:75
#[test]
fn sunset_preserves_advancement_for_commercialization_trick_and_ronin() {
    let mut b = table();
    let wall = install(&mut b, "ice_wall", "hq");
    edit(&mut b, wall).advancement = 3;
    let inside = install(&mut b, "archer", "hq");
    let ronin = live(&mut b, "ronin", "new");
    edit(&mut b, ronin).advancement = 2;
    effect(&mut b, "sunset", &[Site("hq"), Card(inside)]);
    assert_eq!(b.game.server("hq").unwrap().ice[0].uid, inside);
    let credits = b.game.corp.credits;
    effect(&mut b, "commercialization", &[Card(wall)]);
    assert_eq!(b.game.corp.credits, credits + 3);
    effect(
        &mut b,
        "trick_of_light",
        &[Card(ronin), Card(wall), Number(2)],
    );
    assert_eq!(
        (piece(&b, wall).advancement, piece(&b, ronin).advancement),
        (1, 4)
    );
    grip(&mut b, "sure_gamble", 5);
    b.game.corp.clicks = 1;
    use_card(&mut b, ronin, &[]);
    assert!(has(&b.game.corp.discard, ronin));
    assert_eq!(b.game.runner.hand.len(), 2);
}

// genesisCorp:98
#[test]
fn recurring_accounts_are_limited_to_their_purpose_and_server() {
    let mut b = table();
    let id = identity(&mut b, "weyland_consortium_because_we_built_it");
    edit(&mut b, id).credits = 1;
    live(&mut b, "simone_diego", "rd");
    let account = live(&mut b, "dedicated_server", "new");
    let wall = install(&mut b, "ice_wall", "rd");
    b.game.corp.credits = 0;
    assert_eq!(b.game.advance_funds(wall), 3);
    assert_eq!(b.game.rez_funds(wall), 2);
    assert_eq!(b.game.reserved_install_funds(), 0);
    rez(&mut b, wall, 1);
    assert_eq!(piece(&b, account).credits, 1);
    live(&mut b, "amazon_industrial_zone", "hq");
    let other = hand(&mut b, "ice_wall");
    b.game.install_corp(other, "hq".into(), 0).unwrap();
    settle(&mut b);
    complete(&mut b, &[Branch(true), Answer(true)]);
    assert_eq!(b.game.advance_funds(other), 1);
    assert!(piece(&b, other).rezzed);
}

// genesisCorp:118
#[test]
fn central_unlocks_remote_with_a_click_tax_and_a_tagged_success_takes_both_hits() {
    let mut b = fixture(Runner);
    identity(&mut b, "jinteki_replicating_perfection");
    let grid = live(&mut b, "ruhr_valley", "new");
    let remote = site(&b, grid);
    assert!(run::fees::prohibition(&b.game, b.game.server(&remote).unwrap()).is_some());
    b.game.ran.push("rd".into());
    let s = b.game.server(&remote).unwrap();
    assert!(run::fees::prohibition(&b.game, s).is_none());
    assert_eq!(run::fees::quote(&b.game, s).clicks, 1);
    live(&mut b, "hokusai_grid", "rd");
    live(&mut b, "dedicated_response_team", "new");
    grip(&mut b, "sure_gamble", 5);
    b.game.runner.tags = 1;
    attack(&mut b, "rd", &[Access("leave")]);
    assert_eq!(b.game.runner.hand.len(), 2);
}

// genesisCorp:139
#[test]
fn net_police_tracks_link_and_trace_margins_limit_targets_and_tags() {
    let mut b = table();
    let access = put(&mut b, "access_to_globalsec");
    let police = live(&mut b, "net_police", "new");
    assert_eq!(piece(&b, police).credits, 1);
    let expensive = put(&mut b, "grimoire");
    let cheap = put(&mut b, "akamatsu_mem_chip");
    b.game.successful_last_turn = true;
    b.game.stolen_last_turn = true;
    b.game.runner.credits = 0;
    cast(
        &mut b,
        "power_grid_overload",
        &[Card(expensive), Card(cheap)],
    );
    assert!(has(&b.game.runner.discard, cheap));
    assert!(installed(&b, expensive));
    cast(&mut b, "midseason_replacements", &[]);
    assert_eq!(b.game.runner.tags, 5);
    cast(&mut b, "foxfire", &[Card(access)]);
    assert!(has(&b.game.runner.discard, access));
}

// genesisCorp:158
#[test]
fn a_datapool_tag_unlocks_both_operations_and_freelancer_trashes_two() {
    let mut b = table();
    let pool = award(&mut b, "restructured_datapool", &[]);
    let targets = [(); 3].map(|_| put(&mut b, "armitage_codebusting"));
    b.game.runner.credits = 0;
    use_card(&mut b, pool, &[]);
    cast(&mut b, "big_brother", &[]);
    assert_eq!(b.game.runner.tags, 3);
    cast(&mut b, "freelancer", &[Card(targets[0]), Card(targets[1])]);
    assert!(targets[..2].iter().all(|&u| has(&b.game.runner.discard, u)));
    assert!(installed(&b, targets[2]));
}

// genesisCorp:172
#[test]
fn edge_counts_unrezzed_ice_encryption_is_local_and_fetal_charges_even_in_archives() {
    ruling!(
        [1283],
        "Fetal AI charges two credits from Archives. Encryption protects only installed cards, and Edge of World counts inactive ice too"
    );
    let mut b = fixture(Runner);
    identity(&mut b, "haas_bioroid_stronger_together");
    let edge = install(&mut b, "edge_of_world", "new");
    let remote = site(&b, edge);
    let viktor = live(&mut b, "viktor_1_0", &remote);
    install(&mut b, "ice_wall", &remote);
    assert_eq!(
        run::strength(&b.game, viktor),
        piece(&b, viktor).id.card().strength.map(|n| n + 1)
    );
    live(&mut b, "encryption_protocol", "new");
    let hq = hand(&mut b, "edge_of_world");
    let printed = piece(&b, hq).id.card().trash.unwrap();
    assert_eq!(b.game.trash_cost(piece(&b, edge)), Some(printed + 1));
    assert_eq!(b.game.trash_cost(piece(&b, hq)), Some(printed));
    grip(&mut b, "sure_gamble", 6);
    b.game.corp.credits = 3;
    access(&mut b, edge, &[Branch(true), Answer(true), Access("leave")]);
    assert_eq!(b.game.runner.core, 2);
    let fetal = top(&mut b, "fetal_ai");
    let grip = b.game.runner.hand.len();
    b.game.runner.credits = 1;
    breach(&mut b, Central::Rd, &[]);
    assert_eq!(b.game.runner.hand.len(), grip - 2);
    assert!(has(&b.game.corp.deck, fetal));
    let p = b.game.corp.deck.remove(0);
    b.game.corp.discard.push(p);
    b.game.runner.credits = 2;
    breach(&mut b, Central::Archives, &[Access("steal")]);
    assert_eq!(b.game.runner.hand.len(), grip - 2);
    assert_eq!(b.game.runner.credits, 0);
    assert!(has(&b.game.runner.scored, fetal));
}

// genesisCorp:200
#[test]
fn payouts_spend_hosted_credits_and_corporate_war_checks_the_actual_pool() {
    let mut b = table();
    let marked = live(&mut b, "marked_accounts", "new");
    let contracts = live(&mut b, "private_contracts", "new");
    let eve = live(&mut b, "eve_campaign", "new");
    b.game.corp.credits = 1;
    use_card(&mut b, marked, &[]);
    use_card(&mut b, contracts, &[]);
    start_triggers(&mut b, &[]);
    assert_eq!(
        [
            b.game.corp.credits,
            piece(&b, marked).credits,
            piece(&b, contracts).credits,
            piece(&b, eve).credits
        ],
        [6, 2, 12, 14]
    );
    award(&mut b, "corporate_war", &[]);
    assert_eq!(b.game.corp.credits, 0);
    b.game.corp.credits = 7;
    award(&mut b, "corporate_war", &[]);
    assert_eq!(b.game.corp.credits, 14);
}

// genesisCorp:219
#[test]
fn executive_retreat_cycles_hq_and_exchanges_a_click_and_counter_for_five_cards() {
    let mut b = table();
    identity(&mut b, "nbn_the_world_is_yours");
    assert_eq!(b.game.hand_limit(Corp), 6);
    deck(&mut b, "hedge_fund", 6);
    grip(&mut b, "hedge_fund", 3);
    let returned = hand(&mut b, "corporate_war");
    cast(&mut b, "rework", &[Card(returned)]);
    assert!(has(&b.game.corp.deck, returned));
    let retreat = award(&mut b, "executive_retreat", &[]);
    assert!(b.game.corp.hand.is_empty());
    b.game.corp.clicks = 2;
    use_card(&mut b, retreat, &[]);
    assert_eq!(b.game.corp.clicks, 1);
    assert_eq!(b.game.corp.hand.len(), 5);
    assert_eq!(piece(&b, retreat).agenda, 0);
    let pool = b.game.corp.credits;
    cast(&mut b, "green_level_clearance", &[]);
    assert_eq!(b.game.corp.credits, pool + 2);
    assert_eq!(b.game.corp.hand.len(), 6);
}

// genesisCorp:241
#[test]
fn mandatory_upgrades_funds_a_second_contract_activation() {
    let mut b = table();
    award(&mut b, "mandatory_upgrades", &[]);
    let contracts = award(&mut b, "government_contracts", &[]);
    b.game.corp.clicks = b.game.corp_clicks() as u8;
    b.game.corp.credits = 0;
    use_card(&mut b, contracts, &[]);
    use_card(&mut b, contracts, &[]);
    assert_eq!((b.game.corp.clicks, b.game.corp.credits), (0, 8));
}
