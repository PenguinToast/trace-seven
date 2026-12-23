use super::*;
#[test]
fn incubation_needs_one_install_before_the_purge_to_afford_the_steal() {
    for early in [false, true] {
        let mut g = start("incubation");
        let install = Play("botulus");
        g.play([if early { install } else { Credit }, End]);
        if early {
            assert_eq!(g.installed("botulus").virus, 1);
        }
        g.play([
            install,
            if early { Credit } else { install },
            Credit,
            Run("remote1"),
            Ability("botulus"),
            Kind("choice"),
            Ability("botulus"),
            Pass,
        ]);
        assert_eq!(g.runner.credits, if early { 5 } else { 4 });
        assert_eq!(g.offered(Steal), early);
        if early {
            g.play([Steal]);
        } else {
            g.play([Leave, End]);
        }
        assert_eq!(
            g.reason.as_deref(),
            Some(if early { "puzzleSolved" } else { "turnEnded" })
        );
    }
}

#[test]
fn musical_chairs_wins_hq_first_only_when_simulchip_waits_out_the_purge() {
    for wait in [false, true] {
        let mut g = start("musical-chairs");
        let swap =
            |g: &mut Attempt, barrier| g.play([Pick("cordyceps"), Pick("tithe"), Pick(barrier)]);
        g.play([Run("hq"), Pass, Pass, Pass]);
        swap(&mut g, "palisade");
        g.play([End]);
        if wait {
            g.play([Pass]);
        }
        g.play([Ability("simulchip"), Pick("cordyceps")]);
        assert_eq!(g.installed("cordyceps").virus, if wait { 2 } else { 0 });
        g.play([Kind("draw"), Kind("draw"), Run("archives"), Pass, Pass]);
        if wait {
            swap(&mut g, "kessleroid");
        }
        g.play([Run("remote1"), Pass, Pass, Break("endurance"), Pass, Pass]);
        if wait {
            g.play([Pass, Steal]);
        } else {
            g.play([End]);
        }
        assert_eq!(
            g.reason.as_deref(),
            Some(if wait { "puzzleSolved" } else { "turnEnded" })
        );
    }
}
