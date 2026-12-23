//! Assemble an allowlisted public directory entry. Only the authenticated
//! seat receives its deck, chat or invitation. Never project a stored row.
use super::{
    Identity, Result, Room, UNAVAILABLE, URL_SAFE_NO_PAD, Update, database, matches, reply,
    table_name,
};
use base64::Engine;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use tokio_postgres::{GenericClient, Transaction, types::Json};

pub(super) fn join_key(room: &str, owner: &str) -> String {
    format!("{:x}", Sha256::digest(format!("joined\0{room}\0{owner}")))
}

pub(super) async fn rewards(db: &(impl GenericClient + Sync), owner: &str) -> Result<Vec<String>> {
    Ok(db
        .query(
            "SELECT id FROM player_rewards WHERE owner=$1 ORDER BY id",
            &[&owner],
        )
        .await
        .map_err(database)?
        .iter()
        .map(|row| row.get(0))
        .collect())
}

#[derive(Default)]
pub(super) struct Profile {
    name: String,
    online: bool,
    link: Option<String>,
    portrait: Value,
    mobile: bool,
}
pub(super) async fn refresh(
    db: &(impl GenericClient + Sync),
    rooms: &mut [Room],
) -> Result<HashMap<String, Profile>> {
    let owners: Vec<_> = rooms
        .iter()
        .flat_map(|r| r.seats.values().map(|s| s.owner.as_str()))
        .collect();
    if owners.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = db.query(
        "SELECT a.owner, a.username, c.link_key, a.profile::json->>'portrait',
           $2::bool AND EXISTS (SELECT 1 FROM sessions s JOIN join_push_devices d ON d.session=s.token
              WHERE s.owner=a.owner AND s.expires>now() AND d.expires>now())
         FROM accounts a LEFT JOIN player_cards c ON c.owner=a.owner AND c.privacy->>'audience'='public'
         WHERE a.owner=ANY($1::text[])",
        &[&owners, &(cfg!(feature="native-push")&&super::hosted())],
    ).await.map_err(database)?;
    let present = super::super::cluster::present(db, &owners)
        .await
        .map_err(database)?;
    let profiles: HashMap<String, Profile> = rows
        .into_iter()
        .map(|row| {
            (
                row.get(0),
                Profile {
                    online: present.contains(row.get::<_, &str>(0)),
                    name: row.get(1),
                    link: row.get(2),
                    portrait: super::super::account::profile_art(
                        &json!({"portrait":row.get::<_,Option<&str>>(3)}),
                    )["portrait"]
                        .take(),
                    mobile: row.get(4),
                },
            )
        })
        .collect();
    for room in rooms {
        for seat in room.seats.values_mut() {
            if let Some(profile) = profiles.get(&seat.owner) {
                seat.name.clone_from(&profile.name);
                if seat.names_table {
                    room.title = table_name(&seat.name);
                }
            }
        }
    }
    Ok(profiles)
}

impl Room {
    fn masks_seats(&self, seated: bool, inspected: bool) -> bool {
        self.policy.private && !self.policy.public_seats && !seated && !inspected
    }

