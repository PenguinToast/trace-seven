use super::*;

fn closing_bell() -> Attempt {
    let mut g = start("closing-bell");
    let message = "send_a_message";
    g.play([
        Rez("tranquility_home_grid"),
        Play("sudden_commandment"),
        Pick("kakurenbo"),
        Pick(message),
        Pick(message),
        Server("remote2"),
        Decline,
        Mode("gain"),
        Answer(true),
        Rez("the_holo_man"),
        Ability("the_holo_man"),
        Pick(message),
    ]);
    assert_eq!(g.corp.clicks, 0);
    assert_eq!(g.corp.credits, 0);
    g
}

#[test]
fn closing_bell_scores_twice_at_zero_but_needs_the_costlier_ansel_for_myoshu() {
    for ice in ["ansel_1_0", "ansel_2_0"] {
        let mut g = closing_bell();
        g.play([
            Score("send_a_message"),
            Pick("send_a_message"),
            Pick(ice),
            Pick("realloc"),
            Score("luminal_transubstantiation"),
        ]);
        assert_eq!(g.corp.clicks, 3);
        g.play([Pick("myoshu")]);
        assert_eq!(g.corp.points, 5);
        g.play([Play("realloc"), Pick("whitespace")]);
        assert_eq!(g.corp.clicks, 1);
        if ice == "ansel_1_0" {
            assert_eq!(g.corp.credits, 8);
            assert!(!g.offered(Play("myoshu")));
        } else {
            assert_eq!(g.corp.credits, 10);
            g.play([Play("myoshu")]);
            assert_eq!(g.corp.points, 7);
            assert_eq!(g.winner, Some(Corp));
        }
    }
}

#[test]
fn closing_bell_scoring_luminal_first_prevents_scoring_the_fully_advanced_agenda() {
    let mut g = closing_bell();
    g.play([Score("luminal_transubstantiation")]);
    assert_eq!(g.corp.clicks, 3);
    g.play([Pick("myoshu")]);
    assert!(!g.offered(Kind("score")));
}

fn geometric_series() -> Attempt {
    let mut g = start("geometric-series");
    let drago = "drago_ivanov";
    let charlotte = "charlotte_cacador";
    g.play([
        Play("shipment_from_vladisibirsk"),
        Pick(drago),
        Pick(drago),
        Pick(drago),
        Pick(charlotte),
        Rez(drago),
        Ability(drago),
        Ability(drago),
        Rez(charlotte),
        Ability(charlotte),
        Rez("malapert_data_vault"),
    ]);
    assert_eq!(g.runner.tags, 4);
    g
}

fn fetch(g: &mut Attempt) {
    g.play([
        Score("freedom_of_information"),
        Answer(true),
        Pick("vicsek"),
    ]);
}

#[test]
fn geometric_series_fetches_vicsek_before_unleash_deals_three_then_five() {
    let mut g = geometric_series();
    fetch(&mut g);
    g.play([
        Play("unleash"),
        Pick("vicsek"),
        Server("rd"),
        Pick("vicsek"),
        Row(0),
    ]);
    assert_eq!(g.runner.hand.len(), 4);
    assert_eq!(g.runner.tags, 6);
    g.play([Play("unleash")]);
    assert_eq!(g.runner.tags, 5);
    g.play([Row(0)]);
    assert_eq!(g.winner, Some(Corp));
}

#[test]
fn geometric_series_using_unleash_before_vicsek_wastes_the_install() {
    let mut g = geometric_series();
    g.play([Play("unleash"), Row(0)]);
    fetch(&mut g);
    g.play([Play("unleash")]);
    assert_eq!(g.runner.hand.len(), 4);
    g.play([End]);
    assert_eq!(g.winner, Some(Runner));
}
