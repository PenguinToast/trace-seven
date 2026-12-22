//! Private version-2 referee trace. No training, menu or model code reads it.
//! Compare matched listeners separately from abilities that actually start.
//! Source movement and closing a window can legitimately separate the two.
use super::{Pending, Side, card, registry};

fn tracked(p: &Pending) -> bool {
    super::listener_event(p.event)
        && !registry::ability(p.source.id, p.event)
            .expect("Window::prepare checked every entry")
            .intrinsic
}

pub(super) fn matched(tape: &mut Vec<String>, pending: &[Pending]) {
    let before = tape.len();
    // Matching interleaves owners differently between engines. Only order
    // inside an owner's queue can affect choices. Keep every duplicate.
    for side in [Side::Corp, Side::Runner] {
        for p in pending {
            let print = card(p.source.id);
            if print.side == side && tracked(p) {
                if tape.len() == before {
                    tape.push("match".into());
                }
                tape.push(format!("{}:{}", p.event, print.id));
            }
        }
    }
}

pub(super) fn fired(tape: &mut Vec<String>, p: &Pending) {
    if tracked(p) {
        tape.push(format!("fire:{}:{}", p.event, card(p.source.id).id));
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Action, Finish, Game, Handler, Phase, Result, Side, Source, Window, resume,
    };
    use crate::catalog::id;
    use crate::menu::test_game;

    fn finish(_: &mut Game) -> Result {
        Ok(())
    }

    fn inert(g: &mut Game, _: Action) -> Result {
        resume(g)
    }

    #[test]
    fn observes_an_inert_singleton_even_without_a_prompt_or_state_change() {
        let mut g = test_game(Side::Corp, &[], 3, 7);
        g.listener_tape = Some(Vec::new());
        let mut w = Window::new("rez", Phase::Trigger, Finish::Test(finish));
        w.push(
            Source::retained(id("echo").unwrap()),
            "rez",
            Handler::Test(inert),
        );
        w.start(&mut g).unwrap();
        assert_eq!(
            g.listener_tape.unwrap(),
            ["match", "rez:echo", "fire:rez:echo"]
        );
    }

    #[test]
    fn duplicate_matches_are_preserved_but_invalidated_sources_never_fire() {
        let mut g = test_game(Side::Runner, &[], 3, 7);
        g.listener_tape = Some(Vec::new());
        let mut w = Window::new("steal", Phase::Trigger, Finish::Test(finish));
        let absent = |n| Source {
            id: id("nanuq").unwrap(),
            origin: super::super::Origin::Rig(n),
        };
        w.push(absent(1), "steal", Handler::Test(inert));
        w.push(
            Source::retained(id("divested_trust").unwrap()),
            "steal",
            Handler::Test(inert),
        );
        w.push(absent(2), "steal", Handler::Test(inert));
        w.start(&mut g).unwrap();
        assert_eq!(
            g.listener_tape.unwrap(),
            [
                "match",
                "steal:divested_trust",
                "steal:nanuq",
                "steal:nanuq",
                "fire:steal:divested_trust",
            ]
        );
    }
}
