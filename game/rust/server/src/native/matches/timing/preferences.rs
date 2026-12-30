//! A live key can toggle a flag. Once decoded, both live play and authored
//! solutions carry the desired state. Only a real change can withdraw an
//! existing answer or be recorded as a step in a solution.
#[cfg(test)]
use super::ManualMatch;
use super::{INVALID, Mode, PaidWindow, Result, Seat, Side, Timing, WINDOWS};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(in super::super) enum Pause {
    Next,
    All,
    Program,
    Funding,
}

impl Pause {
    pub(in super::super) fn key(self) -> &'static str {
        match self {
            Self::Next => "hold",
            Self::All => "windows",
            Self::Program => "review-programs",
            Self::Funding => "funding",
        }
    }

    fn enabled(self, seat: &Seat) -> bool {
        match self {
            Self::Next => seat.hold,
            Self::All => seat.manual,
            Self::Program => seat.review_programs,
            Self::Funding => seat.mode(Stop::Payment) == Mode::Always,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(try_from = "String", into = "&'static str")]
pub(in super::super) enum Stop {
    Window(PaidWindow),
    Program,
    Payment,
}

impl TryFrom<String> for Stop {
    type Error = &'static str;

    fn try_from(name: String) -> std::result::Result<Self, Self::Error> {
        Self::parse(&name)
    }
}

impl From<Stop> for &'static str {
    fn from(stop: Stop) -> Self {
        stop.key()
    }
}

impl Stop {
    pub(super) fn all() -> impl Iterator<Item = Self> {
        WINDOWS
            .iter()
            .copied()
            .map(Self::Window)
            .chain([Self::Program, Self::Payment])
    }

    pub(super) fn parse(name: &str) -> std::result::Result<Self, &'static str> {
        Self::all().find(|s| s.key() == name).ok_or(INVALID)
    }

    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Window(window) => window.key(),
            Self::Program => "program-install",
            Self::Payment => "payment",
        }
    }

    pub(super) fn allows(self, side: Side, mode: Mode) -> bool {
        match self {
            Self::Window(_) => true,
            Self::Program if side != Side::Runner => false,
            Self::Program | Self::Payment => matches!(mode, Mode::Smart | Mode::Always),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Preference {
    Pause(Pause, bool),
    Timing(Stop, Mode),
}

impl Preference {
    /// Preserve the existing private timeline spelling. Live play never
    /// uses this string to reconstruct an instruction.
    pub(in super::super) fn key(self) -> String {
        match self {
            Self::Pause(when, _) => when.key().into(),
            Self::Timing(stop, mode) => {
                format!("stop/{}/{}", stop.key(), json!(mode).as_str().unwrap())
            }
        }
    }

    /// A repeated request can still set the account default, even though
    /// the current table is already using this policy.
    pub(in super::super) fn account_patch(self) -> Option<Value> {
        match self {
            Self::Pause(Pause::All, enabled) => Some(json!({"manualWindows": enabled})),
            Self::Pause(..) => None,
            Self::Timing(stop, mode) => Some(json!({(stop.key()): mode})),
        }
    }

    fn allowed(self, side: Side) -> bool {
        match self {
            Self::Pause(Pause::Program, _) => side == Side::Runner,
            Self::Pause(..) => true,
            Self::Timing(stop, mode) => stop.allows(side, mode),
        }
    }

    fn changes(self, seat: &Seat) -> bool {
        match self {
            Self::Pause(when, enabled) => when.enabled(seat) != enabled,
            Self::Timing(stop, mode) => seat.mode(stop) != mode,
        }
    }

    pub(super) fn affects(self, window: PaidWindow) -> bool {
        match self {
            Self::Pause(Pause::All | Pause::Next, _) => true,
            Self::Timing(Stop::Window(selected), _) => selected == window,
            _ => false,
        }
    }
}

impl Timing {
    pub(in super::super) fn preference(&self, side: Side, key: &str) -> Result<Option<Preference>> {
        let setting = if let Some(stop) = key.strip_prefix("stop/") {
            let (window, mode) = stop.split_once('/').ok_or(INVALID)?;
            Preference::Timing(
                Stop::parse(window)?,
                Mode::deserialize(Value::from(mode)).map_err(|_| INVALID)?,
            )
        } else {
            let Some(when) = [Pause::Next, Pause::All, Pause::Program, Pause::Funding]
                .into_iter()
                .find(|when| when.key() == key)
            else {
                return Ok(None);
            };
            Preference::Pause(when, !when.enabled(&self.0[side as usize]))
        };
        if !setting.allowed(side) {
            return Err(INVALID.into());
        }
        Ok(Some(setting))
    }

    pub(in super::super) fn can_record(&self, side: Side, setting: Preference) -> bool {
        let seat = &self.0[side as usize];
        setting.allowed(side)
            && setting.changes(seat)
            && !(seat.manual && matches!(setting, Preference::Timing(..)))
    }

    /// Return whether a window or pending answer could have changed.
    pub(super) fn set(&mut self, side: Side, setting: Preference) -> Result<bool> {
        let seat = &mut self.0[side as usize];
        if !setting.allowed(side) {
            return Err(INVALID.into());
        }
        let changed = setting.changes(seat);
        if changed
            && seat
                .prepared
                .as_ref()
                .is_some_and(|p| setting.affects(p.window()))
        {
            seat.prepared = None;
        }
        match setting {
            Preference::Pause(Pause::Next, enabled) => seat.hold = enabled,
            Preference::Pause(Pause::Program, enabled) => seat.review_programs = enabled,
            Preference::Pause(Pause::All, enabled) => seat.manual = enabled,
            Preference::Pause(Pause::Funding, enabled) => {
                seat.manual_funding = enabled;
                seat.stops.remove(Stop::Payment.key());
            }
            Preference::Timing(stop, mode) => {
                if stop == Stop::Payment {
                    seat.manual_funding = false;
                }
                if mode == Mode::Smart {
                    seat.stops.remove(stop.key());
                } else {
                    seat.stops.insert(stop.key().into(), mode);
                }
            }
        }
        Ok(changed)
    }

    #[cfg(test)]
    pub(in super::super) fn update(&mut self, side: Side, key: &str) -> Result<()> {
        self.set(side, self.preference(side, key)?.ok_or(INVALID)?)
            .map(drop)
    }

    #[cfg(test)]
    pub(in super::super) fn apply_key(
        &mut self,
        game: &mut ManualMatch,
        side: Side,
        key: &str,
    ) -> Result<()> {
        let setting = self.preference(side, key)?.ok_or(INVALID)?;
        self.apply_preference(game, side, setting)
    }
}
