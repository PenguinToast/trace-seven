//! A viewer notification changes the public count. Names and chat events
//! require a fresh seat directory or checked viewing subscription.
use super::Peer;
use crate::native::{
    audience::{self, Event, Table},
    commands,
};
use serde_json::json;

impl Peer {
    pub(super) async fn subscriptions(&mut self, closing: bool) -> bool {
        let mut next = Vec::new();
        if !closing {
            if let Some((room, _)) = &self.waiting {
                next.push(room.table.clone());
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
            && let Some((room, _)) = &self.waiting
            && room.table == n.table
        {
            self.waiting_room(json!({"id":room.address,"lines":[],"closed":true}), None);
        }
    }

    pub(super) async fn viewers(&mut self, event: &Event, member: Option<&str>) -> bool {
        let n = &event.change;
        let chat = !n.sync && n.owner != self.identity.owner;

        match &n.table {
            Table::Room(_) if chat => {
                if let Some(id) = member {
                    self.state.send(self.id, &event.message(id));
                } else if self
                    .waiting
                    .as_ref()
                    .is_some_and(|(room, _)| room.table == n.table)
                    && let Some(address) = self.client().waiting
                {
                    // Always echo this viewer's own address, including
                    // watch-only and masked private directory aliases.
                    self.state.send(self.id, &event.message(address));
                }
            }
            Table::Game(id) => {
                if member == Some(id.as_str()) || self.watching.as_ref() == Some(id) {
                    return self.refresh_seat(id, chat.then_some(event), false).await;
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
                        Ok(update)
                            if update
                                .board
                                .as_ref()
                                .is_some_and(|board| board.id == *id && board.spectator_chat) =>
                        {
                            self.state.send(self.id, &event.message(id))
                        }
                        Ok(_) => {}
                        Err(commands::Error::Unavailable) => return self.reconnect(),
                        Err(commands::Error::Expired) => {
                            self.revoked();
                            return false;
                        }
                        Err(commands::Error::Message(_) | commands::Error::Internal) => {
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
