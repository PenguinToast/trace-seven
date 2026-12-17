use super::*;
use crate::{catalog::id, menu::test_game};

fn menu(g: &Game) -> Vec<Action> {
    let mut out = vec![];
    g.actions(&mut out);
    out
}

fn choose(g: &mut Game, f: impl Fn(&Action) -> bool) {
    let actions = menu(g);
    let a = actions
        .iter()
        .find(|a| f(a))
        .unwrap_or_else(|| panic!("{:?}: {actions:?}", g.phase));
    g.apply(*a).unwrap();
}

fn first(g: &mut Game) {
    choose(g, |a| a.kind == "play" && a.hand == Some(0));
}

#[test]
fn caveat_emptor_rewards_stack_and_offset_before_the_next_turn() {
    let mut g = test_game(Side::Corp, &["caveat_emptor"], 3, 10);
    g.delayed.next_clicks = -1;
    first(&mut g);
    let paid = g.credits[0];
    for (i, (reward, change)) in [(6, -2), (10, 0)].into_iter().enumerate() {
        let mut t = g.clone();
        t.apply(menu(&t)[i]).unwrap();
        assert_eq!(
            (t.credits[0], t.delayed.next_clicks),
            (paid + reward, change)
        );
    }
}

#[test]
fn oppo_research_checks_threat_and_affordability_after_reality_plus() {
    let mut g = test_game(Side::Corp, &["oppo_research"], 3, 5);
    g.rig.stole = true;
    g.identities[0] = id("nbn_reality_plus").unwrap();
    g.points[1] = 3;
    first(&mut g);
    assert_eq!((g.phase, g.tags, g.credits[0]), (Phase::Identity, 2, 3));
    let mut draw = g.clone();
    choose(&mut draw, |a| a.mode == Some("draw"));
    assert_eq!((draw.phase, draw.tags, draw.credits[0]), (Phase::End, 2, 3));
    choose(&mut g, |a| a.mode == Some("gain"));
    assert_eq!((g.phase, g.clicks[0]), (Phase::Effect, 2));
    assert_eq!(menu(&g)[0].purpose, Some("optional"));
    let mut decline = g.clone();
    choose(&mut decline, |a| a.answer == Some(false));
    assert_eq!((decline.tags, decline.credits[0]), (2, 5));
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!((g.phase, g.tags, g.credits[0]), (Phase::End, 4, 0));
    assert_eq!(g.clicks[0], 0);
    assert_eq!(g.discard[0], [id("oppo_research").unwrap()]);

    let mut rich = test_game(Side::Corp, &["oppo_research"], 3, 12);
    rich.rig.stole = true;
    rich.points[0] = 2;
    let mut early = rich.clone();
    first(&mut early);
    assert_eq!((early.phase, early.tags), (Phase::End, 2));
    rich.points[0] = 3;
    first(&mut rich);
    choose(&mut rich, |a| a.answer == Some(true));
    assert_eq!((rich.phase, rich.tags, rich.credits[0]), (Phase::End, 4, 5));
}

