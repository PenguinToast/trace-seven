//! Match-driver fixtures for seat-limited policy tests. Only the test driver
//! sees the position. Policy inputs always come from the acting observation
//! and explicitly supplied registrations, never a hand or a deck iterator.
use super::*;
use serde_json::{Value, json};
use trace7_rules::{Action, Deck, Game, Phase, Side, puzzle::Position};

/// Published deck lists used by Skirmish. Resolve by name before a match
/// starts so a policy fixture cannot accidentally infer counts from play.
fn decks() -> &'static BTreeMap<String, Value> {
    static DECKS: std::sync::LazyLock<BTreeMap<String, Value>> = std::sync::LazyLock::new(|| {
        let mut library = BTreeMap::new();
        for text in [
            include_str!("../../../../data/decks.json"),
            include_str!("../../../../data/sparringCorp.json"),
            include_str!("../../../../data/sparringRunner.json"),
            include_str!("../../../../data/advancedSparring.json"),
            include_str!("../../../../data/startupSparring.json"),
            include_str!("../../../../data/challengers.json"),
            include_str!("../../../../data/archetypes.json"),
            include_str!("../../../../data/worlds.json"),
            include_str!("../../../../data/originalDecks.json"),
            include_str!("../../../../data/eternalSparring.json"),
            include_str!("../../../../data/rebootPreconstructed.json"),
        ] {
            library.extend(serde_json::from_str::<BTreeMap<String, Value>>(text).unwrap());
        }
        let history: BTreeMap<String, Value> =
            serde_json::from_str(include_str!("../../../../data/historicalStandard.json")).unwrap();
        for (format, pair) in history {
            for side in ["runner", "corp"] {
                let mut deck = pair[side].clone();
                deck["format"] = json!(format);
                deck["side"] = json!(side);
                library.insert(format!("nrdb{}", deck["nrdb"].as_str().unwrap()), deck);
            }
        }
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../bench/historicalWorlds.json");
        let worlds: BTreeMap<String, Value> =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        for (name, deck) in worlds {
            library.insert(format!("historical-worlds-{name}"), deck);
        }
        library
    });
    &DECKS
}

pub(crate) fn registration(name: &str) -> &'static Value {
    decks()
        .get(name)
        .unwrap_or_else(|| panic!("unknown deck {name}"))
}

pub(crate) fn registered(name: &str) -> List {
    serde_json::from_value(registration(name)["cards"].clone())
        .unwrap_or_else(|e| panic!("invalid registration for {name}: {e}"))
}

pub(crate) fn deck(name: &str) -> Deck {
    let data = registration(name);
    Deck {
        identity: trace7_rules::id(data["identity"].as_str().unwrap()).unwrap(),
        format: data["format"].as_str().unwrap_or("standard").to_owned(),
        copies: registered(name)
            .into_iter()
            .flat_map(|(id, n)| std::iter::repeat_n(id, n.into()))
            .collect(),
    }
}

pub(crate) struct Pilot {
    seat: Side,
    pub game: Game,
    pub memory: Memory,
    pub own: List,
    pub opponent: List,
    pub level: u8,
    pub practice: bool,
    pub roll: Option<f64>,
}

impl Pilot {
    pub fn open(mut fixture: Value) -> Self {
        // Reuse placement and physical card allocation, with ordinary match
        // rules after setup and no solver objective or turn limit.
        let fields = fixture.as_object_mut().unwrap();
        fields.entry("id").or_insert(json!("pilot"));
        fields.entry("target").or_insert(json!({"kind":"points"}));
        let position: Position = serde_json::from_value(fixture).unwrap();
        let mut game = position.open().unwrap();
        game.objective = None;
        Self::new(game)
    }

    pub fn rig(side: Side) -> Self {
        let mut p = Self::open(json!({
            "side":side,"clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8]}
        }));
        p.game.turn = 1;
        p.game.serial = 2;
        p.game.goal = 6;
        p.game.corp.clicks = 4;
        p.game.runner.clicks = 4;
        p.game.phase = Phase::Action;
        p
    }

    pub fn new(game: Game) -> Self {
        Self {
            seat: game.side,
            game,
            memory: Memory::default(),
            own: List::new(),
            opponent: List::new(),
            level: ARCHITECT,
            practice: true,
            roll: None,
        }
    }

    pub fn context(&self) -> Context<'_> {
        Context {
            level: self.level,
            practice: self.practice,
            own: (!self.own.is_empty()).then_some(&self.own),
            opponent: (!self.opponent.is_empty()).then_some(&self.opponent),
            roll: self.roll,
        }
    }

    pub fn observe(&self) -> Observation {
        self.game
            .observe(self.game.side, &self.game.actions())
            .unwrap()
    }

    fn decision(&self, v: &Observation) -> Decision {
        assert_eq!(v.side, self.seat, "seat memory cannot be shared");
        decide(v, &self.memory, self.context()).unwrap()
    }

    pub fn pick(&self) -> Offer {
        let mut v = self.observe();
        let next = self.decision(&v);
        v.offers.swap_remove(next.index)
    }

    /// Only the policy's own committed decision changes its memory.
    pub fn step(&mut self) -> Offer {
        let menu = self.game.actions();
        let mut v = self.game.observe(self.game.side, &menu).unwrap();
        let next = self.decision(&v);
        self.apply(menu[next.index].clone());
        self.memory = next.memory;
        v.offers.swap_remove(next.index)
    }

    pub fn choose(&mut self, pick: impl Fn(&Offer) -> bool) -> Offer {
        let menu = self.game.actions();
        let mut v = self.game.observe(self.game.side, &menu).unwrap();
        let i = v
            .offers
            .iter()
            .position(pick)
            .unwrap_or_else(|| panic!("missing offer in {:?}", v.offers));
        self.apply(menu[i].clone());
        v.offers.swap_remove(i)
    }

    pub fn apply(&mut self, action: Action) {
        self.game.begin_recording();
        self.game.apply(action.clone()).unwrap_or_else(|e| {
            panic!("{action:?} failed with {e}. Menu {:?}", self.game.actions())
        });
    }

    pub fn pass(&mut self) {
        self.apply(Action::Continue);
    }

    pub fn until_action(&mut self) {
        for _ in 0..100 {
            if self.game.phase == Phase::Action {
                return;
            }
            self.pass();
        }
        panic!("did not reach action window")
    }
}
