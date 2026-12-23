use super::*;

fn flyswatter(g: &mut Attempt, site: &str) {
    let v = g.view();
    let ice = v["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == site)
        .unwrap()["ice"]
        .as_array()
        .unwrap();
    g.choose(site, |a| {
        a["id"] == "flyswatter" && ice.iter().any(|p| p["uid"] == a["card"])
    });
}

fn wet_paint(sacrifice: &str) -> Attempt {
    let mut g = start("wet-paint");
    g.play([
        Play("pichacao"),
        Pick("palisade"),
        Run("hq"),
        Break("cleaver"),
        Pick("pichacao"),
        Answer(true),
    ]);
    flyswatter(&mut g, "hq");
    g.play([Pass, Break("cleaver"), Answer(true), Pass, Pass, Steal]);
    assert_eq!((g.runner.clicks, g.runner.hand.len()), (2, 2));
    g.play([Pick("palisade")]);
    flyswatter(&mut g, "rd");
    g.play([
        Run("rd"),
        Break("cleaver"),
        Pass,
        Pass,
        Steal,
        Pick(sacrifice),
        Pick("palisade"),
    ]);
    flyswatter(&mut g, "remote1");
    g.play([Ability("simulchip"), Pick("rising_tide"), Run("remote1")]);
    g
}

#[test]
fn wet_paint_passes_four_times_and_pays_daniela_with_the_returned_card() {
    let mut g = wet_paint("cleaver");
    g.play([Break("rising_tide"), Pass, Hidden, Steal]);
    assert_eq!(
        (
            g.runner.points,
            g.runner.credits,
            g.runner.clicks,
            g.runner.hand.len()
        ),
        (7, 0, 0, 0)
    );
    assert_eq!(g.winner, Some(Runner));
}

#[test]
fn wet_paint_sacrificing_sipa_to_sds_leaves_no_full_break() {
    let mut g = wet_paint("sipa");
    assert!(!g.offered(Kind("dynamic-ability")));
    g.play([Pass, End]);
    assert_eq!(g.runner.points, 5);
    assert_eq!(g.winner, Some(Corp));
}

fn service_entrance(fund: bool) -> Attempt {
    let mut g = start("service-entrance");
    g.play([
        Play("always_have_a_backup_plan"),
        Server("archives"),
        if fund {
            Pick("mu_safecracker")
        } else {
            Decline
        },
        Pass,
        Answer(true),
        Pick("lucky_charm"),
        Answer(true),
        Pass,
        Take("vulnerability_audit"),
        Play("privileged_access"),
        Pick("boomerang"),
        Pass,
        Mode("install-a-resource"),
        Pick("eru_ayase_pessoa"),
        Pick("baker"),
        Amount(3),
        Ability("baker"),
        Pick("docklands_pass"),
        Pass,
        Server("hq"),
    ]);
    g
}

fn steal_false_lead(g: &mut Attempt) {
    g.play([Ability("eru_ayase_pessoa")]);
    if !g.runner.hand.is_empty() {
        g.play([Pick("mu_safecracker")]);
    }
    g.play([Pass]);
    for movement in [Leave, Take("false_lead")] {
        g.choose("central access", |a| {
            a["pickPurpose"] == "access" && a["card"].is_null() && a["id"].is_null()
        });
        g.play([movement]);
    }
}

#[test]
fn service_entrance_redirects_both_the_run_and_breach_to_escape_flagship() {
    let mut g = service_entrance(true);
    g.play([Take("bellona")]);
    assert_eq!((g.runner.clicks, g.runner.credits), (1, 0));
    steal_false_lead(&mut g);
    assert_eq!((g.runner.points, g.runner.clicks, g.runner.tags), (7, 0, 2));
    assert_eq!(g.winner, Some(Runner));
}

#[test]
fn service_entrance_needs_the_failed_run_funding_for_bellona() {
    let mut g = service_entrance(false);
    assert!(!g.offered(Steal));
    g.play([Leave]);
    steal_false_lead(&mut g);
    g.play([Leave, End]);
    assert_eq!(g.runner.points, 4);
    assert_eq!(g.winner, Some(Corp));
}

fn hand(g: &Attempt) -> Vec<&'static str> {
    g.runner.hand.iter().map(|p| p.id.name()).collect()
}

