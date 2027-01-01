//! A breach can take place during an attack without reaching its target.
//! A second breach requested during that breach must wait for it to end.
use super::*;

#[test]
fn info_bounty_counts_shiro_on_the_mark_even_when_the_runner_jacks_out() {
    for manual in [false, true] {
        for site in ["rd", "hq"] {
            let mut g = table();
            configure(&mut g, [manual; 2]);
            install(&mut g, "info_bounty");
            g.runner_state.this_turn.mark = Some(site.into());
            install(&mut g, "shiro");
            if site == "rd" {
                let ice = g.server_mut("hq").unwrap().ice.pop().unwrap();
                g.server_mut(site).unwrap().ice.push(ice);
            }
            // No reorder decision and no credit to prevent the R&D breach.
            g.corp.deck.truncate(1);
            g.corp.credits = 0;
            let credits = g.runner.credits;
            g.apply(Action::Run(site.into())).unwrap();
            let parent = RunOwner::current(&g);
            pass(&mut g, Window::Access);
            assert_eq!(g.this_turn.breached, ["rd"]);
            assert_eq!(g.accessed_card(), Some(g.corp.deck[0].uid));
            assert_eq!(g.active_run().unwrap().attacked_server(), Some(site));
            let mut old = serde_json::to_value(&g).unwrap();
            old["run"]["suspended"]
                .as_object_mut()
                .unwrap()
                .remove("extra_breaches");
            let imported = restore(&serde_json::from_value(old).unwrap());
            for mut branch in [restore(&g), imported, g] {
                branch.apply(Encounter(Choice::Leave)).unwrap();
                assert_eq!(RunOwner::current(&branch), parent);
                assert_eq!(branch.runner.credits, credits);
                pass(&mut branch, Window::Movement);
                if manual {
                    pass(&mut branch, Window::JackOut);
                }
                let mut end = restore(&branch);
                end.apply(Encounter(Choice::JackOut)).unwrap();
                if !manual {
                    end.apply(Continue).unwrap();
                }
                assert!(end.run.is_none());
                assert_eq!(end.failed_run, Some(end.serial));
                assert!(end.this_turn.successful.is_empty());
                assert!(end.runner_state.this_turn.mark_run_ended);
                assert_eq!(
                    end.runner.credits,
                    credits + if site == "rd" { 2 } else { 0 }
                );
            }
        }
    }
}

#[test]
fn zahya_counts_hades_shard_accesses_but_not_the_archives_interface_replacement() {
    // CR 7.3.6. One card removed instead of accessing it, one actually
    // accessed in Archives and one in HQ. Only the last two pay Zahya.
    let mut g = table();
    g.runner.identity.id = id("zahya_sadeghi_versatile_smuggler").unwrap();
    let shard = install(&mut g, "hades_shard");
    let interface = install(&mut g, "archives_interface");
    g.corp.discard = g.corp.deck.drain(..2).collect();
    let [removed, accessed] = [0, 1].map(|i| g.corp.discard[i].uid);
    let credits = g.runner.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::ApproachServer);
    let parent = RunOwner::current(&g);
    g.apply(Action::Ability {
        uid: shard,
        index: 0,
    })
    .unwrap();
    g.apply(Encounter(Choice::Archives(removed))).unwrap();
    assert_eq!(g.archives_tool_prompt(), Some((interface, removed)));
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.corp.removed.last().unwrap().uid, removed);
    assert_eq!(g.accessed_card(), Some(accessed));
    assert_eq!(g.active_run().unwrap().attacked_server(), Some("hq"));
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert_eq!(RunOwner::current(&g), parent);
    assert_eq!(active(&g).unwrap().phase, Window::ApproachServer);
    pass(&mut g, Window::Access);
    assert_eq!(g.access_position(g.accessed_card().unwrap()).0, "hq");
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert_eq!(g.this_turn.breached, ["archives", "hq"]);
    assert!(matches!(
        g.runner_pending,
        Some(crate::runner::Pending::AccessCredits { amount: 2, .. })
    ));
    for accept in [true, false] {
        let mut end = restore(&g);
        end.apply(Action::Runner(crate::runner::Choice::Confirm(accept)))
            .unwrap();
        assert!(end.run.is_none());
        assert_eq!(end.runner.credits, credits + if accept { 2 } else { 0 });
        assert_eq!(end.runner.identity.used, accept.then_some(end.serial));
        assert!(end.runner.discard.iter().any(|p| p.uid == shard));
    }
}

#[test]
fn raymond_flint_waits_for_the_last_rd_access_after_stealing_clone_retirement() {
    // CR 7.3.8. The bad publicity happens immediately, the HQ breach
    // happens after the remaining R&D card, and both are on the same run.
    for manual in [false, true] {
        let mut g = table();
        configure(&mut g, [manual; 2]);
        let source = install(&mut g, "raymond_flint");
        install(&mut g, "r_d_interface");
        g.corp.deck[0].id = id("clone_retirement").unwrap();
        g.corp.hand.truncate(1);
        let first = g.corp.deck[0].uid;
        let second = g.corp.deck[1].uid;
        let hq = g.corp.hand[0].uid;
        g.apply(Action::Run("rd".into())).unwrap();
        let parent = RunOwner::current(&g);
        pass(&mut g, Window::Access);
        assert_eq!(g.accessed_card(), Some(first));
        g.apply(Encounter(Choice::Steal)).unwrap();
        assert_eq!(g.bad_pub, 1);
        assert_eq!(g.runner.scored[0].uid, first);
        assert_eq!(g.this_turn.breached, ["rd"]);
        assert_eq!(RunOwner::current(&g), parent);
        assert_eq!(g.accessed_card(), Some(second));
        // Isolate the run-end checkpoint while the grant is waiting.
        let mut stopped = restore(&g);
        events::finish_by(&mut stopped, source).unwrap();
        stopped.settle().unwrap();
        assert!(stopped.run.is_none());
        assert_eq!(stopped.this_turn.breached, ["rd"]);
        assert_eq!(stopped.bad_pub, 1);
        for mut branch in [restore(&g), g] {
            branch.apply(Encounter(Choice::Leave)).unwrap();
            assert_eq!(branch.this_turn.breached, ["rd", "hq"]);
            assert_eq!(branch.accessed_card(), Some(hq));
            assert_eq!(branch.active_run().map(|r| r.owner), parent);
            let mut end = restore(&branch);
            end.apply(Encounter(Choice::Leave)).unwrap();
            assert!(end.run.is_none());
            assert_eq!(end.this_turn.breached, ["rd", "hq"]);
            assert_eq!(end.this_turn.successful.servers(), ["rd"]);
            assert_eq!(end.bad_pub, 1);
        }
    }
}
