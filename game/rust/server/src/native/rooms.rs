//! Native tables. The socket owns the transaction (including the command
//! receipt). Lock the room before assigning seats and keep it locked through
//! the first deal so racing ready votes cannot start a second match.
pub(in crate::native) mod activity;
pub(in crate::native) mod campaign;
pub(in crate::native) mod course;
pub(crate) mod deck;
mod directory;
pub(super) mod follow;
mod policy;
mod profile;
#[cfg(feature = "native-push")]
pub(super) mod push;
mod puzzle;
mod result;
mod store;
mod talk;

use super::{Identity, Update, matches, plain};
use crate::native::spans::Span;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use deck::{Seat, Side, Style};
use trace7_live::manual::Pair;
pub(super) type Seats = BTreeMap<Side, Seat>;
#[cfg(test)]
pub use directory::lobby;
pub(in crate::native) use directory::read_lobby;
use directory::{refresh, rewards};
use policy::Policy;
pub(in crate::native) use profile::resolve_links;
pub(in crate::native) use result::close_viewing;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
pub use talk::chat;
pub(in crate::native) use talk::{append as append_chat, lines as chat_lines};
use tokio_postgres::Transaction;

type Result<T> = std::result::Result<T, String>;
const UNAVAILABLE: &str = "Table unavailable";
const WAITING_MS: i64 = 24 * 60 * 60_000;

use super::hosted;

async fn admit(tx: &Transaction<'_>, owner: &str, joining: bool) -> Result<()> {
    let cutoff = now() - WAITING_MS;
    if !joining {
        activity::due(tx, now()).await?;
    }
    if !hosted() {
        return Ok(());
    }
    Span::LOCK.run(tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtext('netrunner-room-quota'), hashtext(current_schema()))",
        &[],
    )).await.map_err(database)?;
    let counts = tx
        .query_one(
            "SELECT count(*), count(*) FILTER (WHERE data#>>'{seats,corp,owner}'=$1
             OR data#>>'{seats,runner,owner}'=$1)
         FROM native_rooms WHERE data->>'match' IS NULL AND coalesce(coalesce(data->>'lastActiveAt',data->>'graceStartedAt')::bigint > $2,true)",
            &[&owner, &cutoff],
        )
        .await
        .map_err(database)?;
    if !joining && counts.get::<_, i64>(0) >= 128 {
        return Err("All tables are in use. Try again later.".into());
    }
    if counts.get::<_, i64>(1) >= 4 {
        return Err("Leave an open table before taking another seat.".into());
    }
    Ok(())
}

fn database<E>(_: E) -> String {
    "Unable to update the lobby. Please try again.".into()
}
fn now() -> i64 {
    super::now() as i64
}
fn id() -> Result<String> {
    let mut bytes = [0; 18];
    getrandom::fill(&mut bytes).map_err(database)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}