fn scar_tissue() -> Attempt {
    let mut g = start("scar-tissue");
    g.play([
        Play("finality"),
        Pick("strike_fund"),
        Answer(true),
        Pick("buffer_drive"),
        Pick("strike_fund"),
        Answer(true),
        Effect("audrey_v2", "pump"),
    ]);
    assert_eq!(hand(&g), ["steelskin_scarring"]);
    g.play([Pick("steelskin_scarring"), Answer(true)]);
    g
}

#[test]
fn scar_tissue_recycles_steelskin_for_a_third_draw_and_four_steals() {
    let mut g = scar_tissue();
    g.play([Ability("buffer_drive")]);
    for _ in 0..2 {
        g.play([
            Effect("audrey_v2", "pump"),
            Pick("steelskin_scarring"),
            Answer(true),
        ]);
    }
    g.play([Effect("audrey_v2", "break"), Pass]);
    assert_eq!(hand(&g), ["sure_gamble", "sure_gamble", "strike_fund"]);
    assert_eq!(g.runner.credits, 10);
    for _ in 0..3 {
        g.play([Steal]);
        if g.view()["focus"]["id"] == "strike_fund" {
            g.play([Answer(true)]);
        }
    }
    assert_eq!((g.runner.hand.len(), g.runner.credits), (0, 3));
    g.play([Steal]);
    assert_eq!(g.winner, Some(Runner));
    assert_eq!(g.runner.credits, 0);
}

#[test]
fn scar_tissue_using_strike_fund_on_audrey_flatlines_before_the_last_steal() {
    let mut g = scar_tissue();
    for id in ["steelskin_scarring", "strike_fund"] {
        g.play([Effect("audrey_v2", "pump"), Pick(id), Answer(true)]);
    }
    g.play([Effect("audrey_v2", "break"), Pass]);
    assert_eq!((g.runner.hand.len(), g.runner.credits), (2, 12));
    g.play([Steal; 3]);
    assert_eq!(g.winner, Some(Corp));
    assert_eq!(g.view()["reason"], "Flatline");
}

fn break_tithe(host: &str) -> Attempt {
    let mut g = start("leapfrog");
    g.play([
        Play("into_the_depths"),
        Server("rd"),
        Ability("arissana_rocha_nahu_street_artist"),
        Pick("flux_capacitor"),
        Pick(host),
        Ability("pelangi"),
    ]);
    g.choose("barrier", |a| a["message"]["type"] == "barrier");
    g.play([Break("curupira"), Amount(1)]);
    g
}

#[test]
fn leapfrog_chains_two_breaks_a_bypass_three_rewards_and_a_fourth_access() {
    let mut g = break_tithe("palisade");
    g.play([
        Pass,
        Break("curupira"),
        Pick("flux_capacitor"),
        Pick("curupira"),
        Pass,
        Answer(true),
        Pass,
        Mode("gain-4-credits"),
        Mode("charge-an-installed-card"),
    ]);
    assert_eq!(g.installed("the_twinning").power, 2);
    g.play([
        Pick("devadatta_drone"),
        Pick("the_twinning"),
        Amount(2),
        Amount(1),
        Take("next_big_thing"),
    ]);
    for id in ["fencer_fueno", "trickster_taka"] {
        assert_eq!(g.installed(id).credits, 1);
    }
    g.play([Leave, Leave, Take("bellona")]);
    assert_eq!(g.winner, Some(Runner));
    assert_eq!(g.runner.credits, 0);
}

#[test]
fn leapfrog_installing_flux_on_tithe_loses_the_bypass() {
    let mut g = break_tithe("tithe");
    assert!(
        !g.view()["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == "curupira")
    );
    g.play([Pick("the_twinning"), Pass, Break("curupira"), Pass]);
    assert_eq!(g.installed("curupira").power, 2);
    g.play([Pass, End]);
    assert_eq!(g.winner, Some(Corp));
}
