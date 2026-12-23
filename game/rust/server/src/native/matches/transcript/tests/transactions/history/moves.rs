use super::*;
use crate::native::matches::playback;

// playbackMove:11
#[test]
fn hosted_install_uses_the_new_copy_handle_and_keeps_the_source_hand_private() {
    const HOST: &str = "full_immersion_recstudio";
    const ASSET: &str = "hostile_takeover";
    let mut t = Table::position(json!({
        "id":"hosted-replay","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":SYNDICATE,"hand":[ASSET],"deck":["hedge_fund"],"credits":10},
        "runner":{"identity":CATALYST,"hand":[],"credits":5},
        "servers":[{"id":"remote1","root":[{"id":HOST,"rezzed":true}]}]
    }));
    while !t
        .game
        .menu(Corp)
        .iter()
        .any(|a| matches!(a, Action::Install { .. }))
    {
        t.apply(Action::Continue);
    }
    let g = t.game.trusted_game();
    let p = &g.corp.hand[0];
    let old = g.handle(p);
    let child = p.uid;
    let host = &g.server("remote1").unwrap().root[0];
    let holder = g.handle(host);
    let parent = host.uid;
    t.choose(|a| matches!(a,Action::Install{uid,server:Some(key),..} if *uid==child && *key == format!("host/{holder}")));
    let g = t.game.trusted_game();
    let installed = g.piece(child).unwrap();
    assert_eq!(installed.host, Some(parent));
    let current = g.handle(installed);
    assert_ne!(current, old);
    for seat in ["corp", "runner", "public", "omni"] {
        let frame = t.frames.last().unwrap().view(seat);
        let event = frame["events"]
            .as_array()
            .unwrap()
            .iter()
            .rfind(|e| e["kind"] == "install")
            .unwrap();
        let owner = matches!(seat, "corp" | "omni");
        assert_eq!(event["uid"], current, "{seat} {event}");
        assert_eq!(event["host"], holder, "{seat} {event}");
        assert_eq!(event["zone"], "hand");
        assert_eq!(event["handUid"].as_str(), owner.then_some(old.as_str()));
        assert_eq!(event["id"].as_str(), owner.then_some(ASSET));
        if !owner {
            assert!(!frame.to_string().contains(&old) && !frame.to_string().contains(ASSET));
            let compact = playback::compact(frame).unwrap();
            let host = compact["servers"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|s| s["root"].as_array().into_iter().flatten())
                .find(|c| c["uid"] == holder)
                .unwrap();
            let hidden = &host["hosted"][0];
            assert_eq!(hidden["hostedSide"], "corp");
            assert!(hidden.get("id").is_none() && hidden.get("seenId").is_none());
        }
    }
}
