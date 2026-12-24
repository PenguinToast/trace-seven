//! Seat invitations and spectator links are separate capabilities. Consent
//! for the current deck must describe the same policy for both players.
use super::{Result, flag, id};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Policy {
    pub private: bool,
    pub public_seats: bool,
    pub open_decklists: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub live_pointers: Option<bool>,
    pub spectators: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub watch_invite: Option<String>,
    pub public_spectators: bool,
    pub allow_spectator_chat: bool,
    pub full_info: bool,
    pub public_full_info: bool,
}

impl Policy {
    pub(super) fn new(frame: &Value) -> Result<Self> {
        let public = !flag(frame, "private", true)?;
        let shared = flag(frame, "publicSpectators", false)?;
        let independent = frame["spectators"].is_string();
        let invalid = "Invalid viewing policy";
        let audience = if independent {
            if frame.get("publicSpectators").is_some() {
                return Err(invalid.into());
            }
            match frame["spectators"].as_str() {
                Some(s @ ("link" | "public" | "off")) => s,
                _ => return Err(invalid.into()),
            }
        } else {
            let allow = flag(frame, "spectators", false)?;
            if shared && (public || !allow) {
                return Err(invalid.into());
            }
            if public || shared {
                "public"
            } else if allow {
                "link"
            } else {
                "off"
            }
        };
        let full = flag(frame, "fullInfo", false)?;
        let public_full = flag(frame, "publicFullInfo", false)?;
        if full && audience == "off" {
            return Err(invalid.into());
        }
        if public_full && (!full || audience != "public") {
            return Err(
                "Public full-information viewing requires public spectators and full information."
                    .into(),
            );
        }
        let live = flag(frame, "livePointers", false)?;
        Ok(Self {
            private: !public || audience != "public",
            public_seats: public && independent,
            open_decklists: flag(frame, "openDecklists", false)?,
            live_pointers: frame.get("livePointers").map(|_| live),
            spectators: audience != "off",
            watch_invite: if independent && audience == "link" {
                Some(format!("view_{}", id()?))
            } else {
                None
            },
            public_spectators: !public && audience == "public",
            allow_spectator_chat: flag(frame, "allowSpectatorChat", true)?,
            full_info: full,
            public_full_info: public_full,
        })
    }

    pub(super) fn viewing(&self) -> &'static str {
        if !self.spectators {
            "off"
        } else if self.public_spectators || !self.private {
            "public"
        } else {
            "invite"
        }
    }

    pub(super) fn consent(&self, p: &Value) -> Result<Option<String>> {
        for (missing, message) in [
            (
                self.live_pointers == Some(true) && p["livePointers"] != true,
                "Both players must agree to live pointers.",
            ),
            (
                self.open_decklists && p["openDecklists"] != true,
                "Both players must agree to open decklists.",
            ),
            (
                self.spectators && p["spectators"] != true,
                "This room allows spectators. Refresh and review before you ready up.",
            ),
            (
                self.public_spectators && p["publicSpectators"] != true,
                "Both players must agree to public spectators.",
            ),
            (
                self.public_full_info && (p["publicFullInfo"] != true || p["fullInfo"] != true),
                "Both players must agree to public full-information viewing.",
            ),
            (
                self.full_info && p["fullInfo"] != true,
                "Both players must agree to the full-information link.",
            ),
        ] {
            if missing {
                return Err(message.into());
            }
        }

        Ok(self.required_consent())
    }

    /// A saved vote applies only to this exact disclosure policy.
    pub(super) fn required_consent(&self) -> Option<String> {
        let viewing = if self.public_full_info {
            "lobbyFull"
        } else if self.watch_invite.is_some() {
            if self.full_info {
                "inviteFull"
            } else {
                "inviteBoard"
            }
        } else if self.public_spectators {
            if self.full_info {
                "publicFull"
            } else {
                "publicBoard"
            }
        } else if self.full_info {
            "full"
        } else if self.spectators {
            "board"
        } else {
            "off"
        };
        let mut value = viewing.to_owned();
        if self.open_decklists {
            value = format!("openDecklists:{value}");
        }
        if self.live_pointers == Some(true) {
            value = format!("livePointers:{value}");
        }
        (value != "off").then_some(value)
    }

    pub(super) fn match_options(&self, room: &str) -> Result<Value> {
        let mut options = json!({
            "room":room, "spectators": self.spectators, "listed":!self.private, "publicSeats":self.public_seats,
            "openDecklists": self.open_decklists, "livePointers":self.live_pointers.unwrap_or_default(),
            "publicSpectators":self.public_spectators, "publicFullInfo":self.public_full_info,
            "allowSpectatorChat":self.allow_spectator_chat,
        });
        if self.viewing() == "invite" {
            options["watchKey"] = id()?.into();
        }
        if self.full_info {
            options["fullKey"] = id()?.into();
        }
        Ok(options)
    }
}
