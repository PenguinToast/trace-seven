use super::*;
use crate::native::matches::events::{Events, Slots};
use trace7_live::manual::{Activity, Occurrence};

impl Table {
    /// Move only through passes while waiting for a specific prompt.
    #[track_caller]
    pub(super) fn wait_for(&mut self, pick: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..20 {
            let menu = self.menu();
            if let Some(a) = menu.iter().find(|a| pick(a)) {
                return a.clone();
            }
            if !menu.iter().any(|a| a["kind"] == "continue") {
                break;
            }
            self.act("continue");
        }
        self.offer(pick)
    }

    pub(super) fn report(&mut self, a: &Value, seat: Side) -> Value {
        self.report_from(a, seat, &mut Default::default())
    }

    fn report_from(
        &mut self,
        a: &Value,
        seat: Side,
        links: &mut crate::native::matches::receipts::Anchors,
    ) -> Value {
        let previous = Slots::capture(&self.game);
        let actor = self.side();
        self.game.begin_recording();
        let chosen = self.apply(a);
        let b = binding(self.meta.head as u32);
        let (_, frame) = b
            .save_step(&self.game, self.game.trusted_game().activity(), None)
            .unwrap();
        let (loaded, activity) = b.read_step::<Activity>(&frame).unwrap();
        let mut events = Events::derive(&loaded, &activity);
        events.bind_slots(&previous);
        let mut view = board::view(&loaded, seat);
        events.anchors[seat as usize] = links.clone();
        *links = events
            .project(&loaded, seat, actor, chosen.kind(), &mut view)
            .anchors;
        view
    }
}