    pub(super) fn info(
        &self,
        owner: &str,
        inspected: Option<&str>,
        profiles: &HashMap<String, Profile>,
    ) -> Value {
        let side = self.side(owner);
        let waiting = self.game.is_none();
        let status = if !waiting {
            "playing"
        } else if self.seats.len() == 2 {
            "preparing"
        } else {
            "open"
        };
        let p = &self.policy;
        let invite_only = p.private && !p.public_seats;
        let masked = self.masks_seats(side.is_some(), inspected.is_some());
        let key = inspected.unwrap_or(&self.id);
        let viewing = p.viewing();
        let mut info = json!({
            "id":key,"title":self.title,"format":self.format,
            "private":invite_only,"status":status,"seats":{},
            "viewing":viewing,"fullInfo":p.full_info,"publicFullInfo":p.public_full_info,
            "allowSpectatorChat":p.spectators&&p.allow_spectator_chat,
        });
        if let Some(t) = self.last_active_at {
            info["lastActiveAt"] = (t / 60_000 * 60_000).into();
        }
        if viewing != "off" {
            // A newer seat assignment may already be visible in this
            // transaction while a viewer's departure is still in flight.
            use super::super::audience::{Table, names};
            let mut viewers = names(|| match &self.game {
                Some(game) => Table::Game(game.clone()),
                None => Table::room(&self.id),
            });
            viewers.retain(|name| !self.seats.values().any(|s| &s.name == name));
            if !viewers.is_empty() {
                info["spectatorCount"] = viewers.len().into();
                if side.is_some() {
                    info["spectatorNames"] = json!(viewers);
                }
            }
        }
        if p.open_decklists {
            info["openDecklists"] = true.into();
        }
        if let Some(live) = p.live_pointers {
            info["livePointers"] = live.into();
        }
        for (s, seat) in &self.seats {
            let Some(d) = &seat.deck else { continue };
            info["identities"][s.name()] = d["identity"].clone();
            if seat.ready
                && let Some(pins) = &seat.style.printings
                && let Some(id) = d["identity"].as_str()
                && let Some(code) = pins.get(id)
            {
                info["identityPrintings"][id] = code.clone();
            }
        }
        if masked {
            info["id"] = format!(
                "private:{}",
                URL_SAFE_NO_PAD.encode(Sha256::digest(self.id.as_bytes()))
            )
            .into();
            if viewing == "public" {
                info["spectators"] = true.into();
                info["publicSpectators"] = true.into();
                if let Some(id) = &self.game {
                    info["match"] = json!(id);
                }
            }
            return info;
        }
        let visible = p.spectators
            && (side.is_some()
                || viewing == "public"
                || key == p.watch_invite.as_deref().unwrap_or(&self.id));
        info["spectators"] = visible.into();
        if p.public_spectators {
            info["publicSpectators"] = true.into();
        }
        if key != self.id {
            info["watchOnly"] = true.into();
        }
        if (visible || side.is_some())
            && let Some(id) = &self.game
        {
            info["match"] = json!(id);
        }
        for (s, seat) in &self.seats {
            let online = profiles.get(&seat.owner).is_some_and(|p| p.online);
            let mut v =
                json!({"name":seat.name,"account":seat.account,"ready":seat.ready,"online":online});
            if let Some(profile) = profiles.get(&seat.owner) {
                if waiting && profile.mobile && v["online"] == false {
                    v["mobile"] = true.into();
                }
                if let Some(link) = &profile.link {
                    v["profileKey"] = json!(link);
                }
                if (side.is_some() || inspected.is_some()) && waiting {
                    v["portrait"] = profile.portrait.clone();
                }
            }
            if seat.ready {
                v["cardBack"] = json!(seat.style.card_back.as_deref().unwrap_or("Classic"));
                if let Some(animations) = &seat.style.card_animations {
                    v["cardAnimations"] = animations.clone();
                }
            }
            info["seats"][s.name()] = v;
        }
        if let Some(side) = side {
            info["side"] = json!(side);
            info["joinKey"] = join_key(&self.id, owner).into();
            if let Some(key) = &p.watch_invite {
                info["watchInvite"] = json!(key);
            }
            if let Some(id) = &self.chat_id {
                info["chatId"] = json!(id);
                if waiting {
                    info["chat"] = super::talk::lines(&self.messages, owner);
                }
            }
            let us = &self.seats[&side];
            if waiting && let Some(d) = &us.deck {
                info["deck"] = d.clone();
                if us.ready
                    && let Some(pins) = &us.style.printings
                {
                    info["readyPrintings"] = pins.clone();
                }
            }
        }
        info
    }
}

