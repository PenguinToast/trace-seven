//! The authenticated seat and saved votes determine access. A public brief
//! describes that decision but is never a credential for reading a recording.
use crate::Side;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Ordinary,
    Heist,
    FinalRaid,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Grant {
    Private,
    Donor(Side),
    Mutual,
    Solo,
}

#[derive(Clone, Copy)]
pub struct Consent {
    actor: Side,
    grant: Grant,
}

impl Consent {
    pub fn for_seat(
        actor: Side,
        opponent: &str,
        room: bool,
        mode: Mode,
        shares: &[Side],
        donor: Option<Side>,
    ) -> Self {
        let grant = match (room, opponent, mode) {
            (false, "AI", Mode::Ordinary) => Grant::Solo,
            (false, "AI", Mode::FinalRaid) if actor == Side::Runner => Grant::Solo,
            (true, "AI" | "", _) => Grant::Private,
            (true, _, Mode::Ordinary) => match shares {
                [only] if Some(*only) == donor => Grant::Donor(*only),
                [a, b] if a != b => Grant::Mutual,
                _ => Grant::Private,
            },
            _ => Grant::Private,
        };
        Self { actor, grant }
    }

    pub fn actor(self) -> Side {
        self.actor
    }

    pub fn granted(self) -> Option<Side> {
        match self.grant {
            Grant::Donor(side) => Some(side),
            _ => None,
        }
    }

    pub fn shared(self) -> bool {
        matches!(self.grant, Grant::Mutual | Grant::Solo)
    }

    pub fn solo(self) -> bool {
        self.grant == Grant::Solo
    }
}