#[test]
fn ob_and_buffer_drive_interrupt_each_packet_exactly_once() {
    for (root, damage, n) in [("clearinghouse", "meat", 2), ("reaper_function", "net", 0)] {
        let mut t = Table::open(
            Corp,
            json!({
                "active":"runner","clicks":0,
                "corp":{"identity":"ob_superheavy_logistics_extract_export_excel","deck":vec![root;8]},
                "runner":{"hand":vec!["buffer_drive";4]},"rig":["buffer_drive"],
                "servers":[{"id":"remote1","root":[{"id":root,"rezzed":true,"counters":{"advancement":n}}]}]
            }),
        );
        t.act("end-turn");
        let yes = t.wait_for(|a| a["answer"] == true);
        t.resume();
        let v = t.view(Corp);
        assert_eq!(v["window"], "start-window");
        assert_eq!(v["earlyChoice"]["id"], root);
        let mut links = Default::default();
        t.report_from(&yes, Runner, &mut links);
        t.resume();
        let state = t.game.trusted_game();
        assert_eq!(
            state.prompt.map(|p| p.source),
            Some(state.corp.identity.uid),
            "{:?} {:?}",
            state.phase,
            t.menu()
        );
        let g = t.game.trusted_game();
        assert_eq!((g.corp.discard.len(), g.runner.hand.len()), (1, 4));
        let next = t.offer(|a| a["answer"] == true);
        let result = t.report_from(&next, Runner, &mut links);
        let hits = result["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["kind"] == "damage")
            .map(|e| json!([e["source"], e["type"], e["amount"]]))
            .collect::<Vec<_>>();
        assert_eq!(hits, [json!([root, damage, 2])]);
        assert_eq!(
            t.game
                .trusted_game()
                .activity()
                .events
                .iter()
                .filter(|e| matches!(e.fact, Occurrence::Damage { .. }))
                .count(),
            1
        );
        t.resume();
        assert_eq!(t.view(Runner)["focus"]["id"], "buffer_drive");
        assert_eq!(t.game.trusted_game().runner.discard.len(), 2);
        t.act("select");
        let g = t.game.trusted_game();
        assert_eq!(t.view(Corp)["phase"], "action");
        assert_eq!(
            (
                g.corp.discard.len(),
                g.runner.hand.len(),
                g.runner.discard.len()
            ),
            (1, 2, 1)
        );
    }
}

#[test]
fn zwickys_draw_cannot_expose_or_reprice_a_pending_discounted_rez() {
    let mut t = Table::open(
        Runner,
        json!({
            "corp":{"identity":"the_zwicky_group_invisible_hands","credits":7,"scored":["greenmail"]},
            "servers":[{"id":"remote1","ice":[{"id":"biawak","rezzed":false}],"root":["offworld_office"]}]
        }),
    );
    t.take(|a| a["kind"] == "run" && a["server"] == "remote1");
    let rez = t.wait_for(|a| a["kind"] == "rez" && a["id"] == "biawak");
    t.timing = Timing::manual();
    t.timing.configure(&mut t.game);
    let mut anchors = Default::default();
    t.report_from(&rez, Runner, &mut anchors);
    let state = t.game.trusted_game();
    let (credits, hand) = (state.corp.credits, state.corp.hand.len());
    let choose = t.offer(|a| a["id"] == "greenmail");
    let hidden = t.report_from(&choose, Runner, &mut anchors);
    for field in ["logMessages", "boardReceipts"] {
        assert!(!hidden[field].to_string().to_lowercase().contains("biawak"));
    }
    for draw in [true, false] {
        let mut f = t.fork();
        let g = f.game.trusted_game();
        // Both parts of the rez cost precede Zwicky. Greenmail then
        // earns four credits before this choice. The ice is still hidden.
        assert_eq!(g.corp.credits, credits - (14 - 10) + 4);
        assert!(g.corp.scored.is_empty());
        assert!(!g.server("remote1").unwrap().ice[0].rezzed);
        let act = f.offer(|a| a["answer"] == draw);
        f.timing = Timing::smart();
        f.timing.configure(&mut f.game);
        let shown = f.report_from(&act, Runner, &mut anchors.clone());
        let price = shown["boardReceipts"]
            .as_array()
            .unwrap()
            .iter()
            .rev()
            .find(|r| r["kind"] == "price")
            .expect("discounted rez receipt on the resumed action");
        assert_eq!(price["parts"].as_array().unwrap().len(), 1);
        assert_eq!(price["parts"][0]["amount"], -10);
        assert!(
            price["parts"][0]
                .to_string()
                .to_lowercase()
                .contains("greenmail")
        );
        assert!(
            shown["logMessages"]
                .to_string()
                .to_lowercase()
                .contains("biawak")
        );
        f.resume();
        let g = f.game.trusted_game();
        assert_eq!(f.view(Runner)["run"]["phase"], "encounter-ice");
        assert!(g.server("remote1").unwrap().ice[0].rezzed);
        assert_eq!(g.corp.credits, credits + 4 - (14 - 10));
        assert_eq!(g.corp.hand.len(), hand + usize::from(draw));
    }
}

#[test]
fn only_direct_installations_count_toward_humanoid_resources_across_a_nested_teia_offer() {
    let mut t = Table::open(
        Corp,
        json!({
            "corp":{"identity":"a_teia_ip_recovery","hand":["humanoid_resources","humanoid_resources","hedge_fund"],
                "deck":["humanoid_resources","hedge_fund","hedge_fund","hedge_fund"]},
            "servers":[{"id":"remote1","root":[{"id":"humanoid_resources","rezzed":true}]}]
        }),
    );
    t.take(|a| a["kind"] == "ability" && a["id"] == "humanoid_resources");
    t.take(|a| a["kind"] == "select" && a["id"] == "humanoid_resources");
    for extra in [true, false] {
        let mut f = t.fork();
        assert_eq!(f.view(Corp)["focus"]["id"], "a_teia_ip_recovery");
        f.act(if extra { "select" } else { "decline" });
        let count = |t: &Table| {
            t.game
                .trusted_game()
                .servers
                .iter()
                .map(|s| s.root.len())
                .sum::<usize>()
        };
        assert_eq!(count(&f), 1 + usize::from(extra));
        f.resume();
        f.act(if extra { "decline" } else { "select" });
        if !extra {
            f.take(|a| a["server"] == "new");
        }
        assert_eq!(count(&f), 2);
        f.resume();
        let credits = f.game.trusted_game().corp.credits;
        f.take(|a| a["id"] == "hedge_fund" && a["kind"] == "select");
        let corp = &f.game.trusted_game().corp;
        assert_eq!(corp.credits, credits + 4);
        assert_eq!(
            corp.discard
                .iter()
                .filter(|p| p.id.name() == "hedge_fund")
                .count(),
            1
        );
    }
}

#[test]
fn sds_can_resume_the_program_cost_without_an_advancement() {
    let mut t = Table::open(
        Runner,
        json!({"corp":{"hand":["sds_drone_deployment"]},"rig":["cleaver"]}),
    );
    let program = t.game.trusted_game().rig[0].uid;
    t.run("hq");
    t.take(|a| a["access"] == "steal");
    t.resume();
    t.take(|a| a["id"] == "cleaver");
    let g = t.game.trusted_game();
    assert_eq!(
        g.runner
            .scored
            .iter()
            .map(|p| p.id.name())
            .collect::<Vec<_>>(),
        ["sds_drone_deployment"]
    );
    assert_eq!(
        g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [program]
    );
}

#[test]
fn a_derezzed_upgrade_has_only_a_slot_until_the_runner_chooses_it() {
    fn pending(seen: bool) -> Table {
        let mut t = Table::open(
            Runner,
            json!({
                "solutionPool":1,"solutionVersion":11,
                "servers":[{"id":"remote1","root":[
                    {"id":"manegarm_skunkworks","rezzed":false,"faceup":seen},
                    {"id":"offworld_office","rezzed":false}
                ]}]
            }),
        );
        t.run("remote1");
        t
    }
    let mut t = pending(false);
    let g = t.game.trusted_game();
    let target = &g.server("remote1").unwrap().root[0];
    let handle = g.handle(target);
    let mut old = g.clone();
    old.generation = 0;
    old.server_mut("remote1").unwrap().root[0].faceup = true;
    let exposed = ManualMatch::opened(old);
    let former = board::menu(&t.meta, &exposed, Runner);
    let old_pick = former.iter().find(|a| a["card"] == handle).unwrap();
    assert_eq!(old_pick["id"], "manegarm_skunkworks");
    assert!(
        Request::parse(Runner, &json!({"key":old_pick["key"]}))
            .unwrap()
            .resolve(&t.meta, &t.game, Runner)
            .is_err()
    );
    let slot = t.offer(|a| a["card"] == handle);
    assert_eq!(slot["pickPurpose"], "access");
    assert!(slot["id"].is_null());
    t.resume();
    let v = t.view(Runner);
    let root = v["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "remote1")
        .unwrap();
    let visible = root["root"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["uid"] == handle)
        .unwrap();
    assert!(visible["id"].is_null());
    assert_eq!(t.offer(|a| a["card"] == handle), slot);
    t.apply(&slot);
    assert_eq!(t.view(Runner)["focus"]["id"], "manegarm_skunkworks");
}

#[test]
fn start_orders_do_not_enable_a_new_trigger_until_the_first_advance_resolves() {
    let mut t = Table::open(
        Corp,
        json!({
            "active":"runner","clicks":0,
            "servers":[
            {"id":"remote1","root":[{"id":"charlotte_cacador","rezzed":true},{"id":"la_costa_grid","rezzed":true}]},
            {"id":"remote2","root":[{"id":"clearinghouse","rezzed":true,"counters":{"advancement":2}}]},
            {"id":"remote3","root":[{"id":"csr_campaign","rezzed":true,"counters":{"credit":8}}]}]
        }),
    );
    t.act("end-turn");
    let grid = t.wait_for(|a| a["id"] == "la_costa_grid" && a["pickPurpose"] == "order");
    t.resume();
    let order = |t: &Table| {
        let menu = t.menu();
        t.timing
            .player_indices(&t.game, Corp)
            .map(|i| menu[i]["id"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        order(&t),
        ["la_costa_grid", "clearinghouse", "csr_campaign"]
    );
    t.apply(&grid);
    t.take(|a| a["id"] == "charlotte_cacador");
    assert_eq!(
        order(&t),
        ["charlotte_cacador", "clearinghouse", "csr_campaign"]
    );
}

#[test]
fn a_queued_hit_keeps_the_full_counter_total_in_the_journal_and_result() {
    let mut t = Table::open(
        Corp,
        json!({
            "active":"runner","clicks":0,
            "runner":{"hand":["sure_gamble","sure_gamble"]},
            "servers":[{"id":"remote1","root":[{"id":"clearinghouse","rezzed":true,"counters":{"advancement":257}}]}]
        }),
    );
    t.act("end-turn");
    let yes = t.wait_for(|a| a["answer"] == true);
    t.resume();
    let report = t.report(&yes, Runner);
    let hit = report["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "damage")
        .unwrap();
    assert_eq!(hit["amount"], 257);
    assert_eq!(report["flatline"]["amount"], 257);
    assert_eq!(report["flatline"]["grip"], 2);
}
