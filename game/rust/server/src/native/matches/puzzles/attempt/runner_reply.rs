use super::*;
fn trade(program: &str, tie_break: usize) -> Attempt {
    let mut g = Attempt::open(puzzle("branch-office"), tie_break);
    g.play([
        Run("rd"),
        Pass,
        Pick("world_tree"),
        Pick("unity"),
        Pick(program),
        Leave,
        End,
    ]);
    g
}

#[test]
fn branch_office_early_cleaver_invites_cordon_over_the_preferred_next_defense() {
    let mut g = trade("cleaver", 1);
    assert_eq!(g.lockdown().unwrap().id.name(), "napd_cordon");
    g.play([
        Run("archives"),
        Pass,
        Pick("world_tree"),
        Pick("cleaver"),
        Pick("fermenter"),
        Ability("fermenter"),
        Credit,
        Run("remote1"),
        Break("endurance"),
        Pass,
    ]);
    assert_eq!(g.runner.credits, 6);
    assert!(!g.offered(Steal));
    g.play([Leave, End]);
    assert_eq!(g.winner, Some(Corp));
}

#[test]
fn branch_office_cordon_and_next_punish_opposite_fermenter_lines() {
    for cordon in [true, false] {
        let mut g = trade("fermenter", usize::from(!cordon));
        g.play([Run("archives"), Pass]);
        if cordon {
            g.play([
                Pick("world_tree"),
                Pick("fermenter"),
                Pick("cleaver"),
                Credit,
                Credit,
                Run("remote1"),
                Break("endurance"),
                Pass,
            ]);
            assert_eq!(g.runner.credits, 5);
            assert!(!g.offered(Steal));
            g.play([Leave]);
        } else {
            g.play([
                Pick("endurance"),
                Decline,
                Ability("fermenter"),
                Credit,
                Run("remote1"),
            ]);
            assert_eq!(g.runner.credits, 8);
            assert!(
                !g.view()["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a["id"] == "endurance")
            );
            g.play([Pass]);
        }
        g.play([End]);
        assert_eq!(g.winner, Some(Corp));
        assert_eq!(g.reason.as_deref(), Some("turnEnded"));
    }
}