#[test]
fn reanimation_offers_replacements_first_and_reveals_only_the_unaffordable_new_copy() {
    let mut g = test_game(Side::Corp, &["pharos", "reanimation_protocol"], 3, 3);
    let ice = id("pharos").unwrap();
    g.archive(ice, true);
    choose(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
    g.servers.sites[3].ice[0].advancement = 1;
    choose(&mut g, |a| a.kind == "continue");
    choose(&mut g, |a| a.kind == "continue");
    first(&mut g);
    choose(&mut g, |a| a.archives == Some(0));
    choose(&mut g, |a| a.server == Some("remote1"));
    assert_eq!(g.phase, Phase::Replace);
    let mut replace = g.clone();
    choose(&mut replace, |a| a.site == Some(("remote1", true, 0)));
    assert!(replace.servers.sites[3].ice.is_empty());
    assert_eq!(menu(&replace)[0].contribution, Some(0));
    choose(&mut replace, |a| a.contribution == Some(0));
    assert_eq!(replace.servers.sites[3].ice.len(), 1);
    assert!(replace.servers.sites[3].ice[0].rezzed);
    assert_eq!((replace.bad_pub, replace.credits[0]), (1, 1));

    choose(&mut g, |a| a.mode == Some("decline"));
    assert_eq!(menu(&g)[0].contribution, Some(1));
    assert_eq!(menu(&g)[1].contribution, Some(0));
    choose(&mut g, |a| a.contribution == Some(5));
    let ice = &g.servers.sites[3].ice;
    assert_eq!(
        (ice.len(), ice[0].advancement, ice[1].advancement),
        (2, 1, 0)
    );
    assert!(!ice[0].seen && ice[1].seen && !ice[1].rezzed);
    assert_eq!((g.bad_pub, g.credits[0], g.phase), (0, 1, Phase::Response));
}

#[test]
fn nuvem_pays_on_cultivate_trash_before_recovery_and_only_once() {
    let mut g = test_game(Side::Corp, &["cultivate"], 3, 5);
    g.identities[0] = id("nuvem_sa_law_of_the_land").unwrap();
    g.deal.corp.deck = ["palisade", "winchester", "tithe"]
        .map(|name| id(name).unwrap())
        .to_vec();
    first(&mut g);
    assert_eq!(g.credits[0], 5);
    choose(&mut g, |a| a.id == id("winchester").ok());
    assert_eq!(menu(&g)[0].purpose, Some("recover"));
    assert_eq!(g.credits[0], 7);
    assert_eq!(g.archives_public, [false]);
    choose(&mut g, |a| a.id == id("palisade").ok());
    choose(&mut g, |a| a.purpose == Some("order"));
    assert_eq!(g.phase, Phase::Identity);
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!(g.phase, Phase::Response);
    assert_eq!(g.credits[0], 7);
    assert_eq!(g.archives_public, [false, true, false]);
}

#[test]
fn protection_counts_only_distinct_faceup_types_before_the_operation_is_archived() {
    let mut g = test_game(Side::Corp, &["armed_asset_protection"], 3, 2);
    g.archive(id("palisade").unwrap(), true);
    g.archive(id("tithe").unwrap(), true);
    g.archive(id("offworld_office").unwrap(), false);
    let mut public = g.clone();
    public.archives_public[2] = true;
    first(&mut g);
    first(&mut public);
    assert_eq!((g.credits[0], public.credits[0]), (4, 7));
    assert_eq!(g.discard[0].len(), 4);
}

#[test]
fn bigger_picture_does_not_pay_valentina_when_the_corp_removes_a_tag() {
    let mut g = test_game(Side::Runner, &["valentina_ferreira_carvalho"], 4, 10);
    first(&mut g);
    g.active = Side::Corp;
    g.side = Side::Corp;
    g.phase = Phase::Action;
    g.deal.corp.hand = vec![id("bigger_picture").unwrap()];
    g.clicks[0] = 3;
    g.credits = [2, 4];
    g.tags = 1;
    first(&mut g);
    choose(&mut g, |a| a.mode == Some("take"));
    choose(&mut g, |a| a.contribution == Some(1));
    assert_eq!((g.tags, g.credits), (0, [6, 0]));
}

#[test]
fn backroom_pays_a_tag_and_wins_without_becoming_a_scored_agenda_trigger() {
    let mut g = test_game(Side::Corp, &["backroom_machinations"], 1, 2);
    g.tags = 1;
    g.points[0] = i16::from(g.goals[0]) - 1;
    first(&mut g);
    assert_eq!(g.winner, Some(Side::Corp));
    assert_eq!((g.tags, g.scored_this_turn), (0, 0));
    assert_eq!(g.scored[0], [id("backroom_machinations").unwrap()]);
    assert!(g.discard[0].is_empty());
}

#[test]
fn measured_response_allows_preventing_a_flatline_at_exactly_eight_credits() {
    let mut g = test_game(Side::Corp, &["measured_response"], 1, 5);
    g.success = true;
    g.points[1] = 4;
    g.deal.runner.hand.truncate(3);
    g.credits[1] = 8;
    first(&mut g);
    assert_eq!(g.side, Side::Runner);
    let mut pay = g.clone();
    choose(&mut pay, |a| a.answer == Some(true));
    assert_eq!(
        (pay.phase, pay.side, pay.credits[1]),
        (Phase::Response, Side::Corp, 0)
    );
    choose(&mut g, |a| a.answer == Some(false));
    assert_eq!((g.winner, g.reason), (Some(Side::Corp), Some("flatline")));
    assert_eq!(g.deal.runner.hand, pay.deal.runner.hand);
}

#[test]
fn stronger_policing_reduces_only_the_next_runner_allotment() {
    let mut g = test_game(Side::Corp, &["active_policing"], 3, 2);
    g.points[1] = 3;
    g.rig.stole = true;
    first(&mut g);
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!((g.phase, g.clicks[0], g.credits[0]), (Phase::End, 0, 0));
    for _ in 0..2 {
        choose(&mut g, |a| a.kind == "continue");
    }
    assert_eq!((g.active, g.clicks[1]), (Side::Runner, 2));
    assert_eq!(g.delayed.next_clicks, 0);
}

#[test]
fn digital_rights_search_hides_rd_order_and_only_installs_in_a_remote() {
    let mut g = test_game(
        Side::Corp,
        &["digital_rights_management", "palisade", "spin_doctor"],
        3,
        2,
    );
    g.serial = 3;
    let agenda = id("offworld_office").unwrap();
    g.deal.corp.deck = vec![
        id("send_a_message").unwrap(),
        id("palisade").unwrap(),
        agenda,
    ];
    first(&mut g);
    let opts = menu(&g);
    assert_eq!(opts.len(), 3);
    assert_eq!(opts[0].id, Some(agenda));
    assert!(opts.iter().all(|a| a.deck_position.is_none()));
    choose(&mut g, |a| a.id == Some(agenda));
    assert!(
        menu(&g)
            .iter()
            .all(|a| a.id != Some(id("palisade").unwrap()))
    );
    let mut upgrade = g.clone();
    choose(&mut upgrade, |a| a.id == Some(id("spin_doctor").unwrap()));
    assert_eq!(
        menu(&upgrade).iter().map(|a| a.server).collect::<Vec<_>>(),
        [Some("new")]
    );
    choose(&mut g, |a| a.id == Some(agenda));
    choose(&mut g, |a| a.server == Some("new"));
    let root = g.servers.get_mut(("remote1", false, 0)).unwrap();
    assert_eq!(root.id, agenda);
    root.advancement = 4;
    assert!(!menu(&g).iter().any(|a| a.kind == "score"));
    g.serial += 2;
    assert!(menu(&g).iter().any(|a| a.kind == "score"));
}

#[test]
fn mandate_nested_play_keeps_click_and_offers_threat_bonus_after_income() {
    let mut g = test_game(
        Side::Corp,
        &[
            "sudden_commandment",
            "nonequivalent_exchange",
            "active_policing",
        ],
        1,
        3,
    );
    g.deal.corp.deck = vec![id("palisade").unwrap(), id("flood_the_market").unwrap()];
    g.rig.stole = true;
    g.points[0] = 3;
    first(&mut g);
    // The Terminal and the unaffordable Double are not eligible.
    assert_eq!(menu(&g).len(), 2);
    choose(&mut g, |a| a.hand == Some(0));
    assert_eq!(
        g.delayed.commandment.unwrap().0,
        id("sudden_commandment").unwrap()
    );
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!(g.credits[0], 7);
    assert_eq!(g.resolving, Some(id("sudden_commandment").unwrap()));
    assert!(g.delayed.commandment.is_none());
    choose(&mut g, |a| a.answer == Some(true));
    assert_eq!(
        (g.phase, g.credits[0], g.clicks[0]),
        (Phase::Response, 4, 1)
    );
    assert_eq!(
        g.discard[0],
        [
            id("nonequivalent_exchange").unwrap(),
            id("sudden_commandment").unwrap()
        ]
    );
}
