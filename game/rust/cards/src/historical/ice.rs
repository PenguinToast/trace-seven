use crate::ice::{Hit, Subroutine::*, Trash as TrashTarget};
use crate::shared::prelude::*;

const fn printed(rows: &'static [Subroutine]) -> Definition {
    Definition {
        ice: Some(ice(rows)),
        ..Definition::EMPTY
    }
}

const fn bioroid(rows: &'static [Subroutine]) -> Definition {
    Definition {
        ice: Some(Ice {
            break_clicks: 1,
            ..ice(rows)
        }),
        ..Definition::EMPTY
    }
}

const fn armored(rows: &'static [Subroutine]) -> Definition {
    Definition {
        advanceable: true,
        strength: Some(|p| p.advancement()),
        ..printed(rows)
    }
}

const CORE: Subroutine = Damage(Hit::core(1));
const TAGGED_END: Subroutine = EndIf(|g| g.tags > 0);
const TRASH_PROGRAM: Subroutine = Trash(TrashTarget::PROGRAM);

pub(crate) const CARDS: crate::Definitions = &[
    ("heimdall_1_0", &bioroid(&[CORE, EndRun, EndRun])),
    ("viktor_1_0", &bioroid(&[CORE, EndRun])),
    ("rototurret", &printed(&[TRASH_PROGRAM, EndRun])),
    ("neural_katana", &printed(&[Damage(Hit::net(3))])),
    ("wall_of_thorns", &printed(&[Damage(Hit::net(2)), EndRun])),
    (
        "tollbooth",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::PayIfAbleOrEndRun(3))],
            ..printed(&[EndRun])
        },
    ),
    ("hadrians_wall", &armored(&[EndRun, EndRun])),
    ("ice_wall", &armored(&[EndRun])),
    ("enigma", &printed(&[LoseClicks(1), EndRun])),
    ("wall_of_static", &printed(&[EndRun])),
    ("janus_1_0", &bioroid(&[CORE; 4])),
    ("hourglass", &printed(&[LoseClicks(1); 3])),
    ("eli_1_0", &bioroid(&[EndRun; 2])),
    ("bastion", &printed(&[EndRun])),
    ("quandary", &printed(&[EndRun])),
    ("rainbow", &printed(&[EndRun])),
    ("fire_wall", &armored(&[EndRun])),
    ("pachinko", &printed(&[TAGGED_END; 2])),
    ("spiderweb", &printed(&[EndRun; 3])),
    ("cobra", &printed(&[TRASH_PROGRAM, Damage(Hit::net(2))])),
    ("vanilla", &printed(&[EndRun])),
    ("battlement", &printed(&[EndRun; 2])),
    ("envelope", &printed(&[Damage(Hit::net(1)), EndRun])),
];
