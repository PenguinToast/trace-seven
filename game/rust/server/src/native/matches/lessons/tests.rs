use super::*;
#[test]
fn walkthroughs() {
    let mut passed = Vec::new();
    for script in LESSONS.iter() {
        let side = if script.side == Side::Corp {
            trace7_command::Side::Corp
        } else {
            trace7_command::Side::Runner
        };
        let result = (|| -> Result<()> {
            let input = json!({"runId":"lessons","side":side,"lesson":script.key});
            let deal = select(&input, side)?;
            assert!(select(&input, side.other()).is_err());
            let pair = trace7_live::manual::Pair::new(
                deal.player.registration,
                deal.opponent.registration,
            )?;
            let game = script.game(pair)?;
            script.verify(game)
        })();
        match result {
            Ok(()) => passed.push(script.key.as_str()),
            Err(error) => eprintln!("{} {error}", script.key),
        }
    }
    assert_eq!(passed.len(), 9, "verified {passed:?}");
}

#[test]
fn a_filtered_offer_cannot_shift_a_cue_to_the_next_signed_action() {
    let side = trace7_command::Side::Corp;
    let deal = select(
        &json!({"runId":"lessons","side":side,"lesson":"corpIntro"}),
        side,
    )
    .unwrap();
    let pair = trace7_live::manual::Pair::new(deal.player.registration, deal.opponent.registration)
        .unwrap();
    let game = find("corpIntro").unwrap().game(pair).unwrap();
    let v = game.observation(Side::Corp).unwrap();
    let make = |title: &str, kind: &str| {
        serde_json::from_value::<Step>(
            json!({"actor":"learner","title":title,"text":"cue","pick":{"kind":kind}}),
        )
        .unwrap()
    };
    let steps = [make("Redraw", "mulligan")];
    let second = steps[0].target(&v).unwrap();
    assert!(second > 0);
    let visible = [(second, "signed redraw".to_string())];
    let cue = steps[0]
        .instruction(&v, visible.clone().into_iter(), &steps, 0)
        .unwrap();
    assert_eq!(cue["key"], "signed redraw");
    let hidden = [make("Keep", "keep")];
    assert!(
        hidden[0]
            .instruction(&v, visible.into_iter(), &hidden, 0)
            .is_none()
    );
    let contract = |step: &Step| serde_json::to_vec(&step.contract()).unwrap();
    assert_eq!(
        contract(&steps[0]),
        contract(&make("Change hand", "mulligan"))
    );
    assert_ne!(contract(&steps[0]), contract(&hidden[0]));
}

mod corp;

use crate::native::matches::{
    board,
    events::{Events, Slots},
    test_seats,
};
use trace7_live::manual::{
    Pair,
    Side::{Corp, Runner},
    observation::Offer,
};

/// Follow the signed-in learner path with the real deck admissions, prescribed
/// prelude, legal menus and consent checks. Policy resumes once the guide ends.
struct Walk {
    script: &'static Lesson,
    session: Match,
    game: ManualMatch,
    timing: Timing,
    memory: trace7_ai::Memory,
}

fn print(offer: &Offer) -> Option<&'static str> {
    offer.id.map(|id| id.name())
}

fn site<'a>(v: &'a Value, id: &str) -> &'a Value {
    v["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id)
        .unwrap()
}

fn has(pile: &Value, id: &str) -> bool {
    pile.as_array().unwrap().iter().any(|p| p["id"] == id)
}

impl Walk {
    fn open(key: &str) -> Self {
        crate::native::KEY.get_or_init(|| [42; 32]);
        let script = find(key).unwrap();
        let role = if script.side == Corp {
            trace7_command::Side::Corp
        } else {
            trace7_command::Side::Runner
        };
        let deal = select(&json!({"lesson":key}), role).unwrap();
        let pair = Pair::new(deal.player.registration, deal.opponent.registration).unwrap();
        let mut seats = test_seats();
        seats[script.side.other().name()]["owner"] = "AI".into();
        let mut session: Match = serde_json::from_value(json!({
            "id":"walkthrough","title":deal.title,"seed":"lesson","at":1,
            "revision":0,"branch":0,"head":0,"score":{},"seats":seats,
            "lesson":key,"runId":"lessons"
        }))
        .unwrap();
        let game = session.open_lesson(pair).unwrap();
        Self {
            script,
            session,
            game,
            timing: Timing::smart(),
            memory: Default::default(),
        }
    }

    fn view(&self, seat: Side) -> Value {
        board::view(&self.game, seat)
    }
    fn seat(&self) -> Observation {
        self.game
            .observation(self.game.trusted_game().side)
            .unwrap()
    }

    fn cue(&self, n: usize) -> (Observation, usize) {
        let mut seat = self.seat();
        let script = self.script;
        let step = &script.steps[n];
        assert!(
            self.game.trusted_game().winner.is_none(),
            "{} step {n}",
            script.key
        );
        assert_eq!(step.side(script.side), seat.side, "{} step {n}", script.key);
        let primary = step
            .target(&seat)
            .unwrap_or_else(|| panic!("{} step {n} in {}", script.key, seat.phase));
        let signed = SignedMenu::new(&self.session, &self.game, seat.side);
        let mut keys = (0..seat.offers.len())
            .map(|i| signed.key(i))
            .collect::<Vec<_>>();
        let instruction =
            step.instruction(&seat, keys.iter().cloned().enumerate(), &script.steps, n);
        if seat.side == script.side {
            let cue = instruction.as_ref().unwrap();
            assert_eq!(cue["key"], keys[primary]);
            for field in ["title", "text"] {
                assert!(cue[field].as_str().is_some_and(|s| !s.is_empty()));
            }
        } else {
            assert!(instruction.is_none());
            assert_eq!(self.session.guided_bot(&seat).unwrap(), Some(primary));
        }
        // Reordering the menu must preserve every term, including the
        // physical copy, the chosen breaker activation and the signed key.
        let picked = seat.offers[primary].clone();
        seat.offers.reverse();
        keys.reverse();
        let alternate = step.target(&seat).unwrap();
        assert_eq!(seat.offers[alternate], picked);
        assert_eq!(
            step.instruction(&seat, keys.into_iter().enumerate(), &script.steps, n),
            instruction
        );
        if seat.side != script.side {
            let opponent = self.session.guided_bot(&seat).unwrap().unwrap();
            assert_eq!(seat.offers[opponent], picked);
        }
        seat.offers.reverse();
        (seat, primary)
    }

    fn pick(&self, index: usize) -> Choice {
        Choice::single(&self.game, self.game.trusted_game().side, index).unwrap()
    }
    fn submit(&mut self, choice: Choice) -> Result<Value> {
        let seat = self.seat();
        let kind = seat.offers[choice.index(&self.game)?].kind;
        let progress = self.session.follow(&self.game, seat.side, &choice)?;
        let slots = Slots::capture(&self.game);
        self.game.begin_revision((self.session.revision + 1) as u32);
        self.play(choice);
        self.session.completed(progress, &self.game)?;
        self.session.revision += 1;
        let mut v = self.view(self.script.side);
        if self.game.trusted_game().winner.is_some() {
            let mut events = Events::capture(&self.game);
            events.bind_slots(&slots);
            events.project(&self.game, self.script.side, seat.side, kind.key(), &mut v);
        }
        Ok(v)
    }

    fn play(&mut self, choice: Choice) {
        let actor = self.game.trusted_game().side;
        choice
            .play_step(&mut self.game, actor, &mut self.timing)
            .unwrap();
    }
}

mod mission;
mod runner;