pub(super) async fn inspect(
    tx: &Transaction<'_>,
    identity: &Identity,
    key: &str,
    frame: &Value,
) -> Result<Update> {
    if frame["watch"] == false {
        return Ok(Update::default());
    }
    let mut room = Room::visit(tx, key, super::store::Visit::Read)
        .await?
        .ok_or(UNAVAILABLE)?;
    let seated = room.side(&identity.owner).is_some();
    if key != room.id
        && (seated
            || room.policy.viewing() != "invite"
            || room.policy.watch_invite.as_deref() != Some(key))
    {
        return Err(UNAVAILABLE.into());
    }
    let profiles = refresh(tx, std::slice::from_mut(&mut room)).await?;
    let mut info = room.info(&identity.owner, Some(key), &profiles);
    if let Some(game) = &room.game {
        if !seated && info["spectators"] != true {
            return Err(UNAVAILABLE.into());
        }
        let data = tx
            .query_opt(
                "SELECT data->>'watchKey', coalesce(data->>'lastActiveAt',data->>'at')::bigint FROM native_matches
             WHERE id=$1 AND data->>'room'=$2 AND data->>'winner' IS NULL
             AND ($3 OR data->>'spectators'='true') AND coalesce((data->>'openExpiresAt')::bigint>$4,true)",
                &[&game, &room.id, &seated,&super::now()],
            )
            .await
            .map_err(database)?
            .ok_or(UNAVAILABLE)?;
        info["lastActiveAt"] = (data.get::<_, i64>(1) / 60_000 * 60_000).into();
        if !seated && room.policy.viewing() == "invite" {
            info["watchKey"] = data.get::<_, Option<String>>(0).ok_or(UNAVAILABLE)?.into();
        }
    }
    Ok(Update {
        preview: (!seated && room.game.is_none()).then(|| key.to_owned()),
        ..reply(info)
    })
}

#[cfg(test)]
pub async fn lobby(
    db: &(impl GenericClient + Sync),
    identity: &Identity,
    public_origins: &[String],
    table: Option<&crate::native::audience::Table>,
) -> Result<(Value, Option<String>)> {
    read_lobby(db, None, identity, public_origins, table).await
}

pub(in crate::native) async fn read_lobby(
    db: &(impl GenericClient + Sync),
    subscriber: Option<u32>,
    identity: &Identity,
    public_origins: &[String],
    table: Option<&crate::native::audience::Table>,
) -> Result<(Value, Option<String>)> {
    use crate::native::audience::Table;
    let mut games = matches::lobby(db, &identity.owner).await?;
    if identity.user.is_none() {
        games.retain(|g| g["room"].is_null());
        return Ok((
            json!({"games":games,"rooms":[],"rewards":rewards(db,&identity.owner).await?}),
            None,
        ));
    }
    let mut rooms = Vec::new();
    let rows = db.query(
        "SELECT r.data, coalesce(m.data->>'lastActiveAt',m.data->>'at')::bigint FROM native_rooms r LEFT JOIN native_matches m ON m.id=r.data->>'match'
         WHERE (r.data->>'match' IS NULL AND coalesce(coalesce(r.data->>'lastActiveAt',r.data->>'graceStartedAt')::bigint > $1,true))
            OR (m.id IS NOT NULL AND m.data->>'winner' IS NULL
                AND coalesce((m.data->>'openExpiresAt')::bigint>$2,true))
         ORDER BY COALESCE(m.updated,(r.data->>'lastActiveAt')::bigint) DESC, r.id",
         &[&(super::now() - super::WAITING_MS),&super::now()],
    ).await.map_err(database)?;
    for row in rows {
        let Json(mut room): Json<Room> = row.try_get(0).map_err(database)?;
        if let Some(updated) = row.get::<_, Option<i64>>(1) {
            room.last_active_at = Some(updated);
        }
        rooms.push(room);
    }
    // Resolve the member's address from the same checked directory read.
    // A masked invitation or public listing can never act as a seat.
    let address = table.and_then(|table| {
        rooms
            .iter()
            .filter(|room| room.side(&identity.owner).is_some())
            .find_map(|room| match (table, &room.game) {
                (Table::Room(_), None) if Table::room(&room.id) == *table => Some(room.id.clone()),
                (Table::Game(id), Some(game)) if id == game => Some(game.clone()),
                _ => None,
            })
    });
    if let Some(id) = subscriber {
        let owners = rooms
            .iter()
            .filter(|room| !room.masks_seats(room.side(&identity.owner).is_some(), false))
            .flat_map(|room| room.seats.values().map(|seat| seat.owner.as_str()));
        crate::native::registry::directory(id, owners);
    }
    let profiles = refresh(db, &mut rooms).await?;
    let directory: Vec<_> = rooms
        .iter()
        .map(|room| room.info(&identity.owner, None, &profiles))
        .collect();
    Ok((
        json!({"games":games,"rooms":directory,"rewards":rewards(db,&identity.owner).await?,"publicOrigins":public_origins}),
        address,
    ))
}