fn flag(p: &Value, key: &str, default: bool) -> Result<bool> {
    match p.get(key) {
        None => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        _ => Err("Invalid option".into()),
    }
}
fn table_name(name: &str) -> String {
    format!("{name}’s table")
}
fn changed(value: Value) -> Update {
    Update {
        value,
        refresh_lobby: true,
        ..Default::default()
    }
}
fn reply(value: Value) -> Update {
    Update {
        value,
        ..Default::default()
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Room {
    id: String,
    format: String,
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_active_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    grace_started_at: Option<i64>,
    seats: Seats,
    #[serde(flatten)]
    policy: Policy,
    #[serde(rename = "match", skip_serializing_if = "Option::is_none")]
    game: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    chat_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    messages: Vec<Value>,
}

impl Room {
    fn open(mut player: Seat, p: &Value) -> Result<Self> {
        let side = deck::select_side(p)?;
        let format = p["format"].as_str().ok_or("Select a format")?;
        if !trace7_formats::known_format(format) {
            return Err("This edition is unavailable on the native server.".into());
        }
        if let Some(rule) = p.get("ruleChoice")
            && deck::resolve_choice(rule, true) != Some(format)
        {
            return Err(
                "The selected edition changed. Review the format before opening a room.".into(),
            );
        }
        let title = match p.get("title") {
            None => "",
            Some(Value::String(s)) if plain(s, 64, false) => s.trim(),
            _ => {
                return Err(
                    "Use up to 64 characters for the room name, without control characters.".into(),
                );
            }
        };
        player.names_table = title.is_empty();
        let title = if player.names_table {
            table_name(&player.name)
        } else {
            title.to_owned()
        };
        let policy = Policy::new(p)?;
        Ok(Self {
            id: id()?,
            title,
            format: format.into(),
            last_active_at: Some(now()),
            grace_started_at: None,
            seats: BTreeMap::from([(side, player.at(side, format)?)]),
            chat_id: if policy.spectators { Some(id()?) } else { None },
            policy,
            game: None,
            messages: Vec::new(),
        })
    }

    fn side(&self, owner: &str) -> Option<Side> {
        self.seats
            .iter()
            .find(|(_, seat)| seat.owner == owner)
            .map(|(side, _)| *side)
    }

    async fn save_defaults(&self, tx: &Transaction<'_>, p: &Value) -> Result<()> {
        let (side, host) = self.seats.first_key_value().ok_or(UNAVAILABLE)?;
        let mut defaults = json!({
            "side":side,"format":self.format,"openDecklists":self.policy.open_decklists,
            "isPublic":p["private"]==false,
            "audience":match self.policy.viewing(){"invite"=>"link", other=>other},
            "hidden":if self.policy.public_full_info {"public"}else if self.policy.full_info {"link"}else{"off"},
            "allowSpectatorChat":self.policy.allow_spectator_chat,
        });
        if let Some(rule) = p.get("ruleChoice") {
            defaults["ruleChoice"] = rule.clone();
        }
        if let Some(live) = self.policy.live_pointers {
            defaults["livePointers"] = live.into();
        }
        let legacy = p["private"] == false && !p["spectators"].is_string();
        tx.execute("UPDATE accounts SET room_defaults =
          jsonb_strip_nulls(jsonb_build_object('livePointers',room_defaults->'livePointers')) ||
          CASE WHEN $3 AND room_defaults->>'audience' IN ('off','link','public')
          THEN jsonb_set($2::jsonb,'{audience}',room_defaults->'audience') ELSE $2::jsonb END WHERE owner=$1",
          &[&host.owner,&defaults,&legacy]).await.map_err(database)?;
        Ok(())
    }

    fn leave(&mut self, side: Side, player: Seat, switching: bool) -> Result<()> {
        let other = side.other();
        if switching && self.seats.contains_key(&other) {
            return Err("Seat is occupied".into());
        }
        let us = self.seats.remove(&side).ok_or(UNAVAILABLE)?;
        if switching {
            let mut moved = player.at(other, &self.format)?;
            moved.names_table = us.names_table;
            self.seats.insert(other, moved);
        } else {
            if self.policy.watch_invite.is_some() {
                self.policy.watch_invite = Some(format!("view_{}", id()?));
            }
            if let Some(rival) = self.seats.get_mut(&other) {
                if us.names_table {
                    rival.names_table = true;
                    self.title = table_name(&rival.name);
                }
                rival.unready();
            }
        }
        self.messages.clear();
        self.chat_id = if self.policy.spectators {
            Some(id()?)
        } else {
            None
        };
        Ok(())
    }

    async fn ready(&mut self, tx: &Transaction<'_>, side: Side, p: &Value) -> Result<()> {
        let ready = p["ready"].as_bool().ok_or("Choose whether to ready up")?;
        let us = self.seats.get_mut(&side).ok_or(UNAVAILABLE)?;
        let selected = us.deck.as_ref().ok_or("Choose a legal deck first")?;
        if !ready && !us.ready {
            return Err("You are already unready.".into());
        }
        let (consent, style, registration) = if ready {
            let deck = deck::admit(selected, side, Some(&self.format))?;
            (
                self.policy.consent(p)?,
                Style::select(tx, us, p).await?,
                Some(deck.registration),
            )
        } else {
            (None, Style::default(), None)
        };
        if ready && us.ready && us.viewing_consent == consent && us.style == style {
            return Err("You are already ready.".into());
        }
        us.ready = ready;
        us.style = style;
        us.viewing_consent = consent.clone();
        let Some(registration) = registration else {
            return Ok(());
        };
        let Some(other) = self.seats.get(&side.other()).filter(|other| other.ready) else {
            return Ok(());
        };
        if other.viewing_consent != consent {
            return Err("Your opponent must review the viewing policy and ready up again.".into());
        }
        let opponent = other
            .deck
            .as_ref()
            .and_then(|d| deck::admit(d, side.other(), Some(&self.format)).ok())
            .ok_or("Your opponent needs to choose a legal deck again.")?;
        let decks = Pair::new(registration, opponent.registration)?;
        let mut options = self.policy.match_options(&self.id)?;
        if !self.messages.is_empty() {
            options["messages"] = Value::Array(std::mem::take(&mut self.messages));
        }
        self.game = Some(
            matches::create(
                tx,
                &self.seats,
                decks,
                &self.title,
                &options,
                &self.seats[&side].owner,
            )
            .await?,
        );
        Ok(())
    }

    async fn change(
        &mut self,
        tx: &Transaction<'_>,
        player: Seat,
        op: &str,
        p: &Value,
    ) -> Result<Update> {
        if self.game.is_some() {
            return Err("This table is already in play".into());
        }
        let side = self.side(&player.owner);
        let mut value = json!(self.id);
        let mut seating = None;
        if op == "join" {
            let free = deck::select_side(p)?;
            if side.is_some() || self.seats.contains_key(&free) {
                return Err("Seat is occupied".into());
            }
            admit(tx, &player.owner, true).await?;
            #[cfg(feature = "native-push")]
            push::queue(tx, self, &player.owner).await?;
            seating = Some(super::audience::Event::seat(
                &self.id,
                &player.owner,
                &player.name,
                free,
                true,
            ));
            self.seats.insert(free, player.at(free, &self.format)?);
            if self.chat_id.is_none() {
                self.chat_id = Some(id()?);
            }
        } else {
            let side = side.ok_or(UNAVAILABLE)?;
            match op {
                "roomActive" => {
                    if (p["openOnly"] == true
                        && (self.policy.private && !self.policy.public_seats
                            || self.seats.len() > 1))
                        || self.visit_recently_recorded()
                    {
                        return Ok(Update::default());
                    }
                }
                "roomChat" => value = talk::post_room(self, &player, side, p)?,
                "leave" | "switch" => {
                    if op == "leave" {
                        seating = Some(super::audience::Event::seat(
                            &self.id,
                            &player.owner,
                            &player.name,
                            side,
                            false,
                        ));
                    }
                    self.leave(side, player, op == "switch")?;
                }
                "deck" => {
                    let us = self.seats.get_mut(&side).ok_or(UNAVAILABLE)?;
                    us.deck = Some(deck::clean(&p["deck"], side, Some(&self.format))?);
                    us.unready();
                }
                "ready" => self.ready(tx, side, p).await?,
                _ => return Err("Unknown room command".into()),
            }
        }
        self.touch();
        self.save(tx).await?;
        Ok(Update {
            seating,
            ..changed(value)
        })
    }
}

struct SoloDeal {
    opening: matches::Opening,
    side: Side,
    deck: Value,
    enemy: Value,
    title: Option<String>,
    options: Value,
}

pub(super) fn solo_difficulty(level: &Value, lessons: bool) -> Result<(u8, &'static str)> {
    match level.as_u64() {
        Some(0) => Ok((0, "Apprentice")),
        Some(1) => Ok((1, "Operator")),
        Some(3) if !lessons => Ok((1, "Operator")),
        Some(2) => Ok((2, "Architect")),
        _ => Err("Choose a difficulty".into()),
    }
}

impl SoloDeal {
    fn registered(
        side: Side,
        deck: deck::Admitted,
        enemy: deck::Admitted,
        title: Option<String>,
        options: Value,
    ) -> Result<Self> {
        let pair = Pair::new(deck.registration, enemy.registration)?;
        Ok(Self {
            side,
            deck: deck.wire,
            enemy: enemy.wire,
            title,
            options,
            opening: matches::Opening::Registered(pair),
        })
    }

    fn lesson(p: &Value, side: Side) -> Result<Self> {
        let deal = matches::lessons::select(p, side)?;
        Self::registered(
            side,
            deal.player,
            deal.opponent,
            Some(deal.title.into()),
            deal.options,
        )
    }

    async fn start(
        mut self,
        tx: &Transaction<'_>,
        mut player: Seat,
        level: &Value,
        choices: &Value,
    ) -> Result<Update> {
        // Initial games, live rematches and archived retries all pass here.
        // The seat and mode were derived server-side, never from a role in the frame.
        let (level, name) = if level == super::neural::LEVEL {
            if self.title.is_some()
                || self.options != json!({})
                || !player.account
                || !super::reports::is_admin(tx, &player.owner)
                    .await
                    .map_err(database)?
            {
                return Err("Choose a difficulty".into());
            }
            if !super::neural::ready() {
                return Err(super::neural::UNAVAILABLE.into());
            }
            (super::neural::LEVEL as u8, "Neural")
        } else {
            solo_difficulty(level, self.options["runId"] == "lessons")?
        };
        self.options["level"] = level.into();
        self.options["opponentSteps"] = flag(choices, "opponentSteps", false)?.into();
        let format = self.deck["format"].as_str().unwrap_or_default();
        let other = self.enemy["format"].as_str().unwrap_or_default();
        if !trace7_formats::can_pair_formats(format, other) {
            return Err("Pick matching introductory or constructed decks".into());
        }
        player.deck = Some(self.deck);
        player.style = Style::select(tx, &player, choices).await?;
        let bot = Seat {
            owner: "AI".into(),
            name: name.into(),
            ready: true,
            deck: Some(self.enemy),
            ..Default::default()
        };
        let title = self.title.unwrap_or_else(|| format!("Skirmish · {name}"));
        let seats = BTreeMap::from([(self.side, player), (self.side.other(), bot)]);
        matches::start_solo(tx, &seats, &title, &self.options, self.opening).await
    }
}

async fn solo(tx: &Transaction<'_>, player: Seat, p: &Value) -> Result<Update> {
    if let Some(request) = p.get("heist") {
        let opening = matches::heist::prepare(tx, &player.owner, request).await?;
        let level = opening.attempt.route.opponent_level();
        let title = format!("Heist · {}", opening.attempt.route.title());
        let deal = SoloDeal {
            side: Side::Runner,
            deck: json!(opening.deal.runner),
            enemy: json!(opening.deal.corp),
            opening: matches::Opening::Heist(Box::new(opening)),
            title: Some(title),
            options: json!({}),
        };
        return deal.start(tx, player, &json!(level), p).await;
    }
    if p.get("puzzle").is_some() {
        return puzzle::open(tx, player, p).await;
    }
    let lesson = p["runId"] == "lessons";
    if !lesson && p.get("lesson").is_some() {
        return Err("This mode is unavailable on the native server.".into());
    }
    let side = deck::select_side(p)?;
    let deal = if lesson {
        SoloDeal::lesson(p, side)?
    } else if p.get("chapter").is_some() {
        campaign::select(p)?
    } else {
        SoloDeal::registered(
            side,
            deck::admit(&p["deck"], side, None)?,
            deck::resolve(&p["enemy"], side.other())?,
            None,
            json!({}),
        )?
    };
    deal.start(tx, player, &p["level"], p).await
}

pub fn handles(op: &str) -> bool {
    if cfg!(feature = "native-push") && matches!(op, "joinPushStatus" | "setJoinPush") {
        return true;
    }
    matches!(
        op,
        "solo"
            | "room"
            | "roomDefaults"
            | "join"
            | "inspect"
            | "leave"
            | "switch"
            | "deck"
            | "ready"
            | "roomActive"
            | "roomChat"
            | "lobbyChat"
            | "playerCard"
            | "visitPlayerCard"
            | "previewPlayerCard"
            | "setPlayerPrivacy"
            | "rematch"
            | "swapRematch"
            | "share"
            | "dismissOffer"
    )
}

pub async fn handle(
    tx: &Transaction<'_>,
    identity: &Identity,
    op: &str,
    frame: &Value,
    recovering: bool,
) -> Result<Update> {
    if matches!(op, "playerCard" | "previewPlayerCard" | "visitPlayerCard") {
        return profile::read(tx, identity, op, frame).await;
    }
    let player = Seat::player(identity, frame)?;
    if op == "solo" {
        return solo(tx, player, frame).await;
    }
    if matches!(op, "rematch" | "swapRematch" | "share" | "dismissOffer") {
        return result::respond(tx, player, op, frame, recovering).await;
    }
    if identity.user.is_none() {
        return Err("Sign in to use this feature.".into());
    }
    match op {
        #[cfg(feature = "native-push")]
        "joinPushStatus" | "setJoinPush" => push::settings(tx, identity, op, frame).await,
        "setPlayerPrivacy" => profile::save(tx, &identity.owner, frame).await,
        "roomDefaults" => {
            let row = tx
                .query_opt(
                    "SELECT room_defaults FROM accounts WHERE owner=$1",
                    &[&identity.owner],
                )
                .await
                .map_err(database)?;
            Ok(reply(
                row.and_then(|r| r.get::<_, Option<Value>>(0))
                    .unwrap_or(Value::Null),
            ))
        }
        "room" => {
            let room = Room::open(player, frame)?;
            admit(tx, &identity.owner, false).await?;
            room.insert(tx).await?;
            room.save_defaults(tx, frame).await?;
            Ok(changed(room.id.into()))
        }
        "lobbyChat" => talk::post_lobby(tx, &player.owner, &frame["text"]).await,
        _ => {
            let key = super::commands::identifier(&frame["room"]).ok_or(UNAVAILABLE)?;
            if op == "inspect" {
                return directory::inspect(tx, identity, key, frame).await;
            }
            let mut room = Room::locked(tx, key).await?;
            refresh(tx, std::slice::from_mut(&mut room)).await?;
            room.change(tx, player, op, frame).await
        }
    }
}

#[cfg(test)]
mod tests;
