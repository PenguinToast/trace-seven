//! Identifying a mark discloses the central before the player's optional
//! run. Use this step's board, including when the Runner declines to run.
use super::{Check, Value};
use trace7_rules::cards::Central;

pub(super) fn recorded(board: &Value) -> Check<Option<Central>> {
    let mut found = None;
    for site in board["servers"].as_array().ok_or("servers")? {
        match site.get("marked") {
            None | Some(Value::Bool(false)) => continue,
            Some(Value::Bool(true)) if found.is_none() => (),
            _ => return Err("mark"),
        }
        let id = site["id"].as_str().ok_or("mark")?;
        found = [Central::Hq, Central::Rd, Central::Archives]
            .into_iter()
            .find(|s| s.id() == id);
        if found.is_none() {
            return Err("mark");
        }
    }
    Ok(found)
}

#[test]
fn only_a_single_explicit_central_can_identify_a_mark() {
    use serde_json::json;
    let mut board = json!({
        "servers": [{"id":"rd"}, {"id":"hq","marked":false}],
        "run": {"server":"hq"}
    });
    assert_eq!(recorded(&board), Ok(None));
    board["servers"][0]["marked"] = true.into();
    assert_eq!(recorded(&board), Ok(Some(Central::Rd)));
    board["servers"][1]["marked"] = true.into();
    assert!(recorded(&board).is_err());
    board["servers"][0]["marked"] = false.into();
    board["servers"][1]["id"] = "remote1".into();
    assert!(recorded(&board).is_err());
}
