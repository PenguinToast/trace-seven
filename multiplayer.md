# Multiplayer, persistence and replay delivery

Serve the React client and WebSocket endpoint from one local Node process. Use an opaque guest session in an HTTP-only cookie. Check the request origin and bind every socket and action to the authenticated session. Support two distinct sessions on one laptop and entry by room code from another machine on the same LAN. Document the LAN bind option. Surface connection errors and offer a retry that preserves the pending action receipt.

## A room from creation to rematch

| State | Server-owned transitions | What a player sees |
| --- | --- | --- |
| Open | Create public or invite-only room. Join a free seat atomically. Leave, pick an available side, or change its deck. | Public directory shows room name, open sides, format and occupancy. Private rooms use a high-entropy invite. A copied invite opens the intended room. |
| Preparing | Validate submitted deck against the room’s pinned pack and format. A changed deck, seat or format clears affected readiness. | Players see opponent name, side and readiness. Each edits and sees the contents of their own submitted list. |
| Playing | Start once under a transaction when both occupied seats are ready. Reserve both seats across disconnect. Restore presence on reconnect. Concede explicitly. | The active seat sees its current legal choices. Both see who is connected, whose decision is pending, and the current action. A refresh resumes the same game. |
| Finished | Commit result and final history in one transaction. Permit scoped replay access. Start a fresh match only after both accept a rematch. | Match result, replay, deck edit and rematch. Previous match remains available in history. |

Preserve a private room’s invite across ordinary refreshes. Invite access allows a free seat claim. An occupied seat requires its original session or an explicit recovery secret. Provide reconnect grace and show its policy before play. A timer-based ending, if configured, is an authoritative and recorded event. Duplicate browser tabs may reconnect as the same seat. A command pending in an older tab cannot apply twice or on a different branch.

## Transport contract

- HTTP handles session creation, room list, creation, join, deck submissions and authorized replay metadata/exports. WebSocket handles presence, commands, receipts and projected match updates. Allocate stable match IDs and client command IDs. Bind seat ownership on the server.
- Include protocol, game pack and rules versions in the handshake. Include match revision and history branch on updates. If a reconnecting client cannot apply the next delta, replace its board from a fresh projection. Resume a pending prompt with only the handles available to that seat.
- In a durable transaction, check expected revision and branch, authorize, reduce, append events, write the new head and store the receipt. Broadcast only after commit. A retry of a committed command with the identical body can recover its receipt after a crash. A failing write cannot reach the opponent.
- Store private decks, command inputs, resolved entropy and canonical snapshots behind the server. Give public logs, lobby summaries, errors, analytics and asset delivery their own visibility review. Preload the same public set of eligible card faces for both seats or request faces only after their identities become visible.
- Make replay access a server-side decision. By default, a guest can export their seat's perspective. Offer both player perspectives and omniscient playback to both participants after mutual postgame sharing. A solo player can review all three after finishing. Keep server-private canonical logs outside the static web root. Recheck authorization on every seek/export and rebuild the projection for the chosen perspective.

## Two-browser acceptance session

Use separate browser profiles A, B and a third guest C. Record the room, match and final revision to correlate assertions. Open the page in a real browser for the rendering checks and use headless protocol clients for races and restarts.

1. A creates a private room. C’s directory omits it. B joins through its invite. A third seat claim receives a room-full result and cannot read either deck.
2. Both choose decks. Change a readied deck and validate readiness reset. Submit ready simultaneously. Both browsers converge on the same single match. An illegal deck produces an actionable error and preserves the room.
3. A performs a reversible action, B disconnects, A undoes it, then B reconnects. Reject B’s old-branch action and deliver a board consistent with the new head. B retries an already committed command after losing its receipt and observes exactly one payment.
4. Trigger a private choice, restart the server, and reconnect both players. Only the choosing seat receives the options. Complete the game, verify the result after refreshing and load a seat-limited replay in a fresh browser. C has no access to the match stream or private views.
5. Both participants enable full postgame review. Switch among three replay views, seek across a disclosure and download each view separately. Replay an old match after installing a new pack revision. A rematch opens a different match ID without disturbing the saved replay.
