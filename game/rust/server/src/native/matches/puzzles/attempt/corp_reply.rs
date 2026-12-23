use super::*;
fn install_akhet(g: &mut Attempt, replace: bool) {
    g.play([
        Play("key_performance_indicators"),
        Mode("install-ice-for-free"),
        Server("remote1"),
        if replace { Pick("flyswatter") } else { Decline },
    ]);
}
fn counter(g: &mut Attempt) {
    g.play([
        Mode("place-1-advancement-counter"),
        Pick("lightning_laboratory"),
    ]);
}

#[test]
fn match_point_either_breaker_can_steal_against_the_other_defense() {
    let mut breakers = vec![];
    for preferred in [0, 1] {
        let mut g = Attempt::open(puzzle("match-point"), preferred);
        install_akhet(&mut g, false);
        counter(&mut g);
        g.play([End]);
        let breaker = g.rig[0].id.name();
        breakers.push(breaker);
        if breaker == "cleaver" {
            g.play([Rez("akhet"), Pass]);
        } else {
            g.play([Pass, Rez("flyswatter")]);
        }
        g.play([Pass]);
        assert_eq!(
            g.runner.scored.last().unwrap().id.name(),
            "lightning_laboratory"
        );
        assert_eq!(g.winner, Some(Runner));
    }
    breakers.sort_unstable();
    assert_eq!(breakers, ["cleaver", "unity"]);
}

#[test]
fn match_point_each_lonely_ice_loses_to_the_matching_breaker_with_either_tie_break() {
    for preferred in [0, 1] {
        for replace in [false, true] {
            let mut g = Attempt::open(puzzle("match-point"), preferred);
            if replace {
                install_akhet(&mut g, true);
                counter(&mut g);
            } else {
                g.play([Advance("lightning_laboratory")]);
            }
            g.play([End]);
            assert_eq!(
                g.rig[0].id.name(),
                if replace { "cleaver" } else { "unity" }
            );
            g.play([Rez(if replace { "akhet" } else { "flyswatter" }), Pass]);
            assert_eq!(g.winner, Some(Runner));
            assert_eq!(g.reason.as_deref(), Some("points"));
        }
    }
}

#[test]
fn match_point_taking_credits_over_a_counter_always_draws_cleaver_and_runs_out_of_time() {
    for preferred in [0, 1] {
        let mut g = Attempt::open(puzzle("match-point"), preferred);
        install_akhet(&mut g, false);
        g.play([Mode("gain-2-credits"), End]);
        assert_eq!(g.rig[0].id.name(), "cleaver");
        g.play([Pass, Rez("flyswatter"), Pass]);
        g.play([Advance("lightning_laboratory"); 3]);
        g.play([End]);
        assert_eq!(g.winner, Some(Runner));
        assert_eq!(g.reason.as_deref(), Some("turnEnded"));
    }
}
