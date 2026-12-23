//! A viewer notification changes the public count. Names and chat events
//! require a fresh seat directory or checked viewing subscription.
use super::Peer;
use crate::native::{
    audience::{self, Event, Table},
    commands,
};
use serde_json::{Value, json};

impl Peer {
    pub(super) async fn subscriptions(&mut self, closing: bool) -> bool {
        let mut next = Vec::new();
        if !closing {
            if let Some(room) = &self.waiting_table {
                next.push(room.clone());
            }
            if let Some(subscription) = &self.following
                && subscription["admin"] != true
                && let Some(id) = subscription["match"].as_str()
            {
                next.push(Table::Game(id.into()));
            }
        }
        audience::update(
            &self.state,
            &self.identity,
            self.id,
            &mut self.subscribed,
            next,
        )
        .await
    }

    // Even a short-lived seat closes all that account's watcher tabs. The
    // seat might be vacant again by the time the database is reread.
    pub(super) fn seated(&mut self, event: &Event) {
        let n = &event.change;
        if n.owner == self.identity.owner
            && n.side.is_some()
            && n.joined
            && self.waiting_table.as_ref() == Some(&n.table)
            && let Some(feed) = &self.waiting
        {
            self.waiting_room(json!({"id":feed["id"],"lines":[],"closed":true}), None);
        }
    }

    pub(super) async fn viewers(&mut self, event: &Event, lobby: &Value) -> bool {
        let n = &event.change;
        let chat = !n.sync && n.owner != self.identity.owner;
        let member_rooms = || {
            lobby["rooms"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|r| r["side"].is_string())
        };
        match &n.table {
            Table::Room(_) if chat => {
                if let Some(id) = member_rooms()
                    .filter(|r| r["match"].is_null())
                    .filter_map(|r| r["id"].as_str())
                    .find(|id| Table::room(id) == n.table)
                {
                    self.state.send(self.id, &event.message(id));
                } else if self.waiting_table.as_ref() == Some(&n.table)
                    && let Some(address) = self.client().waiting
                {
                    // Always echo this viewer's own address, including
                    // watch-only and masked private directory aliases.
                    self.state.send(self.id, &event.message(address));
                }
            }
            Table::Game(id) => {
                if member_rooms().any(|r| r["match"] == *id) || self.watching.as_ref() == Some(id) {
                    return self.refresh_seat(id, chat.then_some(event)).await;
                } else if chat
                    && let Some(frame) = &self.following
                    && frame["admin"] != true
                    && frame["match"] == *id
                {
                    // Never infer chat rights from a cached roster: a grant
                    // may have been withdrawn at the same board revision.
                    match commands::read_snapshot(&self.state, &self.client(), "spectate", frame)
                        .await
                    {
                        Ok(update) if update.value["allowSpectatorChat"] == true => {
                            self.state.send(self.id, &event.message(id))
                        }
                        Ok(_) => {}
                        Err(commands::Error::Expired) => {
                            self.revoked();
                            return false;
                        }
                        Err(commands::Error::Message(_)) => {
                            self.state.send(self.id, &json!({"viewingClosed":id}));
                            self.follow(None);
                        }
                    }
                }
            }
            Table::Room(_) => {}
        }
        true
    }
}
