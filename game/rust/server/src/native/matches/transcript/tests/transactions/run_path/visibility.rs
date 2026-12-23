use super::*;
use trace7_live::manual::{Cause, EventId, JournalEntry, Occurrence, Origin};

// Inject one recorded fact under a private card instruction to cover sources
// available to card code but not selectable from the ordinary priority menu.
fn under(t: &Table, cause: Cause, fact: Occurrence) -> Frame {
    let mut history = Activity::default();
    history.events.push(JournalEntry {
        id: EventId::from_raw(1),
        parent: None,
        origin: Origin {
            invocation: 1,
            cause,
            public_slot: false,
            face: 0,
        },
        fact,
    });
    let facts = Events::derive(&t.game, &history);
    let seats = SIDES.map(|seat| {
        let mut view = board::view(&t.game, seat);
        facts.project(&t.game, seat, Runner, "continue", &mut view);
        view
    });
    Frame {
        seats,
        observers: None,
    }
}

// runTraversal:95
#[test]
fn a_forced_encounter_keeps_its_public_ice_but_omits_a_hidden_deck_source() {
    let t = Table::position(position(json!([{"id":"rd","ice":["palisade"]}]), json!([])));
    let g = t.game.trusted_game();
    let hidden = &g.corp.deck[0];
    let ice = &g.server("rd").unwrap().ice[0];
    let f = under(
        &t,
        Cause::Card(hidden.into()),
        Occurrence::Encountered {
            ice: ice.into(),
            forced: true,
        },
    );
    for seat in ["runner", "corp", "public"] {
        let v = f.view(seat);
        assert!(
            v["log"]
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m == "Encounter Palisade")
        );
        let captions = v["logMessages"].to_string();
        assert!(!captions.contains(hidden.id.name()) && !captions.contains(&g.handle(hidden)));
    }
}

// runTraversal:151
#[test]
fn only_the_public_run_event_exposes_a_copy_and_action() {
    let mut def = position(json!([]), json!([]));
    def["runner"]["hand"] = json!(["tread_lightly"]);
    let mut t = Table::position(def.clone());
    t.choose(|a| matches!(a, Action::Play { .. }));
    t.choose(|a| matches!(a,Action::Runner(RunnerChoice::Run(s)) if s=="archives"));
    let mut public = None;
    for seat in BOTH {
        let starts = events(&t, seat, "start");
        let uid = starts[0]["sourceUid"].as_str().unwrap();
        assert_eq!(
            starts,
            [json!({"server":"archives","sourceUid":uid,"sourceId":"tread_lightly"})]
        );
        assert_eq!(public.get_or_insert(uid.to_owned()), uid);
    }
    let private = Table::position(def);
    let copy = &private.game.trusted_game().runner.hand[0];
    let f = under(
        &private,
        Cause::PrintOnly(copy.into()),
        Occurrence::RunStarted {
            server: "archives".into(),
            bad_publicity: 0,
        },
    );
    for seat in BOTH {
        let v = f.view(seat);
        let e = &v["events"][0];
        assert!(e.get("action").is_none());
        assert_eq!(e["start"], json!({"server":"archives"}));
        assert_eq!(
            e["cause"],
            if seat == "runner" {
                json!({"kind":"card","id":"tread_lightly"})
            } else {
                json!({"kind":"hidden"})
            }
        );
    }
}
