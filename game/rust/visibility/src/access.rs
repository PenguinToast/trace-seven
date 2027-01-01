use super::mask_live_access;
use serde_json::json;

#[test]
fn a_child_prompt_does_not_reassign_the_active_hq_copy_to_a_twin() {
    for reversed in [false, true] {
        let mut hand = vec![
            json!({"uid":"one","id":"ice"}),
            json!({"uid":"two","id":"ice"}),
            json!({"uid":"hidden-2"}),
        ];
        if reversed {
            hand.reverse();
        }
        let mut board = json!({
            "corp":{"hand":hand},
            "focus":{"uid":"child","id":"runner"},
            "psiBid":{"uid":"two"},
            "actions":[{"card":"one","key":"first"}]
        });
        let aliases = mask_live_access(&mut board, Some("two"), |_, id| id == "runner");
        assert_eq!(board["focus"]["uid"], "child");
        assert_eq!(board["psiBid"]["uid"], "seen-0");
        assert_eq!(board["actions"][0], json!({"card":"seen-1","key":"first"}));
        board["nextActions"] = json!([{"target":"two","key":"second"}]);
        aliases.mask_controls(&mut board);
        assert_eq!(
            board["nextActions"][0],
            json!({"target":"seen-0","key":"second"})
        );
        assert_eq!(board["corp"]["hand"][2], json!({"uid":"hidden-2"}));
    }
}
