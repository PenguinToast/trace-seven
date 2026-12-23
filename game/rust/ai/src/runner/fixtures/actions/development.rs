//! Public registrations and genuine Runner choices. The pilot can see
//! only its own observation and the two explicitly supplied lists.
use super::*;
mod dig;

fn print(name: &str) -> PrintId {
    id(name).unwrap()
}

fn step(p: &mut Pilot) -> Offer {
    let action = p.step();
    settle(p);
    action
}

fn inspect<T>(p: &Pilot, f: impl FnOnce(&Seat<'_>) -> T) -> T {
    let v = p.observe();
    let m = p.memory.observed(&v);
    f(&Seat::new(&v, &m, p.context()))
}

fn list(cards: Value) -> List {
    serde_json::from_value(cards).unwrap()
}
mod discovery;
mod draw;
mod income;

mod engines;
mod heap;
