use super::*;

#[test]
fn cover_charge_earns_the_same_toll_from_empty_archives_or_hq() {
    for central in ["archives", "hq"] {
        let mut g = start("cover-charge");
        g.play([Play("clean_getaway"), Server(central), Pass]);
        if g.view()["phase"] == "access" {
            g.play([Leave]);
        }
        g.play([Run("remote1"), Pass]);
        g.choose("pay the Manegarm toll", |a| {
            a["mode"] == "pay" && a["creditCost"] == 5
        });
        g.play([Hidden, Steal]);
        assert_eq!(g.winner, Some(Runner));
    }
}

#[test]
fn change_of_address_requires_both_steals_across_the_ice_swap() {
    let mut g = start("change-of-address");
    g.play([Run("hq"), Break("unity"), Pass, Steal]);
    assert_eq!(g.winner, None);
    g.play([
        Pick("flyswatter"),
        Run("remote1"),
        Break("unity"),
        Pass,
        Steal,
    ]);
    assert_eq!(g.winner, Some(Runner));
}

#[test]
fn third_from_the_top_trashes_with_gourmand_before_using_conduit() {
    let mut g = start("third-from-the-top");
    g.play([Run("rd"), Break("cleaver"), Pass]);
    g.play([
        TrashWith("gourmand"),
        Answer(true),
        Ability("conduit"),
        Break("cleaver"),
        Pass,
        Leave,
        Steal,
    ]);
    assert_eq!(g.winner, Some(Runner));
}

#[test]
fn seed_money_uses_the_jailbreak_draw_and_two_pennyshaver_credits_to_buy_carmen() {
    let mut g = start("seed-money");
    g.play([Play("jailbreak"), Server("hq"), Pass]);
    assert_eq!(g.runner.hand[0].id.name(), "mutual_favor");
    assert_eq!(g.installed("pennyshaver").credits, 2);
    g.play([
        Leave,
        Leave,
        Leave,
        Answer(true),
        Ability("pennyshaver"),
        Play("mutual_favor"),
        Pick("carmen"),
        Answer(true),
        Run("remote1"),
        Break("carmen"),
        Pass,
        Steal,
    ]);
    assert_eq!(g.winner, Some(Runner));
}

#[test]
fn pressure_test_leaves_the_tag_to_finance_both_deep_dive_steals() {
    let mut g = start("pressure-test");
    g.play([
        Ability("red_team"),
        Server("archives"),
        Pass,
        Run("rd"),
        Pass,
        Leave,
        Play("overclock"),
        Server("hq"),
    ]);
    g.play([
        Effect("cleaver", "pump"),
        Effect("cleaver", "pump"),
        Effect("cleaver", "break"),
        Row(1),
        Row(2),
        Pass,
        Pass,
        Leave,
    ]);
    assert_eq!(
        (g.runner.tags, g.runner.clicks, g.runner.credits),
        (1, 2, 2)
    );
    g.play([Play("deep_dive")]);
    for agenda in ["offworld_office", "orbital_superiority"] {
        g.play([Pick(agenda), Steal]);
    }
    assert_eq!(g.runner.points, 7);
    assert_eq!(g.winner, Some(Runner));
}
