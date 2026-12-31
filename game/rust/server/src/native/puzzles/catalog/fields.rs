//! The authoring format permits extra editor annotations. Filter them only
//! on catalog import. The shared semantic validators still run on the result.
//! In particular, never discard the discriminant of an unsupported action.
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Copy, Clone)]
enum Object {
    Puzzle,
    Line,
    Seat,
    Timing,
    Stops,
    Placed,
    Server,
    Target,
    Use,
    Selector,
    Host,
    Decision,
    Moment,
    Reply,
    Move,
    Card,
    Selected,
    Counter,
    Share,
    Bundle,
    Copy,
    Grip,
    Break,
    Archive,
    Tool,
}

impl Object {
    fn fields(self) -> &'static str {
        use Object::*;
        match self {
            Puzzle => {
                "id title side active timing difficulty art intel hints insight target clicks turns corp runner rig servers flags abilitiesUsed moves replies preferWhen decisions defense alternatives solutionVersion solutionPool"
            }
            Line => "moves replies decisions preferWhen defense",
            Seat => "identity credits tags hand deck discard scored other",
            Timing => "corp runner",
            Stops => "manualWindows stops",
            Placed => "id installed rezzed faceup marks counters hosted",
            Server => "id ice root",
            Target => "kind card count server",
            Use => "copy mode count",
            Selector => {
                "side resource zone server hosts start count card counter show uid mark any all equals atLeast atMost"
            }
            Host => "position id",
            Decision => "at move when repeat",
            Moment => {
                "turn active phase window server ice position copy rezzed focus question clicks occurrence offer"
            }
            Reply => "turn clicks move",
            Move => {
                "variant actor kind card source target targets purpose server host account amount mode answer credits clicks accessCost remaining contest when enabled window policy index ice types effect breaker subroutines breakCounter counterBoost bundle resumeTiming"
            }
            Card => "id uid",
            Selected => "id uid server zone position",
            Counter => "type count",
            Share => "source account credits",
            Bundle => {
                "runServer iceHost rigHost reviewPrograms trashInstalled discards gripBreak archives breakPlan pickKeys orderKeys"
            }
            Copy => "id slot",
            Grip => "ice cards subs",
            Break => "ice subs",
            Archive => "target source safe tools steal",
            Tool => "id slot safe price action replace",
        }
    }

    fn child(self, name: &str) -> Option<Self> {
        use Object::*;
        Some(match (self, name) {
            (Puzzle, "timing") => Timing,
            (Timing, _) => Stops,
            (Puzzle, "target") => Target,
            (Puzzle, "corp" | "runner") => Seat,
            (Puzzle, "servers") => Server,
            (Puzzle, "rig")
            | (Server, "root" | "ice")
            | (Seat, "identity" | "discard" | "other" | "scored")
            | (Placed, "hosted") => Placed,
            (Puzzle, "abilitiesUsed") => Use,
            (Puzzle, "alternatives") => Line,
            (Puzzle, "intel")
            | (Puzzle | Line, "preferWhen")
            | (Selector, "all" | "any")
            | (Decision, "when") => Selector,
            (Selector, "hosts") => Host,
            (Puzzle | Line, "moves")
            | (Decision | Reply, "move")
            | (Bundle, "pickKeys" | "orderKeys") => Move,
            (Puzzle | Line, "decisions") => Decision,
            (Decision, "at") => Moment,
            (Puzzle | Line, "replies") => Reply,
            (Move, "card" | "source" | "target" | "breaker" | "host") | (Share, "source") => Card,
            // An approach may point at a hidden slot. The move parser
            // still requires a print for breaks and subroutines.
            (Move, "targets" | "ice") => Selected,
            (Move, "remaining") => Share,
            (Move, "breakCounter" | "counterBoost") => Counter,
            (Move, "bundle") => Bundle,
            (Bundle, "archives") => Archive,
            (Bundle, "gripBreak") => Grip,
            (Bundle, "breakPlan") => Break,
            (Bundle, "iceHost" | "rigHost" | "reviewPrograms" | "trashInstalled" | "discards")
            | (Archive, "target" | "source")
            | (Grip | Break, "ice" | "cards") => Copy,
            (Archive, "tools") => Tool,
            _ => return None,
        })
    }
    fn filter(self, v: &mut Value, path: &str, ignored: &mut BTreeSet<String>) {
        match v {
            Value::Array(a) => {
                for (i, item) in a.iter_mut().enumerate() {
                    self.filter(item, &format!("{path}[{i}]"), ignored);
                }
            }
            Value::Object(m) => m.retain(|key, child| {
                let field = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                if !self.fields().split_ascii_whitespace().any(|n| n == key) {
                    ignored.insert(field);
                    return false;
                }
                if let Some(kind) = self.child(key) {
                    kind.filter(child, &field, ignored);
                }
                true
            }),
            _ => {}
        }
    }
}

pub(super) fn filter(p: &mut Value, ignored: &mut BTreeSet<String>) {
    Object::Puzzle.filter(p, "", ignored);
}

#[test]
fn a_catalog_import_retains_the_host_and_access_payment_in_scripts() {
    use crate::native::matches::valid_solver_move;
    use serde_json::json;
    let install = json!({"actor":"corp","kind":"install","card":{"id":"hostile_takeover"},
        "host":{"id":"full_immersion_recstudio","uid":"remote2.root.1"},"credits":0});
    let discard = json!({"actor":"runner","kind":"ability","mode":"discard-only",
        "source":{"id":"carnivore","uid":"rig.1"},"target":{"id":"marilyn_campaign"},
        "accessCost":{"kind":"discardOnly","count":2}});
    let mut input = json!({"moves":[install], "decisions":[{"move":discard}]});
    let original = input.clone();
    filter(&mut input, &mut BTreeSet::new());
    assert_eq!(input, original);
    assert!(valid_solver_move(&json!("corp"), &input["moves"][0]));
    assert!(valid_solver_move(
        &json!("runner"),
        &input["decisions"][0]["move"]
    ));
}

#[test]
fn an_approach_preserves_the_hidden_slot_in_a_solution_or_scripted_reply() {
    use crate::native::matches::valid_solver_move;
    use serde_json::json;
    let step = json!({
        "actor": "runner", "kind": "approach", "server": "hq",
        "ice": {"server":"hq", "zone":"ice", "position":2}
    });
    let mut input = json!({"moves":[step], "decisions":[{"move": step}]});
    input["moves"][0]["ice"]["note"] = "private".into();
    filter(&mut input, &mut BTreeSet::new());
    for movement in [&input["moves"][0], &input["decisions"][0]["move"]] {
        assert_eq!(*movement, step);
        assert!(valid_solver_move(&json!("runner"), movement));
    }
    // An address must not turn into an identified card by dropping its
    // position. A mixed hidden and visible selector is invalid.
    input["moves"][0]["ice"]["id"] = "ice_wall".into();
    filter(&mut input, &mut BTreeSet::new());
    assert!(!valid_solver_move(&json!("runner"), &input["moves"][0]));
}
